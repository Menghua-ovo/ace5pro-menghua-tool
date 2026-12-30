// SPDX-License-Identifier: GPL-2.0-only
// Zero-polling USB charger plug listener via AF_NETLINK / NETLINK_KOBJECT_UEVENT.
// Direct replacement for legacy charger_wait.c with identical exit codes:
//   0 = online == target
//   2 = socket() failed
//   3 = bind() failed
//   4 = online sysfs unreadable or invalid
//   5 = recvfrom() fatal error (>= 64 consecutive errors)

use std::path::Path;

use crate::sys::read_trimmed;

const AF_NETLINK: i32 = 16;
const SOCK_DGRAM: i32 = 2;
const SOCK_CLOEXEC: i32 = 0x80000;
const NETLINK_KOBJECT_UEVENT: i32 = 15;
const NL_GROUP_KERNEL: u32 = 1;
const SOL_SOCKET: i32 = 1;
const SO_RCVBUF: i32 = 8;
const SO_RCVBUFFORCE: i32 = 33;
const CW_RCVBUF_SZ: i32 = 256 * 1024;
const CW_MAX_ERRS: usize = 64;
const EINTR: i32 = 4;
const EAGAIN: i32 = 11;
const ENOBUFS: i32 = 105;
const MSG_DONTWAIT: i32 = 0x40;

#[repr(C)]
struct SockAddrNl {
    nl_family: u16,
    nl_pad: u16,
    nl_pid: u32,
    nl_groups: u32,
}

#[cfg(target_os = "linux")]
extern "C" {
    fn socket(domain: i32, ty: i32, protocol: i32) -> i32;
    fn setsockopt(
        sockfd: i32,
        level: i32,
        optname: i32,
        optval: *const core::ffi::c_void,
        optlen: u32,
    ) -> i32;
    fn bind(sockfd: i32, addr: *const SockAddrNl, addrlen: u32) -> i32;
    fn recvfrom(
        sockfd: i32,
        buf: *mut u8,
        len: usize,
        flags: i32,
        src_addr: *mut SockAddrNl,
        addrlen: *mut u32,
    ) -> isize;
    fn close(fd: i32) -> i32;
}

/// RAII fd owner: `close(2)` on drop (V3.3.0 4D-2, shared by netlink + event_wait).
#[cfg(target_os = "linux")]
pub(crate) struct FdGuard(pub(crate) i32);

