// SPDX-License-Identifier: GPL-2.0-only
// V3.3.0 4D-2: unified zero-periodic-wakeup waiter.
// Single epoll instance over NETLINK_KOBJECT_UEVENT + inotify(conf dir) + stop self-pipe.
// Linux only; the non-Linux build keeps the legacy `menghua_core wait` child path.

use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// `(mtime_sec, mtime_nsec, size, inode)` — the inode makes every `write_atomic`
/// (temp file + rename) detectable even for same-size, same-timestamp rewrites.
pub type ConfFingerprint = (i64, i64, u64, u64);

/// Cheap O(1) config fingerprint used to confirm that an inotify event really changed
/// the config content that the service already loaded.
pub fn conf_fingerprint(path: &Path) -> Option<ConfFingerprint> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.mtime(), m.mtime_nsec(), m.len(), m.ino()))
}

#[cfg(target_os = "linux")]
pub use linux::{request_stop_from_signal, EventWaiter, StopPipe, WaitWakeReason};

#[cfg(all(test, target_os = "linux"))]
pub use linux::EpollEvent;

#[cfg(target_os = "linux")]
mod linux {
    use super::ConfFingerprint;
    use crate::netlink::{
        bind_uevent_socket, drain_uevent_socket, last_errno, open_uevent_socket, read_online_state,
        FdGuard,
    };
    use std::ffi::{c_char, c_void, CString};
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

    const EPOLL_CLOEXEC: i32 = 0x80000;
    const EPOLL_CTL_ADD: i32 = 1;
    const EPOLLIN: u32 = 0x001;
    const O_CLOEXEC: i32 = 0x80000;
    const O_NONBLOCK: i32 = 0x800;
    const IN_CLOEXEC: i32 = 0x80000;
    const IN_NONBLOCK: i32 = 0x800;
    const IN_CREATE: u32 = 0x100;
    const IN_CLOSE_WRITE: u32 = 0x008;
    const IN_MOVED_TO: u32 = 0x080;
    const IN_DELETE: u32 = 0x200;
    const IN_Q_OVERFLOW: u32 = 0x4000;
    const CONF_EVENT_MASK: u32 = IN_CREATE | IN_CLOSE_WRITE | IN_MOVED_TO | IN_DELETE;
    const MAX_EPOLL_EVENTS: usize = 8;
    const INOTIFY_BUF_LEN: usize = 4096;
    const INOTIFY_HEADER_LEN: usize = 16;
    const EINTR: i32 = 4;
    const EAGAIN: i32 = 11;
    const TOK_STOP: u64 = 1;
    const TOK_NETLINK: u64 = 2;
    const TOK_INOTIFY: u64 = 3;

    extern "C" {
        fn epoll_create1(flags: i32) -> i32;
        fn epoll_ctl(epfd: i32, op: i32, fd: i32, event: *const EpollEvent) -> i32;
        fn epoll_wait(epfd: i32, events: *mut EpollEvent, maxevents: i32, timeout: i32) -> i32;
        fn inotify_init1(flags: i32) -> i32;
        fn inotify_add_watch(fd: i32, pathname: *const c_char, mask: u32) -> i32;
        fn pipe2(fds: *mut i32, flags: i32) -> i32;
        fn read(fd: i32, buf: *mut c_void, count: usize) -> isize;
        fn write(fd: i32, buf: *const c_void, count: usize) -> isize;
    }

    /// `struct epoll_event` is packed on x86_64 (12 bytes) and naturally aligned
    /// elsewhere, notably aarch64 (16 bytes). Getting this wrong makes epoll_ctl()
    /// fail with EINVAL on the real device.
    #[cfg_attr(target_arch = "x86_64", repr(C, packed))]
    #[cfg_attr(not(target_arch = "x86_64"), repr(C))]
    #[derive(Clone, Copy)]
    pub struct EpollEvent {
        pub events: u32,
        pub data: u64,
    }

    impl EpollEvent {
        const EMPTY: EpollEvent = EpollEvent { events: 0, data: 0 };
    }

