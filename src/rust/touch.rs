// SPDX-License-Identifier: GPL-2.0-only
// 梦华 Ace 5 Pro 独占：触控采样率策略与 XML overlay
// （对齐 Shell `menghua_ace5pro_touch_policy.sh` 与 `post-fs-data.sh`）。

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::sys::{
    epoch_secs, find_cmd, format_ymd_hms, mono_secs, pid_alive, read_full, read_proc_argv,
    read_trimmed, screen_is_on, write_atomic, SysEnv,
};

pub const TOUCH_RATE_DEFAULT: i64 = 360;
const TOUCH_LOG_MAX: u64 = 65536;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TouchConfig {
    pub enable: u8,
    pub rate: i64,
    pub auto_switch: u8,
    pub rate_global: i64,
    /// 前台应用联动充电策略是否启用（仅用于驱动 `.touch_fg` 刷新，不影响触控寄存器写入策略）。
    pub app_charge_enable: u8,
}

impl Default for TouchConfig {
    fn default() -> Self {
        Self {
            enable: 1,
            rate: TOUCH_RATE_DEFAULT,
            auto_switch: 0,
            rate_global: TOUCH_RATE_DEFAULT,
            app_charge_enable: 0,
        }
    }
}

pub fn read_touch_conf(env: &SysEnv) -> TouchConfig {
    let mut cfg = TouchConfig::default();
    let mut rate_global: Option<i64> = None;
    if let Some(txt) = read_full(&env.conf_read_path()) {
        for raw in txt.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim();
            match k.trim() {
                "TOUCH_ENABLE" => {
                    if v == "0" || v == "1" {
                        cfg.enable = v.parse().unwrap_or(1);
                    }
                }
                "TOUCH_RATE" => {
                    if let Ok(n) = v.parse::<i64>() {
                        cfg.rate = n;
                    }
                }
                "TOUCH_AUTO_SWITCH" => {
                    if v == "0" || v == "1" {
                        cfg.auto_switch = v.parse().unwrap_or(0);
                    }
                }
                "TOUCH_RATE_GLOBAL" => {
                    if let Ok(n) = v.parse::<i64>() {
                        rate_global = Some(n);
                    }
                }
                "APP_CHARGE_ENABLE" if v == "0" || v == "1" => {
                    cfg.app_charge_enable = v.parse().unwrap_or(0);
                }
                _ => {}
            }
        }
    }
    if !(60..=1000).contains(&cfg.rate) {
        cfg.rate = TOUCH_RATE_DEFAULT;
    }
    let mut rg = rate_global.unwrap_or(cfg.rate);
    if !(60..=1000).contains(&rg) {
        rg = cfg.rate;
    }
    cfg.rate_global = rg;
    cfg
}

fn is_exec(p: &Path) -> bool {
    fs::metadata(p)
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
        .unwrap_or(false)
}

pub fn find_touch_bin() -> Option<PathBuf> {
    let p = find_cmd("touchHidlTest");
    if is_exec(&p) {
        return Some(p);
    }
    for cand in [
        "/odm/bin/touchHidlTest",
        "/vendor/bin/touchHidlTest",
        "/system/bin/touchHidlTest",
        "/system_ext/bin/touchHidlTest",
        "/odm/bin/hidl/touchHidlTest",
        "/vendor/bin/hidl/touchHidlTest",
    ] {
        let p = PathBuf::from(cand);
        if is_exec(&p) {
            return Some(p);
        }
    }
    None
}

pub fn rotate_touch_log(env: &SysEnv) {
    let path = env.log_dir.join("touch.log");
    if fs::metadata(&path).is_ok_and(|m| m.len() >= TOUCH_LOG_MAX) {
        let _ = fs::rename(&path, env.log_dir.join("touch.log.1"));
    }
}

pub fn log_touch(env: &SysEnv, msg: &str) {
    rotate_touch_log(env);
    let path = env.log_dir.join("touch.log");
    let _ = fs::create_dir_all(&env.log_dir);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{}] {}", format_ymd_hms(), msg);
    }
}

fn log_mount(env: &SysEnv, msg: &str) {
    let path = env.log_dir.join("touch-mount.log");
    let _ = fs::create_dir_all(&env.log_dir);
    if fs::metadata(&path).is_ok_and(|m| m.len() >= TOUCH_LOG_MAX) {
        let _ = fs::rename(&path, env.log_dir.join("touch-mount.log.1"));
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{}] {}", format_ymd_hms(), msg);
    }
}

pub fn write_state(
    env: &SysEnv,
    available: u8,
    enabled: u8,
    rate: i64,
    applied: u8,
    note: &str,
) -> bool {
    write_state_with_stats(env, available, enabled, rate, applied, note, None)
}

