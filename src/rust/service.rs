// SPDX-License-Identifier: GPL-2.0-only
// Boot-time daemon service, post-fs-data cleanup, insmod crash-loop guard & uninstall lifecycle.
// Architecture inspired by mingzun09/op13-cvchg (GPL-2.0-only).

use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, UNIX_EPOCH};

use crate::config::{conf_write_default_for_policy, load_config_and_policy, Config};
use crate::control::read_effective_temp_bounds;
use crate::device::{select_ko_for_kernel, DevicePolicy, KoSelection, PlatformCaps};
use crate::dtbo;
use crate::display_oc;
use crate::low_batt;
use crate::netlink::wait_for_charger;
use crate::sys::{
    chmod_mode, classify_module_argv, clear_all_forces, clear_control_forces, clear_kernel_hooks,
    cvchg_loaded, detect_kmi_status, find_cmd, find_module_pids, format_ymd_hms, ht_hold_clear, ht_hold_exists,
    ht_hold_is_active, ht_hold_set, kill_module_procs, loaded_ko_abi, mmi_set_enable, other_service_running, pid_alive,
    read_battery_log, read_proc_argv, read_trimmed, refresh_local_tz_offset, send_signal,
    shell_temp_inject_clear, sync_plc_force_buck, sync_protocol_disables, write_atomic, SysEnv,
    EXPECTED_KO_ABI,
};
use crate::{touch, volume, zram};

const KEEP_LOG: usize = 2;
const LOG_MAX_BYTES: u64 = 524_288;

static SVC_STOP: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "linux")]
const SIG_IGN: usize = 1;
#[cfg(target_os = "linux")]
const SIGHUP: i32 = 1;
#[cfg(target_os = "linux")]
const SIGINT: i32 = 2;
#[cfg(target_os = "linux")]
const SIGPIPE: i32 = 13;
#[cfg(target_os = "linux")]
const SIGTERM: i32 = 15;

#[cfg(target_os = "linux")]
extern "C" {
    fn signal(sig: i32, handler: usize) -> usize;
    fn setsid() -> i32;
}

#[cfg(target_os = "linux")]
extern "C" fn handle_svc_signal(_sig: i32) {
    SVC_STOP.store(true, Ordering::SeqCst);
    // Async-signal-safe: atomic load + non-blocking write(2) to the self-pipe only.
    crate::event_wait::request_stop_from_signal();
}

#[cfg(target_os = "linux")]
fn init_service_process(create_new_session: bool) {
    SVC_STOP.store(false, Ordering::SeqCst);
    unsafe {
        if create_new_session {
            let _ = setsid();
        }
        signal(SIGHUP, SIG_IGN);
        signal(SIGPIPE, SIG_IGN);
        signal(SIGINT, handle_svc_signal as *const () as usize);
        signal(SIGTERM, handle_svc_signal as *const () as usize);
    }
}

#[cfg(not(target_os = "linux"))]
fn init_service_process(_create_new_session: bool) {
    SVC_STOP.store(false, Ordering::SeqCst);
}

fn sleep_stop_aware(ms: u64) {
    let mut rem = ms;
    while rem > 0 && !SVC_STOP.load(Ordering::Relaxed) {
        let step = rem.min(200);
        thread::sleep(Duration::from_millis(step));
        rem -= step;
    }
}

/// Wait for a spawned child process (such as `cvchg wait`) while polling `stop_flag` every 200ms.
/// When `stop_flag` trips (e.g. `SIGTERM` to service), immediately forwards `SIGTERM` to the child
/// and reaps it cleanly (with `SIGKILL` fallback after 2s) so daemon shutdown never hangs.
pub fn wait_child_interruptible(child: &mut std::process::Child, stop_flag: &AtomicBool) -> i32 {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.code().unwrap_or(-1),
            Ok(None) => {}
            Err(_) => return -1,
        }
        if stop_flag.load(Ordering::Relaxed) {
            let pid = child.id();
            #[cfg(target_os = "linux")]
            let _ = send_signal(pid, SIGTERM);
            #[cfg(not(target_os = "linux"))]
            {
                let _ = pid;
                let _ = child.kill();
            }

            for _ in 0..20 {
                match child.try_wait() {
                    Ok(Some(status)) => return status.code().unwrap_or(-1),
                    Ok(None) => thread::sleep(Duration::from_millis(100)),
                    Err(_) => return -1,
                }
            }
            let _ = child.kill();
            return child.wait().map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);
        }
        thread::sleep(Duration::from_millis(200));
    }
}

// ---- V3.3.0 4D-2：统一零周期唤醒等待（epoll: netlink uevent + inotify(conf) + stop_pipe）----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WaitStep {
    Plugged,
    ConfigChanged,
    Stopped,
    /// 事件等待器不可用/出错：调用方本次回落 legacy 子进程路径，`i32` 沿用 wait 退出码语义。
    Failed(i32),
}

/// 纯函数：legacy `menghua_core wait` 退出码 → 统一结果（6 = 配置变更，子进程侧预留）。
pub(crate) fn map_wait_rc(rc: i32, stopped: bool) -> WaitStep {
    if stopped {
        WaitStep::Stopped
    } else if rc == 0 {
        WaitStep::Plugged
    } else if rc == 6 {
        WaitStep::ConfigChanged
    } else {
        WaitStep::Failed(rc)
    }
}

/// Legacy 等待路径：派生 `menghua_core wait` 子进程并写 `.wait.pid`（原 200ms 轮询实现）。
/// 仅在事件等待器不可用（或非 Linux 平台）时使用，行为与 V3.3.0 之前完全一致。
fn legacy_wait_for_plug(env: &SysEnv, self_exe: &Path, log_path: &Path) -> i32 {
    let wait_err = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .map(Stdio::from)
        .unwrap_or_else(|_| Stdio::null());
    let wait_pid_file = env.wait_pid_file();
    match Command::new(self_exe)
        .arg("wait")
        .env("MODDIR", &env.mod_dir)
        .env("USB_ONLINE_FILE", &env.usb_online_file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(wait_err)
        .spawn()
    {
        Ok(mut child) => {
            let _ = write_atomic(&wait_pid_file, &format!("{}\n", child.id()), 0o644, false);
            let rc = wait_child_interruptible(&mut child, &SVC_STOP);
            let _ = fs::remove_file(&wait_pid_file);
            rc
        }
        Err(_) => {
            let _ = fs::remove_file(&wait_pid_file);
            wait_for_charger(&env.usb_online_file, true)
        }
    }
}

#[cfg(target_os = "linux")]
struct LinuxPlugWaiter {
    /// 字段顺序即 drop 顺序：先丢弃 waiter（借用了 stop 的读端），再关闭 self-pipe。
    waiter: Option<crate::event_wait::EventWaiter>,
    /// 进程级 self-pipe：创建一次、整个守护生命周期内不重建。
    stop: Option<crate::event_wait::StopPipe>,
    /// `Some(watch_netlink)` = 当前等待器已注册的模式。
    mode: Option<bool>,
    /// 当前等待器绑定的配置文件路径（旧名迁移到新名时自动重建 inotify）。
    watched_conf: Option<PathBuf>,
    /// 失败码去重：同一种降级只记一次日志，避免 30s 刷屏。
    last_fail: Option<i32>,
}

#[cfg(target_os = "linux")]
impl LinuxPlugWaiter {
    fn new() -> Self {
        let stop = match crate::event_wait::StopPipe::new() {
            Ok(s) => {
                s.arm();
                Some(s)
            }
            Err(_) => None,
        };
        LinuxPlugWaiter {
            waiter: None,
            stop,
            mode: None,
            watched_conf: None,
            last_fail: None,
        }
    }

    /// 保证等待器与「是否监听 netlink」模式及当前配置读取路径一致；变化时重建（旧 fd 随 Drop 关闭）。
    fn ensure(&mut self, env: &SysEnv, watch_netlink: bool) -> Result<(), i32> {
        let Some(stop_rd) = self.stop.as_ref().map(|s| s.read_fd()) else {
            return Err(5);
        };
        let conf_path = env.conf_read_path();
        if self.waiter.is_some()
            && self.mode == Some(watch_netlink)
            && self.watched_conf.as_deref() == Some(conf_path.as_path())
        {
            return Ok(());
        }
        self.waiter = None;
        self.mode = None;
        self.watched_conf = None;
        let w = crate::event_wait::EventWaiter::new(
            stop_rd,
            &conf_path,
            &env.usb_online_file,
            watch_netlink,
        )?;
        self.waiter = Some(w);
        self.mode = Some(watch_netlink);
        self.watched_conf = Some(conf_path);
        Ok(())
    }

    fn wait(
        &mut self,
        env: &SysEnv,
        conf_fp: &Option<crate::event_wait::ConfFingerprint>,
        watch_netlink: bool,
        log_path: &Path,
    ) -> WaitStep {
        if SVC_STOP.load(Ordering::Relaxed) {
            return WaitStep::Stopped;
        }
        if let Err(code) = self.ensure(env, watch_netlink) {
            if self.last_fail != Some(code) {
                append_log(
                    log_path,
                    &format!("EVENT_WAITER_FALLBACK rc={} -> legacy wait child path", code),
                );
                self.last_fail = Some(code);
            }
            return WaitStep::Failed(code);
        }
        self.last_fail = None;
        let Some(w) = self.waiter.as_ref() else {
            return WaitStep::Failed(5);
        };
        match w.wait(conf_fp, &SVC_STOP) {
            crate::event_wait::WaitWakeReason::Plugged => WaitStep::Plugged,
            crate::event_wait::WaitWakeReason::ConfigChanged => WaitStep::ConfigChanged,
            crate::event_wait::WaitWakeReason::Stopped => WaitStep::Stopped,
            crate::event_wait::WaitWakeReason::Fatal(code) => {
                // 丢弃等待器，下次按当前模式重建；本次回落 legacy。
                self.waiter = None;
                WaitStep::Failed(code)
            }
        }
    }
}

struct PlugWaiter {
    #[cfg(target_os = "linux")]
    inner: LinuxPlugWaiter,
}

impl PlugWaiter {
    fn new() -> Self {
        #[cfg(target_os = "linux")]
        {
            PlugWaiter {
                inner: LinuxPlugWaiter::new(),
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            PlugWaiter {}
        }
    }

    fn wait(
        &mut self,
        env: &SysEnv,
        conf_fp: &Option<crate::event_wait::ConfFingerprint>,
        watch_netlink: bool,
        log_path: &Path,
    ) -> WaitStep {
        #[cfg(target_os = "linux")]
        {
            self.inner.wait(env, conf_fp, watch_netlink, log_path)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (env, conf_fp, watch_netlink, log_path);
            WaitStep::Failed(2)
        }
    }
}

fn append_log(log_path: &Path, msg: &str) {
    if let Some(p) = log_path.parent() {
        let _ = fs::create_dir_all(p);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log_path) {
        let _ = writeln!(f, "[{}] {}", format_ymd_hms(), msg);
    }
}

fn rotate_log(log_path: &Path) {
    let prev_legacy = PathBuf::from(format!("{}.prev", log_path.display()));
    let _ = fs::remove_file(prev_legacy);
    if log_path.is_file() {
        for idx in (2..=KEEP_LOG).rev() {
            let src = PathBuf::from(format!("{}.{}", log_path.display(), idx - 1));
            let dst = PathBuf::from(format!("{}.{}", log_path.display(), idx));
            if src.is_file() {
                let _ = fs::rename(&src, &dst);
            }
        }
        let dst1 = PathBuf::from(format!("{}.1", log_path.display()));
        let _ = fs::rename(log_path, dst1);
    }
}

fn rotate_log_if_large(log_path: &Path) {
    if let Ok(meta) = fs::metadata(log_path) {
        if meta.len() >= LOG_MAX_BYTES {
            let sz = meta.len();
            rotate_log(log_path);
            append_log(
                log_path,
                &format!(
                    "log rotated (size={}B >= {}B, keep 3 copies)",
                    sz, LOG_MAX_BYTES
                ),
            );
        }
    }
}

/// Build an insmod crash-guard signature from (ko_size, ko_mtime, kernel_osrelease).
pub fn ko_guard_signature(ko_path: &Path, osrel: &str) -> String {
    let ko_meta = fs::metadata(ko_path).ok();
    let ko_len = ko_meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let ko_mtime = ko_meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{}:{}:{}", ko_len, ko_mtime, osrel.trim())
}

/// Returns true if a previous boot panicked inside insmod for this exact (ko + kernel) signature.
pub fn should_skip_insmod(guard_file: &Path, sig: &str) -> bool {
    if sig.is_empty() {
        return false;
    }
    read_trimmed(guard_file)
        .map(|prev| !prev.is_empty() && prev == sig)
        .unwrap_or(false)
}

/// IDEA-05：`insmod` 失败归因（`HOOK_FAIL_REASON` 取值之一）。
pub fn classify_insmod_failure(stderr: &str) -> &'static str {
    let s = stderr.to_ascii_lowercase();
    if s.contains("avc: denied")
        || s.contains("permission denied")
        || s.contains("selinux")
        || s.contains("operation not permitted")
    {
        "selinux_denied"
    } else if s.contains("invalid module format")
        || s.contains("version magic")
        || s.contains("disagrees about version")
        || s.contains("no symbol version")
        || s.contains("exec format error")
    {
        "vermagic_crc_mismatch"
    } else {
        "kprobe_register_failed"
    }
}

fn sanitize_single_line(raw: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut prev_space = true;
    for ch in raw.chars() {
        let c = if ch == '\r' || ch == '\n' || ch == '\t' || ch.is_control() {
            ' '
        } else {
            ch
        };
        if c == ' ' {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(c);
            prev_space = false;
        }
        if out.chars().count() >= max_chars {
            break;
        }
    }
    out.trim().to_string()
}

fn is_sensitive_dmesg_line(line: &str) -> bool {
    let low = line.to_ascii_lowercase();
    low.contains("command line:") || low.contains("serialno=") || low.contains("androidboot.")
}

fn extract_after_token<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
    let idx = line.find(marker)?;
    let rest = line[idx + marker.len()..].trim_start();
    let tok = rest.split_whitespace().next()?;
    let cleaned = tok.trim_matches(|c: char| matches!(c, ':' | ',' | ';' | '(' | ')' | '\'' | '"'));
    (!cleaned.is_empty()).then_some(cleaned)
}

