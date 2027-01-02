// SPDX-License-Identifier: GPL-2.0-only
// WebUI backend CLI (100% protocol-compatible replacement for legacy bin/webui.sh).
// Architecture inspired by mingzun09/op13-cvchg (GPL-2.0-only).
// 按域拆分：status（只读状态/探测）、csv（充电会话 CSV）、conf（配置事务与策略裁决）、
// ops（服务运维/日志/诊断包/规则/壁纸/壳安装）。

pub(crate) mod compat_diff;
mod conf;
mod csv;
mod ops;
pub(crate) mod ownership;
pub(crate) mod preflight;
pub(crate) mod runtime_stats;
mod status;
pub(crate) mod storage;
pub(crate) mod timeline;

use std::path::Path;
use std::process::Command;

use crate::config::Config;
use crate::control::read_effective_temp_bounds;
use crate::device::DevicePolicy;
use crate::sys::{find_cmd, ht_hold_is_active, read_battery_log, read_full, SysEnv};

pub use conf::{cmd_reset_conf, cmd_set_conf, cmd_set_hook};
pub use csv::{
    cmd_csv_delete, cmd_csv_note_set, cmd_csv_prune_empty, cmd_csv_read, cmd_csv_sessions,
    validate_csv_name,
};
pub use ops::{
    cmd_clear_forces, cmd_diag_bundle, cmd_diag_bundle_preview, cmd_display_oc_kick, cmd_export,
    cmd_first_run_done, cmd_install_apk, cmd_logs, cmd_ota_ack, cmd_restart_service,
    cmd_stop_and_clear, cmd_super_ps_backup, cmd_super_ps_restore, cmd_touch_apps,
    cmd_touch_names, cmd_touch_rules, cmd_ui_prefs, cmd_uninstall_apk,
};
pub use status::{
    cmd_diag, cmd_display_oc_probe, cmd_node_voters, cmd_nodes, cmd_probe, cmd_snapshot, cmd_status,
};

// 仅测试引用的 pub 项（tests.rs 经 crate::webui:: 访问）。
#[cfg(test)]
pub use conf::proto_preset_sync_plan;
#[cfg(test)]
pub use status::decide_run_mode;
#[cfg(test)]
pub(crate) use status::{
    format_node_voters_kv, parse_node_voters, voter_node_allowed, NodeVoter, NodeVoters, VoterAux,
};

// bundle.rs 经 crate::webui:: 引用的 crate 内工具（原 pub(crate) 可见性不变）。
pub(crate) use csv::{
    count_csv_rows, csv_data_rows, list_csv_files_sorted, load_csv_row_cache, read_csv_text,
};
pub(crate) use status::read_tail_text;

// 仅测试引用的 crate 内符号（tests.rs 经 crate::webui:: 访问）。
#[cfg(test)]
pub(crate) use conf::read_ht_active_fast;
#[cfg(test)]
pub(crate) use csv::extract_csv_meta;
#[cfg(test)]
pub(crate) use ops::pkg_matches_keyword;
#[cfg(test)]
pub(crate) use status::classify_idle_phase;

// 原本 private、仅由 dispatch_webui 调用的 6 项：私有 use，不扩权。
use conf::{
    cmd_charge_limit_temp_full, cmd_conf_txn_info, cmd_conf_undo, cmd_conflict_resolve,
    cmd_proto_preset, cmd_temp_session_clear, cmd_zram_lz4kds_disable, cmd_zram_lz4kds_enable,
};
use ops::cmd_app_charge_rules;

fn read_log_phase_flags(log_file: &Path) -> (bool, bool) {
    let mut term = false;
    let mut ht = false;
    if let Some(content) = read_full(log_file) {
        for line in content.lines() {
            if line.contains("start cvchg")
                || line.contains("STARTUP_CLEANUP")
                || line.contains("STOP_AND_CLEAR")
                || (line.contains("cvchg ") && line.contains(" start"))
            {
                term = false;
                ht = false;
            }
            if line.contains("HIGH_TEMP_RELEASE")
                || line.contains("HIGH_TEMP_HOLD")
                || line.contains("HIGH_TEMP_BOOT_HOLD")
            {
                ht = true;
            }
            if line.contains("HIGH_TEMP_RESUME") || line.contains("ENGAGE ") {
                ht = false;
            }
            if line.contains("DONE_FULL_RESUME") {
                term = false;
            }
            if line.contains("TERMINATE ") {
                term = true;
            }
        }
    }
    (term, ht)
}

fn ht_hold_status(
    env: &SysEnv,
    cfg: &Config,
    policy: &DevicePolicy,
    temp: Option<i64>,
    chgtype: Option<i64>,
    ctl_pid: u32,
    ht_active: bool,
) -> bool {
    let batt_fallback = if temp.is_none() || chgtype.is_none() {
        read_battery_log(env)
    } else {
        None
    };
    let t = temp.or_else(|| batt_fallback.as_ref().map(|b| b.batt_temp));
    let ct = chgtype
        .or_else(|| batt_fallback.as_ref().map(|b| b.charge_type))
        .filter(|&c| c > 0);
    let tb = read_effective_temp_bounds(env, cfg, policy, ct);
    if let Some(tv) = t {
        if tv >= tb.engage_max.0 {
            return true;
        }
        if tv <= tb.engage_resume.0 {
            return false;
        }
        if ht_hold_is_active(env, Some(tv), tb.engage_max.0, tb.engage_resume.0) {
            return true;
        }
        return ctl_pid != 0 && ht_active;
    }
    if ht_hold_is_active(env, None, tb.engage_max.0, tb.engage_resume.0) {
        return true;
    }
    ctl_pid != 0 && ht_active
}

