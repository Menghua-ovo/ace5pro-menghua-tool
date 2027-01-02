// SPDX-License-Identifier: GPL-2.0-only
// WebUI 服务运维、日志导出、诊断包、规则管理、壁纸与壳安装命令。

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::config::{conf_update_keys, load_config_and_policy};
use crate::sys::{
    clear_all_forces, clear_control_forces, clear_kernel_hooks, find_cmd, find_module_pids,
    find_module_pids_fast, format_compact_ts, format_ymd_hms, ht_hold_clear, kill_module_procs,
    parse_u64_strict, read_trimmed, shell_temp_inject_clear, sync_plc_force_buck,
    write_atomic, SysEnv,
};

use super::csv::validate_csv_name;
use super::{err_out, getprop_value, tail_lines, uname_r};
pub fn cmd_stop_and_clear(env: &SysEnv) -> String {
    kill_module_procs(env, true);
    clear_all_forces(env, false);
    let _ = sync_plc_force_buck(env, false);
    clear_kernel_hooks(env);
    shell_temp_inject_clear(env);
    ht_hold_clear(env);
    let touch_ok = u8::from(crate::touch::restore(env) == 0);
    let restore_mv =
        crate::ddrc::effective_restore_target_mv(env, &crate::ddrc::probe_ddrc_summary(env));
    let shutdown_ok = u8::from(crate::service::sync_shutdown_voltage(
        env, 0, restore_mv, restore_mv, 0,
    ));
    crate::low_batt::stop(env, &crate::low_batt::policy_xml());
    crate::display_oc::stop(env);
    let _ = fs::remove_file(env.thermal_file());
    let _ = fs::remove_file(env.state_file());
    let _ = fs::remove_file(env.wait_pid_file());
    crate::adv_info::clear_session_adv_info(env);
    let _ = crate::charge_limit::temp_full_set(env, false);
    let _ = crate::proto_preset::proto_preset_set(env, crate::proto_preset::ProtoPreset::Auto);
    let _ = crate::sys::mmi_set_enable(env, true);
    if env.log_file().is_file() {
        if let Ok(mut f) = OpenOptions::new().append(true).open(env.log_file()) {
            let _ = writeln!(f, "[{}] STOP_AND_CLEAR", format_ymd_hms());
        }
    }
    format!(
        "RESULT=ok\nCODE=ok\nTOUCH_RESTORE_OK={}\nSHUTDOWN_RESTORE_OK={}\n",
        touch_ok, shutdown_ok
    )
}

pub fn cmd_clear_forces(env: &SysEnv) -> (i32, String) {
    let pids = find_module_pids_fast(env);
    if pids.ctl_pid != 0 {
        return (1, err_out("controller_running", None));
    }
    clear_all_forces(env, false);
    let _ = sync_plc_force_buck(env, false);
    let _ = crate::proto_preset::proto_preset_set(env, crate::proto_preset::ProtoPreset::Auto);
    (0, "RESULT=ok\nCODE=ok\n".to_string())
}