/// Pure classifier mapping `insmod` stderr + kernel `dmesg` tail into `(code, human_reason)`.
/// Inspects sanitized `cvchg`-related `dmesg` tail lines first, then falls back to `stderr`.
pub(crate) fn classify_insmod_error(
    stderr: &str,
    dmesg_tail: &str,
    osrel: &str,
) -> (&'static str, String) {
    let all_clean: Vec<&str> = dmesg_tail
        .lines()
        .filter(|l| !is_sensitive_dmesg_line(l))
        .collect();
    let has_cvchg = all_clean
        .iter()
        .any(|l| l.to_ascii_lowercase().contains("cvchg"));
    let mut dm_lines: Vec<&str> = Vec::new();
    if has_cvchg {
        for (idx, line) in all_clean.iter().enumerate() {
            let is_cvchg = line.to_ascii_lowercase().contains("cvchg");
            let is_adj_prot = line.contains("Protected symbol:")
                && ((idx > 0 && all_clean[idx - 1].to_ascii_lowercase().contains("cvchg"))
                    || (idx + 1 < all_clean.len()
                        && all_clean[idx + 1].to_ascii_lowercase().contains("cvchg")));
            if is_cvchg || is_adj_prot {
                dm_lines.push(line);
            }
        }
        if dm_lines.len() > 16 {
            dm_lines.drain(0..dm_lines.len() - 16);
        }
    }

    let osrel_clean = sanitize_single_line(osrel, 64);
    let kern_tag = if osrel_clean.is_empty() {
        "unknown"
    } else {
        osrel_clean.as_str()
    };

    if dm_lines
        .iter()
        .any(|l| l.contains("disagrees about version of symbol module_layout"))
    {
        return (
            "kmi_layout_mismatch",
            format!(
                "module_layout CRC mismatch (KMI/kernel tree mismatch, kernel={})",
                kern_tag
            ),
        );
    }

    if dm_lines
        .iter()
        .any(|l| l.contains("Protected symbol:") || l.contains("Unknown symbol"))
    {
        let mut unknown_syms: BTreeSet<&str> = BTreeSet::new();
        let mut protected_syms: BTreeSet<&str> = BTreeSet::new();
        for line in &dm_lines {
            if let Some(sym) = extract_after_token(line, "Unknown symbol ") {
                if unknown_syms.len() < 8 {
                    unknown_syms.insert(sym);
                }
            }
            if let Some(sym) = extract_after_token(line, "Protected symbol:") {
                if protected_syms.len() < 8 {
                    protected_syms.insert(sym);
                }
            }
        }
        let mut parts = Vec::new();
        if !protected_syms.is_empty() {
            let joined: Vec<&str> = protected_syms.into_iter().collect();
            parts.push(format!("protected=[{}]", joined.join(",")));
        }
        if !unknown_syms.is_empty() {
            let joined: Vec<&str> = unknown_syms.into_iter().collect();
            parts.push(format!("unknown=[{}]", joined.join(",")));
        }
        let detail = if parts.is_empty() {
            "missing or protected kernel symbol (see dmesg)".to_string()
        } else {
            format!("non-KMI symbol unavailable ({})", parts.join(" "))
        };
        return (
            "missing_or_protected_symbol",
            sanitize_single_line(&detail, 200),
        );
    }

    if let Some(vm_line) = dm_lines.iter().rev().find(|l| l.contains("version magic")) {
        let snippet = sanitize_single_line(vm_line, 120);
        return (
            "vermagic_mismatch",
            sanitize_single_line(
                &format!("vermagic mismatch (kernel={}; {})", kern_tag, snippet),
                200,
            ),
        );
    }

    if dm_lines
        .iter()
        .any(|l| l.contains("disagrees about version of symbol"))
    {
        let mut syms: BTreeSet<&str> = BTreeSet::new();
        for line in &dm_lines {
            if let Some(sym) = extract_after_token(line, "disagrees about version of symbol ") {
                if syms.len() < 6 {
                    syms.insert(sym);
                }
            }
        }
        let detail = if syms.is_empty() {
            format!(
                "symbol CRC mismatch (page size or kernel tree mismatch, kernel={})",
                kern_tag
            )
        } else {
            let joined: Vec<&str> = syms.into_iter().collect();
            format!(
                "symbol CRC mismatch ([{}], page size or kernel tree mismatch, kernel={})",
                joined.join(","),
                kern_tag
            )
        };
        return ("symbol_crc_mismatch", sanitize_single_line(&detail, 200));
    }

    let stderr_low = stderr.to_ascii_lowercase();
    if stderr_low.contains("exec format error") || stderr_low.contains("invalid module format") {
        return (
            "invalid_format",
            format!(
                "invalid module format / Exec format error (likely 4K/16K page size mismatch, kernel={})",
                kern_tag
            ),
        );
    }
    if stderr_low.contains("permission denied") || stderr_low.contains("required key not available")
    {
        return (
            "permission_or_sig",
            "kernel rejected module load (permission, signature, or protected symbol)".to_string(),
        );
    }
    if stderr_low.contains("file exists") {
        return (
            "already_loaded",
            "cvchg kernel module is already loaded".to_string(),
        );
    }

    let clean_err = sanitize_single_line(stderr, 160);
    if clean_err.is_empty() {
        (
            "unknown",
            "insmod failed with no stderr output (check dmesg)".to_string(),
        )
    } else {
        ("unknown", clean_err)
    }
}

fn read_dmesg_cvchg_tail() -> String {
    let dmesg_cmd = find_cmd("dmesg");
    let Ok(out) = Command::new(&dmesg_cmd).output() else {
        return String::new();
    };
    if !out.status.success() {
        return String::new();
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = raw.lines().collect();
    let mut matched: Vec<&str> = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        if is_sensitive_dmesg_line(line) {
            continue;
        }
        let is_cvchg = line.to_ascii_lowercase().contains("cvchg");
        let is_adj_prot = line.contains("Protected symbol:")
            && ((idx > 0 && lines[idx - 1].to_ascii_lowercase().contains("cvchg"))
                || (idx + 1 < lines.len()
                    && lines[idx + 1].to_ascii_lowercase().contains("cvchg")));
        if is_cvchg || is_adj_prot {
            matched.push(line);
        }
    }
    let start = matched.len().saturating_sub(16);
    let mut buf = String::new();
    for l in &matched[start..] {
        if buf.len() + l.len() + 1 > 4096 {
            break;
        }
        buf.push_str(l);
        buf.push('\n');
    }
    buf
}

pub(crate) fn record_ko_last_err(env: &SysEnv, code: &str, reason: &str) {
    let line = sanitize_single_line(&format!("{}: {}", code, reason), 240);
    let _ = write_atomic(
        &env.ko_last_err_file(),
        &format!("{}\n", line),
        0o644,
        false,
    );
}

pub(crate) fn clear_ko_last_err(env: &SysEnv) {
    let _ = fs::remove_file(env.ko_last_err_file());
}