    /// Single blocking wait outcome (also used by unit tests to assert "no spurious wake").
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum WaitOnce {
        Timeout,
        Stop,
        Plugged,
        ConfigChanged,
        /// Woken by an event that does not concern us (unrelated file name, unplug uevent, ...).
        Ignored,
        /// Legacy `wait` exit-code semantics: 2 socket, 3 bind, 4 online unreadable, 5 fatal.
        Fatal(i32),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum WaitWakeReason {
        Plugged,
        ConfigChanged,
        Stopped,
        Fatal(i32),
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub(crate) struct InotifyHit {
        pub conf_hit: bool,
        pub overflow: bool,
    }

    /// Parse a variable-length `struct inotify_event` stream. Never panics and never
    /// reads past `buf`: a truncated tail (short header, oversized `len`) simply stops
    /// the scan. `conf_name` is compared exactly (NUL padding stripped), so
    /// `menghua_ace5pro.conf.bak` can never be mistaken for the config file.
    pub(crate) fn parse_inotify_events(buf: &[u8], conf_name: &[u8]) -> InotifyHit {
        let mut hit = InotifyHit::default();
        let mut off = 0usize;
        while off + INOTIFY_HEADER_LEN <= buf.len() {
            let wd = i32::from_ne_bytes([
                buf[off],
                buf[off + 1],
                buf[off + 2],
                buf[off + 3],
            ]);
            let mask = u32::from_ne_bytes([
                buf[off + 4],
                buf[off + 5],
                buf[off + 6],
                buf[off + 7],
            ]);
            let len = u32::from_ne_bytes([
                buf[off + 12],
                buf[off + 13],
                buf[off + 14],
                buf[off + 15],
            ]) as usize;
            let Some(step) = INOTIFY_HEADER_LEN.checked_add(len) else {
                break;
            };
            let Some(end) = off.checked_add(step) else {
                break;
            };
            if end > buf.len() {
                break;
            }
            if mask & IN_Q_OVERFLOW != 0 {
                hit.overflow = true;
            }
            let name_raw = &buf[off + INOTIFY_HEADER_LEN..end];
            let name_len = name_raw
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(name_raw.len());
            if wd >= 0 && &name_raw[..name_len] == conf_name && mask & CONF_EVENT_MASK != 0 {
                hit.conf_hit = true;
            }
            off = end;
        }
        hit
    }

    /// Write-end fd published for the async-signal-safe handler (`write(2)` only).
    static STOP_WR_FD: AtomicI32 = AtomicI32::new(-1);

    /// Self-pipe used to turn `SIGTERM`/`SIGINT` into an epoll wakeup.
    /// Created once per service process; `arm()` publishes the write end.
    pub struct StopPipe {
        rd: FdGuard,
        wr: FdGuard,
    }

    impl StopPipe {
        pub fn new() -> Result<Self, i32> {
            let mut fds = [0i32; 2];
            if unsafe { pipe2(fds.as_mut_ptr(), O_CLOEXEC | O_NONBLOCK) } != 0 {
                return Err(last_errno());
            }
            Ok(StopPipe {
                rd: FdGuard(fds[0]),
                wr: FdGuard(fds[1]),
            })
        }

        /// Publish the write end so the signal handler can `write(2)` one byte.
        pub fn arm(&self) {
            STOP_WR_FD.store(self.wr.0, Ordering::SeqCst);
        }

        /// Only clear the global slot if it still points at THIS instance's write fd,
        /// so concurrently armed instances (unit tests) never clobber each other.
        pub fn disarm(&self) {
            let _ = STOP_WR_FD.compare_exchange(
                self.wr.0,
                -1,
                Ordering::SeqCst,
                Ordering::SeqCst,
            );
        }

        /// Non-blocking 1-byte write (used by tests and programmatic stop requests).
        #[cfg(test)]
        pub fn request(&self) {
            let byte: [u8; 1] = [1];
            let _ = unsafe { write(self.wr.0, byte.as_ptr().cast(), 1) };
        }

        pub fn read_fd(&self) -> i32 {
            self.rd.0
        }
    }

    impl Drop for StopPipe {
        fn drop(&mut self) {
            // Unbind before FdGuard closes the fd: no use-after-close for the handler.
            self.disarm();
        }
    }

    /// Async-signal-safe stop request: atomic load + `write(2)` on a non-blocking pipe.
    /// No allocation, no locking, no logging.
    pub fn request_stop_from_signal() {
        let fd = STOP_WR_FD.load(Ordering::SeqCst);
        if fd >= 0 {
            let byte: [u8; 1] = [1];
            let _ = unsafe { write(fd, byte.as_ptr().cast(), 1) };
        }
    }

    fn epoll_add(epfd: i32, fd: i32, token: u64) -> Result<(), i32> {
        let ev = EpollEvent {
            events: EPOLLIN,
            data: token,
        };
        if unsafe { epoll_ctl(epfd, EPOLL_CTL_ADD, fd, &ev) } < 0 {
            return Err(last_errno());
        }
        Ok(())
    }

    fn drain_fd(fd: i32) {
        let mut buf = [0u8; 64];
        loop {
            let n = unsafe { read(fd, buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                break;
            }
        }
    }

    /// Blocks with zero periodic wakeups until plug / config change / stop / fatal.
    pub struct EventWaiter {
        epfd: FdGuard,
        inotify: FdGuard,
        netlink: Option<FdGuard>,
        /// Borrowed from the process-wide `StopPipe` (never closed here).
        stop_rd: i32,
        conf_path: PathBuf,
        conf_name: Vec<u8>,
        online_path: PathBuf,
        watch_netlink: bool,
    }

    impl EventWaiter {
        /// Register every source BEFORE the caller's state snapshot, so no edge can be lost:
        /// epoll → stop pipe → inotify(dir of conf) → (optional) netlink bind.
        /// `watch_netlink == false` never creates a netlink socket at all.
        pub fn new(
            stop_rd: i32,
            conf_path: &Path,
            online_path: &Path,
            watch_netlink: bool,
        ) -> Result<Self, i32> {
            let epfd = unsafe { epoll_create1(EPOLL_CLOEXEC) };
            if epfd < 0 {
                return Err(5);
            }
            let epfd = FdGuard(epfd);

            let ino_fd = unsafe { inotify_init1(IN_NONBLOCK | IN_CLOEXEC) };
            if ino_fd < 0 {
                return Err(5);
            }
            let inotify = FdGuard(ino_fd);

            let conf_name = conf_path.file_name().ok_or(5)?.as_bytes().to_vec();
            let dir = conf_path.parent().unwrap_or_else(|| Path::new("."));
            let dir_c = CString::new(dir.as_os_str().as_bytes()).map_err(|_| 5)?;
            if unsafe { inotify_add_watch(inotify.0, dir_c.as_ptr(), CONF_EVENT_MASK) } < 0 {
                return Err(5);
            }

            epoll_add(epfd.0, stop_rd, TOK_STOP).map_err(|_| 5)?;
            epoll_add(epfd.0, inotify.0, TOK_INOTIFY).map_err(|_| 5)?;

            let netlink = if watch_netlink {
                let sock = open_uevent_socket()?; // Err(2)
                bind_uevent_socket(sock.0)?; // Err(3)
                epoll_add(epfd.0, sock.0, TOK_NETLINK).map_err(|_| 5)?;
                Some(sock)
            } else {
                None
            };

            Ok(EventWaiter {
                epfd,
                inotify,
                netlink,
                stop_rd,
                conf_path: conf_path.to_path_buf(),
                conf_name,
                online_path: online_path.to_path_buf(),
                watch_netlink,
            })
        }

        /// Single `epoll_wait` (blocking when `timeout_ms < 0`).
        pub(crate) fn wait_once(
            &self,
            timeout_ms: i32,
            conf_fp: &Option<ConfFingerprint>,
        ) -> WaitOnce {
            let mut evs = [EpollEvent::EMPTY; MAX_EPOLL_EVENTS];
            let deadline = if timeout_ms > 0 {
                Some(std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64))
            } else {
                None
            };
            let n = loop {
                let rem_ms = match deadline {
                    Some(dl) => {
                        let now = std::time::Instant::now();
                        if now >= dl {
                            return WaitOnce::Timeout;
                        }
                        let ms = dl.saturating_duration_since(now).as_millis();
                        ms.clamp(1, i32::MAX as u128) as i32
                    }
                    None => timeout_ms,
                };
                let r = unsafe {
                    epoll_wait(
                        self.epfd.0,
                        evs.as_mut_ptr(),
                        MAX_EPOLL_EVENTS as i32,
                        rem_ms,
                    )
                };
                if r < 0 {
                    if last_errno() == EINTR {
                        if deadline.is_some() {
                            continue;
                        }
                        return WaitOnce::Ignored;
                    }
                    return WaitOnce::Fatal(5);
                }
                break r;
            };
            if n == 0 {
                return WaitOnce::Timeout;
            }

            let mut stop_hit = false;
            let mut netlink_hit = false;
            let mut inotify_hit = false;
            for ev in evs.iter().take(n as usize) {
                // Packed on x86_64: read fields by value, never by reference.
                match ev.data {
                    TOK_STOP => stop_hit = true,
                    TOK_NETLINK => netlink_hit = true,
                    TOK_INOTIFY => inotify_hit = true,
                    _ => {}
                }
            }

            if stop_hit {
                drain_fd(self.stop_rd);
                return WaitOnce::Stop;
            }
            if netlink_hit {
                if let Some(sock) = &self.netlink {
                    if drain_uevent_socket(sock.0).is_err() {
                        return WaitOnce::Fatal(5);
                    }
                }
                return match read_online_state(&self.online_path) {
                    Some(true) => WaitOnce::Plugged,
                    Some(false) => WaitOnce::Ignored,
                    None => WaitOnce::Fatal(4),
                };
            }
            if inotify_hit {
                let mut buf = [0u8; INOTIFY_BUF_LEN];
                let mut hit = InotifyHit::default();
                loop {
                    let n = unsafe { read(self.inotify.0, buf.as_mut_ptr().cast(), buf.len()) };
                    if n > 0 {
                        let part = parse_inotify_events(&buf[..n as usize], &self.conf_name);
                        hit.conf_hit |= part.conf_hit;
                        hit.overflow |= part.overflow;
                        continue;
                    }
                    if n == 0 {
                        break;
                    }
                    let err = last_errno();
                    if err == EINTR {
                        continue;
                    }
                    if err == EAGAIN {
                        break;
                    }
                    return WaitOnce::Fatal(5);
                }
                // Queue overflow: never trust the fingerprint, force a re-read.
                if hit.overflow {
                    return WaitOnce::ConfigChanged;
                }
                if hit.conf_hit && super::conf_fingerprint(&self.conf_path) != *conf_fp {
                    return WaitOnce::ConfigChanged;
                }
                return WaitOnce::Ignored;
            }
            WaitOnce::Fatal(5)
        }

        /// Block until a relevant wakeup. `conf_fp` must be captured BEFORE the caller
        /// loaded the config, otherwise a write between load and snapshot could be
        /// mistaken for a duplicate event.
        pub fn wait(
            &self,
            conf_fp: &Option<ConfFingerprint>,
            stop_flag: &AtomicBool,
        ) -> WaitWakeReason {
            if stop_flag.load(Ordering::Relaxed) {
                return WaitWakeReason::Stopped;
            }
            if self.watch_netlink {
                // Re-check AFTER registration (bind already happened in `new`).
                match read_online_state(&self.online_path) {
                    Some(true) => return WaitWakeReason::Plugged,
                    Some(false) => {}
                    None => return WaitWakeReason::Fatal(4),
                }
            }
            if super::conf_fingerprint(&self.conf_path) != *conf_fp {
                return WaitWakeReason::ConfigChanged;
            }
            loop {
                match self.wait_once(-1, conf_fp) {
                    WaitOnce::Stop => return WaitWakeReason::Stopped,
                    WaitOnce::Plugged => return WaitWakeReason::Plugged,
                    WaitOnce::ConfigChanged => return WaitWakeReason::ConfigChanged,
                    WaitOnce::Fatal(code) => return WaitWakeReason::Fatal(code),
                    WaitOnce::Timeout | WaitOnce::Ignored => {
                        if stop_flag.load(Ordering::Relaxed) {
                            return WaitWakeReason::Stopped;
                        }
                    }
                }
            }
        }

        #[cfg(test)]
        pub(crate) fn netlink_fd(&self) -> Option<i32> {
            self.netlink.as_ref().map(|g| g.0)
        }
    }

    /// Real-kernel round trip used by the ABI test: a wrong `epoll_event` layout makes
    /// `epoll_ctl` fail with EINVAL or corrupts `data`.
    #[cfg(test)]
    pub(crate) fn epoll_roundtrip_probe() -> Result<(u32, u64), i32> {
        let epfd = unsafe { epoll_create1(EPOLL_CLOEXEC) };
        if epfd < 0 {
            return Err(last_errno());
        }
        let epfd = FdGuard(epfd);
        let mut fds = [0i32; 2];
        if unsafe { pipe2(fds.as_mut_ptr(), O_CLOEXEC | O_NONBLOCK) } != 0 {
            return Err(last_errno());
        }
        let rd = FdGuard(fds[0]);
        let wr = FdGuard(fds[1]);
        epoll_add(epfd.0, rd.0, 0x1234)?;
        let byte: [u8; 1] = [7];
        let _ = unsafe { write(wr.0, byte.as_ptr().cast(), 1) };
        let mut evs = [EpollEvent::EMPTY; 1];
        let n = unsafe { epoll_wait(epfd.0, evs.as_mut_ptr(), 1, 1000) };
        if n < 0 {
            return Err(last_errno());
        }
        if n == 0 {
            return Err(-1);
        }
        Ok((evs[0].events, evs[0].data))
    }
}

#[cfg(all(test, target_os = "linux"))]
pub(crate) use linux::{epoll_roundtrip_probe, parse_inotify_events, InotifyHit, WaitOnce};