pub fn cmd_restart_service(env: &SysEnv) -> (i32, String) {
    // 单测中 current_exe() 是测试 harness，禁止递归拉起 service-daemon。
    if cfg!(test) {
        return (0, "RESULT=ok\nCODE=ok\n".to_string());
    }
    kill_module_procs(env, true);
    clear_control_forces(env, false);
    let _ = sync_plc_force_buck(env, false);
    clear_kernel_hooks(env);
    shell_temp_inject_clear(env);
    let _ = fs::remove_file(env.thermal_file());
    let _ = fs::remove_file(env.state_file());
    let _ = fs::remove_file(env.wait_pid_file());
    // Preserve `.session_adv` when restarting while still plugged in (dmesg may have rotated).
    if read_trimmed(&env.usb_online_file).as_deref() != Some("1") {
        crate::adv_info::clear_session_adv_info(env);
    }
    let _ = fs::remove_dir_all(env.service_lock_dir());

    let self_exe = std::env::current_exe().unwrap_or_else(|_| env.mod_dir.join("bin/cvchg"));
    let spawn_ok = Command::new(&self_exe)
        .arg("service-daemon")
        .env("MODDIR", &env.mod_dir)
        .env("LOG_DIR", &env.log_dir)
        .env("CONF", &env.conf_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    if !spawn_ok {
        return (1, err_out("service_start_failed", Some("spawn")));
    }

    for _ in 0..10 {
        let pids = find_module_pids(env);
        if pids.svc_pid != 0 {
            return (0, format!("RESULT=ok\nCODE=ok\nSVC_PID={}\n", pids.svc_pid));
        }
        thread::sleep(Duration::from_millis(200));
    }

    (1, err_out("service_start_failed", Some("no_svc_pid")))
}


pub fn cmd_logs(env: &SysEnv, n_arg: Option<&str>) -> String {
    let n = n_arg
        .and_then(parse_u64_strict)
        .filter(|&v| v <= 99999)
        .map(|v| (v as usize).clamp(10, 300))
        .unwrap_or(120);
    format!(
        "RESULT=ok\nLOG_PATH={}\n---BEGIN---\n{}",
        env.log_file().display(),
        tail_lines(&env.log_file(), n)
    )
}


pub fn cmd_export(env: &SysEnv, kind: &str, args: &[String]) -> (i32, String) {
    if fs::create_dir_all(&env.export_dir).is_err() {
        return (1, err_out("mkdir_failed", None));
    }
    match kind {
        "log" => {
            let src = env.log_file();
            if !src.is_file() {
                return (1, err_out("not_found", None));
            }
            let out = env
                .export_dir
                .join(format!("menghua_tempo-{}.log", format_compact_ts()));
            if fs::copy(&src, &out).is_err() {
                return (1, err_out("copy_failed", None));
            }
            (0, format!("RESULT=ok\nPATH={}\n", out.display()))
        }
        "csv" => {
            let bn = args.first().map(|s| s.as_str()).unwrap_or("");
            if !validate_csv_name(bn) {
                return (1, err_out("invalid_filename", None));
            }
            let src = env.log_dir.join(bn);
            if !src.is_file() {
                return (1, err_out("not_found", None));
            }
            let out = env.export_dir.join(bn);
            if fs::copy(&src, &out).is_err() {
                return (1, err_out("copy_failed", None));
            }
            (0, format!("RESULT=ok\nPATH={}\n", out.display()))
        }
        "bundle" => {
            let mut selected_csv: Option<&str> = None;
            let mut include_dmesg = true;
            for raw in args {
                if let Some(v) = raw.strip_prefix("dmesg=") {
                    include_dmesg = v != "0" && !v.eq_ignore_ascii_case("false");
                } else if let Some(v) = raw.strip_prefix("csv=") {
                    if !v.is_empty() {
                        selected_csv = Some(v);
                    }
                } else if validate_csv_name(raw) {
                    selected_csv = Some(raw.as_str());
                }
            }
            match crate::bundle::export_diag_bundle(env, selected_csv, include_dmesg) {
                Ok(rep) => (
                    0,
                    format!(
                        "RESULT=ok\nCODE=ok\nPATH={}\nSIZE={}\nBYTES={}\nFILES={}\nCSV_COUNT={}\nDMESG_LINES={}\n",
                        rep.path.display(),
                        rep.bytes,
                        rep.bytes,
                        rep.files,
                        rep.csv_count,
                        rep.dmesg_lines
                    ),
                ),
                Err(code) => (1, err_out(code, None)),
            }
        }
        _ => (1, err_out("invalid_arg", None)),
    }
}

fn validate_pkg(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg.len() <= 128
        && pkg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
}

/// V3.3.0 4G（N31）：仅用于只读列表类入口（读失败按空列表展示，不参与覆盖写）。
#[allow(dead_code)]
fn read_kv_file(path: &Path) -> Vec<(String, String)> {
    crate::sys::try_read_kv_file(path).unwrap_or_default()
}

fn write_kv_file(path: &Path, pairs: &[(String, String)]) -> bool {
    let mut body = String::new();
    for (k, v) in pairs {
        body.push_str(k);
        body.push('=');
        body.push_str(v);
        body.push('\n');
    }
    write_atomic(path, &body, 0o644, true).is_ok()
}


fn foreground_pkg() -> String {
    let Ok(out) = Command::new(find_cmd("dumpsys"))
        .args(["activity", "activities"])
        .output()
    else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if !line.contains("ResumedActivity") {
            continue;
        }
        for tok in line.split_whitespace() {
            if let Some((pkg, _)) = tok
                .split_once('/')
                .filter(|(pkg, _)| validate_pkg(pkg))
            {
                return pkg.to_string();
            }
        }
    }
    String::new()
}