/// Tighten `/sys/module/cvchg` and `/sys/module/cvchg/parameters` permissions to `0700`
/// so non-root apps cannot enumerate or stat kernel hook parameters.
pub(crate) fn harden_ko_sysfs_dir(env: &SysEnv) {
    if env.dry_run {
        return;
    }
    if env.cvchg_param_dir.is_dir() {
        chmod_mode(&env.cvchg_param_dir, 0o700);
        if env.cvchg_param_dir.file_name().and_then(|n| n.to_str()) == Some("parameters") {
            if let Some(mod_dir) = env.cvchg_param_dir.parent() {
                if mod_dir.is_dir() {
                    chmod_mode(mod_dir, 0o700);
                }
            }
        }
    }
}

/// IDEA-05：KMI 门禁决策。`Some(reason)` = 拒绝盲插 `.ko` 并降级纯用户态。
pub fn kmi_gate_decision(kmi_status: &str, insmod_pending: bool) -> Option<&'static str> {
    if insmod_pending {
        return Some("insmod_pending_guard");
    }
    match kmi_status {
        "ok" => None,
        "uname_spoof_suspect" => Some("susfs_uname_spoof"),
        "nonstandard_kmi" | "unknown" => Some("nonstandard_kmi"),
        _ => Some("nonstandard_kmi"),
    }
}

/// 解容双电压安全应用与 50mV 低压守卫已收口到 `uv_unlock`；此处保留兼容导出。
pub use crate::uv_unlock::{sync_shutdown_voltage, sync_shutdown_voltage_with_opts};

fn run_insmod(path: &Path) -> (i32, String) {
    match Command::new(find_cmd("insmod")).arg(path).output() {
        Ok(o) => (
            o.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&o.stderr).to_string(),
        ),
        Err(e) => (-1, e.to_string()),
    }
}

fn read_build_display_id() -> String {
    Command::new(find_cmd("getprop"))
        .arg("ro.build.display.id")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum KoLoadPlan {
    AlreadyCurrent(i64),
    HotReplace {
        loaded_abi: Option<i64>,
        selection: KoSelection,
    },
    FreshLoad(KoSelection),
    KeepStale {
        loaded_abi: Option<i64>,
        reason: &'static str,
    },
}

/// Decide whether to keep, hot-replace (`rmmod` + `insmod`), or fresh-load `cvchg.ko`.
/// Hot-replace only runs when an older/ABI-mismatched `.ko` is resident (e.g. after soft reboot),
/// no controller is actively running, a matching `.ko` exists on disk, and the crash-loop guard
/// has not blocked that candidate.
pub(crate) fn plan_ko_load(env: &SysEnv, osrel: &str, ctl_running: bool) -> KoLoadPlan {
    let sel = select_ko_for_kernel(&env.mod_dir, osrel);
    if !cvchg_loaded(env) {
        return KoLoadPlan::FreshLoad(sel);
    }
    let loaded = loaded_ko_abi(env);
    if loaded == Some(EXPECTED_KO_ABI) {
        return KoLoadPlan::AlreadyCurrent(EXPECTED_KO_ABI);
    }
    if ctl_running {
        return KoLoadPlan::KeepStale {
            loaded_abi: loaded,
            reason: "controller_running",
        };
    }
    let ko_path = match &sel {
        KoSelection::MatchedKmi { path, .. } | KoSelection::LegacyFallback { path } => path,
        KoSelection::MajorMismatch { .. } | KoSelection::NoneAvailable { .. } => {
            return KoLoadPlan::KeepStale {
                loaded_abi: loaded,
                reason: "no_replacement_ko",
            };
        }
    };
    let ko_sig = ko_guard_signature(ko_path, osrel);
    if should_skip_insmod(&env.ko_guard_file(), &ko_sig) {
        return KoLoadPlan::KeepStale {
            loaded_abi: loaded,
            reason: "insmod_guard",
        };
    }
    KoLoadPlan::HotReplace {
        loaded_abi: loaded,
        selection: sel,
    }
}

fn try_rmmod_cvchg(env: &SysEnv, log_path: &Path) -> bool {
    // V3.3.0 4G（A05）：同名模块归属核验，绝不卸载无本模块参数特征的第三方 cvchg。
    if !crate::sys::cvchg_module_owned(env) {
        append_log(
            log_path,
            "cvchg rmmod skipped: module parameters lack our signature (foreign same-name module)",
        );
        return false;
    }
    let rmmod_cmd = find_cmd("rmmod");
    for attempt in 0..2 {
        let out = Command::new(&rmmod_cmd).arg("cvchg").output();
        match out {
            Ok(o) => {
                let err = String::from_utf8_lossy(&o.stderr);
                if !err.trim().is_empty() {
                    append_log(log_path, &format!("rmmod stderr: {}", err.trim()));
                }
            }
            Err(e) => {
                append_log(log_path, &format!("rmmod exec error: {}", e));
            }
        }
        if !cvchg_loaded(env) {
            return true;
        }
        if attempt == 0 {
            thread::sleep(Duration::from_millis(500));
        }
    }
    !cvchg_loaded(env)
}

pub(crate) fn insmod_selected_ko(
    env: &SysEnv,
    log_path: &Path,
    osrel: &str,
    sel: KoSelection,
) -> &'static str {
    let ko_guard = env.ko_guard_file();
    match sel {
        KoSelection::MatchedKmi { path, kmi } => {
            let ko_sig = ko_guard_signature(&path, osrel);
            if should_skip_insmod(&ko_guard, &ko_sig) {
                append_log(
                    log_path,
                    &format!(
                        "skipping insmod {} (kmi={}): previous boot did not return from insmod ({}); running in userspace-only mode",
                        path.display(),
                        kmi,
                        ko_sig
                    ),
                );
                return "insmod_pending_guard";
            }
            if let Ok(mut f) = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&ko_guard)
            {
                let _ = writeln!(f, "{}", ko_sig);
                let _ = f.sync_all();
            }
            let (rc, err) = run_insmod(&path);
            if !err.trim().is_empty() {
                append_log(log_path, &format!("insmod stderr: {}", err.trim()));
            }
            let _ = fs::remove_file(&ko_guard);
            append_log(
                log_path,
                &format!("insmod {} (kmi={}) rc={}", path.display(), kmi, rc),
            );
            if rc == 0 {
                clear_ko_last_err(env);
                harden_ko_sysfs_dir(env);
                "none"
            } else {
                let dmesg_tail = read_dmesg_cvchg_tail();
                let (code, reason) = classify_insmod_error(&err, &dmesg_tail, osrel);
                append_log(
                    log_path,
                    &format!("insmod failed code={} reason={}", code, reason),
                );
                record_ko_last_err(env, code, &reason);
                classify_insmod_failure(&err)
            }
        }
        KoSelection::LegacyFallback { path } => {
            let ko_sig = ko_guard_signature(&path, osrel);
            if should_skip_insmod(&ko_guard, &ko_sig) {
                append_log(
                    log_path,
                    &format!(
                        "skipping insmod cvchg.ko: previous boot did not return from insmod ({}); running in userspace-only mode (delete {} or update module/kernel to retry)",
                        ko_sig,
                        ko_guard.display()
                    ),
                );
                return "insmod_pending_guard";
            }
            if let Ok(mut f) = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&ko_guard)
            {
                let _ = writeln!(f, "{}", ko_sig);
                let _ = f.sync_all();
            }
            let (rc, err) = run_insmod(&path);
            if !err.trim().is_empty() {
                append_log(log_path, &format!("insmod stderr: {}", err.trim()));
            }
            let _ = fs::remove_file(&ko_guard);
            append_log(log_path, &format!("insmod cvchg.ko rc={}", rc));
            if rc == 0 {
                clear_ko_last_err(env);
                harden_ko_sysfs_dir(env);
                "none"
            } else {
                let dmesg_tail = read_dmesg_cvchg_tail();
                let (code, reason) = classify_insmod_error(&err, &dmesg_tail, osrel);
                append_log(
                    log_path,
                    &format!("insmod failed code={} reason={}", code, reason),
                );
                record_ko_last_err(env, code, &reason);
                classify_insmod_failure(&err)
            }
        }
        KoSelection::MajorMismatch {
            path,
            ko_ver,
            kernel_ver,
        } => {
            let _ = fs::remove_file(&ko_guard);
            append_log(
                log_path,
                &format!(
                    "skipping {} due to kernel major.minor mismatch (ko={} vs kernel={}); running in userspace-only mode",
                    path.display(),
                    ko_ver,
                    kernel_ver
                ),
            );
            "ko_not_available"
        }
        KoSelection::NoneAvailable { kmi } => {
            let _ = fs::remove_file(&ko_guard);
            append_log(
                log_path,
                &format!(
                    "no matching cvchg ko for kmi={} (osrel={}); userspace-only mode active",
                    kmi.as_deref().unwrap_or("unknown"),
                    osrel
                ),
            );
            "ko_not_available"
        }
    }
}

fn service_clear_hooks(env: &SysEnv) {
    clear_kernel_hooks(env);
    shell_temp_inject_clear(env);
}