fn err_out(code: &str, detail: Option<&str>) -> String {
    let mut s = format!("RESULT=err\nCODE={}\nERR={}\n", code, code);
    if let Some(d) = detail {
        s.push_str("DETAIL=");
        s.push_str(d);
        s.push('\n');
    }
    s
}

fn tail_lines(path: &Path, n: usize) -> String {
    match read_full(path) {
        Some(text) => {
            let lines: Vec<&str> = text.lines().collect();
            let start = lines.len().saturating_sub(n);
            let mut out = lines[start..].join("\n");
            out.push('\n');
            out
        }
        None => "(暂无日志)\n".to_string(),
    }
}


pub(crate) fn getprop_value(key: &str) -> String {
    Command::new(find_cmd("getprop"))
        .arg(key)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

pub(crate) fn uname_r() -> String {
    Command::new(find_cmd("uname"))
        .arg("-r")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}


pub fn dispatch_webui(env: &SysEnv, args: &[String]) -> (i32, String) {
    let sub = args.first().map(|s| s.as_str()).unwrap_or("");
    let rest = if args.len() > 1 { &args[1..] } else { &[] };
    match sub {
        "status" => (0, cmd_status(env)),
        "nodes" => (0, cmd_nodes(env)),
        "node_voters" => cmd_node_voters(
            env,
            rest.first().map(|s| s.as_str()).unwrap_or(""),
        ),
        "diag" => (0, cmd_diag(env)),
        "set_conf" => cmd_set_conf(env, rest),
        "reset_conf" => cmd_reset_conf(env),
        "stop_and_clear" => (0, cmd_stop_and_clear(env)),
        "clear_forces" => cmd_clear_forces(env),
        "restart_service" => cmd_restart_service(env),
        "set_hook" => cmd_set_hook(
            env,
            rest.first().map(|s| s.as_str()).unwrap_or(""),
            rest.get(1).map(|s| s.as_str()).unwrap_or(""),
        ),
        "logs" => (0, cmd_logs(env, rest.first().map(|s| s.as_str()))),
        "csv_read" => cmd_csv_read(env, rest.first().map(|s| s.as_str()).unwrap_or("")),
        "csv_delete" => cmd_csv_delete(env, rest.first().map(|s| s.as_str()).unwrap_or("")),
        "csv_prune_empty" => cmd_csv_prune_empty(env),
        "export" => cmd_export(
            env,
            rest.first().map(|s| s.as_str()).unwrap_or(""),
            if rest.len() > 1 { &rest[1..] } else { &[] },
        ),
        "csv_sessions" => cmd_csv_sessions(env, rest),
        "super_ps_backup" => cmd_super_ps_backup(env),
        "super_ps_restore" => cmd_super_ps_restore(env),
        "touch_rules" => cmd_touch_rules(env, rest),
        "touch_apps" => cmd_touch_apps(rest),
        "touch_names" => cmd_touch_names(env, rest),
        "snapshot" => cmd_snapshot(env),
        "probe" => cmd_probe(env),
        "first_run_done" => cmd_first_run_done(env),
        "install_apk" => cmd_install_apk(env),
        "uninstall_apk" => cmd_uninstall_apk(),
        "ota_ack" => cmd_ota_ack(env),
        "zram_lz4kds_enable" => cmd_zram_lz4kds_enable(env, rest),
        "zram_lz4kds_disable" => cmd_zram_lz4kds_disable(env),
        "adv_info" => {
            let refresh = rest.first().map(|s| s.as_str()) == Some("refresh");
            (0, crate::adv_info::cmd_adv_info(env, refresh))
        }
        "charge_limit_temp_full" => cmd_charge_limit_temp_full(env, rest),
        "app_charge_rules" => cmd_app_charge_rules(env, rest),
        "proto_preset" => cmd_proto_preset(env, rest),
        "diag_bundle" => cmd_diag_bundle(env, rest),
        "conflicts" => {
            let rep = crate::conflicts::scan_conflicts(env);
            let _ = crate::conflicts::refresh_pending_cache(env, &rep);
            (0, crate::conflicts::format_kv(&rep))
        }
        "conflict_resolve" => cmd_conflict_resolve(env, rest),
        "wallpaper" => crate::wallpaper::cmd_wallpaper(env, rest),
        "display_oc_kick" => cmd_display_oc_kick(env),
        "display_oc_probe" => cmd_display_oc_probe(env),
        "ui_prefs" => cmd_ui_prefs(env, rest),
        "reason_timeline" => timeline::cmd_reason_timeline(env, rest),
        "temp_session_clear" => cmd_temp_session_clear(env),
        "csv_note_set" => cmd_csv_note_set(env, rest),
        "storage_stats" => storage::cmd_storage_stats(env),
        "storage_prune" => storage::cmd_storage_prune(env),
        "conf_txn_info" => cmd_conf_txn_info(env),
        "conf_undo" => cmd_conf_undo(env),
        "ownership" => ownership::cmd_ownership(env),
        "preflight_audit" => preflight::cmd_preflight_audit(env),
        "runtime_stats" => runtime_stats::cmd_runtime_stats(env),
        "compat_diff" => compat_diff::cmd_compat_diff(env),
        "diag_bundle_preview" => cmd_diag_bundle_preview(env, rest),
        _ => (1, err_out("unknown_cmd", Some(sub))),
    }
}