pub fn cmd_touch_rules(env: &SysEnv, args: &[String]) -> (i32, String) {
    let act = args.first().map(|s| s.as_str()).unwrap_or("");
    let rules_path = env.mod_dir.join("touch_rules.conf");
    match act {
        "list" => {
            let rules = match crate::sys::try_read_kv_file(&rules_path) {
                Ok(v) => v,
                Err(_) => return (1, err_out("read_failed", None)),
            };
            let mut out = String::from("RESULT=ok\n");
            for (i, (k, v)) in rules.iter().enumerate() {
                out.push_str(&format!(
                    "RULE_{}_PKG={}\nRULE_{}_RATE={}\n",
                    i + 1,
                    k,
                    i + 1,
                    v
                ));
            }
            out.push_str(&format!("RULE_COUNT={}\n", rules.len()));
            (0, out)
        }
        "add" => {
            let pkg = args.get(1).map(|s| s.as_str()).unwrap_or("").trim();
            let rate_s = args.get(2).map(|s| s.as_str()).unwrap_or("").trim();
            if !validate_pkg(pkg) {
                return (1, "RESULT=err\nCODE=bad_pkg\n".into());
            }
            let Ok(rate) = rate_s.parse::<i64>() else {
                return (1, "RESULT=err\nCODE=bad_rate\n".into());
            };
            let rate = rate.clamp(60, 1000);
            let mut rules = match crate::sys::try_read_kv_file(&rules_path) {
                Ok(v) => v,
                Err(_) => return (1, err_out("read_failed", None)),
            };
            rules.retain(|(k, _)| k != pkg);
            rules.push((pkg.to_string(), rate.to_string()));
            if write_kv_file(&rules_path, &rules) {
                let _ = crate::touch::apply_once(env);
                (0, "RESULT=ok\n".into())
            } else {
                (1, "RESULT=err\nCODE=write_failed\n".into())
            }
        }
        "del" => {
            let pkg = args.get(1).map(|s| s.as_str()).unwrap_or("").trim();
            if !validate_pkg(pkg) {
                return (1, "RESULT=err\nCODE=bad_pkg\n".into());
            }
            let mut rules = match crate::sys::try_read_kv_file(&rules_path) {
                Ok(v) => v,
                Err(_) => return (1, err_out("read_failed", None)),
            };
            rules.retain(|(k, _)| k != pkg);
            if write_kv_file(&rules_path, &rules) {
                let _ = crate::touch::apply_once(env);
                (0, "RESULT=ok\n".into())
            } else {
                (1, "RESULT=err\nCODE=write_failed\n".into())
            }
        }
        "clear" => {
            // V3.3.0 4F（M04/U02）：核验底层写入结果，失败返回 err。
            if fs::write(&rules_path, "").is_err() {
                return (1, "RESULT=err\nCODE=write_failed\n".into());
            }
            let _ = crate::touch::apply_once(env);
            (0, "RESULT=ok\n".into())
        }
        "fg" => (0, format!("RESULT=ok\nFG_PKG={}\n", foreground_pkg())),
        _ => (1, "RESULT=err\nCODE=unknown_action\n".into()),
    }
}