pub fn write_state_with_stats(
    env: &SysEnv,
    available: u8,
    enabled: u8,
    rate: i64,
    applied: u8,
    note: &str,
    stats: Option<(u64, u64, u64)>,
) -> bool {
    let mut body = format!(
        "available={}\nenabled={}\nrate={}\napplied={}\nnote={}\npid={}\nupdated={}\nboot_id={}\n",
        available,
        enabled,
        rate,
        applied,
        note,
        std::process::id(),
        epoch_secs(),
        crate::zram::boot_id(env)
    );
    if let Some((polls, skips, writes)) = stats {
        body.push_str(&format!(
            "stat_polls={}\nstat_skips={}\nstat_writes={}\n",
            polls, skips, writes
        ));
    }
    write_atomic(&env.log_dir.join(".touch_state"), &body, 0o644, false).is_ok()
}

/// V3.3.0 4G（A05）：本模块是否曾实际接管并写入过采样率（有效 `.touch_state` 且 boot_id 匹配）。
pub fn owned_state(env: &SysEnv) -> bool {
    let Some(txt) = read_full(&env.log_dir.join(".touch_state")) else {
        return false;
    };
    let (mut enabled, mut applied, mut bid) = (None, None, None);
    for l in txt.lines() {
        if let Some((k, v)) = l.split_once('=') {
            match k.trim() {
                "enabled" => enabled = v.trim().parse::<u8>().ok(),
                "applied" => applied = v.trim().parse::<u8>().ok(),
                "boot_id" => bid = Some(v.trim().to_string()),
                _ => {}
            }
        }
    }
    enabled == Some(1)
        && applied == Some(1)
        && bid.as_deref().map_or(true, |b| b == crate::zram::boot_id(env))
}

