// SPDX-License-Identifier: GPL-2.0-only
// 梦华 Ace 5 Pro 独占：2% 防超级省电驻留（对齐 Shell `low_batt_hold_*` 与 `super_ps_*`）。

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use crate::sys::{
    find_cmd, format_ymd_hms, pid_alive, read_proc_argv, read_trimmed, send_signal, SysEnv,
};

pub const POLICY_XML_DEFAULT: &str = "/data/system/oplus_devicepolicy_data_customize.xml";
pub const POLICY_KEY: &str = "oplus_diable_super_power_saving_mode";

pub fn policy_xml() -> PathBuf {
    std::env::var("MHT_SUPER_PS_XML")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(POLICY_XML_DEFAULT))
}

pub fn backup_file(env: &SysEnv) -> PathBuf {
    env.log_dir.join("devicepolicy.orig.xml")
}

pub fn orig_state_file(env: &SysEnv) -> PathBuf {
    env.log_dir.join(".devicepolicy.orig")
}

pub fn applied_file(env: &SysEnv) -> PathBuf {
    env.log_dir.join(".devicepolicy.applied")
}

pub fn version_file(env: &SysEnv) -> PathBuf {
    env.log_dir.join(".devicepolicy.ver")
}

pub fn applied(env: &SysEnv) -> bool {
    applied_file(env).is_file()
}