/// 按 `|` 分隔的多关键词进行大小写不敏感子串匹配（支持前端将中文别名展开为包名候选后交由后端仅筛本机已装包）。
pub(crate) fn pkg_matches_keyword(pkg: &str, kw: &str) -> bool {
    let trimmed = kw.trim();
    if trimmed.is_empty() {
        return true;
    }
    let pkg_low = pkg.to_ascii_lowercase();
    let mut has_token = false;
    for tok in trimmed.split('|') {
        let t = tok.trim();
        if t.is_empty() {
            continue;
        }
        has_token = true;
        if pkg_low.contains(&t.to_ascii_lowercase()) {
            return true;
        }
    }
    !has_token
}

pub fn cmd_touch_apps(args: &[String]) -> (i32, String) {
    let kw = args.first().map(|s| s.as_str()).unwrap_or("").trim();
    let limit = args
        .get(1)
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(80)
        .clamp(1, 200);
    let mut cmd = Command::new(find_cmd("pm"));
    cmd.args(["list", "packages"]);
    if kw.is_empty() {
        cmd.arg("-3");
    }
    let mut pkgs: Vec<String> = Vec::new();
    let Some(o) = cmd.output().ok().filter(|o| o.status.success()) else {
        return (1, err_out("read_failed", Some("pm_failed")));
    };
    for line in String::from_utf8_lossy(&o.stdout).lines() {
        let pkg = line.trim().trim_start_matches("package:");
        if pkg.is_empty() {
            continue;
        }
        if !pkg_matches_keyword(pkg, kw) {
            continue;
        }
        pkgs.push(pkg.to_string());
    }
    pkgs.sort();
    pkgs.dedup();
    let mut out = String::from("RESULT=ok\n");
    let shown = pkgs.len().min(limit);
    for (i, p) in pkgs.iter().take(limit).enumerate() {
        out.push_str(&format!("APP_{}={}\n", i + 1, p));
    }
    out.push_str(&format!("APP_COUNT={}\nKW={}\n", shown, kw));
    (0, out)
}

pub fn cmd_touch_names(env: &SysEnv, args: &[String]) -> (i32, String) {
    let act = args.first().map(|s| s.as_str()).unwrap_or("");
    let names_path = env.mod_dir.join("app_names.conf");
    match act {
        "list" => {
            let names = match crate::sys::try_read_kv_literal_file(&names_path) {
                Ok(v) => v,
                Err(_) => return (1, err_out("read_failed", None)),
            };
            let mut out = String::from("RESULT=ok\n");
            for (i, (k, v)) in names.iter().enumerate() {
                out.push_str(&format!(
                    "NAME_{}_PKG={}\nNAME_{}_VAL={}\n",
                    i + 1,
                    k,
                    i + 1,
                    v
                ));
            }
            out.push_str(&format!("NAME_COUNT={}\n", names.len()));
            (0, out)
        }
        "setname" => {
            let pkg = args.get(1).map(|s| s.as_str()).unwrap_or("").trim();
            let name = args.get(2).map(|s| s.as_str()).unwrap_or("").trim();
            if !validate_pkg(pkg) {
                return (1, "RESULT=err\nCODE=bad_pkg\n".into());
            }
            if name.is_empty() {
                return (1, "RESULT=err\nCODE=empty_name\n".into());
            }
            let name = name.replace('=', "/").replace(&['\n', '\r'][..], "");
            // V3.6.0 MHT-P1-15：非 NotFound I/O 读错严禁吞错清空 app_names.conf，且保留名称中的 `#`。
            let mut names = match crate::sys::try_read_kv_literal_file(&names_path) {
                Ok(v) => v,
                Err(_) => return (1, err_out("read_failed", None)),
            };
            names.retain(|(k, _)| k != pkg);
            names.push((pkg.to_string(), name));
            if write_kv_file(&names_path, &names) {
                (0, "RESULT=ok\n".into())
            } else {
                (1, "RESULT=err\nCODE=write_failed\n".into())
            }
        }
        "delname" => {
            let pkg = args.get(1).map(|s| s.as_str()).unwrap_or("").trim();
            if !validate_pkg(pkg) {
                return (1, "RESULT=err\nCODE=bad_pkg\n".into());
            }
            let mut names = match crate::sys::try_read_kv_literal_file(&names_path) {
                Ok(v) => v,
                Err(_) => return (1, err_out("read_failed", None)),
            };
            names.retain(|(k, _)| k != pkg);
            if write_kv_file(&names_path, &names) {
                (0, "RESULT=ok\n".into())
            } else {
                (1, "RESULT=err\nCODE=write_failed\n".into())
            }
        }
        _ => (1, "RESULT=err\nCODE=bad_action\n".into()),
    }
}

