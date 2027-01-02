// SPDX-License-Identifier: GPL-2.0-only
// WebUI 只读状态与探测命令：status / nodes / diag / snapshot / probe / display_oc_probe。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::{load_config_and_policy, Config};
use crate::control::{
    classify_pd_boost_state, effective_temp_bounds_with_svooc, parse_pps_unlock_stat,
    parse_svooc_stat, parse_warm_stat, pps_55w_unlock_active, PdBoostClassifyInput,
    SHELL_HOT_TRIGGER_01C, SHELL_MAX_SAFE_DELTA_01C,
};
use crate::device::PlatformCaps;
use crate::power::{cap_for_proto, ProtoCapReq};
use crate::sys::{
    cvchg_loaded, find_cmd, find_module_pids_fast, find_shell_tzs, format_compact_ts,
    is_mmi_bind_mounted, parse_i64_strict, parse_kernel_bool, parse_u64_strict, plc_bypass_status,
    plc_force_buck_active, read_battery_log, read_full, read_num_val, read_real_fcc, read_trimmed,
    shell_temp_inject_active, SysEnv, VotableStatusLine, MODULE_VERSION, VOT_NODES,
};
use crate::units::{CellMa, CellMv};

use super::csv::{emit_csv_diag_body, list_csv_files_sorted, read_csv_text};
use super::{err_out, getprop_value, ht_hold_status, read_log_phase_flags, tail_lines, uname_r};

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


/// `RUN_MODE` 严格优先级状态机：
/// `disabled`（充电接管总开关关闭）→ `failsafe`（含 `failsafe_latched`）→ `watchdog`
/// → `user_fallback`（KO 未加载 / 阶梯钩子未就绪）→ `ko_ready`。
pub fn decide_run_mode(
    charge_enable: u8,
    ctl_phase: &str,
    watchdog_active: u8,
    watchdog_remain_sec: u64,
    hook_ld: u8,
    ko_fb: u8,
) -> (&'static str, String) {
    if charge_enable == 0 {
        (
            "disabled",
            "充电接管总开关已关闭（仅运行独立功能）".to_string(),
        )
    } else if ctl_phase == "failsafe" {
        (
            "failsafe",
            "FAILSAFE 过压锁存：已请求停充（CHG_DISABLE=1），待电压回落或重新插拔".to_string(),
        )
    } else if ctl_phase == "failsafe_latched" {
        (
            "failsafe",
            "FAILSAFE 过压熔断：已释放停充并交还原厂接管，本次插电不再重接管".to_string(),
        )
    } else if watchdog_active == 1 {
        let suffix = if watchdog_remain_sec > 0 {
            format!("（剩余 {}s）", watchdog_remain_sec)
        } else {
            String::new()
        };
        (
            "watchdog",
            format!(
                "内核钩子连续异常触发看门狗熔断，冷却期内已交还原厂充电，冷却结束后降级用户态恢复{}",
                suffix
            ),
        )
    } else if hook_ld == 0 {
        (
            "user_fallback",
            "KO 未加载，当前运行在用户态基础降级模式".to_string(),
        )
    } else if ko_fb == 1 {
        (
            "user_fallback",
            "KO 阶梯钩子未就绪，当前运行在保守安全降级模式".to_string(),
        )
    } else {
        ("ko_ready", "内核钩子与主控协同就绪".to_string())
    }
}

