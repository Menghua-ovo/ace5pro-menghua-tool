// SPDX-License-Identifier: GPL-2.0-only
// WebUI backend CLI (100% protocol-compatible replacement for legacy bin/webui.sh).
// Architecture inspired by mingzun09/op13-cvchg (GPL-2.0-only).

use std::collections::{BTreeSet, HashMap};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::config::{conf_update_keys, conf_write_default, load_config_and_policy, Config};
use crate::control::{
    effective_temp_bounds_with_svooc, parse_pps_unlock_stat, parse_svooc_stat, parse_warm_stat,
    pps_55w_unlock_active, read_effective_temp_bounds,
};
use crate::device::{DevicePolicy, PlatformCaps};
use crate::power::{cap_for_proto, ProtoCapReq};
use crate::sys::{
    clear_all_forces, clear_control_forces, clear_kernel_hooks, cvchg_loaded, find_cmd,
    find_module_pids, find_module_pids_fast, format_compact_ts, format_ymd_hms, ht_hold_clear,
    ht_hold_is_active, kill_module_procs, parse_i64_strict, parse_kernel_bool, parse_u64_strict,
    plc_bypass_status, plc_force_buck_active, read_battery_log, read_full, read_num_val,
    read_real_fcc, read_trimmed, shell_temp_inject_active, shell_temp_inject_clear, sync_plc_force_buck,
    sync_plc_force_buck_unlocked, sync_protocol_disables_unlocked, write_atomic, write_raw_line,
    DirLock, SysEnv, MODULE_VERSION, VOT_NODES,
};
use crate::units::{CellMa, CellMv};

pub fn validate_csv_name(bn: &str) -> bool {
    // 新旧前缀双兼容：V2.x 为 `menghua_ace5pro-run-*`，V3.0 起为 `cvchg-run-*`；
    // 刷前留存的历史曲线（195 份）必须继续可列出/读取/删除/打包。
    let rest = if let Some(rest) = bn.strip_prefix("cvchg-run-") {
        rest
    } else if let Some(rest) = bn.strip_prefix("menghua_ace5pro-run-") {
        rest
    } else {
        return false;
    };
    let stem = if let Some(s) = rest.strip_suffix(".csv.gz") {
        s
    } else if let Some(s) = rest.strip_suffix(".csv") {
        s
    } else {
        return false;
    };
    !stem.is_empty() && stem.len() <= 20 && stem.bytes().all(|b| b.is_ascii_digit())
}

pub(crate) fn list_csv_files_sorted(log_dir: &Path, plain_only: bool) -> Vec<(String, PathBuf, u64, i64)> {
    let mut out = Vec::new();
    let entries = match fs::read_dir(log_dir) {
        Ok(e) => e,
        Err(_) => return out,
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let bn = match p.file_name().and_then(|s| s.to_str()) {
            Some(s) => s.to_string(),
            None => continue,
        };
        if !validate_csv_name(&bn) {
            continue;
        }
        if plain_only && bn.ends_with(".gz") {
            continue;
        }
        if let Ok(meta) = fs::metadata(&p) {
            out.push((bn, p, meta.len(), meta.mtime()));
        }
    }
    // Sort by mtime descending, tie-break by filename descending
    out.sort_by(|a, b| b.3.cmp(&a.3).then_with(|| b.0.cmp(&a.0)));
    out
}

pub(crate) fn read_csv_text(path: &Path) -> Option<String> {
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    if name.ends_with(".gz") {
        let out = Command::new(find_cmd("gzip"))
            .arg("-dc")
            .arg(path)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        fs::read_to_string(path).ok()
    }
}

pub(crate) fn count_csv_rows(path: &Path) -> usize {
    match read_csv_text(path) {
        Some(text) => text.lines().count().saturating_sub(1),
        None => 0,
    }
}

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

/// Prefer lightweight `.state` file to check controller high-temp phase (avoids scanning
/// up to 512 KB `cvchg.log` on `set_conf` / `reset_conf`), falling back to log scan only if `.state` is absent.
pub(crate) fn read_ht_active_fast(env: &SysEnv, ctl_pid: u32) -> bool {
    if ctl_pid == 0 {
        return false;
    }
    if let Some(st_text) = read_full(&env.state_file()) {
        for line in st_text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == "PHASE" {
                    return v.trim() == "high_temp";
                }
            }
        }
        return false;
    }
    read_log_phase_flags(&env.log_file()).1
}

fn read_module_version(env: &SysEnv) -> String {
    if let Some(content) = read_full(&env.prop_file()) {
        for line in content.lines() {
            if let Some(v) = line.strip_prefix("version=") {
                let t = v.trim();
                if !t.is_empty() {
                    return t.to_string();
                }
            }
        }
    }
    MODULE_VERSION.to_string()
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

/// `RUN_MODE` 严格优先级状态机：
/// `disabled`（充电接管总开关关闭）→ `failsafe`（含 `failsafe_latched`）→ `watchdog`
/// → `user_fallback`（KO 未加载 / 阶梯钩子未就绪）→ `ko_ready`。
pub fn decide_run_mode(
    charge_enable: u8,
    ctl_phase: &str,
    watchdog_active: u8,
    hook_ld: u8,
    ko_fb: u8,
) -> (&'static str, &'static str) {
    if charge_enable == 0 {
        ("disabled", "充电接管总开关已关闭（仅运行独立功能）")
    } else if ctl_phase == "failsafe" || ctl_phase == "failsafe_latched" {
        ("failsafe", "FAILSAFE 锁存：CHG_DISABLE=1，等待重新插拔")
    } else if watchdog_active == 1 {
        (
            "watchdog",
            "内核钩子连续异常触发看门狗冷却，当前临时降级用户态控制",
        )
    } else if hook_ld == 0 {
        ("user_fallback", "KO 未加载，当前运行在用户态基础降级模式")
    } else if ko_fb == 1 {
        ("user_fallback", "KO 阶梯钩子未就绪，当前运行在保守安全降级模式")
    } else {
        ("ko_ready", "内核钩子与主控协同就绪")
    }
}

/// Distinguish active 5V OEM trickle (e.g. high-SOC/cold UFCS where OEM declined HV CP)
/// from generic `idle` so WebUI never misleads users with "待机" while charging on 5V.
pub(crate) fn classify_idle_phase(online: i64, chgtype: i64, vbus_mv: i64) -> &'static str {
    let waiting_hv = online == 1
        && vbus_mv > 0
        && crate::control::proto::FastProto::from_chgtype(chgtype)
            .is_some_and(|p| vbus_mv <= p.high_v_mv());
    if waiting_hv {
        "waiting_hv"
    } else {
        "idle"
    }
}