const SUPER_PS_POLICY_XML: &str = "/data/system/oplus_devicepolicy_data_customize.xml";

pub fn cmd_super_ps_backup(env: &SysEnv) -> (i32, String) {
    if env.log_dir.join(".devicepolicy.applied").is_file() {
        return (
            1,
            "RESULT=err\nCODE=already_applied\nERR=already_applied\nDETAIL=restore_first\n".into(),
        );
    }
    let src = Path::new(SUPER_PS_POLICY_XML);
    if !crate::low_batt::backup(env, src) {
        return (1, "RESULT=err\nCODE=backup_failed\nERR=backup_failed\n".into());
    }
    (0, "RESULT=ok\nCODE=ok\n".into())
}

pub fn cmd_super_ps_restore(env: &SysEnv) -> (i32, String) {
    let src = Path::new(SUPER_PS_POLICY_XML);
    // V3.3.0 4G（A09）：走键值级安全还原；失败保留备份与 applied 标记并明确返回 err。
    if !crate::low_batt::native_restore(env, src) {
        return (
            1,
            "RESULT=err\nCODE=restore_failed\nERR=restore_failed\nAPPLY_STAGE=saved_apply_failed\nNEED_REBOOT=0\nNEED_REPLUG=0\nROLLED_BACK=0\n"
                .into(),
        );
    }
    let _ = conf_update_keys(env, &["LOW_BATT_HOLD_ENABLE=0".to_string()], false);
    let _ = Command::new(find_cmd("dumpsys"))
        .args(["battery", "reset"])
        .output();
    let _ = fs::remove_file(crate::low_batt::faked_marker(env));
    (
        0,
        "RESULT=ok\nCODE=ok\nAPPLY_STAGE=saved_and_applied\nNEED_REBOOT=0\nNEED_REPLUG=0\nROLLED_BACK=0\n"
            .into(),
    )
}


pub fn cmd_first_run_done(env: &SysEnv) -> (i32, String) {
    let _ = fs::create_dir_all(&env.log_dir);
    if fs::write(env.log_dir.join(".first_run_done"), "").is_ok() {
        (0, "RESULT=ok\nCODE=ok\n".into())
    } else {
        (1, "RESULT=err\nCODE=write_failed\nERR=write_failed\n".into())
    }
}