/// 把 `.state` 里控制器写出的 `PD_WIRED_BOOST_STATE` 枚举字符串映射为 `&'static str`；
/// 未知/空值返回 `None`，由调用方回退到现场推导。
fn pd_state_static(s: &str) -> Option<&'static str> {
    match s {
        "off" => Some("off"),
        "active" => Some("active"),
        "standby" => Some("standby"),
        "low_vbus" => Some("low_vbus"),
        "high_temp" => Some("high_temp"),
        "bypass" => Some("bypass"),
        "failsafe" => Some("failsafe"),
        "node_unavail" => Some("node_unavail"),
        "oem_unverified" => Some("oem_unverified"),
        _ => None,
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
        mut online,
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

    // 39 列 battery_log 缺 BATT_FCC 时回退：battery_fcc -> charge_full(µAh 转 mAh) -> 0
    let batt_fcc = if batt_fcc > 0 {
        batt_fcc
    } else {
        read_trimmed(&env.batt_dir.join("battery_fcc"))
            .and_then(|s| parse_i64_strict(&s))
            .filter(|&v| v > 0)
            .or_else(|| {
                read_trimmed(&env.ps_batt_dir.join("charge_full"))
                    .and_then(|s| parse_i64_strict(&s))
                    .map(|raw| if raw > 20_000 { raw / 1000 } else { raw })
                    .filter(|&v| (500..=20_000).contains(&v))
            })
            .unwrap_or(0)
    };
    let (batt_real_fcc, batt_real_fcc_src) =
        read_real_fcc(env, (batt_fcc > 0).then_some(batt_fcc));
    let batt_fcc = if batt_fcc > 0 {
        batt_fcc
    } else {
        batt_real_fcc.filter(|&v| v > 0).unwrap_or(0)
    };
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
    // V3.3.0 4B：固定档 PD 提速运行态（来自 `.state`）
    let mut st_pd_active = false;
    let mut st_pd_state = String::new();
    let mut st_pd_eff_icl: i64 = 0;
    let mut st_pd_eff_fcc: i64 = 0;
    let mut st_tfg_fresh: Option<bool> = None;
    let mut st_tfg_derating: Option<bool> = None;
    let mut st_session_id = String::new();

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
                        "PD_WIRED_BOOST_ACTIVE" => st_pd_active = v == "1",
                        "PD_WIRED_BOOST_STATE" => st_pd_state = v.to_string(),
                        "PD_WIRED_EFF_ICL_MA" => {
                            if let Some(n) = parse_u64_strict(v) {
                                st_pd_eff_icl = n as i64;
                            }
                        }
                        "PD_WIRED_EFF_FCC_MA" => {
                            if let Some(n) = parse_u64_strict(v) {
                                st_pd_eff_fcc = n as i64;
                            }
                        }
                        "TFG_FRESH" => st_tfg_fresh = Some(v == "1"),
                        "TFG_DERATING" => st_tfg_derating = Some(v == "1"),
                        "SESSION_ID" if parse_u64_strict(v).is_some_and(|n| n > 0) => {
                            st_session_id = v.to_string();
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
    // V3.6.0 UX-V360-03：欧加内核在写 mmi_charging_enable=0 / CHG_DISABLE=1 或激活系统 PLC 旁路时，
    // 会将 battery_log.wired_online 置 0 而物理 usb/online 仍保持 1；保持 WIRED_ONLINE=1 以防 WebUI 误落「等待插电」或伴侣 APK 误发拔线小结。
    let mmi_paused_zero = read_trimmed(&env.mmi_file).as_deref() == Some("0");
    if online == 0
        && read_trimmed(&env.usb_online_file).as_deref() == Some("1")
        && (plc_active
            || mmi_paused_zero
            || (st_loaded
                && matches!(
                    st_phase.as_str(),
                    "charge_limit" | "app_bypass" | "bypass" | "failsafe"
                )))
    {
        online = 1;
    }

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
                "pd_boost" => "pd_boost".into(),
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

    let sh_inj_tz_count = find_shell_tzs(env).len().min(3);
    let sh_inj_ok = u8::from(sh_inj_tz_count > 0 || caps.has_shell_back_tz);
    let sh_inj_act = u8::from(shell_temp_inject_active(env));
    let sh_gate_temp = if svooc_active_policy {
        crate::control::SHELL_GATE_SVOOC_ON_01C
    } else {
        crate::control::SHELL_GATE_ON_01C
    };
    let is_hot_dcp_preneg = online == 1
        && matches!(chgtype, 2 | 4)
        && (batt_temp >= 410 || shell_temp >= SHELL_HOT_TRIGGER_01C)
        && vbus_mv < 6000
        && ui_soc < 100
        && (cfg.ufcs_enable == 1 || cfg.pps_enable == 1 || cfg.vooc_enable == 1);
    let sh_ext_low_yield = sh_inj_ok == 1
        && cfg.shell_temp_inject == 1
        && sh_inj_act == 0
        && online == 1
        && (proto_managed || is_hot_dcp_preneg)
        && batt_temp >= sh_gate_temp
        && shell_temp > 0
        && shell_temp <= cfg.shell_temp_inject_val
        && batt_temp.saturating_sub(shell_temp) < SHELL_MAX_SAFE_DELTA_01C;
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
    } else if sh_ext_low_yield {
        "ext_low_yield"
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
    // V3.6.0 MHT-P1-04（BC02）：仅在控制器存活且充电接管启用时采信 `.state` 中的 LIMIT_*，
    // 彻底杜绝控制器死后残留 `.state` 或 CHARGE_ENABLE=0 时把死会话限流/熔断归因长期泄漏给前端。
    if pids.ctl_pid != 0 && cfg.charge_enable == 1 {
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
    // V3.3.0 4F（B12）：充电接管总开关关闭时不虚算激活态 PPS 上限。
    if cfg.charge_enable == 0 {
        x_pps_cap_eff = 0;
    }

    // V3.3.0 4B：固定档 PD 提速 7 键中的运行态 4 键（3 个 CFG_* 由 emit_cfg_kv 透出）。
    // 控制器在线时优先采用 `.state` 透传的枚举（零额外判定）；停守护 / 旧 `.state` 缺键时
    // 按配置 + 节点能力 + 协议 + 电压 + 温控/旁路给出准确枚举。
    let pd_classified = classify_pd_boost_state(&PdBoostClassifyInput {
        charge_enable: cfg.charge_enable,
        pd_enable: cfg.pd_wired_boost_enable,
        nodes_ok: caps.has_wired_icl && caps.has_wired_fcc,
        // 现场单次只读无法核实原厂选票；`.state` 路径由控制器透传真实判定。
        oem_unverified: false,
        online: online == 1,
        charge_type: chgtype,
        vbus_mv,
        failsafe: matches!(st_phase.as_str(), "failsafe" | "failsafe_latched"),
        high_temp: ht_hold || (batt_temp > 0 && batt_temp >= policy_engage_max.0),
        bypass: plc_active
            || matches!(st_phase.as_str(), "bypass" | "charge_limit" | "app_bypass"),
        in_boost: st_loaded && st_phase == "pd_boost",
        write_fail: false,
    });
    let pd_state = if cfg.charge_enable != 1 || cfg.pd_wired_boost_enable != 1 {
        "off"
    } else if st_loaded {
        pd_state_static(&st_pd_state).unwrap_or(pd_classified)
    } else {
        pd_classified
    };
    let pd_active = u8::from(pd_state == "active" && st_pd_active);
    let (pd_eff_icl, pd_eff_fcc) = if pd_active == 1 {
        (
            if st_pd_eff_icl > 0 { st_pd_eff_icl } else { cfg.pd_wired_icl_ma },
            if st_pd_eff_fcc > 0 { st_pd_eff_fcc } else { cfg.pd_wired_fcc_ma },
        )
    } else {
        (0, 0)
    };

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
    // V3.6.0 第 6 板块减负：优先 O(1) 校验 `.touch_loop.pid`，未命中再单点校验 `.touch_state` 的 pid
    // 是否仍存活且为本模块 `touch` 角色；死 PID 一律归 0，彻底消除 2.5s status 热轮询全盘扫 `/proc`。
    let mod_dir_str = env.mod_dir.to_string_lossy();
    let my_pid = std::process::id();
    let fast_touch_pid =
        crate::sys::check_pid_file_role(&env.touch_loop_pid_file(), &mod_dir_str, "touch", my_pid);
    if fast_touch_pid != 0 {
        touch_pid = fast_touch_pid as i64;
    } else if touch_pid > 0 {
        let cand = touch_pid as u32;
        let still_touch = cand != my_pid
            && crate::sys::pid_alive(cand)
            && crate::sys::read_proc_argv(cand)
                .is_some_and(|a| crate::sys::classify_module_argv(&mod_dir_str, &a) == Some("touch"));
        if !still_touch {
            touch_pid = 0;
        }
    } else {
        touch_pid = 0;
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
    // V3.3.0 4F（纠偏 2 / A06）：必须同时核对真实 swap 挂载态（dry_run 除外）。
    let zram_active = crate::zram::compute_zram_active(
        zram_bytes,
        env.dry_run || crate::zram::swap_active(),
    );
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
    let live_lb_pid = crate::sys::check_pid_file_role(
        &env.log_dir.join(".low_batt.pid"),
        &mod_dir_str,
        "low-batt",
        my_pid,
    );
    let low_batt_pid = if live_lb_pid != 0 {
        live_lb_pid.to_string()
    } else {
        String::new()
    };
    let all_csv = list_csv_files_sorted(&env.log_dir, false);
    let csv_sessions = all_csv.len();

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
        // V3.4.0 5C.5：.kmi_gate 尚未落盘时走纯只读 detect_kmi_status 实时现算兜底，避免误报 unknown。
        let osrel = read_trimmed(&env.osrelease_file).unwrap_or_default();
        let proc_ver = read_full(&env.proc_version_file).unwrap_or_default();
        kmi_status = crate::sys::detect_kmi_status(&osrel, &proc_ver).to_string();
    }
    if hook_fail_reason.is_empty() {
        hook_fail_reason = "none".into();
    }

    let mut watchdog_active = 0u8;
    let mut watchdog_remain_sec: u64 = 0;
    if let Some(wd) = read_full(&env.log_dir.join(".watchdog")) {
        let mut tripped_at: i64 = 0;
        let mut cooldown: i64 = 0;
        let mut until_mono: i64 = 0;
        for line in wd.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "tripped_at" => tripped_at = v.trim().parse().unwrap_or(0),
                    "cooldown" => cooldown = v.trim().parse().unwrap_or(0),
                    "until_mono" => until_mono = v.trim().parse().unwrap_or(0),
                    _ => {}
                }
            }
        }
        let now_s = (crate::sys::now_ms() / 1000) as i64;
        let until = if until_mono > 0 {
            until_mono
        } else {
            tripped_at.saturating_add(cooldown)
        };
        if until > now_s && (until_mono > 0 || (tripped_at > 0 && cooldown > 0)) {
            watchdog_active = 1;
            watchdog_remain_sec = (until - now_s) as u64;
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
        watchdog_remain_sec,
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
    // V3.3.0 4G（B01）：优先回读内核实际解容节点生效值，读不到再回退配置，并标注来源。
    let read_eff_uv_mv = |node: &str| -> Option<i64> {
        read_full(&env.vot_dir.join(node).join("status"))
            .and_then(|s| crate::batt_health::parse_votable_effective_mv(&s))
            .map(|v| v as i64)
    };
    let (eff_shutdown_mv, eff_shutdown_src) = match read_eff_uv_mv("GAUGE_SHUTDOWN_VOLTAGE") {
        Some(v) => (v, "votable"),
        None => (cfg.gauge_shutdown_voltage, "config_fallback"),
    };
    let (eff_term_mv, eff_term_src) = match read_eff_uv_mv("GAUGE_TERM_VOLTAGE") {
        Some(v) => (v, "votable"),
        None => (cfg.gauge_term_voltage, "config_fallback"),
    };
    out.push_str(&format!("EFF_SHUTDOWN_VOLTAGE={}\n", eff_shutdown_mv));
    out.push_str(&format!("EFF_GAUGE_TERM_VOLTAGE={}\n", eff_term_mv));
    out.push_str(&format!("EFF_SHUTDOWN_VOLTAGE_SRC={}\n", eff_shutdown_src));
    out.push_str(&format!("EFF_GAUGE_TERM_VOLTAGE_SRC={}\n", eff_term_src));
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
    // V3.3.0 4F（B11）：区分 FailsafeLatch（CHG_DISABLE=1 停充中）与 FailsafeBreaker（已交还原厂）。
    let failsafe_mode = if ctl_phase == "failsafe_latched"
        || (st_loaded && st_phase == "failsafe_latched")
    {
        "breaker"
    } else if ctl_phase == "failsafe" || (st_loaded && st_phase == "failsafe") {
        "latch"
    } else {
        "none"
    };
    out.push_str(&format!("FAILSAFE_MODE={}\n", failsafe_mode));
    // V3.3.0 4F（B12）：实读 `/sys/module/cvchg/parameters/ko_abi`（未加载输出空）。
    out.push_str(&format!(
        "KO_ABI={}\n",
        crate::sys::loaded_ko_abi(env)
            .map(|v| v.to_string())
            .unwrap_or_default()
    ));
    out.push_str(&format!("KO_TARGET_ABI={}\n", crate::sys::EXPECTED_KO_ABI));
    out.push_str(&format!("WATCHDOG_ACTIVE={}\n", watchdog_active));
    out.push_str(&format!(
        "WATCHDOG_COOLDOWN_REMAIN_SEC={}\n",
        watchdog_remain_sec
    ));
    out.push_str(&format!("PROT_FAILSAFE_COUNT={}\n", prot_failsafe));
    out.push_str(&format!("PROT_DROP_COUNT={}\n", prot_drop));
    out.push_str(&format!("PROT_LAST_EVENT={}\n", prot_last));
    out.push_str(&format!("LIMIT_CODE={}\n", x_limit_code));
    out.push_str(&format!("LIMIT_LEVEL={}\n", x_limit_level));
    out.push_str(&format!("LIMIT_TEXT={}\n", x_limit_text));
    out.push_str(&format!("LIMIT_VOTER={}\n", x_limit_voter));
    out.push_str(&format!("LIMIT_VAL_MA={}\n", x_limit_val));
    out.push_str(&format!("PD_WIRED_BOOST_ACTIVE={}\n", pd_active));
    out.push_str(&format!("PD_WIRED_BOOST_STATE={}\n", pd_state));
    out.push_str(&format!("PD_WIRED_EFF_ICL_MA={}\n", pd_eff_icl));
    out.push_str(&format!("PD_WIRED_EFF_FCC_MA={}\n", pd_eff_fcc));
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
        "TOUCH_RESTORE_FAILED={}\n",
        u8::from(touch_note == "restore_failed")
    ));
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
    out.push_str(&format!(
        "ZRAM_SIZE_OUT_OF_RANGE_MB={}\n",
        cfg.zram_size_out_of_range_mb
    ));
    let lz4kds = crate::zram::detect_lz4kds(env);
    out.push_str(&format!(
        "ZRAM_LZ4KDS_DETECTED={}\n",
        u8::from(lz4kds.detected)
    ));
    out.push_str(&format!(
        "ZRAM_LZ4KDS_CONFLICT={}\n",
        u8::from(crate::zram::lz4kds_conflict(&lz4kds, cfg.zram_enable))
    ));
    // V3.3.0 4F（B06）：区分外部模块冲突与内置 preinit 自身托管。
    out.push_str(&format!(
        "ZRAM_LZ4KDS_CONFLICT_KIND={}\n",
        crate::zram::lz4kds_conflict_kind(&lz4kds, cfg.zram_enable)
    ));
    out.push_str(&format!(
        "ZRAM_LZ4KDS_DEFER_SOURCE={}\n",
        crate::zram::lz4kds_defer_source(&lz4kds)
    ));
    out.push_str(&format!(
        "ZRAM_LZ4KDS_BUILTIN_OWNED={}\n",
        u8::from(lz4kds.builtin_preinit_enabled && !lz4kds.module_active)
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
    // V3.3.0 4G（B12）：控制器活跃时按 `.state` 严格输出 0|1；未运行控制器时新鲜度输出空（单次只读无法测年龄）。
    out.push_str(&format!(
        "TFG_FRESH={}\n",
        match st_tfg_fresh {
            Some(b) => u8::from(b).to_string(),
            None => String::new(),
        }
    ));
    out.push_str(&format!(
        "TFG_DERATING={}\n",
        u8::from(st_tfg_derating.unwrap_or(false))
    ));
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
    let uv_guard = crate::uv_unlock::uv_guard_reason(env).unwrap_or_default();
    out.push_str(&format!(
        "UV_LOW_VBAT_GUARD={}\n",
        u8::from(!uv_guard.is_empty())
    ));
    out.push_str(&format!("UV_GUARD_REASON={}\n", uv_guard));
    out.push_str(&format!(
        "ADV_SIG={}\n",
        crate::adv_info::session_adv_sig(env)
    ));
    let night_live = crate::night_mode::evaluate_night_mode(&cfg, crate::sys::local_hhmm_if_locked());
    let night_active = st_night_active.unwrap_or(night_live.active);
    let eff_charge_limit = crate::charge_limit::resolve_effective_charge_limit(&cfg, night_active);
    let (eff_charge_limit_soc, eff_charge_limit_source) = eff_charge_limit.unwrap_or((0, "none"));
    let mmi_bind_mounted = is_mmi_bind_mounted(env);
    let mmi_supported = env.mmi_file.exists() && !mmi_bind_mounted;

    let temp_full_active = crate::charge_limit::temp_full_active(env);
    let charge_limit_active = ctl_phase == "charge_limit";
    let charge_limit_mode = if eff_charge_limit.is_none() {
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
        mmi_supported,
        was_low_soc: st_app_charge_profile == "bypass_low_soc",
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
    // ---- V3.3.0 阶段 4A：冰川硅碳电池真健康度（16 键增量，全只读） ----
    let active_csv = super::csv::resolve_active_csv_name(env);
    let csv_candidates: Vec<crate::batt_health::CsvCandidate<'_>> = all_csv
        .iter()
        .filter(|f| f.0 != active_csv)
        .map(|f| crate::batt_health::CsvCandidate {
            name: f.0.as_str(),
            path: f.1.as_path(),
            size: f.2,
            mtime: f.3,
        })
        .collect();
    out.push_str(&crate::batt_health::status_kv(
        env,
        &cfg,
        policy.cell_series,
        &csv_candidates,
        super::csv::read_csv_text,
    ));
    // ---- V3.4.0（任务书 7.1）：状态契约元数据 + requested/applied/observed 三态摘要 ----
    // 只追加，不改动任何既有键与单位。
    out.push_str("STATUS_SCHEMA_VER=2\n");
    out.push_str(&format!("MODULE_ID={}\n", crate::sys::MODULE_ID));
    // V3.4.0 Wave 2：机型分层标识（旗舰深度定制 vs 欧加通用适配）
    out.push_str(&format!(
        "DEVICE_TIER={}\n",
        if crate::device::is_pkr110_model(&policy.model) {
            "flagship_pkr110"
        } else {
            "oplus_universal"
        }
    ));
    out.push_str(&format!(
        "SAMPLE_EPOCH_MS={}\n",
        crate::sys::unix_epoch_ms()
    ));
    out.push_str(&format!("SAMPLE_FRESH={}\n", batt_log_ok));
    out.push_str(&format!("REQ_CHARGE_ENABLE={}\n", cfg.charge_enable));
    out.push_str(&format!(
        "REQ_MEDIA_VOL_STEPS={}\n",
        cfg.media_volume_steps
    ));
    out.push_str(&format!(
        "REQ_SHUTDOWN_MV={}\n",
        cfg.gauge_shutdown_voltage
    ));
    out.push_str(&format!("REQ_ZRAM_ENABLE={}\n", cfg.zram_enable));
    out.push_str(&format!("REQ_ZRAM_SIZE_MB={}\n", cfg.zram_size_mb));
    out.push_str(&format!("REQ_ZRAM_ALGO={}\n", cfg.zram_algo));
    out.push_str(&format!(
        "APP_CHARGE_ENABLE={}\n",
        cfg.app_charge_enable
    ));
    out.push_str(&format!(
        "OBS_CHARGE_CONTROLLING={}\n",
        u8::from(pids.ctl_pid != 0)
    ));
    out.push_str(&format!("OBS_MEDIA_VOL_STEPS={}\n", media_active));
    out.push_str(&format!("OBS_SHUTDOWN_MV={}\n", eff_shutdown_mv));
    out.push_str(&format!("OBS_ZRAM_ACTIVE={}\n", zram_active));
    out.push_str(&format!("OBS_ZRAM_ALGO={}\n", zram_algo_active));
    // ---- V3.6.0 F08：本次充电临时策略集中管理 3 键（追加在尾部，零破坏既有快照） ----
    let charge_session_id = if online == 1 {
        if !st_session_id.is_empty() {
            st_session_id
        } else {
            resolve_charge_session_id(env, true, pids.ctl_pid)
        }
    } else {
        String::new()
    };
    let preset_cur = crate::proto_preset::proto_preset_read(env);
    let charge_limit_hold = charge_limit_active
        || (pids.ctl_pid == 0
            && online == 1
            && cfg.charge_enable == 1
            && crate::charge_limit::evaluate_charge_limit(crate::charge_limit::ChargeLimitInput {
                enable: eff_charge_limit.is_some(),
                limit_soc: eff_charge_limit_soc,
                hyst: cfg.charge_limit_hyst,
                mode: crate::charge_limit::ChargeLimitMode::from_conf(&cfg.charge_limit_mode),
                ui_soc,
                was_active: false,
                temp_full_once: temp_full_active,
                plc_on: plc_active,
                mmi_supported,
            })
            .is_hold());
    let night_hold_active = charge_limit_hold && eff_charge_limit_source == "night_hold";
    let app_charge_bypass = ctl_phase == "app_bypass"
        || (online == 1 && cfg.charge_enable == 1 && app_active && app_profile == "bypass");
    let temp_items = collect_temp_session_items(
        temp_full_active,
        preset_cur,
        charge_limit_hold,
        eff_charge_limit_source,
        app_charge_bypass,
    );
    out.push_str(&format!("CHARGE_SESSION_ID={}\n", charge_session_id));
    out.push_str(&format!(
        "TEMP_SESSION_ACTIVE={}\n",
        u8::from(!temp_items.is_empty())
    ));
    out.push_str(&format!("TEMP_SESSION_ITEMS={}\n", temp_items.join(",")));
    // ---- V3.6.0 Wave 3：夜间暂缓停充、外部只读挂载感知与三路壳温计数（严格追加在尾部） ----
    out.push_str(&format!(
        "NIGHT_HOLD_ACTIVE={}\n",
        u8::from(night_hold_active)
    ));
    out.push_str(&format!("EFF_CHARGE_LIMIT_SOC={}\n", eff_charge_limit_soc));
    out.push_str(&format!(
        "EFF_CHARGE_LIMIT_SOURCE={}\n",
        eff_charge_limit_source
    ));
    out.push_str(&format!(
        "MMI_BIND_MOUNTED={}\n",
        u8::from(mmi_bind_mounted)
    ));
    out.push_str(&format!("SHELL_INJECT_TZ_COUNT={}\n", sh_inj_tz_count));
    out
}

/// V3.6.0 F08：统一解析有线会话单调 ID（未插线恒为空；在线时优先读活跃 `.state` 的 `SESSION_ID=`，
/// 缺失时若控制器存活回退当前活动 CSV 时间戳）。
pub(super) fn resolve_charge_session_id(env: &SysEnv, online: bool, ctl_pid: u32) -> String {
    if !online {
        return String::new();
    }
    if ctl_pid != 0 {
        if let Some(st) = read_full(&env.state_file()) {
            for line in st.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    let v = v.trim();
                    if k.trim() == "SESSION_ID" && parse_u64_strict(v).is_some_and(|n| n > 0) {
                        return v.to_string();
                    }
                }
            }
        }
        let active_csv = super::csv::resolve_active_csv_name(env);
        if let Some(stem) = active_csv
            .strip_prefix("cvchg-run-")
            .or_else(|| active_csv.strip_prefix("menghua_tempo-run-"))
            .or_else(|| active_csv.strip_prefix("menghua_ace5pro-run-"))
            .and_then(|s| s.strip_suffix(".csv.gz").or_else(|| s.strip_suffix(".csv")))
        {
            if parse_u64_strict(stem).is_some_and(|n| n > 0) {
                return stem.to_string();
            }
        }
    }
    String::new()
}