fn current_build() -> String {
    Command::new(find_cmd("getprop"))
        .arg("ro.build.display.id")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn policy_set(val: &str) -> bool {
    let call = format!(
        "service call oplusdevicepolicy 1 s16 {} s16 {} i32 1",
        POLICY_KEY, val
    );
    Command::new(find_cmd("su"))
        .arg("1000")
        .arg("-c")
        .arg(&call)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn policy_get() -> bool {
    let call = format!(
        "service call oplusdevicepolicy 4 s16 {} i32 1",
        POLICY_KEY
    );
    Command::new(find_cmd("su"))
        .arg("1000")
        .arg("-c")
        .arg(&call)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("t.r.u.e"))
        .unwrap_or(false)
}

/// 备份原生策略 XML 并记录系统版本（对齐 `super_ps_policy_backup`）。
pub fn backup(env: &SysEnv, xml: &Path) -> bool {
    let _ = fs::create_dir_all(&env.log_dir);
    let bf = backup_file(env);
    let sf = orig_state_file(env);
    if xml.is_file() {
        let copied = fs::copy(xml, &bf);
        if copied.is_err() {
            return false;
        }
        if fs::write(&sf, "existed\n").is_err() {
            return false;
        }
    } else {
        if bf.exists() && fs::remove_file(&bf).is_err() {
            return false;
        }
        if fs::write(&sf, "absent\n").is_err() {
            return false;
        }
    }
    let _ = fs::write(version_file(env), format!("{}\n", current_build()));
    true
}

/// 启用原生防超级省电策略（对齐 `super_ps_native_apply`）。
pub fn native_apply(env: &SysEnv, xml: &Path) -> bool {
    if !orig_state_file(env).is_file() && !backup(env, xml) {
        return false;
    }
    if !env.dry_run && !policy_set("true") {
        return false;
    }
    if !env.dry_run {
        thread::sleep(Duration::from_secs(1));
        if !policy_get() {
            return false;
        }
    }
    let _ = fs::write(applied_file(env), "");
    true
}

/// 恢复原生策略与原始 XML（对齐 `super_ps_native_restore`）。
pub fn native_restore(env: &SysEnv, xml: &Path) -> bool {
    if !env.dry_run {
        let _ = policy_set("false");
        thread::sleep(Duration::from_secs(1));
    }
    let sf = orig_state_file(env);
    let bf = backup_file(env);
    if let Some(orig) = read_trimmed(&sf) {
        if orig == "existed" && bf.is_file() {
            // V3.3.0 4F（A09）：整文件还原失败时保留备份并返回 false，绝不清理 orig_state/backup。
            if fs::copy(&bf, xml).is_err() {
                return false;
            }
            let _ = Command::new(find_cmd("chown"))
                .arg("system:system")
                .arg(xml)
                .output();
            let _ = Command::new(find_cmd("chmod"))
                .arg("0600")
                .arg(xml)
                .output();
            let _ = Command::new(find_cmd("restorecon")).arg(xml).output();
        } else if orig == "absent" && xml.exists() && fs::remove_file(xml).is_err() {
            return false;
        }
        if fs::remove_file(&sf).is_err() && sf.exists() {
            return false;
        }
        let _ = fs::remove_file(&bf);
        let _ = fs::remove_file(version_file(env));
    }
    let _ = fs::remove_file(applied_file(env));
    true
}

/// 按开关/模式同步原生策略（对齐 `super_ps_sync`）。
pub fn sync(env: &SysEnv, enable: u8, mode: &str, xml: &Path) -> bool {
    if enable == 1 && mode == "native" {
        let _ = native_apply(env, xml);
    } else if applied(env) {
        let _ = native_restore(env, xml);
    }
    true
}

/// 原生备份是否来自旧系统版本（`OTA_SUPER_PS_WARN`）。
pub fn backup_old(env: &SysEnv, cur_build: &str, enable: u8, mode: &str) -> bool {
    if enable != 1 || mode != "native" {
        return false;
    }
    if !backup_file(env).is_file() {
        return false;
    }
    let ver = read_trimmed(&version_file(env)).unwrap_or_default();
    ver.is_empty() || ver != cur_build
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoldDecision {
    pub reset_fake: bool,
    pub apply_native: bool,
    pub restore_native: bool,
    pub fake2: bool,
    pub sleep_secs: u64,
}

fn interval_for(soc: i64) -> u64 {
    if soc <= 5 {
        3
    } else if soc <= 20 {
        10
    } else if soc <= 80 {
        120
    } else {
        240
    }
}

/// 低电驻留状态机（纯函数，便于离线单测）。
pub fn decide(
    enable: u8,
    mode: &str,
    soc: Option<i64>,
    charging: bool,
    faked: bool,
    native_applied: bool,
) -> HoldDecision {
    if enable != 1 {
        return HoldDecision {
            reset_fake: faked,
            apply_native: false,
            restore_native: native_applied,
            fake2: false,
            sleep_secs: 30,
        };
    }
    if mode == "native" {
        return HoldDecision {
            reset_fake: faked,
            apply_native: !native_applied,
            restore_native: false,
            fake2: false,
            sleep_secs: 60,
        };
    }
    let Some(s) = soc else {
        return HoldDecision {
            reset_fake: false,
            apply_native: false,
            restore_native: native_applied,
            fake2: false,
            sleep_secs: 30,
        };
    };
    let interval = interval_for(s);
    let fake2 = s <= 2 && !charging && !faked;
    let reset_fake = faked && (s > 2 || charging);
    HoldDecision {
        reset_fake,
        apply_native: false,
        restore_native: native_applied,
        fake2,
        sleep_secs: interval,
    }
}

fn battery_cmd(env: &SysEnv, args: &[&str]) {
    if env.dry_run {
        return;
    }
    let _ = Command::new(find_cmd("dumpsys"))
        .arg("battery")
        .args(args)
        .output();
}

fn read_soc() -> Option<i64> {
    read_trimmed(Path::new("/sys/class/power_supply/battery/capacity"))
        .and_then(|s| s.parse::<i64>().ok())
}

fn read_charging(env: &SysEnv) -> bool {
    if read_trimmed(&env.usb_online_file).as_deref() == Some("1") {
        return true;
    }
    match read_trimmed(Path::new("/sys/class/oplus_chg/wireless/wireless_mode")) {
        Some(v) => !v.is_empty() && v != "0",
        None => false,
    }
}

fn log_lb(env: &SysEnv, msg: &str) {
    let path = env.log_dir.join("low_batt.log");
    let _ = fs::create_dir_all(&env.log_dir);
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{}] {}", format_ymd_hms(), msg);
    }
}