pub fn cmd_install_apk(env: &SysEnv) -> (i32, String) {
    // V3.4.0：新名优先，旧名兼容回退。
    let new_apk = env.mod_dir.join("apk/menghua_tempo.apk");
    let apk = if new_apk.is_file() {
        new_apk
    } else {
        env.mod_dir.join("apk/menghua_ace5pro_toolbox.apk")
    };
    let Ok(meta) = fs::metadata(&apk) else {
        return (1, "RESULT=err\nCODE=no_apk\nERR=no_apk\n".into());
    };
    let sz = meta.len();
    if sz == 0 {
        return (1, "RESULT=err\nCODE=bad_apk\nERR=bad_apk\n".into());
    }
    let Ok(f) = fs::File::open(&apk) else {
        return (1, "RESULT=err\nCODE=bad_apk\nERR=bad_apk\n".into());
    };
    let out = Command::new(find_cmd("pm"))
        .args(["install", "-r", "-S"])
        .arg(sz.to_string())
        .stdin(Stdio::from(f))
        .output();
    let text = match out {
        Ok(o) => format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        ),
        Err(e) => e.to_string(),
    };
    if text.contains("Success") {
        // 新壳安装成功后，若本机仍残留旧包名 com.menghua.ace5pro 则顺手静默清理防双桌面图标
        let _ = Command::new(find_cmd("pm"))
            .args(["uninstall", "com.menghua.ace5pro"])
            .output();
        (0, "RESULT=ok\nCODE=ok\n".into())
    } else {
        let detail: String = text
            .replace(&['\n', '\r'][..], " ")
            .chars()
            .take(200)
            .collect();
        (
            1,
            format!(
                "RESULT=err\nCODE=install_failed\nERR=install_failed\nDETAIL={}\n",
                detail.trim()
            ),
        )
    }
}

pub fn cmd_uninstall_apk() -> (i32, String) {
    let mut removed_any = false;
    let mut last_err = String::new();
    for pkg in ["com.menghua.tempo", "com.menghua.ace5pro"] {
        let check = Command::new(find_cmd("pm"))
            .args(["path", pkg])
            .output();
        let installed = check
            .as_ref()
            .map(|o| {
                o.status.success()
                    && String::from_utf8_lossy(&o.stdout)
                        .lines()
                        .any(|l| l.trim().starts_with("package:"))
            })
            .unwrap_or(false);
        if !installed {
            continue;
        }
        let out = Command::new(find_cmd("pm"))
            .args(["uninstall", pkg])
            .output();
        let text = match out {
            Ok(o) => format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            ),
            Err(e) => e.to_string(),
        };
        if text.contains("Success") {
            removed_any = true;
        } else {
            last_err = text
                .replace(&['\n', '\r'][..], " ")
                .chars()
                .take(200)
                .collect();
        }
    }
    if removed_any || last_err.is_empty() {
        (0, "RESULT=ok\nCODE=ok\n".into())
    } else {
        (
            1,
            format!(
                "RESULT=err\nCODE=uninstall_failed\nERR=uninstall_failed\nDETAIL={}\n",
                last_err.trim()
            ),
        )
    }
}

pub fn cmd_ota_ack(env: &SysEnv) -> (i32, String) {
    let build = getprop_value("ro.build.display.id");
    let kernel = uname_r();
    let kmi = crate::device::parse_kmi_key(&kernel).unwrap_or_default();
    if crate::dtbo::ack_ota_baseline(env, &build, &kernel, &kmi) {
        let _ = super::compat_diff::ack_compat_baseline(env);
        (
            0,
            format!(
                "RESULT=ok\nCODE=ok\nOTA_BASELINE_BUILD={}\nOTA_BASELINE_KERNEL={}\n",
                build, kernel
            ),
        )
    } else {
        (1, "RESULT=err\nCODE=write_failed\nERR=write_failed\n".into())
    }
}


pub fn cmd_diag_bundle_preview(env: &SysEnv, args: &[String]) -> (i32, String) {
    let mut include_csv = true;
    for raw in args {
        if raw == "--no-csv" {
            include_csv = false;
        }
    }
    let prev = crate::bundle::preview_diag_bundle(env, include_csv);
    let mut out = String::with_capacity(512);
    out.push_str("RESULT=ok\n");
    out.push_str(&format!("PREVIEW_FILES={}\n", prev.total_files));
    out.push_str(&format!("PREVIEW_EST_BYTES={}\n", prev.est_bytes));
    out.push_str(&format!("PREVIEW_CSV_COUNT={}\n", prev.csv_count));
    out.push_str(&format!(
        "PREVIEW_REDACT_RULES={}\n",
        crate::bundle::PREVIEW_REDACT_RULES
    ));
    for (i, it) in prev.items.iter().take(24).enumerate() {
        out.push_str(&format!(
            "PREVIEW_ITEM_{}={}|{}|{}\n",
            i + 1,
            super::timeline::sanitize_tl_field(&it.rel_path),
            it.est_bytes,
            it.category
        ));
    }
    (0, out)
}