pub fn cmd_status(env: &SysEnv) -> String {
    let mod_ver = read_module_version(env);
    let (cfg, policy) = load_config_and_policy(env);
    let device_model = policy.model.clone();
    let mod_dis = u8::from(env.mod_dir.join("disable").is_file());
    let pids = find_module_pids_fast(env);

    let hook_ld = u8::from(cvchg_loaded(env));
    let read_hook = |name: &str| -> u8 {
        u8::from(parse_kernel_bool(
            &read_trimmed(&env.cvchg_param_dir.join(name)).unwrap_or_default(),
        ))
    };
    let hook_full = read_hook("full_hook");
    let hook_ladder = read_hook("ladder_hook");
    let hook_warm = read_hook("warm_hook");
    let hook_pdo = read_hook("pdo_hook");
    let hook_pps_unlock = read_hook("pps_unlock_55w");
    let hook_svooc_full = read_hook("svooc_full_hook");
    let hook_svooc_warm = read_hook("svooc_warm_hook");
    let svooc_ibus_ma = read_num_val(&env.cvchg_param_dir.join("svooc_ibus_ma"));
    let svooc_init_cap_ma = read_num_val(&env.cvchg_param_dir.join("svooc_init_cap_ma"));
    let puc_stat = read_trimmed(&env.cvchg_param_dir.join("puc_stat")).unwrap_or_default();
    let full_stat = read_trimmed(&env.cvchg_param_dir.join("full_stat")).unwrap_or_default();
    let warm_stat = read_trimmed(&env.cvchg_param_dir.join("warm_stat")).unwrap_or_default();
    let pdo_stat = read_trimmed(&env.cvchg_param_dir.join("pdo_stat")).unwrap_or_default();
    let svooc_stat = read_trimmed(&env.cvchg_param_dir.join("svooc_stat")).unwrap_or_default();
    let tfg_stat = read_trimmed(&env.cvchg_param_dir.join("tfg_stat")).unwrap_or_default();
    let pps_unlock_stat =
        read_trimmed(&env.cvchg_param_dir.join("pps_unlock_stat")).unwrap_or_default();
    let svooc_canary = u8::from(read_num_val(&env.cvchg_param_dir.join("svooc_canary")) != 0);

    let mut puc_patched: u64 = 0;
    let mut puc_skipped: u64 = 0;
    {
        let parts: Vec<&str> = puc_stat.split_whitespace().collect();
        if parts.len() >= 2 {
            puc_patched = parse_u64_strict(parts[1]).unwrap_or(0);
        }
        if parts.len() >= 7 {
            puc_skipped = parse_u64_strict(parts[6]).unwrap_or(0);
        }
    }

    let batt_opt = read_battery_log(env);
    let batt_log_ok = u8::from(batt_opt.is_some());
    let (
        vbat_mv,
        ibat_raw,
        ui_soc,
        batt_soc,
        batt_temp,
        shell_temp,
        online,
        chgtype,
        vbus_mv,
        batt_rm,
        batt_fcc,
        batt_soh,
    ) = match &batt_opt {
        Some(b) => (
            b.vbat_mv,
            b.ibat_raw,
            b.ui_soc,
            b.batt_soc,
            b.batt_temp,
            b.shell_temp,
            b.wired_online,
            b.charge_type,
            b.wired_vbus_mv,
            b.batt_rm,
            b.batt_fcc,
            b.batt_soh,
        ),
        None => (0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0),
    };

    let (batt_real_fcc, batt_real_fcc_src) =
        read_real_fcc(env, (batt_fcc > 0).then_some(batt_fcc));
    let batt_real_fcc_str = batt_real_fcc.map_or_else(String::new, |v| v.to_string());
    let batt_cycle_opt = read_trimmed(&env.batt_dir.join("battery_cc"))
        .and_then(|s| parse_i64_strict(&s))
        .filter(|&v| v >= 0)
        .or_else(|| batt_opt.as_ref().and_then(|b| b.chg_cycle))
        .or_else(|| {
            read_trimmed(&env.ps_batt_dir.join("cycle_count"))
                .and_then(|s| parse_i64_strict(&s))
                .filter(|&v| v >= 0)
        });
    let batt_cycle_str = batt_cycle_opt.map_or_else(String::new, |v| v.to_string());
    let deep_dischg_counts = read_trimmed(&env.common_dir().join("deep_dischg_counts"))
        .and_then(|s| parse_i64_strict(&s))
        .filter(|&v| v >= 0);
    let deep_dischg_str = deep_dischg_counts.map_or_else(String::new, |v| v.to_string());

    let adp_pw = read_num_val(&env.adp_file);
    let cpa_pw = read_num_val(&env.cpa_file);
    let pps_unlock_active = pps_55w_unlock_active(
        chgtype,
        &cfg,
        &policy,
        hook_ld == 1,
        parse_pps_unlock_stat(&pps_unlock_stat),
    );
    let dyn_cap = cap_for_proto(
        env,
        ProtoCapReq {
            chgtype,
            adp_mw: adp_pw,
            cpa_mw: cpa_pw,
            ufcs_cap_max: cfg.ufcs_cap_max,
            pps_cap_max: cfg.pps_cap_max,
            svooc_cap_max: cfg.svooc_cap_max,
            adapter_imax: 0,
            ufcs_base_max: 0,
            pps_55w_unlock_active: pps_unlock_active,
        },
    )
    .map(|p| p.cap_ma)
    .unwrap_or(0);

    let mut st_loaded = false;
    let mut st_phase = String::new();
    let mut st_charge_limit_mode = String::new();
    let mut st_night_active: Option<bool> = None;
    let mut st_app_charge_active: Option<bool> = None;
    let mut st_app_charge_profile = String::new();
    let mut st_app_charge_fg_pkg: Option<String> = None;
    let mut st_engaged = false;
    let mut st_cv_only = false;
    let mut st_drop_count: i64 = 0;
    let mut st_proto_replug_mask: u8 = 0;
    let mut dyn_ceil = String::new();
    let mut th_pred = String::new();
    let mut last_target: i64 = 0;
    let mut timer_count: i64 = 0;
    let mut term_active = false;
    let mut ht_active = false;
    let mut last_note = String::new();

    if pids.ctl_pid != 0 {
        if let Some(st_text) = read_full(&env.state_file()) {
            st_loaded = true;
            let mut st_ceiling_ma = String::new();
            let mut st_thermal_pred = String::new();
            for line in st_text.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    let v = v.trim();
                    match k.trim() {
                        "PHASE" => st_phase = v.to_string(),
                        "CHARGE_LIMIT_MODE" => st_charge_limit_mode = v.to_string(),
                        "NIGHT_ACTIVE" => st_night_active = Some(v == "1"),
                        "APP_CHARGE_ACTIVE" => st_app_charge_active = Some(v == "1"),
                        "APP_CHARGE_PROFILE" => st_app_charge_profile = v.to_string(),
                        "APP_CHARGE_FG_PKG" => st_app_charge_fg_pkg = Some(v.to_string()),
                        "ENGAGED" => st_engaged = v == "1",
                        "CV_ONLY" => st_cv_only = v == "1",
                        "TARGET_MA" => {
                            if let Some(n) = parse_u64_strict(v) {
                                last_target = n as i64;
                            }
                        }
                        "CEILING_MA" => st_ceiling_ma = v.to_string(),
                        "THERMAL_PRED" => st_thermal_pred = v.to_string(),
                        "TIMER_COUNT" => {
                            if let Some(n) = parse_u64_strict(v) {
                                timer_count = n as i64;
                            }
                        }
                        "DROP_COUNT" => {
                            if let Some(n) = parse_u64_strict(v) {
                                st_drop_count = n as i64;
                            }
                        }
                        "PROTO_REPLUG_MASK" => {
                            if let Some(n) = parse_u64_strict(v) {
                                st_proto_replug_mask = n as u8;
                            }
                        }
                        _ => {}
                    }
                }
            }
            if let Some(th_line) = read_trimmed(&env.thermal_file()) {
                let parts: Vec<&str> = th_line.split_whitespace().collect();
                if parts.len() >= 4 {
                    if parse_i64_strict(parts[1]).is_some() {
                        th_pred = parts[1].to_string();
                    }
                    if parse_u64_strict(parts[3]).is_some() {
                        dyn_ceil = parts[3].to_string();
                    }
                }
            }
            if dyn_ceil.is_empty() {
                if let Some(c) = parse_u64_strict(&st_ceiling_ma) {
                    if c > 0 {
                        dyn_ceil = st_ceiling_ma;
                    }
                }
            }
            if th_pred.is_empty() {
                if let Some(p) = parse_i64_strict(&st_thermal_pred) {
                    if st_engaged || p != 0 {
                        th_pred = st_thermal_pred;
                    }
                }
            }
            if st_phase == "high_temp" {
                ht_active = true;
            }
            if st_phase == "done_full" {
                term_active = true;
            }
        } else {
            if let Some(th_line) = read_trimmed(&env.thermal_file()) {
                let parts: Vec<&str> = th_line.split_whitespace().collect();
                if parts.len() >= 4 {
                    if parse_i64_strict(parts[1]).is_some() {
                        th_pred = parts[1].to_string();
                    }
                    if parse_u64_strict(parts[3]).is_some() {
                        dyn_ceil = parts[3].to_string();
                    }
                }
            }
            if let Some((_, p, _, _)) = list_csv_files_sorted(&env.log_dir, true).first() {
                if let Some(txt) = read_csv_text(p) {
                    for (idx, line) in txt.lines().enumerate() {
                        if idx == 0 {
                            continue;
                        }
                        let cols: Vec<&str> = line.trim_end_matches('\r').split(',').collect();
                        if cols.len() >= 9 {
                            if let Some(t) = parse_u64_strict(cols[7].trim()) {
                                last_target = t as i64;
                            }
                            last_note = cols[8].trim().to_string();
                            if last_note == "TIMER_DONE" {
                                timer_count += 1;
                            }
                        }
                    }
                }
            }
            let (ta, ha) = read_log_phase_flags(&env.log_file());
            term_active = ta;
            ht_active = ha;
        }
    }

    let ibat_abs = ibat_raw.unsigned_abs() as i64;
    let pack_mw = if vbat_mv > 0 && vbat_mv < 10_000 && ibat_abs < 100_000 {
        policy
            .cell_series
            .pack_mw(CellMv(vbat_mv), CellMa(ibat_abs))
    } else {
        0
    };

    let read_vot = |node: &str, field: &str| -> String {
        read_trimmed(&env.vot_dir.join(node).join(field)).unwrap_or_else(|| "0".to_string())
    };
    let ufcs_dis_act = read_vot("UFCS_DISABLE", "force_active");
    let ufcs_dis_val = read_vot("UFCS_DISABLE", "force_val");
    let vooc_dis_act = read_vot("VOOC_DISABLE", "force_active");
    let vooc_dis_val = read_vot("VOOC_DISABLE", "force_val");
    let pps_dis_act = read_vot("PPS_DISABLE", "force_active");
    let pps_dis_val = read_vot("PPS_DISABLE", "force_val");

    let caps = PlatformCaps::probe(env);
    let active_ct = (chgtype > 0).then_some(chgtype);
    let svooc_active_policy = chgtype == 14
        && cfg.vooc_enable == 1
        && cfg.svooc_cv_enable == 1
        && (caps.has_ap_voocphy || caps.supports_adsp_vooc_assist());

    let ht_hold = ht_hold_status(
        env,
        &cfg,
        &policy,
        batt_opt.as_ref().map(|b| b.batt_temp),
        active_ct,
        pids.ctl_pid,
        ht_active,
    );
    let (plc_active, plc_status) = plc_bypass_status(env);

    let proto_managed = chgtype == 8 || chgtype == 15 || svooc_active_policy;
    let ctl_phase: String = if pids.svc_pid == 0 && pids.ctl_pid == 0 {
        "stopped".into()
    } else if pids.wait_pid != 0 && pids.ctl_pid == 0 {
        "waiting_plug".into()
    } else if pids.ctl_pid != 0 {
        if st_loaded {
            match st_phase.as_str() {
                "failsafe" => "failsafe".into(),
                "failsafe_latched" => "failsafe_latched".into(),
                "high_temp" => "high_temp".into(),
                "low_temp" => "low_temp".into(),
                "bypass" => "bypass".into(),
                "done_full" => "terminated".into(),
                "drop_latched" => "drop_latched".into(),
                "charge_limit" => "charge_limit".into(),
                "app_bypass" => "app_bypass".into(),
                "cv_only" => "cv_only".into(),
                "adsp_assist" => "adsp_assist".into(),
                "engaged" => {
                    if st_cv_only {
                        "cv_only".into()
                    } else {
                        "engaged".into()
                    }
                }
                "hard_red" | "emerg" | "bus_drop" | "terminated" | "unsupported" | "no_cap" => {
                    st_phase.clone()
                }
                _ => {
                    if ht_hold {
                        "high_temp".into()
                    } else if plc_active {
                        "bypass".into()
                    } else if proto_managed {
                        if dyn_cap > 0 {
                            classify_idle_phase(online, chgtype, vbus_mv).into()
                        } else {
                            "no_cap".into()
                        }
                    } else {
                        "unsupported".into()
                    }
                }
            }
        } else {
            let mut ph = if last_note.starts_with("FAILSAFE") {
                "failsafe".to_string()
            } else if ht_active || ht_hold {
                "high_temp".to_string()
            } else if plc_active {
                "bypass".to_string()
            } else if last_note.starts_with("HARD_RED") {
                "hard_red".to_string()
            } else if last_note.starts_with("EMERG") {
                "emerg".to_string()
            } else if last_note.starts_with("CV_ONLY") {
                "cv_only".to_string()
            } else if last_note.starts_with("BUS_DROP") {
                "bus_drop".to_string()
            } else if proto_managed {
                if dyn_cap > 0 {
                    "engaged".to_string()
                } else {
                    "no_cap".to_string()
                }
            } else {
                "unsupported".to_string()
            };
            if term_active {
                ph = "terminated".to_string();
            }
            ph
        }
    } else {
        "boot_delay".into()
    };

    let sh_inj_ok = u8::from(caps.has_shell_back_tz);
    let sh_inj_act = u8::from(shell_temp_inject_active(env));
    let sh_gate_temp = if svooc_active_policy {
        crate::control::SHELL_GATE_SVOOC_ON_01C
    } else {
        crate::control::SHELL_GATE_ON_01C
    };
    let is_hot_dcp_preneg = online == 1
        && chgtype == 4
        && batt_temp >= 410
        && vbus_mv < 6000
        && ui_soc < 100
        && (cfg.ufcs_enable == 1 || cfg.pps_enable == 1 || cfg.vooc_enable == 1);
    let sh_inj_state = if sh_inj_ok == 0 {
        "unavailable"
    } else if cfg.shell_temp_inject == 0 {
        "off"
    } else if sh_inj_act == 1 {
        "active"
    } else if ht_hold {
        "ht_restored"
    } else if plc_active {
        "bypass_restored"
    } else if online != 1 {
        "unplugged"
    } else if proto_managed || is_hot_dcp_preneg {
        "standby"
    } else {
        "idle_proto"
    };
    let plc_buck_ok = u8::from(
        caps.has_plc_force_buck
            && env.vot_dir.join("PLC_FORCE_BUCK/force_active").exists()
            && env.vot_dir.join("PLC_FORCE_BUCK/force_val").exists(),
    );
    let plc_buck_act = u8::from(plc_force_buck_active(env));

    let ws_parsed = parse_warm_stat(&warm_stat);
    let svs_parsed = parse_svooc_stat(&svooc_stat);
    let policy_warm_target = if svooc_active_policy {
        svs_parsed
            .as_ref()
            .and_then(crate::control::thresholds::SvoocStat::captured_warm_target)
            .unwrap_or_else(|| crate::units::Temp01C(policy.warm_target_temp.0.min(495)))
    } else {
        ws_parsed
            .as_ref()
            .and_then(|w| w.captured_target_temp(None))
            .unwrap_or(policy.warm_target_temp)
    };
    let policy_over_high = if svooc_active_policy {
        svs_parsed
            .as_ref()
            .and_then(crate::control::thresholds::SvoocStat::captured_warm_hi)
            .unwrap_or_else(|| crate::units::Temp01C(policy.over_high_temp.0.min(500)))
    } else {
        ws_parsed
            .as_ref()
            .and_then(|w| w.captured_over_high_temp(None))
            .unwrap_or(policy.over_high_temp)
    };
    // Unified safe temperature ceiling (`495` = 49.5°C across all devices & protocols).
    let policy_engage_max = effective_temp_bounds_with_svooc(
        &Config::default_for(&policy),
        &policy,
        ws_parsed.as_ref(),
        None,
        None,
    )
    .engage_max;
    let pps_validate_max = Config::pps_no_ladder_validate_max(&policy);

    let mut out = String::with_capacity(2400);
    out.push_str("RESULT=ok\n");
    out.push_str(&format!("MOD_VERSION={}\n", mod_ver));
    out.push_str(&format!("DEVICE_MODEL={}\n", device_model));
    out.push_str(&format!("CELL_SERIES={}\n", policy.cell_series.as_u8()));
    out.push_str(&format!("SOC_VENDOR={}\n", policy.soc_vendor.as_str()));
    out.push_str(&format!("KMI_KEY={}\n", policy.kmi_key));
    out.push_str(&format!("PROFILE_MATCH={}\n", policy.profile_label));
    out.push_str(&format!("BATT_LOG_OK={}\n", batt_log_ok));
    out.push_str(&format!("MOD_DISABLED={}\n", mod_dis));
    out.push_str(&format!("SVC_PID={}\n", pids.svc_pid));
    out.push_str(&format!("ZW_PID={}\n", pids.ctl_pid));
    out.push_str(&format!("CW_PID={}\n", pids.wait_pid));
    out.push_str(&format!("CTL_PHASE={}\n", ctl_phase));
    out.push_str(&format!("HT_HOLD={}\n", u8::from(ht_hold)));
    out.push_str(&format!("PLC_BYPASS={}\n", u8::from(plc_active)));
    out.push_str(&format!("PLC_STATUS={}\n", plc_status));
    out.push_str(&format!("HOOK_LOADED={}\n", hook_ld));
    out.push_str(&format!("FULL_HOOK={}\n", hook_full));
    out.push_str(&format!("LADDER_HOOK={}\n", hook_ladder));
    out.push_str(&format!("WARM_HOOK={}\n", hook_warm));
    out.push_str(&format!("PDO_HOOK={}\n", hook_pdo));
    out.push_str(&format!("PPS_UNLOCK_55W={}\n", hook_pps_unlock));
    out.push_str(&format!("SVOOC_FULL_HOOK={}\n", hook_svooc_full));
    out.push_str(&format!("SVOOC_WARM_HOOK={}\n", hook_svooc_warm));
    out.push_str(&format!("SVOOC_IBUS_MA={}\n", svooc_ibus_ma));
    out.push_str(&format!("SVOOC_INIT_CAP_MA={}\n", svooc_init_cap_ma));
    out.push_str(&format!("PUC_STAT={}\n", puc_stat));
    out.push_str(&format!("FULL_STAT={}\n", full_stat));
    out.push_str(&format!("WARM_STAT={}\n", warm_stat));
    out.push_str(&format!("PDO_STAT={}\n", pdo_stat));
    out.push_str(&format!("SVOOC_STAT={}\n", svooc_stat));
    out.push_str(&format!("TFG_STAT={}\n", tfg_stat));
    out.push_str(&format!("PPS_UNLOCK_STAT={}\n", pps_unlock_stat));
    out.push_str(&format!("SVOOC_CANARY={}\n", svooc_canary));
    out.push_str(&format!("PPS_55W_KO_BACKEND={}\n", "upstream_hook_g"));
    out.push_str(&format!(
        "PPS_55W_KO_ACTIVE={}\n",
        u8::from(pps_unlock_active)
    ));
    out.push_str(&format!("PUC_PATCHED={}\n", puc_patched));
    out.push_str(&format!("PUC_SKIPPED={}\n", puc_skipped));
    out.push_str(&format!("VBAT_MV={}\n", vbat_mv));
    out.push_str(&format!("IBAT_MA={}\n", ibat_raw));
    out.push_str(&format!("PACK_MW={}\n", pack_mw));
    out.push_str(&format!("UI_SOC={}\n", ui_soc));
    out.push_str(&format!("BATT_SOC={}\n", batt_soc));
    out.push_str(&format!("BATT_TEMP={}\n", batt_temp));
    out.push_str(&format!("SHELL_TEMP={}\n", shell_temp));
    out.push_str(&format!("WIRED_ONLINE={}\n", online));
    out.push_str(&format!("CHARGE_TYPE={}\n", chgtype));
    out.push_str(&format!("VBUS_MV={}\n", vbus_mv));
    out.push_str(&format!("BATT_RM={}\n", batt_rm));
    out.push_str(&format!("BATT_FCC={}\n", batt_fcc));
    out.push_str(&format!("BATT_REAL_FCC={}\n", batt_real_fcc_str));
    out.push_str(&format!("BATT_REAL_FCC_SRC={}\n", batt_real_fcc_src));
    out.push_str(&format!("BATT_SOH={}\n", batt_soh));
    out.push_str(&format!("BATT_CYCLE={}\n", batt_cycle_str));
    out.push_str(&format!("DEEP_DISCHG_COUNTS={}\n", deep_dischg_str));
    out.push_str(&format!("ADAPTER_POWER={}\n", adp_pw));
    out.push_str(&format!("DYN_CAP={}\n", dyn_cap));
    out.push_str(&format!("DYN_CEILING={}\n", dyn_ceil));
    out.push_str(&format!("THERMAL_PRED={}\n", th_pred));
    out.push_str(&format!("UFCS_DIS_ACTIVE={}\n", ufcs_dis_act));
    out.push_str(&format!("UFCS_DIS_VAL={}\n", ufcs_dis_val));
    out.push_str(&format!("VOOC_DIS_ACTIVE={}\n", vooc_dis_act));
    out.push_str(&format!("VOOC_DIS_VAL={}\n", vooc_dis_val));
    out.push_str(&format!("PPS_DIS_ACTIVE={}\n", pps_dis_act));
    out.push_str(&format!("PPS_DIS_VAL={}\n", pps_dis_val));
    out.push_str(&format!("LAST_TARGET_MA={}\n", last_target));
    out.push_str(&format!("TIMER_COUNT={}\n", timer_count));
    out.push_str(&format!("DROP_COUNT={}\n", st_drop_count));
    out.push_str(&format!("PROTO_REPLUG_MASK={}\n", st_proto_replug_mask));
    out.push_str(&format!("SHELL_INJECT_NODE_OK={}\n", sh_inj_ok));
    out.push_str(&format!("SHELL_INJECT_ACTIVE={}\n", sh_inj_act));
    out.push_str(&format!("SHELL_INJECT_STATE={}\n", sh_inj_state));
    out.push_str(&format!("SHELL_INJECT_GATE_TEMP={}\n", sh_gate_temp));
    out.push_str(&format!("PLC_FORCE_BUCK_NODE_OK={}\n", plc_buck_ok));
    out.push_str(&format!("PLC_FORCE_BUCK_ACTIVE={}\n", plc_buck_act));
    out.push_str(&cfg.emit_cfg_kv());
    out.push_str(&format!("POLICY_FV_DEFAULT={}\n", policy.fv_default.0));
    out.push_str(&format!(
        "POLICY_PPS_CLAMP_MV={}\n",
        policy.pps_no_ladder_clamp.0
    ));
    out.push_str(&format!("POLICY_PPS_VALIDATE_MAX_MV={}\n", pps_validate_max));
    out.push_str(&format!("POLICY_UFCS_CAP_MAX={}\n", policy.ufcs_cap_max.0));
    out.push_str(&format!("POLICY_UFCS_MAX_W={}\n", policy.ufcs_max_w()));
    out.push_str(&format!("POLICY_SVOOC_MAX_W={}\n", policy.vooc_max_w));
    out.push_str(&format!(
        "POLICY_UFCS_LT_SVOOC={}\n",
        u8::from(policy.ufcs_below_svooc())
    ));
    out.push_str(&format!("POLICY_PPS_CAP_MAX={}\n", policy.pps_cap_max.0));
    out.push_str(&format!(
        "POLICY_PPS_55W_UNLOCKABLE={}\n",
        u8::from(policy.pps_55w_unlockable)
    ));
    out.push_str(&format!(
        "POLICY_PPS_CP_MAX_MA={}\n",
        policy.pps_cp_max_ma.unwrap_or(0)
    ));
    out.push_str(&format!(
        "POLICY_PPS_IBAT_TARGET_MA={}\n",
        policy.pps_ibat_over_target_ma()
    ));
    out.push_str(&format!(
        "POLICY_SVOOC_CAP_MAX={}\n",
        policy.svooc_cap_max().0
    ));
    out.push_str(&format!("POLICY_WARM_TARGET={}\n", policy_warm_target.0));
    out.push_str(&format!("POLICY_OVER_HIGH={}\n", policy_over_high.0));
    out.push_str(&format!(
        "POLICY_ENGAGE_MAX_TEMP={}\n",
        policy_engage_max.0
    ));
    out.push_str("POLICY_TERM_CURR_SCOPE=bus_11v\n");
    out.push_str(&format!("CAPS_UFCS={}\n", u8::from(caps.has_ufcs_curr)));
    out.push_str(&format!("CAPS_PPS={}\n", u8::from(caps.has_pps_curr)));
    out.push_str(&format!("CAPS_VOOC_CURR={}\n", u8::from(caps.has_vooc_curr)));
    out.push_str(&format!(
        "CAPS_AP_VOOCPHY={}\n",
        u8::from(caps.has_ap_voocphy)
    ));
    out.push_str(&format!(
        "CAPS_ADSP_VOOC_ASSIST={}\n",
        u8::from(caps.supports_adsp_vooc_assist())
    ));
    out.push_str(&format!(
        "CAPS_UFCS_DISABLE={}\n",
        u8::from(caps.has_ufcs_disable)
    ));
    out.push_str(&format!(
        "CAPS_VOOC_DISABLE={}\n",
        u8::from(caps.has_vooc_disable)
    ));
    out.push_str(&format!(
        "CAPS_PPS_DISABLE={}\n",
        u8::from(caps.has_pps_disable)
    ));
    out.push_str(&format!("CAPS_SHELL_INJECT={}\n", sh_inj_ok));
    out.push_str(&format!("CAPS_PLC_BUCK={}\n", plc_buck_ok));

    // ---- 梦华 V2.4.2 兼容扩展键（160 键全集 + V3.0 新增）----
    let puc_ok = {
        let parts: Vec<&str> = puc_stat.split_whitespace().collect();
        parts.len() >= 4 && parts[2] == "1" && parts[3] == "0"
    };
    let ko_fb = u8::from(!(hook_ld == 1 && puc_ok));
    let (eff_thermal, eff_sp, eff_pps_sp, eff_fv) = if ko_fb == 0 {
        (
            cfg.thermal_target,
            cfg.setpoint,
            cfg.pps_setpoint,
            cfg.fv_target,
        )
    } else {
        let sp = cfg.setpoint.min(4500);
        let pps_sp = cfg.pps_setpoint.min(4480);
        let fv = if cfg.fv_target > 4500 || cfg.fv_target < sp {
            sp
        } else {
            cfg.fv_target
        };
        (cfg.thermal_target.min(430), sp, pps_sp, fv)
    };

    let mut x_limit_code = String::new();
    let mut x_limit_level = String::new();
    let mut x_limit_text = String::new();
    let mut x_limit_voter = String::new();
    let mut x_limit_val: i64 = 0;
    let mut x_pps_cap_eff: i64 = 0;
    if let Some(st_text) = read_full(&env.state_file()) {
        for line in st_text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "LIMIT_CODE" => x_limit_code = v.trim().to_string(),
                    "LIMIT_LEVEL" => x_limit_level = v.trim().to_string(),
                    "LIMIT_TEXT" => x_limit_text = v.trim().to_string(),
                    "LIMIT_VOTER" => x_limit_voter = v.trim().to_string(),
                    "LIMIT_VAL_MA" => x_limit_val = v.trim().parse().unwrap_or(0),
                    "PPS_CAP_EFF" => x_pps_cap_eff = v.trim().parse().unwrap_or(0),
                    _ => {}
                }
            }
        }
    }
    if x_limit_code.is_empty() {
        x_limit_code = "stock_auto".into();
        x_limit_level = "info".into();
        x_limit_text = "原厂协议自主控充中（模块未干预）".into();
    }
    if x_pps_cap_eff <= 0 {
        let base = if cfg.pps_5a_enable == 0 {
            3000
        } else {
            cfg.pps_cap_max.min(5000)
        };
        x_pps_cap_eff = if batt_temp >= 430 {
            base.min(2000)
        } else if batt_temp >= 410 {
            base.min(3000)
        } else {
            base
        };
    }

    let h_cycle = batt_cycle_str.clone();
    let h_soh = read_trimmed(&env.batt_dir.join("battery_soh")).unwrap_or_default();
    let h_rm = read_trimmed(&env.batt_dir.join("battery_rm")).unwrap_or_default();
    let h_fcc = read_trimmed(&env.batt_dir.join("battery_fcc")).unwrap_or_default();
    let h_vdiff = read_trimmed(&env.batt_dir.join("battery_vdiff")).unwrap_or_default();
    let h_manu = read_trimmed(&env.batt_dir.join("battery_manu_date")).unwrap_or_default();
    let h_notify = read_trimmed(&env.batt_dir.join("battery_notify_code")).unwrap_or_default();
    let h_ttf = read_trimmed(&env.ps_batt_dir.join("time_to_full_avg")).unwrap_or_default();

    let mut touch_available = 0u8;
    let mut touch_enabled = cfg.touch_enable;
    let mut touch_rate = cfg.touch_rate;
    let mut touch_applied = 0u8;
    let mut touch_note = String::new();
    let mut touch_pid: i64 = 0;
    if let Some(tt) = read_full(&env.log_dir.join(".touch_state")) {
        for line in tt.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "available" => touch_available = v.trim().parse().unwrap_or(0),
                    "enabled" => touch_enabled = v.trim().parse().unwrap_or(cfg.touch_enable),
                    "rate" => touch_rate = v.trim().parse().unwrap_or(cfg.touch_rate),
                    "applied" => touch_applied = v.trim().parse().unwrap_or(0),
                    "note" => touch_note = v.trim().to_string(),
                    "pid" => touch_pid = v.trim().parse().unwrap_or(0),
                    _ => {}
                }
            }
        }
    }
    // TOUCH_LOOP_PID 活性校验/兜底：`.touch_state` 的 pid 可能缺失或来自短命的 `touch --once` 进程，
    // 以 `/proc` 扫描到的 `touch` 角色进程为准（V3 的 argv 为 `bin/menghua_core touch --loop <pid>`）。
    let scanned = find_module_pids(env);
    if scanned.touch_pid != 0 && (touch_pid <= 0 || touch_pid as u32 != scanned.touch_pid) {
        touch_pid = scanned.touch_pid as i64;
    }

    let media_raw = Command::new(find_cmd("getprop"))
        .arg("ro.config.media_vol_steps")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let media_active = media_raw.parse::<i64>().map(|n| n + 1).unwrap_or(0);
    let media_managed = u8::from(env.mod_dir.join("system.prop").is_file());

    let zram_root = Path::new("/sys/block/zram0");
    let zram_sup = u8::from(zram_root.join("disksize").exists());
    let zram_bytes = read_trimmed(&zram_root.join("disksize"))
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    let zram_active = u8::from(zram_bytes > 0);
    let zram_mb = zram_bytes / (1024 * 1024);
    let comp = read_trimmed(&zram_root.join("comp_algorithm")).unwrap_or_default();
    let zram_algos: Vec<String> = comp
        .split_whitespace()
        .map(|s| s.trim_matches(|c| c == '[' || c == ']').to_string())
        .collect();
    let zram_algo_active = comp
        .split_whitespace()
        .find(|s| s.starts_with('['))
        .map(|s| s.trim_matches(|c| c == '[' || c == ']').to_string())
        .unwrap_or_default();
    let zram_managed = u8::from(
        cfg.zram_enable == 1
            && zram_active == 1
            && zram_mb == cfg.zram_size_mb
            && (zram_algo_active == cfg.zram_algo || zram_algo_active.is_empty()),
    );

    let super_ps_applied = u8::from(env.log_dir.join(".devicepolicy.applied").is_file());
    let super_ps_backup = u8::from(
        env.log_dir.join("devicepolicy.orig.xml").is_file()
            || env.log_dir.join(".devicepolicy.orig").is_file(),
    );
    let low_batt_pid = read_trimmed(&env.log_dir.join(".low_batt.pid")).unwrap_or_default();
    let csv_sessions = list_csv_files_sorted(&env.log_dir, false).len();

    let dtbo = crate::dtbo::read_dtbo_caps(env);
    let tri = |v: Option<bool>| match v {
        Some(true) => "1",
        Some(false) => "0",
        None => "unknown",
    };
    let ota = crate::dtbo::read_ota_alert(env);
    let (ota_alert, ota_prev_build, ota_cur_build, ota_prev_kernel, ota_cur_kernel) =
        match &ota {
            Some(a) => (
                1u8,
                a.prev_build.clone(),
                a.cur_build.clone(),
                a.prev_kernel.clone(),
                a.cur_kernel.clone(),
            ),
            None => (0u8, String::new(), String::new(), String::new(), String::new()),
        };
    let (ota_ko_status, ota_dtbo_reverted, ota_super_ps_warn) = match &ota {
        Some(a) => (
            a.ko_status.clone(),
            u8::from(a.dtbo_reverted),
            u8::from(a.super_ps_warn),
        ),
        None => (String::new(), 0u8, 0u8),
    };

    let mut kmi_status = String::new();
    let mut hook_fail_reason = String::new();
    if let Some(kg) = read_full(&env.kmi_gate_file()) {
        for line in kg.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "KMI_STATUS" => kmi_status = v.trim().to_string(),
                    "HOOK_FAIL_REASON" => hook_fail_reason = v.trim().to_string(),
                    _ => {}
                }
            }
        }
    }
    if kmi_status.is_empty() {
        kmi_status = "unknown".into();
    }
    if hook_fail_reason.is_empty() {
        hook_fail_reason = "none".into();
    }

    let mut watchdog_active = 0u8;
    if let Some(wd) = read_full(&env.log_dir.join(".watchdog")) {
        let mut tripped_at: i64 = 0;
        let mut cooldown: i64 = 0;
        for line in wd.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "tripped_at" => tripped_at = v.trim().parse().unwrap_or(0),
                    "cooldown" => cooldown = v.trim().parse().unwrap_or(0),
                    _ => {}
                }
            }
        }
        let now_s = (crate::sys::now_ms() / 1000) as i64;
        if tripped_at > 0
            && cooldown > 0
            && now_s >= tripped_at
            && now_s < tripped_at.saturating_add(cooldown)
        {
            watchdog_active = 1;
        }
    }

    let mut prot_failsafe: i64 = 0;
    let mut prot_drop: i64 = 0;
    let mut prot_last = String::new();
    if let Some(logtxt) = read_full(&env.log_file()) {
        for line in logtxt.lines() {
            if line.contains("FAILSAFE") {
                prot_failsafe += 1;
            }
            if line.contains("DROP_LATCH")
                || line.contains("drop_latched")
                || line.contains("BUS_DROP")
            {
                prot_drop += 1;
            }
            if line.contains("FAILSAFE")
                || line.contains("DROP_LATCH")
                || line.contains("WATCHDOG")
                || line.contains("HARD_RED")
                || line.contains("EMERG")
            {
                prot_last = line.trim().to_string();
            }
        }
    }

    let (run_mode, run_reason) = decide_run_mode(
        cfg.charge_enable,
        &ctl_phase,
        watchdog_active,
        hook_ld,
        ko_fb,
    );
    let tfg_temp = tfg_stat
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(-1);

    out.push_str(&format!("CFG_CAP_MAX={}\n", cfg.ufcs_cap_max));
    out.push_str(&format!("KO_FALLBACK={}\n", ko_fb));
    out.push_str(&format!("EFF_THERMAL_TARGET={}\n", eff_thermal));
    out.push_str(&format!("EFF_SETPOINT={}\n", eff_sp));
    out.push_str(&format!("EFF_PPS_SETPOINT={}\n", eff_pps_sp));
    out.push_str(&format!("EFF_FV_TARGET={}\n", eff_fv));
    out.push_str(&format!(
        "EFF_SHUTDOWN_VOLTAGE={}\n",
        cfg.gauge_shutdown_voltage
    ));
    out.push_str(&format!(
        "EFF_GAUGE_TERM_VOLTAGE={}\n",
        cfg.gauge_term_voltage
    ));
    out.push_str(&format!("EFF_SHUTDOWN_ENABLE={}\n", cfg.shutdown_enable));
    out.push_str(&format!("PPS_5A_ENABLE={}\n", cfg.pps_5a_enable));
    out.push_str(&format!("PPS_CAP_EFF={}\n", x_pps_cap_eff));
    out.push_str(&format!("HEALTH_CYCLE={}\n", h_cycle));
    out.push_str(&format!("HEALTH_SOH={}\n", h_soh));
    out.push_str(&format!("HEALTH_RM={}\n", h_rm));
    out.push_str(&format!("HEALTH_FCC={}\n", h_fcc));
    out.push_str(&format!("HEALTH_VDIFF={}\n", h_vdiff));
    out.push_str(&format!("HEALTH_MANU={}\n", h_manu));
    out.push_str(&format!("HEALTH_NOTIFY={}\n", h_notify));
    out.push_str(&format!("HEALTH_TTF={}\n", h_ttf));
    out.push_str(&format!("RUN_MODE={}\n", run_mode));
    out.push_str(&format!("RUN_MODE_REASON={}\n", run_reason));
    out.push_str(&format!("WATCHDOG_ACTIVE={}\n", watchdog_active));
    out.push_str(&format!("PROT_FAILSAFE_COUNT={}\n", prot_failsafe));
    out.push_str(&format!("PROT_DROP_COUNT={}\n", prot_drop));
    out.push_str(&format!("PROT_LAST_EVENT={}\n", prot_last));
    out.push_str(&format!("LIMIT_CODE={}\n", x_limit_code));
    out.push_str(&format!("LIMIT_LEVEL={}\n", x_limit_level));
    out.push_str(&format!("LIMIT_TEXT={}\n", x_limit_text));
    out.push_str(&format!("LIMIT_VOTER={}\n", x_limit_voter));
    out.push_str(&format!("LIMIT_VAL_MA={}\n", x_limit_val));
    out.push_str(&format!("DTBO_PPS_5A={}\n", tri(dtbo.pps_5a)));
    out.push_str(&format!("DTBO_PPS_MA={}\n", dtbo.pps_ma));
    out.push_str(&format!("DTBO_UFCS_7A={}\n", tri(dtbo.ufcs_7a)));
    out.push_str(&format!(
        "DTBO_OC_HZ={}\n",
        dtbo.oc_hz.map_or("unknown".to_string(), |v| v.to_string())
    ));
    out.push_str(&format!(
        "DTBO_TOOL_INSTALLED={}\n",
        u8::from(dtbo.tool_installed)
    ));
    out.push_str(&format!("OTA_ALERT={}\n", ota_alert));
    out.push_str(&format!("OTA_PREV_BUILD={}\n", ota_prev_build));
    out.push_str(&format!("OTA_CUR_BUILD={}\n", ota_cur_build));
    out.push_str(&format!("OTA_PREV_KERNEL={}\n", ota_prev_kernel));
    out.push_str(&format!("OTA_CUR_KERNEL={}\n", ota_cur_kernel));
    out.push_str(&format!("OTA_KO_STATUS={}\n", ota_ko_status));
    out.push_str(&format!("OTA_DTBO_REVERTED={}\n", ota_dtbo_reverted));
    out.push_str(&format!("OTA_SUPER_PS_WARN={}\n", ota_super_ps_warn));
    out.push_str(&format!("TOUCH_AVAILABLE={}\n", touch_available));
    out.push_str(&format!("TOUCH_ENABLED={}\n", touch_enabled));
    out.push_str(&format!("TOUCH_RATE={}\n", touch_rate));
    out.push_str(&format!("TOUCH_APPLIED={}\n", touch_applied));
    out.push_str(&format!("TOUCH_LOOP_PID={}\n", touch_pid));
    out.push_str(&format!("TOUCH_NOTE={}\n", touch_note));
    out.push_str(&format!(
        "TOUCH_OVERLAY_STATE={}\n",
        crate::touch::read_overlay_state(env)
    ));
    out.push_str(&format!("MEDIA_VOLUME_ACTIVE={}\n", media_active));
    out.push_str(&format!("MEDIA_VOLUME_RAW={}\n", media_raw));
    out.push_str(&format!("MEDIA_VOLUME_PROP_MANAGED={}\n", media_managed));
    out.push_str(&format!("ZRAM_SUPPORTED={}\n", zram_sup));
    out.push_str(&format!("ZRAM_ACTIVE={}\n", zram_active));
    out.push_str(&format!("ZRAM_SIZE_ACTIVE_MB={}\n", zram_mb));
    out.push_str(&format!("ZRAM_ALGO_ACTIVE={}\n", zram_algo_active));
    out.push_str(&format!("ZRAM_AVAILABLE_ALGOS={}\n", zram_algos.join(" ")));
    out.push_str(&format!("ZRAM_MANAGED={}\n", zram_managed));
    let lz4kds = crate::zram::detect_lz4kds(env);
    out.push_str(&format!(
        "ZRAM_LZ4KDS_DETECTED={}\n",
        u8::from(lz4kds.detected)
    ));
    out.push_str(&format!(
        "ZRAM_LZ4KDS_CONFLICT={}\n",
        u8::from(crate::zram::lz4kds_conflict(&lz4kds, cfg.zram_enable))
    ));
    out.push_str(&format!(
        "ZRAM_LZ4KDS_EXT_ID={}\n",
        lz4kds.external_module_id.clone().unwrap_or_default()
    ));
    let gate_ctx = crate::zram_lz4kds::collect_gate_context(env, &lz4kds);
    let gate_res = crate::zram_lz4kds::check_preinit_gate(&gate_ctx);
    out.push_str(&format!(
        "ZRAM_LZ4KDS_BUILTIN_SUPPORTED={}\n",
        u8::from(gate_res.is_ok())
    ));
    out.push_str(&format!(
        "ZRAM_LZ4KDS_BUILTIN_BLOCK_REASON={}\n",
        gate_res.err().unwrap_or_default()
    ));
    out.push_str(&format!(
        "ZRAM_LZ4KDS_KO_VARIANT={}\n",
        gate_ctx.ko_variant.map(|v| v.label()).unwrap_or("")
    ));
    let builtin_enabled = lz4kds.builtin_preinit_enabled;
    out.push_str(&format!(
        "ZRAM_LZ4KDS_BUILTIN_ENABLED={}\n",
        u8::from(builtin_enabled)
    ));
    let builtin_active = builtin_enabled
        && !lz4kds.module_active
        && (lz4kds.algo_present || lz4kds.sddc_present);
    out.push_str(&format!(
        "ZRAM_LZ4KDS_BUILTIN_ACTIVE={}\n",
        u8::from(builtin_active)
    ));
    let builtin_reboot_pending = crate::zram_lz4kds::builtin_reboot_pending(
        builtin_enabled,
        builtin_active,
        lz4kds.module_active,
        lz4kds.sddc_present,
        lz4kds.algo_present,
    );
    out.push_str(&format!(
        "ZRAM_LZ4KDS_BUILTIN_REBOOT_PENDING={}\n",
        u8::from(builtin_reboot_pending)
    ));
    let (builtin_size_mb, builtin_algo) = fs::read_to_string(
        env.mod_dir
            .join(crate::zram_lz4kds::PREINIT_DIR)
            .join(crate::zram_lz4kds::PREINIT_CONF),
    )
    .ok()
    .and_then(|t| crate::zram_lz4kds::parse_preinit_conf(&t))
    .unwrap_or((0, String::new()));
    out.push_str(&format!(
        "ZRAM_LZ4KDS_BUILTIN_SIZE_MB={}\n",
        builtin_size_mb
    ));
    out.push_str(&format!("ZRAM_LZ4KDS_BUILTIN_ALGO={}\n", builtin_algo));
    let zram_root = Path::new(crate::zram::ZRAM_ROOT);
    let mm_stat = fs::read_to_string(zram_root.join("mm_stat"))
        .ok()
        .and_then(|t| crate::zram_lz4kds::parse_mm_stat(&t))
        .unwrap_or_default();
    out.push_str(&format!("ZRAM_MM_ORIG_BYTES={}\n", mm_stat.orig_data_size));
    out.push_str(&format!(
        "ZRAM_MM_COMPR_BYTES={}\n",
        mm_stat.compr_data_size
    ));
    out.push_str(&format!(
        "ZRAM_MM_MEM_USED_BYTES={}\n",
        mm_stat.mem_used_total
    ));
    out.push_str(&format!(
        "ZRAM_SDDC_PRESENT={}\n",
        u8::from(lz4kds.sddc_present)
    ));
    let sddc_stat = fs::read_to_string(zram_root.join("sddc_stat"))
        .ok()
        .and_then(|t| crate::zram_lz4kds::parse_sddc_stat(&t))
        .unwrap_or_default();
    out.push_str(&format!("ZRAM_SDDC_ENABLED={}\n", sddc_stat.enabled));
    out.push_str(&format!("ZRAM_SDDC_ALIASES={}\n", sddc_stat.aliases));
    out.push_str(&format!("ZRAM_SDDC_DELTAS={}\n", sddc_stat.deltas));
    out.push_str(&format!(
        "ZRAM_SDDC_SAVED_BYTES={}\n",
        sddc_stat.saved_bytes
    ));
    out.push_str(&format!(
        "ZRAM_SDDC_SAVED_TOTAL_BYTES={}\n",
        sddc_stat.saved_bytes_total
    ));
    out.push_str(&format!(
        "ZRAM_SDDC_CONV_FAIL={}\n",
        sddc_stat.conversion_failures
    ));
    out.push_str(&format!(
        "ZRAM_SDDC_DECODE_FAIL={}\n",
        sddc_stat.decode_failures
    ));
    let mod_sys = Path::new(crate::zram_lz4kds::MOD_SYS_DIR);
    let mparams = crate::zram_lz4kds::read_module_params(mod_sys);
    out.push_str(&format!(
        "ZRAM_LZ4KDS_SELFTEST_CODEC={}\n",
        mparams.selftest_codec.unwrap_or_default()
    ));
    out.push_str(&format!(
        "ZRAM_LZ4KDS_SELFTEST_IO={}\n",
        mparams.selftest_io.unwrap_or_default()
    ));
    out.push_str(&format!(
        "ZRAM_LZ4KDS_NODEGRADE={}\n",
        mparams.lz4kds_nodegrade.unwrap_or_default()
    ));
    let holders = crate::zram_lz4kds::read_downstream_holders(mod_sys);
    out.push_str(&format!(
        "ZRAM_LZ4KDS_DOWNSTREAM_OK={}\n",
        u8::from(holders.downstream_ok)
    ));
    out.push_str(&format!(
        "ZRAM_LZ4KDS_DOWNSTREAM_HOLDERS={}\n",
        holders.holders.join(",")
    ));
    // 1C：仅只读 .display_oc_state，绝不在此处调用 dumpsys。
    let doc_state = crate::display_oc::read_state(env);
    out.push_str(&format!("DISPLAY_MAX_HZ={}\n", doc_state.max_hz));
    out.push_str(&format!("DISPLAY_ACTIVE_HZ={}\n", doc_state.active_hz));
    out.push_str(&format!(
        "DISPLAY_SUPPORTED_HZ={}\n",
        crate::display_oc::join_hz(&doc_state.supported_hz)
    ));
    out.push_str(&format!(
        "DISPLAY_OC_RUNNING={}\n",
        u8::from(crate::display_oc::running(env))
    ));
    out.push_str(&format!(
        "DISPLAY_OC_PID={}\n",
        crate::display_oc::running_pid(env)
    ));
    out.push_str(&format!(
        "DISPLAY_OC_LAST_RESULT={}\n",
        doc_state.last_result
    ));
    out.push_str(&format!("DISPLAY_OC_LAST_TS={}\n", doc_state.last_ts));
    out.push_str(&format!(
        "DISPLAY_OC_KICK_COUNT={}\n",
        doc_state.kick_count
    ));
    out.push_str(&format!("SUPER_PS_NATIVE_APPLIED={}\n", super_ps_applied));
    out.push_str(&format!("SUPER_PS_BACKUP_EXISTS={}\n", super_ps_backup));
    out.push_str(&format!("LOW_BATT_PID={}\n", low_batt_pid));
    out.push_str(&format!("CSV_SESSIONS={}\n", csv_sessions));
    out.push_str(&format!("TFG_TEMP={}\n", tfg_temp));
    out.push_str(&format!("BYPASS_FORCE_BUCK={}\n", plc_buck_act));
    out.push_str(&format!("KMI_STATUS={}\n", kmi_status));
    out.push_str(&format!("HOOK_FAIL_REASON={}\n", hook_fail_reason));
    out.push_str(&format!(
        "CONFLICT_PENDING_COUNT={}\n",
        crate::conflicts::pending_conflict_count(env)
    ));
    let ko_last_err = read_trimmed(&env.log_dir.join(".ko_last_err")).unwrap_or_default();
    out.push_str(&format!("KO_LAST_ERR={}\n", ko_last_err));
    let ddrc = crate::ddrc::probe_ddrc_summary(env);
    out.push_str(&format!("UV_CONFLICT={}\n", crate::ddrc::uv_conflict(env)));
    out.push_str(&format!("UV_ORIG_VBAT0_MV={}\n", ddrc.orig_v0_mv.unwrap_or(0)));
    out.push_str(&format!("UV_ORIG_VBAT1_MV={}\n", ddrc.orig_v1_mv.unwrap_or(0)));
    let uv_guard = read_trimmed(&env.log_dir.join(".uv_guard")).unwrap_or_default();
    out.push_str(&format!(
        "UV_LOW_VBAT_GUARD={}\n",
        u8::from(!uv_guard.is_empty())
    ));
    out.push_str(&format!("UV_GUARD_REASON={}\n", uv_guard));
    out.push_str(&format!(
        "ADV_SIG={}\n",
        crate::adv_info::session_adv_sig(env)
    ));
    let temp_full_active = crate::charge_limit::temp_full_active(env);
    let charge_limit_active = ctl_phase == "charge_limit";
    let charge_limit_mode = if cfg.charge_limit_enable != 1 {
        "off"
    } else if temp_full_active {
        "temp_full_bypass"
    } else if !st_charge_limit_mode.is_empty() {
        st_charge_limit_mode.as_str()
    } else {
        "off"
    };
    out.push_str(&format!(
        "CHARGE_LIMIT_ACTIVE={}\nCHARGE_LIMIT_ACT_MODE={}\nTEMP_FULL_ONCE_ACTIVE={}\n",
        u8::from(charge_limit_active),
        charge_limit_mode,
        u8::from(temp_full_active),
    ));
    let night_live = crate::night_mode::evaluate_night_mode(&cfg, crate::sys::local_hhmm_if_locked());
    let night_active = st_night_active.unwrap_or(night_live.active);
    let (night_eff_thermal_target, night_eff_cap_max) =
        crate::night_mode::effective_night_limits(&cfg, night_active);
    out.push_str(&format!(
        "NIGHT_MODE_ACTIVE={}\nNIGHT_EFF_THERMAL_TARGET={}\nNIGHT_EFF_CAP_MAX={}\n",
        u8::from(night_active),
        night_eff_thermal_target,
        night_eff_cap_max,
    ));
    let app_rules =
        crate::app_charge::read_rules_file(&env.mod_dir.join("app_charge_rules.conf"));
    let app_fg = crate::touch::fg_pkg(env);
    let app_rule = app_fg
        .as_deref()
        .and_then(|p| crate::app_charge::lookup_rule(&app_rules, p));
    let app_live = crate::app_charge::evaluate_app_charge(crate::app_charge::AppChargeInput {
        enable: cfg.app_charge_enable == 1,
        screen_on: crate::sys::screen_is_on(env),
        fg_pkg: app_fg.as_deref(),
        rule: app_rule,
        gentle_thermal: cfg.app_charge_gentle_thermal,
        cap_ma: cfg.app_charge_cap_ma,
        bypass_min_soc: cfg.app_charge_bypass_min_soc,
        plc_on: plc_active,
        ui_soc,
        mmi_supported: env.mmi_file.exists(),
    });
    let app_active = st_app_charge_active.unwrap_or(app_live.active);
    let app_profile = if st_app_charge_profile.is_empty() {
        app_live.tag
    } else {
        st_app_charge_profile.as_str()
    };
    let app_fg_out = st_app_charge_fg_pkg
        .clone()
        .unwrap_or_else(|| app_fg.clone().unwrap_or_default());
    out.push_str(&format!(
        "APP_CHARGE_ACTIVE={}\nAPP_CHARGE_FG_PKG={}\nAPP_CHARGE_PROFILE={}\nAPP_CHARGE_RULE_COUNT={}\n",
        u8::from(app_active),
        app_fg_out,
        app_profile,
        app_rules.len(),
    ));
    out.push_str(&format!(
        "PROTO_PRESET_ACTIVE={}\n",
        crate::proto_preset::proto_preset_read(env).as_str()
    ));
    out
}