/// V3.6.0 F08：按固定枚举顺序汇总当前生效的临时/会话策略项。
pub(super) fn collect_temp_session_items(
    temp_full: bool,
    preset: crate::proto_preset::ProtoPreset,
    charge_limit_hold: bool,
    eff_charge_limit_source: &str,
    app_charge_bypass: bool,
) -> Vec<String> {
    let mut items = Vec::new();
    if temp_full {
        items.push("temp_full".to_string());
    }
    if preset != crate::proto_preset::ProtoPreset::Auto {
        items.push(format!("proto_{}", preset.as_str()));
    }
    if charge_limit_hold {
        if eff_charge_limit_source == "night_hold" {
            items.push("night_hold".to_string());
        } else {
            items.push("charge_limit_hold".to_string());
        }
    }
    if app_charge_bypass {
        items.push("app_charge_bypass".to_string());
    }
    items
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
    // 只读补充原厂协议禁入票面（存在即追加，绝不改动 VOT_NODES 清理集合）
    for extra in ["VOOC_NOT_ALLOW", "PPS_NOT_ALLOW", "UFCS_NOT_ALLOW"] {
        if env.vot_dir.join(extra).is_dir() && !nodes.contains(&extra) {
            nodes.push(extra);
        }
    }
    // V3.3.0 4F：只读追加存在的 WIRED_ICL / WIRED_FCC（固定档 PD 提速节点，存在即输出）。
    for extra in ["WIRED_ICL", "WIRED_FCC"] {
        if env.vot_dir.join(extra).is_dir() && !nodes.contains(&extra) {
            nodes.push(extra);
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


pub fn cmd_nodes(env: &SysEnv) -> String {
    format!("RESULT=ok\n{}", emit_nodes_body(env))
}

pub fn cmd_diag(env: &SysEnv) -> String {
    format!(
        "RESULT=ok\n{}{}---BEGIN---\n{}",
        emit_nodes_body(env),
        emit_csv_diag_body(env),
        tail_lines(&env.log_file(), 120)
    )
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

fn probe_apk() -> (u8, String, String, String) {
    let Ok(out) = Command::new(find_cmd("pm"))
        .args(["list", "packages"])
        .output()
    else {
        return (0, String::new(), String::new(), String::new());
    };
    let stdout = String::from_utf8_lossy(&out.stdout);
    let pkg = if stdout.lines().any(|l| l.trim() == "package:com.menghua.tempo") {
        "com.menghua.tempo"
    } else if stdout
        .lines()
        .any(|l| l.trim() == "package:com.menghua.ace5pro")
    {
        "com.menghua.ace5pro"
    } else {
        return (0, String::new(), String::new(), String::new());
    };
    let ver = Command::new(find_cmd("dumpsys"))
        .args(["package", pkg])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    (
        1,
        dumpsys_field(&ver, "versionCode="),
        dumpsys_field(&ver, "versionName="),
        pkg.to_string(),
    )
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
                let d_new = PathBuf::from("/sdcard/Download/梦华萤律");
                if d_new.is_dir() {
                    return d_new;
                }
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
        (env.conf_read_path(), "menghua_tempo.conf"),
    ] {
        if src.is_file() {
            if let Some(txt) = read_full(&src) {
                let _ = fs::write(tmp.join(dst), crate::bundle::redact_text(&txt));
            }
        }
    }
    let name = format!("menghua_tempo-snapshot-{}.tar.gz", format_compact_ts());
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
    // V3.4.0 Wave 2：多 KMI 矩阵——按当前 KMI 是否内置 `bin/ko/<kmi>.ko` 判定。
    let kmi_ok = u8::from(
        !kmi.is_empty()
            && env
                .mod_dir
                .join("bin/ko")
                .join(format!("{}.ko", kmi))
                .is_file(),
    );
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
    let (apk_installed, apk_ver, apk_name, apk_pkg) = probe_apk();
    let bundled = u8::from(
        env.mod_dir.join("apk/menghua_tempo.apk").is_file()
            || env.mod_dir.join("apk/menghua_ace5pro_toolbox.apk").is_file(),
    );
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
    out.push_str(&format!("PROBE_APK_PKG={}\n", apk_pkg));
    out.push_str(&format!("PROBE_BUNDLED_APK={}\n", bundled));
    out.push_str(&format!("PROBE_BUNDLED_VER={}\n", bundled_ver));
    out.push_str(&format!("PROBE_FIRST_RUN_DONE={}\n", first));
    (0, out)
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

// ───────────────────── V3.3.0 阶段 4C：实时 Votable 选票透视 ─────────────────────

/// CONTRACT §2.1 白名单（20 个只读透视节点，含 3 个原厂协议禁入票面节点）。
pub(crate) const VOTER_NODE_WHITELIST: [&str; 20] = [
    "UFCS_CURR",
    "PPS_CURR",
    "VOOC_CURR",
    "WIRED_FCC",
    "WIRED_ICL",
    "FV_MAX",
    "CHG_DISABLE",
    "UFCS_DISABLE",
    "PPS_DISABLE",
    "VOOC_DISABLE",
    "VOOC_NOT_ALLOW",
    "PPS_NOT_ALLOW",
    "UFCS_NOT_ALLOW",
    "GAUGE_SHUTDOWN_VOLTAGE",
    "GAUGE_TERM_VOLTAGE",
    "TARGET_SHUTDOWN_VOLTAGE",
    "TARGET_TERM_VOLTAGE",
    "COOL_DOWN",
    "PD_CURR",
    "USB_ICL",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NodeVoter {
    pub client: String,
    pub enabled: bool,
    pub val: i64,
}

/// 同目录可选辅助文件内容（`effective_result` / `effective_client` / `force_active` / `force_val`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct VoterAux {
    pub effective_result: String,
    pub effective_client: String,
    pub force_active: String,
    pub force_val: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NodeVoters {
    pub node: String,
    pub vote_type: &'static str,
    pub effective_val: String,
    pub effective_client: String,
    pub force_active: bool,
    pub force_val: String,
    pub voters: Vec<NodeVoter>,
    /// V3.3.0 4F（U07）：`en=1` 活跃选票数。
    pub active_voter_count: usize,
    /// V3.3.0 4F（U07）：多条启用选票并列达到有效极值。
    pub effective_tied: bool,
}

/// `<NODE>` 必须同时满足 `^[A-Z0-9_]{2,48}$` 且在白名单内。
pub(crate) fn voter_node_allowed(node: &str) -> bool {
    (2..=48).contains(&node.len())
        && node
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        && VOTER_NODE_WHITELIST.contains(&node)
}

fn sanitize_voter_client(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .map(|c| if c == '=' { '_' } else { c })
        .take(64)
        .collect::<String>()
        .trim()
        .to_string()
}

struct VoterSummary {
    head: String,
    typ: Option<&'static str>,
    val: Option<String>,
}

fn parse_voter_summary(line: &str) -> Option<VoterSummary> {
    let idx = line.rfind("effective=")?;
    let rest = &line[idx + "effective=".len()..];
    let mut toks = rest.split_whitespace();
    let head = toks.next()?.trim_end_matches(',').trim().to_string();
    if head.is_empty() {
        return None;
    }
    let mut typ = None;
    let mut val = None;
    for tok in toks {
        let t = tok.trim_end_matches(',');
        if let Some(x) = t.strip_prefix("type=") {
            typ = Some(match x.to_ascii_uppercase().as_str() {
                "MIN" => "Min",
                "MAX" => "Max",
                "BOOL" | "SET_ANY" => "Bool",
                _ => "Unknown",
            });
        } else if let Some(x) = t.strip_prefix("v=") {
            let v = x.trim();
            if !v.is_empty() {
                val = Some(v.to_string());
            }
        }
    }
    Some(VoterSummary { head, typ, val })
}

fn derive_winner(voters: &[NodeVoter], vote_type: &str, effective_val: &str) -> Option<String> {
    let target = parse_i64_strict(effective_val)?;
    let enabled: Vec<&NodeVoter> = voters.iter().filter(|v| v.enabled).collect();
    if enabled.is_empty() {
        return None;
    }
    let best = match vote_type {
        "Min" => enabled.iter().map(|v| v.val).min()?,
        "Max" | "Bool" => enabled.iter().map(|v| v.val).max()?,
        _ => return None,
    };
    if best != target {
        return None;
    }
    let mut hits = enabled.iter().filter(|v| v.val == best);
    let first = hits.next()?;
    if hits.next().is_some() {
        return None;
    }
    Some(first.client.clone())
}

/// V3.3.0 4F（U07）：活跃票数与“并列胜出”判定。
fn active_and_tied(voters: &[NodeVoter], vote_type: &str, effective_val: &str) -> (usize, bool) {
    let active: Vec<&NodeVoter> = voters.iter().filter(|v| v.enabled).collect();
    let count = active.len();
    let Some(target) = parse_i64_strict(effective_val) else {
        return (count, false);
    };
    let best = match vote_type {
        "Min" => active.iter().map(|v| v.val).min(),
        "Max" | "Bool" => active.iter().map(|v| v.val).max(),
        _ => None,
    };
    let tied = best.is_some_and(|b| {
        b == target && active.iter().filter(|v| v.val == b).count() >= 2
    });
    (count, tied)
}

/// 纯解析：`status` 全文 + 辅助文件 → 选票透视结果（上限 64 条，索引连续）。
pub(crate) fn parse_node_voters(node: &str, status: &str, aux: &VoterAux) -> NodeVoters {
    let mut voters: Vec<NodeVoter> = Vec::new();
    let mut summary: Option<VoterSummary> = None;
    for line in status.lines() {
        match crate::sys::parse_votable_status_line(line) {
            VotableStatusLine::Vote {
                client,
                enabled,
                val,
            } => {
                if voters.len() < 64 {
                    let c = sanitize_voter_client(client);
                    if !c.is_empty() {
                        voters.push(NodeVoter {
                            client: c,
                            enabled,
                            val,
                        });
                    }
                }
            }
            VotableStatusLine::Summary => {
                if let Some(s) = parse_voter_summary(line) {
                    summary = Some(s);
                }
            }
            VotableStatusLine::Empty | VotableStatusLine::Malformed => {}
        }
    }

    let head = summary.as_ref().map(|s| s.head.clone()).unwrap_or_default();
    let sval = summary.as_ref().and_then(|s| s.val.clone());
    let vote_type = summary.as_ref().and_then(|s| s.typ).unwrap_or("Unknown");
    let head_numeric = parse_i64_strict(&head).is_some();

    let effective_val = sval
        .clone()
        .filter(|v| parse_i64_strict(v).is_some())
        .or_else(|| if head_numeric { Some(head.clone()) } else { None })
        .or_else(|| {
            let v = aux.effective_result.trim();
            if parse_i64_strict(v).is_some() {
                Some(v.to_string())
            } else {
                None
            }
        })
        .unwrap_or_else(|| "NA".to_string());

    let mut effective_client = if !head_numeric && !head.is_empty() {
        sanitize_voter_client(&head)
    } else {
        String::new()
    };
    if effective_client.is_empty() {
        let c = sanitize_voter_client(&aux.effective_client);
        if !c.is_empty() && c != "NONE" && c != "NA" {
            effective_client = c;
        }
    }
    if effective_client.is_empty() {
        effective_client =
            derive_winner(&voters, vote_type, &effective_val).unwrap_or_default();
    }

    let force_active =
        aux.force_active.trim() == "1" || effective_client == "DEBUG_FORCE_CLIENT";
    let force_val = {
        let fv = aux.force_val.trim();
        if parse_i64_strict(fv).is_some() {
            fv.to_string()
        } else if force_active {
            sval.filter(|v| parse_i64_strict(v).is_some())
                .unwrap_or_else(|| "0".to_string())
        } else {
            "0".to_string()
        }
    };
    if force_active && effective_client.is_empty() {
        effective_client = "DEBUG_FORCE_CLIENT".to_string();
    }
    let (active_voter_count, effective_tied) =
        active_and_tied(&voters, vote_type, &effective_val);

    NodeVoters {
        node: node.to_string(),
        vote_type,
        effective_val,
        effective_client,
        force_active,
        force_val,
        voters,
        active_voter_count,
        effective_tied,
    }
}

/// 扁平 `KEY=VALUE` 输出（每值单行）。
pub(crate) fn format_node_voters_kv(v: &NodeVoters) -> String {
    let mut out = String::with_capacity(1024);
    out.push_str("RESULT=ok\nCODE=ok\n");
    out.push_str(&format!("NODE={}\n", v.node));
    out.push_str(&format!("VOTE_TYPE={}\n", v.vote_type));
    out.push_str(&format!("EFFECTIVE_VAL={}\n", v.effective_val));
    out.push_str(&format!("EFFECTIVE_CLIENT={}\n", v.effective_client));
    out.push_str(&format!("FORCE_ACTIVE={}\n", u8::from(v.force_active)));
    out.push_str(&format!("FORCE_VAL={}\n", v.force_val));
    out.push_str(&format!("VOTER_COUNT={}\n", v.voters.len()));
    out.push_str(&format!("ACTIVE_VOTER_COUNT={}\n", v.active_voter_count));
    out.push_str(&format!("EFFECTIVE_TIED={}\n", u8::from(v.effective_tied)));
    for (i, x) in v.voters.iter().enumerate() {
        let n = i + 1;
        out.push_str(&format!("VOTER_{}_CLIENT={}\n", n, x.client));
        out.push_str(&format!("VOTER_{}_VAL={}\n", n, x.val));
        out.push_str(&format!("VOTER_{}_EN={}\n", n, u8::from(x.enabled)));
    }
    out
}

/// 按需单节点选票透视（绝不并入 `cmd_status` / 轮询）。
pub fn cmd_node_voters(env: &SysEnv, node: &str) -> (i32, String) {
    if !voter_node_allowed(node) {
        return (1, err_out("invalid_arg", Some(node)));
    }
    let dir = env.vot_dir.join(node);
    let Some(status) = read_full(&dir.join("status")) else {
        return (1, err_out("node_not_found", Some(node)));
    };
    let aux = VoterAux {
        effective_result: read_trimmed(&dir.join("effective_result")).unwrap_or_default(),
        effective_client: read_trimmed(&dir.join("effective_client")).unwrap_or_default(),
        force_active: read_trimmed(&dir.join("force_active")).unwrap_or_default(),
        force_val: read_trimmed(&dir.join("force_val")).unwrap_or_default(),
    };
    let parsed = parse_node_voters(node, &status, &aux);
    (0, format_node_voters_kv(&parsed))
}