pub fn cmd_diag_bundle(env: &SysEnv, args: &[String]) -> (i32, String) {
    let mut selected_csv: Option<&str> = None;
    let mut include_dmesg = true;
    let mut include_csv = true;
    let mut repro_note: Option<String> = None;
    let mut i = 0usize;
    while i < args.len() {
        let raw = args[i].as_str();
        if raw == "--no-csv" {
            include_csv = false;
        } else if raw == "--repro-b64" {
            let Some(val) = args.get(i + 1) else {
                return (1, err_out("invalid_repro_note", None));
            };
            match crate::bundle::decode_repro_note_b64(val) {
                Ok(decoded) => repro_note = Some(decoded),
                Err(code) => return (1, err_out(code, None)),
            }
            i += 1;
        } else if let Some(val) = raw.strip_prefix("--repro-b64=") {
            match crate::bundle::decode_repro_note_b64(val) {
                Ok(decoded) => repro_note = Some(decoded),
                Err(code) => return (1, err_out(code, None)),
            }
        } else if let Some(v) = raw.strip_prefix("dmesg=") {
            include_dmesg = v != "0" && !v.eq_ignore_ascii_case("false");
        } else if let Some(v) = raw.strip_prefix("csv=") {
            if !v.is_empty() {
                selected_csv = Some(v);
            }
        } else if validate_csv_name(raw) {
            selected_csv = Some(raw);
        }
        i += 1;
    }
    let opts = crate::bundle::BundleExportOpts {
        selected_csv,
        include_dmesg,
        include_csv,
        repro_note: repro_note.as_deref(),
    };
    match crate::bundle::export_diag_bundle_with_opts(env, &opts) {
        Ok(rep) => (
            0,
            format!(
                "RESULT=ok\nCODE=ok\nPATH={}\nSIZE={}\nBYTES={}\nFILES={}\nCSV_COUNT={}\nDMESG_LINES={}\nHAS_REPRO_NOTE={}\n",
                rep.path.display(),
                rep.bytes,
                rep.bytes,
                rep.files,
                rep.csv_count,
                rep.dmesg_lines,
                u8::from(rep.has_repro_note)
            ),
        ),
        Err(code) => (1, err_out(code, None)),
    }
}

pub fn cmd_display_oc_kick(env: &SysEnv) -> (i32, String) {
    let (cfg, _) = load_config_and_policy(env);
    let out = crate::display_oc::kick_once(env, &cfg);
    (out.exit_code(), out.to_kv())
}