#[cfg(test)]
pub fn read_state(env: &SysEnv) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    if let Some(txt) = read_full(&env.log_dir.join(".touch_state")) {
        for line in txt.lines() {
            if let Some((k, v)) = line.split_once('=') {
                out.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    out
}

pub fn fg_pkg(env: &SysEnv) -> Option<String> {
    let s = read_trimmed(&env.log_dir.join(".touch_fg"))?;
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// V3.3.0 4G（B04）：前台包名缓存有效期（ms）。
pub const FG_TTL_MS: i64 = 15_000;

fn fg_ok_file(env: &SysEnv) -> PathBuf {
    env.log_dir.join(".touch_fg.ok")
}

fn write_fg_ok_ms(env: &SysEnv) {
    let _ = write_atomic(
        &fg_ok_file(env),
        &format!("{}\n", crate::sys::now_ms()),
        0o644,
        false,
    );
}

/// 仅当最近一次**成功**查询时间在 TTL 内才返回包名；过期/缺失即清缓存并按无命中回退。
pub fn fg_pkg_fresh(env: &SysEnv, ttl_ms: i64) -> Option<String> {
    let ok_ms = read_trimmed(&fg_ok_file(env)).and_then(|s| s.parse::<i64>().ok())?;
    let now = crate::sys::now_ms() as i64;
    if ok_ms <= 0 || now < ok_ms || now.saturating_sub(ok_ms) > ttl_ms {
        clear_fg_cache(env);
        return None;
    }
    fg_pkg(env)
}

fn write_fg_ts(env: &SysEnv) {
    let _ = write_atomic(
        &env.log_dir.join(".touch_fg.ts"),
        &format!("{}\n", mono_secs()),
        0o644,
        false,
    );
}

/// V3.3.0 4F（B04）：`.touch_fg.fail` 连续失败计数与阈值。
const FG_FAIL_FILE: &str = ".touch_fg.fail";
const FG_FAIL_THRESHOLD: u32 = 3;
/// V3.3.0 4G（B04）：`dumpsys` 查询子进程可中止超时（ms）。
const FG_QUERY_TIMEOUT_MS: u64 = 5_000;

pub fn fg_fail_threshold_reached(fail_streak: u32) -> bool {
    fail_streak >= FG_FAIL_THRESHOLD
}

fn fg_fail_count(env: &SysEnv) -> u32 {
    read_trimmed(&env.log_dir.join(FG_FAIL_FILE))
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0)
}

fn clear_fg_fail(env: &SysEnv) {
    let p = env.log_dir.join(FG_FAIL_FILE);
    if p.exists() {
        let _ = fs::remove_file(&p);
    }
}

fn note_fg_query_failure(env: &SysEnv) {
    let n = fg_fail_count(env).saturating_add(1);
    let _ = write_atomic(&env.log_dir.join(FG_FAIL_FILE), &format!("{}\n", n), 0o644, false);
    // 连续查询失败/超时：使 `.touch_fg` 失效，回退全局策略（不再无限沿用上一应用策略）。
    if fg_fail_threshold_reached(n) {
        clear_fg_cache(env);
    }
}

fn valid_pkg(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppChargeFgAction {
    None,
    Clear,
    Refresh,
}

/// 纯函数：决定本轮 `touch --loop` 是否/如何为前台应用联动维护 `.touch_fg`。
/// - 联动关闭 → None（保持既有触控行为）
/// - 息屏 → Clear（不查询 dumpsys，清空缓存避免陈旧包名）
/// - 亮屏且既有 `eff_touch_rate` 路径会查询（TOUCH_ENABLE=1 && AUTO_SWITCH=1 && touchHidlTest 存在）→ None（避免重复 dumpsys）
/// - 其余亮屏场景（TOUCH_ENABLE=0 / AUTO_SWITCH=0 / touchHidlTest 缺失）→ Refresh（≥6s 节流，仅写 `.touch_fg`，绝不写触控寄存器）
pub fn plan_app_charge_fg(
    touch_enable: u8,
    touch_auto_switch: u8,
    app_charge_enable: u8,
    screen_on: bool,
    touch_bin_present: bool,
) -> AppChargeFgAction {
    if app_charge_enable != 1 {
        return AppChargeFgAction::None;
    }
    if !screen_on {
        return AppChargeFgAction::Clear;
    }
    if touch_enable == 1 && touch_auto_switch == 1 && touch_bin_present {
        AppChargeFgAction::None
    } else {
        AppChargeFgAction::Refresh
    }
}

/// 纯函数：`.touch_fg` 查询节流（≥ `min_interval_secs` 秒）。
pub fn fg_refresh_due(now_secs: i64, last_secs: i64, min_interval_secs: i64) -> bool {
    if now_secs <= 0 {
        return false;
    }
    last_secs <= 0 || now_secs < last_secs || now_secs - last_secs >= min_interval_secs
}

/// 清空 `.touch_fg` / `.touch_fg.ts`（仅在文件存在时删除，避免息屏期间每 2s 冗余 unlink）。
pub fn clear_fg_cache(env: &SysEnv) {
    let fg = env.log_dir.join(".touch_fg");
    if fg.exists() {
        let _ = fs::remove_file(&fg);
    }
    let ts = env.log_dir.join(".touch_fg.ts");
    if ts.exists() {
        let _ = fs::remove_file(&ts);
    }
    let ok = fg_ok_file(env);
    if ok.exists() {
        let _ = fs::remove_file(&ok);
    }
}

/// 按 ≥6s 节流刷新 `.touch_fg`；只调用 `fg_pkg_query`（dumpsys），绝不写触控寄存器。
/// 返回是否执行了查询。
pub fn refresh_fg_if_due(env: &SysEnv, now_secs: i64) -> bool {
    let last = read_trimmed(&env.log_dir.join(".touch_fg.ts"))
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    if !fg_refresh_due(now_secs, last, 6) {
        return false;
    }
    let _ = fg_pkg_query(env);
    true
}

/// V3.3.0 4G（B04）/ V3.6.0 MHT-P1-15：带可中止超时与 PID 隔离临时文件的 `dumpsys` 子进程。
fn run_dumpsys_timeout(env: &SysEnv, bin: &Path, timeout_ms: u64) -> Option<String> {
    let _ = fs::create_dir_all(&env.log_dir);
    let out_path = env
        .log_dir
        .join(format!(".touch_fg.out.{}", std::process::id()));
    let _ = fs::remove_file(&out_path);
    let f = fs::File::create(&out_path).ok()?;
    let mut child = Command::new(bin)
        .args(["activity", "activities"])
        .stdin(Stdio::null())
        .stdout(Stdio::from(f))
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                let _ = child.wait();
                let text = fs::read_to_string(&out_path).unwrap_or_default();
                let _ = fs::remove_file(&out_path);
                return if st.success() { Some(text) } else { None };
            }
            Ok(None) => {
                if start.elapsed().as_millis() as u64 >= timeout_ms {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = fs::remove_file(&out_path);
                    return None;
                }
                thread::sleep(Duration::from_millis(50));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = fs::remove_file(&out_path);
                return None;
            }
        }
    }
}