fn emit_nodes_body(env: &SysEnv) -> String {
    let mut out = String::new();
    let mmi = read_trimmed(&env.mmi_file).unwrap_or_else(|| "NA".into());
    out.push_str(&format!("MMI={}\n", if mmi.is_empty() { "NA" } else { &mmi }));
    let mut eff_lines = Vec::new();
    let mut nodes: Vec<&str> = VOT_NODES.to_vec();
    if env.vot_dir.join("VOOC_CURR").is_dir() && !nodes.contains(&"VOOC_CURR") {
        // Place VOOC_CURR right after PPS_CURR for clean protocol grouping in diagnostics.
        if let Some(pos) = nodes.iter().position(|&n| n == "PPS_CURR") {
            nodes.insert(pos + 1, "VOOC_CURR");
        } else {
            nodes.push("VOOC_CURR");
        }
    }
    for &v in &nodes {
        let fa = read_trimmed(&env.vot_dir.join(v).join("force_active"))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "NA".into());
        let fv = read_trimmed(&env.vot_dir.join(v).join("force_val"))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "NA".into());
        out.push_str(&format!("FAV={}|{}|{}\n", v, fa, fv));
        if let Some(st) = read_full(&env.vot_dir.join(v).join("status")) {
            for line in st.lines() {
                if let Some(pos) = line.find("effective=") {
                    let name = line.split(':').next().unwrap_or(v).trim();
                    let eff = line[pos + "effective=".len()..].trim();
                    eff_lines.push(format!("EFF={}|{}\n", name, eff));
                }
            }
        }
    }
    for e in eff_lines {
        out.push_str(&e);
    }
    out
}

