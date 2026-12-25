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
}

impl Default for TouchConfig {
    fn default() -> Self {
        Self {
            enable: 1,
            rate: TOUCH_RATE_DEFAULT,
            auto_switch: 0,
            rate_global: TOUCH_RATE_DEFAULT,
        }
    }
}

pub fn read_touch_conf(env: &SysEnv) -> TouchConfig {
    let mut cfg = TouchConfig::default();
    let mut rate_global: Option<i64> = None;
    if let Some(txt) = read_full(&env.conf_path) {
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
    let body = format!(
        "available={}\nenabled={}\nrate={}\napplied={}\nnote={}\nupdated={}\n",
        available,
        enabled,
        rate,
        applied,
        note,
        epoch_secs()
    );
    write_atomic(&env.log_dir.join(".touch_state"), &body, 0o644, false).is_ok()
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

fn write_fg_ts(env: &SysEnv) {
    let _ = write_atomic(
        &env.log_dir.join(".touch_fg.ts"),
        &format!("{}\n", mono_secs()),
        0o644,
        false,
    );
}

fn valid_pkg(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
}

/// 查询一次前台应用并写缓存（对齐 `fg_pkg_query`）。
pub fn fg_pkg_query(env: &SysEnv) -> Option<String> {
    write_fg_ts(env);
    let out = Command::new(find_cmd("dumpsys"))
        .args(["activity", "activities"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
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
                let _ = fs::write(env.log_dir.join(".touch_fg"), "");
                return None;
            }
            let _ = write_atomic(
                &env.log_dir.join(".touch_fg"),
                &format!("{}\n", pkg),
                0o644,
                false,
            );
            return Some(pkg.to_string());
        }
    }
    None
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

pub fn restore_rate(bin: &Path) {
    for (reg, val) in [(182i64, 120i64), (183, 0), (184, 0)] {
        let _ = Command::new(bin)
            .arg("-c")
            .arg("wo")
            .arg("0")
            .arg(reg.to_string())
            .arg(val.to_string())
            .output();
    }
}

pub fn apply_once(env: &SysEnv) -> i32 {
    let cfg = read_touch_conf(env);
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
        }
    } else {
        restore_rate(&bin);
        write_state(env, 1, 0, cfg.rate, 0, "restored");
    }
    0
}

pub fn restore(env: &SysEnv) -> i32 {
    let cfg = read_touch_conf(env);
    if let Some(bin) = find_touch_bin() {
        restore_rate(&bin);
        write_state(env, 1, 0, cfg.rate, 0, "restored");
        log_touch(env, "restore: 120Hz / flags off");
    } else {
        write_state(env, 0, 0, cfg.rate, 0, "bin_missing");
        log_touch(env, "restore skipped: touchHidlTest not found");
    }
    0
}

fn ensure_loop(env: &SysEnv) -> bool {
    let md = env.mod_dir.to_string_lossy().to_string();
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

/// 常驻触控循环（由 `touch --loop <service_pid>` 拉起）。
pub fn run_loop(env: &SysEnv, parent_pid: u32) -> i32 {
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
    loop {
        if parent_pid > 1 && !pid_alive(parent_pid) {
            log_touch(env, &format!("touch loop exit: parent {} gone", parent_pid));
            return 0;
        }
        let cfg = read_touch_conf(env);
        if touch_bin.as_deref().is_none_or(|p| !is_exec(p)) {
            touch_bin = find_touch_bin();
        }
        let Some(bin) = touch_bin.clone() else {
            if last_avail != 0 {
                log_touch(env, "touchHidlTest not found; waiting");
                last_avail = 0;
            }
            write_state(env, 0, cfg.enable, cfg.rate, 0, "bin_missing");
            thread::sleep(Duration::from_secs(2));
            continue;
        };
        last_avail = 1;
        let (sig, rate, applied, note) = if cfg.enable == 1 {
            let on = screen_is_on(env);
            let (rate, _fg) = eff_touch_rate(env, &cfg, on);
            if !on {
                (
                    format!("1|1|{}|0|screen_off", rate),
                    rate,
                    0u8,
                    "screen_off",
                )
            } else if apply_rate(&bin, rate) {
                (format!("1|1|{}|1|applied", rate), rate, 1u8, "applied")
            } else {
                (
                    format!("1|1|{}|0|apply_error", rate),
                    rate,
                    0u8,
                    "apply_error",
                )
            }
        } else {
            if last_en != 0 {
                restore_rate(&bin);
                log_touch(env, "disabled; restore 120Hz");
            }
            (
                format!("1|0|{}|0|restored", cfg.rate),
                cfg.rate,
                0u8,
                "restored",
            )
        };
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
                _ => {}
            }
            write_state(env, 1, cfg.enable, rate, applied, note);
            last_sig = sig;
        }
        last_en = cfg.enable;
        rotate_touch_log(env);
        thread::sleep(Duration::from_secs(2));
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
    let cfg = read_touch_conf(env);
    if cfg.enable == 0 {
        log_mount(env, "TOUCH_ENABLE=0, skip XML overlay");
        return 0;
    }
    if !src.is_dir() {
        return 0;
    }
    if env.dry_run {
        log_mount(env, "dry_run: skip XML overlay");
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
        return 0;
    }
    let mounts = read_full(Path::new("/proc/mounts")).unwrap_or_default();
    let mut ok = 0u32;
    let mut fail = 0u32;
    if let Ok(entries) = fs::read_dir(&src) {
        for ent in entries.flatten() {
            let f = ent.path();
            if f.extension().and_then(|s| s.to_str()) != Some("xml") {
                continue;
            }
            let Some(bn) = f.file_name() else {
                continue;
            };
            let target = dst.join(bn);
            if !target.is_file() {
                fail += 1;
                continue;
            }
            let needle = format!(" {} ", target.display());
            if mounts.contains(&needle) {
                ok += 1;
                continue;
            }
            for cmd in ["chmod", "chown", "chcon"] {
                let _ = Command::new(find_cmd(cmd))
                    .arg("--reference")
                    .arg(&target)
                    .arg(&f)
                    .output();
            }
            let st = Command::new(find_cmd("mount"))
                .arg("--bind")
                .arg(&f)
                .arg(&target)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            if st {
                ok += 1;
            } else {
                fail += 1;
            }
        }
    }
    if ok == 0 && fail > 0 {
        let upper = PathBuf::from("/data/local/tmp/menghua_ace5pro_touch_upper");
        let work = PathBuf::from("/data/local/tmp/menghua_ace5pro_touch_work");
        let _ = fs::remove_dir_all(&upper);
        let _ = fs::remove_dir_all(&work);
        let _ = fs::create_dir_all(&upper);
        let _ = fs::create_dir_all(&work);
        let _ = Command::new(find_cmd("cp"))
            .arg("-af")
            .arg(format!("{}/.", src.display()))
            .arg(&upper)
            .output();
        let st = Command::new(find_cmd("mount"))
            .arg("-t")
            .arg("overlay")
            .arg("overlay")
            .arg("-o")
            .arg(format!(
                "lowerdir={},upperdir={},workdir={}",
                dst.display(),
                upper.display(),
                work.display()
            ))
            .arg(&dst)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if st {
            log_mount(env, "XML overlay fallback ok (overlayfs)");
            return 0;
        }
        log_mount(env, "XML overlay fallback failed");
    }
    log_mount(
        env,
        &format!("XML overlay done: bind ok={} fail={}", ok, fail),
    );
    0
}

/// 服务启动时确保触控循环在运行（对齐 `touch_loop_ensure`）。
pub fn ensure(env: &SysEnv) -> bool {
    ensure_loop(env)
}