/// 可注入命令路径与超时的前台查询（单测零全局 PATH 竞态）。
pub fn fg_pkg_query_with_bin(env: &SysEnv, bin: &Path, timeout_ms: u64) -> Option<String> {
    write_fg_ts(env);
    let Some(text) = run_dumpsys_timeout(env, bin, timeout_ms) else {
        note_fg_query_failure(env);
        return None;
    };
    for line in text.lines() {
        if !line.contains("ResumedActivity") {
            continue;
        }
        for tok in line.split_whitespace() {
            let Some((pkg, act)) = tok.split_once('/') else {
                continue;
            };
            if act.is_empty() || !valid_pkg(pkg) {
                continue;
            }
            if pkg == "android"
                || pkg == "com.android.systemui"
                || pkg.starts_with("com.android.launcher")
            {
                clear_fg_fail(env);
                let _ = fs::write(env.log_dir.join(".touch_fg"), "");
                write_fg_ok_ms(env);
                return None;
            }
            clear_fg_fail(env);
            let _ = write_atomic(
                &env.log_dir.join(".touch_fg"),
                &format!("{}\n", pkg),
                0o644,
                false,
            );
            write_fg_ok_ms(env);
            return Some(pkg.to_string());
        }
    }
    note_fg_query_failure(env);
    None
}

/// 查询一次前台应用并写缓存（对齐 `fg_pkg_query`）。
pub fn fg_pkg_query(env: &SysEnv) -> Option<String> {
    fg_pkg_query_with_bin(env, &find_cmd("dumpsys"), FG_QUERY_TIMEOUT_MS)
}

/// 按规则表取该应用的档位；未命中返回 `None`。
pub fn rule_rate_for(env: &SysEnv, pkg: &str) -> Option<i64> {
    let txt = read_full(&env.mod_dir.join("touch_rules.conf"))?;
    for raw in txt.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let mut key = k.trim().to_string();
        if !key.ends_with('*') {
            let stripped = key.strip_suffix(".apk").unwrap_or(&key).to_string();
            key = stripped;
        }
        if key == pkg {
            let rate = v.trim().parse::<i64>().ok()?;
            return Some(rate.clamp(60, 1000));
        }
    }
    None
}

/// 计算本拍档位（对齐 `eff_touch_rate`）。
pub fn eff_touch_rate(env: &SysEnv, cfg: &TouchConfig, screen_on: bool) -> (i64, Option<String>) {
    if cfg.auto_switch != 1 {
        return (cfg.rate, fg_pkg(env));
    }
    let mut rate = cfg.rate_global;
    if !screen_on {
        return (rate, fg_pkg(env));
    }
    let now = mono_secs();
    let last = read_trimmed(&env.log_dir.join(".touch_fg.ts"))
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    if now > 0 && (last <= 0 || now < last || now - last > 6) {
        let _ = fg_pkg_query(env);
    }
    let fg = fg_pkg(env);
    if let Some(r) = fg.as_deref().and_then(|p| rule_rate_for(env, p)) {
        rate = r;
    }
    (rate, fg)
}

pub fn apply_rate(bin: &Path, rate: i64) -> bool {
    let mut ok = true;
    for (reg, val) in [(24i64, 0i64), (25, 100), (182, rate), (183, 1), (184, 1)] {
        let st = Command::new(bin)
            .arg("-c")
            .arg("wo")
            .arg("0")
            .arg(reg.to_string())
            .arg(val.to_string())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !st {
            ok = false;
        }
    }
    ok
}

pub fn restore_rate(bin: &Path) -> bool {
    let mut ok = true;
    for (reg, val) in [(182i64, 120i64), (183, 0), (184, 0)] {
        let st = Command::new(bin)
            .arg("-c")
            .arg("wo")
            .arg("0")
            .arg(reg.to_string())
            .arg(val.to_string())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !st {
            ok = false;
        }
    }
    ok
}

pub fn apply_once(env: &SysEnv) -> i32 {
    let cfg = read_touch_conf(env);
    // V3.3.0 4G（A05）：关闭态且无本轮有效接管记录时绝不盲写 120Hz、绝不创建 .touch_state。
    if cfg.enable == 0 && !owned_state(env) {
        log_touch(env, "apply_once: disabled & no owned touch state -> skip");
        return 0;
    }
    let Some(bin) = find_touch_bin() else {
        write_state(env, 0, cfg.enable, cfg.rate, 0, "bin_missing");
        log_touch(env, "apply failed: touchHidlTest not found");
        return 1;
    };
    if cfg.enable == 1 {
        let on = screen_is_on(env);
        let (rate, _fg) = eff_touch_rate(env, &cfg, on);
        if !on {
            write_state(env, 1, 1, rate, 0, "screen_off");
            log_touch(env, "apply paused: screen off");
        } else if apply_rate(&bin, rate) {
            write_state(env, 1, 1, rate, 1, "applied");
        } else {
            write_state(env, 1, 1, rate, 0, "apply_error");
            log_touch(
                env,
                &format!("apply warning: some registers failed rate={}", rate),
            );
            return 1;
        }
    } else {
        // V3.3.0 4G（A05）：从未实际接管过采样率时绝不盲写 120Hz、绝不创建 .touch_state。
        if !owned_state(env) {
            log_touch(env, "apply_once: disabled & no owned touch state -> skip restore 120Hz");
            return 0;
        }
        let ok = restore_rate(&bin);
        write_state(
            env,
            1,
            0,
            cfg.rate,
            0,
            if ok { "restored" } else { "restore_failed" },
        );
        if !ok {
            return 1;
        }
    }
    0
}