#[cfg(target_os = "linux")]
impl Drop for FdGuard {
    fn drop(&mut self) {
        if self.0 >= 0 {
            unsafe {
                close(self.0);
            }
        }
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn last_errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

/// Returns Some(true) for "1", Some(false) for "0", None if unreadable or invalid.
pub fn read_online_state(path: &Path) -> Option<bool> {
    let raw = read_trimmed(path)?;
    match raw.as_str() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

/// Check if a NUL-separated uevent datagram belongs to SUBSYSTEM=power_supply.
pub fn uevent_is_power_supply(buf: &[u8]) -> bool {
    const KEY: &[u8] = b"SUBSYSTEM=power_supply";
    buf.split(|&b| b == 0).any(|part| part == KEY)
}

/// Open an `AF_NETLINK` / `NETLINK_KOBJECT_UEVENT` socket with a large receive buffer.
/// `Err(2)` mirrors the legacy `wait` exit code for `socket()` failure.
#[cfg(target_os = "linux")]
pub(crate) fn open_uevent_socket() -> Result<FdGuard, i32> {
    let mut fd = unsafe { socket(AF_NETLINK, SOCK_DGRAM | SOCK_CLOEXEC, NETLINK_KOBJECT_UEVENT) };
    if fd < 0 {
        fd = unsafe { socket(AF_NETLINK, SOCK_DGRAM, NETLINK_KOBJECT_UEVENT) };
    }
    if fd < 0 {
        return Err(2);
    }
    let guard = FdGuard(fd);
    let rcvbuf: i32 = CW_RCVBUF_SZ;
    unsafe {
        if setsockopt(
            fd,
            SOL_SOCKET,
            SO_RCVBUFFORCE,
            (&rcvbuf as *const i32).cast(),
            core::mem::size_of::<i32>() as u32,
        ) < 0
        {
            let _ = setsockopt(
                fd,
                SOL_SOCKET,
                SO_RCVBUF,
                (&rcvbuf as *const i32).cast(),
                core::mem::size_of::<i32>() as u32,
            );
        }
    }
    Ok(guard)
}

/// Subscribe to the kernel uevent multicast group. `Err(3)` = legacy `wait` bind failure code.
#[cfg(target_os = "linux")]
pub(crate) fn bind_uevent_socket(fd: i32) -> Result<(), i32> {
    let sa = SockAddrNl {
        nl_family: AF_NETLINK as u16,
        nl_pad: 0,
        nl_pid: 0,
        nl_groups: NL_GROUP_KERNEL,
    };
    if unsafe { bind(fd, &sa, core::mem::size_of::<SockAddrNl>() as u32) } < 0 {
        return Err(3);
    }
    Ok(())
}

/// Drain every pending datagram without blocking (`MSG_DONTWAIT`, no `fcntl` needed).
/// `Err(5)` = `>= 64` consecutive `recvfrom()` errors (legacy `wait` fatal code).
#[cfg(target_os = "linux")]
pub(crate) fn drain_uevent_socket(fd: i32) -> Result<(), i32> {
    let mut buf = [0u8; 16384];
    let mut errs: usize = 0;
    loop {
        let mut src = SockAddrNl {
            nl_family: 0,
            nl_pad: 0,
            nl_pid: 1,
            nl_groups: 0,
        };
        let mut srclen = core::mem::size_of::<SockAddrNl>() as u32;
        let n = unsafe {
            recvfrom(
                fd,
                buf.as_mut_ptr(),
                buf.len(),
                MSG_DONTWAIT,
                &mut src,
                &mut srclen,
            )
        };
        if n < 0 {
            let err = last_errno();
            if err == EAGAIN {
                return Ok(());
            }
            if err == EINTR {
                continue;
            }
            if err == ENOBUFS {
                // Kernel dropped datagrams: clear the error and let the caller re-read sysfs.
                errs = 0;
                continue;
            }
            errs += 1;
            if errs >= CW_MAX_ERRS {
                return Err(5);
            }
            continue;
        }
        errs = 0;
        if n == 0 {
            // Zero-length datagram: nothing left to read.
            return Ok(());
        }
    }
}

/// Block with 0% CPU until `online_path` equals `target_online` (normally true = plugged).
#[cfg(target_os = "linux")]
pub fn wait_for_charger(online_path: &Path, target_online: bool) -> i32 {
    let guard = match open_uevent_socket() {
        Ok(g) => g,
        Err(rc) => {
            let err = last_errno();
            eprintln!("cvchg wait: socket(AF_NETLINK) failed (errno={})", err);
            return rc;
        }
    };
    let fd = guard.0;

    if let Err(rc) = bind_uevent_socket(fd) {
        let err = last_errno();
        eprintln!("cvchg wait: bind(netlink, group=1) failed (errno={})", err);
        return rc;
    }

    // Critical ordering: re-check sysfs AFTER bind() so no edge event is ever missed.
    match read_online_state(online_path) {
        Some(v) if v == target_online => return 0,
        Some(_) => {}
        None => {
            eprintln!("cvchg wait: cannot read {}", online_path.display());
            return 4;
        }
    }

    let mut ubuf = vec![0u8; 16384];
    let mut errs: usize = 0;

    loop {
        let mut src = SockAddrNl {
            nl_family: 0,
            nl_pad: 0,
            nl_pid: 1, // non-zero sentinel to verify kernel fill (nl_pid == 0)
            nl_groups: 0,
        };
        let mut srclen = core::mem::size_of::<SockAddrNl>() as u32;
        let n = unsafe {
            recvfrom(
                fd,
                ubuf.as_mut_ptr(),
                ubuf.len(),
                0,
                &mut src,
                &mut srclen,
            )
        };
        if n < 0 {
            let err = last_errno();
            if err == EINTR {
                continue;
            }
            if err == ENOBUFS {
                errs = 0;
                match read_online_state(online_path) {
                    Some(v) if v == target_online => return 0,
                    Some(_) => continue,
                    None => {
                        eprintln!("cvchg wait: online unreadable after ENOBUFS");
                        return 4;
                    }
                }
            }
            errs += 1;
            if errs >= CW_MAX_ERRS {
                eprintln!("cvchg wait: recvfrom() fatal error (errno={})", err);
                return 5;
            }
            continue;
        }
        errs = 0;
        if n == 0 {
            continue;
        }
        if (srclen as usize) < core::mem::size_of::<SockAddrNl>()
            || src.nl_family != AF_NETLINK as u16
            || src.nl_pid != 0
        {
            continue;
        }
        if !uevent_is_power_supply(&ubuf[..n as usize]) {
            continue;
        }
        match read_online_state(online_path) {
            Some(v) if v == target_online => return 0,
            Some(_) => {}
            None => {
                eprintln!("cvchg wait: online unreadable after uevent");
                return 4;
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn wait_for_charger(_online_path: &Path, _target_online: bool) -> i32 {
    2
}