pub(super) fn cmd_app_charge_rules(env: &SysEnv, args: &[String]) -> (i32, String) {
    let act = args.first().map(|s| s.as_str()).unwrap_or("");
    let path = env.mod_dir.join("app_charge_rules.conf");
    match act {
        "list" => {
            let rules = match crate::app_charge::try_read_rules_file(&path) {
                Ok(v) => v,
                Err(_) => return (1, err_out("read_failed", None)),
            };
            let mut out = String::from("RESULT=ok\n");
            for (i, (pkg, prof)) in rules.iter().enumerate() {
                out.push_str(&format!(
                    "RULE_{}_PKG={}\nRULE_{}_PROFILE={}\n",
                    i + 1,
                    pkg,
                    i + 1,
                    prof.as_str()
                ));
            }
            out.push_str(&format!("RULE_COUNT={}\n", rules.len()));
            (0, out)
        }
        "add" => {
            let pkg = args.get(1).map(|s| s.as_str()).unwrap_or("").trim();
            let prof_s = args.get(2).map(|s| s.as_str()).unwrap_or("").trim();
            if !crate::app_charge::valid_pkg(pkg) {
                return (1, "RESULT=err\nCODE=bad_pkg\n".into());
            }
            let Some(profile) = crate::app_charge::AppChargeProfile::from_str(prof_s) else {
                return (1, "RESULT=err\nCODE=bad_profile\n".into());
            };
            let mut rules = match crate::sys::try_read_kv_file(&path) {
                Ok(v) => v,
                Err(_) => return (1, err_out("read_failed", None)),
            };
            rules.retain(|(k, _)| k != pkg);
            rules.push((pkg.to_string(), profile.as_str().to_string()));
            if write_kv_file(&path, &rules) {
                (0, "RESULT=ok\n".into())
            } else {
                (1, "RESULT=err\nCODE=write_failed\n".into())
            }
        }
        "del" => {
            let pkg = args.get(1).map(|s| s.as_str()).unwrap_or("").trim();
            if !crate::app_charge::valid_pkg(pkg) {
                return (1, "RESULT=err\nCODE=bad_pkg\n".into());
            }
            let mut rules = match crate::sys::try_read_kv_file(&path) {
                Ok(v) => v,
                Err(_) => return (1, err_out("read_failed", None)),
            };
            rules.retain(|(k, _)| k != pkg);
            if write_kv_file(&path, &rules) {
                (0, "RESULT=ok\n".into())
            } else {
                (1, "RESULT=err\nCODE=write_failed\n".into())
            }
        }
        "clear" => {
            // V3.3.0 4G（N31）：前台充电规则 clear 补齐写入结果校验。
            if fs::write(&path, "").is_err() {
                return (1, err_out("write_failed", None));
            }
            (0, "RESULT=ok\n".into())
        }
        _ => (1, "RESULT=err\nCODE=unknown_action\n".into()),
    }
}

/// V3.4.0（任务书 7.1）：WebUI 外观偏好镜像读写。
/// - `get`：读 `<log_dir>/.ui_prefs.json`；不存在返回 `EXISTS=0` + `{}`（exit 0）；
///   存在返回 `EXISTS=1` + 原文；存在但读取 I/O 异常返回 `read_failed`（exit 1）。
/// - `set <raw_json>`：形状校验（非空 / <=16384 字节 / trim 后 `{` 开头 `}` 结尾 / 无 NUL）
///   后原子写入 `<log_dir>/.ui_prefs.json`。
pub fn cmd_ui_prefs(env: &SysEnv, args: &[String]) -> (i32, String) {
    let act = args.first().map(|s| s.as_str()).unwrap_or("");
    let path = env.log_dir.join(".ui_prefs.json");
    match act {
        "get" => match fs::read_to_string(&path) {
            Ok(txt) => (0, format!("RESULT=ok\nEXISTS=1\n---BEGIN---\n{}\n", txt)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (
                0,
                "RESULT=ok\nEXISTS=0\n---BEGIN---\n{}\n".to_string(),
            ),
            Err(_) => (1, err_out("read_failed", None)),
        },
        "set" => {
            let raw = args.get(1).map(|s| s.as_str()).unwrap_or("");
            if !valid_ui_prefs_json(raw) {
                return (1, err_out("invalid_json", None));
            }
            if fs::create_dir_all(&env.log_dir).is_err() {
                return (1, err_out("write_failed", None));
            }
            match write_atomic(&path, raw, 0o644, true) {
                Ok(()) => (0, "RESULT=ok\nCODE=ok\n".to_string()),
                Err(_) => (1, err_out("write_failed", None)),
            }
        }
        _ => (1, err_out("unknown_action", Some(act))),
    }
}

/// `ui_prefs set` 入参形状校验（不做 JSON 语义解析，只保证是 JSON 对象形状）。
fn valid_ui_prefs_json(raw: &str) -> bool {
    if raw.is_empty() || raw.len() > 16384 {
        return false;
    }
    if raw.as_bytes().contains(&0) {
        return false;
    }
    let t = raw.trim();
    t.len() >= 2 && t.starts_with('{') && t.ends_with('}')
}