pub fn restore(env: &SysEnv) -> i32 {
    // V3.3.0 4G（A05）：仅本模块曾实际接管（有效 .touch_state）时才执行恢复 120Hz。
    if !owned_state(env) {
        log_touch(env, "restore skipped: no owned touch state");
        return 0;
    }
    let cfg = read_touch_conf(env);
    if let Some(bin) = find_touch_bin() {
        let ok = restore_rate(&bin);
        let wrote = write_state(
            env,
            1,
            0,
            cfg.rate,
            0,
            if ok { "restored" } else { "restore_failed" },
        );
        log_touch(
            env,
            if ok {
                "restore: 120Hz / flags off"
            } else {
                "restore warning: some registers failed"
            },
        );
        if !(ok && wrote) {
            return 1;
        }
    } else {
        let wrote = write_state(env, 0, 0, cfg.rate, 0, "bin_missing");
        log_touch(env, "restore skipped: touchHidlTest not found");
        if !wrote {
            return 1;
        }
    }
    0
}

fn ensure_loop(env: &SysEnv) -> bool {
    let md = env.mod_dir.to_string_lossy().to_string();
    if crate::sys::check_pid_file_role(
        &env.touch_loop_pid_file(),
        &md,
        "touch",
        std::process::id(),
    ) != 0
    {
        return true;
    }
    if let Ok(entries) = fs::read_dir("/proc") {
        for e in entries.flatten() {
            let Some(pid) = e
                .file_name()
                .to_str()
                .and_then(|s| s.parse::<u32>().ok())
            else {
                continue;
            };
            if pid <= 1 {
                continue;
            }
            let Some(argv) = read_proc_argv(pid) else {
                continue;
            };
            if argv.iter().any(|a| a.contains(&md))
                && argv.iter().any(|a| a == "touch")
                && argv.iter().any(|a| a == "--loop")
            {
                return true;
            }
        }
    }
    if cfg!(test) {
        return false;
    }
    let exe = std::env::current_exe().unwrap_or_else(|_| env.mod_dir.join("bin/menghua_core"));
    let out = OpenOptions::new()
        .create(true)
        .append(true)
        .open(env.log_dir.join("touch.log"))
        .map(Stdio::from)
        .unwrap_or_else(|_| Stdio::null());
    Command::new(exe)
        .arg("touch")
        .arg("--loop")
        .arg(std::process::id().to_string())
        .env("MODDIR", &env.mod_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(out)
        .spawn()
        .is_ok()
}

struct TouchLoopPidGuard {
    path: PathBuf,
    pid_s: String,
}

impl TouchLoopPidGuard {
    fn create(env: &SysEnv) -> Self {
        let path = env.touch_loop_pid_file();
        let pid_s = std::process::id().to_string();
        let _ = write_atomic(&path, &format!("{}\n", pid_s), 0o644, false);
        Self { path, pid_s }
    }
}

impl Drop for TouchLoopPidGuard {
    fn drop(&mut self) {
        if read_trimmed(&self.path).as_deref() == Some(self.pid_s.as_str()) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// 纯函数（V3.6.0 第 6 板块 `M01`）：判断亮屏下是否可跳过重复 `touchHidlTest` 5 寄存器下发。
pub(crate) fn should_skip_redundant_touch_apply(
    screen_on: bool,
    last_applied_rate: Option<i64>,
    target_rate: i64,
) -> bool {
    screen_on && last_applied_rate == Some(target_rate)
}

/// 常驻触控循环（由 `touch --loop <service_pid>` 拉起）。
pub fn run_loop(env: &SysEnv, parent_pid: u32) -> i32 {
    let _pid_guard = TouchLoopPidGuard::create(env);
    let _ = fs::remove_file(env.log_dir.join(".touch_fg"));
    let _ = fs::remove_file(env.log_dir.join(".touch_fg.ts"));
    log_touch(
        env,
        &format!(
            "touch loop start pid={} parent={}",
            std::process::id(),
            parent_pid
        ),
    );
    let mut last_sig = String::new();
    let mut last_en = 255u8;
    let mut last_avail = 255u8;
    let mut touch_bin: Option<PathBuf> = None;
    let mut last_applied_rate: Option<i64> = None;
    // V3.5.3 W4 F07：触控循环纯内存计数器（仅状态跳变或真亮屏 >=60s 惰性落盘；息屏/空载 0 写盘）。
    let mut stat_polls: u64 = 0;
    let mut stat_skips: u64 = 0;
    let mut stat_writes: u64 = 0;
    let mut last_stats_flush_s: i64 = 0;
    let mut last_flushed_counts: (u64, u64, u64) = (0, 0, 0);
    loop {
        if parent_pid > 1 && !pid_alive(parent_pid) {
            log_touch(env, &format!("touch loop exit: parent {} gone", parent_pid));
            return 0;
        }
        stat_polls = stat_polls.saturating_add(1);
        let cfg = read_touch_conf(env);
        // PERF-V360-01：触控与前台应用联动双关且无本模块待恢复归属时彻底静默，跳过 screen_is_on (0 fork) 并 5s 休眠。
        if cfg.enable == 0 && cfg.app_charge_enable == 0 && !(last_en == 1 || owned_state(env)) {
            stat_skips = stat_skips.saturating_add(1);
            last_applied_rate = None;
            clear_fg_cache(env);
            if last_sig != "disabled|idle" {
                log_touch(
                    env,
                    "disabled; app_charge=0 & no owned touch state -> idle sleep 5s (0 fork)",
                );
                last_sig = "disabled|idle".to_string();
            }
            last_en = 0;
            rotate_touch_log(env);
            thread::sleep(Duration::from_secs(5));
            continue;
        }
        if !touch_bin.as_deref().is_some_and(is_exec) {
            touch_bin = find_touch_bin();
        }
        // 前台应用联动：复用本循环维护 .touch_fg（零新增进程；绝不写触控寄存器）
        let bl_zero = crate::sys::read_backlight_brightness().is_some_and(|b| b <= 0);
        let mut poll_skipped = bl_zero;
        let on = if bl_zero {
            false
        } else {
            screen_is_on(env)
        };
        match plan_app_charge_fg(
            cfg.enable,
            cfg.auto_switch,
            cfg.app_charge_enable,
            on,
            touch_bin.is_some(),
        ) {
            AppChargeFgAction::Clear => clear_fg_cache(env),
            AppChargeFgAction::Refresh => {
                let _ = refresh_fg_if_due(env, mono_secs());
            }
            AppChargeFgAction::None => {}
        }
        let Some(bin) = touch_bin.clone() else {
            if poll_skipped {
                stat_skips = stat_skips.saturating_add(1);
            }
            last_applied_rate = None;
            if last_avail != 0 {
                log_touch(env, "touchHidlTest not found; waiting");
                last_avail = 0;
                write_state_with_stats(
                    env,
                    0,
                    cfg.enable,
                    cfg.rate,
                    0,
                    "bin_missing",
                    Some((stat_polls, stat_skips, stat_writes)),
                );
            }
            thread::sleep(Duration::from_secs(2));
            continue;
        };
        last_avail = 1;
        let (sig, rate, applied, note) = if cfg.enable == 1 {
            let (rate, _fg) = eff_touch_rate(env, &cfg, on);
            if !on {
                poll_skipped = true;
                last_applied_rate = None;
                (
                    format!("1|1|{}|0|screen_off", rate),
                    rate,
                    0u8,
                    "screen_off",
                )
            } else if should_skip_redundant_touch_apply(on, last_applied_rate, rate) {
                poll_skipped = true;
                last_applied_rate = Some(rate);
                (format!("1|1|{}|1|applied", rate), rate, 1u8, "applied")
            } else {
                stat_writes = stat_writes.saturating_add(1);
                if apply_rate(&bin, rate) {
                    last_applied_rate = Some(rate);
                    (format!("1|1|{}|1|applied", rate), rate, 1u8, "applied")
                } else {
                    last_applied_rate = None;
                    (
                        format!("1|1|{}|0|apply_error", rate),
                        rate,
                        0u8,
                        "apply_error",
                    )
                }
            }
        } else {
            last_applied_rate = None;
            // V3.3.0 4G（A05）：关闭态首轮且无本轮有效 `.touch_state` 接管记录时，
            // 绝不盲写 120Hz、绝不创建 `.touch_state`。
            let owned = last_en == 1 || owned_state(env);
            if !owned {
                stat_skips = stat_skips.saturating_add(1);
                if last_sig != "disabled|idle" {
                    log_touch(
                        env,
                        "disabled; no owned touch state -> skip restore 120Hz & state write",
                    );
                }
                last_sig = "disabled|idle".to_string();
                last_en = cfg.enable;
                rotate_touch_log(env);
                thread::sleep(Duration::from_secs(2));
                continue;
            }
            stat_writes = stat_writes.saturating_add(1);
            if restore_rate(&bin) {
                log_touch(env, "disabled; restore 120Hz");
                (
                    format!("1|0|{}|0|restored", cfg.rate),
                    cfg.rate,
                    0u8,
                    "restored",
                )
            } else {
                // 失败：保留 `.touch_state` 并记 restore_failed，下拍继续重试。
                log_touch(env, "disabled; restore failed -> keep state & retry");
                (
                    format!("1|0|{}|0|restore_failed", cfg.rate),
                    cfg.rate,
                    0u8,
                    "restore_failed",
                )
            }
        };
        if poll_skipped {
            stat_skips = stat_skips.saturating_add(1);
        }
        let now_s = mono_secs();
        let counts = (stat_polls, stat_skips, stat_writes);
        let lazy_flush = on
            && counts != last_flushed_counts
            && (last_stats_flush_s <= 0 || now_s.saturating_sub(last_stats_flush_s) >= 60);
        if sig != last_sig || lazy_flush {
            if sig != last_sig {
                match note {
                    "screen_off" => {
                        log_touch(env, &format!("apply paused: screen off (rate={}Hz)", rate));
                    }
                    "applied" => log_touch(env, &format!("apply rate={}Hz", rate)),
                    "apply_error" => log_touch(
                        env,
                        &format!("apply warning rate={}Hz (some registers failed)", rate),
                    ),
                    "restore_failed" => log_touch(env, "disabled; restore failed (retry next tick)"),
                    _ => {}
                }
                last_sig = sig;
            }
            write_state_with_stats(env, 1, cfg.enable, rate, applied, note, Some(counts));
            last_stats_flush_s = now_s;
            last_flushed_counts = counts;
        }
        // restore_failed 时保留 last_en=1 以便下一拍重试恢复。
        last_en = if note == "restore_failed" { 1 } else { cfg.enable };
        rotate_touch_log(env);
        thread::sleep(Duration::from_secs(2));
    }
}

/// 触控 XML 需要的 SELinux 上下文（与 `/odm/firmware/tp/24811` 原厂文件一致）。
pub const TOUCH_XML_CONTEXT: &str = "u:object_r:vendor_configs_file:s0";
const TOUCH_XML_CONTEXT_TAG: &str = "vendor_configs_file";

/// 回读 `ls -Z` 输出判定上下文是否已生效（fail-closed 的第二道门）。
pub fn context_verified(ls_z_output: &str) -> bool {
    ls_z_output.contains(TOUCH_XML_CONTEXT_TAG)
}

fn overlay_state_path(env: &SysEnv) -> PathBuf {
    env.log_dir.join(".touch_overlay")
}

/// 写入最近一次 overlay 结果：`state=ok|partial|skipped|chcon_failed` + `detail=`。
pub fn write_overlay_state(env: &SysEnv, state: &str, detail: &str) {
    let body = format!(
        "state={}\ndetail={}\nupdated={}\n",
        state,
        detail.replace('\n', " "),
        epoch_secs()
    );
    let _ = write_atomic(&overlay_state_path(env), &body, 0o644, false);
}

/// 读取 overlay 状态（未执行过时返回 `unknown`）。
pub fn read_overlay_state(env: &SysEnv) -> String {
    read_full(&overlay_state_path(env))
        .and_then(|t| {
            t.lines()
                .find_map(|l| l.strip_prefix("state=").map(|s| s.trim().to_string()))
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

/// 命令执行器抽象（单测可注入 mock，不真正执行 chmod/chown/chcon/ls/mount）。
type CmdRunner<'a> = dyn Fn(&str, &[&str]) -> (bool, String) + 'a;

fn run_real(bin: &str, args: &[&str]) -> (bool, String) {
    match Command::new(find_cmd(bin)).args(args).output() {
        Ok(o) => (
            o.status.success(),
            String::from_utf8_lossy(&o.stdout).to_string(),
        ),
        Err(_) => (false, String::new()),
    }
}

/// 早期启动触控 XML overlay（对齐 `post-fs-data.sh` 的 `setup_touch_overlay`）。
/// 路径可用 `MHT_TOUCH_SRC_DIR` / `MHT_TOUCH_DST_DIR` 注入；`dry_run` 时只记日志。
pub fn apply_post_fs_data_mount(env: &SysEnv) -> i32 {
    let src = std::env::var("MHT_TOUCH_SRC_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| env.mod_dir.join("touch/odm/firmware/tp/24811"));
    let dst = std::env::var("MHT_TOUCH_DST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/odm/firmware/tp/24811"));
    apply_post_fs_data_mount_with(env, &src, &dst, &run_real)
}

/// 核心实现（`run` 可注入）。
///
/// fail-closed：对每个 XML 依次执行
/// `chmod 0644` → `chown 0:0` → `chcon u:object_r:vendor_configs_file:s0` → `ls -Z` 回读校验；
/// **任意一步失败都直接跳过该文件、不执行 `mount --bind`**（保留原厂 XML），并记录原因。
/// 不再使用 toybox 0.8.13 不支持的 `--reference` 写法，也不再有 overlayfs 回退。
pub(crate) fn apply_post_fs_data_mount_with(
    env: &SysEnv,
    src: &Path,
    dst: &Path,
    run: &CmdRunner<'_>,
) -> i32 {
    let cfg = read_touch_conf(env);
    if cfg.enable == 0 {
        log_mount(env, "TOUCH_ENABLE=0, skip XML overlay");
        write_overlay_state(env, "skipped", "TOUCH_ENABLE=0");
        return 0;
    }
    if !src.is_dir() {
        write_overlay_state(env, "skipped", "src_dir_missing");
        return 0;
    }
    // Ace 5 Pro（PKR110）专属 24811 面板 XML 死锁本机硬件；外机一律不挂载。
    if !crate::device::is_pkr110_model(&crate::sys::get_device_model(env)) {
        log_mount(env, "non-PKR110 device, skip XML overlay");
        write_overlay_state(env, "skipped", "non_pkr110");
        return 0;
    }
    if env.dry_run {
        log_mount(env, "dry_run: skip XML overlay");
        write_overlay_state(env, "skipped", "dry_run");
        return 0;
    }
    let mut tries = 0;
    while tries < 10 && !dst.is_dir() {
        thread::sleep(Duration::from_millis(500));
        tries += 1;
    }
    if !dst.is_dir() {
        log_mount(
            env,
            &format!("target {} not found, skip XML overlay", dst.display()),
        );
        write_overlay_state(env, "skipped", "dst_dir_missing");
        return 0;
    }
    let mounts = read_full(Path::new("/proc/mounts")).unwrap_or_default();
    let mut ok = 0u32;
    let mut fail = 0u32;
    let mut chcon_failed = 0u32;
    let mut total = 0u32;
    if let Ok(entries) = fs::read_dir(src) {
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("xml"))
            .collect();
        files.sort();
        for f in files {
            total += 1;
            let Some(bn) = f.file_name() else {
                continue;
            };
            let target = dst.join(bn);
            let bn_s = bn.to_string_lossy().to_string();
            if !target.is_file() {
                fail += 1;
                log_mount(env, &format!("XML overlay: target missing for {}", bn_s));
                continue;
            }
            let needle = format!(" {} ", target.display());
            if mounts.contains(&needle) {
                ok += 1;
                continue;
            }
            let src_s = f.to_string_lossy().to_string();
            let dst_s = target.to_string_lossy().to_string();
            // 1) 显式权限/属主（不再使用 toybox 0.8.13 不支持的 --reference）
            if !run("chmod", &["0644", &src_s]).0 {
                chcon_failed += 1;
                log_mount(env, &format!("XML overlay: chmod failed for {}", bn_s));
                continue;
            }
            if !run("chown", &["0:0", &src_s]).0 {
                chcon_failed += 1;
                log_mount(env, &format!("XML overlay: chown failed for {}", bn_s));
                continue;
            }
            // 2) 显式 SELinux 上下文（第一道门：退出码必须为 0）
            if !run("chcon", &[TOUCH_XML_CONTEXT, &src_s]).0 {
                chcon_failed += 1;
                log_mount(
                    env,
                    &format!(
                        "XML overlay: chcon failed for {} (context={})",
                        bn_s, TOUCH_XML_CONTEXT
                    ),
                );
                continue;
            }
            // 3) 回读校验（第二道门：ls -Z 必须包含 vendor_configs_file）
            let (ls_ok, ls_out) = run("ls", &["-Z", &src_s]);
            if !ls_ok || !context_verified(&ls_out) {
                chcon_failed += 1;
                log_mount(
                    env,
                    &format!(
                        "XML overlay: context verify failed for {} (ls -Z: {})",
                        bn_s,
                        ls_out.trim().replace('\n', " ")
                    ),
                );
                continue;
            }
            // 4) 两道门都通过才允许 bind
            if run("mount", &["--bind", &src_s, &dst_s]).0 {
                ok += 1;
            } else {
                fail += 1;
                log_mount(env, &format!("XML overlay: bind failed for {}", bn_s));
            }
        }
    }
    let state = if total == 0 {
        "skipped"
    } else if chcon_failed > 0 {
        "chcon_failed"
    } else if ok == total {
        "ok"
    } else {
        "partial"
    };
    log_mount(
        env,
        &format!(
            "XML overlay done: bind ok={} fail={} chcon_failed={}",
            ok, fail, chcon_failed
        ),
    );
    write_overlay_state(
        env,
        state,
        &format!(
            "ok={} fail={} chcon_failed={} total={}",
            ok, fail, chcon_failed, total
        ),
    );
    0
}

/// 服务启动时确保触控循环在运行（对齐 `touch_loop_ensure`）。
pub fn ensure(env: &SysEnv) -> bool {
    ensure_loop(env)
}