/// 常驻低电驻留循环（由 `low-batt --parent <pid>` 拉起）。
pub fn hold_loop(env: &SysEnv, parent_pid: u32, xml: &Path) -> i32 {
    let mut faked = false;
    log_lb(env, &format!("low_batt_hold loop start (parent={})", parent_pid));
    loop {
        if parent_pid > 1 && !pid_alive(parent_pid) {
            log_lb(
                env,
                &format!("low_batt_hold loop exit (parent {} gone)", parent_pid),
            );
            return 0;
        }
        let (cfg, _) = crate::config::load_config_and_policy(env);
        // V3.3.0 4F（M01）：关闭且未应用原生策略时直接退出，不进入 30s 周期读取循环。
        if cfg.low_batt_hold_enable == 0 && !applied(env) {
            log_lb(env, "low_batt_hold loop exit (disabled & nothing applied)");
            return 0;
        }
        let mode = cfg.low_batt_hold_mode.as_str();
        let soc = read_soc();
        let charging = read_charging(env);
        let native = applied(env);
        let d = decide(cfg.low_batt_hold_enable, mode, soc, charging, faked, native);
        if d.reset_fake {
            battery_cmd(env, &["reset"]);
            faked = false;
            log_lb(
                env,
                &format!(
                    "low_batt_hold reset (soc={} chg={})",
                    soc.unwrap_or(-1),
                    u8::from(charging)
                ),
            );
        }
        if d.restore_native {
            let _ = native_restore(env, xml);
            log_lb(env, "super_ps native restored");
        }
        if d.apply_native && native_apply(env, xml) {
            log_lb(env, "super_ps native applied");
        }
        if d.fake2 {
            battery_cmd(env, &["set", "level", "2"]);
            faked = true;
            log_lb(
                env,
                &format!("low_batt_hold fake=2 (soc={})", soc.unwrap_or(-1)),
            );
        }
        thread::sleep(Duration::from_secs(d.sleep_secs));
    }
}

fn ppid_of(pid: u32) -> Option<u32> {
    let txt = fs::read_to_string(format!("/proc/{}/stat", pid)).ok()?;
    let close = txt.rfind(')')?;
    let rest = txt.get(close + 1..)?;
    rest.split_whitespace().nth(1)?.parse::<u32>().ok()
}

fn pid_file(env: &SysEnv) -> PathBuf {
    env.log_dir.join(".low_batt.pid")
}

fn read_pid_file(env: &SysEnv) -> Option<u32> {
    read_trimmed(&pid_file(env)).and_then(|s| s.parse::<u32>().ok())
}

fn pid_is_ours(pid: u32, env: &SysEnv) -> bool {
    if !pid_alive(pid) {
        return false;
    }
    let md = env.mod_dir.to_string_lossy().to_string();
    match read_proc_argv(pid) {
        Some(argv) => argv.iter().any(|a| a.contains(&md)),
        None => true,
    }
}

fn kill_stale(env: &SysEnv, pid: u32) {
    if pid_is_ours(pid, env) {
        send_signal(pid, 15);
        thread::sleep(Duration::from_secs(1));
        send_signal(pid, 9);
    }
}

/// 确保低电驻留守护在运行（对齐 `low_batt_hold_ensure`）。
pub fn ensure(env: &SysEnv, _xml: &Path) -> i32 {
    // V3.3.0 4F（M01）：关闭且未应用原生策略时无需常驻低电守护。
    let (cfg, _) = crate::config::load_config_and_policy(env);
    if cfg.low_batt_hold_enable == 0 && !applied(env) {
        if let Some(opid) = read_pid_file(env) {
            kill_stale(env, opid);
        }
        let _ = fs::remove_file(pid_file(env));
        return 0;
    }
    if let Some(opid) = read_pid_file(env) {
        if pid_is_ours(opid, env) && ppid_of(opid) == Some(std::process::id()) {
            return 0;
        }
        kill_stale(env, opid);
    }
    let _ = fs::remove_file(pid_file(env));
    if cfg!(test) {
        return 0;
    }
    let exe = std::env::current_exe().unwrap_or_else(|_| env.mod_dir.join("bin/menghua_core"));
    let log = env
        .log_dir
        .join("low_batt.log");
    let out = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
        .map(std::process::Stdio::from)
        .unwrap_or_else(|_| std::process::Stdio::null());
    let child = Command::new(exe)
        .arg("low-batt")
        .arg("--parent")
        .arg(std::process::id().to_string())
        .env("MODDIR", &env.mod_dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(out)
        .spawn();
    if let Ok(c) = child {
        let _ = fs::write(pid_file(env), format!("{}\n", c.id()));
        0
    } else {
        1
    }
}

/// 停止低电驻留守护并恢复真实电量（对齐 `low_batt_hold_stop`）。
pub fn stop(env: &SysEnv, xml: &Path) {
    if let Some(opid) = read_pid_file(env) {
        kill_stale(env, opid);
    }
    let _ = fs::remove_file(pid_file(env));
    if applied(env) {
        let _ = native_restore(env, xml);
    }
    battery_cmd(env, &["reset"]);
}