pub(crate) fn load_csv_row_cache(cache_path: &Path) -> (HashMap<String, (u64, i64, usize)>, usize) {
    let mut cache = HashMap::new();
    let mut lines = 0usize;
    if let Some(c_text) = read_full(cache_path) {
        for line in c_text.lines() {
            lines += 1;
            let p: Vec<&str> = line.split('|').collect();
            if p.len() >= 4 {
                if let (Ok(sz), Ok(mt), Ok(rows)) = (
                    p[1].parse::<u64>(),
                    p[2].parse::<i64>(),
                    p[3].parse::<usize>(),
                ) {
                    cache.insert(p[0].to_string(), (sz, mt, rows));
                }
            }
        }
    }
    (cache, lines)
}

fn save_csv_row_cache(cache_path: &Path, body: &str) {
    if body.is_empty() {
        let _ = fs::remove_file(cache_path);
    } else {
        let _ = write_atomic(cache_path, body, 0o644, false);
    }
}

fn emit_csv_list_body(env: &SysEnv) -> String {
    let files = list_csv_files_sorted(&env.log_dir, false);
    let cache_path = env.csv_cache_file();
    if files.is_empty() {
        let _ = fs::remove_file(&cache_path);
        return String::new();
    }

    let (cache, cache_lines) = load_csv_row_cache(&cache_path);

    let mut out = String::new();
    let mut new_cache = String::new();
    let mut hit_gz = 0usize;
    let mut dirty = false;

    for (bn, path, sz, mt) in &files {
        let rows = if bn.ends_with(".csv.gz") {
            if let Some(&(c_sz, c_mt, c_rows)) = cache.get(bn) {
                if c_sz == *sz && c_mt == *mt {
                    hit_gz += 1;
                    new_cache.push_str(&format!("{}|{}|{}|{}\n", bn, sz, mt, c_rows));
                    c_rows
                } else {
                    let r = count_csv_rows(path);
                    dirty = true;
                    new_cache.push_str(&format!("{}|{}|{}|{}\n", bn, sz, mt, r));
                    r
                }
            } else {
                let r = count_csv_rows(path);
                dirty = true;
                new_cache.push_str(&format!("{}|{}|{}|{}\n", bn, sz, mt, r));
                r
            }
        } else {
            count_csv_rows(path)
        };
        out.push_str(&format!("CSV={}|{}\n", bn, rows));
    }

    if cache_lines != hit_gz {
        dirty = true;
    }
    if dirty {
        save_csv_row_cache(&cache_path, &new_cache);
    }
    out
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

pub fn cmd_nodes(env: &SysEnv) -> String {
    format!("RESULT=ok\n{}", emit_nodes_body(env))
}

pub fn cmd_diag(env: &SysEnv) -> String {
    format!(
        "RESULT=ok\n{}{}---BEGIN---\n{}",
        emit_nodes_body(env),
        emit_csv_list_body(env),
        tail_lines(&env.log_file(), 120)
    )
}

pub fn cmd_set_conf(env: &SysEnv, args: &[String]) -> (i32, String) {
    if args.is_empty() {
        return (1, err_out("invalid_arg", Some("empty_args")));
    }
    // `UV_FORCE=1` 是解容事务放行开关，绝不落盘（否则 check-conf 会报 unknown_key）。
    let mut uv_force = std::env::var("UV_FORCE").ok().as_deref() == Some("1");
    let mut conf_pairs: Vec<String> = Vec::new();
    for a in args {
        if let Some((k, v)) = a.split_once('=') {
            if k == "UV_FORCE" {
                if v == "1" {
                    uv_force = true;
                }
                continue;
            }
        }
        conf_pairs.push(a.clone());
    }
    if conf_pairs.is_empty() {
        return (1, err_out("invalid_arg", Some("empty_args")));
    }
    let _lock = match DirLock::acquire(env.conf_lock_dir(), 40) {
        Some(l) => l,
        None => return (1, err_out("lock_busy", None)),
    };

    let (mut cfg, mut policy) = load_config_and_policy(env);
    let old_charge_enable = cfg.charge_enable;
    let old_shutdown_enable = cfg.shutdown_enable;
    let old_shutdown_term_enable = cfg.shutdown_term_enable;
    let old_gauge_shutdown = cfg.gauge_shutdown_voltage;
    let old_gauge_term = cfg.gauge_term_voltage;
    let old_ufcs = cfg.ufcs_enable;
    let old_vooc = cfg.vooc_enable;
    let old_pps = cfg.pps_enable;
    let old_svooc_cv = cfg.svooc_cv_enable;
    let old_svooc_cap = cfg.svooc_cap_max;
    let old_bypass_buck = cfg.bypass_force_buck;
    let old_cell_series = cfg.cell_series;
    let old_touch_en = cfg.touch_enable;
    let old_touch_rate = cfg.touch_rate;
    let old_touch_auto = cfg.touch_auto_switch;
    let old_touch_global = cfg.touch_rate_global;
    let old_media = cfg.media_volume_steps;
    let old_zram_en = cfg.zram_enable;
    let old_zram_algo = cfg.zram_algo.clone();
    let old_zram_size = cfg.zram_size_mb;
    let old_low_batt = cfg.low_batt_hold_enable;
    let old_low_batt_mode = cfg.low_batt_hold_mode.clone();
    let old_doc_enable = cfg.display_oc_restore_enable;
    let old_doc_target = cfg.display_oc_target_hz;
    let old_doc_step = cfg.display_oc_step_hz;
    let old_doc_trigger = cfg.display_oc_trigger.clone();
    let old_doc_delay = cfg.display_oc_delay_ms;
    let old_doc_gap = cfg.display_oc_step_gap_ms;

    for arg in &conf_pairs {
        let Some((k, v)) = arg.split_once('=') else {
            return (1, err_out("invalid_arg", Some(arg.as_str())));
        };
        if let Err(e) = cfg.set_var(k, v) {
            return (1, err_out(e.code, Some(&e.detail)));
        }
    }

    if cfg.cell_series != old_cell_series {
        policy = DevicePolicy::resolve(env, cfg.cell_series);
    }

    if let Err(e) = cfg.validate_for(&policy) {
        return (1, err_out(e.code, Some(&e.detail)));
    }

    // ---- 解容事务：写盘之前完成 50mV 低压校验与节点热同步（失败绝不改写磁盘）----
    let shutdown_touched = conf_pairs.iter().any(|a| {
        a.starts_with("SHUTDOWN_ENABLE=")
            || a.starts_with("SHUTDOWN_TERM_ENABLE=")
            || a.starts_with("GAUGE_SHUTDOWN_VOLTAGE=")
            || a.starts_with("GAUGE_TERM_VOLTAGE=")
            || a.starts_with("SHUTDOWN_VOLTAGE=")
    });
    let shutdown_changed = shutdown_touched
        || cfg.shutdown_enable != old_shutdown_enable
        || cfg.shutdown_term_enable != old_shutdown_term_enable
        || cfg.gauge_shutdown_voltage != old_gauge_shutdown
        || cfg.gauge_term_voltage != old_gauge_term;
    let cell_series = policy.cell_series;
    if shutdown_changed {
        let uv_conf = crate::ddrc::uv_conflict(env);
        if uv_conf != "none" {
            return (1, err_out("uv_conflict", Some(uv_conf)));
        }
        let restore_target = crate::ddrc::effective_restore_target_mv(
            env,
            &crate::ddrc::probe_ddrc_summary(env),
        );
        let old_eff = if old_shutdown_enable == 1 {
            old_gauge_shutdown
        } else {
            restore_target
        };
        let new_eff = if cfg.shutdown_enable == 1 {
            cfg.gauge_shutdown_voltage
        } else {
            restore_target
        };
        let old_term_eff = if old_shutdown_enable == 1 && old_shutdown_term_enable == 1 {
            old_gauge_term
        } else {
            restore_target
        };
        let new_term_eff = if cfg.shutdown_enable == 1 && cfg.shutdown_term_enable == 1 {
            cfg.gauge_term_voltage
        } else {
            restore_target
        };
        let disabling = old_shutdown_enable == 1 && cfg.shutdown_enable == 0;
        let mut target = 0i64;
        if disabling || new_eff > old_eff {
            target = target.max(new_eff);
        }
        if (disabling && old_shutdown_term_enable == 1) || new_term_eff > old_term_eff {
            target = target.max(new_term_eff);
        }
        if target > 0 && !uv_force {
            let vbat = crate::ddrc::read_live_vbat_cell_mv(env, cell_series);
            let blocked = match vbat {
                Some(v) => v <= target + crate::ddrc::UV_LOW_VBAT_GUARD_MARGIN_MV,
                None => true,
            };
            if blocked {
                let detail = format!(
                    "vbat_cell_mv={};target_mv={}",
                    vbat.map(|v| v.to_string())
                        .unwrap_or_else(|| "unavailable".to_string()),
                    target
                );
                return (1, err_out("uv_low_vbat", Some(&detail)));
            }
        }
        // 校验通过：先热同步 4 个内核节点（透传 uv_force=true 避免 1mV 边界差二次拦截）。
        let _ = crate::service::sync_shutdown_voltage_with_opts(
            env,
            cfg.shutdown_enable,
            cfg.gauge_shutdown_voltage,
            cfg.gauge_term_voltage,
            cfg.shutdown_term_enable,
            cell_series,
            true,
        );
    }

    if !conf_update_keys(env, &conf_pairs, true) {
        if shutdown_changed {
            let _ = crate::service::sync_shutdown_voltage_with_opts(
                env,
                old_shutdown_enable,
                old_gauge_shutdown,
                old_gauge_term,
                old_shutdown_term_enable,
                cell_series,
                true,
            );
        }
        return (1, err_out("write_failed", None));
    }

    // ---- 充电接管总开关热切换（1->0 精准停控充释节点；0->1 拉起 service-daemon）----
    if cfg.charge_enable != old_charge_enable {
        if cfg.charge_enable == 0 {
            let pids = find_module_pids_fast(env);
            for pid in [pids.ctl_pid, pids.wait_pid] {
                if pid > 0 {
                    let _ = Command::new(find_cmd("kill"))
                        .args(["-TERM", &pid.to_string()])
                        .output();
                }
            }
            clear_kernel_hooks(env);
            shell_temp_inject_clear(env);
            clear_all_forces(env, false);
            let _ = sync_plc_force_buck(env, false);
            let _ = crate::sys::mmi_set_enable(env, true);
            if !cfg!(test) && cvchg_loaded(env) {
                let _ = Command::new(find_cmd("rmmod")).arg("cvchg").output();
            }
        } else if !cfg!(test) {
            let pids = find_module_pids_fast(env);
            if pids.svc_pid == 0 {
                let self_exe = std::env::current_exe()
                    .unwrap_or_else(|_| env.mod_dir.join("bin/menghua_core"));
                let _ = Command::new(self_exe)
                    .arg("service-daemon")
                    .env("MODDIR", &env.mod_dir)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn();
            }
        }
    }

    let pids = find_module_pids_fast(env);
    let ht_active = read_ht_active_fast(env, pids.ctl_pid);
    let ht_hold = ht_hold_status(env, &cfg, &policy, None, None, pids.ctl_pid, ht_active);

    let mut replug = 0u8;
    let mut deferred_ht = 0u8;

    // Keep conf_lock held across protocol/PLC node sync via *_unlocked to prevent race window.
    if cfg.ufcs_enable != old_ufcs || cfg.vooc_enable != old_vooc || cfg.pps_enable != old_pps {
        if ht_hold {
            deferred_ht = 1;
        } else if pids.ctl_pid == 0 {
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
            let ((eu, ev, ep), _) =
                crate::proto_preset::defer_online_conflict_proto(online, preset, cur_ct, raw);
            let _ = sync_protocol_disables_unlocked(env, eu, ev, ep);
        }
        if read_trimmed(&env.usb_online_file).as_deref() == Some("1") {
            replug = 1;
        }
    }

    if cfg.bypass_force_buck != old_bypass_buck {
        if ht_hold {
            deferred_ht = 1;
        } else if pids.ctl_pid == 0 {
            let _ = sync_plc_force_buck_unlocked(env, cfg.bypass_force_buck == 1);
        }
    }

    if cfg.svooc_cv_enable != old_svooc_cv
        || cfg.svooc_cap_max != old_svooc_cap
        || cfg.vooc_enable != old_vooc
    {
        if ht_hold {
            deferred_ht = 1;
        } else if pids.ctl_pid == 0 {
            let _ = crate::service::sync_svooc_init_cap_for(env, &cfg, &policy);
        }
    }

    if cfg.shell_temp_inject == 0 && pids.ctl_pid == 0 {
        shell_temp_inject_clear(env);
    }

    let mut vol_changed = 0u8;
    let mut zram_changed = 0u8;
    let mut zram_rc = 0i32;
    let mut zram_applied_mb: i64 = 0;
    let mut zram_applied_algo = String::new();
    let mut zram_fallback = 0u8;
    if cfg.touch_enable != old_touch_en
        || cfg.touch_rate != old_touch_rate
        || cfg.touch_auto_switch != old_touch_auto
        || cfg.touch_rate_global != old_touch_global
    {
        let _ = crate::touch::apply_once(env);
    }
    if cfg.media_volume_steps != old_media
        || (cfg.media_volume_steps != 0 && !crate::volume::system_prop_path(env).is_file())
    {
        vol_changed = 1;
        let _ = crate::volume::sync_media_volume_prop(env, cfg.media_volume_steps);
    }
    let zram_touched = cfg.zram_enable != old_zram_en
        || cfg.zram_algo != old_zram_algo
        || cfg.zram_size_mb != old_zram_size;
    let mut preinit_res = crate::zram_lz4kds::PreinitSyncOutcome::default();
    if zram_touched {
        preinit_res = crate::zram_lz4kds::sync_algo_driven_preinit(
            env,
            cfg.zram_enable,
            cfg.zram_size_mb,
            &cfg.zram_algo,
        );
    }
    // V3.2.0：门禁拒绝 lz4kds/lz4kd 时不得把被拒算法留在 conf（避免误导性黄条）
    let mut lz4kds_algo_reverted = String::new();
    if let Some(fallback) = crate::zram_lz4kds::blocked_algo_revert(
        &old_zram_algo,
        &cfg.zram_algo,
        preinit_res.action == "blocked",
    ) {
        if cfg.zram_algo != fallback {
            cfg.zram_algo = fallback.clone();
            let _ = conf_update_keys(env, &[format!("ZRAM_ALGO={}", fallback)], true);
        }
        lz4kds_algo_reverted = fallback;
    }
    let pending_lz4kds_reboot = crate::zram_lz4kds::is_lz4kds_algo(&cfg.zram_algo)
        && matches!(preinit_res.action, "enabled" | "updated")
        && !crate::zram::available_algos(Path::new(crate::zram::ZRAM_ROOT))
            .iter()
            .any(|a| a == &cfg.zram_algo);

    if cfg.zram_enable == 1 && zram_touched && !pending_lz4kds_reboot {
        zram_changed = 1;
        zram_rc = crate::zram::apply_guarded(
            env,
            &cfg,
            Path::new(crate::zram::ZRAM_ROOT),
            Path::new(crate::zram::ZRAM_DEV),
        );
        if zram_rc == 0 {
            zram_applied_mb = cfg.zram_size_mb;
            let applied = crate::zram::active_algo(Path::new(crate::zram::ZRAM_ROOT));
            if !applied.is_empty() {
                zram_applied_algo = applied;
                if zram_applied_algo != cfg.zram_algo
                    && !matches!(preinit_res.action, "enabled" | "updated" | "disabled")
                {
                    zram_fallback = 1;
                    let _ = conf_update_keys(
                        env,
                        &[format!("ZRAM_ALGO={}", zram_applied_algo)],
                        true,
                    );
                }
            }
        }
    }
    let preinit_synced = u8::from(preinit_res.synced);
    let preinit_reboot = u8::from(preinit_res.reboot_required);
    let preinit_action = preinit_res.action;
    let preinit_block = preinit_res.block_reason.unwrap_or_default();
    if cfg.low_batt_hold_enable != old_low_batt || cfg.low_batt_hold_mode != old_low_batt_mode {
        if cfg.low_batt_hold_enable != 1 {
            let _ = Command::new(find_cmd("dumpsys"))
                .args(["battery", "reset"])
                .output();
        }
        let _ = crate::low_batt::sync(
            env,
            cfg.low_batt_hold_enable,
            &cfg.low_batt_hold_mode,
            &crate::low_batt::policy_xml(),
        );
    }
    let doc_touched = args
        .iter()
        .any(|a| a.split_once('=').is_some_and(|(k, _)| k.starts_with("DISPLAY_OC_")));
    if doc_touched
        || cfg.display_oc_restore_enable != old_doc_enable
        || cfg.display_oc_target_hz != old_doc_target
        || cfg.display_oc_step_hz != old_doc_step
        || cfg.display_oc_trigger != old_doc_trigger
        || cfg.display_oc_delay_ms != old_doc_delay
        || cfg.display_oc_step_gap_ms != old_doc_gap
    {
        let _ = crate::display_oc::ensure(env);
    }

    (
        0,
        format!(
            "RESULT=ok\nCODE=ok\nREPLUG_REQUIRED={}\nDEFERRED_HIGH_TEMP={}\nVOLUME_REBOOT_REQUIRED={}\nZRAM_CHANGED={}\nZRAM_APPLY_RC={}\nZRAM_APPLIED_MB={}\nZRAM_APPLIED_ALGO={}\nZRAM_FALLBACK={}\nZRAM_LZ4KDS_PREINIT_SYNCED={}\nZRAM_LZ4KDS_REBOOT_REQUIRED={}\nZRAM_LZ4KDS_ACTION={}\nZRAM_LZ4KDS_BLOCK_REASON={}\nZRAM_LZ4KDS_ALGO_REVERTED={}\n",
            replug,
            deferred_ht,
            vol_changed,
            zram_changed,
            zram_rc,
            zram_applied_mb,
            zram_applied_algo,
            zram_fallback,
            preinit_synced,
            preinit_reboot,
            preinit_action,
            preinit_block,
            lz4kds_algo_reverted
        ),
    )
}

pub fn cmd_reset_conf(env: &SysEnv) -> (i32, String) {
    let _lock = match DirLock::acquire(env.conf_lock_dir(), 40) {
        Some(l) => l,
        None => return (1, err_out("lock_busy", None)),
    };
    let (old, _) = load_config_and_policy(env);
    if !conf_write_default(env, true) {
        return (1, err_out("write_failed", None));
    }
    let (cfg, policy) = load_config_and_policy(env);
    // V3.2.0 3G：恢复默认后同步清理内置 LZ4KDS preinit 与一次性暂存标记。
    let _ = crate::zram_lz4kds::disable_builtin_preinit(env);
    let _ = fs::remove_file(env.log_dir.join(".temp_full_once"));
    let _ = fs::remove_file(env.log_dir.join(".proto_preset_once"));
    // 充电接管总开关由 0 恢复为默认 1 时，若无 service 则拉起守护（主循环 3s 内接管加载 KO）。
    if old.charge_enable == 0 && cfg.charge_enable == 1 && !cfg!(test) {
        let pids = find_module_pids_fast(env);
        if pids.svc_pid == 0 {
            let self_exe = std::env::current_exe()
                .unwrap_or_else(|_| env.mod_dir.join("bin/menghua_core"));
            let _ = Command::new(self_exe)
                .arg("service-daemon")
                .env("MODDIR", &env.mod_dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
    }
    let pids = find_module_pids_fast(env);
    let ht_active = read_ht_active_fast(env, pids.ctl_pid);
    let ht_hold = ht_hold_status(env, &cfg, &policy, None, None, pids.ctl_pid, ht_active);

    let mut deferred_ht = 0u8;
    if ht_hold {
        deferred_ht = 1;
    } else if pids.ctl_pid == 0 {
        let _ = sync_protocol_disables_unlocked(env, 1, 1, 1);
        let _ = sync_plc_force_buck_unlocked(env, false);
    }
    if pids.ctl_pid == 0 {
        clear_kernel_hooks(env);
        shell_temp_inject_clear(env);
        if !ht_hold {
            let _ = crate::service::sync_svooc_init_cap_for(env, &cfg, &policy);
        }
    }
    let replug = if (old.ufcs_enable != 1 || old.vooc_enable != 1 || old.pps_enable != 1)
        && read_trimmed(&env.usb_online_file).as_deref() == Some("1")
    {
        1
    } else {
        0
    };
    let mut vol_changed = 0u8;
    if cfg.media_volume_steps != old.media_volume_steps
        || !crate::volume::system_prop_path(env).is_file()
    {
        vol_changed = 1;
        let _ = crate::volume::sync_media_volume_prop(env, cfg.media_volume_steps);
    }
    let _ = crate::touch::apply_once(env);
    let _ = crate::service::sync_shutdown_voltage(
        env,
        cfg.shutdown_enable,
        cfg.gauge_shutdown_voltage,
        cfg.gauge_term_voltage,
        cfg.shutdown_term_enable,
    );
    let _ = crate::low_batt::sync(
        env,
        cfg.low_batt_hold_enable,
        &cfg.low_batt_hold_mode,
        &crate::low_batt::policy_xml(),
    );
    let _ = crate::display_oc::ensure(env);
    let _ = Command::new(find_cmd("dumpsys"))
        .args(["battery", "reset"])
        .output();
    (
        0,
        format!(
            "RESULT=ok\nCODE=ok\nREPLUG_REQUIRED={}\nDEFERRED_HIGH_TEMP={}\nVOLUME_REBOOT_REQUIRED={}\nZRAM_CHANGED=0\nZRAM_APPLY_RC=0\n",
            replug, deferred_ht, vol_changed
        ),
    )
}

pub fn cmd_stop_and_clear(env: &SysEnv) -> String {
    kill_module_procs(env, true);
    clear_all_forces(env, false);
    let _ = sync_plc_force_buck(env, false);
    clear_kernel_hooks(env);
    shell_temp_inject_clear(env);
    ht_hold_clear(env);
    let _ = crate::touch::restore(env);
    let _ = crate::service::sync_shutdown_voltage(env, 0, 3100, 3100, 0);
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
    "RESULT=ok\nCODE=ok\n".to_string()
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

pub fn cmd_set_hook(env: &SysEnv, param: &str, val: &str) -> (i32, String) {
    let node = match param {
        "full" => {
            if val != "0" && val != "1" {
                return (1, err_out("invalid_value", None));
            }
            "full_hook"
        }
        "ladder" => {
            if val != "0" && val != "1" {
                return (1, err_out("invalid_value", None));
            }
            "ladder_hook"
        }
        "warm" => {
            if val != "0" && val != "1" {
                return (1, err_out("invalid_value", None));
            }
            "warm_hook"
        }
        "pdo" => {
            if val != "0" && val != "1" {
                return (1, err_out("invalid_value", None));
            }
            "pdo_hook"
        }
        "reset" => {
            if val != "1" {
                return (1, err_out("invalid_value", None));
            }
            "ladder_reset"
        }
        _ => return (1, err_out("invalid_arg", None)),
    };
    if !cvchg_loaded(env) {
        return (1, err_out("cvchg_not_loaded", None));
    }
    if param != "reset" && val == "1" {
        return (1, err_out("use_set_conf", None));
    }
    if write_raw_line(&env.cvchg_param_dir.join(node), val).is_err() {
        return (1, err_out("write_failed", None));
    }
    (0, "RESULT=ok\nCODE=ok\n".to_string())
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

fn is_plain_pid_note(note: &str) -> bool {
    if note.is_empty() {
        return true;
    }
    if let Some(rest) = note.strip_prefix("err=") {
        return parse_i64_strict(rest).is_some();
    }
    if let Some(rest) = note.strip_prefix("adj=") {
        let mut parts = rest.split_whitespace();
        let Some(a) = parts.next() else { return false };
        if parse_i64_strict(a).is_none() {
            return false;
        }
        for p in parts {
            if let Some(v) = p.strip_prefix("err=").or_else(|| p.strip_prefix("int=")) {
                if parse_i64_strict(v).is_none() {
                    return false;
                }
            } else {
                return false;
            }
        }
        return true;
    }
    false
}

fn parse_csv_init_series(note: &str) -> Option<u8> {
    for tok in note.split_whitespace() {
        if let Some(v) = tok.strip_prefix("series=") {
            if v.eq_ignore_ascii_case("1S") || v == "1" {
                return Some(1);
            }
            if v.eq_ignore_ascii_case("2S") || v == "2" {
                return Some(2);
            }
        }
    }
    None
}

pub fn cmd_csv_read(env: &SysEnv, bn: &str) -> (i32, String) {
    if !validate_csv_name(bn) {
        return (1, err_out("invalid_filename", None));
    }
    let path = env.log_dir.join(bn);
    if !path.is_file() {
        return (1, err_out("not_found", None));
    }
    let text = match read_csv_text(&path) {
        Some(t) => t,
        None => return (1, err_out("not_found", None)),
    };
    let (_cfg, policy) = load_config_and_policy(env);
    let mut series_u8 = policy.cell_series.as_u8();
    let mut series_f = f64::from(series_u8);

    let mut rows: Vec<String> = Vec::new();
    let mut bad: usize = 0;
    let mut started = false;
    let mut prev_raw: f64 = 0.0;

    let mut start_ts_s = "0".to_string();
    let mut end_ts_s = "0".to_string();
    let mut start_ts: f64 = 0.0;
    let mut end_ts: f64 = 0.0;
    let mut start_soc: f64 = 0.0;
    let mut end_soc: f64 = 0.0;

    let mut maxp = 0.0f64;
    let mut minp = 0.0f64;
    let mut maxi = 0.0f64;
    let mut mini = 0.0f64;
    let mut maxt = 0.0f64;
    let mut mint = 0.0f64;
    let mut minv = 0.0f64;
    let mut maxv = 0.0f64;
    let mut maxvbus = 0.0f64;

    let mut idx_maxp = 0usize;
    let mut idx_minp = 0usize;
    let mut idx_maxi = 0usize;
    let mut idx_mini = 0usize;
    let mut idx_maxv = 0usize;
    let mut idx_minv = 0usize;
    let mut idx_maxt = 0usize;
    let mut idx_mint = 0usize;

    let mut ah = 0.0f64;
    let mut wh = 0.0f64;
    let mut prev_ts = 0.0f64;
    let mut prev_i = 0.0f64;
    let mut prev_pw = 0.0f64;

    let mut evt_idx: Vec<usize> = Vec::new();
    let mut prev_evt_note = String::new();
    let mut tr = 0usize;
    let mut prot = 0usize;
    let mut cv_soc: i64 = -1;
    let mut proto = String::new();

    for (line_no, raw_line) in text.lines().enumerate() {
        if line_no == 0 {
            continue;
        }
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let cols: Vec<&str> = line.split(',').collect();
        let c0 = cols.first().map(|s| s.trim()).unwrap_or("");
        let c1 = cols.get(1).map(|s| s.trim()).unwrap_or("");
        if c0 == "init" || c1 == "init" || c0.is_empty() || c1.is_empty() {
            if !started && (c0 == "init" || c1 == "init") {
                for cell in cols.iter().skip(2) {
                    if let Some(s) = parse_csv_init_series(cell.trim()) {
                        series_u8 = s;
                        series_f = f64::from(s);
                        break;
                    }
                }
            }
            continue;
        }
        if cols.len() < 9 {
            bad += 1;
            continue;
        }
        let ts = match c0.parse::<f64>() {
            Ok(v) if v.is_finite() && v >= 0.0 => v,
            _ => {
                bad += 1;
                continue;
            }
        };
        let soc = match parse_u64_strict(c1) {
            Some(v) => v as f64,
            None => {
                bad += 1;
                continue;
            }
        };
        let v = match parse_u64_strict(cols[2].trim()) {
            Some(v) if v > 0 => v as f64,
            _ => {
                bad += 1;
                continue;
            }
        };
        if started && ts <= prev_raw {
            bad += 1;
            continue;
        }
        prev_raw = ts;
        started = true;

        let i = cols[3].trim().parse::<f64>().unwrap_or(0.0).abs();
        let tp = cols[4].trim().parse::<f64>().unwrap_or(0.0);
        let vbus = cols[5].trim().parse::<f64>().unwrap_or(0.0);
        let chgtype_s = cols[6].trim();
        let note = cols[8].trim();
        let pw = (series_f * v * i) / 1_000_000.0;

        let idx = rows.len();
        rows.push(line.to_string());

        if idx == 0 {
            start_ts_s = c0.to_string();
            start_ts = ts;
            start_soc = soc;
            maxp = pw;
            minp = pw;
            idx_maxp = 0;
            idx_minp = 0;
            maxi = i;
            mini = i;
            idx_maxi = 0;
            idx_mini = 0;
            maxt = tp;
            mint = tp;
            idx_maxt = 0;
            idx_mint = 0;
            minv = v;
            maxv = v;
            idx_minv = 0;
            idx_maxv = 0;
            maxvbus = vbus;
        } else {
            if pw > maxp {
                maxp = pw;
                idx_maxp = idx;
            }
            if pw < minp {
                minp = pw;
                idx_minp = idx;
            }
            if i > maxi {
                maxi = i;
                idx_maxi = idx;
            }
            if i < mini {
                mini = i;
                idx_mini = idx;
            }
            if tp > maxt {
                maxt = tp;
                idx_maxt = idx;
            }
            if tp < mint {
                mint = tp;
                idx_mint = idx;
            }
            if v < minv {
                minv = v;
                idx_minv = idx;
            }
            if v > maxv {
                maxv = v;
                idx_maxv = idx;
            }
            if vbus > maxvbus {
                maxvbus = vbus;
            }
            if prev_ts > 0.0 && ts > 0.0 {
                let dt = ts - prev_ts;
                if dt > 0.0 && dt <= 60.0 {
                    ah += ((i + prev_i) * 0.5) * dt / 3_600_000.0;
                    wh += ((pw + prev_pw) * 0.5) * dt / 3600.0;
                }
            }
        }
        end_ts_s = c0.to_string();
        end_ts = ts;
        end_soc = soc;
        prev_ts = ts;
        prev_i = i;
        prev_pw = pw;

        if !is_plain_pid_note(note) {
            if note != prev_evt_note {
                if evt_idx.len() < 40 {
                    evt_idx.push(idx);
                }
                prev_evt_note = note.to_string();
            }
        } else {
            prev_evt_note.clear();
        }
        if note == "TIMER_DONE" {
            tr += 1;
        }
        if matches!(
            note,
            "FAILSAFE"
                | "FAILSAFE_BREAKER"
                | "HARD_RED"
                | "EMERG"
                | "HW_TRIP"
                | "HIGH_TEMP_RELEASE"
                | "BUS_DROP"
        ) {
            prot += 1;
        }
        if cv_soc < 0 && note == "CV_ONLY" {
            cv_soc = (soc + 0.5) as i64;
        }
        if !chgtype_s.is_empty() && chgtype_s != "0" {
            proto = chgtype_s.to_string();
        }
    }

    let n = rows.len();
    let dur = if n > 0 && end_ts > start_ts {
        (end_ts - start_ts + 0.5) as i64
    } else {
        0
    };
    let dsoc = end_soc - start_soc;
    let fcc = if n >= 20 && dsoc >= 20.0 && ah > 0.0 {
        format!("{:.2}", ah * 100.0 / dsoc)
    } else {
        "NA".to_string()
    };
    let cv_s = if cv_soc >= 0 {
        cv_soc.to_string()
    } else {
        "NA".to_string()
    };

    let mut out = String::with_capacity(8192);
    out.push_str("RESULT=ok\n");
    out.push_str(&format!("FILE={}\nCELL_SERIES={}\n", bn, series_u8));
    out.push_str(&format!(
        "ROWS={}\nSTART_TS={}\nEND_TS={}\nDURATION_S={}\nSTART_SOC={}\nEND_SOC={}\n",
        n,
        start_ts_s,
        end_ts_s,
        dur,
        (start_soc + 0.5) as i64,
        (end_soc + 0.5) as i64
    ));
    out.push_str(&format!(
        "PEAK_W={:.1}\nMIN_W={:.1}\nPEAK_MA={}\nMIN_MA={}\nPEAK_T={:.1}\nMIN_T={:.1}\n",
        maxp,
        minp,
        (maxi + 0.5) as i64,
        (mini + 0.5) as i64,
        maxt / 10.0,
        mint / 10.0
    ));
    out.push_str(&format!(
        "MIN_VBAT_MV={}\nMAX_VBAT_MV={}\nPEAK_VBUS_MV={}\n",
        (minv + 0.5) as i64,
        (maxv + 0.5) as i64,
        (maxvbus + 0.5) as i64
    ));
    out.push_str(&format!(
        "CHARGE_AH={:.3}\nCHARGE_WH={:.2}\nEST_FCC_AH={}\nPROTECT_HITS={}\nCV_ONLY_SOC={}\n",
        ah, wh, fcc, prot, cv_s
    ));
    out.push_str(&format!(
        "TIMER_DONE={}\nPROTO={}\nBAD_ROWS={}\n---BEGIN---\n",
        tr, proto, bad
    ));

    if n <= 160 {
        for r in &rows {
            out.push_str(r);
            out.push('\n');
        }
    } else {
        let mut keep: BTreeSet<usize> = BTreeSet::new();
        keep.insert(0);
        keep.insert(n - 1);
        for idx in [
            idx_maxp, idx_minp, idx_maxi, idx_mini, idx_maxv, idx_minv, idx_maxt, idx_mint,
        ] {
            keep.insert(idx);
        }
        for &e in &evt_idx {
            keep.insert(e);
        }
        let need = 160usize.saturating_sub(keep.len());
        for m in 0..need {
            let idx = if need == 1 {
                n / 2
            } else {
                ((m as f64) * ((n - 1) as f64) / ((need - 1) as f64) + 0.5) as usize
            }
            .min(n - 1);
            if !keep.insert(idx) {
                for d in 1..=n {
                    if idx + d < n && keep.insert(idx + d) {
                        break;
                    }
                    if idx >= d && keep.insert(idx - d) {
                        break;
                    }
                }
            }
        }
        for idx in keep {
            out.push_str(&rows[idx]);
            out.push('\n');
        }
    }

    (0, out)
}

fn prune_csv_cache_entry(env: &SysEnv, bn: &str) {
    let cache_path = env.csv_cache_file();
    let Some(content) = read_full(&cache_path) else {
        return;
    };
    let filtered: String = content
        .lines()
        .filter(|l| l.split('|').next().unwrap_or("") != bn)
        .map(|l| format!("{}\n", l))
        .collect();
    if filtered.is_empty() {
        let _ = fs::remove_file(&cache_path);
    } else {
        let _ = write_atomic(&cache_path, &filtered, 0o644, false);
    }
}

fn resolve_active_csv_name(env: &SysEnv) -> String {
    let pids = find_module_pids_fast(env);
    if pids.ctl_pid == 0 {
        return String::new();
    }
    if let Some(st) = read_full(&env.state_file()) {
        for line in st.lines() {
            if let Some(v) = line.strip_prefix("CSV_FILE=") {
                let cand = Path::new(v.trim())
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                if validate_csv_name(cand) {
                    return cand.to_string();
                }
            }
        }
    }
    list_csv_files_sorted(&env.log_dir, true)
        .first()
        .map(|(latest, _, _, _)| latest.clone())
        .unwrap_or_default()
}

pub fn cmd_csv_delete(env: &SysEnv, bn: &str) -> (i32, String) {
    if !validate_csv_name(bn) {
        return (1, err_out("invalid_filename", None));
    }
    let path = env.log_dir.join(bn);
    if !path.is_file() {
        return (1, err_out("not_found", None));
    }
    let active_csv = resolve_active_csv_name(env);
    if !active_csv.is_empty() && active_csv == bn {
        return (1, err_out("csv_in_use", None));
    }

    if fs::remove_file(&path).is_err() || path.exists() {
        return (1, err_out("delete_failed", None));
    }
    if bn.ends_with(".gz") {
        prune_csv_cache_entry(env, bn);
    }
    (0, format!("RESULT=ok\nCODE=ok\nFILE={}\n", bn))
}

/// Remove inactive CSV / CSV.GZ files containing at most 1 data row (unengaged sessions).
/// Reuses `.csv_rows.cache` for `.csv.gz` files so cleanup never forks `gzip -dc` redundantly.
pub fn cmd_csv_prune_empty(env: &SysEnv) -> (i32, String) {
    let active_csv = resolve_active_csv_name(env);
    let files = list_csv_files_sorted(&env.log_dir, false);
    let cache_path = env.csv_cache_file();
    if files.is_empty() {
        let _ = fs::remove_file(&cache_path);
        return (0, "RESULT=ok\nCODE=ok\nDELETED=0\nSKIPPED=0\n".to_string());
    }

    let (cache, cache_lines) = load_csv_row_cache(&cache_path);
    let mut new_cache = String::new();
    let mut hit_gz = 0usize;
    let mut cache_dirty = false;
    let mut deleted = 0usize;
    let mut skipped = 0usize;

    for (bn, path, sz, mt) in &files {
        let is_gz = bn.ends_with(".csv.gz");
        let rows = if is_gz {
            if let Some(&(c_sz, c_mt, c_rows)) = cache.get(bn) {
                if c_sz == *sz && c_mt == *mt {
                    hit_gz += 1;
                    c_rows
                } else {
                    cache_dirty = true;
                    count_csv_rows(path)
                }
            } else {
                cache_dirty = true;
                count_csv_rows(path)
            }
        } else {
            count_csv_rows(path)
        };

        if rows <= 1 {
            if !active_csv.is_empty() && active_csv == *bn {
                skipped += 1;
                if is_gz {
                    new_cache.push_str(&format!("{}|{}|{}|{}\n", bn, sz, mt, rows));
                }
                continue;
            }
            if fs::remove_file(path).is_ok() && !path.exists() {
                deleted += 1;
                if is_gz {
                    cache_dirty = true;
                }
                continue;
            }
        }

        if is_gz {
            new_cache.push_str(&format!("{}|{}|{}|{}\n", bn, sz, mt, rows));
        }
    }

    if cache_lines != hit_gz {
        cache_dirty = true;
    }
    if cache_dirty {
        save_csv_row_cache(&cache_path, &new_cache);
    }

    (
        0,
        format!(
            "RESULT=ok\nCODE=ok\nDELETED={}\nSKIPPED={}\n",
            deleted, skipped
        ),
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
                .join(format!("menghua_ace5pro-{}.log", format_compact_ts()));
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

fn read_kv_file(path: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(txt) = read_full(path) {
        for raw in txt.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if let Some((k, v)) = line.split_once('=') {
                let k = k.trim();
                let v = v.trim();
                if !k.is_empty() {
                    out.push((k.to_string(), v.to_string()));
                }
            }
        }
    }
    out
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

pub(crate) fn read_tail_text(path: &Path, max_lines: usize) -> Option<String> {
    let txt = read_full(path)?;
    let lines: Vec<&str> = txt.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    Some(lines[start..].join("\n") + "\n")
}

fn read_mem_total_mb() -> i64 {
    if let Some(txt) = read_full(Path::new("/proc/meminfo")) {
        for line in txt.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                let kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse::<i64>().ok())
                    .unwrap_or(0);
                return kb / 1024;
            }
        }
    }
    0
}

fn read_zram_probe(ram_mb: i64) -> (String, String, i64) {
    let comp = read_trimmed(Path::new("/sys/block/zram0/comp_algorithm")).unwrap_or_default();
    let algos: Vec<String> = comp
        .split_whitespace()
        .map(|s| s.trim_matches(|c| c == '[' || c == ']').to_string())
        .collect();
    let default_algo = if algos.iter().any(|a| a == "lz4") {
        "lz4".to_string()
    } else {
        algos.first().cloned().unwrap_or_default()
    };
    let mut best_mb = 16384i64;
    let mut best_diff = i64::MAX;
    for p in [10240i64, 12288, 16384, 20480, 24576] {
        let d = (ram_mb - p).abs();
        if d < best_diff {
            best_diff = d;
            best_mb = p;
        }
    }
    (algos.join(" "), default_algo, best_mb)
}

fn dumpsys_field(text: &str, key: &str) -> String {
    for line in text.lines() {
        if let Some(pos) = line.find(key) {
            let rest = &line[pos + key.len()..];
            if let Some(tok) = rest.split_whitespace().next() {
                return tok.trim_matches(|c| c == ',' || c == '"').to_string();
            }
        }
    }
    String::new()
}

fn probe_apk() -> (u8, String, String) {
    let Ok(out) = Command::new(find_cmd("pm"))
        .args(["list", "packages"])
        .output()
    else {
        return (0, String::new(), String::new());
    };
    let listed = String::from_utf8_lossy(&out.stdout)
        .lines()
        .any(|l| l.trim() == "package:com.menghua.ace5pro");
    if !listed {
        return (0, String::new(), String::new());
    }
    let ver = Command::new(find_cmd("dumpsys"))
        .args(["package", "com.menghua.ace5pro"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    (
        1,
        dumpsys_field(&ver, "versionCode="),
        dumpsys_field(&ver, "versionName="),
    )
}

pub fn cmd_touch_rules(env: &SysEnv, args: &[String]) -> (i32, String) {
    let act = args.first().map(|s| s.as_str()).unwrap_or("");
    let rules_path = env.mod_dir.join("touch_rules.conf");
    match act {
        "list" => {
            let rules = read_kv_file(&rules_path);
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
            let mut rules = read_kv_file(&rules_path);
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
            let mut rules = read_kv_file(&rules_path);
            rules.retain(|(k, _)| k != pkg);
            if write_kv_file(&rules_path, &rules) {
                let _ = crate::touch::apply_once(env);
                (0, "RESULT=ok\n".into())
            } else {
                (1, "RESULT=err\nCODE=write_failed\n".into())
            }
        }
        "clear" => {
            let _ = fs::write(&rules_path, "");
            let _ = crate::touch::apply_once(env);
            (0, "RESULT=ok\n".into())
        }
        "fg" => (0, format!("RESULT=ok\nFG_PKG={}\n", foreground_pkg())),
        _ => (1, "RESULT=err\nCODE=unknown_action\n".into()),
    }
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
    if let Some(o) = cmd.output().ok().filter(|o| o.status.success()) {
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            let pkg = line.trim().trim_start_matches("package:");
            if pkg.is_empty() {
                continue;
            }
            if !kw.is_empty() && !pkg.contains(kw) {
                continue;
            }
            pkgs.push(pkg.to_string());
        }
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
            let names = read_kv_file(&names_path);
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
            let mut names = read_kv_file(&names_path);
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
            let mut names = read_kv_file(&names_path);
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
    let _ = fs::create_dir_all(&env.log_dir);
    let backup = env.log_dir.join("devicepolicy.orig.xml");
    let orig_state = env.log_dir.join(".devicepolicy.orig");
    let src = Path::new(SUPER_PS_POLICY_XML);
    if src.is_file() {
        let copy_res = fs::copy(src, &backup);
        if copy_res.is_err() {
            return (1, "RESULT=err\nCODE=backup_failed\nERR=backup_failed\n".into());
        }
        let _ = fs::write(&orig_state, "existed\n");
    } else {
        let _ = fs::remove_file(&backup);
        let _ = fs::write(&orig_state, "absent\n");
    }
    let _ = fs::write(
        env.log_dir.join(".devicepolicy.ver"),
        getprop_value("ro.build.display.id"),
    );
    (0, "RESULT=ok\nCODE=ok\n".into())
}

pub fn cmd_super_ps_restore(env: &SysEnv) -> (i32, String) {
    let backup = env.log_dir.join("devicepolicy.orig.xml");
    let orig_state = read_trimmed(&env.log_dir.join(".devicepolicy.orig")).unwrap_or_default();
    let src = Path::new(SUPER_PS_POLICY_XML);
    if orig_state == "existed" && backup.is_file() {
        let _ = fs::copy(&backup, src);
    } else if orig_state == "absent" && src.is_file() {
        let _ = fs::remove_file(src);
    }
    let _ = fs::remove_file(env.log_dir.join(".devicepolicy.applied"));
    let _ = conf_update_keys(env, &["LOW_BATT_HOLD_ENABLE=0".to_string()], false);
    let _ = Command::new(find_cmd("dumpsys"))
        .args(["battery", "reset"])
        .output();
    (0, "RESULT=ok\nCODE=ok\n".into())
}

pub fn cmd_snapshot(env: &SysEnv) -> (i32, String) {
    let out_dir = if cfg!(test) {
        env.export_dir.clone()
    } else {
        std::env::var("MHT_SNAPSHOT_OUT_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let d = PathBuf::from("/sdcard/Download/梦华 Ace 5 Pro 工具箱");
                if d.is_dir() {
                    d
                } else {
                    env.export_dir.clone()
                }
            })
    };
    if fs::create_dir_all(&out_dir).is_err() {
        return (1, err_out("mkdir_failed", None));
    }
    let tmp = env.log_dir.join(format!(".snapshot.{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    if fs::create_dir_all(&tmp).is_err() {
        return (1, err_out("mkdir_failed", None));
    }
    let summary = format!(
        "=== module.prop ===\n{}\n=== status ===\n{}\n=== nodes ===\n{}\n",
        read_full(&env.prop_file()).unwrap_or_default(),
        cmd_status(env),
        cmd_nodes(env)
    );
    let _ = fs::write(
        tmp.join("summary.txt"),
        crate::bundle::redact_text(&summary),
    );
    if let Some(log) = read_tail_text(&env.log_file(), 400) {
        let _ = fs::write(
            tmp.join("log-tail.txt"),
            crate::bundle::redact_text(&log),
        );
    }
    for (src, dst) in [
        (env.state_file(), "state.txt"),
        (env.thermal_file(), "thermal.txt"),
        (env.log_dir.join(".watchdog"), "watchdog.txt"),
        (env.log_dir.join(".touch_state"), "touch_state.txt"),
        (env.conf_path.clone(), "menghua_ace5pro.conf"),
    ] {
        if src.is_file() {
            if let Some(txt) = read_full(&src) {
                let _ = fs::write(tmp.join(dst), crate::bundle::redact_text(&txt));
            }
        }
    }
    let name = format!("menghua_ace5pro-snapshot-{}.tar.gz", format_compact_ts());
    let out_path = out_dir.join(&name);
    let status = Command::new(find_cmd("tar"))
        .arg("-czf")
        .arg(&out_path)
        .arg("-C")
        .arg(&tmp)
        .arg(".")
        .status();
    let _ = fs::remove_dir_all(&tmp);
    if !matches!(status, Ok(s) if s.success()) {
        let _ = fs::remove_file(&out_path);
        return (1, err_out("archive_failed", None));
    }
    (0, format!("RESULT=ok\nCODE=ok\nPATH={}\n", out_path.display()))
}

pub fn cmd_probe(env: &SysEnv) -> (i32, String) {
    let model = getprop_value("ro.product.model");
    let device = getprop_value("ro.product.device");
    let android = getprop_value("ro.build.version.release");
    let build = getprop_value("ro.build.display.id");
    let kernel = uname_r();
    let kmi = crate::device::parse_kmi_key(&kernel).unwrap_or_default();
    let root = if Path::new("/data/adb/ksu").is_dir() {
        "KernelSU"
    } else if Path::new("/data/adb/ap").is_dir() {
        "APatch"
    } else if Path::new("/data/adb/magisk").is_dir() {
        "Magisk"
    } else {
        ""
    };
    let kmi_ok = u8::from(kmi == "6.6-android15-8-4k");
    let ko_loaded = u8::from(cvchg_loaded(env));
    let puc = read_trimmed(&env.cvchg_param_dir.join("puc_stat")).unwrap_or_default();
    let hook_ok = {
        let p: Vec<&str> = puc.split_whitespace().collect();
        u8::from(p.len() >= 4 && p[2] == "1" && p[3] == "0")
    };
    let dtbo = crate::dtbo::read_dtbo_caps(env);
    let dtbo_5a = match dtbo.pps_5a {
        Some(true) => "1",
        Some(false) => "0",
        None => "unknown",
    };
    let curl = u8::from(find_cmd("curl").exists());
    let busybox = u8::from(find_cmd("busybox").exists());
    let soh = read_trimmed(&env.batt_dir.join("battery_soh")).unwrap_or_default();
    let ram_mb = read_mem_total_mb();
    let (algos, default_algo, default_mb) = read_zram_probe(ram_mb);
    let (apk_installed, apk_ver, apk_name) = probe_apk();
    let bundled = u8::from(env.mod_dir.join("apk/menghua_ace5pro_toolbox.apk").is_file());
    let bundled_ver = if bundled == 1 {
        read_trimmed(&env.mod_dir.join("apk/version")).unwrap_or_default()
    } else {
        String::new()
    };
    let first = u8::from(env.log_dir.join(".first_run_done").is_file());
    let mut out = String::from("RESULT=ok\n");
    out.push_str(&format!("PROBE_MODEL={}\n", model));
    out.push_str(&format!("PROBE_DEVICE={}\n", device));
    out.push_str(&format!("PROBE_ANDROID={}\n", android));
    out.push_str(&format!("PROBE_BUILD={}\n", build));
    out.push_str(&format!("PROBE_KERNEL={}\n", kernel));
    out.push_str(&format!("PROBE_KMI={}\n", kmi));
    out.push_str(&format!("PROBE_ROOT={}\n", root));
    out.push_str(&format!("PROBE_KO_KMI_OK={}\n", kmi_ok));
    out.push_str(&format!("PROBE_KO_LOADED={}\n", ko_loaded));
    out.push_str(&format!("PROBE_HOOK_OK={}\n", hook_ok));
    out.push_str(&format!("PROBE_PUC_STAT={}\n", puc));
    out.push_str(&format!("PROBE_DTBO_5A={}\n", dtbo_5a));
    out.push_str(&format!("PROBE_CURL={}\n", curl));
    out.push_str(&format!("PROBE_BUSYBOX={}\n", busybox));
    out.push_str(&format!("PROBE_SOH={}\n", soh));
    out.push_str(&format!("PROBE_RAM_MB={}\n", ram_mb));
    out.push_str(&format!("PROBE_ZRAM_ALGOS={}\n", algos));
    out.push_str(&format!("PROBE_ZRAM_DEFAULT_ALGO={}\n", default_algo));
    out.push_str(&format!("PROBE_ZRAM_DEFAULT_MB={}\n", default_mb));
    out.push_str(&format!("PROBE_APK_INSTALLED={}\n", apk_installed));
    out.push_str(&format!("PROBE_APK_VERSION={}\n", apk_ver));
    out.push_str(&format!("PROBE_APK_NAME={}\n", apk_name));
    out.push_str(&format!("PROBE_BUNDLED_APK={}\n", bundled));
    out.push_str(&format!("PROBE_BUNDLED_VER={}\n", bundled_ver));
    out.push_str(&format!("PROBE_FIRST_RUN_DONE={}\n", first));
    (0, out)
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
    let apk = env.mod_dir.join("apk/menghua_ace5pro_toolbox.apk");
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

pub fn cmd_ota_ack(env: &SysEnv) -> (i32, String) {
    let build = getprop_value("ro.build.display.id");
    let kernel = uname_r();
    let kmi = crate::device::parse_kmi_key(&kernel).unwrap_or_default();
    if crate::dtbo::ack_ota_baseline(env, &build, &kernel, &kmi) {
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

pub fn cmd_csv_sessions(env: &SysEnv, args: &[String]) -> (i32, String) {
    let limit = args
        .first()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(10)
        .clamp(1, 50);
    let files = list_csv_files_sorted(&env.log_dir, false);
    let (_, policy) = load_config_and_policy(env);
    let series_f = f64::from(policy.cell_series.as_u8());
    let mut out = String::from("RESULT=ok\n");
    let mut idx = 0usize;
    for (bn, path, _, _) in files.iter().take(limit) {
        let Some(text) = read_csv_text(path) else {
            continue;
        };
        idx += 1;
        let mut soc0: i64 = 0;
        let mut soc1: i64 = 0;
        let mut ep0: f64 = 0.0;
        let mut ep1: f64 = 0.0;
        let mut n = 0usize;
        let mut pwmax = 0.0f64;
        let mut tpmax: i64 = 0;
        let mut note = String::new();
        let mut points: Vec<i64> = Vec::new();
        for line in text.lines().skip(1) {
            let f: Vec<&str> = line.split(',').collect();
            if f.len() < 2 || f[1] == "init" || f[1].is_empty() {
                continue;
            }
            let soc = f[1].parse::<i64>().unwrap_or(0);
            let ep = f[0].parse::<f64>().unwrap_or(0.0);
            let vb = f.get(2).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
            let ib = f.get(3).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
            let tp = f.get(4).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
            if n == 0 {
                soc0 = soc;
                ep0 = ep;
            }
            soc1 = soc;
            ep1 = ep;
            n += 1;
            let pw = (series_f * (vb / 1000.0) * (ib / 1000.0)).abs();
            if pw > pwmax {
                pwmax = pw;
            }
            if tp > tpmax {
                tpmax = tp;
            }
            if let Some(s) = f.get(8).filter(|s| !s.trim().is_empty()) {
                note = s.trim().to_string();
            }
            points.push(soc);
        }
        if n == 0 {
            out.push_str(&format!(
                "SESSION_{}_FILE={}\nSESSION_{}_EMPTY=1\n",
                idx, bn, idx
            ));
            continue;
        }
        out.push_str(&format!("SESSION_{}_FILE={}\n", idx, bn));
        out.push_str(&format!("SESSION_{}_START={}\n", idx, soc0));
        out.push_str(&format!("SESSION_{}_END={}\n", idx, soc1));
        out.push_str(&format!("SESSION_{}_DELTA={}\n", idx, soc1 - soc0));
        out.push_str(&format!(
            "SESSION_{}_DUR={}\n",
            idx,
            (ep1 - ep0).max(0.0) as i64
        ));
        out.push_str(&format!("SESSION_{}_EPOCH={}\n", idx, ep1 as i64));
        out.push_str(&format!("SESSION_{}_PEAK_W={:.1}\n", idx, pwmax));
        out.push_str(&format!(
            "SESSION_{}_PEAK_T={:.1}\n",
            idx,
            tpmax as f64 / 10.0
        ));
        out.push_str(&format!("SESSION_{}_POINTS={}\n", idx, n));
        out.push_str(&format!("SESSION_{}_NOTE={}\n", idx, note));
        let step = (n / 24).max(1);
        let spark: Vec<String> = points
            .iter()
            .step_by(step)
            .take(24)
            .map(|v| v.to_string())
            .collect();
        out.push_str(&format!("SESSION_{}_SPARK={}\n", idx, spark.join(" ")));
    }
    out.push_str(&format!("SESSION_COUNT={}\n", idx));
    (0, out)
}

pub fn cmd_diag_bundle(env: &SysEnv, args: &[String]) -> (i32, String) {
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
        Err(code) => (
            1,
            format!("RESULT=error\nCODE={}\nERR={}\n", code, code),
        ),
    }
}

pub fn cmd_display_oc_kick(env: &SysEnv) -> (i32, String) {
    let (cfg, _) = load_config_and_policy(env);
    let out = crate::display_oc::kick_once(env, &cfg);
    (out.exit_code(), out.to_kv())
}

pub fn cmd_display_oc_probe(env: &SysEnv) -> (i32, String) {
    let ok = crate::display_oc::probe_and_cache(env).is_some();
    let st = crate::display_oc::read_state(env);
    (
        0,
        format!(
            "RESULT={}\nCODE={}\nDISPLAY_MAX_HZ={}\nDISPLAY_ACTIVE_HZ={}\nDISPLAY_SUPPORTED_HZ={}\n",
            if ok { "ok" } else { "skip" },
            if ok { "ok" } else { "skip:probe_unavailable" },
            st.max_hz,
            st.active_hz,
            crate::display_oc::join_hz(&st.supported_hz)
        ),
    )
}

fn cmd_zram_lz4kds_enable(env: &SysEnv, args: &[String]) -> (i32, String) {
    let (cfg, _) = load_config_and_policy(env);
    let mut size_mb: Option<i64> = None;
    let mut algo: Option<String> = None;
    for arg in args {
        let Some((k, v)) = arg.split_once('=') else {
            return (1, err_out("invalid_arg", Some(arg)));
        };
        match k {
            "size_mb" => match v.parse::<i64>() {
                Ok(n) => size_mb = Some(n),
                Err(_) => return (1, err_out("invalid_arg", Some(arg))),
            },
            "algo" => algo = Some(v.to_string()),
            _ => return (1, err_out("invalid_arg", Some(arg))),
        }
    }
    let size_mb = match size_mb {
        Some(n) => n,
        None if cfg.zram_enable == 1 => cfg.zram_size_mb,
        None => {
            let text = fs::read_to_string("/proc/meminfo").unwrap_or_default();
            crate::zram_lz4kds::default_size_mb_from_meminfo(&text)
        }
    };
    let algo = algo.unwrap_or_else(|| "lz4kds".to_string());
    if !crate::zram_lz4kds::valid_size_mb(size_mb) || !crate::zram_lz4kds::valid_algo(&algo) {
        return (1, err_out("invalid_arg", Some("zram_size_or_algo")));
    }
    match crate::zram_lz4kds::enable_builtin_preinit(env, size_mb, &algo) {
        Ok(()) => (
            0,
            format!(
                "RESULT=ok\nCODE=ok\nREBOOT_REQUIRED=1\nZRAM_LZ4KDS_BUILTIN_ENABLED=1\nZRAM_LZ4KDS_BUILTIN_SIZE_MB={}\nZRAM_LZ4KDS_BUILTIN_ALGO={}\n",
                size_mb, algo
            ),
        ),
        Err(code) => (1, err_out(&code, None)),
    }
}

fn cmd_zram_lz4kds_disable(env: &SysEnv) -> (i32, String) {
    match crate::zram_lz4kds::disable_builtin_preinit(env) {
        Ok(()) => (
            0,
            "RESULT=ok\nCODE=ok\nREBOOT_REQUIRED=1\nZRAM_LZ4KDS_BUILTIN_ENABLED=0\n".to_string(),
        ),
        Err(code) => (1, err_out(&code, None)),
    }
}

fn cmd_charge_limit_temp_full(env: &SysEnv, args: &[String]) -> (i32, String) {
    let arg = args.first().map(|s| s.as_str()).unwrap_or("1");
    let enable = match arg {
        "1" => true,
        "0" => false,
        _ => return (1, err_out("invalid_arg", Some(arg))),
    };
    if !crate::charge_limit::temp_full_set(env, enable) {
        return (1, err_out("write_failed", None));
    }
    if enable && read_trimmed(&env.mmi_file).as_deref() == Some("0") {
        let _ = crate::sys::mmi_set_enable(env, true);
    }
    (
        0,
        format!(
            "RESULT=ok\nCODE=ok\nTEMP_FULL_ONCE_ACTIVE={}\n",
            u8::from(crate::charge_limit::temp_full_active(env))
        ),
    )
}

fn cmd_app_charge_rules(env: &SysEnv, args: &[String]) -> (i32, String) {
    let act = args.first().map(|s| s.as_str()).unwrap_or("");
    let path = env.mod_dir.join("app_charge_rules.conf");
    match act {
        "list" => {
            let rules = crate::app_charge::read_rules_file(&path);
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
            let mut rules = read_kv_file(&path);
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
            let mut rules = read_kv_file(&path);
            rules.retain(|(k, _)| k != pkg);
            if write_kv_file(&path, &rules) {
                (0, "RESULT=ok\n".into())
            } else {
                (1, "RESULT=err\nCODE=write_failed\n".into())
            }
        }
        "clear" => {
            let _ = fs::write(&path, "");
            (0, "RESULT=ok\n".into())
        }
        _ => (1, "RESULT=err\nCODE=unknown_action\n".into()),
    }
}

/// `cmd_proto_preset` 切回 `Auto` 的同步策略（纯函数，便于单测覆盖全部优先级）：
/// 返回 `(skip_sync, deferred, switches)`。
/// - 控充运行中（`ctl_running`）且 `Auto`：仅删一次性标记交由主控下一拍平滑接管（`skip_sync=true`）；
/// - 高温保持：`deferred=true` 不写节点；
/// - 否则：在线且无控充进程时套用在线防毛刺守卫（避免当场把当前握手协议写 `*_DISABLE=1`）。
pub fn proto_preset_sync_plan(
    preset_is_auto: bool,
    ctl_running: bool,
    ht_hold: bool,
    online: bool,
    cur_ct: Option<i64>,
    raw: (u8, u8, u8),
) -> (bool, bool, (u8, u8, u8)) {
    if preset_is_auto && ctl_running {
        return (true, false, raw);
    }
    if ht_hold {
        return (false, true, raw);
    }
    if online && !ctl_running {
        let preset = if preset_is_auto {
            crate::proto_preset::ProtoPreset::Auto
        } else {
            // 非 Auto 预设不做在线守卫（显式选择即刻生效）
            return (false, false, raw);
        };
        let (sw, _) = crate::proto_preset::defer_online_conflict_proto(
            online,
            preset,
            cur_ct,
            raw,
        );
        return (false, false, sw);
    }
    (false, false, raw)
}

fn cmd_proto_preset(env: &SysEnv, args: &[String]) -> (i32, String) {
    let act = args.first().map(|s| s.as_str()).unwrap_or("get");
    let preset = match act {
        "get" => {
            return (
                0,
                format!(
                    "RESULT=ok\nPROTO_PRESET={}\n",
                    crate::proto_preset::proto_preset_read(env).as_str()
                ),
            );
        }
        "set" => {
            let v = args.get(1).map(|s| s.as_str()).unwrap_or("");
            match crate::proto_preset::ProtoPreset::parse(v) {
                Some(p) => p,
                None => return (1, err_out("invalid_arg", Some(v))),
            }
        }
        "clear" => crate::proto_preset::ProtoPreset::Auto,
        _ => return (1, err_out("invalid_arg", Some(act))),
    };
    if !crate::proto_preset::proto_preset_set(env, preset) {
        return (1, err_out("write_failed", None));
    }
    let (cfg, _) = load_config_and_policy(env);
    let (u, v, p) = crate::proto_preset::resolve_effective_proto_switches(&cfg, preset);
    let online_flag = read_trimmed(&env.usb_online_file).as_deref() == Some("1");
    let online = u8::from(online_flag);
    let pids = find_module_pids_fast(env);
    let cur_ct = if online_flag {
        read_battery_log(env)
            .filter(|b| b.wired_online == 1 && b.charge_type > 0)
            .map(|b| b.charge_type)
    } else {
        None
    };
    let (skip_sync, deferred_flag, (eu, ev, ep)) = proto_preset_sync_plan(
        preset == crate::proto_preset::ProtoPreset::Auto,
        pids.ctl_pid != 0,
        crate::sys::ht_hold_exists(env),
        online_flag,
        cur_ct,
        (u, v, p),
    );
    let deferred = u8::from(deferred_flag);
    if skip_sync {
        // 控充运行中切回 Auto：仅删一次性标记，交由主控下一拍平滑接管，避免当场断流。
        let _ = fs::remove_file(env.log_dir.join(".proto_preset_once"));
    } else if deferred == 0 {
        let _ = crate::sys::sync_protocol_disables(env, eu, ev, ep);
    }
    (
        0,
        format!(
            "RESULT=ok\nCODE=ok\nPROTO_PRESET={}\nONLINE={}\nDEFERRED_HIGH_TEMP={}\n",
            preset.as_str(),
            online,
            deferred
        ),
    )
}

fn valid_conflict_module_id(id: &str) -> bool {
    if id.is_empty() || id.len() > 64 || id.starts_with('.') || id.contains("..") {
        return false;
    }
    if id == "menghua_ace5pro" {
        return false;
    }
    id.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn parse_conflict_domains(csv: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for raw in csv.split(',') {
        let d = raw.trim();
        if d.is_empty() {
            continue;
        }
        let Some(known) = crate::conflicts::DOMAINS.iter().find(|x| **x == d) else {
            return Vec::new();
        };
        if !out.contains(known) {
            out.push(*known);
        }
    }
    out
}

fn conflict_module_roots(env: &SysEnv) -> Vec<PathBuf> {
    if cfg!(test) {
        return env
            .mod_dir
            .parent()
            .map(|p| vec![p.to_path_buf()])
            .unwrap_or_default();
    }
    let mut v = Vec::new();
    for r in ["/data/adb/modules", "/data/adb/modules_update"] {
        if Path::new(r).is_dir() {
            v.push(PathBuf::from(r));
        }
    }
    if v.is_empty() {
        if let Some(p) = env.mod_dir.parent() {
            v.push(p.to_path_buf());
        }
    }
    v
}

fn locate_conflict_module_dirs(env: &SysEnv, id: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in conflict_module_roots(env) {
        let d = root.join(id);
        if d.is_dir() && !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

fn rewrite_lines_removing_id(path: &Path, remove: impl Fn(&str) -> bool) {
    let Ok(txt) = fs::read_to_string(path) else {
        return;
    };
    let kept: Vec<&str> = txt
        .lines()
        .filter(|l| !l.trim().is_empty() && !remove(l))
        .collect();
    let mut body = String::new();
    for l in kept {
        body.push_str(l);
        body.push('\n');
    }
    let _ = fs::write(path, body);
}

fn refresh_conflict_cache(env: &SysEnv) {
    let rep = crate::conflicts::scan_conflicts(env);
    let _ = crate::conflicts::refresh_pending_cache(env, &rep);
}

/// WebUI 冲突二选一裁决：
/// - `uninstall_theirs`：仅对目标模块打 `disable`+`remove`（绝不 `rm -rf`），重开我方域；
/// - `keep_theirs`：停用我方冲突域并立即热释放，写 `conflict_decisions.conf`。
fn cmd_conflict_resolve(env: &SysEnv, args: &[String]) -> (i32, String) {
    let action = args.first().map(|s| s.as_str()).unwrap_or("");
    let target_id = args.get(1).map(|s| s.as_str()).unwrap_or("");
    let domains_csv = args.get(2).map(|s| s.as_str()).unwrap_or("");
    if action != "uninstall_theirs" && action != "keep_theirs" {
        return (1, err_out("invalid_arg", Some("action")));
    }
    if !valid_conflict_module_id(target_id) {
        return (1, err_out("invalid_module_id", Some(target_id)));
    }
    let domains = parse_conflict_domains(domains_csv);
    if domains.is_empty() {
        return (1, err_out("invalid_domains", Some(domains_csv)));
    }
    let target_dirs = locate_conflict_module_dirs(env, target_id);
    if target_dirs.is_empty() {
        return (1, err_out("module_not_found", Some(target_id)));
    }
    let _lock = match DirLock::acquire(env.conf_lock_dir(), 40) {
        Some(l) => l,
        None => return (1, err_out("lock_busy", None)),
    };
    let decisions_path = env.log_dir.join("conflict_decisions.conf");
    let yields_path = env.log_dir.join("install_yields.conf");
    let id_owned = target_id.to_string();
    if action == "uninstall_theirs" {
        for target_dir in &target_dirs {
            let _ = fs::write(target_dir.join("disable"), "");
            let _ = fs::write(target_dir.join("remove"), "");
        }
        if !cfg!(test) {
            let roots: Vec<PathBuf> = [
                "/metadata/vold/ksu/preinit",
                "/metadata/watchdog/ksu/preinit",
                "/metadata/ksu/preinit",
            ]
            .iter()
            .map(|p| PathBuf::from(p).join(target_id))
            .collect();
            let _ = crate::zram_lz4kds::cleanup_at(
                &PathBuf::from("/nonexistent-menghua-preinit"),
                &roots,
                Path::new(crate::zram_lz4kds::KSUD_PATH),
                true,
            );
        }
        let mut pairs: Vec<String> = Vec::new();
        for d in &domains {
            match *d {
                "charging" => pairs.push("CHARGE_ENABLE=1".to_string()),
                "shell_temp" => pairs.push("SHELL_TEMP_INJECT=1".to_string()),
                "touch" => pairs.push("TOUCH_ENABLE=1".to_string()),
                "jierong" => pairs.push("SHUTDOWN_ENABLE=1".to_string()),
                "volume" => pairs.push("MEDIA_VOLUME_STEPS=30".to_string()),
                "zram" => pairs.push("ZRAM_ENABLE=1".to_string()),
                _ => {}
            }
        }
        if !pairs.is_empty() && !conf_update_keys(env, &pairs, true) {
            return (1, err_out("write_failed", None));
        }
        let (cfg, policy) = load_config_and_policy(env);
        if domains.contains(&"volume") {
            let _ = crate::volume::sync_media_volume_prop(env, cfg.media_volume_steps);
        }
        if domains.contains(&"zram") {
            let _ = crate::zram_lz4kds::sync_algo_driven_preinit(
                env,
                cfg.zram_enable,
                cfg.zram_size_mb,
                &cfg.zram_algo,
            );
        }
        if domains.contains(&"touch") && cfg.touch_enable == 1 {
            let _ = crate::touch::apply_once(env);
        }
        if domains.contains(&"jierong") && cfg.shutdown_enable == 1 {
            let _ = crate::service::sync_shutdown_voltage_with_opts(
                env,
                cfg.shutdown_enable,
                cfg.gauge_shutdown_voltage,
                cfg.gauge_term_voltage,
                cfg.shutdown_term_enable,
                policy.cell_series,
                false,
            );
        }
        if domains.contains(&"charging") && cfg.charge_enable == 1 && !cfg!(test) {
            let pids = find_module_pids_fast(env);
            if pids.svc_pid == 0 {
                let self_exe = std::env::current_exe()
                    .unwrap_or_else(|_| env.mod_dir.join("bin/menghua_core"));
                let _ = Command::new(self_exe)
                    .arg("service-daemon")
                    .env("MODDIR", &env.mod_dir)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn();
            }
        }
        rewrite_lines_removing_id(&decisions_path, |l| {
            l.split_once('=').is_some_and(|(k, _)| k.trim() == id_owned)
        });
        rewrite_lines_removing_id(&yields_path, |l| {
            l.split('\t').nth(1).is_some_and(|id| id.trim() == id_owned)
        });
        refresh_conflict_cache(env);
        return (
            0,
            "RESULT=ok\nCODE=ok\nACTION=uninstall_theirs\nREBOOT_REQUIRED=1\n".to_string(),
        );
    }

    // keep_theirs：置 0 我方冲突域并立即热释放
    let mut pairs: Vec<String> = Vec::new();
    for d in &domains {
        match *d {
            "charging" => pairs.push("CHARGE_ENABLE=0".to_string()),
            "shell_temp" => pairs.push("SHELL_TEMP_INJECT=0".to_string()),
            "touch" => {
                pairs.push("TOUCH_ENABLE=0".to_string());
                pairs.push("TOUCH_AUTO_SWITCH=0".to_string());
            }
            "jierong" => {
                pairs.push("SHUTDOWN_ENABLE=0".to_string());
                pairs.push("SHUTDOWN_TERM_ENABLE=0".to_string());
            }
            "volume" => pairs.push("MEDIA_VOLUME_STEPS=0".to_string()),
            "zram" => pairs.push("ZRAM_ENABLE=0".to_string()),
            _ => {}
        }
    }
    if !pairs.is_empty() && !conf_update_keys(env, &pairs, true) {
        return (1, err_out("write_failed", None));
    }
    let (cfg, _) = load_config_and_policy(env);
    let mut reboot = 0u8;
    if domains.contains(&"charging") && cfg.charge_enable == 0 {
        let pids = find_module_pids_fast(env);
        for pid in [pids.ctl_pid, pids.wait_pid] {
            if pid > 0 {
                let _ = Command::new(find_cmd("kill"))
                    .args(["-TERM", &pid.to_string()])
                    .output();
            }
        }
        clear_kernel_hooks(env);
        shell_temp_inject_clear(env);
        clear_all_forces(env, false);
        let _ = sync_plc_force_buck(env, false);
        let _ = crate::sys::mmi_set_enable(env, true);
        if !cfg!(test) && cvchg_loaded(env) {
            let _ = Command::new(find_cmd("rmmod")).arg("cvchg").output();
        }
    }
    if domains.contains(&"shell_temp") && cfg.shell_temp_inject == 0 {
        shell_temp_inject_clear(env);
    }
    if domains.contains(&"touch") {
        let _ = crate::touch::restore(env);
    }
    if domains.contains(&"jierong") {
        let restore =
            crate::ddrc::effective_restore_target_mv(env, &crate::ddrc::probe_ddrc_summary(env));
        let _ = crate::service::sync_shutdown_voltage(env, 0, restore, restore, 0);
    }
    if domains.contains(&"volume") {
        let _ = crate::volume::sync_media_volume_prop(env, cfg.media_volume_steps);
        reboot = 1;
    }
    if domains.contains(&"zram") {
        let _ = crate::zram_lz4kds::disable_builtin_preinit(env);
        let _ = crate::zram_lz4kds::sync_algo_driven_preinit(
            env,
            0,
            cfg.zram_size_mb,
            &cfg.zram_algo,
        );
        reboot = 1;
    }
    // 写裁决记录（先去重同模块历史行，避免重复点击叠加多行）
    rewrite_lines_removing_id(&decisions_path, |l| {
        l.split_once('=').is_some_and(|(k, _)| k.trim() == id_owned)
    });
    let mut decisions = fs::read_to_string(&decisions_path).unwrap_or_default();
    if !decisions.ends_with('\n') && !decisions.is_empty() {
        decisions.push('\n');
    }
    decisions.push_str(&format!("{}={}\n", target_id, domains_csv));
    let _ = fs::write(&decisions_path, decisions);
    rewrite_lines_removing_id(&yields_path, |l| {
        l.split('\t').nth(1).is_some_and(|id| id.trim() == id_owned)
    });
    refresh_conflict_cache(env);
    (
        0,
        format!(
            "RESULT=ok\nCODE=ok\nACTION=keep_theirs\nREBOOT_REQUIRED={}\n",
            reboot
        ),
    )
}

pub fn dispatch_webui(env: &SysEnv, args: &[String]) -> (i32, String) {
    let sub = args.first().map(|s| s.as_str()).unwrap_or("");
    let rest = if args.len() > 1 { &args[1..] } else { &[] };
    match sub {
        "status" => (0, cmd_status(env)),
        "nodes" => (0, cmd_nodes(env)),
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
        _ => (1, err_out("unknown_cmd", Some(sub))),
    }
}