fn controller_running(env: &SysEnv) -> bool {
    let pids = find_module_pids(env);
    if pids.ctl_pid != 0 && pid_alive(pids.ctl_pid) {
        return true;
    }
    let md = env.mod_dir.to_string_lossy();
    let pid_file = env.cvchg_lock_dir().join("pid");
    if let Some(s) = read_trimmed(&pid_file) {
        if let Ok(p) = s.parse::<u32>() {
            if pid_alive(p) {
                // 空 cmdline（如内核线程复用了旧 PID）绝非 menghua_core run。
                if let Some(argv) = read_proc_argv(p) {
                    if classify_module_argv(&md, &argv) == Some("run") {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn clean_stale_cvchg_lock(env: &SysEnv) {
    if !controller_running(env) {
        let _ = fs::remove_dir_all(env.cvchg_lock_dir());
    }
}

/// 看门狗状态机（旧版，保留单测兼容）：10 分钟内连续 3 次异常退出（非 0 / 非 42）触发熔断。
/// 返回 `(new_streak, new_last_ts, trip)`。
#[cfg(test)]
pub fn watchdog_next(streak: i64, last_ts: i64, now: i64, rc: i32) -> (i64, i64, bool) {
    let mut s = streak;
    let mut ts = last_ts;
    if now > 0 && rc != 0 && rc != 42 {
        if ts > 0 && now - ts <= 600 {
            s += 1;
        } else {
            s = 1;
        }
        ts = now;
    } else {
        s = 0;
    }
    (s, ts, s >= 3)
}

/// V3.3.0 4F（B03）：维护最近 3 次异常退出单调时间戳，仅当 3 次首尾总跨度 `<= 600s` 时触发。
/// 正常退出（`rc == 0` 或 `42`）清空窗口。返回 `(window_len, trip)`。
pub fn watchdog_window(exits: &mut Vec<i64>, now: i64, rc: i32) -> (usize, bool) {
    if now > 0 && rc != 0 && rc != 42 {
        exits.push(now);
        if exits.len() > 3 {
            let n = exits.len() - 3;
            exits.drain(0..n);
        }
    } else {
        exits.clear();
    }
    let trip = exits.len() == 3 && exits[2].saturating_sub(exits[0]) <= 600;
    (exits.len(), trip)
}

fn is_failsafe_latched(env: &SysEnv) -> bool {
    read_trimmed(&env.vot_dir.join("CHG_DISABLE/force_active")).as_deref() == Some("1")
        && read_trimmed(&env.vot_dir.join("CHG_DISABLE/force_val")).as_deref() == Some("1")
}

struct ServiceLock {
    dir: PathBuf,
    pid: u32,
}

impl ServiceLock {
    fn acquire(env: &SysEnv) -> Option<Self> {
        let dir = env.service_lock_dir();
        let my_pid = std::process::id();
        if other_service_running(env) {
            return None;
        }
        if let Some(p) = dir.parent() {
            let _ = fs::create_dir_all(p);
        }
        let pid_file = dir.join("pid");
        for _ in 0..3 {
            if fs::create_dir(&dir).is_ok() {
                let _ = fs::write(&pid_file, format!("{}\n", my_pid));
                thread::sleep(Duration::from_millis(200));
                if read_trimmed(&pid_file).as_deref() == Some(&my_pid.to_string())
                    && !other_service_running(env)
                {
                    return Some(Self { dir, pid: my_pid });
                }
                if read_trimmed(&pid_file).as_deref() == Some(&my_pid.to_string()) {
                    let _ = fs::remove_dir_all(&dir);
                }
                return None;
            }
            let mut opid = String::new();
            for _ in 0..4 {
                if let Some(v) = read_trimmed(&pid_file) {
                    if !v.is_empty() {
                        opid = v;
                        break;
                    }
                }
                thread::sleep(Duration::from_millis(200));
            }
            if let Ok(p) = opid.parse::<u32>() {
                if pid_alive(p) {
                    let md = env.mod_dir.to_string_lossy();
                    // V3.6.0 MHT-P1-13：严禁用 `?` 在空 cmdline（内核线程复用旧 PID）时提前退出守护；
                    // 仅确认存活进程确为本模块 `service` 角色才视为锁被有效持有。
                    if let Some(argv) = read_proc_argv(p) {
                        if classify_module_argv(&md, &argv) == Some("service") {
                            return None;
                        }
                    }
                }
            }
            let stale = PathBuf::from(format!("{}.stale.{}", dir.display(), my_pid));
            if fs::rename(&dir, &stale).is_ok() {
                let _ = fs::remove_dir_all(&stale);
            }
        }
        None
    }
}

impl Drop for ServiceLock {
    fn drop(&mut self) {
        let pid_file = self.dir.join("pid");
        if read_trimmed(&pid_file).as_deref() == Some(&self.pid.to_string()) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }
}

/// Pre-arm kernel `svooc_init_cap_ma` before USB plug-in so AP VOOCPHY unlocks the
/// first `ASK_CURRENT_LEVEL` handshake ceiling (auto-cleared to 0 on ADSP or when SVOOC/VOOC
/// is disabled; callers such as `service_sync_lifecycle`/`run_service`/`webui` guard `!ht_hold`).
pub(crate) fn sync_svooc_init_cap_for(env: &SysEnv, cfg: &Config, policy: &DevicePolicy) -> bool {
    if env.dry_run {
        return true;
    }
    let p = env.cvchg_param_dir.join("svooc_init_cap_ma");
    if !p.exists() {
        return true;
    }
    if crate::control::svooc_canary_tripped(env) {
        return true;
    }
    let caps = PlatformCaps::probe(env);
    let target_ma = crate::power::desired_svooc_init_cap_ma(
        cfg.svooc_cv_enable,
        cfg.vooc_enable,
        caps.has_ap_voocphy,
        cfg.svooc_cap_max,
        policy.svooc_cap_max().0,
    );
    crate::sys::cv_set(env, "svooc_init_cap_ma", &target_ma.to_string())
}

pub(crate) fn apply_protocol_modes(env: &SysEnv, log_path: &Path) -> Config {
    let (mut cfg, policy) = load_config_and_policy(env);
    if !cfg.enforce_protocol_safety() {
        append_log(log_path, "ALL_PROTOCOLS_DISABLED fail-closed -> PPS_ENABLE=1");
    }
    let preset = crate::proto_preset::proto_preset_read(env);
    let raw = crate::proto_preset::resolve_effective_proto_switches(&cfg, preset);
    let online = read_trimmed(&env.usb_online_file).as_deref() == Some("1");
    let cur_ct = if online {
        read_battery_log(env)
            .filter(|b| b.wired_online == 1 && b.charge_type > 0)
            .map(|b| b.charge_type)
    } else {
        None
    };
    let ((u, v, p), deferred) =
        crate::proto_preset::defer_online_conflict_proto(online, preset, cur_ct, raw);
    if let Some(node) = deferred {
        append_log(
            log_path,
            &format!(
                "BOOT_ONLINE_PROTO_DEFER cur_type={} -> defer {} until unplug",
                cur_ct.unwrap_or(0),
                node
            ),
        );
    }
    let _ = sync_protocol_disables(env, u, v, p);
    let _ = sync_plc_force_buck(env, cfg.bypass_force_buck == 1);
    let _ = sync_svooc_init_cap_for(env, &cfg, &policy);
    cfg
}

/// 拔线防抖满 4s 后清除运行态临时标记；若协议互斥预设存在，立即按配置回写硬件协议禁用节点。
pub(crate) fn clear_unplug_runtime_state(env: &SysEnv, log_path: &Path) -> bool {
    let temp_path = env.temp_full_file();
    if temp_path.is_file() {
        let _ = fs::remove_file(&temp_path);
        append_log(log_path, "TEMP_FULL_ONCE cleared after >=4000ms unplug");
    }
    let preset_path = env.proto_preset_file();
    if !preset_path.is_file() {
        return false;
    }
    let preset = crate::proto_preset::proto_preset_read(env);
    let _ = fs::remove_file(&preset_path);
    append_log(
        log_path,
        &format!(
            "PROTO_PRESET cleared after >=4000ms unplug (was {})",
            preset.as_str()
        ),
    );
    if ht_hold_exists(env) {
        append_log(log_path, "PROTO_PRESET restore deferred (high-temp hold)");
        return false;
    }
    let (cfg, _) = load_config_and_policy(env);
    let (u, v, p) = crate::proto_preset::resolve_effective_proto_switches(
        &cfg,
        crate::proto_preset::ProtoPreset::Auto,
    );
    let ok = sync_protocol_disables(env, u, v, p);
    append_log(
        log_path,
        &format!(
            "PROTO_PRESET restore sync_protocol_disables ok={} switches={}/{}/{}",
            ok, u, v, p
        ),
    );
    ok
}

/// V3.3.0 4G（A03）：生命周期同步结果显式枚举，调用方不得把 `Disabled` 当作高温继续启动控制器。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LifecycleSync {
    Ready,
    Disabled,
    HighTempHold,
}

pub(crate) fn service_sync_lifecycle(
    env: &SysEnv,
    log_path: &Path,
    force_clear: bool,
) -> (LifecycleSync, Config) {
    let (cfg, policy) = load_config_and_policy(env);
    // V3.3.0 4F（A03）：充电接管总开关关闭时只清理本模块钩子与强控票，绝不调用 apply_protocol_modes。
    if cfg.charge_enable == 0 {
        service_clear_hooks(env);
        let _ = sync_plc_force_buck(env, false);
        clear_all_forces(env, false);
        return (LifecycleSync::Disabled, cfg);
    }
    let batt = read_battery_log(env);
    let bt = batt.as_ref().map(|b| b.batt_temp);
    let active_ct = batt.as_ref().map(|b| b.charge_type).filter(|&ct| ct > 0);
    let tb = read_effective_temp_bounds(env, &cfg, &policy, active_ct);
    if ht_hold_is_active(env, bt, tb.engage_max.0, tb.engage_resume.0) {
        if let Some(t) = bt {
            if t >= tb.engage_max.0 {
                if !ht_hold_exists(env) {
                    append_log(
                        log_path,
                        &format!(
                            "HIGH_TEMP_HOLD_SERVICE temp={} >= {} -> stock",
                            t, tb.engage_max.0
                        ),
                    );
                }
                ht_hold_set(env);
            }
        }
        service_clear_hooks(env);
        let _ = sync_plc_force_buck(env, false);
        clear_all_forces(env, false);
        return (LifecycleSync::HighTempHold, cfg);
    }
    if ht_hold_exists(env) {
        ht_hold_clear(env);
        append_log(
            log_path,
            &format!(
                "HIGH_TEMP_RESUME_SERVICE temp={} <= {}",
                bt.map(|v| v.to_string()).unwrap_or_else(|| "NA".into()),
                tb.engage_resume.0
            ),
        );
    }
    if force_clear {
        clear_control_forces(env, false);
    }
    let cfg = apply_protocol_modes(env, log_path);
    (LifecycleSync::Ready, cfg)
}

/// V3.3.0 4G（A03）：真正拉起控制器前的最终门禁（插线且总开关开启）。
pub(crate) fn controller_start_allowed(usb_online: bool, charge_enable: u8) -> bool {
    usb_online && charge_enable == 1
}

pub fn run_service_daemon(env: SysEnv) -> i32 {
    #[cfg(target_os = "linux")]
    unsafe {
        let _ = setsid();
        signal(SIGHUP, SIG_IGN);
        signal(SIGPIPE, SIG_IGN);
    }
    let self_exe = std::env::current_exe().unwrap_or_else(|_| env.mod_dir.join("bin/cvchg"));
    match Command::new(&self_exe)
        .arg("service")
        .env("MODDIR", &env.mod_dir)
        .env("LOG_DIR", &env.log_dir)
        .env("CONF", &env.conf_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(_) => 0,
        Err(e) => {
            eprintln!("service-daemon spawn failed: {}", e);
            1
        }
    }
}

/// Returns true if `/proc/self/cgroup` shows the process is trapped inside an Android app
/// or non-root cgroup (e.g. `0::/uid_10321/pid_18900`), where closing the Manager/WebUI app
/// triggers `Process.killProcessGroup()` (SIGKILL) or cgroup freezer.
pub fn cgroup_needs_detach(proc_cgroup: &str) -> bool {
    for line in proc_cgroup.lines() {
        let mut parts = line.splitn(3, ':');
        let _id = parts.next();
        let _subsys = parts.next();
        if let Some(path) = parts.next() {
            let p = path.trim();
            if !p.is_empty() && p != "/" {
                return true;
            }
        }
    }
    false
}

/// Escape Android app cgroups (cgroup v2 + v1 freezer/cpu/cpuset/blkio) and reset oom_score_adj
/// so a daemon restarted from WebUI (`ksu.spawn`) survives when the Manager app is swiped away.
fn detach_android_cgroups() -> Option<String> {
    let before = fs::read_to_string("/proc/self/cgroup").ok()?;
    if !cgroup_needs_detach(&before) {
        return None;
    }
    let pid_line = format!("{}\n", std::process::id());
    let mut moved = Vec::new();
    for path in &[
        "/sys/fs/cgroup/cgroup.procs",
        "/dev/freezer/cgroup.procs",
        "/dev/cpuctl/cgroup.procs",
        "/dev/cpuset/cgroup.procs",
        "/dev/blkio/cgroup.procs",
        "/acct/cgroup.procs",
    ] {
        if Path::new(path).exists() && fs::write(path, &pid_line).is_ok() {
            moved.push(*path);
        }
    }
    let _ = fs::write("/proc/self/oom_score_adj", "0\n");
    if moved.is_empty() {
        None
    } else {
        Some(moved.join(","))
    }
}

/// 加载/热替换 `cvchg.ko`（多 KMI 路由 + 崩溃回环保护），返回 hook 失败原因。
fn ensure_ko_loaded(
    env: &SysEnv,
    log_path: &Path,
    osrel: &str,
    kmi_status: &str,
) -> &'static str {
    let ko_guard = env.ko_guard_file();
    if let Some(reason) = kmi_gate_decision(kmi_status, false) {
        append_log(
            log_path,
            &format!(
                "KMI_GATE reject insmod: kmi_status={} reason={} osrel={} (fail-closed userspace-only)",
                kmi_status, reason, osrel
            ),
        );
        return reason;
    }
    match plan_ko_load(env, osrel, controller_running(env)) {
        KoLoadPlan::AlreadyCurrent(abi) => {
            let _ = fs::remove_file(&ko_guard);
            append_log(log_path, &format!("cvchg.ko already loaded (abi={})", abi));
            "none"
        }
        KoLoadPlan::KeepStale { loaded_abi, reason } => {
            append_log(
                log_path,
                &format!(
                    "stale cvchg.ko kept (loaded_abi={:?} want={} reason={})",
                    loaded_abi, EXPECTED_KO_ABI, reason
                ),
            );
            if reason == "insmod_guard" {
                "insmod_pending_guard"
            } else {
                "none"
            }
        }
        KoLoadPlan::HotReplace {
            loaded_abi,
            selection,
        } => {
            service_clear_hooks(env);
            if try_rmmod_cvchg(env, log_path) {
                append_log(
                    log_path,
                    &format!(
                        "stale cvchg.ko unloaded (loaded_abi={:?} -> want={}); hot-loading replacement",
                        loaded_abi, EXPECTED_KO_ABI
                    ),
                );
                insmod_selected_ko(env, log_path, osrel, selection)
            } else {
                append_log(
                    log_path,
                    &format!(
                        "stale cvchg.ko rmmod failed (loaded_abi={:?} want={}); keeping existing ko (full reboot recommended)",
                        loaded_abi, EXPECTED_KO_ABI
                    ),
                );
                "kprobe_register_failed"
            }
        }
        KoLoadPlan::FreshLoad(selection) => insmod_selected_ko(env, log_path, osrel, selection),
    }
}

/// 插拔电瞬间后台唤醒/停止 APK 实时充电通知服务（零常驻，Root `am` 特权跨进程拉起）。
/// 优先探测新壳 `com.menghua.tempo`，未命中时回退旧壳 `com.menghua.ace5pro`；
/// 仅当用户已开启 `live_notify_enabled` 时才执行；短线程 `status()` 完整回收子进程（无僵尸）。
fn notify_charging_service(env: &SysEnv, start: bool) {
    if cfg!(test) || env.dry_run {
        return;
    }
    const CANDIDATES: &[(&str, &str)] = &[
        (
            "/data/data/com.menghua.tempo/shared_prefs/menghua_shell_prefs.xml",
            "com.menghua.tempo/.ChargingNotifyService",
        ),
        (
            "/data/user/0/com.menghua.tempo/shared_prefs/menghua_shell_prefs.xml",
            "com.menghua.tempo/.ChargingNotifyService",
        ),
        (
            "/data/data/com.menghua.ace5pro/shared_prefs/menghua_shell_prefs.xml",
            "com.menghua.ace5pro/.ChargingNotifyService",
        ),
        (
            "/data/user/0/com.menghua.ace5pro/shared_prefs/menghua_shell_prefs.xml",
            "com.menghua.ace5pro/.ChargingNotifyService",
        ),
    ];
    let mut target_cmp: Option<&'static str> = None;
    for &(prefs_path, cmp) in CANDIDATES {
        if let Ok(txt) = fs::read_to_string(prefs_path) {
            let enabled = txt
                .lines()
                .any(|l| l.contains("live_notify_enabled") && l.contains("value=\"true\""));
            if enabled {
                target_cmp = Some(cmp);
            }
            break;
        }
    }
    let Some(cmp) = target_cmp else {
        return;
    };
    let am = find_cmd("am");
    let args: Vec<&'static str> = if start {
        vec!["start-foreground-service", "-n", cmp]
    } else {
        vec!["stopservice", "-n", cmp]
    };
    let _ = thread::spawn(move || {
        let _ = Command::new(am)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
}

pub fn run_service(mut env: SysEnv) -> i32 {
    init_service_process(true);
    let detached_cgroups = detach_android_cgroups();
    let _ = fs::create_dir_all(&env.log_dir);
    let log_path = env.log_file();
    let panic_log = log_path.clone();
    std::panic::set_hook(Box::new(move |info| {
        append_log(&panic_log, &format!("PANIC in service: {}", info));
    }));

    let _lock = match ServiceLock::acquire(&env) {
        Some(l) => l,
        None => {
            append_log(&log_path, "service already running (lock held), exit");
            return 0;
        }
    };

    rotate_log(&log_path);
    append_log(
        &log_path,
        &format!(
            "service boot pid={} MODDIR={}",
            std::process::id(),
            env.mod_dir.display()
        ),
    );
    if let Some(cg) = detached_cgroups {
        append_log(
            &log_path,
            &format!("detached from app cgroup -> root ({})", cg),
        );
    }

    // Wait for Android boot completion
    let getprop_cmd = find_cmd("getprop");
    for _ in 0..120 {
        if SVC_STOP.load(Ordering::Relaxed) {
            return 0;
        }
        match Command::new(&getprop_cmd).arg("sys.boot_completed").output() {
            Ok(o) => {
                if String::from_utf8_lossy(&o.stdout).trim() == "1" {
                    break;
                }
                sleep_stop_aware(2000);
            }
            Err(e) => {
                append_log(
                    &log_path,
                    &format!("getprop unavailable ({}), waiting up to 15s for nodes", e),
                );
                for _ in 0..15 {
                    env.reprobe_candidates();
                    if SVC_STOP.load(Ordering::Relaxed)
                        || (PlatformCaps::probe(&env).is_supported()
                            && env.usb_online_file.is_file())
                    {
                        break;
                    }
                    sleep_stop_aware(1000);
                }
                break;
            }
        }
    }

    // Early boot driver stabilization wait (re-probing candidate sysfs paths each round)
    let uptime_s = read_trimmed(Path::new("/proc/uptime"))
        .and_then(|s| s.split('.').next()?.parse::<u64>().ok())
        .unwrap_or(100);
    if uptime_s < 60 {
        for _ in 0..25 {
            env.reprobe_candidates();
            if SVC_STOP.load(Ordering::Relaxed)
                || (PlatformCaps::probe(&env).is_supported() && env.usb_online_file.is_file())
            {
                break;
            }
            sleep_stop_aware(1000);
        }
        sleep_stop_aware(5000);
    } else {
        for _ in 0..10 {
            env.reprobe_candidates();
            if SVC_STOP.load(Ordering::Relaxed)
                || (PlatformCaps::probe(&env).is_supported() && env.usb_online_file.is_file())
            {
                break;
            }
            sleep_stop_aware(1000);
        }
    }
    if SVC_STOP.load(Ordering::Relaxed) {
        return 0;
    }

    // Final candidate re-probe & post-boot timezone refresh before device resolution and platform gate.
    env.reprobe_candidates();
    refresh_local_tz_offset();
    // 梦华 F3：DTBO 能力缓存必须在最早消费点（DevicePolicy::resolve → probe_dtbo_pps_5a 读它）之前刷新，
    // 否则刷入新 DTBO 后的首次开机会继续沿用旧缓存（3A），策略与控制器都会拿到过期能力。
    let dtbo_caps = dtbo::detect_dtbo_caps(&env);
    let _ = dtbo::write_dtbo_caps(&env, &dtbo_caps);
    append_log(
        &log_path,
        &format!(
            "dtbo detect: pps_5a={} pps_ma={} ufcs_7a={} oc_hz={}",
            dtbo::bool_tri_str(dtbo_caps.pps_5a),
            dtbo_caps.pps_ma,
            dtbo::bool_tri_str(dtbo_caps.ufcs_7a),
            dtbo_caps
                .oc_hz
                .map_or_else(|| "unknown".to_string(), |v| v.to_string()),
        ),
    );
    let caps = PlatformCaps::probe(&env);
    let dev = DevicePolicy::resolve(&env, 0);
    append_log(
        &log_path,
        &format!(
            "service start (Rust / {} {} soc={} kmi={} profile={}) pid={} MODDIR={}",
            dev.model,
            dev.cell_series.as_str(),
            dev.soc_vendor.as_str(),
            dev.kmi_key,
            dev.profile_label,
            std::process::id(),
            env.mod_dir.display()
        ),
    );

    // Fail-closed platform support gate: never take over non-Oplus charging stacks.
    if let Err(reason) = caps.check_support(&env.vot_dir) {
        append_log(
            &log_path,
            &format!(
                "UNSUPPORTED_PLATFORM ({}); exiting cleanly without modifying charging nodes",
                reason
            ),
        );
        return 0;
    }

    // Auto-generate device-calibrated menghua_tempo.conf on first boot ONLY if neither new nor legacy conf exists;
    // if legacy menghua_ace5pro.conf is present, migrate it atomically instead of overwriting user settings.
    if !env.conf_path.is_file() {
        let legacy_conf = env
            .conf_path
            .parent()
            .map(|d| d.join(crate::sys::LEGACY_CONF_FILE));
        let migrated = legacy_conf
            .as_ref()
            .filter(|p| p.is_file())
            .and_then(|p| fs::read_to_string(p).ok())
            .filter(|s| !s.trim().is_empty())
            .is_some_and(|raw| write_atomic(&env.conf_path, &raw, 0o644, true).is_ok());
        if migrated {
            append_log(
                &log_path,
                "migrated legacy menghua_ace5pro.conf -> menghua_tempo.conf on service startup",
            );
        } else if legacy_conf.as_ref().is_some_and(|p| p.is_file()) {
            append_log(
                &log_path,
                "legacy menghua_ace5pro.conf present (read/copy deferred); preserving without default overwrite",
            );
        } else {
            let ok = conf_write_default_for_policy(&env, &dev, false);
            append_log(
                &log_path,
                &format!(
                    "generated initial menghua_tempo.conf (model={} series={} fv={:?} ok={})",
                    dev.model,
                    dev.cell_series.as_str(),
                    dev.factory_fv.map(|v| v.0),
                    ok
                ),
            );
        }
    }

    // 充电接管总开关：必须先于 insmod cvchg.ko 读取，关闭时零踩踏第三方充电模块。
    let (cfg0, policy0) = load_config_and_policy(&env);
    let osrel = read_trimmed(&env.osrelease_file).unwrap_or_default();
    // IDEA-05：uname -r 与 /proc/version 交叉核验；疑似 SuSFS 伪装/非标 KMI 时严禁盲插 .ko。
    let proc_version = fs::read_to_string(&env.proc_version_file).unwrap_or_default();
    let kmi_status = detect_kmi_status(&osrel, &proc_version);
    let mut hook_fail_reason: &'static str = "none";
    if cfg0.charge_enable == 1 {
        // Load kernel helper module with multi-KMI routing, stale-ABI hot-replace & crash-loop guard:
        // 1. Prefer `bin/ko/<kmi>.ko` matching running kernel's GKI KMI;
        // 2. Fallback to legacy `bin/cvchg.ko` only if major.minor matches;
        // 3. If an older `cvchg.ko` (missing `ko_abi` or mismatched ABI) survived soft-reboot,
        //    safely clear hooks, `rmmod cvchg`, and `insmod` the new `.ko`;
        // 4. If a previous boot panicked inside insmod for this exact (size:mtime:osrelease),
        //    skip insmod and degrade safely to userspace-only mode.
        hook_fail_reason = ensure_ko_loaded(&env, &log_path, &osrel, kmi_status);
        env.write_kmi_gate(kmi_status, hook_fail_reason);
        service_clear_hooks(&env);
    } else {
        // V3.4.0 5C.5：关闭总开关开机时同样落盘真实 KMI_STATUS 与 HOOK_FAIL_REASON=none，避免 status 误判 unknown。
        env.write_kmi_gate(kmi_status, "none");
        append_log(
            &log_path,
            "CHARGE_ENABLE=0 -> skip cvchg.ko insmod & charging node takeover (independent features continue)",
        );
    }
    // 梦华独占：解容双电压安全应用（对齐 Shell `sync_shutdown_voltage`）。
    let _ = sync_shutdown_voltage(
        &env,
        cfg0.shutdown_enable,
        cfg0.gauge_shutdown_voltage,
        cfg0.gauge_term_voltage,
        cfg0.shutdown_term_enable,
    );
    // 梦华独占：OTA 自检（产出 OTA_* 状态供 C2 消费）；dtbo_caps 已在开机最早消费点之前检测并写盘。
    let _ota_alert = dtbo::check_ota_boot(
        &env,
        if hook_fail_reason == "none" {
            "ok"
        } else {
            "kmi_mismatch"
        },
        &read_build_display_id(),
        &osrel,
        &dev.kmi_key,
        &dtbo_caps,
    );
    // V3.5.3 W4 F10：开机采集 12 维兼容快照并与 .last_good_compat / .prev_good_compat 双阶段轮转。
    let compat_cur = crate::webui::compat_diff::collect_compat_snapshot(&env);
    let _ = crate::webui::compat_diff::sync_boot_compat(&env, &compat_cur);
    // 阶段 D1：系统增强子系统（失败只记日志，不影响充电服务）。
    let zram_rc = zram::apply_guarded(
        &env,
        &cfg0,
        Path::new(zram::ZRAM_ROOT),
        Path::new(zram::ZRAM_DEV),
    );
    let lz4kds = zram::detect_lz4kds(&env);
    if zram_rc == zram::APPLY_RC_DEFERRED_LZ4KDS {
        // V3.3.0 4G（B05）：按 DEFER_SOURCE 区分内置托管与外部/SDDC 冲突。
        let src = zram::lz4kds_defer_source(&lz4kds);
        let reason = match src {
            "builtin" => "builtin_preinit_owned",
            "external" => "external_lz4kds_module_active",
            "sddc" => "sddc_owned_by_kernel_or_unknown",
            "both" => "external_and_builtin_coexist",
            _ => "unknown",
        };
        append_log(
            &log_path,
            &format!(
                "ZRAM_DEFER rc=7 source={} reason={} (skip toolbox auto rebuild)",
                src, reason
            ),
        );
        if src == "builtin" {
            match crate::zram_lz4kds::reconcile_builtin_preinit_on_boot(&env, &cfg0) {
                crate::zram_lz4kds::PreinitBootReconcileOutcome::Noop => {}
                crate::zram_lz4kds::PreinitBootReconcileOutcome::Repaired { variant } => {
                    append_log(
                        &log_path,
                        &format!(
                            "ZRAM_PREINIT_AUTO_REPAIR variant={} (replaced stale ko, reboot to take effect)",
                            variant
                        ),
                    );
                }
                crate::zram_lz4kds::PreinitBootReconcileOutcome::Cleaned { reason } => {
                    append_log(
                        &log_path,
                        &format!(
                            "ZRAM_PREINIT_AUTO_CLEAN reason={} (gate rejected on boot)",
                            reason
                        ),
                    );
                }
                crate::zram_lz4kds::PreinitBootReconcileOutcome::Error { reason } => {
                    append_log(
                        &log_path,
                        &format!("ZRAM_PREINIT_AUTO_REPAIR_ERR reason={}", reason),
                    );
                }
            }
        }
    } else {
        if cfg0.zram_enable == 1 && lz4kds.sddc_present && !lz4kds.module_active {
            append_log(
                &log_path,
                "ZRAM_WARN lz4kds sddc_stat present without active lz4kds module (continuing)",
            );
        }
        append_log(
            &log_path,
            &format!(
                "ZRAM_APPLY rc={} size={}MB algo={}",
                zram_rc, cfg0.zram_size_mb, cfg0.zram_algo
            ),
        );
    }
    let _ = volume::sync_media_volume_prop(&env, cfg0.media_volume_steps);
    let _ = touch::ensure(&env);
    let _ = low_batt::ensure(&env, &low_batt::policy_xml());
    // 1C：开机一次性只读探测模式表（无论开关 0/1 都执行，供 WebUI 冷启动展示 DISPLAY_MAX_HZ）。
    let _ = display_oc::probe_and_cache(&env);
    let _ = display_oc::ensure_from_service(&env, std::process::id());
    if let Some(warn) = cfg0.above_device_fv_warning(&policy0) {
        append_log(&log_path, &warn);
    }
    let boot_batt = read_battery_log(&env);
    let boot_bt = boot_batt.as_ref().map(|b| b.batt_temp);
    let boot_ct = boot_batt.as_ref().map(|b| b.charge_type).filter(|&ct| ct > 0);
    let tb0 = read_effective_temp_bounds(&env, &cfg0, &policy0, boot_ct);
    if cfg0.charge_enable == 0 {
        // 充电接管已关闭：绝不触碰任何充电相关内核节点（零踩踏第三方充电模块）。
        ht_hold_clear(&env);
    } else if ht_hold_is_active(&env, boot_bt, tb0.engage_max.0, tb0.engage_resume.0) {
        ht_hold_set(&env);
        let _ = sync_plc_force_buck(&env, false);
        clear_all_forces(&env, false);
        append_log(
            &log_path,
            &format!(
                "HIGH_TEMP_BOOT_HOLD temp={} max={} resume={}",
                boot_bt.map(|v| v.to_string()).unwrap_or_else(|| "NA".into()),
                tb0.engage_max.0,
                tb0.engage_resume.0
            ),
        );
    } else {
        ht_hold_clear(&env);
        if env.cvchg_param_dir.join("puc_stat").is_file()
            && env.cvchg_param_dir.join("full_hook").exists()
        {
            let ps = read_trimmed(&env.cvchg_param_dir.join("puc_stat")).unwrap_or_default();
            let ws =
                read_trimmed(&env.cvchg_param_dir.join("warm_stat")).unwrap_or_else(|| "NA".into());
            let pds =
                read_trimmed(&env.cvchg_param_dir.join("pdo_stat")).unwrap_or_else(|| "NA".into());
            let svs = read_trimmed(&env.cvchg_param_dir.join("svooc_stat"))
                .unwrap_or_else(|| "NA".into());
            let pus = read_trimmed(&env.cvchg_param_dir.join("pps_unlock_stat"))
                .unwrap_or_else(|| "NA".into());
            append_log(
                &log_path,
                &format!(
                    "hooks ready: puc_stat={} warm_stat={} pdo_stat={} svooc_stat={} pps_unlock_stat={}",
                    ps, ws, pds, svs, pus
                ),
            );
            if crate::control::svooc_canary_tripped(&env) {
                append_log(
                    &log_path,
                    "SVOOC_CANARY_TRIPPED svooc_canary!=0 -> skipping svooc kernel writes (fail-closed)",
                );
            }
        }
        if !controller_running(&env) {
            clear_control_forces(&env, false);
            let cfg = apply_protocol_modes(&env, &log_path);
            append_log(
                &log_path,
                &format!(
                    "pre-wait protocol mode applied (UFCS_ENABLE={} VOOC_ENABLE={} PPS_ENABLE={} BYPASS_FORCE_BUCK={})",
                    cfg.ufcs_enable, cfg.vooc_enable, cfg.pps_enable, cfg.bypass_force_buck
                ),
            );
        }
    }

    let self_exe = std::env::current_exe().unwrap_or_else(|_| env.mod_dir.join("bin/cvchg"));

    // V3.2.0 3G：启动初始化末尾刷新轻量冲突待确认缓存（供 cmd_status O(1) 读取）。
    let conflict_report = crate::conflicts::scan_conflicts(&env);
    let _ = crate::conflicts::refresh_pending_cache(&env, &conflict_report);

    // V3.3.0 4F（B03）：最近 3 次异常退出单调时间戳窗口。
    let mut wd_exits: Vec<i64> = Vec::new();
    let _ = fs::remove_file(env.log_dir.join(".watchdog"));
    let mut charge_disabled = cfg0.charge_enable == 0;
    let mut ko_was_active = cvchg_loaded(&env);
    // V3.3.0 4D-2：统一零周期唤醒等待器（Linux）；不可用时回落 legacy 子进程路径。
    let mut plug_waiter = PlugWaiter::new();
    // V3.5.3 W4 F07：service 运行期轻量内存计数器（仅真实唤醒/启动/退出事件顺路落盘，epoll 待机 0 写盘）。
    let svc_boot_id = crate::zram::boot_id(&env);
    let mut svc_epoll_wakes: u64 = 0;
    let mut svc_ctl_spawns: u64 = 0;
    let mut svc_conf_reloads: u64 = 0;
    let svc_skips: u64 = 0;
    let flush_svc_stats = |wakes: u64, skips: u64, spawns: u64, reloads: u64| {
        let _ = crate::webui::runtime_stats::write_boot_kv_stats(
            &env.svc_stats_file(),
            &svc_boot_id,
            &[
                ("epoll_wakes", wakes),
                ("skips", skips),
                ("ctl_spawns", spawns),
                ("conf_reloads", reloads),
            ],
            &[],
        );
    };

    loop {
        if SVC_STOP.load(Ordering::Relaxed) {
            break;
        }
        let _ = touch::ensure(&env);
        let _ = low_batt::ensure(&env, &low_batt::policy_xml());
        let _ = display_oc::ensure_from_service(&env, std::process::id());
        // 配置指纹必须先于读取配置：保证「已生效的配置」与指纹同一时刻，
        // 读取之后发生的任何写入都必然触发 ConfigChanged（不会因指纹相等被丢弃）。
        let conf_fp = crate::event_wait::conf_fingerprint(&env.conf_read_path());
        // 每拍重读充电接管总开关：关闭时只维护独立子系统，不跑 wait/run 与任何充电节点写入。
        let (cfg_loop, _) = load_config_and_policy(&env);
        if cfg_loop.charge_enable == 0 {
            // V3.6.0 MHT-P1-04（BC02）：拔线等待期 1->0 切换时必须先同步清理协议禁用节点、壳温、钩子与自有 KO。
            if !charge_disabled || ko_was_active {
                let _ = service_sync_lifecycle(&env, &log_path, true);
                let _ = mmi_set_enable(&env, true);
                ht_hold_clear(&env);
                let _ = fs::remove_file(env.thermal_file());
                let _ = fs::remove_file(env.state_file());
                if !controller_running(&env)
                    && cvchg_loaded(&env)
                    && crate::sys::cvchg_module_owned(&env)
                {
                    let _ = try_rmmod_cvchg(&env, &log_path);
                }
                ko_was_active = cvchg_loaded(&env);
                append_log(
                    &log_path,
                    "CHARGE_ENABLE 1->0 in service loop -> released charging nodes & unloaded owned ko",
                );
            }
            charge_disabled = true;
            // 功能关闭态：不注册 netlink fd，仅 inotify(conf) + stop_pipe，epoll_wait(-1) 零周期唤醒。
            match plug_waiter.wait(&env, &conf_fp, false, &log_path) {
                WaitStep::Stopped => break,
                WaitStep::Failed(_) => sleep_stop_aware(3000),
                WaitStep::ConfigChanged => {
                    svc_epoll_wakes = svc_epoll_wakes.saturating_add(1);
                    svc_conf_reloads = svc_conf_reloads.saturating_add(1);
                    flush_svc_stats(svc_epoll_wakes, svc_skips, svc_ctl_spawns, svc_conf_reloads);
                }
                WaitStep::Plugged => {
                    svc_epoll_wakes = svc_epoll_wakes.saturating_add(1);
                    flush_svc_stats(svc_epoll_wakes, svc_skips, svc_ctl_spawns, svc_conf_reloads);
                }
            }
            continue;
        }
        if charge_disabled || (ko_was_active && !cvchg_loaded(&env)) {
            let tag = if charge_disabled {
                "CHARGE_ENABLE 0->1"
            } else {
                "cvchg unloaded while enabled"
            };
            let reason = ensure_ko_loaded(&env, &log_path, &osrel, kmi_status);
            env.write_kmi_gate(kmi_status, reason);
            append_log(&log_path, &format!("{} -> hot ko load ({})", tag, reason));
            charge_disabled = false;
            ko_was_active = cvchg_loaded(&env);
        }
        if controller_running(&env) {
            append_log(
                &log_path,
                "cvchg already running -> skip wait & pre-start clear",
            );
            sleep_stop_aware(60_000);
            continue;
        }
        let _ = service_sync_lifecycle(&env, &log_path, false);

        let plug_ktime_s = if read_trimmed(&env.usb_online_file).as_deref() == Some("1") {
            append_log(&log_path, "usb online, skip netlink wait");
            None
        } else {
            // 仅当 .temp_full_once 或 .proto_preset_once 存在时才做最多 4s 离线防抖确认（500ms 步进，响应 SVC_STOP）
            if crate::charge_limit::temp_full_active(&env)
                || crate::proto_preset::proto_preset_active(&env)
            {
                let mut tracker = crate::charge_limit::UnplugDebounceTracker::default();
                let mut cleared = false;
                while !SVC_STOP.load(Ordering::Relaxed) {
                    let online = read_trimmed(&env.usb_online_file).as_deref() == Some("1");
                    if tracker.observe(online, crate::sys::now_ms()) {
                        cleared = true;
                        break;
                    }
                    if online {
                        break;
                    }
                    sleep_stop_aware(500);
                }
                if cleared {
                    let _ = clear_unplug_runtime_state(&env, &log_path);
                }
            }
            // V3.3.0 4D-2：进程内 epoll 等待（netlink uevent + inotify(conf) + stop_pipe）。
            // `.wait.pid` 记录 service 自身 pid，WebUI 的 CW_PID / CTL_PHASE=waiting_plug 语义不变。
            let _ = write_atomic(
                &env.wait_pid_file(),
                &format!("{}\n", std::process::id()),
                0o644,
                false,
            );
            let step = plug_waiter.wait(&env, &conf_fp, true, &log_path);
            let _ = fs::remove_file(env.wait_pid_file());
            match step {
                WaitStep::Stopped => break,
                WaitStep::ConfigChanged => {
                    svc_epoll_wakes = svc_epoll_wakes.saturating_add(1);
                    svc_conf_reloads = svc_conf_reloads.saturating_add(1);
                    flush_svc_stats(svc_epoll_wakes, svc_skips, svc_ctl_spawns, svc_conf_reloads);
                    continue;
                }
                WaitStep::Plugged => {
                    svc_epoll_wakes = svc_epoll_wakes.saturating_add(1);
                    flush_svc_stats(svc_epoll_wakes, svc_skips, svc_ctl_spawns, svc_conf_reloads);
                }
                WaitStep::Failed(event_rc) => {
                    // 事件等待器不可用/出错：本次回落 legacy 子进程路径（旧行为，200ms 轮询）。
                    let rc = legacy_wait_for_plug(&env, &self_exe, &log_path);
                    match map_wait_rc(rc, SVC_STOP.load(Ordering::Relaxed)) {
                        WaitStep::Stopped => break,
                        WaitStep::Plugged => {}
                        WaitStep::ConfigChanged => continue,
                        WaitStep::Failed(_) => {
                            append_log(
                                &log_path,
                                &format!(
                                    "charger wait rc={} (event waiter rc={}), fallback 30s",
                                    rc, event_rc
                                ),
                            );
                            sleep_stop_aware(30_000);
                            continue;
                        }
                    }
                }
            }
            crate::sys::uptime_secs()
        };

        sleep_stop_aware(3000);
        if SVC_STOP.load(Ordering::Relaxed) {
            break;
        }
        // V3.3.0 4F（A03）：3s 稳定窗口内用户可能关闭 CHARGE_ENABLE，禁止启动 run。
        let (cfg_gate, _) = load_config_and_policy(&env);
        if cfg_gate.charge_enable == 0 {
            let _ = service_sync_lifecycle(&env, &log_path, true);
            charge_disabled = true;
            continue;
        }
        if controller_running(&env) {
            append_log(
                &log_path,
                "cvchg already running -> skip pre-start clear & launch",
            );
            sleep_stop_aware(60_000);
            continue;
        }

        let (sync, cfg) = service_sync_lifecycle(&env, &log_path, true);
        match sync {
            LifecycleSync::Disabled => {
                append_log(
                    &log_path,
                    "pre-start CHARGE_ENABLE=0 -> skip cvchg run",
                );
                charge_disabled = true;
                continue;
            }
            LifecycleSync::HighTempHold => {
                append_log(
                    &log_path,
                    "pre-start high-temp hold -> keep stock (forces released)",
                );
            }
            LifecycleSync::Ready => {
                append_log(
                    &log_path,
                    &format!(
                        "pre-start clear forces + protocol mode (UFCS_ENABLE={} VOOC_ENABLE={} PPS_ENABLE={} BYPASS_FORCE_BUCK={})",
                        cfg.ufcs_enable, cfg.vooc_enable, cfg.pps_enable, cfg.bypass_force_buck
                    ),
                );
            }
        }
        // V3.3.0 4G（A03）：真正拉起 run 前最后一次复查插线与总开关。
        let (cfg_final, _) = load_config_and_policy(&env);
        let usb_now = read_trimmed(&env.usb_online_file).as_deref() == Some("1");
        if !controller_start_allowed(usb_now, cfg_final.charge_enable) {
            append_log(
                &log_path,
                &format!(
                    "pre-start final gate blocked usb_online={} charge_enable={} -> skip cvchg run",
                    u8::from(usb_now),
                    cfg_final.charge_enable
                ),
            );
            continue;
        }

        append_log(&log_path, "charger online -> start cvchg run");
        svc_ctl_spawns = svc_ctl_spawns.saturating_add(1);
        flush_svc_stats(svc_epoll_wakes, svc_skips, svc_ctl_spawns, svc_conf_reloads);
        notify_charging_service(&env, true);
        let log_out = OpenOptions::new().create(true).append(true).open(&log_path);
        let rc = match log_out {
            Ok(f) => {
                let f2 = f.try_clone().ok();
                let mut cmd = Command::new(&self_exe);
                cmd.arg("run")
                    .env("MODDIR", &env.mod_dir)
                    .env("LOG_DIR", &env.log_dir)
                    .env("CONF", &env.conf_path)
                    .stdin(Stdio::null())
                    .stdout(Stdio::from(f));
                if let Some(kt) = plug_ktime_s {
                    cmd.env("CVCHG_PLUG_KTIME_S", format!("{:.3}", kt));
                } else {
                    cmd.env_remove("CVCHG_PLUG_KTIME_S");
                }
                if let Some(ferr) = f2 {
                    cmd.stderr(Stdio::from(ferr));
                }
                // V3.6.0 MHT-P1-13：可中断子进程等待，充电期间收到 SIGTERM 立即转发并有序回收子控制器。
                match cmd.spawn() {
                    Ok(mut child) => {
                        let c = wait_child_interruptible(&mut child, &SVC_STOP);
                        if c < 0 { 1 } else { c }
                    }
                    Err(_) => 1,
                }
            }
            Err(_) => 1,
        };
        if SVC_STOP.load(Ordering::Relaxed) {
            service_clear_hooks(&env);
            let _ = fs::remove_file(env.thermal_file());
            let _ = fs::remove_file(env.state_file());
            if read_trimmed(&env.usb_online_file).as_deref() != Some("1") {
                let _ = fs::remove_file(env.session_adv_file());
            }
            break;
        }

        // V3.3.0 4G（B03）：`rc==42`（已有实例运行）走统一窗口函数清空异常滑窗，不累计崩溃。
        if rc == 42 {
            let _ = watchdog_window(&mut wd_exits, crate::sys::mono_secs(), 42);
        }
        if rc == 42 || controller_running(&env) {
            append_log(
                &log_path,
                &format!("cvchg already running (rc={}) -> skip post-exit cleanup", rc),
            );
            sleep_stop_aware(60_000);
            continue;
        }

        service_clear_hooks(&env);
        let _ = fs::remove_file(env.thermal_file());
        let _ = fs::remove_file(env.state_file());
        append_log(&log_path, &format!("cvchg exited rc={}", rc));

        // Preserve FAILSAFE CHG_DISABLE=1 latch until unplug if controller exited abnormally.
        if read_trimmed(&env.usb_online_file).as_deref() == Some("1") && is_failsafe_latched(&env) {
            clean_stale_cvchg_lock(&env);
            let _ = fs::remove_file(env.thermal_file());
            let _ = fs::remove_file(env.state_file());
            service_clear_hooks(&env);
            clear_all_forces(&env, true);
            append_log(
                &log_path,
                &format!(
                    "FAILSAFE_LATCH_PRESERVED rc={} -> keep CHG_DISABLE=1 until unplug",
                    rc
                ),
            );
            while !SVC_STOP.load(Ordering::Relaxed)
                && read_trimmed(&env.usb_online_file).as_deref() == Some("1")
                && is_failsafe_latched(&env)
            {
                sleep_stop_aware(5000);
            }
            if SVC_STOP.load(Ordering::Relaxed) {
                break;
            }
            append_log(&log_path, "FAILSAFE_LATCH_ENDED -> release forces");
            notify_charging_service(&env, false);
            let _ = fs::remove_file(env.session_adv_file());
            let _ = service_sync_lifecycle(&env, &log_path, true);
            rotate_log_if_large(&log_path);
            continue;
        }

        // 看门狗：最近 3 次异常退出首尾总跨度 <= 600s → 清空强控并冷却 300s。
        let wd_now = crate::sys::mono_secs();
        let (wd_len, trip) = watchdog_window(&mut wd_exits, wd_now, rc);
        if trip {
            append_log(
                &log_path,
                &format!(
                    "WATCHDOG_TRIP fail_streak={} window={:?} rc={} -> clear forces, cooldown 300s",
                    wd_len, wd_exits, rc
                ),
            );
            service_clear_hooks(&env);
            clear_all_forces(&env, is_failsafe_latched(&env));
            let _ = write_atomic(
                &env.log_dir.join(".watchdog"),
                &format!(
                    "tripped_at={}\nrc={}\nstreak={}\ncooldown=300\nuntil_mono={}\n",
                    wd_now,
                    rc,
                    wd_len,
                    wd_now.saturating_add(300)
                ),
                0o644,
                false,
            );
            wd_exits.clear();
            sleep_stop_aware(300_000);
            let _ = fs::remove_file(env.log_dir.join(".watchdog"));
            rotate_log_if_large(&log_path);
            continue;
        }

        if read_trimmed(&env.usb_online_file).as_deref() != Some("1") {
            let _ = fs::remove_file(env.session_adv_file());
            notify_charging_service(&env, false);
        }
        let _ = service_sync_lifecycle(&env, &log_path, true);
        rotate_log_if_large(&log_path);
        // 若 run 退出时用户已关闭 CHARGE_ENABLE，立即回主循环进入 epoll 零唤醒等待，不再干等 60s。
        let (cfg_post, _) = load_config_and_policy(&env);
        if cfg_post.charge_enable == 1
            && read_trimmed(&env.usb_online_file).as_deref() == Some("1")
        {
            sleep_stop_aware(60_000);
        }
    }
    let _ = fs::remove_file(env.wait_pid_file());
    display_oc::stop(&env);
    append_log(&log_path, "service stopped");
    0
}

pub fn run_post_fs_data(env: SysEnv) -> i32 {
    if !cfg!(test) {
        kill_module_procs(&env, true);
    }
    let (cfg, _) = load_config_and_policy(&env);
    if cfg.charge_enable == 1 {
        clear_all_forces(&env, false);
        let _ = mmi_set_enable(&env, true);
        let _ = sync_plc_force_buck(&env, false);
        clear_kernel_hooks(&env);
        shell_temp_inject_clear(&env);
        ht_hold_clear(&env);
    } else {
        // 充电接管已关闭：绝不破坏第三方充电模块节点，仅清理自身锁文件并挂载触控。
        ht_hold_clear(&env);
    }
    // NOTE: do NOT delete .ko_insmod_pending here; service.rs checks it after reboot!
    cleanup_transient_files(&env, false);
    let _ = touch::apply_post_fs_data_mount(&env);
    0
}

pub fn run_uninstall(env: SysEnv) -> i32 {
    if !cfg!(test) {
        kill_module_procs(&env, true);
    }
    clear_kernel_hooks(&env);
    shell_temp_inject_clear(&env);
    if cvchg_loaded(&env) && crate::sys::cvchg_module_owned(&env) {
        let rmmod_cmd = find_cmd("rmmod");
        let ok = Command::new(&rmmod_cmd)
            .arg("cvchg")
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            thread::sleep(Duration::from_secs(1));
            let ok2 = Command::new(&rmmod_cmd)
                .arg("cvchg")
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if !ok2 {
                eprintln!(
                    "cvchg uninstall: WARN rmmod cvchg failed (hooks already cleared to 0)"
                );
            }
        }
    } else if cvchg_loaded(&env) {
        eprintln!("cvchg uninstall: skip rmmod (foreign same-name module without our parameters)");
    }
    clear_all_forces(&env, false);
    let _ = mmi_set_enable(&env, true);
    let _ = sync_plc_force_buck(&env, false);
    ht_hold_clear(&env);
    // 卸载时显式释放解容投票（恢复原厂关机/截止门槛）。
    let restore_mv = crate::ddrc::effective_restore_target_mv(
        &env,
        &crate::ddrc::probe_ddrc_summary(&env),
    );
    let _ = sync_shutdown_voltage(&env, 0, restore_mv, restore_mv, 0);
    // V3.3.0 4F（A05/A06）：仅在本模块实际托管（存在自身标记）时才还原触控 / 重置 zram0，
    // 避免卸载时破坏系统自带或第三方模块的 ZRAM / 触控状态。
    if env.log_dir.join(".touch_state").is_file() {
        let _ = touch::restore(&env);
    }
    let _ = crate::zram_lz4kds::cleanup_preinit_and_metadata(&env);
    // reset() 内部做归属核验：仅本模块真实接管才 swapoff/reset，陈旧/被接手的标记只清理标记。
    if zram::managed_marker(&env).is_file() {
        let _ = zram::reset(&env, Path::new(zram::ZRAM_ROOT), Path::new(zram::ZRAM_DEV));
    }
    low_batt::stop(&env, &low_batt::policy_xml());
    display_oc::stop(&env);
    cleanup_transient_files(&env, true);
    0
}

pub(crate) fn cleanup_transient_files(env: &SysEnv, include_ko_guard: bool) {
    let logs = env.mod_dir.join("logs");
    let _ = fs::remove_dir_all(logs.join(".cvchg.lock"));
    let _ = fs::remove_dir_all(logs.join(".service.lock"));
    let _ = fs::remove_dir_all(logs.join(".conf.lock"));
    let _ = fs::remove_file(logs.join(".thermal"));
    let _ = fs::remove_file(logs.join(".state"));
    let _ = fs::remove_file(logs.join(".shell_inject"));
    let _ = fs::remove_file(logs.join(".wait.pid"));
    let _ = fs::remove_file(logs.join(".shell_back_tz"));
    let _ = fs::remove_file(logs.join(".touch_state"));
    let _ = fs::remove_file(logs.join(".touch_loop.pid"));
    let _ = fs::remove_file(logs.join(".touch_fg"));
    let _ = fs::remove_file(logs.join(".touch_fg.ts"));
    let _ = fs::remove_file(logs.join(".touch_fg.fail"));
    let _ = fs::remove_file(logs.join(".low_batt.pid"));
    let _ = fs::remove_file(logs.join(".display_oc.pid"));
    let _ = fs::remove_file(logs.join(".watchdog"));
    let _ = fs::remove_file(logs.join(".device_model"));
    let _ = fs::remove_file(logs.join(".soc_vendor"));
    let _ = fs::remove_file(logs.join(".batt_num"));
    let _ = fs::remove_file(logs.join(".voocphy_support"));
    let _ = fs::remove_file(logs.join(".dt_chg_fv"));
    let _ = fs::remove_file(logs.join(".uv_guard"));
    let _ = fs::remove_file(env.session_adv_file());
    let _ = fs::remove_file(env.temp_full_file());
    let _ = fs::remove_file(env.proto_preset_file());
    if include_ko_guard {
        let _ = fs::remove_file(env.ko_guard_file());
    }
    if let Ok(entries) = fs::read_dir(&logs) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.contains(".lock.stale.")
                || name.contains(".tmp.")
            {
                let p = e.path();
                if p.is_dir() {
                    let _ = fs::remove_dir_all(&p);
                } else {
                    let _ = fs::remove_file(&p);
                }
            }
        }
    }
    // V3.2.0 3G：清理遗留的首页暂存大图与上传临时文件。
    if let Ok(entries) = fs::read_dir(env.mod_dir.join("webroot")) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with(".sys_wp_stage.") {
                let p = e.path();
                if p.is_dir() {
                    let _ = fs::remove_dir_all(&p);
                } else {
                    let _ = fs::remove_file(&p);
                }
            }
        }
    }
    if let Ok(entries) = fs::read_dir(&logs) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with(".wp_") && name.ends_with("_upload.b64") {
                let _ = fs::remove_file(e.path());
            }
        }
    }
}
