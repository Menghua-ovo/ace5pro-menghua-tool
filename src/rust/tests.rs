// SPDX-License-Identifier: GPL-2.0-only
// Unit & integration test suite for cvchg (compiled only under `#[cfg(test)]`).

use crate::config::{
    check_conf_file, conf_update_keys, conf_write_default, conf_write_default_for_policy,
    load_config_and_policy, render_default_conf_for_policy, Config,
};
use crate::control::{
    classify_pd_boost_state, compute_eff_thresholds, compute_eff_thresholds_full,
    compute_eff_thresholds_with_ladder,
    compute_failsafe_derate_cap, compute_pps_envelope as compute_pps_env_new,
    effective_temp_bounds, effective_temp_bounds_for_proto, eval_timer_reset_throttle,
    file_meta_sig, ibat_to_ibus_ma, need_ladder_hook, parse_kernel_safety_votes,
    parse_warm_stat, post_timer_reset_target, should_conservative_engage,
    thermal_anti_windup_margin, timer_reset_floor, timer_reset_peak_drop_req,
    timer_reset_poll_should_break, CandidateKind, ChargePhase, ControlOut, Controller, CvStage,
    EffThresholds, FastProto, FullTermOutcome, FullTermSample, FullTermTracker, GaugeTracker,
    KernelSafetyShadowTracker, PdBoostClassifyInput, PidState, PpsEnvContext, PpsEnvInput, RegInput,
    StageACandidate, StageBVotes, SustainedPeakTracker, ThermalInput, ThermalState, TickObs,
    TwoStageArbiter, VoteSource, COOL_TEMP_MAX_01C, FAILSAFE_MAX_TRIPS, HARD_RED_LOCK_EPISODES,
    HARD_RED_REPEAT_WINDOW_MS, HIGH_R_COARSE_CAP_MA, HIGH_SOC_GENTLE_COARSE_CAP_MA,
    LOW_TEMP_HOLD_01C, LOW_TEMP_RESUME_01C, PPS_HOLD_MAX_MS, PPS_PRE_WARN_HIGH_R_MARGIN_MV,
    PPS_PRE_WARN_MARGIN_MV, PPS_RAMP_SETTLE_MS, PPS_SAFE_CLAMP_NO_LADDER_MV, SHELL_GATE_OFF_01C,
    SHELL_GATE_ON_01C, SHELL_GATE_SVOOC_OFF_01C, SHELL_GATE_SVOOC_ON_01C,
    SUSTAINED_PEAK_WINDOW_MS, WIDE_R_MIN_DI_MA, WIDE_R_MOHM_THRESH,
};
use crate::device::{
    check_platform_support, find_elf64_defined_symbols, lookup_profile, parse_kmi_key,
    parse_ko_modversions, probe_cell_series_from_dt, probe_cell_series_from_ps, run_recon,
    select_ko_for_kernel, DevicePolicy, KoSelection, PlatformCaps, ProtoDisableMode, SocVendor,
};
use crate::netlink::uevent_is_power_supply;
use crate::power::{cap_for_proto_with_imax, cap_from_power};
use std::process::Command;
use crate::service::{
    cgroup_needs_detach, classify_insmod_failure, kmi_gate_decision, ko_guard_signature,
    plan_ko_load, should_skip_insmod, sync_shutdown_voltage, wait_child_interruptible, KoLoadPlan,
};
use crate::sys::{
    classify_module_argv, clear_all_forces, clear_control_forces, find_shell_back_tz,
    detect_kmi_status, get_device_model, has_other_service_in_tree, is_valid_cell_vbat_mv, normalize_dir,
    parse_tz_offset_hhmm, plc_bypass_status, read_adapter_imax, read_battery_log, read_trimmed,
    set_disable_node, sync_protocol_disables, unix_to_civil_with_offset, BatteryLog, SysEnv,
    SysEnvOverrides, CONTROL_VOT_NODES, EXPECTED_KO_ABI, PROTO_DISABLE_NODES, VOT_NODES,
};
use crate::units::{BusMa, CellMa, CellMv, CellSeries, Temp01C};
use crate::webui::{dispatch_webui, read_ht_active_fast, validate_csv_name};
use std::collections::HashMap;
use std::fs;

#[derive(Clone, Copy, Default)]
struct PidStepContext {
    led_on: bool,
    cool_mode: bool,
    kernel_safety: Option<BusMa>,
}

#[derive(Clone, Copy, Debug)]
struct LegacyPidOut {
    adjust: i64,
    should_write: bool,
    target_current: i64,
    win_voter: VoteSource,
}

#[allow(clippy::too_many_arguments)]
fn compute_pps_envelope_with_ctx(
    eff: &EffThresholds,
    gauge: &GaugeTracker,
    chgtype: i64,
    vbat_mv: i64,
    ibat_ibus_ma: i64,
    soc: i64,
    discharging: bool,
    v_high_ok: bool,
    ctx: PpsEnvContext,
) -> i64 {
    let Some(proto) = FastProto::from_chgtype(chgtype) else {
        return 0;
    };
    compute_pps_env_new(PpsEnvInput {
        eff,
        gauge,
        proto,
        series: CellSeries::S2,
        vbat: CellMv(vbat_mv),
        ibat_ibus: BusMa(ibat_ibus_ma),
        soc,
        discharging,
        v_high_ok,
        ctx,
    })
    .map(|v| v.0)
    .unwrap_or(0)
}

#[allow(clippy::too_many_arguments)]
fn compute_pps_envelope(
    eff: &EffThresholds,
    gauge: &GaugeTracker,
    chgtype: i64,
    vbat_mv: i64,
    ibat_ibus_ma: i64,
    soc: i64,
    discharging: bool,
    v_high_ok: bool,
) -> i64 {
    compute_pps_envelope_with_ctx(
        eff,
        gauge,
        chgtype,
        vbat_mv,
        ibat_ibus_ma,
        soc,
        discharging,
        v_high_ok,
        PpsEnvContext::default(),
    )
}

trait GaugeTestExt {
    fn update(&mut self, vbat_mv: i64, ibat_ma: i64, now_t: u64);
    fn resync_baseline(&mut self, vbat_mv: i64, ibat_ma: i64, now_t: u64);
}

impl GaugeTestExt for GaugeTracker {
    fn update(&mut self, vbat_mv: i64, ibat_ma: i64, now_t: u64) {
        self.update_sample(CellMv(vbat_mv), CellMa(ibat_ma), CellSeries::S2, true, now_t);
        self.has_ibus_sample = false;
    }
    fn resync_baseline(&mut self, vbat_mv: i64, ibat_ma: i64, now_t: u64) {
        self.resync_baseline_sample(CellMv(vbat_mv), CellMa(ibat_ma), CellSeries::S2, true, now_t);
        self.has_ibus_sample = false;
    }
}

trait PidTestExt {
    #[allow(clippy::too_many_arguments)]
    fn t_step_ctx_raw(
        &mut self,
        cfg: &Config,
        eff: &EffThresholds,
        gauge: &GaugeTracker,
        chgtype: i64,
        cell_series: u8,
        vbat_mv: i64,
        ibat_ibus_ma: i64,
        soc: i64,
        discharging: bool,
        v_high_ok: bool,
        cv_only: bool,
        cap_current: i64,
        ceiling: i64,
        dt_ms: i64,
        pps_env: i64,
        target_current: i64,
        last_written_ma: i64,
        ctx: PidStepContext,
    ) -> LegacyPidOut;
    #[allow(clippy::too_many_arguments)]
    fn t_step_ctx(
        &mut self,
        cfg: &Config,
        eff: &EffThresholds,
        gauge: &GaugeTracker,
        chgtype: i64,
        cell_series: u8,
        vbat_mv: i64,
        ibat_ibus_ma: i64,
        soc: i64,
        discharging: bool,
        v_high_ok: bool,
        cv_only: bool,
        cap_current: i64,
        ceiling: i64,
        dt_ms: i64,
        pps_env: i64,
        target_current: i64,
        last_written_ma: i64,
        ctx: PidStepContext,
    ) -> LegacyPidOut;
    #[allow(clippy::too_many_arguments)]
    fn t_step(
        &mut self,
        cfg: &Config,
        eff: &EffThresholds,
        gauge: &GaugeTracker,
        chgtype: i64,
        cell_series: u8,
        vbat_mv: i64,
        ibat_ibus_ma: i64,
        soc: i64,
        discharging: bool,
        v_high_ok: bool,
        cv_only: bool,
        cap_current: i64,
        ceiling: i64,
        dt_ms: i64,
        pps_env: i64,
        target_current: i64,
        last_written_ma: i64,
    ) -> LegacyPidOut;
}

impl PidTestExt for PidState {
    #[allow(clippy::too_many_arguments)]
    fn t_step_ctx_raw(
        &mut self,
        cfg: &Config,
        eff: &EffThresholds,
        gauge: &GaugeTracker,
        chgtype: i64,
        cell_series: u8,
        vbat_mv: i64,
        ibat_ibus_ma: i64,
        soc: i64,
        discharging: bool,
        v_high_ok: bool,
        cv_only: bool,
        cap_current: i64,
        ceiling: i64,
        dt_ms: i64,
        pps_env: i64,
        target_current: i64,
        last_written_ma: i64,
        ctx: PidStepContext,
    ) -> LegacyPidOut {
        let series = CellSeries::from_u8(cell_series).unwrap_or(CellSeries::S2);
        let out = self.step(&RegInput {
            cfg,
            eff,
            gauge,
            proto: FastProto::from_chgtype(chgtype).unwrap_or(FastProto::Ufcs),
            series,
            vbat: CellMv(vbat_mv),
            vbus_mv: if v_high_ok { 9000 } else { 5000 },
            ibat_ibus: BusMa(ibat_ibus_ma),
            soc,
            discharging,
            v_high_ok,
            cv_only,
            cap: BusMa(cap_current),
            tfg_protect: None,
            thermal_ceil: BusMa(ceiling),
            bright_cap: None,
            pps_env: (pps_env > 0).then_some(BusMa(pps_env)),
            kernel_safety: ctx.kernel_safety,
            dt_ms,
            target: BusMa(target_current),
            last_written: BusMa(last_written_ma),
            cool_mode: ctx.cool_mode,
        });
        LegacyPidOut {
            adjust: out.adjust,
            should_write: out.should_write,
            target_current: out.target_current.0,
            win_voter: out.win_voter,
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn t_step_ctx(
        &mut self,
        cfg: &Config,
        eff: &EffThresholds,
        gauge: &GaugeTracker,
        chgtype: i64,
        cell_series: u8,
        vbat_mv: i64,
        ibat_ibus_ma: i64,
        soc: i64,
        discharging: bool,
        v_high_ok: bool,
        cv_only: bool,
        cap_current: i64,
        ceiling: i64,
        dt_ms: i64,
        pps_env: i64,
        target_current: i64,
        last_written_ma: i64,
        ctx: PidStepContext,
    ) -> LegacyPidOut {
        let series = CellSeries::from_u8(cell_series).unwrap_or(CellSeries::S2);
        self.observe_dynamics(eff, gauge, series, CellMv(vbat_mv), v_high_ok, ctx.led_on);
        self.t_step_ctx_raw(
            cfg, eff, gauge, chgtype, cell_series, vbat_mv, ibat_ibus_ma, soc, discharging,
            v_high_ok, cv_only, cap_current, ceiling, dt_ms, pps_env, target_current,
            last_written_ma, ctx,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn t_step(
        &mut self,
        cfg: &Config,
        eff: &EffThresholds,
        gauge: &GaugeTracker,
        chgtype: i64,
        cell_series: u8,
        vbat_mv: i64,
        ibat_ibus_ma: i64,
        soc: i64,
        discharging: bool,
        v_high_ok: bool,
        cv_only: bool,
        cap_current: i64,
        ceiling: i64,
        dt_ms: i64,
        pps_env: i64,
        target_current: i64,
        last_written_ma: i64,
    ) -> LegacyPidOut {
        self.t_step_ctx(
            cfg, eff, gauge, chgtype, cell_series, vbat_mv, ibat_ibus_ma, soc, discharging,
            v_high_ok, cv_only, cap_current, ceiling, dt_ms, pps_env, target_current,
            last_written_ma, PidStepContext::default(),
        )
    }
}
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

pub(crate) fn make_temp_env(name: &str) -> (PathBuf, SysEnv) {
    let base = std::env::temp_dir().join(format!(
        "cvchg_op13_test_{}_{}",
        name,
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&base);
    let mod_dir = base.join("mod");
    let log_dir = mod_dir.join("logs");
    let vot_dir = base.join("vot");
    let batt_dir = base.join("batt");
    let common_dir = base.join("common");
    let param_dir = base.join("params");
    let thermal_dir = base.join("thermal");
    let export_dir = base.join("export");
    let ps_batt_dir = base.join("ps_batt");
    let dt_root = base.join("dt");
    let osrelease_file = base.join("osrelease");
    let proc_version_file = base.join("proc_version");
    fs::create_dir_all(&log_dir).unwrap();
    fs::create_dir_all(&batt_dir).unwrap();
    fs::create_dir_all(&common_dir).unwrap();
    fs::create_dir_all(&param_dir).unwrap();
    fs::create_dir_all(thermal_dir.join("thermal_zone42")).unwrap();
    fs::create_dir_all(&export_dir).unwrap();
    fs::create_dir_all(&ps_batt_dir).unwrap();
    fs::create_dir_all(&dt_root).unwrap();
    fs::write(ps_batt_dir.join("voltage_max_design"), "9000000\n").unwrap();
    fs::write(
        &osrelease_file,
        "6.6.118-android15-8-gb1422e39c313-abogki552867473-4k\n",
    )
    .unwrap();
    fs::write(
        &proc_version_file,
        "Linux version 6.6.118-android15-8-gb1422e39c313-abogki552867473-4k (kleaf@build-host) #1 SMP PREEMPT\n",
    )
    .unwrap();
    fs::write(log_dir.join(".device_model"), "hw1:PJZ110\n").unwrap();

    for &v in VOT_NODES
        .iter()
        .chain(
            [
                "PLC_FORCE_BUCK",
                "WIRED_CHARGING_DISABLE",
                // V3.3.0 4G（B01）：真实设备存在解容双电压节点组，夹具同步补齐。
                "GAUGE_SHUTDOWN_VOLTAGE",
                "GAUGE_TERM_VOLTAGE",
            ]
            .iter(),
        )
    {
        let vd = vot_dir.join(v);
        fs::create_dir_all(&vd).unwrap();
        fs::write(vd.join("force_active"), "0\n").unwrap();
        fs::write(vd.join("force_val"), "0\n").unwrap();
        fs::write(vd.join("status"), format!("{}: effective=0\n", v)).unwrap();
    }
    fs::write(
        vot_dir.join("UFCS_CURR/status"),
        "UFCS_CURR: ADAPTER_IMAX_VOTER: en=1, v=9100\nUFCS_CURR: effective=9100\n",
    )
    .unwrap();
    fs::write(batt_dir.join("mmi_charging_enable"), "1\n").unwrap();
    fs::write(
        batt_dir.join("battery_log_head"),
        ",batt_temp,shell_temp,vbat_mv,vbat_min_mv,ibat_ma,batt_soc,ui_soc,wired_online,charge_type,notify_code,wired_ibus_ma,wired_vbus_mv,smooth_soc,led_on,fv_mv,fcc_ma,wired_icl_ma,mmi_chg,batt_soh,batt_rm,batt_fcc\n",
    )
    .unwrap();
    fs::write(
        batt_dir.join("battery_log_content"),
        ",385,372,4420,4418,-6800,62,64,1,15,0,3400,10800,64,1,4560,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    fs::write(common_dir.join("adapter_power"), "100000\n").unwrap();
    fs::write(common_dir.join("cpa_power"), "100000\n").unwrap();
    fs::write(common_dir.join("plc"), "status=2\n").unwrap();
    fs::write(common_dir.join("usb_online"), "1\n").unwrap();
    fs::write(thermal_dir.join("thermal_zone42/type"), "shell_back\n").unwrap();
    fs::write(thermal_dir.join("thermal_zone42/emul_temp"), "0\n").unwrap();
    fs::write(thermal_dir.join("thermal_zone42/temp"), "37200\n").unwrap();
    fs::write(base.join("modules"), "cvchg 45056 0 - Live 0x0\n").unwrap();
    fs::write(param_dir.join("full_hook"), "N\n").unwrap();
    fs::write(param_dir.join("ladder_hook"), "N\n").unwrap();
    fs::write(param_dir.join("warm_hook"), "0\n").unwrap();
    fs::write(param_dir.join("pdo_hook"), "N\n").unwrap();
    fs::write(param_dir.join("puc_stat"), "10 2 1 0 1 888 0 0\n").unwrap();
    fs::write(param_dir.join("full_stat"), "50 3 1\n").unwrap();
    fs::write(param_dir.join("warm_stat"), "1 1 1 440 1 0 0 0 20 2 0\n").unwrap();
    fs::write(param_dir.join("pdo_stat"), "1 456 24 0 10880 1 0 0 0\n").unwrap();
    fs::write(
        mod_dir.join("module.prop"),
        "id=cvchg\nversion=v2.1.0\nversionCode=110\n",
    )
    .unwrap();

    let env = SysEnv {
        conf_path: mod_dir.join("cvchg.conf"),
        mod_dir,
        log_dir,
        vot_dir,
        batt_dir: batt_dir.clone(),
        adp_file: common_dir.join("adapter_power"),
        cpa_file: common_dir.join("cpa_power"),
        mmi_file: batt_dir.join("mmi_charging_enable"),
        head_file: batt_dir.join("battery_log_head"),
        content_file: batt_dir.join("battery_log_content"),
        cvchg_param_dir: param_dir,
        usb_online_file: common_dir.join("usb_online"),
        plc_file: common_dir.join("plc"),
        thermal_root: thermal_dir,
        proc_modules: base.join("modules"),
        export_dir,
        ps_batt_dir,
        oplus_mms_gauge_dir: base.join("mms_gauge"),
        dt_root,
        bcc_parms_file: batt_dir.join("bcc_parms"),
        dec_cv_cc_file: base.join("dec_cv_cc"),
        dt_term_coeff_file: None,
        boot_id_file: base.join("boot_id"),
        osrelease_file,
        proc_version_file,
        dry_run: false,
        env_overrides: SysEnvOverrides::all(),
    };
    assert!(conf_write_default(&env, false));
    (base, env)
}

#[test]
fn test_local_timezone_parser_and_civil_conversion() {
    assert_eq!(parse_tz_offset_hhmm("+0800"), Some(28800));
    assert_eq!(parse_tz_offset_hhmm("-0530"), Some(-19800));
    assert_eq!(parse_tz_offset_hhmm("+0000"), Some(0));
    assert_eq!(parse_tz_offset_hhmm("UTC"), None);
    assert_eq!(parse_tz_offset_hhmm("+1500"), None);
    assert_eq!(parse_tz_offset_hhmm("+0860"), None);

    // 2026-01-01 00:30:00 UTC -> 2026-01-01 08:30:00 UTC+8
    let ts = 1767227400u64;
    assert_eq!(unix_to_civil_with_offset(ts, 0), (2026, 1, 1, 0, 30, 0));
    assert_eq!(
        unix_to_civil_with_offset(ts, 28800),
        (2026, 1, 1, 8, 30, 0)
    );
    // 2026-01-01 00:30:00 UTC -> 2025-12-31 19:30:00 UTC-5
    assert_eq!(
        unix_to_civil_with_offset(ts, -18000),
        (2025, 12, 31, 19, 30, 0)
    );
}

#[test]
fn test_op13_power_cap_100w_150w_ufcs_and_55w_pps() {
    assert_eq!(cap_from_power(100_000), 9100);
    assert_eq!(cap_from_power(120_000), 10909);
    assert_eq!(cap_from_power(150_000), 13636);
    assert_eq!(cap_from_power(55_000), 5000);

    let ufcs_100 = cap_for_proto_with_imax(15, 100_000, 100_000, 13700, 5000, 9100).unwrap();
    assert_eq!(ufcs_100.cap_ma, 9100);
    // >100W head with stale 9100 DT cap: ignored so 150W isn't pinned at 9100
    let ufcs_150 = cap_for_proto_with_imax(15, 150_000, 150_000, 13700, 5000, 9100).unwrap();
    assert_eq!(ufcs_150.cap_ma, 13636);
    // 55W PPS capped by PPS_CAP_MAX=5000
    let pps = cap_for_proto_with_imax(8, 65_000, 55_000, 13700, 5000, 0).unwrap();
    assert_eq!(pps.cap_ma, 5000);
    // Low-UFCS / high-PPS devices (e.g. PKG110 UFCS_CAP_MAX=3000, Find X8 UFCS_CAP_MAX=4000):
    // PPS_CAP_MAX must NOT be clamped down by UFCS_CAP_MAX
    let pps_pkg = cap_for_proto_with_imax(8, 55_000, 55_000, 3000, 5000, 0).unwrap();
    assert_eq!(pps_pkg.cap_ma, 5000);
    let pps_fx8 = cap_for_proto_with_imax(8, 55_000, 55_000, 4000, 5000, 0).unwrap();
    assert_eq!(pps_fx8.cap_ma, 5000);
    // Explicit PPS_CAP_MAX=3000 still caps PPS; 6000mA decoupled ceiling supports 65W/67W PPS;
    // pps_cap_max<=0 falls back to ufcs_cap_max.min(6000)
    let pps_3k = cap_for_proto_with_imax(8, 55_000, 55_000, 9100, 3000, 0).unwrap();
    assert_eq!(pps_3k.cap_ma, 3000);
    let pps_65w = cap_for_proto_with_imax(8, 65_000, 65_000, 3000, 6000, 0).unwrap();
    assert_eq!(pps_65w.cap_ma, 5909);
    let pps_6k = cap_for_proto_with_imax(8, 100_000, 100_000, 3000, 6000, 0).unwrap();
    assert_eq!(pps_6k.cap_ma, 6000);
    let pps_over = cap_for_proto_with_imax(8, 100_000, 100_000, 9100, 7000, 0).unwrap();
    assert_eq!(pps_over.cap_ma, 6000);
    let pps_fb = cap_for_proto_with_imax(8, 55_000, 55_000, 3000, 0, 0).unwrap();
    assert_eq!(pps_fb.cap_ma, 3000);
}

#[test]
fn test_op13_defaults_and_comment_preserving_update() {
    let (base, env) = make_temp_env("cfg");
    let cfg = Config::parse_file(&env.conf_path);
    assert!(cfg.validate().is_ok());
    // OnePlus 13 defaults: full_hook enabled by default
    assert_eq!(cfg.full_hook_enable, 1);
    assert_eq!(cfg.ladder_hook_enable, 1);

    // All protocols disabled rejected
    let mut bad = cfg.clone();
    bad.ufcs_enable = 0;
    bad.vooc_enable = 0;
    bad.pps_enable = 0;
    assert_eq!(bad.validate().unwrap_err().code, "all_protocols_disabled");
    assert!(!bad.enforce_protocol_safety());
    assert_eq!(bad.pps_enable, 1);

    // PPS setpoint > 4490 without ladder hook rejected; sanitize clamps to 4480mV on OP13
    let mut bad2 = cfg.clone();
    bad2.ladder_hook_enable = 0;
    bad2.pps_setpoint = 4550;
    assert_eq!(bad2.validate().unwrap_err().code, "pps_sp_needs_ladder");
    bad2.sanitize();
    assert_eq!(bad2.pps_setpoint, 4480);

    // Comment-preserving in-place update
    assert!(conf_update_keys(
        &env,
        &[
            "THERMAL_TARGET=435".to_string(),
            "BYPASS_FORCE_BUCK=1".to_string()
        ],
        false
    ));
    let txt = fs::read_to_string(&env.conf_path).unwrap();
    assert!(txt.contains("THERMAL_TARGET=435\n"));
    assert!(txt.contains("BYPASS_FORCE_BUCK=1\n"));
    assert!(txt.contains("# ---- 智能温控"));
    let reparsed = Config::parse_file(&env.conf_path);
    assert_eq!(reparsed.thermal_target, 435);
    assert_eq!(reparsed.bypass_force_buck, 1);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_conf_meta_sig_detects_change() {
    let (base, env) = make_temp_env("meta");
    let sig1 = file_meta_sig(&env.conf_path);
    assert!(sig1.is_some());
    assert!(conf_update_keys(
        &env,
        &["THERMAL_TARGET=430".to_string(), "CAP_MAX=9100".to_string()],
        false
    ));
    let sig2 = file_meta_sig(&env.conf_path);
    assert!(sig2.is_some());
    assert_ne!(sig1, sig2);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_votable_idempotent_no_blind_write_storm() {
    let (base, env) = make_temp_env("idemp");
    let fa = env.vot_dir.join("UFCS_DISABLE/force_active");
    let fv = env.vot_dir.join("UFCS_DISABLE/force_val");
    // Set read-only 0444; since values are already 0/0, set_disable_node(0) must skip write & chmod
    fs::set_permissions(&fa, fs::Permissions::from_mode(0o444)).unwrap();
    fs::set_permissions(&fv, fs::Permissions::from_mode(0o444)).unwrap();
    assert!(set_disable_node(&env, "UFCS_DISABLE", 0));

    // Transition 0 -> 1 writes and leaves 0444
    assert!(set_disable_node(&env, "UFCS_DISABLE", 1));
    assert_eq!(fs::read_to_string(&fa).unwrap().trim(), "1");
    assert_eq!(fs::read_to_string(&fv).unwrap().trim(), "1");
    assert_eq!(fs::metadata(&fa).unwrap().permissions().mode() & 0o777, 0o444);

    // clear_all_forces resets UFCS_DISABLE back to 0/0 while respecting keep_chg_disable
    assert!(set_disable_node(&env, "CHG_DISABLE", 1));
    clear_all_forces(&env, true);
    assert_eq!(fs::read_to_string(&fa).unwrap().trim(), "0");
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("CHG_DISABLE/force_active"))
            .unwrap()
            .trim(),
        "1"
    );
    clear_all_forces(&env, false);
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("CHG_DISABLE/force_active"))
            .unwrap()
            .trim(),
        "0"
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_shell_back_tz_cache_and_invalidation() {
    let (base, env) = make_temp_env("tzcache");
    let tz1 = find_shell_back_tz(&env).unwrap();
    assert!(tz1.ends_with("thermal_zone42"));
    assert!(env.shell_back_cache_file().is_file());

    // Second lookup uses cache and validates type
    let tz2 = find_shell_back_tz(&env).unwrap();
    assert_eq!(tz1, tz2);

    // Invalidate zone42 type and add zone99 -> cache self-heals
    fs::write(tz1.join("type"), "other_zone\n").unwrap();
    let z99 = env.thermal_root.join("thermal_zone99");
    fs::create_dir_all(&z99).unwrap();
    fs::write(z99.join("type"), "shell_back\n").unwrap();
    fs::write(z99.join("emul_temp"), "0\n").unwrap();
    let tz3 = find_shell_back_tz(&env).unwrap();
    assert!(tz3.ends_with("thermal_zone99"));
    assert_eq!(
        fs::read_to_string(env.shell_back_cache_file())
            .unwrap()
            .trim(),
        tz3.to_string_lossy()
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_insmod_crash_loop_guard() {
    let (base, env) = make_temp_env("koguard");
    let ko = env.mod_dir.join("bin/cvchg.ko");
    fs::create_dir_all(ko.parent().unwrap()).unwrap();
    fs::write(&ko, b"fake-ko-v1").unwrap();
    let guard = env.ko_guard_file();

    let sig1 = ko_guard_signature(&ko, "6.6.118-op13");
    assert!(!should_skip_insmod(&guard, &sig1));

    // Simulate panic before insmod returned
    fs::write(&guard, format!("{}\n", sig1)).unwrap();
    assert!(should_skip_insmod(&guard, &sig1));

    // After kernel OTA or module update, signature changes -> retries insmod
    let sig_new_kernel = ko_guard_signature(&ko, "6.6.119-op13");
    assert!(!should_skip_insmod(&guard, &sig_new_kernel));
    fs::write(&ko, b"fake-ko-v2-longer").unwrap();
    let sig_new_ko = ko_guard_signature(&ko, "6.6.118-op13");
    assert!(!should_skip_insmod(&guard, &sig_new_ko));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_plc_bypass_detection_sysfs_and_voter_fallback() {
    let (base, env) = make_temp_env("plc");
    assert_eq!(plc_bypass_status(&env), (false, "2".to_string()));
    fs::write(&env.plc_file, "status=3\n").unwrap();
    assert_eq!(plc_bypass_status(&env), (true, "3".to_string()));
    fs::write(&env.plc_file, "status=4\n").unwrap();
    assert_eq!(plc_bypass_status(&env), (true, "4".to_string()));
    fs::remove_file(&env.plc_file).unwrap();
    fs::write(
        env.vot_dir.join("WIRED_CHARGING_DISABLE/status"),
        "WIRED_CHARGING_DISABLE: PLC_VOTER: en=1, v=1\n",
    )
    .unwrap();
    assert_eq!(plc_bypass_status(&env), (true, "voter".to_string()));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_thermal_velocity_pi_control() {
    let mut th = ThermalState::default();
    let mk = |temp: i64, now_ms: u64| ThermalInput {
        temp: Temp01C(temp),
        cap: BusMa(9100),
        floor: BusMa(910),
        target: Temp01C(450),
        now_ms,
        cv_only: false,
        discharging: false,
        v_high_ok: true,
        ibat_ibus: BusMa(6000),
        bypass_anti_windup: false,
    };
    let c1 = th.step(mk(380, 10_000));
    assert_eq!(c1, BusMa(9100));
    for step in 1..=5 {
        let ts = 10_000 + step * 5000;
        let temp = 380 + (step as i64) * 17; // 397..465
        th.step(mk(temp, ts));
    }
    assert!(th.ceil < 9100, "thermal ceiling must derate on overheat");
    assert!(th.pred >= 465, "predicted temp must extrapolate upward only");
}

#[test]
fn test_pid_and_pps_envelope_and_thresholds() {
    let cfg = Config::default();
    let eff_pps = compute_eff_thresholds(&cfg, 8);
    assert_eq!(eff_pps.setpoint, 4550);
    assert_eq!(eff_pps.ladder_mv, 4565);

    let eff_ufcs = compute_eff_thresholds(&cfg, 15);
    assert_eq!(eff_ufcs.setpoint, 4560);
    assert_eq!(eff_ufcs.ladder_mv, 4570);

    let mut g = GaugeTracker::default();
    g.update(4535, 3200, 1000);
    g.update(4548, 3200, 2000); // fresh, dv=+13 >= 10, 4548+13 >= 4550 -> pre-brake
    let env_ma = compute_pps_envelope(&eff_pps, &g, 8, 4548, 3200, 80, false, true);
    assert_eq!(env_ma, 2950);

    let mut pid = PidState::default();
    let out = pid.t_step(
        &cfg, &eff_pps, &g, 8, 2, 4548, 3200, 80, false, true, false, 5000, 5000, 1000,
        env_ma, 3500, 3500,
    );
    assert!(out.target_current <= env_ma);
    assert!(out.should_write);
}

#[test]
fn test_netlink_uevent_matcher_and_csv_validator() {
    let pkt = b"change@/devices/platform/usb\0ACTION=change\0SUBSYSTEM=power_supply\0POWER_SUPPLY_ONLINE=1\0";
    assert!(uevent_is_power_supply(pkt));
    let other = b"change@/devices/virtual/thermal\0SUBSYSTEM=thermal\0";
    assert!(!uevent_is_power_supply(other));

    assert!(validate_csv_name("cvchg-run-1700000000.csv"));
    assert!(validate_csv_name("cvchg-run-1700000000.csv.gz"));
    assert!(!validate_csv_name("../cvchg-run-1.csv"));
    assert!(!validate_csv_name("cvchg-run-abc.csv"));
}

#[test]
fn test_webui_end_to_end_all_commands() {
    let (base, env) = make_temp_env("webui");
    let blog = read_battery_log(&env).unwrap();
    assert_eq!(blog.vbat_mv, 4420);
    assert_eq!(blog.ibat_ma, 6800);
    assert!(!blog.discharging);
    assert_eq!(blog.charge_type, 15);
    assert_eq!(blog.batt_fcc, 5900);

    // status
    let (rc, out) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    assert!(out.contains("RESULT=ok\n"));
    assert!(out.contains("DYN_CAP=9100\n"));
    assert!(out.contains("PACK_MW=60112\n"));
    assert!(out.contains("CFG_FULL_HOOK_ENABLE=1\n"));
    assert!(out.contains("PDO_STAT=1 456 24 0 10880 1 0 0 0\n"));

    // nodes & diag & logs
    let (rc, nodes) = dispatch_webui(&env, &["nodes".into()]);
    assert_eq!(rc, 0);
    assert!(nodes.contains("MMI=1\n"));
    assert!(nodes.contains("FAV=UFCS_CURR|0|0\n"));

    let (rc, logs) = dispatch_webui(&env, &["logs".into(), "50".into()]);
    assert_eq!(rc, 0);
    assert!(logs.contains("(暂无日志)"));

    // set_conf (protocol + bypass buck atomically synced under conf_lock)
    let (rc, out) = dispatch_webui(
        &env,
        &[
            "set_conf".into(),
            "THERMAL_TARGET=440".into(),
            "PPS_ENABLE=0".into(),
            "BYPASS_FORCE_BUCK=1".into(),
        ],
    );
    assert_eq!(rc, 0);
    assert!(out.contains("RESULT=ok\n"));
    assert!(out.contains("REPLUG_REQUIRED=1\n"));
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("PPS_DISABLE/force_val"))
            .unwrap()
            .trim(),
        "1"
    );
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("PLC_FORCE_BUCK/force_active"))
            .unwrap()
            .trim(),
        "1"
    );

    // set_hook rejects direct enable (=1), allows emergency disable (=0) & reset (=1)
    let (rc, out) = dispatch_webui(&env, &["set_hook".into(), "full".into(), "1".into()]);
    assert_eq!(rc, 1);
    assert!(out.contains("CODE=use_set_conf"));
    let (rc, _) = dispatch_webui(&env, &["set_hook".into(), "full".into(), "0".into()]);
    assert_eq!(rc, 0);

    // Write a 200-row CSV and verify diag, csv_read downsampling, export, csv_delete
    let csv_name = "cvchg-run-1735000000.csv";
    let mut csv_buf =
        String::from("epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n");
    for i in 0..200 {
        let ts = 1735000000 + i * 5;
        let soc = 20 + (i * 60 / 200);
        let vbat = 4200 + i;
        let ibat = 8000 - i * 20;
        let note = if i == 100 {
            "CV_ONLY"
        } else {
            "adj=1 err=20 int=5"
        };
        csv_buf.push_str(&format!(
            "{}.000000000,{},{},{},{},10800,15,{},{}\n",
            ts,
            soc,
            vbat,
            ibat,
            380 + (i / 10),
            ibat,
            note
        ));
    }
    fs::write(env.log_dir.join(csv_name), &csv_buf).unwrap();

    let (rc, diag) = dispatch_webui(&env, &["diag".into()]);
    assert_eq!(rc, 0);
    assert!(
        diag.lines()
            .any(|l| l.starts_with(&format!("CSV={}|200|", csv_name)) && l.split('|').count() == 5),
        "expected 5-column CSV line in diag:\n{}",
        diag
    );

    let (rc, out) = dispatch_webui(&env, &["csv_read".into(), csv_name.into()]);
    assert_eq!(rc, 0);
    assert!(out.contains("ROWS=200\n"));
    assert!(out.contains("CV_ONLY_SOC=50\n"));
    let body = out.split("---BEGIN---\n").nth(1).unwrap();
    assert_eq!(body.lines().count(), 160);

    let (rc, exp) = dispatch_webui(&env, &["export".into(), "csv".into(), csv_name.into()]);
    assert_eq!(rc, 0);
    assert!(exp.contains("RESULT=ok\n"));
    assert!(env.export_dir.join(csv_name).is_file());

    let (rc, out) = dispatch_webui(&env, &["csv_delete".into(), csv_name.into()]);
    assert_eq!(rc, 0);
    assert!(out.contains("RESULT=ok\n"));
    assert!(!env.log_dir.join(csv_name).exists());

    // Write a 1-row unengaged CSV and a 3-row valid CSV; csv_prune_empty only deletes the 1-row file
    let empty_csv = "cvchg-run-1735000001.csv";
    let valid_csv = "cvchg-run-1735000002.csv";
    fs::write(
        env.log_dir.join(empty_csv),
        "epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n1735000001.0,init,,,,,,,,start\n",
    )
    .unwrap();
    fs::write(
        env.log_dir.join(valid_csv),
        "epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n1735000002.0,init,,,,,,,,start\n1735000007.0,50,4200,3000,360,9000,15,3000,\n1735000012.0,50,4205,3000,361,9000,15,3000,\n",
    )
    .unwrap();
    let (rc, out) = dispatch_webui(&env, &["csv_prune_empty".into()]);
    assert_eq!(rc, 0);
    assert!(out.contains("DELETED=1\n"));
    assert!(!env.log_dir.join(empty_csv).exists());
    assert!(env.log_dir.join(valid_csv).is_file());
    let _ = fs::remove_file(env.log_dir.join(valid_csv));

    // reset_conf restores defaults & releases protocol disables
    let (rc, out) = dispatch_webui(&env, &["reset_conf".into()]);
    assert_eq!(rc, 0);
    assert!(out.contains("RESULT=ok\n"));
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("PPS_DISABLE/force_active"))
            .unwrap()
            .trim(),
        "0"
    );

    // clear_forces & unknown_cmd
    let (rc, _) = dispatch_webui(&env, &["clear_forces".into()]);
    assert_eq!(rc, 0);
    let (rc, out) = dispatch_webui(&env, &["nonexistent".into()]);
    assert_eq!(rc, 1);
    assert!(out.contains("CODE=unknown_cmd"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_other_service_excludes_ancestors_and_descendants() {
    let mut ppid = HashMap::new();
    ppid.insert(100, 1);
    ppid.insert(200, 100);
    ppid.insert(300, 200);
    assert!(!has_other_service_in_tree(300, &[200], &ppid));
    ppid.insert(301, 300);
    assert!(!has_other_service_in_tree(300, &[200, 301], &ppid));
    ppid.insert(400, 1);
    assert!(has_other_service_in_tree(300, &[200, 400], &ppid));
}

#[test]
fn test_classify_module_argv_and_trailing_slash() {
    assert_eq!(
        normalize_dir(PathBuf::from("/data/adb/modules/cvchg/")),
        PathBuf::from("/data/adb/modules/cvchg")
    );
    assert_eq!(normalize_dir(PathBuf::from("/")), PathBuf::from("/"));

    let md = "/data/adb/modules/cvchg/";
    assert_eq!(
        classify_module_argv(
            md,
            &[
                "/data/adb/modules/cvchg/bin/cvchg".into(),
                "service".into()
            ]
        ),
        Some("service")
    );
    assert_eq!(
        classify_module_argv(
            md,
            &["/data/adb/modules/cvchg/bin/cvchg".into(), "run".into()]
        ),
        Some("run")
    );
    assert_eq!(
        classify_module_argv(
            md,
            &["/data/adb/modules/cvchg/bin/cvchg".into(), "wait".into()]
        ),
        Some("wait")
    );
    assert_eq!(
        classify_module_argv(
            md,
            &[
                "/data/adb/modules/cvchg/bin/cvchg".into(),
                "service-daemon".into()
            ]
        ),
        None
    );
    assert_eq!(
        classify_module_argv(
            md,
            &[
                "/data/adb/modules/cvchg/bin/cvchg".into(),
                "webui".into(),
                "status".into()
            ]
        ),
        None
    );
    assert_eq!(
        classify_module_argv(
            md,
            &["sh".into(), "/data/adb/modules/cvchg/service.sh".into()]
        ),
        Some("service")
    );
    assert_eq!(
        classify_module_argv(
            md,
            &[
                "sh".into(),
                "-c".into(),
                "ps | grep /data/adb/modules/cvchg/service.sh".into()
            ]
        ),
        None
    );
}

#[test]
fn test_vbat_sanity_guard_and_op13_pps_no_ko_clamp() {
    assert!(is_valid_cell_vbat_mv(4420));
    assert!(!is_valid_cell_vbat_mv(8840));
    assert!(!is_valid_cell_vbat_mv(4420000));
    assert!(!is_valid_cell_vbat_mv(0));

    let cfg = Config::default(); // PPS_SETPOINT=4550
    let with_ko = compute_eff_thresholds_with_ladder(&cfg, 8, true);
    assert_eq!(with_ko.setpoint, 4550);
    let without_ko = compute_eff_thresholds_with_ladder(&cfg, 8, false);
    assert_eq!(without_ko.setpoint, PPS_SAFE_CLAMP_NO_LADDER_MV);
    assert_eq!(without_ko.setpoint, 4480);
    // UFCS stays untouched at 4560mV
    let ufcs_without_ko = compute_eff_thresholds_with_ladder(&cfg, 15, false);
    assert_eq!(ufcs_without_ko.setpoint, 4560);
}

#[test]
fn test_kmi_key_parsing_all_gki_generations() {
    assert_eq!(
        parse_kmi_key("6.6.118-android15-8-gb1422e39c313-abogki552867473-4k").as_deref(),
        Some("6.6-android15-8-4k")
    );
    assert_eq!(
        parse_kmi_key("6.12.69-android16-6-o-gd49c9d7602d2-4k").as_deref(),
        Some("6.12-android16-6-4k")
    );
    assert_eq!(
        parse_kmi_key("6.12.38-android16-5-ga8f88ad96df3-ab13929693-4k").as_deref(),
        Some("6.12-android16-5-4k")
    );
    assert_eq!(
        parse_kmi_key("6.1.141-android14-11-o-g46428f7c0bc7").as_deref(),
        Some("6.1-android14-11-4k")
    );
    assert_eq!(
        parse_kmi_key("6.18.21-android17-5-gf957accaf563-ab15926176-4k").as_deref(),
        Some("6.18-android17-5-4k")
    );
    assert_eq!(
        parse_kmi_key("6.12.69-android16-6-g12345-16k").as_deref(),
        Some("6.12-android16-6-16k")
    );
    assert_eq!(parse_kmi_key("6.6.118-custom-kernel"), None);
}

#[test]
fn test_multi_kmi_ko_routing_and_cross_major_guard() {
    let (base, env) = make_temp_env("ko_routing");
    let ko_dir = env.mod_dir.join("bin/ko");
    fs::create_dir_all(&ko_dir).unwrap();

    let k66 = ko_dir.join("6.6-android15-8-4k.ko");
    let k612 = ko_dir.join("6.12-android16-6-4k.ko");
    fs::write(&k66, b"dummy66").unwrap();
    fs::write(&k612, b"dummy612").unwrap();

    assert_eq!(
        select_ko_for_kernel(&env.mod_dir, "6.6.118-android15-8-gabc-4k"),
        KoSelection::MatchedKmi {
            path: k66,
            kmi: "6.6-android15-8-4k".into()
        }
    );
    assert_eq!(
        select_ko_for_kernel(&env.mod_dir, "6.12.69-android16-6-gdef-4k"),
        KoSelection::MatchedKmi {
            path: k612,
            kmi: "6.12-android16-6-4k".into()
        }
    );
    assert_eq!(
        select_ko_for_kernel(&env.mod_dir, "6.12.38-android16-5-gxyz-4k"),
        KoSelection::NoneAvailable {
            kmi: Some("6.12-android16-5-4k".into())
        }
    );

    // If real built 6.6 cvchg.ko is present in repo, verify cross-major rejection on 6.12
    let repo_ko = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("产物/cvchg/bin/cvchg.ko");
    if repo_ko.is_file() {
        fs::copy(&repo_ko, env.mod_dir.join("bin/cvchg.ko")).unwrap();
        let sel = select_ko_for_kernel(&env.mod_dir, "6.12.69-android16-5-gdef-4k");
        assert!(
            matches!(
                sel,
                KoSelection::MajorMismatch {
                    ref ko_ver,
                    ref kernel_ver,
                    ..
                } if ko_ver == "6.6" && kernel_ver == "6.12"
            ),
            "expected MajorMismatch, got {:?}",
            sel
        );
        let crcs = parse_ko_modversions(&fs::read(&repo_ko).unwrap());
        assert!(
            crcs.iter().any(|(n, c)| n == "module_layout" && *c != 0),
            "expected module_layout CRC from real cvchg.ko"
        );
        assert!(
            crcs.iter().any(|(n, c)| n == "register_kprobe" && *c != 0),
            "expected register_kprobe CRC from real cvchg.ko"
        );
        let syms = find_elf64_defined_symbols(
            &fs::read(&repo_ko).unwrap(),
            &["init_module", "cleanup_module", "nonexistent_symbol_xyz"],
        );
        assert_eq!(
            syms,
            vec![
                ("init_module", true),
                ("cleanup_module", true),
                ("nonexistent_symbol_xyz", false),
            ]
        );
    }
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_device_topology_fv_calibration_and_platform_gate() {
    let (base, env) = make_temp_env("device_topo");

    // 1. Calibrated 2S OnePlus 13
    assert_eq!(lookup_profile("PJZ110").unwrap().cell_series, 2);
    let d_op13 = DevicePolicy::resolve(&env, 0);
    assert_eq!(d_op13.cell_series, CellSeries::S2);
    assert_eq!(d_op13.soc_vendor, SocVendor::Qcom);
    assert_eq!(d_op13.kmi_key, "6.6-android15-8-4k");
    assert!(check_platform_support(&env).is_ok());

    // 2. Unknown 2S Oplus device whose power_supply/battery/voltage_max is live single-cell 4466mV,
    //    but Device Tree `oplus,batt_num` is big-endian 2 -> MUST resolve as 2S via DT!
    fs::write(env.device_model_cache_file(), "hw1:UNKNOWN2S\n").unwrap();
    let _ = fs::remove_file(env.ps_batt_dir.join("voltage_max_design"));
    fs::write(env.ps_batt_dir.join("voltage_max"), "4466000\n").unwrap();
    let dt_chg = env
        .dt_root
        .join("soc/qcom,pmic_glink/qcom,battery_charger");
    fs::create_dir_all(&dt_chg).unwrap();
    fs::write(dt_chg.join("oplus,batt_num"), [0u8, 0, 0, 2]).unwrap();
    assert_eq!(probe_cell_series_from_ps(&env.ps_batt_dir), None);
    assert_eq!(probe_cell_series_from_dt(&env).map(|(n, _)| n), Some(2));
    let d_dt2s = DevicePolicy::resolve(&env, 0);
    assert_eq!(d_dt2s.cell_series, CellSeries::S2);
    assert_eq!(d_dt2s.cell_series_source, "dt");

    // Verify DTBO-calibrated profiles (Qualcomm + MediaTek Dimensity 9300–9600)
    let p_op12 = lookup_profile("PJD110").unwrap();
    assert_eq!((p_op12.cell_series, p_op12.setpoint_mv, p_op12.pps_cap_max_ma), (2, 4470, 3000));
    let p_15t = lookup_profile("PLZ110").unwrap();
    assert_eq!((p_15t.cell_series, p_15t.setpoint_mv, p_15t.pps_no_ladder_clamp_mv), (1, 4550, 4530));
    let p_pad = lookup_profile("OPD2409").unwrap();
    assert_eq!((p_pad.cell_series, p_pad.setpoint_mv), (1, 4485));
    let p_pyb = lookup_profile("PYB110").unwrap();
    assert_eq!((p_pyb.cell_series, p_pyb.setpoint_mv), (2, 4560));

    // MediaTek Dimensity 9300 / 9400 / 9500 / 9600 spot checks
    let p_fx7 = lookup_profile("PHZ110").unwrap();
    assert_eq!((p_fx7.soc_vendor, p_fx7.cell_series, p_fx7.setpoint_mv, p_fx7.pps_cap_max_ma), (SocVendor::Mtk, 2, 4470, 3000));
    let p_ace5u = lookup_profile("PLC110").unwrap();
    assert_eq!((p_ace5u.soc_vendor, p_ace5u.cell_series, p_ace5u.setpoint_mv, p_ace5u.pps_cap_max_ma), (SocVendor::Mtk, 2, 4560, 3000));
    let p_gt7 = lookup_profile("RMX6688").unwrap();
    assert_eq!((p_gt7.soc_vendor, p_gt7.cell_series, p_gt7.setpoint_mv, p_gt7.calibrated), (SocVendor::Mtk, 1, 4550, true));
    let p_fx9p = lookup_profile("PLG110").unwrap();
    assert_eq!((p_fx9p.soc_vendor, p_fx9p.cell_series, p_fx9p.setpoint_mv), (SocVendor::Mtk, 1, 4550));
    let p_ace6u = lookup_profile("PMB110").unwrap();
    assert_eq!((p_ace6u.soc_vendor, p_ace6u.cell_series, p_ace6u.setpoint_mv, p_ace6u.pps_no_ladder_clamp_mv), (SocVendor::Mtk, 2, 4560, 4550));
    let p_fx10pm = lookup_profile("PMX110").unwrap();
    assert_eq!((p_fx10pm.soc_vendor, p_fx10pm.cell_series, p_fx10pm.setpoint_mv, p_fx10pm.pps_no_ladder_clamp_mv), (SocVendor::Mtk, 1, 4550, 4530));

    // Global invariants across all 59 BUILTIN_PROFILES (no duplicate models, valid voltage hierarchy)
    let mut seen_models = std::collections::HashSet::new();
    for p in crate::device::BUILTIN_PROFILES {
        assert!(seen_models.insert(p.model), "duplicate model in BUILTIN_PROFILES: {}", p.model);
        assert!(p.cell_series == 1 || p.cell_series == 2);
        assert!(p.setpoint_mv <= p.volt_max_mv && p.volt_max_mv < p.hard_red_mv && p.hard_red_mv < p.failsafe_mv);
        assert!(p.pps_no_ladder_clamp_mv <= p.pps_setpoint_mv && p.pps_setpoint_mv <= p.setpoint_mv);
        assert!(p.pps_cap_max_ma == 3000 || p.pps_cap_max_ma == 5000);
        assert!(p.calibrated, "all built-in profiles must be DTBO-calibrated: {}", p.model);
    }

    // 3. Unknown 1S Si/C device with DT oplus,batt_num=1 and 4480 mV factory FV
    let _ = fs::remove_file(env.batt_num_cache_file());
    fs::write(env.device_model_cache_file(), "hw1:UNKNOWN1S\n").unwrap();
    fs::write(dt_chg.join("oplus,batt_num"), [0u8, 0, 0, 1]).unwrap();
    fs::write(
        &env.content_file,
        ",385,372,4420,4418,-6800,62,64,1,15,0,3400,10800,64,1,4480,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    let d_1s = DevicePolicy::resolve(&env, 0);
    assert_eq!(d_1s.cell_series, CellSeries::S1);
    assert_eq!(d_1s.cell_series_source, "dt");
    assert_eq!(d_1s.factory_fv, Some(CellMv(4480)));
    assert_eq!(d_1s.pps_no_ladder_clamp, CellMv(4460));

    let conf_1s = render_default_conf_for_policy(&d_1s);
    assert!(conf_1s.contains("SETPOINT=4480\n"));
    // V3.4.0 Wave 2：非 PKR110 走运行时 DT 标定链（上游 54 机型验证），
    // sp <= 4540 时 FAILSAFE 余量 = +20mV（保守上调）。
    assert!(conf_1s.contains("FAILSAFE=4500\n"));

    // Explicit conf override forces 2S
    let d_ov = DevicePolicy::resolve(&env, 2);
    assert_eq!(d_ov.cell_series, CellSeries::S2);
    assert_eq!(d_ov.cell_series_source, "conf");

    // 4. Recon output & WebUI 1S status power calculation
    let (rc, status_out) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    assert!(status_out.contains("CELL_SERIES=1\n"));
    // 1S power = 1 * 4420 * 6800 / 1000 = 30056 mW
    assert!(status_out.contains("PACK_MW=30056\n"));

    let recon_out = run_recon(&env);
    assert!(recon_out.contains("[IDENTITY]"));
    assert!(recon_out.contains("cell_series=1 (source=dt)"));
    assert!(recon_out.contains("dt_oplus_batt_num=1"));
    assert!(recon_out.contains("[GKI_SYMBOL_CRCS]"));

    // 5. Fail-closed when core votables missing
    fs::remove_dir_all(env.vot_dir.join("FV_MAX")).unwrap();
    assert!(check_platform_support(&env).is_err());

    // 6. Android app cgroup detach detection
    assert!(!cgroup_needs_detach("4:freezer:/\n0::/\n"));
    assert!(cgroup_needs_detach(
        "4:freezer:/\n0::/uid_10321/pid_19200\n"
    ));
    assert!(cgroup_needs_detach("4:freezer:/apps/uid_10321\n0::/\n"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_ufcs_ramp_suppresses_low_v_kd_and_mid_coarse() {
    let cfg = Config::default();
    assert_eq!(cfg.ramp_coarse_below_pct, 85);
    let eff = compute_eff_thresholds(&cfg, 15);
    assert_eq!(eff.setpoint, 4560);
    assert_eq!(eff.warn, 4500);

    // 100W UFCS: normal IR voltage jump (+43mV at 4065 -> 4108mV) must NOT be killed to adj=0.
    let mut g = GaugeTracker::default();
    g.update(4065, 2059, 1000);
    g.update(4108, 2793, 2006);
    let mut pid = PidState {
        integral: 200,
        last_error: eff.setpoint - 4065,
        ..PidState::default()
    };
    let out = pid.t_step(
        &cfg, &eff, &g, 15, 2, 4108, 2793, 48, false, true, false, 9100, 9100, 1006, 0, 3108,
        3108,
    );
    assert_eq!(out.adjust, 1);
    assert_eq!(out.target_current, 3608);
    assert!(out.should_write);

    // 以下断言验证“粗调区覆盖到 cap”的旧口径（RAMP_COARSE_BELOW_PCT=100）；
    // 全局默认已改为 V2.4.2 的 85（见上方断言），这里显式设定 100，保留原 8358/2976/3000 断言。
    let cfg100 = Config { ramp_coarse_below_pct: 100, ..Default::default() };
    let eff100 = compute_eff_thresholds(&cfg100, 15);

    // UFCS mid-coarse zone (eff.setpoint - 120 <= vbat < eff.warn): steps by half coarse_ma (+250mA)
    // even when target >= 85% cap (e.g. 8108 -> 8358mA) under normal steady voltage rise (4448 -> 4454mV).
    g.update(4448, 7900, 2500);
    g.update(4454, 8124, 3006);
    pid.last_error = eff100.setpoint - 4448;
    let out_mid = pid.t_step(
        &cfg100, &eff100, &g, 15, 2, 4454, 8124, 49, false, true, false, 9100, 9100, 1000, 0, 8108,
        8108,
    );
    assert_eq!(out_mid.adjust, 1);
    assert_eq!(out_mid.target_current, 8358);
    assert!(out_mid.should_write);

    // Near WARN_ZONE: sharp upward jump whose extrapolation crosses eff.warn (4460 + 45 >= 4500)
    // MUST re-enable full KD braking so overshoot is still prevented.
    g.update(4460, 8400, 4006);
    g.dv_mv = 45;
    pid.last_error = eff100.setpoint - 4415;
    let out_brake = pid.t_step(
        &cfg100, &eff100, &g, 15, 2, 4460, 8400, 50, false, true, false, 9100, 9100, 1000, 0, 8600,
        8600,
    );
    assert_eq!(out_brake.adjust, 0);
    assert_eq!(out_brake.target_current, 8600);

    // 33W UFCS (cap=3000): RAMP_COARSE_BELOW_PCT=100 lets 2476 -> 2976 -> 3000 in 2 ticks.
    let mut g33 = GaugeTracker::default();
    g33.update(3901, 0, 1000);
    g33.update(4079, 2476, 3000);
    let mut pid33 = PidState::default();
    let o1 = pid33.t_step(
        &cfg100, &eff100, &g33, 15, 2, 4079, 2476, 47, false, true, false, 3000, 3000, 1000, 0, 2476,
        2476,
    );
    assert_eq!(o1.target_current, 2976);
    let o2 = pid33.t_step(
        &cfg100, &eff100, &g33, 15, 2, 4082, 2600, 47, false, true, false, 3000, 3000, 1000, 0,
        o1.target_current, o1.target_current,
    );
    assert_eq!(o2.target_current, 3000);
}

#[test]
fn test_pps_low_v_lookahead_hold_and_jitter_immunity() {
    let cfg = Config::default();
    let eff = compute_eff_thresholds(&cfg, 8);
    let mut g = GaugeTracker::default();
    g.update(3925, 171, 1000);
    g.update(3978, 1376, 3000);
    let mut pid = PidState::default();

    // Scheme C+ Zone 1 (< pre_warn = 4435mV, room-temp, non-slow): open CC ramp (pps_env == 0)
    // so screen-on load shunt can never pull PPS_CURR back; coarse step raises 1500 -> 2500mA.
    let env1 = compute_pps_envelope(&eff, &g, 8, 3978, 1376, 43, false, true);
    assert_eq!(env1, 0);
    let o1 = pid.t_step(
        &cfg, &eff, &g, 8, 2, 3978, 1376, 43, false, true, false, 5000, 5000, 1000, env1, 1500,
        1500,
    );
    assert_eq!(o1.target_current, 2500);
    assert!(o1.should_write);

    // Next 1s tick (within PPS_RAMP_SETTLE_MS=2000ms) with minor ibat downward jitter:
    // MUST hold 2500mA with no write so the kernel now_curr==target_curr VBUS stepper settles.
    g.update(3978, 1340, 4000);
    let env_jit = compute_pps_envelope(&eff, &g, 8, 3978, 1340, 43, false, true);
    assert_eq!(env_jit, 0);
    let o_jit = pid.t_step(
        &cfg, &eff, &g, 8, 2, 3978, 1340, 43, false, true, false, 5000, 5000, 1000, env_jit,
        2500, 2500,
    );
    assert_eq!(o_jit.target_current, 2500);
    assert!(!o_jit.should_write);

    // After settle window expires (2s elapsed): raises cleanly by +1000mA -> 3500mA even if
    // ibat is still lagging behind target_current (breaks screen-on shunt deadlock).
    g.update(4015, 1850, 5000);
    let env_climb = compute_pps_envelope(&eff, &g, 8, 4015, 1850, 44, false, true);
    assert_eq!(env_climb, 0);
    let o_next = pid.t_step(
        &cfg, &eff, &g, 8, 2, 4015, 1850, 44, false, true, false, 5000, 5000, 1000, env_climb,
        2500, 2500,
    );
    assert_eq!(o_next.target_current, 3500);
    assert!(o_next.should_write);

    // Thermal ceiling drop during settle hold MUST immediately clamp and write (never delayed by hold).
    g.update(4026, 1950, 6000);
    let o_th = pid.t_step(
        &cfg, &eff, &g, 8, 2, 4026, 1950, 44, false, true, false, 5000, 2200, 1000, 0, 3500,
        3500,
    );
    assert_eq!(o_th.target_current, 2200);
    assert!(o_th.should_write);
    assert_eq!(o_th.win_voter, VoteSource::Thermal);
}

#[test]
fn test_pps_high_soc_slow_mode_and_warn_safety_regression() {
    let cfg = Config::default();
    let eff = compute_eff_thresholds(&cfg, 8);

    // ENGAGE freshness policy: low-V/low-SOC positive current keeps freshness; high-V/high-SOC/0mA clears.
    assert!(!should_conservative_engage(&eff, 3978, 1376, 43, false));
    assert!(should_conservative_engage(&eff, 4224, 0, 80, false));
    assert!(should_conservative_engage(&eff, 4340, 1500, 50, false));
    assert!(should_conservative_engage(&eff, 4100, 1500, 75, false));
    assert!(should_conservative_engage(&eff, 4100, 1500, 40, true));

    // Entering WARN_ZONE (4495mV): ZERO hysteresis, immediately pulls target down to ibat + 250.
    let mut g = GaugeTracker::default();
    g.update(4490, 2700, 1000);
    g.update(4498, 2700, 2000);
    let env_warn = compute_pps_envelope(&eff, &g, 8, 4498, 2700, 70, false, true);
    assert_eq!(env_warn, 2950);
    let mut pid = PidState::default();
    let o_warn = pid.t_step(
        &cfg, &eff, &g, 8, 2, 4498, 2700, 70, false, true, false, 5000, 5000, 1000, env_warn,
        3050, 3050,
    );
    assert_eq!(o_warn.target_current, 2950);
    assert!(o_warn.should_write);

    // Slow-mode (5s gauge): tight +300mA low-V envelope with zero hysteresis.
    g.slow_mode = true;
    let env_slow = compute_pps_envelope(&eff, &g, 8, 4100, 2000, 45, false, true);
    assert_eq!(env_slow, 2300);
    let o_slow = pid.t_step(
        &cfg, &eff, &g, 8, 2, 4100, 2000, 45, false, true, false, 5000, 5000, 1000, env_slow,
        2400, 2400,
    );
    assert_eq!(o_slow.target_current, 2300);
    assert!(o_slow.should_write);
}

#[test]
fn test_v_high_gate_and_ir_drop_collapse_guard() {
    let cfg = Config::default();
    let eff = compute_eff_thresholds(&cfg, 15); // sp=4560, warn=4500

    // Case 1 (GT7 Pro #1): Steady at 4554mV (>= warn), then transient 5V sag + 0mA drop.
    let mut g = GaugeTracker::default();
    g.update(4554, 2766, 1000);
    g.update(4554, 2780, 2000);
    let mut pid = PidState {
        integral: 200,
        last_error: eff.setpoint - 4554,
        ..PidState::default()
    };
    let o0 = pid.t_step(
        &cfg, &eff, &g, 15, 2, 4554, 2780, 57, false, true, false, 10909, 10909, 200, 0, 2955,
        2955,
    );
    assert!(pid.seen_warn_vbat);
    assert!(!pid.ir_drop_hold);
    assert_eq!(o0.target_current, 2955);

    // VBUS drops to 5173mV (v_high_ok=false), vbat=4242, ibat=0: MUST NOT raise and MUST latch ir_drop_hold.
    g.update(4242, 0, 2200);
    assert_eq!(g.dv_mv, -312);
    assert_eq!(g.di_ma, -2780);
    let o1 = pid.t_step(
        &cfg, &eff, &g, 15, 2, 4242, 0, 57, false, false, false, 10909, 10909, 200, 0, 2955,
        2955,
    );
    assert_eq!(o1.adjust, 0);
    assert_eq!(o1.target_current, 2955);
    assert!(pid.ir_drop_hold);

    // Next tick: VBUS back > 6500mV (v_high_ok=true), vbat=4157, ibat=296: coarse +500mA MUST be paused (only +1%).
    g.update(4157, 296, 3200);
    let o2 = pid.t_step(
        &cfg, &eff, &g, 15, 2, 4157, 296, 57, false, true, false, 10909, 10909, 1000, 0, 2955,
        2955,
    );
    assert_eq!(o2.adjust, 1);
    assert_eq!(o2.target_current, 2984);
    assert!(pid.ir_drop_hold);

    // Recovery rebound: vbat jumps 4157 -> 4285 (+128mV) while ir_drop_hold=true: KD braking MUST hold adj=0.
    g.update(4285, 680, 4200);
    let o3 = pid.t_step(
        &cfg, &eff, &g, 15, 2, 4285, 680, 57, false, true, false, 10909, 10909, 1000, 0,
        o2.target_current, o2.target_current,
    );
    assert_eq!(o3.adjust, 0);
    assert_eq!(o3.target_current, 2984);

    // Once vbat climbs back to >= eff.warn (4528mV), ir_drop_hold MUST clear cleanly.
    g.update(4528, 2550, 5200);
    let _ = pid.t_step(
        &cfg, &eff, &g, 15, 2, 4528, 2550, 57, false, true, false, 10909, 10909, 1000, 0,
        o3.target_current, o3.target_current,
    );
    assert!(!pid.ir_drop_hold);

    // Case 2 (OP13 / GT7 Pro #2): High-VBUS IR collapse without VBUS sag (4544 -> 4395, 2661 -> 1709).
    let mut g2 = GaugeTracker::default();
    g2.update(4544, 2661, 1000);
    g2.update(4544, 2661, 1200);
    let mut pid2 = PidState {
        integral: 200,
        last_error: eff.setpoint - 4544,
        seen_warn_vbat: true,
        ..PidState::default()
    };
    g2.update(4395, 1709, 1400);
    assert_eq!(g2.dv_mv, -149);
    assert_eq!(g2.di_ma, -952);
    let r1 = pid2.t_step(
        &cfg, &eff, &g2, 15, 2, 4395, 1709, 70, false, true, false, 9100, 9100, 200, 0, 2833,
        2833,
    );
    assert!(pid2.ir_drop_hold);
    assert_eq!(r1.target_current, 2861); // +1%, NOT +500mA (3333)
    // Same-frame tick 1s later: still held out of coarse mode.
    g2.update(4395, 1709, 2400);
    let r2 = pid2.t_step(
        &cfg, &eff, &g2, 15, 2, 4395, 1709, 70, false, true, false, 9100, 9100, 1000, 0,
        r1.target_current, r1.target_current,
    );
    assert!(pid2.ir_drop_hold);
    assert_eq!(r2.target_current, 2889); // +1%, NOT +500mA (3833)

    // Case 3 (Cold-plug regression check): Never reached eff.warn yet -> even if vbat dips, coarse stays intact.
    let mut g3 = GaugeTracker::default();
    g3.update(4180, 3500, 1000);
    g3.update(4110, 2800, 2000); // dv=-70, di=-700, but seen_warn_vbat=false!
    let mut pid3 = PidState {
        integral: 200,
        last_error: eff.setpoint - 4180,
        ..PidState::default()
    };
    let c1 = pid3.t_step(
        &cfg, &eff, &g3, 15, 2, 4110, 2800, 45, false, true, false, 9100, 9100, 1000, 0, 3500,
        3500,
    );
    assert!(!pid3.seen_warn_vbat);
    assert!(!pid3.ir_drop_hold);
    assert_eq!(c1.target_current, 4000); // full +500mA coarse ramp preserved
}

#[test]
fn test_timer_reset_clears_ir_drop_and_resyncs_gauge() {
    let cfg = Config::default();
    let eff = compute_eff_thresholds(&cfg, 15); // sp=4560, warn=4500

    // Session already touched eff.warn (4505mV), then throttled to 4450mV/7200mA and ran TIMER_RESET.
    let mut g = GaugeTracker {
        engage_ms: 1000,
        ..GaugeTracker::default()
    };
    g.update(4505, 9000, 10_000);
    g.update(4450, 7200, 11_000);
    assert!(g.seen_fresh);
    assert!(!g.slow_mode);

    let mut pid = PidState {
        integral: 200,
        last_error: eff.setpoint - 4450,
        seen_warn_vbat: true,
        ir_drop_hold: true,
        ..PidState::default()
    };

    // 6s later, TIMER_RESET finishes at vbat=4005mV, ibat=0mA (re-negotiated to 8.16V).
    let now_end = 17_000;
    g.resync_baseline(4005, 0, now_end);
    pid.reset_after_timer_reset(&eff, CellMv(4005), now_end);

    assert!(g.seen_fresh);
    assert!(!g.stale);
    assert!(!g.slow_mode);
    assert!(!pid.seen_warn_vbat);
    assert!(!pid.ir_drop_hold);
    assert_eq!(pid.last_error, eff.setpoint - 4005);

    // Next loop tick (1s later): vbat climbs 4005 -> 4042, ibat 0 -> 1279.
    // Must NOT trigger false slow_mode or false ir_drop_hold, and coarse ramp remains available.
    g.update(4042, 1279, now_end + 1000);
    assert!(!g.slow_mode);
    assert_eq!(g.dv_mv, 37);
    assert_eq!(g.di_ma, 1279);
    let out = pid.t_step(
        &cfg, &eff, &g, 15, 2, 4042, 1279, 54, false, true, false, 9100, 9100, 1000, 0, 6500,
        -1,
    );
    assert!(!pid.ir_drop_hold);
    assert_eq!(out.adjust, 1);
    assert_eq!(out.target_current, 7000); // full +500mA coarse ramp intact
    assert!(out.should_write);
}

#[test]
fn test_1s_ibat_to_ibus_scaling_and_guardrails() {
    // 1S high-V 2:1 CP halves cell current; 1S low-V 5V buck and all 2S keep 1:1.
    assert_eq!(ibat_to_ibus_ma(14600, 1, true), 7300);
    assert_eq!(ibat_to_ibus_ma(2100, 1, false), 2100);
    assert_eq!(ibat_to_ibus_ma(9100, 2, true), 9100);
    assert_eq!(ibat_to_ibus_ma(2100, 2, false), 2100);
    assert_eq!(ibat_to_ibus_ma(-900, 1, true), -450);
    assert_eq!(ibat_to_ibus_ma(-500, 1, true), -250);

    // 1S PPS envelope uses IBUS-scaled current (6000mA cell = 3000mA IBUS -> warn env = 3250mA, not 6250mA).
    let cfg = Config::default();
    let eff_pps = compute_eff_thresholds(&cfg, 8);
    let mut g_pps = GaugeTracker::default();
    g_pps.update(4490, 6000, 1000);
    g_pps.update(4498, 6000, 2000);
    let ibus = ibat_to_ibus_ma(6000, 1, true);
    assert_eq!(ibus, 3000);
    let env_1s = compute_pps_envelope(&eff_pps, &g_pps, 8, 4498, ibus, 70, false, true);
    assert_eq!(env_1s, 3250);

    // 1S UFCS IR-drop threshold scales with 2:1 CP:
    // -500mA cell drop (-250mA IBUS) does NOT latch ir_drop_hold; -900mA cell drop (-450mA IBUS) DOES latch.
    let eff_ufcs = compute_eff_thresholds(&cfg, 15);
    let mut g1 = GaugeTracker::default();
    g1.update(4540, 14000, 1000);
    g1.update(4470, 13500, 2000); // dv=-70, cell di=-500 -> di_ibus=-250 (> -400)
    let mut pid1 = PidState {
        integral: 200,
        last_error: eff_ufcs.setpoint - 4540,
        seen_warn_vbat: true,
        ..PidState::default()
    };
    let _ = pid1.t_step(
        &cfg,
        &eff_ufcs,
        &g1,
        15,
        1,
        4470,
        ibat_to_ibus_ma(13500, 1, true),
        65,
        false,
        true,
        false,
        7300,
        7300,
        1000,
        0,
        7000,
        7000,
    );
    assert!(!pid1.ir_drop_hold);

    g1.update(4540, 14000, 3000);
    g1.update(4450, 13100, 4000); // dv=-90, cell di=-900 -> di_ibus=-450 (<= -400)
    let r_1s = pid1.t_step(
        &cfg,
        &eff_ufcs,
        &g1,
        15,
        1,
        4450,
        ibat_to_ibus_ma(13100, 1, true),
        65,
        false,
        true,
        false,
        7300,
        7300,
        1000,
        0,
        7000,
        7000,
    );
    assert!(pid1.ir_drop_hold);
    assert_eq!(r_1s.target_current, 7070); // +1%, coarse paused
}

#[test]
fn test_units_strong_types_and_cell_series_math() {
    assert_eq!(std::mem::size_of::<CellMv>(), std::mem::size_of::<i64>());
    assert_eq!(std::mem::size_of::<CellMa>(), std::mem::size_of::<i64>());
    assert_eq!(std::mem::size_of::<BusMa>(), std::mem::size_of::<i64>());
    assert_eq!(std::mem::size_of::<Temp01C>(), std::mem::size_of::<i64>());

    assert_eq!(CellSeries::from_u8(1), Some(CellSeries::S1));
    assert_eq!(CellSeries::from_u8(2), Some(CellSeries::S2));
    assert_eq!(CellSeries::from_u8(0), None);
    assert_eq!(CellSeries::S1.as_u8(), 1);
    assert_eq!(CellSeries::S2.as_u8(), 2);
    assert_eq!(CellSeries::S1.as_str(), "1S");
    assert_eq!(CellSeries::S2.as_str(), "2S");

    // 1S high-V 2:1 CP halves cell current; 1S 5V buck and all 2S keep 1:1.
    assert_eq!(
        CellSeries::S1.cell_to_bus(CellMa(14600), true),
        BusMa(7300)
    );
    assert_eq!(
        CellSeries::S1.cell_to_bus(CellMa(2100), false),
        BusMa(2100)
    );
    assert_eq!(
        CellSeries::S2.cell_to_bus(CellMa(9100), true),
        BusMa(9100)
    );
    assert_eq!(
        CellSeries::S1.cell_to_bus(CellMa(-900), true),
        BusMa(-450)
    );

    // Pack power: 2S = 60112 mW, 1S = 30056 mW
    assert_eq!(
        CellSeries::S2.pack_mw(CellMv(4420), CellMa(6800)),
        60112
    );
    assert_eq!(
        CellSeries::S1.pack_mw(CellMv(4420), CellMa(6800)),
        30056
    );
}

#[test]
fn test_platform_caps_and_missing_disable_degradation() {
    let (base, env) = make_temp_env("caps");

    let full = PlatformCaps::probe(&env);
    assert!(full.is_supported());
    assert!(full.has_ufcs_curr && full.has_pps_curr);
    assert!(full.has_ufcs_disable && full.has_vooc_disable && full.has_pps_disable);
    assert!(full.has_fv_max && full.has_cool_down && full.has_gauge_update && full.has_chg_disable);
    assert!(full.has_plc_force_buck && full.has_shell_back_tz);
    assert!(full.supports_proto(15));
    assert!(full.supports_proto(8));
    assert!(!full.supports_proto(14));
    assert_eq!(
        full.disable_mode_for("UFCS_DISABLE"),
        ProtoDisableMode::Controllable
    );
    assert_eq!(
        full.disable_mode_for("VOOC_DISABLE"),
        ProtoDisableMode::Controllable
    );
    assert_eq!(
        full.disable_mode_for("PPS_DISABLE"),
        ProtoDisableMode::Controllable
    );

    // Single-protocol trimmed device: PPS-only, missing UFCS_CURR/UFCS_DISABLE/PLC_FORCE_BUCK/shell_back
    fs::remove_dir_all(env.vot_dir.join("UFCS_CURR")).unwrap();
    fs::remove_dir_all(env.vot_dir.join("UFCS_DISABLE")).unwrap();
    fs::remove_dir_all(env.vot_dir.join("PLC_FORCE_BUCK")).unwrap();
    fs::remove_dir_all(env.thermal_root.join("thermal_zone42")).unwrap();
    let _ = fs::remove_file(env.shell_back_cache_file());
    let trimmed = PlatformCaps::probe(&env);
    assert!(trimmed.is_supported());
    assert!(!trimmed.supports_proto(15));
    assert!(trimmed.supports_proto(8));
    assert_eq!(
        trimmed.disable_mode_for("UFCS_DISABLE"),
        ProtoDisableMode::StockOnlySkip
    );
    assert_eq!(
        trimmed.disable_mode_for("PPS_DISABLE"),
        ProtoDisableMode::Controllable
    );
    assert!(!trimmed.has_plc_force_buck);
    assert!(!trimmed.has_shell_back_tz);

    // Fail-closed: missing CHG_DISABLE must reject platform support (required for FAILSAFE latch).
    fs::remove_dir_all(env.vot_dir.join("CHG_DISABLE")).unwrap();
    let no_chg_dis = PlatformCaps::probe(&env);
    assert!(!no_chg_dis.is_supported());
    assert!(check_platform_support(&env).is_err());

    // Restore CHG_DISABLE, remove PPS_CURR as well -> no supported protocol -> unsupported.
    fs::create_dir_all(env.vot_dir.join("CHG_DISABLE")).unwrap();
    fs::remove_dir_all(env.vot_dir.join("PPS_CURR")).unwrap();
    assert!(!PlatformCaps::probe(&env).is_supported());

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_device_policy_invariants_and_lookup_boundaries() {
    // 1. Controlled profile lookup boundaries (reject unbounded alphanumeric prefix collisions).
    assert_eq!(lookup_profile("PJZ110").map(|p| p.model), Some("PJZ110"));
    assert_eq!(lookup_profile("pjz110").map(|p| p.model), Some("PJZ110"));
    assert_eq!(lookup_profile("PJZ110-CN").map(|p| p.model), Some("PJZ110"));
    assert_eq!(lookup_profile("CPH2653_EEA").map(|p| p.model), Some("CPH2653"));
    assert_eq!(lookup_profile("PJZ110 (CN)").map(|p| p.model), Some("PJZ110"));
    assert_eq!(lookup_profile("PJZ1100"), None);
    assert_eq!(lookup_profile("PJZ110A"), None);
    assert_eq!(lookup_profile("UNKNOWN"), None);
    assert_eq!(lookup_profile(""), None);

    // 2. Global invariants across all 59 BUILTIN_PROFILES -> DevicePolicy
    let mt6993_500 = ["PLG110", "PLG120", "PLJ110", "PME110", "PMB110"];
    for p in crate::device::BUILTIN_PROFILES {
        let (base, env) = make_temp_env(&format!("pol_{}", p.model));
        fs::write(env.device_model_cache_file(), format!("hw1:{}\n", p.model)).unwrap();
        let pol = DevicePolicy::resolve(&env, 0);
        assert!(
            pol.is_valid_voltage_hierarchy(),
            "invalid voltage hierarchy for {}",
            p.model
        );
        assert_eq!(pol.cell_series.as_u8(), p.cell_series);
        assert_eq!(pol.fv_default, CellMv(p.fv_default_mv));
        assert_eq!(pol.pps_no_ladder_clamp, CellMv(p.pps_no_ladder_clamp_mv));
        assert_eq!(pol.ufcs_no_ladder_clamp, CellMv(p.ufcs_no_ladder_clamp_mv));
        if mt6993_500.contains(&p.model) {
            assert_eq!(pol.over_high_temp, Temp01C(500), "model={}", p.model);
            assert_eq!(pol.warm_target_temp, Temp01C(495), "model={}", p.model);
            assert_eq!(
                pol.default_engage_max_temp_01c(),
                Temp01C(495),
                "model={}",
                p.model
            );
            assert_eq!(
                pol.default_engage_resume_temp_01c(),
                Temp01C(475),
                "model={}",
                p.model
            );
        } else {
            assert_eq!(pol.over_high_temp, Temp01C(510), "model={}", p.model);
            assert_eq!(pol.warm_target_temp, Temp01C(495), "model={}", p.model);
            assert_eq!(
                pol.default_engage_max_temp_01c(),
                Temp01C(495),
                "model={}",
                p.model
            );
            assert_eq!(
                pol.default_engage_resume_temp_01c(),
                Temp01C(475),
                "model={}",
                p.model
            );
        }
        let _ = fs::remove_dir_all(&base);
    }

    // 3. Unknown device without cache/env/factory_fv: returns "UNKNOWN", writes NO dirty cache,
    //    and derives conservative 4450mV policy (never blindly assumes 4560mV).
    let (base, env) = make_temp_env("pol_unknown");
    let _ = fs::remove_file(env.device_model_cache_file());
    let _ = fs::remove_file(&env.content_file);
    let _ = fs::remove_file(env.ps_batt_dir.join("voltage_max_design"));
    if std::env::var("CVCHG_DEVICE_MODEL").is_err()
        && !std::path::Path::new("/system/bin/getprop").exists()
    {
        assert_eq!(get_device_model(&env), "UNKNOWN");
        assert!(
            !env.device_model_cache_file().exists(),
            "UNKNOWN fallback must never poison .device_model cache"
        );
    }
    let pol_unk = DevicePolicy::resolve(&env, 0);
    assert!(pol_unk.profile.is_none());
    assert_eq!(pol_unk.fv_default, CellMv(4450));
    assert_eq!(pol_unk.setpoint, CellMv(4450));
    assert_eq!(pol_unk.pps_setpoint, CellMv(4440));
    assert_eq!(pol_unk.pps_no_ladder_clamp, CellMv(4430));
    assert!(pol_unk.is_valid_voltage_hierarchy());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_sysenv_reprobe_candidates_respects_overrides() {
    let (base, mut env) = make_temp_env("reprobe");
    let batt0 = base.join("late_batt0");
    let batt1 = base.join("late_batt1");
    let adp0 = base.join("late_adp0");
    let adp1 = base.join("late_adp1");
    let cpa0 = base.join("late_cpa0");
    let cpa1 = base.join("late_cpa1");
    let usb0 = base.join("late_usb0");
    let usb1 = base.join("late_usb1");
    let plc0 = base.join("late_plc0");
    let plc1 = base.join("late_plc1");
    let dt0 = base.join("late_dt0");
    let dt1 = base.join("late_dt1");

    // Simulate early boot: none of the late candidate paths exist yet; fields start at cand0.
    env.batt_dir = batt0.clone();
    env.mmi_file = batt0.join("mmi_charging_enable");
    env.head_file = batt0.join("battery_log_head");
    env.content_file = batt0.join("battery_log_content");
    env.adp_file = adp0.clone();
    env.cpa_file = cpa0.clone();
    env.usb_online_file = usb0.clone();
    env.plc_file = plc0.clone();
    env.dt_root = dt0.clone();

    // Mark ONLY adp_file and mmi_file as explicitly overridden by env vars.
    env.env_overrides = SysEnvOverrides {
        adp_file: true,
        mmi_file: true,
        ..SysEnvOverrides::default()
    };
    let pinned_mmi = base.join("explicit_mmi");
    env.mmi_file = pinned_mmi.clone();

    // Drivers come online on candidate[1] paths.
    fs::create_dir_all(&batt1).unwrap();
    fs::write(&adp1, "100000\n").unwrap();
    fs::write(&cpa1, "100000\n").unwrap();
    fs::write(&usb1, "1\n").unwrap();
    fs::write(&plc1, "status=2\n").unwrap();
    fs::create_dir_all(&dt1).unwrap();

    env.reprobe_candidates_from(
        &[&batt0, &batt1],
        &[&adp0, &adp1],
        &[&cpa0, &cpa1],
        &[&usb0, &usb1],
        &[&plc0, &plc1],
        &[&dt0, &dt1],
    );

    // Non-overridden fields switch to cand1 and cascade batt_dir -> head/content.
    assert_eq!(env.batt_dir, batt1);
    assert_eq!(env.head_file, batt1.join("battery_log_head"));
    assert_eq!(env.content_file, batt1.join("battery_log_content"));
    assert_eq!(env.cpa_file, cpa1);
    assert_eq!(env.usb_online_file, usb1);
    assert_eq!(env.plc_file, plc1);
    assert_eq!(env.dt_root, dt1);

    // Explicitly overridden fields MUST stay pinned.
    assert_eq!(env.adp_file, adp0);
    assert_eq!(env.mmi_file, pinned_mmi);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_op13_pjz110_snapshot_zero_regression() {
    let (base, env) = make_temp_env("op13_snapshot");

    // 1. Policy snapshot for OnePlus 13 (PJZ110)
    let pol = DevicePolicy::resolve(&env, 0);
    assert_eq!(pol.model, "PJZ110");
    assert_eq!(pol.soc_vendor, SocVendor::Qcom);
    assert_eq!(pol.cell_series, CellSeries::S2);
    assert_eq!(pol.cell_series_source, "profile");
    assert_eq!(pol.kmi_key, "6.6-android15-8-4k");
    assert_eq!(pol.profile_label, "PJZ110 (calibrated)");
    assert_eq!(pol.fv_default, CellMv(4560));
    assert_eq!(pol.setpoint, CellMv(4560));
    assert_eq!(pol.pps_setpoint, CellMv(4550));
    assert_eq!(pol.pps_no_ladder_clamp, CellMv(4480));
    assert_eq!(pol.ufcs_no_ladder_clamp, CellMv(4480));
    assert_eq!(pol.warn_zone, CellMv(4500));
    assert_eq!(pol.stop_zone, CellMv(4530));
    assert_eq!(pol.volt_max, CellMv(4565));
    assert_eq!(pol.hard_red, CellMv(4570));
    assert_eq!(pol.failsafe, CellMv(4575));
    assert_eq!(pol.failsafe_recover, CellMv(4200));
    assert_eq!(pol.ufcs_cap_max, BusMa(9100));
    assert_eq!(pol.pps_cap_max, BusMa(5000));
    assert_eq!(pol.vooc_max_w, 100);
    assert!(!pol.ufcs_below_svooc());
    assert_eq!(pol.over_high_temp, Temp01C(510));
    assert_eq!(pol.warm_target_temp, Temp01C(495));
    assert_eq!(pol.default_engage_max_temp_01c(), Temp01C(495));
    assert_eq!(pol.default_engage_resume_temp_01c(), Temp01C(475));
    assert!(pol.is_valid_voltage_hierarchy());

    // 2. Config default & validation snapshot for OnePlus 13 (PJZ110)
    let cfg = Config::parse_file(&env.conf_path);
    assert_eq!(cfg, Config::default());
    assert!(cfg.validate().is_ok());
    assert_eq!(
        cfg.emit_cfg_kv(),
        concat!(
            "CFG_THERMAL_TARGET=495\n",
            "CFG_DERATE_FLOOR_MA=910\n",
            "CFG_SHELL_TEMP_INJECT=1\n",
            "CFG_SHELL_TEMP_INJECT_VAL=360\n",
            "CFG_BYPASS_FORCE_BUCK=0\n",
            "CFG_ENGAGE_MAX_TEMP=495\n",
            "CFG_ENGAGE_RESUME_TEMP=475\n",
            "CFG_UFCS_ENABLE=1\n",
            "CFG_VOOC_ENABLE=1\n",
            "CFG_PPS_ENABLE=1\n",
            "CFG_SVOOC_CV_ENABLE=1\n",
            "CFG_FULL_HOOK_ENABLE=1\n",
            "CFG_LADDER_HOOK_ENABLE=1\n",
            "CFG_UFCS_CAP_MAX=9100\n",
            "CFG_PPS_CAP_MAX=5000\n",
            "CFG_SVOOC_CAP_MAX=9100\n",
            "CFG_SOC_CV_ONLY=85\n",
            "CFG_VBAT_CV_ONLY=4560\n",
            "CFG_SETPOINT=4560\n",
            "CFG_PPS_SETPOINT=4550\n",
            "CFG_VOLT_MAX=4565\n",
            "CFG_WARN_ZONE=4500\n",
            "CFG_STOP_ZONE=4530\n",
            "CFG_HARD_RED=4570\n",
            "CFG_FAILSAFE=4575\n",
            "CFG_FAILSAFE_HOLD_TICKS=3\n",
            "CFG_FAILSAFE_RECOVER_MV=4200\n",
            "CFG_FV_TARGET=4560\n",
            "CFG_TIMER_RESET_ENABLE=1\n",
            "CFG_TIMER_RESET_INTERVAL=180\n",
            "CFG_TIMER_RESET_SOC=80\n",
            "CFG_TIMER_RESET_MAX=8\n",
            "CFG_TIMER_RESET_PULSE_MS=2000\n",
            "CFG_TIMER_RESET_VBAT_MARGIN=25\n",
            "CFG_MAX_REENGAGE=3\n",
            "CFG_KP=2\n",
            "CFG_KI=1\n",
            "CFG_KD=6\n",
            "CFG_TERM_CURR=1100\n",
            "CFG_TERM_SOC=100\n",
            "CFG_TERM_COUNT=3\n",
            "CFG_FULL_HOOK_MAX_TEMP=495\n",
            "CFG_LADDER_MV_MARGIN=15\n",
            "CFG_RAMP_COARSE_MA=500\n",
            "CFG_RAMP_COARSE_BELOW_PCT=85\n",
            "CFG_GAUGE_RATE=1000\n",
            "CFG_VOTABLE_DIV=1\n",
            "CFG_CELL_SERIES=0\n",
            "CFG_PPS_5A_ENABLE=1\n",
            "CFG_PPS_55W_KO_ENABLE=1\n",
            "CFG_BRIGHT_SCREEN_CAP_ENABLE=1\n",
            "CFG_BRIGHT_SCREEN_CAP_MAX=8000\n",
            "CFG_SCREEN_OFF_CAP_MAX=13700\n",
            "CFG_SHUTDOWN_ENABLE=0\n",
            "CFG_SHUTDOWN_TERM_ENABLE=0\n",
            "CFG_SHUTDOWN_VOLTAGE=0\n",
            "CFG_GAUGE_SHUTDOWN_VOLTAGE=2800\n",
            "CFG_GAUGE_TERM_VOLTAGE=2800\n",
            "CFG_LOW_BATT_HOLD_ENABLE=0\n",
            "CFG_TOUCH_ENABLE=0\n",
            "CFG_TOUCH_RATE=360\n",
            "CFG_TOUCH_AUTO_SWITCH=0\n",
            "CFG_TOUCH_RATE_GLOBAL=0\n",
            "CFG_MEDIA_VOLUME_STEPS=30\n",
            "CFG_ZRAM_ENABLE=0\n",
            "CFG_ZRAM_SIZE_MB=16384\n",
            "CFG_DISPLAY_OC_RESTORE_ENABLE=0\n",
            "CFG_DISPLAY_OC_TARGET_HZ=0\n",
            "CFG_DISPLAY_OC_STEP_HZ=130\n",
            "CFG_DISPLAY_OC_DELAY_MS=800\n",
            "CFG_DISPLAY_OC_STEP_GAP_MS=200\n",
            "CFG_CHARGE_LIMIT_ENABLE=0\n",
            "CFG_CHARGE_LIMIT_SOC=85\n",
            "CFG_CHARGE_LIMIT_HYST=3\n",
            "CFG_NIGHT_MODE_ENABLE=0\n",
            "CFG_NIGHT_THERMAL_TARGET=380\n",
            "CFG_NIGHT_CAP_MAX=0\n",
            "CFG_NIGHT_HOLD_SOC=0\n",
            "CFG_APP_CHARGE_ENABLE=0\n",
            "CFG_APP_CHARGE_GENTLE_THERMAL=390\n",
            "CFG_APP_CHARGE_CAP_MA=3000\n",
            "CFG_APP_CHARGE_BYPASS_MIN_SOC=20\n",
            "CFG_CHARGE_ENABLE=1\n",
            "CFG_PD_WIRED_BOOST_ENABLE=0\n",
            "CFG_PD_WIRED_ICL_MA=2200\n",
            "CFG_PD_WIRED_FCC_MA=2200\n",
            "CFG_CSV_MAX_FILES=60\n",
            "CFG_LOG_BUDGET_MB=20\n",
            "CFG_LOW_BATT_HOLD_MODE=native\n",
            "CFG_ZRAM_ALGO=zstd\n",
            "CFG_DISPLAY_OC_TRIGGER=unlock\n",
            "CFG_CHARGE_LIMIT_MODE=plc_or_suspend\n",
            "CFG_NIGHT_START_HM=23:00\n",
            "CFG_NIGHT_END_HM=07:00\n",
        )
    );

    let mut bad_fv = cfg.clone();
    bad_fv.fv_target = 4550;
    assert_eq!(bad_fv.validate().unwrap_err().code, "fv_lt_setpoint");

    let mut bad_temp = cfg.clone();
    bad_temp.engage_resume_temp = 500;
    assert_eq!(bad_temp.validate().unwrap_err().code, "invalid_temp_bounds");

    // 3. Exact `webui status` snapshot for OnePlus 13 (PJZ110)
    let (rc, status) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    let expected_prefix = concat!(
        "RESULT=ok\n",
        "MOD_VERSION=v2.1.0\n",
        "DEVICE_MODEL=PJZ110\n",
        "CELL_SERIES=2\n",
        "SOC_VENDOR=qcom\n",
        "KMI_KEY=6.6-android15-8-4k\n",
        "PROFILE_MATCH=PJZ110 (calibrated)\n",
        "BATT_LOG_OK=1\n",
        "MOD_DISABLED=0\n",
        "SVC_PID=0\n",
        "ZW_PID=0\n",
        "CW_PID=0\n",
        "CTL_PHASE=stopped\n",
        "HT_HOLD=0\n",
        "PLC_BYPASS=0\n",
        "PLC_STATUS=2\n",
        "HOOK_LOADED=1\n",
        "FULL_HOOK=0\n",
        "LADDER_HOOK=0\n",
        "WARM_HOOK=0\n",
        "PDO_HOOK=0\n",
        "PPS_UNLOCK_55W=0\n",
        "SVOOC_FULL_HOOK=0\n",
        "SVOOC_WARM_HOOK=0\n",
        "SVOOC_IBUS_MA=0\n",
        "SVOOC_INIT_CAP_MA=0\n",
        "PUC_STAT=10 2 1 0 1 888 0 0\n",
        "FULL_STAT=50 3 1\n",
        "WARM_STAT=1 1 1 440 1 0 0 0 20 2 0\n",
        "PDO_STAT=1 456 24 0 10880 1 0 0 0\n",
        "SVOOC_STAT=\n",
        "TFG_STAT=\n",
        "PPS_UNLOCK_STAT=\n",
        "SVOOC_CANARY=0\n",
        "PPS_55W_KO_BACKEND=upstream_hook_g\n",
        "PPS_55W_KO_ACTIVE=0\n",
        "PUC_PATCHED=2\n",
        "PUC_SKIPPED=0\n",
        "VBAT_MV=4420\n",
        "IBAT_MA=-6800\n",
        "PACK_MW=60112\n",
        "UI_SOC=64\n",
        "BATT_SOC=62\n",
        "BATT_TEMP=385\n",
        "SHELL_TEMP=372\n",
        "WIRED_ONLINE=1\n",
        "CHARGE_TYPE=15\n",
        "VBUS_MV=10800\n",
        "BATT_RM=3800\n",
        "BATT_FCC=5900\n",
        "BATT_REAL_FCC=5900\n",
        "BATT_REAL_FCC_SRC=display\n",
        "BATT_SOH=98\n",
        "BATT_CYCLE=\n",
        "DEEP_DISCHG_COUNTS=\n",
        "ADAPTER_POWER=100000\n",
        "DYN_CAP=9100\n",
        "DYN_CEILING=\n",
        "THERMAL_PRED=\n",
        "UFCS_DIS_ACTIVE=0\n",
        "UFCS_DIS_VAL=0\n",
        "VOOC_DIS_ACTIVE=0\n",
        "VOOC_DIS_VAL=0\n",
        "PPS_DIS_ACTIVE=0\n",
        "PPS_DIS_VAL=0\n",
        "LAST_TARGET_MA=0\n",
        "TIMER_COUNT=0\n",
        "DROP_COUNT=0\n",
        "PROTO_REPLUG_MASK=0\n",
        "SHELL_INJECT_NODE_OK=1\n",
        "SHELL_INJECT_ACTIVE=0\n",
        "SHELL_INJECT_STATE=standby\n",
        "SHELL_INJECT_GATE_TEMP=370\n",
        "PLC_FORCE_BUCK_NODE_OK=1\n",
        "PLC_FORCE_BUCK_ACTIVE=0\n",
    );
    let expected_suffix = concat!(
        "POLICY_FV_DEFAULT=4560\n",
        "POLICY_PPS_CLAMP_MV=4480\n",
        "POLICY_PPS_VALIDATE_MAX_MV=4490\n",
        "POLICY_UFCS_CAP_MAX=9100\n",
        "POLICY_UFCS_MAX_W=100\n",
        "POLICY_SVOOC_MAX_W=100\n",
        "POLICY_UFCS_LT_SVOOC=0\n",
        "POLICY_PPS_CAP_MAX=5000\n",
        "POLICY_PPS_55W_UNLOCKABLE=0\n",
        "POLICY_PPS_CP_MAX_MA=0\n",
        "POLICY_PPS_IBAT_TARGET_MA=6400\n",
        "POLICY_SVOOC_CAP_MAX=9100\n",
        "POLICY_WARM_TARGET=495\n",
        "POLICY_OVER_HIGH=510\n",
        "POLICY_ENGAGE_MAX_TEMP=495\n",
        "POLICY_TERM_CURR_SCOPE=bus_11v\n",
        "CAPS_UFCS=1\n",
        "CAPS_PPS=1\n",
        "CAPS_VOOC_CURR=0\n",
        "CAPS_AP_VOOCPHY=0\n",
        "CAPS_ADSP_VOOC_ASSIST=0\n",
        "CAPS_UFCS_DISABLE=1\n",
        "CAPS_VOOC_DISABLE=1\n",
        "CAPS_PPS_DISABLE=1\n",
        "CAPS_SHELL_INJECT=1\n",
        "CAPS_PLC_BUCK=1\n",
    );
    let expected_full = format!("{}{}{}", expected_prefix, cfg.emit_cfg_kv(), expected_suffix);
    assert!(
        status.starts_with(expected_full.as_str()),
        "status prefix regression:\n{}",
        status
    );
    let tail = &status[expected_full.len()..];
    for k in [
        "CFG_CAP_MAX",
        "KO_FALLBACK",
        "EFF_THERMAL_TARGET",
        "EFF_SETPOINT",
        "EFF_PPS_SETPOINT",
        "EFF_FV_TARGET",
        "EFF_SHUTDOWN_VOLTAGE",
        "EFF_GAUGE_TERM_VOLTAGE",
        "EFF_SHUTDOWN_ENABLE",
        "PPS_5A_ENABLE",
        "PPS_CAP_EFF",
        "HEALTH_CYCLE",
        "HEALTH_SOH",
        "HEALTH_RM",
        "HEALTH_FCC",
        "HEALTH_VDIFF",
        "HEALTH_MANU",
        "HEALTH_NOTIFY",
        "HEALTH_TTF",
        "RUN_MODE",
        "RUN_MODE_REASON",
        "WATCHDOG_ACTIVE",
        "PROT_FAILSAFE_COUNT",
        "PROT_DROP_COUNT",
        "PROT_LAST_EVENT",
        "LIMIT_CODE",
        "LIMIT_LEVEL",
        "LIMIT_TEXT",
        "LIMIT_VOTER",
        "LIMIT_VAL_MA",
        "DTBO_PPS_5A",
        "DTBO_PPS_MA",
        "DTBO_UFCS_7A",
        "DTBO_OC_HZ",
        "DTBO_TOOL_INSTALLED",
        "OTA_ALERT",
        "OTA_PREV_BUILD",
        "OTA_CUR_BUILD",
        "OTA_PREV_KERNEL",
        "OTA_CUR_KERNEL",
        "OTA_KO_STATUS",
        "OTA_DTBO_REVERTED",
        "OTA_SUPER_PS_WARN",
        "TOUCH_AVAILABLE",
        "TOUCH_ENABLED",
        "TOUCH_RATE",
        "TOUCH_APPLIED",
        "TOUCH_LOOP_PID",
        "TOUCH_NOTE",
        "TOUCH_OVERLAY_STATE",
        "MEDIA_VOLUME_ACTIVE",
        "MEDIA_VOLUME_RAW",
        "MEDIA_VOLUME_PROP_MANAGED",
        "ZRAM_SUPPORTED",
        "ZRAM_ACTIVE",
        "ZRAM_SIZE_ACTIVE_MB",
        "ZRAM_ALGO_ACTIVE",
        "ZRAM_AVAILABLE_ALGOS",
        "ZRAM_MANAGED",
        "SUPER_PS_NATIVE_APPLIED",
        "SUPER_PS_BACKUP_EXISTS",
        "LOW_BATT_PID",
        "CSV_SESSIONS",
        "TFG_TEMP",
        "BYPASS_FORCE_BUCK",
        "KMI_STATUS",
        "HOOK_FAIL_REASON",
    ] {
        assert!(tail.contains(&format!("{}=", k)), "status tail missing {}:\n{}", k, tail);
    }
    for line in [
        "CFG_CAP_MAX=9100",
        "KO_FALLBACK=0",
        "EFF_THERMAL_TARGET=495",
        "EFF_SETPOINT=4560",
        "EFF_PPS_SETPOINT=4550",
        "EFF_FV_TARGET=4560",
        "EFF_SHUTDOWN_VOLTAGE=2800",
        "EFF_GAUGE_TERM_VOLTAGE=2800",
        "EFF_SHUTDOWN_ENABLE=0",
        "PPS_5A_ENABLE=1",
        "RUN_MODE=ko_ready",
        "LIMIT_CODE=stock_auto",
        "LIMIT_LEVEL=info",
        "DTBO_PPS_5A=unknown",
        "OTA_ALERT=0",
        "CSV_SESSIONS=0",
        "TFG_TEMP=-1",
        "BYPASS_FORCE_BUCK=0",
        "KMI_STATUS=ok",
        "HOOK_FAIL_REASON=none",
    ] {
        assert!(
            tail.contains(&format!("{}\n", line)),
            "status tail missing deterministic line {}:\n{}",
            line,
            tail
        );
    }

    // 4. Unified template & check-conf pass cleanly on OP13
    let raw_conf = fs::read_to_string(&env.conf_path).unwrap();
    assert!(raw_conf.contains("# ---- 智能温控"));
    assert!(raw_conf.contains("FULL_HOOK_ENABLE=1\n"));
    assert!(raw_conf.contains("LADDER_HOOK_ENABLE=1\n"));
    let (chk_rc, chk_out) = check_conf_file(&env);
    assert_eq!(chk_rc, 0, "expected clean OP13 check-conf, got: {}", chk_out);
    assert!(chk_out.contains("check-conf ok: model=PJZ110 series=2S"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_phase1b_seven_virtual_device_simulation_matrix() {
    // --------------------------------------------------------------------
    // Class 1: OnePlus 13 (PJZ110) — 2S / 4560mV / Qcom / 5A PPS / OVER_HIGH=510
    // --------------------------------------------------------------------
    {
        let (base, env) = make_temp_env("vdev1_pjz110");
        let (cfg, pol) = load_config_and_policy(&env);
        assert_eq!(pol.cell_series, CellSeries::S2);
        assert_eq!(cfg, Config::default());
        assert_eq!(Config::pps_no_ladder_validate_max(&pol), 4490);
        assert!(cfg.validate_for(&pol).is_ok());

        // Validate tolerance (+10mV => 4490) vs strict sanitize clamp (exact 4480)
        let mut tol_ok = cfg.clone();
        tol_ok.ladder_hook_enable = 0;
        tol_ok.pps_setpoint = 4490;
        assert!(tol_ok.validate_for(&pol).is_ok());
        tol_ok.sanitize_for(&pol);
        assert_eq!(tol_ok.pps_setpoint, 4490);

        let mut tol_over = cfg.clone();
        tol_over.ladder_hook_enable = 0;
        tol_over.pps_setpoint = 4491;
        assert_eq!(
            tol_over.validate_for(&pol).unwrap_err().code,
            "pps_sp_needs_ladder"
        );
        tol_over.sanitize_for(&pol);
        assert_eq!(tol_over.pps_setpoint, 4480);

        let (rc, out) = check_conf_file(&env);
        assert_eq!(rc, 0, "{}", out);
        let _ = fs::remove_dir_all(&base);
    }

    // --------------------------------------------------------------------
    // Class 2: OnePlus 12 / Find X7 (PJD110 / PHZ110) — 2S / 4470mV / 3A PPS / pps_clamp=4450
    // --------------------------------------------------------------------
    for model in ["PJD110", "PHZ110"] {
        let (base, env) = make_temp_env(&format!("vdev2_{}", model));
        fs::write(env.device_model_cache_file(), format!("hw1:{}\n", model)).unwrap();
        let pol = DevicePolicy::resolve(&env, 0);
        assert_eq!(pol.cell_series, CellSeries::S2);
        assert_eq!(pol.fv_default, CellMv(4470));
        assert_eq!(pol.pps_no_ladder_clamp, CellMv(4450));
        assert_eq!(pol.pps_cap_max, BusMa(3000));
        assert_eq!(Config::pps_no_ladder_validate_max(&pol), 4460);

        assert!(conf_write_default_for_policy(&env, &pol, false));
        let rendered = fs::read_to_string(&env.conf_path).unwrap();
        // Unified template: full commented sections + explicit hook switches + calibrated 4470mV
        assert!(rendered.contains("# ---- 智能温控"));
        assert!(rendered.contains("FULL_HOOK_ENABLE=1\n"));
        assert!(rendered.contains("LADDER_HOOK_ENABLE=1\n"));
        assert!(rendered.contains("SETPOINT=4470\n"));
        assert!(rendered.contains("PPS_CAP_MAX=3000\n"));
        assert!(rendered.contains("FAILSAFE=4490\n"));

        let (cfg, _) = load_config_and_policy(&env);
        assert_eq!(cfg.setpoint, 4470);
        assert_eq!(cfg.pps_setpoint, 4460);
        assert_eq!(cfg.pps_cap_max, 3000);
        assert!(cfg.validate_for(&pol).is_ok());
        assert_eq!(check_conf_file(&env).0, 0);

        // PPS_CAP_MAX decoupled from device profile (default stays 3000mA, manual up to 6000mA allowed, >6000 rejected)
        let (rc_cap_ok, out_cap_ok) = dispatch_webui(&env, &["set_conf".into(), "PPS_CAP_MAX=6000".into()]);
        assert_eq!(rc_cap_ok, 0, "manual PPS_CAP_MAX=6000 must be allowed: {}", out_cap_ok);
        let (rc_cap_hi, out_cap_hi) = dispatch_webui(&env, &["set_conf".into(), "PPS_CAP_MAX=6001".into()]);
        assert_eq!(rc_cap_hi, 1);
        assert!(out_cap_hi.contains("DETAIL=PPS_CAP_MAX"));
        let _ = dispatch_webui(&env, &["set_conf".into(), "PPS_CAP_MAX=3000".into()]);

        // Without ladder_hook, out-of-range PPS_SETPOINT rejected & strictly clamped to exact 4450 (not 4460)
        let mut no_lad = cfg.clone();
        no_lad.ladder_hook_enable = 0;
        no_lad.pps_setpoint = 4461;
        assert_eq!(
            no_lad.validate_for(&pol).unwrap_err().code,
            "pps_sp_needs_ladder"
        );
        no_lad.sanitize_for(&pol);
        assert_eq!(no_lad.pps_setpoint, 4450);

        // Migrated OP13 4560mV conf onto 4470mV device MUST trigger CONF_ABOVE_DEVICE_FV & check-conf warn
        let op13_text = render_default_conf_for_policy(&DevicePolicy::op13_baseline());
        fs::write(&env.conf_path, &op13_text).unwrap();
        let (chk_rc, chk_out) = check_conf_file(&env);
        assert_eq!(chk_rc, 1, "expected warn on OP13 conf migrated to {}", model);
        assert!(chk_out.contains("CONF_ABOVE_DEVICE_FV"));

        let _ = fs::remove_dir_all(&base);
    }

    // --------------------------------------------------------------------
    // Class 3: OPPO Find X8s (PKT110) — 1S / 4540mV / MTK MT6991 / OVER_HIGH=510
    // --------------------------------------------------------------------
    {
        let (base, env) = make_temp_env("vdev3_pkt110");
        fs::write(env.device_model_cache_file(), "hw1:PKT110\n").unwrap();
        let pol = DevicePolicy::resolve(&env, 0);
        assert_eq!(pol.soc_vendor, SocVendor::Mtk);
        assert_eq!(pol.cell_series, CellSeries::S1);
        assert_eq!(pol.fv_default, CellMv(4540));
        assert_eq!(pol.pps_no_ladder_clamp, CellMv(4480));
        assert_eq!(pol.over_high_temp, Temp01C(510));
        assert_eq!(pol.default_engage_max_temp_01c(), Temp01C(495));

        assert!(conf_write_default(&env, false));
        let txt = fs::read_to_string(&env.conf_path).unwrap();
        assert!(txt.contains("PKT110 / 1S"));
        assert!(txt.contains("SETPOINT=4540\n"));
        assert!(txt.contains("PPS_SETPOINT=4530\n"));
        let (cfg, _) = load_config_and_policy(&env);
        assert_eq!(cfg.setpoint, 4540);
        assert_eq!(cfg.engage_max_temp, 495);
        assert_eq!(check_conf_file(&env).0, 0);
        assert_eq!(pol.cell_series.cell_to_bus(CellMa(12000), true), BusMa(6000));
        let _ = fs::remove_dir_all(&base);
    }

    // --------------------------------------------------------------------
    // Class 4: OPPO Find X9 Pro (PLG110) — 1S / 4550mV / MTK MT6993 / OVER_HIGH=500
    // --------------------------------------------------------------------
    {
        let (base, env) = make_temp_env("vdev4_plg110");
        fs::write(env.device_model_cache_file(), "hw1:PLG110\n").unwrap();
        let pol = DevicePolicy::resolve(&env, 0);
        assert_eq!(pol.soc_vendor, SocVendor::Mtk);
        assert_eq!(pol.cell_series, CellSeries::S1);
        assert_eq!(pol.over_high_temp, Temp01C(500));
        assert_eq!(pol.warm_target_temp, Temp01C(495));
        assert_eq!(pol.default_engage_max_temp_01c(), Temp01C(495));

        assert!(conf_write_default(&env, false));
        let (cfg, _) = load_config_and_policy(&env);
        assert_eq!(cfg.setpoint, 4550);
        assert_eq!(cfg.engage_max_temp, 495);
        assert_eq!(cfg.engage_resume_temp, 475);
        assert_eq!(cfg.full_hook_max_temp, 495);
        assert_eq!(check_conf_file(&env).0, 0);

        // Setting ENGAGE_MAX_TEMP=500 on MT6993 OVER_HIGH=500 MUST be rejected to prevent 49.5-50.0C conflict
        let (rc_t, out_t) =
            dispatch_webui(&env, &["set_conf".into(), "ENGAGE_MAX_TEMP=500".into()]);
        assert_eq!(rc_t, 1);
        assert!(out_t.contains("CODE=invalid_temp_bounds"));

        let mut over_t = cfg.clone();
        over_t.engage_max_temp = 500;
        over_t.full_hook_max_temp = 500;
        over_t.sanitize_for(&pol);
        assert_eq!(over_t.engage_max_temp, 495);
        assert_eq!(over_t.full_hook_max_temp, 495);

        let _ = fs::remove_dir_all(&base);
    }

    // --------------------------------------------------------------------
    // Class 5: OnePlus Ace 6 Ultra (PMB110) — 2S / 4560mV / MTK MT6993 / OVER_HIGH=500 / pps_clamp=4550
    // --------------------------------------------------------------------
    {
        let (base, env) = make_temp_env("vdev5_pmb110");
        fs::write(env.device_model_cache_file(), "hw1:PMB110\n").unwrap();
        let pol = DevicePolicy::resolve(&env, 0);
        assert_eq!(pol.cell_series, CellSeries::S2);
        assert_eq!(pol.over_high_temp, Temp01C(500));
        assert_eq!(pol.pps_no_ladder_clamp, CellMv(4550));
        assert_eq!(Config::pps_no_ladder_validate_max(&pol), 4550);

        assert!(conf_write_default(&env, false));
        // Disabling ladder_hook with PPS_SETPOINT=4550 MUST succeed on PMB110 (not falsely blocked by 4490)
        let (rc_ok, out_ok) = dispatch_webui(
            &env,
            &[
                "set_conf".into(),
                "LADDER_HOOK_ENABLE=0".into(),
                "PPS_SETPOINT=4550".into(),
            ],
        );
        assert_eq!(rc_ok, 0, "PMB110 should allow PPS_SETPOINT=4550 without ladder: {}", out_ok);
        assert_eq!(check_conf_file(&env).0, 0);

        // Above 4550 without ladder MUST still be rejected & clamped to 4550
        let (mut cfg_hi, _) = load_config_and_policy(&env);
        cfg_hi.ladder_hook_enable = 0;
        cfg_hi.pps_setpoint = 4555;
        assert_eq!(
            cfg_hi.validate_for(&pol).unwrap_err().code,
            "pps_sp_needs_ladder"
        );
        cfg_hi.sanitize_for(&pol);
        assert_eq!(cfg_hi.pps_setpoint, 4550);

        let _ = fs::remove_dir_all(&base);
    }

    // --------------------------------------------------------------------
    // Class 6: Trimmed heterogeneous Oplus device (PJX110 / UFCS-only, missing optional nodes)
    // --------------------------------------------------------------------
    {
        let (base, env) = make_temp_env("vdev6_pjx110_trimmed");
        fs::write(env.device_model_cache_file(), "hw1:PJX110\n").unwrap();
        fs::remove_dir_all(env.vot_dir.join("PPS_CURR")).unwrap();
        fs::remove_dir_all(env.vot_dir.join("PPS_DISABLE")).unwrap();
        fs::remove_dir_all(env.vot_dir.join("PLC_FORCE_BUCK")).unwrap();
        fs::remove_dir_all(env.thermal_root.join("thermal_zone42")).unwrap();
        let _ = fs::remove_file(env.shell_back_cache_file());

        let caps = PlatformCaps::probe(&env);
        assert!(caps.is_supported());
        assert!(caps.supports_proto(15));
        assert!(!caps.supports_proto(8));
        assert_eq!(caps.disable_mode_for("PPS_DISABLE"), ProtoDisableMode::StockOnlySkip);
        assert!(!caps.has_plc_force_buck);
        assert!(!caps.has_shell_back_tz);

        assert!(conf_write_default(&env, false));
        let (cfg, pol) = load_config_and_policy(&env);
        assert_eq!(pol.fv_default, CellMv(4540));
        assert_eq!(pol.pps_cap_max, BusMa(3000));
        assert_eq!(cfg.setpoint, 4540);
        assert_eq!(cfg.pps_cap_max, 3000);
        assert_eq!(check_conf_file(&env).0, 0);

        let _ = fs::remove_dir_all(&base);
    }

    // --------------------------------------------------------------------
    // Class 7: Unknown userspace-only device (no .ko, DT batt_num=1, factory_fv=4480 + low-FV/missing-FV edges)
    // --------------------------------------------------------------------
    {
        let (base, env) = make_temp_env("vdev7_unknown_userspace");
        let _ = fs::remove_file(env.device_model_cache_file());
        let _ = fs::remove_file(env.ps_batt_dir.join("voltage_max_design"));
        fs::write(env.ps_batt_dir.join("voltage_max"), "4466000\n").unwrap();
        let dt_chg = env.dt_root.join("soc/oplus_chg");
        fs::create_dir_all(&dt_chg).unwrap();
        fs::write(dt_chg.join("oplus,batt_num"), [0u8, 0, 0, 1]).unwrap();
        fs::write(
            &env.content_file,
            ",385,372,4420,4418,-6800,62,64,1,8,0,3400,10800,64,1,4480,6000,3000,1,98,3800,5900\n",
        )
        .unwrap();
        // No matching KMI .ko -> pure userspace degradation
        assert!(matches!(
            select_ko_for_kernel(&env.mod_dir, "6.12.38-android16-5-gxyz-4k"),
            KoSelection::NoneAvailable { .. }
        ));

        assert!(conf_write_default(&env, false));
        let (cfg, pol) = load_config_and_policy(&env);
        assert!(pol.profile.is_none());
        assert_eq!(pol.cell_series, CellSeries::S1);
        assert_eq!(pol.cell_series_source, "dt");
        assert_eq!(pol.fv_default, CellMv(4480));
        assert_eq!(pol.pps_no_ladder_clamp, CellMv(4460));
        assert_eq!(cfg.setpoint, 4480);
        assert_eq!(cfg.fv_target, 4480);
        // V3.4.0 Wave 2：运行时 DT 标定链 sp <= 4540 时 FAILSAFE 余量 = +20mV
        assert_eq!(cfg.failsafe, 4500);
        assert!(pol.is_valid_voltage_hierarchy());
        assert_eq!(check_conf_file(&env).0, 0);

        // Without .ko ladder_hook, runtime PPS clamp respects policy 4460mV
        let eff_no_ko = compute_eff_thresholds_full(&cfg, 8, false, pol.pps_no_ladder_clamp.0);
        assert_eq!(eff_no_ko.setpoint, 4460);

        // Low factory_fv (4350mV) verifies relaxed lower bound (4300..4480) => pps_clamp=4330 (not clamped up to 4350)
        fs::write(
            &env.content_file,
            ",385,372,4200,4198,-3000,50,50,1,8,0,1500,10800,50,1,4350,4000,2000,1,98,2500,5000\n",
        )
        .unwrap();
        let pol_low = DevicePolicy::resolve(&env, 0);
        assert_eq!(pol_low.fv_default, CellMv(4350));
        assert_eq!(pol_low.pps_setpoint, CellMv(4340));
        assert_eq!(pol_low.pps_no_ladder_clamp, CellMv(4330));
        assert!(pol_low.is_valid_voltage_hierarchy());

        // Missing config file -> check-conf returns exit code 2
        fs::remove_file(&env.conf_path).unwrap();
        assert_eq!(check_conf_file(&env).0, 2);

        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn test_phase2_hal_node_groups_no_glitch_and_missing_disable_skip() {
    let (base, env) = make_temp_env("hal_groups");

    // 1. Node group partition covers all 9 VOT_NODES with zero overlap
    assert_eq!(CONTROL_VOT_NODES.len() + PROTO_DISABLE_NODES.len(), VOT_NODES.len());
    for &n in CONTROL_VOT_NODES {
        assert!(VOT_NODES.contains(&n));
        assert!(!PROTO_DISABLE_NODES.contains(&n));
    }
    for &n in PROTO_DISABLE_NODES {
        assert!(VOT_NODES.contains(&n));
        assert!(!CONTROL_VOT_NODES.contains(&n));
    }

    // 2. Routine release (`clear_control_forces`) clears CONTROL_VOT_NODES without glitching PROTO_DISABLE_NODES
    assert!(set_disable_node(&env, "UFCS_CURR", 1));
    assert!(set_disable_node(&env, "COOL_DOWN", 1));
    assert!(set_disable_node(&env, "VOOC_DISABLE", 1));
    assert!(set_disable_node(&env, "PPS_DISABLE", 1));
    assert!(set_disable_node(&env, "CHG_DISABLE", 1));

    // Lock VOOC_DISABLE files as 0444 and record mtime/mode: clear_control_forces + idempotent sync
    // MUST NOT touch VOOC_DISABLE or PPS_DISABLE at all (zero 1 -> 0 -> 1 glitch).
    let vooc_fa = env.vot_dir.join("VOOC_DISABLE/force_active");
    let vooc_fv = env.vot_dir.join("VOOC_DISABLE/force_val");
    let pps_fa = env.vot_dir.join("PPS_DISABLE/force_active");
    let ufcs_fa = env.vot_dir.join("UFCS_CURR/force_active");
    let chg_fa = env.vot_dir.join("CHG_DISABLE/force_active");

    clear_control_forces(&env, true);
    assert_eq!(fs::read_to_string(&ufcs_fa).unwrap().trim(), "0");
    assert_eq!(fs::read_to_string(&chg_fa).unwrap().trim(), "1");
    assert_eq!(fs::read_to_string(&vooc_fa).unwrap().trim(), "1");
    assert_eq!(fs::read_to_string(&vooc_fv).unwrap().trim(), "1");
    assert_eq!(fs::read_to_string(&pps_fa).unwrap().trim(), "1");

    // Idempotent sync_protocol_disables keeps 1/1 without failing on 0444 files
    assert!(sync_protocol_disables(&env, 1, 0, 0));
    assert_eq!(fs::read_to_string(&vooc_fa).unwrap().trim(), "1");
    assert_eq!(fs::read_to_string(&pps_fa).unwrap().trim(), "1");

    // Full release (`clear_all_forces`) clears BOTH control and protocol-disable nodes
    clear_all_forces(&env, false);
    assert_eq!(fs::read_to_string(&chg_fa).unwrap().trim(), "0");
    assert_eq!(fs::read_to_string(&vooc_fa).unwrap().trim(), "0");
    assert_eq!(fs::read_to_string(&pps_fa).unwrap().trim(), "0");

    // 3. Missing *_DISABLE nodes degrade gracefully via PlatformCaps (StockOnlySkip) without error
    fs::remove_dir_all(env.vot_dir.join("UFCS_DISABLE")).unwrap();
    fs::remove_dir_all(env.vot_dir.join("VOOC_DISABLE")).unwrap();
    let caps = PlatformCaps::probe_votables(&env);
    assert_eq!(caps.disable_mode_for("UFCS_DISABLE"), ProtoDisableMode::StockOnlySkip);
    assert_eq!(caps.disable_mode_for("VOOC_DISABLE"), ProtoDisableMode::StockOnlySkip);
    assert_eq!(caps.disable_mode_for("PPS_DISABLE"), ProtoDisableMode::Controllable);

    assert!(
        sync_protocol_disables(&env, 0, 0, 0),
        "missing UFCS_DISABLE/VOOC_DISABLE must be skipped cleanly without returning false"
    );
    assert_eq!(fs::read_to_string(&pps_fa).unwrap().trim(), "1");
    assert!(sync_protocol_disables(&env, 1, 1, 1));
    assert_eq!(fs::read_to_string(&pps_fa).unwrap().trim(), "0");

    // 4. `webui nodes` still enumerates all 9 VOT_NODES in original order
    let (rc, nodes_out) = dispatch_webui(&env, &["nodes".into()]);
    assert_eq!(rc, 0);
    assert!(nodes_out.contains("FAV=UFCS_CURR|0|0\n"));
    assert!(nodes_out.contains("FAV=PPS_DISABLE|0|0\n"));
    assert!(nodes_out.contains("FAV=CHG_DISABLE|0|0\n"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_phase2_service_wait_child_interruptible_sigterm() {
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    let stop = Arc::new(AtomicBool::new(false));
    let mut child = Command::new("/bin/sleep")
        .arg("30")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn sleep");

    let stop_bg = Arc::clone(&stop);
    let handle = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(120));
        stop_bg.store(true, Ordering::SeqCst);
    });

    let t0 = Instant::now();
    let rc = wait_child_interruptible(&mut child, &stop);
    let elapsed = t0.elapsed();
    handle.join().unwrap();

    assert!(
        elapsed < Duration::from_secs(3),
        "wait_child_interruptible hung on SIGTERM stop ({:?})",
        elapsed
    );
    // Killed by SIGTERM -> exit code is None -> mapped to -1
    assert_eq!(rc, -1);
}

#[test]
fn test_phase3_two_stage_arbiter_priority_and_op13_differential_replay() {
    // 1. Stage B tie-break priority: KernelSafety > Cap > Thermal > PpsEnv > OverVoltCut > Candidate
    let cand_pid = StageACandidate {
        kind: CandidateKind::PidStep,
        target: BusMa(5000),
        adjust: 1,
        wants_write: true,
        force_write: false,
    };
    let d_ks = TwoStageArbiter::arbitrate(
        cand_pid,
        StageBVotes {
            cap: Some(BusMa(5000)),
            tfg_protect: None,
            thermal: Some(BusMa(5000)),
            bright_cap: None,
            pps_env: Some(BusMa(5000)),
            kernel_safety: Some(BusMa(5000)),
        },
        BusMa(4500),
    );
    assert_eq!((d_ks.target, d_ks.win_voter, d_ks.should_write), (BusMa(5000), VoteSource::KernelSafety, true));

    let d_cap = TwoStageArbiter::arbitrate(
        cand_pid,
        StageBVotes {
            cap: Some(BusMa(5000)),
            tfg_protect: None,
            thermal: Some(BusMa(5000)),
            bright_cap: None,
            pps_env: Some(BusMa(5000)),
            kernel_safety: None,
        },
        BusMa(4500),
    );
    assert_eq!(d_cap.win_voter, VoteSource::Cap);

    let d_th = TwoStageArbiter::arbitrate(
        cand_pid,
        StageBVotes {
            cap: Some(BusMa(6000)),
            tfg_protect: None,
            thermal: Some(BusMa(5000)),
            bright_cap: None,
            pps_env: Some(BusMa(5000)),
            kernel_safety: None,
        },
        BusMa(4500),
    );
    assert_eq!(d_th.win_voter, VoteSource::Thermal);

    let d_env = TwoStageArbiter::arbitrate(
        cand_pid,
        StageBVotes {
            cap: Some(BusMa(6000)),
            tfg_protect: None,
            thermal: Some(BusMa(6000)),
            bright_cap: None,
            pps_env: Some(BusMa(5000)),
            kernel_safety: None,
        },
        BusMa(4500),
    );
    assert_eq!(d_env.win_voter, VoteSource::PpsEnv);

    let cand_ov = StageACandidate {
        kind: CandidateKind::OverVoltCut,
        target: BusMa(4200),
        adjust: -1,
        wants_write: true,
        force_write: true,
    };
    let d_ov = TwoStageArbiter::arbitrate(
        cand_ov,
        StageBVotes {
            cap: Some(BusMa(5000)),
            tfg_protect: None,
            thermal: Some(BusMa(5000)),
            bright_cap: None,
            pps_env: Some(BusMa(3000)), // ignored for OverVoltCut
            kernel_safety: None,
        },
        BusMa(4500),
    );
    assert_eq!((d_ov.target, d_ov.win_voter), (BusMa(4200), VoteSource::OverVoltCut));

    // PpsHold ignores PpsEnv hysteresis pullback while immediately obeying Thermal drop
    let cand_hold = StageACandidate {
        kind: CandidateKind::PpsHold,
        target: BusMa(2376),
        adjust: 1,
        wants_write: true,
        force_write: false,
    };
    let d_hold_ok = TwoStageArbiter::arbitrate(
        cand_hold,
        StageBVotes {
            cap: Some(BusMa(5000)),
            tfg_protect: None,
            thermal: Some(BusMa(5000)),
            bright_cap: None,
            pps_env: Some(BusMa(2340)),
            kernel_safety: None,
        },
        BusMa(2376),
    );
    assert_eq!((d_hold_ok.target, d_hold_ok.should_write), (BusMa(2376), false));
    let d_hold_th = TwoStageArbiter::arbitrate(
        cand_hold,
        StageBVotes {
            cap: Some(BusMa(5000)),
            tfg_protect: None,
            thermal: Some(BusMa(2200)),
            bright_cap: None,
            pps_env: Some(BusMa(2340)),
            kernel_safety: None,
        },
        BusMa(2376),
    );
    assert_eq!(
        (d_hold_th.target, d_hold_th.should_write, d_hold_th.win_voter),
        (BusMa(2200), true, VoteSource::Thermal)
    );

    // 2. Differential replay gate: pre-Phase-3 legacy OP13 decision stream vs new Two-Stage Arbiter
    //    across 100W UFCS, 55W PPS, and 33W UFCS sequences (asserting 0 unexpected target deviations).
    #[derive(Clone, Default)]
    struct LegacyPid {
        integral: i64,
        last_error: i64,
        warn_tick: i64,
        seen_warn_vbat: bool,
        ir_drop_hold: bool,
    }
    #[allow(clippy::too_many_arguments)]
    fn legacy_step(
        st: &mut LegacyPid,
        cfg: &Config,
        eff: &EffThresholds,
        g: &GaugeTracker,
        chgtype: i64,
        vbat: i64,
        ibat: i64,
        soc: i64,
        cv_only: bool,
        cap: i64,
        ceil: i64,
        dt_ms: i64,
        pps_env: i64,
        mut tgt: i64,
        last_wr: i64,
    ) -> (i64, bool, i64) {
        let err = eff.setpoint - vbat;
        if vbat >= eff.warn {
            st.seen_warn_vbat = true;
            st.ir_drop_hold = false;
        } else if st.seen_warn_vbat && g.fresh && g.dv_mv <= -60 && g.di_ma <= -400 {
            st.ir_drop_hold = true;
        }
        let pps_db = chgtype == 8
            && g.seen_fresh
            && vbat < eff.stop
            && tgt < ibat + 220
            && (!g.slow_mode || vbat < eff.warn);
        if err > 0 && (!g.stale || pps_db) {
            st.integral += err * dt_ms / 1000;
        } else if err < 0 {
            if st.integral > 0 {
                st.integral /= 4;
            }
            let mut s = err * dt_ms / 1000;
            if s == 0 {
                s = -1;
            }
            st.integral += s;
        } else if err == 0 {
            st.integral = st.integral * 3 / 4;
        }
        st.integral = st.integral.clamp(-200, 200);
        let mut ddt = dt_ms;
        if g.fresh && (g.dt_ms as i64) > ddt {
            ddt = (g.dt_ms as i64).min(10_000);
        }
        let deriv = (err - st.last_error) * 10_000 / ddt;
        st.last_error = err;
        let sup = !st.ir_drop_hold && vbat < eff.warn && vbat + g.dv_mv.max(0) < eff.warn;
        let ed = if sup && deriv < 0 { 0 } else { deriv };
        let p = cfg.kp * err + cfg.ki * st.integral + cfg.kd * ed;
        let mut adj = if p > 0 { 1 } else if p < 0 { -1 } else { 0 };
        if vbat > eff.setpoint && adj > 0 {
            adj = 0;
        }
        if vbat < eff.setpoint
            && adj < 0
            && (vbat < eff.stop || !g.fresh || g.dv_mv < 8 || vbat + g.dv_mv < eff.setpoint)
        {
            adj = 0;
        }
        if adj > 0 {
            if vbat >= eff.stop {
                adj = 0;
            }
            if vbat >= eff.warn {
                st.warn_tick = (st.warn_tick + 1) % 2;
                if st.warn_tick == 1 {
                    adj = 0;
                }
            }
            if g.stale && !pps_db {
                adj = 0;
            }
            if cv_only {
                adj = 0;
            }
        }
        let clamp_t = |mut t: i64| -> i64 {
            t = t.min(ceil).min(cap);
            if pps_env > 0 {
                t = t.min(pps_env);
            }
            t.max(0)
        };
        let low_f = chgtype == 8 && !cv_only && cfg.ramp_coarse_ma > 0 && !g.slow_mode && vbat < eff.setpoint - 220 && soc < 75;
        let mid_h = chgtype == 8 && !cv_only && cfg.ramp_coarse_ma > 0 && !g.slow_mode && !low_f && vbat < eff.warn;
        let hyst = if chgtype == 8 && vbat < eff.warn && !g.slow_mode && !st.ir_drop_hold { 150 } else { 0 };
        let floor = if low_f { ibat + 450 } else if mid_h { ibat + 250 } else { i64::MAX };
        let hold = adj > 0 && pps_env > 0 && tgt <= pps_env + hyst && (((low_f || mid_h) && tgt >= floor) || (hyst > 0 && tgt >= pps_env));
        let mut sw = false;
        if cv_only && tgt < 300 && vbat < eff.setpoint && adj == 0 {
            tgt = clamp_t(300);
            sw = tgt != last_wr;
        } else if hold {
            tgt = tgt.min(ceil).min(cap).max(0);
            sw = last_wr < 0 || tgt != last_wr;
        } else if adj != 0 {
            let mut cok = false;
            let mut cstep = cfg.ramp_coarse_ma;
            if adj > 0 && cstep > 0 && !st.ir_drop_hold && g.seen_fresh && !g.stale && cap > 0 && tgt < cap * cfg.ramp_coarse_below_pct / 100 {
                if chgtype == 8 {
                    if g.slow_mode {
                        if g.fresh && vbat < eff.warn { cstep = cstep.min(150); cok = true; }
                    } else if vbat < eff.setpoint - 220 && soc < 75 {
                        cstep = (cstep * 2).min(1000); cok = true;
                    } else if vbat < eff.warn {
                        cstep = cstep.min(250); cok = true;
                    }
                } else if vbat < eff.setpoint - 120 {
                    cok = true;
                } else if vbat < eff.warn {
                    cstep = (cstep / 2).max(100); cok = true;
                }
            }
            let mut nxt = if cok { tgt + cstep } else { tgt * (100 + adj) / 100 };
            if adj > 0 && nxt <= tgt { nxt = tgt + 1; }
            if adj < 0 && nxt >= tgt && tgt > 0 { nxt = tgt - 1; }
            tgt = nxt;
            if !cv_only && tgt < 500 { tgt = 500; } else if cv_only && tgt < 300 && vbat < eff.setpoint { tgt = 300; }
            tgt = clamp_t(tgt);
            sw = tgt != last_wr;
        } else if pps_env > 0 && tgt > pps_env + hyst {
            tgt = clamp_t(pps_env);
            sw = tgt != last_wr;
        } else if last_wr < 0 {
            tgt = clamp_t(tgt);
            sw = true;
        }
        (adj, sw, tgt)
    }

    let cfg = Config::default();

    // Replay A: 100W UFCS (cap=9100) full ramp -> warn -> stop -> CV -> thermal derate
    let eff15 = compute_eff_thresholds(&cfg, 15);
    let frames_100w: &[(i64, i64, i64, bool, i64)] = &[
        (4060, 2100, 30, false, 9100),
        (4110, 2800, 31, false, 9100),
        (4190, 4200, 33, false, 9100),
        (4310, 6200, 40, false, 9100),
        (4455, 8100, 50, false, 9100),
        (4495, 8600, 55, false, 9100),
        (4510, 8800, 60, false, 9100),
        (4535, 8800, 70, false, 9100),
        (4558, 7200, 82, false, 9100),
        (4562, 6500, 86, true, 9100),
        (4550, 5200, 88, true, 4800),
    ];
    let mut g_l = GaugeTracker::default();
    let mut g_n = GaugeTracker::default();
    let mut leg = LegacyPid::default();
    let mut newp = PidState::default();
    let mut tgt_l = 2100;
    let mut tgt_n = 2100;
    let mut wr_l = 2100;
    let mut wr_n = 2100;
    g_l.update(4020, 1800, 1000);
    g_n.update_sample(CellMv(4020), CellMa(1800), CellSeries::S2, true, 1000);
    for (i, &(vbat, ibat, soc, cv, ceil)) in frames_100w.iter().enumerate() {
        let ts = 2000 + (i as u64) * 1000;
        g_l.update(vbat, ibat, ts);
        g_n.update_sample(CellMv(vbat), CellMa(ibat), CellSeries::S2, true, ts);
        let (al, swl, tl) = legacy_step(&mut leg, &cfg, &eff15, &g_l, 15, vbat, ibat, soc, cv, 9100, ceil, 1000, 0, tgt_l, wr_l);
        let out = newp.t_step(&cfg, &eff15, &g_n, 15, 2, vbat, ibat, soc, false, true, cv, 9100, ceil, 1000, 0, tgt_n, wr_n);
        // Note: on thermal drop with adj=0 (frame 10), new arbiter also directly clamps to ceiling (4800)
        // whereas old control.rs did `if target > ceiling { target = ceiling; }` right before pid.step.
        let expected_t = tl.min(ceil);
        assert_eq!(out.target_current, expected_t, "100W UFCS mismatch at tick {}", i);
        assert_eq!(out.adjust, al, "100W UFCS adjust mismatch at tick {}", i);
        if tl <= ceil {
            assert_eq!(out.should_write, swl, "100W UFCS write mismatch at tick {}", i);
        }
        tgt_l = expected_t;
        tgt_n = out.target_current;
        if swl || tl > ceil { wr_l = expected_t; }
        if out.should_write { wr_n = out.target_current; }
    }

    // Replay B: 55W PPS (cap=5000) Scheme C+ Zone 1 open-CC + settle hold -> Zone 3 warn -> pre-brake -> thermal drop
    let eff8 = compute_eff_thresholds(&cfg, 8);
    let frames_55w: &[(i64, i64, i64, bool, i64, i64, bool)] = &[
        // (vbat, ibat, soc, cv, ceil, expected_target, expected_write)
        (3978, 1376, 43, false, 5000, 2500, true),  // Zone 1 coarse +1000mA, arms 2s settle hold
        (3978, 1340, 43, false, 5000, 2500, false), // 1s settle hold (immune to ibat jitter)
        (4015, 1850, 44, false, 5000, 3500, true),  // 2s elapsed -> coarse +1000mA
        (4026, 1950, 44, false, 5000, 3500, false), // 1s settle hold
        (4498, 2700, 70, false, 5000, 2950, true),  // Zone 3 eff.warn -> immediate ibat+250 pullback
        (4548, 3200, 80, false, 5000, 2920, true),  // Zone 3 eff.stop pre-brake: adjust=-1 -> 2920 <= env 2950
        (4540, 2900, 82, false, 2400, 2400, true),  // Stage B thermal ceiling immediate clamp
    ];
    let mut g_n = GaugeTracker::default();
    let mut newp = PidState::default();
    let mut tgt_n = 1500;
    let mut wr_n = 1500;
    g_n.update_sample(CellMv(3925), CellMa(171), CellSeries::S2, true, 1000);
    for (i, &(vbat, ibat, soc, cv, ceil, exp_t, exp_w)) in frames_55w.iter().enumerate() {
        let ts = 2000 + (i as u64) * 1000;
        g_n.update_sample(CellMv(vbat), CellMa(ibat), CellSeries::S2, true, ts);
        let env_n = compute_pps_envelope_with_ctx(
            &eff8,
            &g_n,
            8,
            vbat,
            ibat,
            soc,
            false,
            true,
            PpsEnvContext {
                target_current: tgt_n,
                ..PpsEnvContext::default()
            },
        );
        let out = newp.t_step(
            &cfg, &eff8, &g_n, 8, 2, vbat, ibat, soc, false, true, cv, 5000, ceil, 1000, env_n,
            tgt_n, wr_n,
        );
        assert_eq!(out.target_current, exp_t, "55W PPS Scheme C+ mismatch at tick {}", i);
        assert_eq!(out.should_write, exp_w, "55W PPS Scheme C+ write mismatch at tick {}", i);
        tgt_n = out.target_current;
        if out.should_write {
            wr_n = out.target_current;
        }
    }

    // Replay C: 33W UFCS (cap=3000) 2-tick coarse ramp -> steady cap
    let mut g_l = GaugeTracker::default();
    let mut g_n = GaugeTracker::default();
    let mut leg = LegacyPid::default();
    let mut newp = PidState::default();
    g_l.update(3901, 0, 1000);
    g_n.update_sample(CellMv(3901), CellMa(0), CellSeries::S2, true, 1000);
    let mut tgt_l = 2476;
    let mut tgt_n = 2476;
    let mut wr_l = 2476;
    let mut wr_n = 2476;
    for (i, &(vbat, ibat)) in [(4079, 2476), (4082, 2600), (4120, 2980)].iter().enumerate() {
        let ts = 2000 + (i as u64) * 1000;
        g_l.update(vbat, ibat, ts);
        g_n.update_sample(CellMv(vbat), CellMa(ibat), CellSeries::S2, true, ts);
        let (al, swl, tl) = legacy_step(&mut leg, &cfg, &eff15, &g_l, 15, vbat, ibat, 47, false, 3000, 3000, 1000, 0, tgt_l, wr_l);
        let out = newp.t_step(&cfg, &eff15, &g_n, 15, 2, vbat, ibat, 47, false, true, false, 3000, 3000, 1000, 0, tgt_n, wr_n);
        assert_eq!((out.adjust, out.should_write, out.target_current), (al, swl, tl), "33W UFCS mismatch at tick {}", i);
        tgt_l = tl;
        tgt_n = out.target_current;
        if swl { wr_l = tl; }
        if out.should_write { wr_n = out.target_current; }
    }
    assert_eq!(tgt_n, 3000);
}

#[test]
fn test_phase3_warm_stat_15col_and_unified_temp_bounds_mt6993() {
    // 1. Parse 15-col extended warm_stat & legacy 11-col warm_stat
    let ws15 = parse_warm_stat("1 1 1 440 1 1 1 440 50 2 0 495 500 495 500").unwrap();
    assert_eq!(ws15.u_tgt, Temp01C(495));
    assert_eq!(ws15.u_hi, Temp01C(500));
    assert_eq!(ws15.p_tgt, Temp01C(495));
    assert_eq!(ws15.p_hi, Temp01C(500));
    assert_eq!(ws15.captured_target_temp(Some(15)), Some(Temp01C(495)));
    assert_eq!(ws15.captured_target_temp(Some(8)), Some(Temp01C(495)));

    let ws11 = parse_warm_stat("1 1 1 440 1 0 0 0 20 2 0").unwrap();
    assert_eq!(ws11.u_tgt, Temp01C(0));
    assert_eq!(ws11.captured_target_temp(Some(15)), None);
    assert!(parse_warm_stat("short 1 2").is_none());

    // 2. MT6993 (PLG110, OVER_HIGH=500) eliminates 49.5-50.0C conflict band even if raw cfg=500
    let (base, env) = make_temp_env("mt6993_temp");
    fs::write(env.device_model_cache_file(), "hw1:PLG110\n").unwrap();
    let pol_plg = DevicePolicy::resolve(&env, 0);
    let cfg_high = Config {
        engage_max_temp: 500,
        engage_resume_temp: 490,
        full_hook_max_temp: 500,
        ..Config::default()
    };

    let tb_no_ws = effective_temp_bounds(&cfg_high, &pol_plg, None);
    assert_eq!(tb_no_ws.engage_max, Temp01C(495));
    assert_eq!(tb_no_ws.full_hook_max, Temp01C(495));
    assert_eq!(tb_no_ws.engage_resume, Temp01C(485)); // clamped to engage_max - 10

    let tb_15 = effective_temp_bounds_for_proto(&cfg_high, &pol_plg, Some(&ws15), Some(15));
    assert_eq!(tb_15.engage_max, Temp01C(495));
    assert_eq!(tb_15.full_hook_max, Temp01C(495));

    // 3. Unknown device (unified policy default=495) honors kernel-captured warm_stat target=495
    let _ = fs::remove_file(env.device_model_cache_file());
    fs::write(env.device_model_cache_file(), "hw1:UNKNOWN_MTK\n").unwrap();
    let pol_unk = DevicePolicy::resolve(&env, 0);
    assert_eq!(pol_unk.default_engage_max_temp_01c(), Temp01C(495));
    let tb_unk_from_ko = effective_temp_bounds(&cfg_high, &pol_unk, Some(&ws15));
    assert_eq!(tb_unk_from_ko.engage_max, Temp01C(495));

    // 4. WebUI status uses unified effective_temp_bounds: at batt_temp=495, HT_HOLD=1
    fs::write(
        env.cvchg_param_dir.join("warm_stat"),
        "1 1 1 440 1 1 1 440 50 2 0 495 500 495 500\n",
    )
    .unwrap();
    fs::write(
        &env.content_file,
        ",495,480,4420,4418,-6800,62,64,1,15,0,3400,10800,64,1,4550,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    let (rc, st) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    assert!(st.contains("HT_HOLD=1\n"), "expected HT_HOLD=1 at 49.5C on warm_stat target=495");

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_phase3_low_fv_ladder_hook_and_single_proto_caps() {
    let (base, env) = make_temp_env("low_fv_ladder");

    // Low-FV 4470mV device (PJD110): PPS setpoint=4460 > clamp=4450 -> MUST enable ladder_hook!
    fs::write(env.device_model_cache_file(), "hw1:PJD110\n").unwrap();
    let pol_op12 = DevicePolicy::resolve(&env, 0);
    let cfg_op12 = Config::default_for(&pol_op12);
    let eff_pps = compute_eff_thresholds_full(&cfg_op12, 8, true, pol_op12.pps_no_ladder_clamp.0);
    assert_eq!(eff_pps.setpoint, 4460);
    assert!(need_ladder_hook(eff_pps.setpoint_mv(), &pol_op12, 8));
    let eff_ufcs = compute_eff_thresholds_full(&cfg_op12, 15, true, pol_op12.pps_no_ladder_clamp.0);
    assert_eq!(eff_ufcs.setpoint, 4470);
    assert!(need_ladder_hook(eff_ufcs.setpoint_mv(), &pol_op12, 15));

    // High-clamp device (PMB110, pps_clamp=4550): PPS 4550 needs NO ladder_hook, UFCS 4560 DOES.
    fs::write(env.device_model_cache_file(), "hw1:PMB110\n").unwrap();
    let pol_pmb = DevicePolicy::resolve(&env, 0);
    assert!(!need_ladder_hook(CellMv(4550), &pol_pmb, 8));
    assert!(need_ladder_hook(CellMv(4560), &pol_pmb, 15));

    // Single-protocol trimmed caps
    fs::remove_dir_all(env.vot_dir.join("PPS_CURR")).unwrap();
    let caps = PlatformCaps::probe(&env);
    assert!(caps.is_supported());
    assert!(caps.supports_proto(15));
    assert!(!caps.supports_proto(8));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_phase3_timer_reset_relative_thresholds_and_anti_glitch_peak() {
    // 1. Floor & peak-drop scaling
    assert_eq!(timer_reset_floor(BusMa(10909)), BusMa(5800)); // 120W GT7 Pro
    assert_eq!(timer_reset_floor(BusMa(9100)), BusMa(5005));  // 100W
    assert_eq!(timer_reset_floor(BusMa(7300)), BusMa(4500));  // 80W
    assert_eq!(timer_reset_floor(BusMa(3000)), BusMa(4500));  // 33W blocked
    assert_eq!(timer_reset_peak_drop_req(BusMa(9100)), 1092);
    assert_eq!(timer_reset_peak_drop_req(BusMa(10500)), 1200);
    assert_eq!(timer_reset_peak_drop_req(BusMa(7000)), 900);

    // 2. GT7 Pro 120W (cap=10909, peak=9100, target=10909): previously deadlocked by peak >= target - 800!
    assert!(eval_timer_reset_throttle(
        BusMa(10909),
        BusMa(10909),
        BusMa(10909),
        BusMa(9100),
        BusMa(7800), // drop=1300 >= 1092, tgt-cur=3109 >= 1000
    ));
    assert!(!eval_timer_reset_throttle(
        BusMa(10909),
        BusMa(10909),
        BusMa(10909),
        BusMa(9100),
        BusMa(8100), // drop=1000 < 1092 -> no trigger
    ));

    // 3. 80W UFCS triggers cleanly when adapter throttles from 7000 -> 5800
    assert!(eval_timer_reset_throttle(
        BusMa(7300),
        BusMa(7300),
        BusMa(7300),
        BusMa(7000),
        BusMa(5800),
    ));

    // 4. 33W and 44W adapters NEVER trigger Timer Reset
    assert!(!eval_timer_reset_throttle(
        BusMa(3000),
        BusMa(3000),
        BusMa(3000),
        BusMa(3000),
        BusMa(1800),
    ));
    assert!(!eval_timer_reset_throttle(
        BusMa(4000),
        BusMa(4000),
        BusMa(4000),
        BusMa(4000),
        BusMa(2500),
    ));

    // 5. Time-window sustained peak tracker rejects 1-tick spikes and <20s bursts
    let mut pt = SustainedPeakTracker::default();
    assert_eq!(pt.observe(BusMa(7000), 0), BusMa(0));
    assert_eq!(pt.observe(BusMa(12_000), 1000), BusMa(0)); // 1-tick glitch does NOT pollute peak!
    for s in 2..=19u64 {
        assert_eq!(pt.observe(BusMa(7100), s * 1000), BusMa(0));
    }
    assert_eq!(pt.observe(BusMa(7100), SUSTAINED_PEAK_WINDOW_MS), BusMa(7000));
    assert_eq!(pt.observe(BusMa(7100), SUSTAINED_PEAK_WINDOW_MS + 1000), BusMa(7100));
    // 15s burst at 10800mA followed by 8900mA plateau must NOT latch 10800mA!
    let base_t = 30_000u64;
    for s in 0..15u64 {
        pt.observe(BusMa(10_800), base_t + s * 1000);
    }
    for s in 15..=40u64 {
        pt.observe(BusMa(8900), base_t + s * 1000);
    }
    assert_eq!(pt.peak_ibus, BusMa(8900), "15s burst must not pollute sustained peak");
    // Genuine 20s sustained plateau at 9100mA DOES update peak to 9100mA
    let plat_t = 80_000u64;
    for s in 0..=20u64 {
        pt.observe(BusMa(9100), plat_t + s * 1000);
    }
    assert_eq!(pt.peak_ibus, BusMa(9100));

    // 6. Post-TIMER_RESET target re-clamp prevents tick-1 surge back to pre-pulse high current
    assert_eq!(
        post_timer_reset_target(BusMa(9100), BusMa(0), false, 500, BusMa(9100), BusMa(9100)),
        BusMa(2000)
    );
    assert_eq!(
        post_timer_reset_target(BusMa(9100), BusMa(4200), false, 500, BusMa(9100), BusMa(9100)),
        BusMa(4700)
    );
}

#[test]
fn test_phase3_kernel_safety_vote_parser_and_adapter_imax_en1() {
    // Real kernel tab format + summary + DEBUG_FORCE_CLIENT + ADAPTER_IMAX + non-safety voters
    let status_norm = "\
UFCS_CURR: DEBUG_FORCE_CLIENT:\t\t\ten=1 v=9100\n\
UFCS_CURR: ADAPTER_IMAX_VOTER:\t\t\ten=1 v=9100\n\
UFCS_CURR: COOL_DOWN_VOTER:\t\t\ten=1 v=3000\n\
UFCS_CURR: SKIN_VOTER:\t\t\ten=1 v=2500\n\
UFCS_CURR: BTB_TEMP_OVER_VOTER:\t\t\ten=0 v=1000\n\
UFCS_CURR: effective=DEBUG_FORCE_CLIENT type=MIN v=9100\n";
    let r0 = parse_kernel_safety_votes(status_norm);
    assert_eq!(r0.vote, None);
    assert_eq!(r0.malformed_lines, 0);

    // Active OEM hardware safety voters: lowest positive wins; SUB_BTB matched; en=1 v=0 is hard_stop
    let status_active = "\
UFCS_CURR: CABLE_MAX_VOTER:\t\t\ten=1 v=5000\n\
UFCS_CURR: SUB_BTB_TEMP_VOTER: en=1, v=3200\n\
UFCS_CURR: USBTEMP_VOTER:\t\t\ten=0 v=0\n\
UFCS_CURR: effective=SUB_BTB_TEMP_VOTER type=MIN v=3200\n";
    let r1 = parse_kernel_safety_votes(status_active);
    let v1 = r1.vote.as_ref().unwrap();
    assert_eq!(v1.voter, "SUB_BTB_TEMP_VOTER");
    assert_eq!(v1.limit, BusMa(3200));
    assert!(!v1.hard_stop);

    let status_stop = "\
PPS_CURR: VERITY_VOTER:\t\t\ten=1 v=4000\n\
PPS_CURR: BTB_TEMP_OVER_VOTER:\t\t\ten=1 v=0\n";
    let r2 = parse_kernel_safety_votes(status_stop);
    let v2 = r2.vote.as_ref().unwrap();
    assert_eq!(v2.voter, "BTB_TEMP_OVER_VOTER");
    assert_eq!(v2.limit, BusMa(0));
    assert!(v2.hard_stop);

    // Malformed lines fail-open (count malformed, never freeze charging)
    let r_bad = parse_kernel_safety_votes("GARBAGE LINE\nUFCS_CURR: BTB_TEMP_OVER_VOTER: en=2 v=abc\n");
    assert_eq!(r_bad.vote, None);
    assert_eq!(r_bad.malformed_lines, 2);

    // Active tracker deduplicates identical observations & logs KERNEL_SAFETY_ACTIVE
    let mut tracker = KernelSafetyShadowTracker::default();
    let l1 = tracker.observe(15, &r1, BusMa(8000));
    assert_eq!(l1.len(), 1);
    assert!(l1[0].contains("KERNEL_SAFETY_ACTIVE") && l1[0].contains("SUB_BTB_TEMP_VOTER"));
    assert!(tracker.observe(15, &r1, BusMa(7500)).is_empty());
    let l_clr = tracker.observe(15, &r0, BusMa(7500));
    assert_eq!(l_clr.len(), 1);
    assert!(l_clr[0].contains("cleared"));

    // Promoted Stage B integration: active KernelSafety vote caps PID output & enforces hard_stop=0
    let cfg = Config::default();
    let eff15 = compute_eff_thresholds(&cfg, 15);
    // out_cable 验证“粗调区覆盖到 cap（9100）”的旧口径：全局默认已改为 85，这里显式用 100。
    let cfg100 = Config { ramp_coarse_below_pct: 100, ..Default::default() };
    let eff15_100 = compute_eff_thresholds(&cfg100, 15);
    let mut g_ks = GaugeTracker::default();
    g_ks.update_sample(CellMv(4000), CellMa(3000), CellSeries::S2, true, 1000);
    g_ks.update_sample(CellMv(4050), CellMa(5000), CellSeries::S2, true, 2000);
    let mut pid_ks = PidState::default();
    let out_cap = pid_ks.t_step_ctx(
        &cfg,
        &eff15,
        &g_ks,
        15,
        2,
        4050,
        5000,
        50,
        false,
        true,
        false,
        9100,
        9100,
        1000,
        0,
        5000,
        5000,
        PidStepContext {
            led_on: false,
            cool_mode: false,
            kernel_safety: Some(BusMa(3200)),
        },
    );
    assert_eq!(out_cap.target_current, 3200);
    assert!(out_cap.should_write);
    assert_eq!(out_cap.win_voter, VoteSource::KernelSafety);

    let out_stop = pid_ks.t_step_ctx(
        &cfg,
        &eff15,
        &g_ks,
        15,
        2,
        4050,
        3200,
        50,
        false,
        true,
        false,
        9100,
        9100,
        1000,
        0,
        3200,
        3200,
        PidStepContext {
            led_on: false,
            cool_mode: false,
            kernel_safety: Some(BusMa(0)),
        },
    );
    assert_eq!(out_stop.target_current, 0);
    assert!(out_stop.should_write);
    assert_eq!(out_stop.win_voter, VoteSource::KernelSafety);

    // Normal high CABLE_MAX_VOTER=12000mA never interferes with 9100mA CAP
    let out_cable = pid_ks.t_step_ctx(
        &cfg100,
        &eff15_100,
        &g_ks,
        15,
        2,
        4050,
        8800,
        50,
        false,
        true,
        false,
        9100,
        9100,
        1000,
        0,
        8800,
        8800,
        PidStepContext {
            led_on: false,
            cool_mode: false,
            kernel_safety: Some(BusMa(12000)),
        },
    );
    assert_eq!(out_cable.target_current, 9100);
    assert_eq!(out_cable.win_voter, VoteSource::Cap);

    // read_adapter_imax enforces en=1 check
    let (base, env) = make_temp_env("imax_en1");
    fs::write(
        env.vot_dir.join("UFCS_CURR/status"),
        "UFCS_CURR: ADAPTER_IMAX_VOTER:\t\t\ten=0 v=9100\n",
    )
    .unwrap();
    assert_eq!(read_adapter_imax(&env), 0);
    fs::write(
        env.vot_dir.join("UFCS_CURR/status"),
        "UFCS_CURR: ADAPTER_IMAX_VOTER:\t\t\ten=1 v=9100\n",
    )
    .unwrap();
    assert_eq!(read_adapter_imax(&env), 9100);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_phase3_cv_deadband_soft_ratchet_dual_term_and_1s_di_ibus() {
    // 1. CV steady-state deadband [setpoint - 5, setpoint] suppresses +1% raise even if stop_zone is tight
    let cfg = Config {
        stop_zone: 4558, // tight stop_zone to verify explicit CV deadband
        ..Config::default()
    };
    let eff = compute_eff_thresholds(&cfg, 15); // sp=4560, deadband=[4555, 4560]
    let mut g = GaugeTracker::default();
    g.update_sample(CellMv(4550), CellMa(3000), CellSeries::S2, true, 1000);
    g.update_sample(CellMv(4556), CellMa(3000), CellSeries::S2, true, 2000);
    let mut pid = PidState {
        integral: 100,
        last_error: 10,
        ..PidState::default()
    };
    let out_db = pid.t_step(&cfg, &eff, &g, 15, 2, 4556, 3000, 70, false, true, false, 9100, 9100, 1000, 0, 3000, 3000);
    assert_eq!(out_db.adjust, 0);
    assert_eq!(out_db.target_current, 3000);
    assert!(!out_db.should_write);

    // Above setpoint still steps down normally
    g.update_sample(CellMv(4562), CellMa(3000), CellSeries::S2, true, 3000);
    let out_dn = pid.t_step(&cfg, &eff, &g, 15, 2, 4562, 3000, 70, false, true, false, 9100, 9100, 1000, 0, 3000, 3000);
    assert_eq!(out_dn.adjust, -1);
    assert!(out_dn.target_current < 3000);

    // 2. Tiered soft ratchet on low/mid-SOC overvolt: caps raise, then smoothly releases below eff.warn
    let cfg_std = Config::default();
    let eff_std = compute_eff_thresholds(&cfg_std, 15);
    let mut pid_r = PidState::default();
    pid_r.latch_overvolt_soft_cap(BusMa(4500), false);
    assert_eq!(pid_r.ratchet.cap, Some(BusMa(4500)));
    pid_r.freeze_raise = false;
    let mut gr = GaugeTracker::default();
    gr.update_sample(CellMv(4440), CellMa(4200), CellSeries::S2, true, 1000);
    // Frame 1 below warn: soft_cap stays at 4500, coarse ramp paused -> capped <= 4500
    gr.update_sample(CellMv(4450), CellMa(4250), CellSeries::S2, true, 2000);
    let r1 = pid_r.t_step(&cfg_std, &eff_std, &gr, 15, 2, 4450, 4250, 50, false, true, false, 9100, 9100, 1000, 0, 4480, 4480);
    assert!(r1.target_current <= 4500);
    // Frame 2 below warn (2nd fresh stable hit): soft_cap gently lifts by 400mA -> 4900
    gr.update_sample(CellMv(4455), CellMa(4300), CellSeries::S2, true, 3000);
    let _ = pid_r.t_step(&cfg_std, &eff_std, &gr, 15, 2, 4455, 4300, 50, false, true, false, 9100, 9100, 1000, 0, r1.target_current, r1.target_current);
    assert_eq!(pid_r.ratchet.cap, Some(BusMa(4900)));

    // 3. Dual-condition full-charge termination (Scheme A unified ibat_ibus + 30s CV tail fallback)
    let mut ft = FullTermTracker::default();
    // 1S cell 2600mA -> ibat_ibus=1300 > 1100 -> no primary cutoff
    assert_eq!(
        ft.step(&cfg_std, &eff_std, FullTermSample { cv_only: true, ui_soc: 100, discharging: false, vbat: CellMv(4555), ibat_ibus: BusMa(1300), now_ms: 1000 }),
        FullTermOutcome::None
    );
    // 1S cell 2000mA -> ibat_ibus=1000 <= 1100 -> Primary after 3 ticks
    assert_eq!(ft.step(&cfg_std, &eff_std, FullTermSample { cv_only: true, ui_soc: 100, discharging: false, vbat: CellMv(4555), ibat_ibus: BusMa(1000), now_ms: 2000 }), FullTermOutcome::None);
    assert_eq!(ft.step(&cfg_std, &eff_std, FullTermSample { cv_only: true, ui_soc: 100, discharging: false, vbat: CellMv(4555), ibat_ibus: BusMa(1000), now_ms: 3000 }), FullTermOutcome::None);
    assert_eq!(ft.step(&cfg_std, &eff_std, FullTermSample { cv_only: true, ui_soc: 100, discharging: false, vbat: CellMv(4555), ibat_ibus: BusMa(1000), now_ms: 4000 }), FullTermOutcome::Primary);

    // Tail fallback at SOC=98, cv_only=true, vbat >= setpoint - 15, ibat_ibus <= 350 for 30s
    ft = FullTermTracker::default();
    assert_eq!(ft.step(&cfg_std, &eff_std, FullTermSample { cv_only: true, ui_soc: 98, discharging: false, vbat: CellMv(4545), ibat_ibus: BusMa(340), now_ms: 10_000 }), FullTermOutcome::None);
    assert_eq!(ft.step(&cfg_std, &eff_std, FullTermSample { cv_only: true, ui_soc: 98, discharging: false, vbat: CellMv(4548), ibat_ibus: BusMa(320), now_ms: 39_000 }), FullTermOutcome::None);
    assert_eq!(
        ft.step(&cfg_std, &eff_std, FullTermSample { cv_only: true, ui_soc: 98, discharging: false, vbat: CellMv(4550), ibat_ibus: BusMa(310), now_ms: 40_000 }),
        FullTermOutcome::TailFallback { duration_ms: 30_000 }
    );

    // 4. 1S GaugeTracker cross-regime 5V <-> 11V transition produces exact di_ibus=0
    let mut g1s = GaugeTracker::default();
    g1s.update_sample(CellMv(4100), CellMa(2000), CellSeries::S1, false, 1000); // 5V buck: ibus=2000
    assert_eq!(g1s.last_ibus, BusMa(2000));
    g1s.update_sample(CellMv(4150), CellMa(4000), CellSeries::S1, true, 2000);  // 11V 2:1 CP: ibus=2000
    assert_eq!(g1s.last_ibus, BusMa(2000));
    assert_eq!(g1s.di_ma, 2000);
    assert_eq!(g1s.di_ibus, 0);

    // 5. Relative thermal anti-windup margin
    assert_eq!(thermal_anti_windup_margin(BusMa(9100)), 600);
    assert_eq!(thermal_anti_windup_margin(BusMa(5000)), 600);
    assert_eq!(thermal_anti_windup_margin(BusMa(3000)), 360);
    assert_eq!(thermal_anti_windup_margin(BusMa(2000)), 300);
}

#[test]
fn test_phase3_proto_switch_and_cell_series_hot_reload() {
    let (base, env) = make_temp_env("p3_state_trans");
    let mut ctl = Controller::new(env.clone());
    assert_eq!(ctl.engine.policy.cell_series, CellSeries::S2);

    // Engage UFCS 15 via step_tick first so ActiveSession owns gauge/pid/target cleanly
    let out_eng = ctl.engine.step_tick(&TickObs {
        now_ms: 1000,
        adapter_power: 100_000,
        cpa_power: 100_000,
        batt: Some(BatteryLog {
            charge_type: 15,
            wired_online: 1,
            vbat_mv: 4300,
            ibat_ma: 6000,
            wired_vbus_mv: 10_000,
            ui_soc: 50,
            batt_temp: 350,
            ..Default::default()
        }),
        ..TickObs::default()
    });
    ctl.apply_tick_output(out_eng);
    assert_eq!(ctl.engine.active().unwrap().gauge.last_ibus, BusMa(6000));

    // 1. Hot-reload CELL_SERIES=0 -> CELL_SERIES=1 updates policy, eff, resets peak & resyncs gauge
    std::thread::sleep(std::time::Duration::from_millis(15));
    assert!(conf_update_keys(&env, &["CELL_SERIES=1".to_string()], false));
    ctl.reload_conf_if_changed();
    assert_eq!(ctl.engine.policy.cell_series, CellSeries::S1);
    assert_eq!(ctl.engine.policy.cell_series_source, "conf");
    assert_eq!(ctl.engine.active().unwrap().gauge.last_ibus, BusMa(3000));
    assert_eq!(ctl.engine.active().unwrap().gauge.di_ibus, 0);

    // 2. Direct PROTO_SWITCH (UFCS 15 -> PPS 8) clears UFCS_CURR, drops old ActiveSession & re-initializes PPS
    assert!(set_disable_node(&env, "UFCS_CURR", 1));
    {
        let a = ctl.engine.active_mut().unwrap();
        a.pid.integral = 180;
        a.pid.seen_warn_vbat = true;
        a.pid.ir_drop_hold = true;
        a.pid.ratchet.cap = Some(BusMa(4000));
        a.gauge.slow_mode = true;
    }
    let out_sw = ctl.engine.step_tick(&TickObs {
        now_ms: 50_000,
        adapter_power: 55_000,
        cpa_power: 55_000,
        batt: Some(BatteryLog {
            charge_type: 8,
            wired_online: 1,
            vbat_mv: 4320,
            ibat_ma: 2400, // 1S high-V => ibat_ibus=1200 => init=(1200+500)=1700
            wired_vbus_mv: 9000,
            ui_soc: 50,
            batt_temp: 350,
            ..Default::default()
        }),
        ..TickObs::default()
    });
    ctl.apply_tick_output(out_sw);
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("UFCS_CURR/force_active"))
            .unwrap()
            .trim(),
        "0"
    );
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("PPS_CURR/force_active"))
            .unwrap()
            .trim(),
        "1"
    );
    assert_eq!(ctl.engine.eff.setpoint, 4550);
    let a = ctl.engine.active().unwrap();
    assert_eq!(a.proto, FastProto::Pps);
    assert!(!a.pid.seen_warn_vbat);
    assert!(!a.pid.ir_drop_hold);
    assert_eq!(a.pid.ratchet.cap, None);
    assert!(!a.gauge.slow_mode);
    assert!(a.target.0 >= 1700);

    ctl.disarm_cleanup_for_test();
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_phase4_status_policy_caps_mt6993_3a_and_trimmed() {
    let (base, env) = make_temp_env("p4_policy_caps");

    // 1. MT6993 (PLG110, OVER_HIGH=500, 1S, 4550mV) with 15-col warm_stat
    fs::write(env.device_model_cache_file(), "hw1:PLG110\n").unwrap();
    fs::write(
        env.cvchg_param_dir.join("warm_stat"),
        "1 1 1 440 1 1 1 440 50 2 0 495 500 495 500\n",
    )
    .unwrap();
    // Lower user ENGAGE_MAX_TEMP to 460 -> POLICY_ENGAGE_MAX_TEMP must still expose device/kernel ceiling 495
    let (rc_set, set_out) = dispatch_webui(
        &env,
        &[
            "set_conf".into(),
            "ENGAGE_MAX_TEMP=460".into(),
            "ENGAGE_RESUME_TEMP=440".into(),
            "FULL_HOOK_MAX_TEMP=460".into(),
        ],
    );
    assert_eq!(rc_set, 0, "{}", set_out);
    let (rc, st) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    assert!(st.contains("POLICY_FV_DEFAULT=4550\n"));
    assert!(st.contains("POLICY_WARM_TARGET=495\n"));
    assert!(st.contains("POLICY_OVER_HIGH=500\n"));
    assert!(st.contains("POLICY_ENGAGE_MAX_TEMP=495\n"));
    assert!(st.contains("POLICY_TERM_CURR_SCOPE=bus_11v\n"));
    assert!(st.contains("CFG_ENGAGE_MAX_TEMP=460\n"));

    // 2. 3A low-FV device (PJD110: 4470mV, PPS clamp=4450, validate_max=4460, pps_cap=3000)
    fs::write(env.device_model_cache_file(), "hw1:PJD110\n").unwrap();
    let _ = fs::remove_file(&env.conf_path);
    fs::write(
        env.cvchg_param_dir.join("warm_stat"),
        "1 1 1 440 1 0 0 0 20 2 0\n",
    )
    .unwrap();
    let (rc2, st2) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc2, 0);
    assert!(st2.contains("POLICY_FV_DEFAULT=4470\n"));
    assert!(st2.contains("POLICY_PPS_CLAMP_MV=4450\n"));
    assert!(st2.contains("POLICY_PPS_VALIDATE_MAX_MV=4460\n"));
    assert!(st2.contains("POLICY_PPS_CAP_MAX=3000\n"));
    assert!(st2.contains("POLICY_WARM_TARGET=495\n"));
    assert!(st2.contains("POLICY_OVER_HIGH=510\n"));
    assert!(st2.contains("POLICY_ENGAGE_MAX_TEMP=495\n"));

    // 3. Trimmed device missing PPS_CURR, VOOC_DISABLE, shell_back, PLC_FORCE_BUCK
    fs::remove_dir_all(env.vot_dir.join("PPS_CURR")).unwrap();
    fs::remove_dir_all(env.vot_dir.join("VOOC_DISABLE")).unwrap();
    fs::remove_dir_all(env.vot_dir.join("PLC_FORCE_BUCK")).unwrap();
    fs::remove_dir_all(env.thermal_root.join("thermal_zone42")).unwrap();
    let _ = fs::remove_file(env.shell_back_cache_file());
    let (rc3, st3) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc3, 0);
    assert!(st3.contains("CAPS_UFCS=1\n"));
    assert!(st3.contains("CAPS_PPS=0\n"));
    assert!(st3.contains("CAPS_UFCS_DISABLE=1\n"));
    assert!(st3.contains("CAPS_VOOC_DISABLE=0\n"));
    assert!(st3.contains("CAPS_PPS_DISABLE=1\n"));
    assert!(st3.contains("CAPS_SHELL_INJECT=0\n"));
    assert!(st3.contains("CAPS_PLC_BUCK=0\n"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_phase4_state_ht_fast_path_and_cell_series_webui() {
    let (base, env) = make_temp_env("p4_state_cs");

    // 1. read_ht_active_fast prefers .state over cvchg.log
    fs::write(env.log_file(), "[12:00:00] HIGH_TEMP_HOLD temp=500\n").unwrap();
    fs::write(env.state_file(), "PHASE=engaged\nENGAGED=1\n").unwrap();
    assert!(!read_ht_active_fast(&env, 99999));

    fs::write(env.log_file(), "[12:00:00] ENGAGE type=15\n").unwrap();
    fs::write(env.state_file(), "PHASE=high_temp\nENGAGED=0\n").unwrap();
    assert!(read_ht_active_fast(&env, 99999));
    assert!(!read_ht_active_fast(&env, 0));

    // Missing .state falls back to cvchg.log
    fs::remove_file(env.state_file()).unwrap();
    fs::write(env.log_file(), "[12:00:00] HIGH_TEMP_RELEASE temp=500\n").unwrap();
    assert!(read_ht_active_fast(&env, 99999));

    // 2. CELL_SERIES read/write via webui set_conf
    let (rc_set1, out1) = dispatch_webui(&env, &["set_conf".into(), "CELL_SERIES=1".into()]);
    assert_eq!(rc_set1, 0, "{}", out1);
    let (rc_st1, st1) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc_st1, 0);
    assert!(st1.contains("CELL_SERIES=1\n"));
    assert!(st1.contains("CFG_CELL_SERIES=1\n"));

    let (rc_bad, out_bad) = dispatch_webui(&env, &["set_conf".into(), "CELL_SERIES=3".into()]);
    assert_ne!(rc_bad, 0);
    assert!(out_bad.contains("CODE=invalid_value\n"));

    let (rc_set0, _) = dispatch_webui(&env, &["set_conf".into(), "CELL_SERIES=0".into()]);
    assert_eq!(rc_set0, 0);
    let (rc_st0, st0) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc_st0, 0);
    assert!(st0.contains("CELL_SERIES=2\n"));
    assert!(st0.contains("CFG_CELL_SERIES=0\n"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_phase4_csv_series_metadata_and_prune_cache_reuse() {
    use std::os::unix::fs::MetadataExt;
    let (base, env) = make_temp_env("p4_csv_meta_cache");

    // Host is PJZ110 (2S). Write a 1S session CSV with `start series=1S` and a legacy CSV without `series=`.
    let csv_1s = "\
epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n\
1700000000,init,,,,,,,start series=1S\n\
1700000001,50,4000,-5000,350,10000,15,2500,adj=0 err=0 int=0\n\
1700000061,51,4000,-5000,352,10000,15,2500,adj=0 err=0 int=0\n";
    fs::write(env.log_dir.join("cvchg-run-1700000000.csv"), csv_1s).unwrap();

    let csv_legacy = "\
epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n\
1700001000,init,,,,,,,,start\n\
1700001001,50,4000,-5000,350,10000,15,5000,adj=0 err=0 int=0\n\
1700001061,51,4000,-5000,352,10000,15,5000,adj=0 err=0 int=0\n";
    fs::write(env.log_dir.join("cvchg-run-1700001000.csv"), csv_legacy).unwrap();

    // 1S CSV computes 1S power (4V * 5A = 20.0W, 60s => 0.33Wh) even on a 2S host
    let (rc1, out1) = dispatch_webui(&env, &["csv_read".into(), "cvchg-run-1700000000.csv".into()]);
    assert_eq!(rc1, 0, "{}", out1);
    assert!(out1.contains("CELL_SERIES=1\n"), "{}", out1);
    assert!(out1.contains("PEAK_W=20.0\n"), "{}", out1);
    assert!(out1.contains("CHARGE_WH=0.33\n"), "{}", out1);

    // Legacy CSV without `series=` falls back to host 2S policy (2 * 4V * 5A = 40.0W, 60s => 0.67Wh)
    let (rc2, out2) = dispatch_webui(&env, &["csv_read".into(), "cvchg-run-1700001000.csv".into()]);
    assert_eq!(rc2, 0, "{}", out2);
    assert!(out2.contains("CELL_SERIES=2\n"), "{}", out2);
    assert!(out2.contains("PEAK_W=40.0\n"), "{}", out2);
    assert!(out2.contains("CHARGE_WH=0.67\n"), "{}", out2);

    // V3.3.0 4G（A08/纠偏 2）：`#v2` 缓存命中 rows=50 → 免解压保留；真实 gzip 空会话（header+init）
    // → 实时重读确认 0 条真实数据行后删除；损坏假 gzip 即使缓存写 0 → 实时重读失败安全保留。
    let gz_keep = env.log_dir.join("cvchg-run-1700002000.csv.gz");
    let gz_drop = env.log_dir.join("cvchg-run-1700003000.csv.gz");
    let gz_bad = env.log_dir.join("cvchg-run-1700004000.csv.gz");
    fs::write(&gz_keep, b"not_valid_gzip_keep").unwrap();
    let empty_plain = base.join("empty_session.csv");
    fs::write(
        &empty_plain,
        "epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n1700000000.0,init,,,,,,,start series=2S\n",
    )
    .unwrap();
    let gz_out = Command::new("gzip")
        .args(["-9", "-c"])
        .arg(&empty_plain)
        .output()
        .expect("gzip available in test env");
    assert!(gz_out.status.success());
    fs::write(&gz_drop, &gz_out.stdout).unwrap();
    fs::write(&gz_bad, b"not_valid_gzip_drop").unwrap();
    let m_keep = fs::metadata(&gz_keep).unwrap();
    let m_drop = fs::metadata(&gz_drop).unwrap();
    let m_bad = fs::metadata(&gz_bad).unwrap();
    let cache_body = format!(
        "#v3\ncvchg-run-1700002000.csv.gz|{}|{}|50|0|0|0|2\ncvchg-run-1700003000.csv.gz|{}|{}|0|0|0|0|2\ncvchg-run-1700004000.csv.gz|{}|{}|0|0|0|0|2\n",
        m_keep.len(),
        m_keep.mtime(),
        m_drop.len(),
        m_drop.mtime(),
        m_bad.len(),
        m_bad.mtime()
    );
    fs::write(env.csv_cache_file(), cache_body).unwrap();

    let (rc_pr, out_pr) = dispatch_webui(&env, &["csv_prune_empty".into()]);
    assert_eq!(rc_pr, 0, "{}", out_pr);
    assert!(out_pr.contains("DELETED=1\n"), "{}", out_pr);
    assert!(gz_keep.is_file(), "cached 50-row gz must be kept without gzip -dc");
    assert!(!gz_drop.exists(), "real empty-session gz must be pruned after realtime re-read");
    assert!(gz_bad.is_file(), "corrupt gz must be preserved even if cache claims 0");
    let updated_cache = fs::read_to_string(env.csv_cache_file()).unwrap();
    assert!(updated_cache.starts_with("#v3\n"), "{}", updated_cache);
    assert!(updated_cache.contains("cvchg-run-1700002000.csv.gz|"));
    assert!(!updated_cache.contains("cvchg-run-1700003000.csv.gz|"));
    assert!(!updated_cache.contains("cvchg-run-1700004000.csv.gz|"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_scheme_c_plus_issue2_pps_screen_on_shunt_and_zone2_transitions() {
    let cfg = Config::default();
    let eff = compute_eff_thresholds(&cfg, 8); // OP13 PPS: sp=4550, warn=4495, stop=4530, pre_warn=4435

    // 1. Issue #2 replay: OP13 55W PPS screen-on (led_on=true), vbat=4000..4350mV,
    // heavy load shunting ibat down to 49..1200mA + transient discharge spike.
    // Target MUST NOT collapse to 1200-1500mA and MUST climb smoothly to 5000mA.
    let mut g = GaugeTracker::default();
    let mut pid = PidState::default();
    g.update_sample(CellMv(4171), CellMa(3760), CellSeries::S2, true, 1000);
    let mut tgt = 4090;
    let mut wr = 4090;
    let issue2_ticks: &[(i64, i64, i64, bool)] = &[
        (4058, 900, 45, false),
        (4020, 49, 45, false),
        (4000, 0, 45, true), // transient discharging spike
        (4018, 197, 45, false),
        (4045, 650, 46, false),
        (4310, 480, 76, false), // vbat >= 4300 && soc >= 75: previously slammed to 1200mA!
        (4350, 320, 78, false),
    ];
    for (i, &(vbat, ibat, soc, disch)) in issue2_ticks.iter().enumerate() {
        let ts = 2000 + (i as u64) * 1000;
        g.update_sample(CellMv(vbat), CellMa(ibat), CellSeries::S2, true, ts);
        pid.observe_dynamics(&eff, &g, CellSeries::S2, CellMv(vbat), true, true);
        let env = compute_pps_envelope_with_ctx(
            &eff,
            &g,
            8,
            vbat,
            ibat,
            soc,
            disch,
            true,
            PpsEnvContext {
                led_on: true,
                cool_mode: false,
                high_r_mode: pid.dcir.high_r_mode,
                ir_drop_hold: pid.ir_drop_hold,
                target_current: tgt,
                            ..PpsEnvContext::default()
        },
        );
        assert_eq!(env, 0, "Zone 1 open-CC must not cap by ibat at tick {}", i);
        let out = pid.t_step_ctx_raw(
            &cfg,
            &eff,
            &g,
            8,
            2,
            vbat,
            ibat,
            soc,
            disch,
            true,
            false,
            5000,
            5000,
            1000,
            env,
            tgt,
            wr,
            PidStepContext {
                led_on: true,
                cool_mode: false,
                kernel_safety: None,
            },
        );
        assert!(
            out.target_current >= 4090,
            "Issue #2 regression: target dropped to {} at tick {}",
            out.target_current,
            i
        );
        tgt = out.target_current;
        if out.should_write {
            wr = out.target_current;
        }
    }
    assert_eq!(tgt, 5000, "screen-on 55W PPS must still ramp cleanly to 5000mA cap");

    // 2. Zone 2 (4435 <= vbat < 4495) under screen-on load:
    //    - Small +8mV jitter at 4450mV freezes target at 4500mA (no pullback, no further raise).
    let mut g2 = GaugeTracker::default();
    let mut pid2 = PidState::default();
    g2.update_sample(CellMv(4442), CellMa(1780), CellSeries::S2, true, 1000);
    g2.update_sample(CellMv(4450), CellMa(1800), CellSeries::S2, true, 2000);
    let env_z2 = compute_pps_envelope_with_ctx(
        &eff,
        &g2,
        8,
        4450,
        1800,
        78,
        false,
        true,
        PpsEnvContext {
            led_on: true,
            target_current: 4500,
            ..PpsEnvContext::default()
        },
    );
    assert_eq!(env_z2, 4500, "Zone 2 screen-on must freeze without pulling back to 2300mA");
    let o_z2 = pid2.t_step_ctx(
        &cfg,
        &eff,
        &g2,
        8,
        2,
        4450,
        1800,
        78,
        false,
        true,
        false,
        5000,
        5000,
        1000,
        env_z2,
        4500,
        4500,
        PidStepContext {
            led_on: true,
            cool_mode: false,
            kernel_safety: None,
        },
    );
    assert_eq!(o_z2.target_current, 4500);
    assert!(!o_z2.should_write);

    //    - Sudden screen-off load relief pushing vbat 4450 -> 4480 (+30mV, >= 25mV & projects >= eff.warn):
    //      Zone 2 rising_fast immediately engages base_env = ibat + 500 even before crossing 4495mV.
    g2.update_sample(CellMv(4480), CellMa(3100), CellSeries::S2, true, 3000);
    let env_relief = compute_pps_envelope_with_ctx(
        &eff,
        &g2,
        8,
        4480,
        3100,
        78,
        false,
        true,
        PpsEnvContext {
            led_on: false,
            target_current: 4500,
            ..PpsEnvContext::default()
        },
    );
    assert_eq!(env_relief, 3600);

    //    - Screen-off in tight Zone 2 (4470mV >= eff.warn - 30 = 4465mV) smoothly pulls down to ibat+500.
    g2.update_sample(CellMv(4470), CellMa(2600), CellSeries::S2, true, 4000);
    let env_tight = compute_pps_envelope_with_ctx(
        &eff,
        &g2,
        8,
        4470,
        2600,
        78,
        false,
        true,
        PpsEnvContext {
            led_on: false,
            target_current: 4500,
            ..PpsEnvContext::default()
        },
    );
    assert_eq!(env_tight, 3100);

    //    - Entering Zone 3 (vbat >= 4495mV): hard overvoltage envelope ibat + 250 regardless of led_on.
    g2.update_sample(CellMv(4498), CellMa(3200), CellSeries::S2, true, 5000);
    let env_z3 = compute_pps_envelope_with_ctx(
        &eff,
        &g2,
        8,
        4498,
        3200,
        78,
        false,
        true,
        PpsEnvContext {
            led_on: true,
            target_current: 4500,
            ..PpsEnvContext::default()
        },
    );
    assert_eq!(env_z3, 3450);

    // 3. Bounded envelope-band PpsHold (PPS_HOLD_MAX_MS = 2500ms) releases after 3 ticks under cool_mode
    //    so heavy shunt cannot freeze PpsHold indefinitely.
    let mut g_b = GaugeTracker::default();
    let mut pid_b = PidState::default();
    g_b.update_sample(CellMv(4000), CellMa(1000), CellSeries::S2, true, 1000);
    g_b.update_sample(CellMv(4005), CellMa(1000), CellSeries::S2, true, 2000);
    let mut released = false;
    for step_i in 0..4 {
        let out_b = pid_b.t_step_ctx(
            &cfg,
            &eff,
            &g_b,
            8,
            2,
            4005,
            1000,
            45,
            false,
            true,
            false,
            5000,
            5000,
            1000,
            1700, // pps_env slightly above target_current=1600, target >= ibat+450=1450 -> raw_pps_hold
            1600,
            1600,
            PidStepContext {
                led_on: true,
                cool_mode: true,
                kernel_safety: None,
            },
        );
        if step_i < 3 {
            assert_eq!(out_b.target_current, 1600);
            assert!(!out_b.should_write);
        } else {
            assert_eq!(out_b.target_current, 1700);
            assert!(out_b.should_write);
            released = true;
        }
    }
    assert!(released);
    assert_eq!(PPS_HOLD_MAX_MS, 2500);
    assert_eq!(PPS_RAMP_SETTLE_MS, 2000);
    assert_eq!(PPS_PRE_WARN_MARGIN_MV, 60);
    assert_eq!(PPS_PRE_WARN_HIGH_R_MARGIN_MV, 120);

    // 4. ThermalState anti-windup bypass when screen-on shunt depresses ibat while Thermal is limiting.
    let mut th_norm = ThermalState::default();
    let mut th_byp = ThermalState::default();
    th_norm.init = true;
    th_norm.ith_cur = 3000;
    th_norm.reset_window(450, 1000);
    th_byp.init = true;
    th_byp.ith_cur = 3000;
    th_byp.reset_window(450, 1000);
    // After 20s cooling to 42.0C (err = -30, slope < 0) with low ibat=800 (< 3000-600):
    let c_norm = th_norm.step(ThermalInput {
        temp: Temp01C(420),
        cap: BusMa(5000),
        floor: BusMa(910),
        target: Temp01C(450),
        now_ms: 21_000,
        cv_only: false,
        discharging: false,
        v_high_ok: true,
        ibat_ibus: BusMa(800),
        bypass_anti_windup: false,
    });
    let c_byp = th_byp.step(ThermalInput {
        temp: Temp01C(420),
        cap: BusMa(5000),
        floor: BusMa(910),
        target: Temp01C(450),
        now_ms: 21_000,
        cv_only: false,
        discharging: false,
        v_high_ok: true,
        ibat_ibus: BusMa(800),
        bypass_anti_windup: true,
    });
    assert_eq!(c_norm.0, 3000, "screen-off anti-windup must hold ceiling when ibat << ith_cur");
    assert!(c_byp.0 > 3000, "screen-on Thermal-limited bypass must allow ceiling recovery");

    // 5. BatteryLog led_on parsing + screen-on low-V CV_ONLY protection via real step_tick.
    let (base, env) = make_temp_env("scheme_c_cv_led");
    let blog = read_battery_log(&env).unwrap();
    assert!(blog.led_on, "fixture led_on=1 must parse as true");

    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    // Engage at SOC=84 with target ramped up to 4200, then cross SOC=86 while led_on=true at 4250mV
    let _ = ctl.engine.step_tick(&TickObs {
        now_ms: 1000,
        adapter_power: 55_000,
        cpa_power: 55_000,
        batt: Some(BatteryLog {
            charge_type: 8,
            wired_online: 1,
            wired_vbus_mv: 9000,
            ui_soc: 84,
            vbat_mv: 4240,
            ibat_ma: 4200,
            batt_temp: 350,
            led_on: true,
            ..Default::default()
        }),
        ..TickObs::default()
    });
    ctl.engine.active_mut().unwrap().target = BusMa(4200);
    let _ = ctl.engine.step_tick(&TickObs {
        now_ms: 2000,
        adapter_power: 55_000,
        cpa_power: 55_000,
        batt: Some(BatteryLog {
            charge_type: 8,
            wired_online: 1,
            wired_vbus_mv: 9000,
            ui_soc: 86,
            vbat_mv: 4250,
            ibat_ma: 900,
            batt_temp: 350,
            led_on: true,
            ..Default::default()
        }),
        ..TickObs::default()
    });
    let a = ctl.engine.active().unwrap();
    assert!(a.cv_stage.is_cv_only());
    assert_eq!(
        a.target.0, 4200,
        "screen-on CV_ONLY at low vbat must freeze raise without slashing target to ibat=900"
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_scheme_c_plus_low_temp_cool_mode_and_online_high_r_replays() {
    assert_eq!(LOW_TEMP_HOLD_01C, 150);
    assert_eq!(LOW_TEMP_RESUME_01C, 170);
    assert_eq!(COOL_TEMP_MAX_01C, 220);
    assert_eq!(HIGH_R_COARSE_CAP_MA, 150);

    let cfg = Config::default();
    let eff15 = compute_eff_thresholds(&cfg, 15); // sp=4560, warn=4500
    let eff8 = compute_eff_thresholds(&cfg, 8); // sp=4550, warn=4495

    // 1. WebUI phase recognizes `low_temp` state cleanly.
    let (base, env) = make_temp_env("scheme_c_low_temp");
    fs::write(env.state_file(), "PHASE=low_temp\nENGAGED=0\n").unwrap();
    let (rc, st) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    // Service/ctl pids are 0 in mock env unless ctl is alive; verify state_file phase mapping doesn't break status
    assert!(st.contains("BATT_TEMP="));
    let _ = fs::remove_dir_all(&base);

    // 2. Community replay A: Realme GT7 Pro 17C cool UFCS high-IR log (cvchg-run-1797560864 rows 240..243)
    //    High resistance (167 mOhm + 102 mOhm at vbat >= 4200mV, |di| >= 500mA within 15s) latches high_r_mode;
    //    cool_mode (<22.0C) caps coarse step to <=150mA and engages slope_brake.
    let mut g_gt = GaugeTracker::default();
    let mut pid_gt = PidState::default();
    g_gt.update_sample(CellMv(4285), CellMa(680), CellSeries::S2, true, 1000);
    g_gt.update_sample(CellMv(4397), CellMa(1348), CellSeries::S2, true, 2000); // dv=+112, di=+668 -> 167 mOhm (hit 1)
    pid_gt.observe_dynamics(&eff15, &g_gt, CellSeries::S2, CellMv(4397), true, false);
    assert!(!pid_gt.dcir.high_r_mode);
    assert_eq!(pid_gt.dcir.hits, 1);

    // Next tick: 4397 -> 4492 (+95mV), 1348 -> 2272 (+924mA) -> 102 mOhm (hit 2 within 15s => high_r_mode latched!)
    // Also 4492 + 95 = 4587 >= eff.warn (4500) => slope_brake pauses coarse AND re-enables full KD braking!
    g_gt.update_sample(CellMv(4492), CellMa(2272), CellSeries::S2, true, 3000);
    let o_gt = pid_gt.t_step_ctx(
        &cfg,
        &eff15,
        &g_gt,
        15,
        2,
        4492,
        2272,
        57,
        false,
        true,
        false,
        10909,
        10909,
        1000,
        0,
        2500,
        2500,
        PidStepContext {
            led_on: false,
            cool_mode: true,
            kernel_safety: None,
        },
    );
    assert!(pid_gt.dcir.high_r_mode, "GT7Pro 17C high-IR must latch high_r_mode");
    assert!(
        o_gt.target_current <= 2525,
        "slope_brake + KD must prevent +500mA jump at 4492mV (+95mV), got {}",
        o_gt.target_current
    );

    // Even at low voltage (4100mV) with steady dv=0, cool_mode / high_r_mode caps UFCS coarse step to 150mA.
    g_gt.update_sample(CellMv(4100), CellMa(1200), CellSeries::S2, true, 4000);
    pid_gt.last_error = eff15.setpoint - 4100;
    let o_cool_step = pid_gt.t_step_ctx(
        &cfg,
        &eff15,
        &g_gt,
        15,
        2,
        4100,
        1200,
        55,
        false,
        true,
        false,
        10909,
        10909,
        1000,
        0,
        2500,
        2500,
        PidStepContext {
            led_on: false,
            cool_mode: true,
            kernel_safety: None,
        },
    );
    assert_eq!(o_cool_step.target_current, 2650, "coarse must be capped at +150mA");

    // 2b. Real-device 33W UFCS false-positive guard (OP13 34.8C low-V load jitter at 3870/3933mV, 23s apart)
    //     plus >15s hit-window decay at high voltage MUST NOT falsely latch high_r_mode.
    let mut g_33 = GaugeTracker::default();
    let mut pid_33 = PidState::default();
    g_33.update_sample(CellMv(3931), CellMa(2907), CellSeries::S2, true, 1000);
    g_33.update_sample(CellMv(3870), CellMa(2376), CellSeries::S2, true, 2000); // vbat < 4200 -> ignored
    pid_33.observe_dynamics(&eff15, &g_33, CellSeries::S2, CellMv(3870), true, false);
    g_33.update_sample(CellMv(3893), CellMa(2225), CellSeries::S2, true, 24_000);
    g_33.update_sample(CellMv(3933), CellMa(2650), CellSeries::S2, true, 25_000); // vbat < 4200, |di|<500, r=94 -> ignored
    pid_33.observe_dynamics(&eff15, &g_33, CellSeries::S2, CellMv(3933), true, false);
    assert!(!pid_33.dcir.high_r_mode);
    assert_eq!(pid_33.dcir.hits, 0);

    // Even at high-V >= 4200mV, two isolated spikes > 15s apart decay hit counter back to 1 (no latch).
    g_33.update_sample(CellMv(4250), CellMa(2000), CellSeries::S2, true, 30_000);
    g_33.update_sample(CellMv(4310), CellMa(2550), CellSeries::S2, true, 31_000); // dv=+60, di=+550 -> 109 mOhm (hit 1)
    pid_33.observe_dynamics(&eff15, &g_33, CellSeries::S2, CellMv(4310), true, false);
    assert_eq!(pid_33.dcir.hits, 1);
    g_33.update_sample(CellMv(4260), CellMa(2000), CellSeries::S2, true, 50_000);
    g_33.update_sample(CellMv(4320), CellMa(2550), CellSeries::S2, true, 51_000); // 20s later (>15s) -> resets to hit 1
    pid_33.observe_dynamics(&eff15, &g_33, CellSeries::S2, CellMv(4320), true, false);
    assert!(!pid_33.dcir.high_r_mode);
    assert_eq!(pid_33.dcir.hits, 1);

    // Timer Reset default vbat margin is 25mV (4560 - 25 = 4535mV covers 100W 180s throttle plateau at 4510..4535mV)
    assert_eq!(cfg.timer_reset_vbat_margin, 25);
    assert!(4511 <= eff15.setpoint - cfg.timer_reset_vbat_margin);
    assert!(4535 <= eff15.setpoint - cfg.timer_reset_vbat_margin);

    // 3. Community replay B: OP13 700-cycle aging battery at 27.7C (cool_mode=false, r ~ 156 mOhm)
    //    Proves online high_r_mode latches at room temp, shifts PPS pre_warn to eff.warn-120 (4375mV),
    //    persists across TIMER_RESET, and clears on PROTO_SWITCH.
    let mut g_age = GaugeTracker::default();
    let mut pid_age = PidState::default();
    g_age.update_sample(CellMv(4544), CellMa(2661), CellSeries::S2, true, 1000);
    g_age.update_sample(CellMv(4395), CellMa(1709), CellSeries::S2, true, 2000); // dv=-149, di=-952 -> 156 mOhm (hit 1)
    pid_age.observe_dynamics(&eff15, &g_age, CellSeries::S2, CellMv(4395), true, false);
    g_age.update_sample(CellMv(4475), CellMa(2220), CellSeries::S2, true, 3000); // dv=+80, di=+511 -> 156 mOhm (hit 2)
    pid_age.observe_dynamics(&eff15, &g_age, CellSeries::S2, CellMv(4475), true, false);
    assert!(pid_age.dcir.high_r_mode);
    assert!(pid_age.dcir.last_r_mohm >= 150);

    // Under high_r_mode, PPS pre_warn shifts to 4495 - 120 = 4375mV, so at 4390mV it returns base_env (not 0).
    let env_hr = compute_pps_envelope_with_ctx(
        &eff8,
        &g_age,
        8,
        4390,
        1800,
        65,
        false,
        true,
        PpsEnvContext {
            led_on: true,
            cool_mode: false,
            high_r_mode: pid_age.dcir.high_r_mode,
            ir_drop_hold: false,
            target_current: 4000,
                        ..PpsEnvContext::default()
        },
    );
    assert_eq!(env_hr, 2300, "high_r_mode must apply early PPS buffer at eff.warn-120mV");

    // Persists across TIMER_RESET, resets on PROTO_SWITCH.
    pid_age.reset_after_timer_reset(&eff15, CellMv(4100), 4000);
    assert!(pid_age.dcir.high_r_mode);
    pid_age.reset_for_proto_switch(5000);
    assert!(!pid_age.dcir.high_r_mode);
    assert_eq!(pid_age.dcir.hits, 0);

    // 4. Healthy room-temp battery (30-50 mOhm, both 2S and 1S) NEVER falsely latches high_r_mode.
    let mut g_ok = GaugeTracker::default();
    let mut pid_ok = PidState::default();
    g_ok.update_sample(CellMv(4000), CellMa(1500), CellSeries::S2, true, 1000);
    g_ok.update_sample(CellMv(4045), CellMa(2500), CellSeries::S2, true, 2000); // 45 mOhm
    pid_ok.observe_dynamics(&eff15, &g_ok, CellSeries::S2, CellMv(4045), true, false);
    g_ok.update_sample(CellMv(4085), CellMa(3500), CellSeries::S2, true, 3000); // 40 mOhm
    pid_ok.observe_dynamics(&eff15, &g_ok, CellSeries::S2, CellMv(4085), true, false);
    assert!(!pid_ok.dcir.high_r_mode);

    let mut g_1s = GaugeTracker::default();
    let mut pid_1s = PidState::default();
    g_1s.update_sample(CellMv(4000), CellMa(4000), CellSeries::S1, true, 1000);
    g_1s.update_sample(CellMv(4060), CellMa(6000), CellSeries::S1, true, 2000); // 60mV / 2000mA cell = 30 mOhm
    pid_1s.observe_dynamics(&eff15, &g_1s, CellSeries::S1, CellMv(4060), true, false);
    g_1s.update_sample(CellMv(4120), CellMa(8000), CellSeries::S1, true, 3000); // 30 mOhm
    pid_1s.observe_dynamics(&eff15, &g_1s, CellSeries::S1, CellMv(4120), true, false);
    assert!(!pid_1s.dcir.high_r_mode);
}

#[test]
fn test_dtbo_ufcs_cap_calibration_platform_gate_svooc_warn_and_idle_target_clear() {
    use crate::device::BUILTIN_PROFILES;

    // 1. 产品机型表仅保留 PKR110（梦华 V3.0）；其余机型夹具仅存在于 #[cfg(test)] test_fixtures。
    assert_eq!(BUILTIN_PROFILES.len(), 1);
    let mut low_ufcs_count = 0usize;
    for p in BUILTIN_PROFILES {
        assert!(
            (3000..=13700).contains(&p.ufcs_cap_max_ma),
            "model={} ufcs_cap_max_ma={} out of DTBO range",
            p.model,
            p.ufcs_cap_max_ma
        );
        assert!(
            (67..=120).contains(&p.vooc_max_w),
            "model={} vooc_max_w={} out of range",
            p.model,
            p.vooc_max_w
        );
        let pol = DevicePolicy::from_profile(p, "6.6-android15-8-4k");
        if pol.ufcs_below_svooc() {
            low_ufcs_count += 1;
        }
    }
    assert_eq!(low_ufcs_count, 0, "PKR110 keeps UFCS_CAP_MAX=13700, not below SVOOC");

    // Spot-check representative models
    let op13 = lookup_profile("PJZ110").unwrap();
    assert_eq!((op13.ufcs_cap_max_ma, op13.vooc_max_w), (9100, 100));
    let op15 = lookup_profile("PLK110").unwrap();
    assert_eq!((op15.ufcs_cap_max_ma, op15.vooc_max_w), (10900, 120));
    let op12 = lookup_profile("PJD110").unwrap();
    assert_eq!((op12.ufcs_cap_max_ma, op12.vooc_max_w), (3000, 100));
    let fx8 = lookup_profile("PKB110").unwrap();
    assert_eq!((fx8.ufcs_cap_max_ma, fx8.vooc_max_w), (4000, 80));
    let neo7 = lookup_profile("RMX5060").unwrap();
    assert_eq!((neo7.ufcs_cap_max_ma, neo7.vooc_max_w), (4000, 80));

    // 2. Manual UFCS_CAP_MAX=13700 still validates & saves cleanly on OP13 (default=9100)
    let (base, env) = make_temp_env("dtbo_cap_svooc");
    let pol_op13 = DevicePolicy::resolve(&env, 0);
    assert_eq!(pol_op13.ufcs_cap_max, BusMa(9100));
    assert!(!pol_op13.ufcs_below_svooc());
    let (rc_oc, out_oc) = dispatch_webui(&env, &["set_conf".into(), "UFCS_CAP_MAX=13700".into()]);
    assert_eq!(rc_oc, 0, "manual 13700mA must still be allowed: {}", out_oc);
    let (rc_too_hi, out_hi) = dispatch_webui(&env, &["set_conf".into(), "UFCS_CAP_MAX=13701".into()]);
    assert_ne!(rc_too_hi, 0);
    assert!(out_hi.contains("DETAIL=UFCS_CAP_MAX"));

    // 3. Low-UFCS device (PJD110: UFCS 33W vs SVOOC 100W) emits POLICY_UFCS_LT_SVOOC=1 in webui status
    fs::write(env.device_model_cache_file(), "hw1:PJD110\n").unwrap();
    let (rc_st, st_op12) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc_st, 0);
    assert!(st_op12.contains("POLICY_UFCS_CAP_MAX=3000\n"), "{}", st_op12);
    assert!(st_op12.contains("POLICY_UFCS_MAX_W=33\n"), "{}", st_op12);
    assert!(st_op12.contains("POLICY_SVOOC_MAX_W=100\n"), "{}", st_op12);
    assert!(st_op12.contains("POLICY_UFCS_LT_SVOOC=1\n"), "{}", st_op12);

    // 4. Unknown Oplus device dynamically derives ufcs_cap_max & vooc_max_w from UFCS_CURR:MAX_VOTER + device_power
    fs::write(env.device_model_cache_file(), "hw1:UNKNOWN_OPLUS_X\n").unwrap();
    fs::write(
        env.vot_dir.join("UFCS_CURR/status"),
        "UFCS_CURR: MAX_VOTER:\t\t\ten=1 v=4000\nUFCS_CURR: effective=MAX_VOTER type=Min v=4000\n",
    )
    .unwrap();
    fs::write(env.adp_file.parent().unwrap().join("device_power"), "80000\n").unwrap();
    let pol_unk = DevicePolicy::resolve(&env, 0);
    assert_eq!(pol_unk.ufcs_cap_max, BusMa(4000));
    assert_eq!(pol_unk.vooc_max_w, 80);
    assert_eq!(pol_unk.ufcs_max_w(), 44);
    assert!(pol_unk.ufcs_below_svooc());

    // 5. Non-Oplus device (missing vot_dir) fails check_platform_support cleanly
    let mut non_oplus_env = env.clone();
    non_oplus_env.vot_dir = base.join("nonexistent_vot_dir");
    assert!(check_platform_support(&non_oplus_env).is_err());
    assert!(check_platform_support(&env).is_ok());

    // 6. write_state_file clears TARGET_MA=0 when not engaged (Idle phase automatically drops ActiveSession)
    fs::write(env.device_model_cache_file(), "hw1:PJZ110\n").unwrap();
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.engine.phase = ChargePhase::Idle;
    ctl.write_state_file();
    let state_txt = fs::read_to_string(env.state_file()).unwrap();
    assert!(state_txt.contains("PHASE=idle\n"), "{}", state_txt);
    assert!(
        state_txt.contains("TARGET_MA=0\n"),
        "idle/BUS_DROP state must not leak stale TARGET_MA: {}",
        state_txt
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v230_real_device_replays_3dmark_ir_drop_high_soc_ramp_and_100w_tr_plateau() {
    let cfg = Config::default();
    let eff8 = compute_eff_thresholds(&cfg, 8); // sp=4550, warn=4495, stop=4530
    let eff15 = compute_eff_thresholds(&cfg, 15); // sp=4560, warn=4500, stop=4530

    // ---- Replay #1: 3DMark SNL heavy GPU shunt at 83% PPS (cvchg-run-1797779940, 23:25:02..23:25:46) ----
    // Session previously reached 4550mV (`seen_warn_vbat=true`), then GPU load pulls ibat 1923->1138 (-785mA)
    // and vbat 4494->4430 (-64mV) while screen is ON (`led_on=true`).
    let mut g_3d = GaugeTracker::default();
    let mut pid_3d = PidState {
        seen_warn_vbat: true,
        integral: 200,
        last_error: eff8.setpoint - 4494,
        ..PidState::default()
    };
    g_3d.update_sample(CellMv(4494), CellMa(1923), CellSeries::S2, true, 1000);
    g_3d.update_sample(CellMv(4430), CellMa(1138), CellSeries::S2, true, 2000); // dv=-64, di=-785
    pid_3d.observe_dynamics(&eff8, &g_3d, CellSeries::S2, CellMv(4430), true, true);
    assert!(
        !pid_3d.ir_drop_hold,
        "screen-on GPU load shunt at high VBUS must NOT latch ir_drop_hold"
    );

    let mut tgt = 2619;
    let mut wr = 2619;
    let snl_ticks: &[(i64, i64)] = &[
        (4430, 1138),
        (4423, 522),
        (4414, 565),
        (4405, 552),
        (4370, 48),
    ];
    for (idx, &(vbat, ibat)) in snl_ticks.iter().enumerate() {
        g_3d.update_sample(
            CellMv(vbat),
            CellMa(ibat),
            CellSeries::S2,
            true,
            3000 + (idx as u64) * 1000,
        );
        pid_3d.observe_dynamics(&eff8, &g_3d, CellSeries::S2, CellMv(vbat), true, true);
        let env = compute_pps_envelope_with_ctx(
            &eff8,
            &g_3d,
            8,
            vbat,
            ibat,
            83,
            false,
            true,
            PpsEnvContext {
                led_on: true,
                cool_mode: false,
                high_r_mode: pid_3d.dcir.high_r_mode,
                ir_drop_hold: pid_3d.ir_drop_hold,
                target_current: tgt,
                            ..PpsEnvContext::default()
        },
        );
        let out = pid_3d.t_step_ctx_raw(
            &cfg,
            &eff8,
            &g_3d,
            8,
            2,
            vbat,
            ibat,
            83,
            false,
            true,
            false,
            5000,
            4986,
            1000,
            env,
            tgt,
            wr,
            PidStepContext {
                led_on: true,
                cool_mode: false,
                kernel_safety: None,
            },
        );
        assert!(
            out.target_current >= 2619,
            "3DMark SNL heavy load must NOT slash PPS target to 1200mA at tick {}: got {}",
            idx,
            out.target_current
        );
        tgt = out.target_current;
        if out.should_write {
            wr = out.target_current;
        }
    }

    // Even if ir_drop_hold IS latched (e.g. brief bus sag), screen-on non-rebound freezes without slashing,
    // whereas screen-off or fast rebound still enforces tight `base_env`.
    let env_ir_on = compute_pps_envelope_with_ctx(
        &eff8,
        &g_3d,
        8,
        4410,
        520,
        83,
        false,
        true,
        PpsEnvContext {
            led_on: true,
            cool_mode: false,
            high_r_mode: false,
            ir_drop_hold: true,
            target_current: 2619,
                        ..PpsEnvContext::default()
        },
    );
    assert_eq!(env_ir_on, 2619);
    // Low-V falling/steady ir_drop_hold freezes safely even with led_on=false (prevents
    // screen-off background-load 10W deadlock), while tight-zone (>= eff.warn - 30mV) or
    // fast upward rebound immediately clamps back to tight `base_env` (1200mA).
    let env_ir_off_low = compute_pps_envelope_with_ctx(
        &eff8,
        &g_3d,
        8,
        4410,
        520,
        83,
        false,
        true,
        PpsEnvContext {
            led_on: false,
            cool_mode: false,
            high_r_mode: false,
            ir_drop_hold: true,
            target_current: 2619,
            ..PpsEnvContext::default()
        },
    );
    assert_eq!(env_ir_off_low, 2619);
    let env_ir_off_tight = compute_pps_envelope_with_ctx(
        &eff8,
        &g_3d,
        8,
        4470,
        520,
        83,
        false,
        true,
        PpsEnvContext {
            led_on: false,
            cool_mode: false,
            high_r_mode: false,
            ir_drop_hold: true,
            target_current: 2619,
            ..PpsEnvContext::default()
        },
    );
    assert_eq!(env_ir_off_tight, 1200);
    let mut g_reb = GaugeTracker::default();
    g_reb.update_sample(CellMv(4380), CellMa(520), CellSeries::S2, true, 1000);
    g_reb.update_sample(CellMv(4410), CellMa(800), CellSeries::S2, true, 2000); // dv=+30 -> rising_fast!
    let env_ir_rebound = compute_pps_envelope_with_ctx(
        &eff8,
        &g_reb,
        8,
        4410,
        520,
        83,
        false,
        true,
        PpsEnvContext {
            led_on: true,
            cool_mode: false,
            high_r_mode: false,
            ir_drop_hold: true,
            target_current: 2619,
            ..PpsEnvContext::default()
        },
    );
    assert_eq!(env_ir_rebound, 1200);

    // Screen-off genuine IR collapse still latches ir_drop_hold cleanly.
    let mut pid_off = PidState {
        seen_warn_vbat: true,
        ..PidState::default()
    };
    let mut g_off = GaugeTracker::default();
    g_off.update_sample(CellMv(4540), CellMa(2600), CellSeries::S2, true, 1000);
    g_off.update_sample(CellMv(4440), CellMa(1700), CellSeries::S2, true, 2000);
    pid_off.observe_dynamics(&eff8, &g_off, CellSeries::S2, CellMv(4440), true, false);
    assert!(pid_off.ir_drop_hold);

    // ---- Replay #2: 89% high-SOC low-vbat plug-in gentle ramp (via real step_tick) ----
    assert_eq!(HIGH_SOC_GENTLE_COARSE_CAP_MA, 100);
    let (base, env) = make_temp_env("v230_high_soc_ramp");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let _ = ctl.engine.step_tick(&TickObs {
        now_ms: 1000,
        adapter_power: 100_000,
        cpa_power: 100_000,
        batt: Some(BatteryLog {
            charge_type: 15,
            wired_online: 1,
            wired_vbus_mv: 8953,
            ui_soc: 89,
            vbat_mv: 4482,
            ibat_ma: 1201,
            batt_temp: 431,
            ..Default::default()
        }),
        ..TickObs::default()
    });
    assert_eq!(ctl.engine.active().unwrap().cv_stage, CvStage::HighSocGentleRamp);
    assert_eq!(ctl.engine.target_ma(), 1213, "initial 1201mA + 1% fine step on conservative engage tick");

    // Next fresh frame below eff.warn (4482mV): coarse step capped at +100mA (1213 -> 1313)
    let _ = ctl.engine.step_tick(&TickObs {
        now_ms: 2000,
        adapter_power: 100_000,
        cpa_power: 100_000,
        batt: Some(BatteryLog {
            charge_type: 15,
            wired_online: 1,
            wired_vbus_mv: 8960,
            ui_soc: 89,
            vbat_mv: 4484,
            ibat_ma: 1205,
            batt_temp: 431,
            ..Default::default()
        }),
        ..TickObs::default()
    });
    assert_eq!(ctl.engine.target_ma(), 1313, "high-SOC deferred ramp must step gently by +100mA");

    // Reaching eff.stop (4530mV) latches CvOnly and clears HighSocGentleRamp
    ctl.engine.active_mut().unwrap().target = BusMa(2350);
    let _ = ctl.engine.step_tick(&TickObs {
        now_ms: 3000,
        adapter_power: 100_000,
        cpa_power: 100_000,
        batt: Some(BatteryLog {
            charge_type: 15,
            wired_online: 1,
            wired_vbus_mv: 9050,
            ui_soc: 89,
            vbat_mv: 4530,
            ibat_ma: 2300,
            batt_temp: 431,
            ..Default::default()
        }),
        ..TickObs::default()
    });
    assert!(ctl.engine.active().unwrap().cv_stage.is_cv_only());
    assert!(ctl.engine.target_ma() <= 2300, "CV_ONLY at stop must clamp <= ibat=2300, got {}", ctl.engine.target_ma());

    // Guard A: fresh plug-in at soc=89 with vbat >= eff.stop (4535mV) latches CvOnly immediately
    let mut ctl_hi = Controller::new(env.clone());
    ctl_hi.disarm_cleanup_for_test();
    let _ = ctl_hi.engine.step_tick(&TickObs {
        now_ms: 1000,
        adapter_power: 100_000,
        cpa_power: 100_000,
        batt: Some(BatteryLog {
            charge_type: 15,
            wired_online: 1,
            wired_vbus_mv: 9050,
            ui_soc: 89,
            vbat_mv: 4535,
            ibat_ma: 1500,
            batt_temp: 380,
            ..Default::default()
        }),
        ..TickObs::default()
    });
    assert!(ctl_hi.engine.active().unwrap().cv_stage.is_cv_only());

    // Guard B: already-engaged session crossing soc=85 at low vbat (4482mV) latches CvOnly immediately
    let mut ctl_eng = Controller::new(env.clone());
    ctl_eng.disarm_cleanup_for_test();
    let _ = ctl_eng.engine.step_tick(&TickObs {
        now_ms: 1000,
        adapter_power: 100_000,
        cpa_power: 100_000,
        batt: Some(BatteryLog {
            charge_type: 15,
            wired_online: 1,
            wired_vbus_mv: 9050,
            ui_soc: 84,
            vbat_mv: 4470,
            ibat_ma: 2600,
            batt_temp: 380,
            ..Default::default()
        }),
        ..TickObs::default()
    });
    let _ = ctl_eng.engine.step_tick(&TickObs {
        now_ms: 2000,
        adapter_power: 100_000,
        cpa_power: 100_000,
        batt: Some(BatteryLog {
            charge_type: 15,
            wired_online: 1,
            wired_vbus_mv: 9050,
            ui_soc: 85,
            vbat_mv: 4482,
            ibat_ma: 2600,
            batt_temp: 380,
            ..Default::default()
        }),
        ..TickObs::default()
    });
    assert!(ctl_eng.engine.active().unwrap().cv_stage.is_cv_only());
    let _ = fs::remove_dir_all(&base);

    // ---- Replay #3: OP13 100W 180s throttle plateau at 4510..4535mV (cvchg-run-1797763407) ----
    // Previously missed all 75s because `vbat < 4560 - 50 (4510)` missed `4510..4535mV` by 1mV.
    let mut pk = SustainedPeakTracker::default();
    for s in 0..=20u64 {
        pk.observe(BusMa(9100), s * 1000);
    }
    assert_eq!(pk.peak_ibus, BusMa(9100));
    let mut tr_hits = 0u32;
    for &vbat in &[4510_i64, 4511, 4521, 4535] {
        let vbat_ok = vbat <= eff15.setpoint - cfg.timer_reset_vbat_margin;
        let throttle_ok = eval_timer_reset_throttle(
            BusMa(9100),
            BusMa(9100),
            BusMa(9100),
            pk.peak_ibus,
            BusMa(7312),
        );
        assert!(vbat_ok && throttle_ok, "must qualify for TIMER_RESET at vbat={}", vbat);
        tr_hits += 1;
    }
    assert!(tr_hits >= 3, "3-tick debounce must trigger on 4510..4535mV plateau");
    // Above 4535mV (close to natural CV setpoint 4560mV), Timer Reset stays suppressed.
    assert!(
        !(4536 <= eff15.setpoint - cfg.timer_reset_vbat_margin),
        "4536mV must remain suppressed to protect CV tail"
    );
}

#[test]
fn test_wide_r_25se_slow_ramp_and_healthy_regressions() {
    assert_eq!(WIDE_R_MIN_DI_MA, 1500);
    assert_eq!(WIDE_R_MOHM_THRESH, 90);

    let cfg = Config::default();
    let eff8 = compute_eff_thresholds(&cfg, 8); // sp=4550, warn=4495

    // 1. Aging OP13 2S + CUKTECH 25SE slow PPS ramp (~250mA/s, 100 mOhm).
    //    Every single-frame |di|=250mA < 500mA, so single-frame DCIR stays at 0 hits,
    //    yet wide-window DCIR latches `high_r_mode` once di>=1500mA, span>=2s, vbat>=4250mV.
    let mut g_25se = GaugeTracker::default();
    let mut pid_25se = PidState::default();
    let ramp_25se: &[(i64, i64, u64)] = &[
        (4075, 750, 500),   // init sample (fresh=false)
        (4100, 1000, 1000), // wide_r anchor
        (4125, 1250, 2000),
        (4150, 1500, 3000),
        (4175, 1750, 4000),
        (4200, 2000, 5000),
        (4225, 2250, 6000),
        (4250, 2500, 7000), // di=1500, dv=150, span=6000ms, vbat=4250 -> 100 mOhm => latch!
    ];
    for &(vbat, ibat, t) in ramp_25se {
        g_25se.update_sample(CellMv(vbat), CellMa(ibat), CellSeries::S2, true, t);
        pid_25se.observe_dynamics(&eff8, &g_25se, CellSeries::S2, CellMv(vbat), true, false);
    }
    assert_eq!(pid_25se.dcir.hits, 0, "single-frame |di|=250mA must bypass single-frame detector");
    assert!(pid_25se.dcir.high_r_mode, "wide-window DCIR must latch aging 100mOhm slow ramp");
    assert_eq!(pid_25se.dcir.last_r_mohm, 100);

    // Once latched, PPS pre_warn shifts to eff.warn - 120 (4375mV), capping at base_env (not 0).
    let env_early = compute_pps_envelope_with_ctx(
        &eff8,
        &g_25se,
        8,
        4385,
        2500,
        72,
        false,
        true,
        PpsEnvContext {
            led_on: true,
            cool_mode: false,
            high_r_mode: pid_25se.dcir.high_r_mode,
            ir_drop_hold: false,
            target_current: 4200,
                        ..PpsEnvContext::default()
        },
    );
    assert_eq!(env_early, 3000);

    // 2. Boundary guards: below 4250mV, span < 2000ms, !v_high_ok, and non-monotonic dip must NOT latch.
    let mut g_lo = GaugeTracker::default();
    let mut pid_lo = PidState::default();
    g_lo.update_sample(CellMv(3975), CellMa(800), CellSeries::S2, true, 500);
    g_lo.update_sample(CellMv(4000), CellMa(1000), CellSeries::S2, true, 1000);
    pid_lo.observe_dynamics(&eff8, &g_lo, CellSeries::S2, CellMv(4000), true, false);
    g_lo.update_sample(CellMv(4180), CellMa(2600), CellSeries::S2, true, 5000); // vbat=4180 < 4250, di=1600, r=112
    pid_lo.observe_dynamics(&eff8, &g_lo, CellSeries::S2, CellMv(4180), true, false);
    assert!(!pid_lo.dcir.high_r_mode, "vbat < 4250mV must not trigger wide-window latch");

    let mut g_fast = GaugeTracker::default();
    let mut pid_fast = PidState::default();
    g_fast.update_sample(CellMv(4120), CellMa(800), CellSeries::S2, true, 500);
    g_fast.update_sample(CellMv(4150), CellMa(1000), CellSeries::S2, true, 1000);
    pid_fast.observe_dynamics(&eff8, &g_fast, CellSeries::S2, CellMv(4150), true, false);
    g_fast.update_sample(CellMv(4320), CellMa(2600), CellSeries::S2, true, 2500); // span=1500ms < 2000ms
    pid_fast.observe_dynamics(&eff8, &g_fast, CellSeries::S2, CellMv(4320), true, false);
    assert!(!pid_fast.dcir.high_r_mode, "span < 2000ms must not trigger wide-window latch");

    let mut g_dip = GaugeTracker::default();
    let mut pid_dip = PidState::default();
    // Keep single-frame |di| <= 400mA (<500mA) so this strictly verifies wide-window anchor reset.
    let dip_seq: &[(i64, i64, u64)] = &[
        (4080, 800, 500),
        (4100, 1000, 1000), // anchor 1000@4100
        (4140, 1400, 2000),
        (4180, 1800, 3000),
        (4220, 2200, 4000),
        (4200, 2000, 5000), // dip resets anchor to 2000@4200
        (4240, 2400, 6000),
        (4280, 2800, 7000), // di vs new anchor = 800 < 1500 (would be 1800 without reset)
    ];
    for &(v, ib, t) in dip_seq {
        g_dip.update_sample(CellMv(v), CellMa(ib), CellSeries::S2, true, t);
        pid_dip.observe_dynamics(&eff8, &g_dip, CellSeries::S2, CellMv(v), true, false);
    }
    assert_eq!(pid_dip.dcir.hits, 0);
    assert!(!pid_dip.dcir.high_r_mode, "non-monotonic current dip must reset wide-window anchor");

    let mut g_5v = GaugeTracker::default();
    let mut pid_5v = PidState::default();
    g_5v.update_sample(CellMv(4080), CellMa(800), CellSeries::S2, false, 500);
    g_5v.update_sample(CellMv(4100), CellMa(1000), CellSeries::S2, false, 1000);
    pid_5v.observe_dynamics(&eff8, &g_5v, CellSeries::S2, CellMv(4100), false, false);
    g_5v.update_sample(CellMv(4300), CellMa(2600), CellSeries::S2, false, 5000);
    pid_5v.observe_dynamics(&eff8, &g_5v, CellSeries::S2, CellMv(4300), false, false);
    assert!(!pid_5v.dcir.high_r_mode, "5V buck (!v_high_ok) must not trigger wide-window latch");

    // 3. Healthy 2S OP13 slow ramp (~44 mOhm, crossing vbat >= 4250mV) MUST evaluate DCIR and NOT latch.
    let mut g_ok2 = GaugeTracker::default();
    let mut pid_ok2 = PidState::default();
    for i in 0..=8 {
        let v = 4200 + i * 11; // 4200..4288mV, ~44 mOhm
        let ib = 1000 + i * 250; // 1000..3000mA
        let t = 1000 + (i as u64) * 1000;
        g_ok2.update_sample(CellMv(v), CellMa(ib), CellSeries::S2, true, t);
        pid_ok2.observe_dynamics(&eff8, &g_ok2, CellSeries::S2, CellMv(v), true, false);
    }
    assert_eq!(pid_ok2.dcir.last_r_mohm, 44, "healthy 2S wide-window test must actually evaluate DCIR");
    assert!(!pid_ok2.dcir.high_r_mode, "healthy 2S (~44mOhm) must not latch high_r_mode");
}

#[test]
fn test_failsafe_memory_derate_and_two_trip_breaker() {
    assert_eq!(FAILSAFE_MAX_TRIPS, 2);

    // 1. Pure helper edge cases.
    assert_eq!(compute_failsafe_derate_cap(4602, 4500, 910, 5000, None), BusMa(3681));
    assert_eq!(compute_failsafe_derate_cap(0, 3588, 910, 5000, None), BusMa(2870));
    assert_eq!(compute_failsafe_derate_cap(600, 600, 910, 5000, None), BusMa(910));
    assert_eq!(compute_failsafe_derate_cap(600, 600, 910, 700, None), BusMa(700));
    // Monotonic tightening: never rises above prev_ovp_cap.
    assert_eq!(
        compute_failsafe_derate_cap(4800, 4800, 910, 5000, Some(BusMa(3681))),
        BusMa(3681)
    );
    assert_eq!(
        compute_failsafe_derate_cap(3500, 3500, 910, 5000, Some(BusMa(3681))),
        BusMa(2800)
    );

    // 2. Real step_tick lifecycle: 1st FAILSAFE -> derate & conservative PPS survive recover;
    //    2nd FAILSAFE -> session breaker latches `PHASE=failsafe_latched`.
    let (base, env) = make_temp_env("fs_memory_breaker");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let mk_obs = |now_ms: u64, vbat_mv: i64, ibat_ma: i64| TickObs {
        now_ms,
        adapter_power: 55_000,
        cpa_power: 55_000,
        batt: Some(BatteryLog {
            charge_type: 8,
            wired_online: 1,
            wired_vbus_mv: 9200,
            ui_soc: 72,
            vbat_mv,
            ibat_ma,
            batt_temp: 235,
            ..Default::default()
        }),
        ..TickObs::default()
    };
    // Engage normally at 4300mV, then hit instant FAILSAFE (>= 4610mV) at 4602mA
    let _ = ctl.engine.step_tick(&mk_obs(1000, 4300, 4602));
    let _ = ctl.engine.step_tick(&mk_obs(2000, 4610, 4602));
    assert!(ctl.engine.is_failsafe_latched());
    assert_eq!(ctl.engine.session.ovp_cap_ma, Some(BusMa(3681)));
    // Recover below failsafe_recover_mv (4200mV)
    let _ = ctl.engine.step_tick(&mk_obs(4000, 4180, 0));
    assert_eq!(ctl.engine.session.failsafe_trip_count, 1);
    assert!(ctl.engine.session.conservative_cell);
    assert_eq!(ctl.engine.effective_cap_ma(), 3681);

    ctl.write_state_file();
    let st1 = fs::read_to_string(env.state_file()).unwrap();
    assert!(!st1.contains("PHASE=failsafe_latched\n"));

    // Re-engage respects derated cap (<= 3681mA)
    let _ = ctl.engine.step_tick(&mk_obs(6000, 4180, 4200));
    assert!(
        ctl.engine.target_ma() <= 3681,
        "re-engage after 1st FAILSAFE must respect derated cap 3681mA, got {}",
        ctl.engine.target_ma()
    );

    // 2nd FAILSAFE latch -> circuit breaker trips on recovery
    let _ = ctl.engine.step_tick(&mk_obs(7000, 4610, 3500));
    assert!(ctl.engine.is_failsafe_latched());
    let _ = ctl.engine.step_tick(&mk_obs(9000, 4180, 0));
    assert_eq!(ctl.engine.session.failsafe_trip_count, 2);
    assert_eq!(ctl.engine.session.ovp_cap_ma, Some(BusMa(2800)));

    ctl.write_state_file();
    let st2 = fs::read_to_string(env.state_file()).unwrap();
    assert!(
        st2.contains("PHASE=failsafe_latched\n"),
        "2nd FAILSAFE recovery must report PHASE=failsafe_latched, got:\n{}",
        st2
    );

    // WebUI CSV summary counts FAILSAFE_BREAKER under PROTECT_HITS.
    let csv_name = "cvchg-run-1799999999.csv";
    let csv_body = "\
epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n\
1799999999.0,init,,,,,,,start series=2S\n\
1799999999.5,72,4605,4602,235,9200,8,4000,FAILSAFE\n\
1799999999.9,72,4180,0,235,4930,8,0,FAILSAFE_BREAKER\n";
    fs::create_dir_all(&env.log_dir).unwrap();
    fs::write(env.log_dir.join(csv_name), csv_body).unwrap();
    let (rc, out) = dispatch_webui(&env, &["csv_read".into(), csv_name.into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("PROTECT_HITS=2\n"), "expected PROTECT_HITS=2, got:\n{}", out);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_repeat_hard_red_locks_soft_cap_across_cv_only_and_unlatch() {
    assert_eq!(HARD_RED_LOCK_EPISODES, 2);
    assert_eq!(HARD_RED_REPEAT_WINDOW_MS, 120_000);

    let cfg = Config::default();
    let eff8 = compute_eff_thresholds(&cfg, 8); // sp=4550, warn=4495, stop=4530

    // 1. Mid-SOC (71% < 85%) Episode 1: two consecutive 500ms HARD_RED ticks count as ONE episode.
    let mut pid = PidState::default();
    let mut g = GaugeTracker::default();
    assert!(!pid.latch_hard_red_soft_cap(BusMa(3800), false, 10_000));
    assert!(!pid.latch_hard_red_soft_cap(BusMa(3496), false, 10_500));
    assert_eq!(pid.ratchet.episodes, 1);
    assert!(!pid.ratchet.locked);
    assert_eq!(pid.ratchet.cap, Some(BusMa(3496)));

    // Controller mid-SOC CV_ONLY must preserve soft_cap (via real step_tick).
    let (base, env) = make_temp_env("hr_lock_cv");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let _ = ctl.engine.step_tick(&TickObs {
        now_ms: 1000,
        adapter_power: 55_000,
        cpa_power: 55_000,
        batt: Some(BatteryLog {
            charge_type: 8,
            wired_online: 1,
            wired_vbus_mv: 9100,
            ui_soc: 71,
            vbat_mv: 4400,
            ibat_ma: 3600,
            batt_temp: 350,
            ..Default::default()
        }),
        ..TickObs::default()
    });
    ctl.engine.active_mut().unwrap().pid.ratchet.cap = Some(BusMa(3496));
    let _ = ctl.engine.step_tick(&TickObs {
        now_ms: 2000,
        adapter_power: 55_000,
        cpa_power: 55_000,
        batt: Some(BatteryLog {
            charge_type: 8,
            wired_online: 1,
            wired_vbus_mv: 9100,
            ui_soc: 71,
            vbat_mv: 4555,
            ibat_ma: 3600,
            batt_temp: 350,
            ..Default::default()
        }),
        ..TickObs::default()
    });
    assert!(ctl.engine.active().unwrap().cv_stage.is_cv_only());
    assert_eq!(
        ctl.engine.active().unwrap().pid.ratchet.cap,
        Some(BusMa(3496)),
        "mid-SOC CV_ONLY must not wipe soft_cap_ma"
    );
    let _ = fs::remove_dir_all(&base);

    // Drop below eff.warn (4495mV) with fresh frame -> re-arms episode detector.
    g.update_sample(CellMv(4540), CellMa(3500), CellSeries::S2, true, 20_000);
    g.update_sample(CellMv(4440), CellMa(2900), CellSeries::S2, true, 21_000);
    pid.observe_dynamics(&eff8, &g, CellSeries::S2, CellMv(4440), true, false);
    assert!(!pid.ratchet.in_episode);

    // 2. Episode 2 within 120s locks `soft_cap_ma` for the session.
    let locked_now = pid.latch_hard_red_soft_cap(BusMa(3200), false, 45_000);
    assert!(locked_now);
    assert!(pid.ratchet.locked);
    assert_eq!(pid.ratchet.episodes, 2);
    assert_eq!(pid.ratchet.cap, Some(BusMa(3200)));

    // Simulate CV_UNLATCH + 5 consecutive fresh frames below eff.warn: cap stays strictly locked at 3200.
    pid.freeze_raise = false;
    for i in 0..5_u64 {
        let v = 4420 + (i as i64) * 5;
        let ib = 2800 + (i as i64) * 50;
        g.update_sample(CellMv(v), CellMa(ib), CellSeries::S2, true, 50_000 + i * 1000);
        let out = pid.t_step_ctx(
            &cfg,
            &eff8,
            &g,
            8,
            2,
            v,
            ib,
            71,
            false,
            true,
            false,
            5000,
            5000,
            1000,
            0,
            3200,
            3200,
            PidStepContext::default(),
        );
        assert_eq!(pid.ratchet.cap, Some(BusMa(3200)));
        assert!(out.target_current <= 3200);
    }

    // Even under permanent_cv (high SOC), locked cap is preserved and monotonically tightened.
    pid.latch_overvolt_soft_cap(BusMa(2900), true);
    assert_eq!(pid.ratchet.cap, Some(BusMa(2900)));
    pid.reset_after_timer_reset(&eff8, CellMv(4300), 60_000);
    assert_eq!(pid.ratchet.cap, Some(BusMa(2900)));
    assert!(pid.ratchet.locked);

    // Full protocol switch clears the lock cleanly.
    pid.reset_for_proto_switch(61_000);
    assert!(!pid.ratchet.locked);
    assert_eq!(pid.ratchet.episodes, 0);
    assert_eq!(pid.ratchet.cap, None);

    // 3. Window expiry: isolated 2nd episode > 120s later resets counter to 1 without locking.
    let mut pid_exp = PidState::default();
    assert!(!pid_exp.latch_hard_red_soft_cap(BusMa(3800), false, 10_000));
    pid_exp.ratchet.in_episode = false;
    assert!(!pid_exp.latch_hard_red_soft_cap(BusMa(3600), false, 150_000));
    assert_eq!(pid_exp.ratchet.episodes, 1);
    assert!(!pid_exp.ratchet.locked);
}

#[test]
fn test_pkx110_1s_pps_ibus_guard_and_wide_r_zero_fp() {
    let cfg = Config::default();
    let dev = lookup_profile("PKX110").expect("PKX110 profile must exist");
    assert_eq!(dev.cell_series, 1);

    let mut cfg_pkx = cfg.clone();
    cfg_pkx.setpoint = dev.setpoint_mv;
    cfg_pkx.pps_setpoint = dev.pps_setpoint_mv;
    cfg_pkx.volt_max = dev.volt_max_mv;
    cfg_pkx.hard_red = dev.hard_red_mv;
    cfg_pkx.failsafe = dev.failsafe_mv;
    let eff_pkx = compute_eff_thresholds(&cfg_pkx, 8); // sp=4540, warn=4485, stop=4520

    // 1. Replay actual PKX110 + Lenovo MC-688 ramp (02:09:20..02:09:58): ~51..68 mOhm -> MUST NOT latch high_r_mode.
    let mut g = GaugeTracker::default();
    let mut pid = PidState::default();
    let pkx_ramp: &[(i64, i64, u64)] = &[
        (4248, 3479, 20_000),
        (4285, 4024, 31_000),
        (4372, 5532, 41_000),
        (4470, 7171, 51_000),
        (4529, 8395, 55_000),
        (4539, 8533, 57_000),
        (4551, 8761, 58_000),
    ];
    for &(vbat, ibat, t) in pkx_ramp {
        g.update_sample(CellMv(vbat), CellMa(ibat), CellSeries::S1, true, t);
        pid.observe_dynamics(&eff_pkx, &g, CellSeries::S1, CellMv(vbat), true, false);
    }
    assert!(!pid.dcir.high_r_mode, "healthy PKX110 1S MC-688 ramp must not latch high_r_mode");

    // 2. Verify 1S 2:1 CP scaling restores tight PPS envelope & HARD_RED cutback (fixing v2.2.0 bug).
    let ibus_0958 = CellSeries::S1.cell_to_bus(CellMa(8761), true);
    let ibus_1631 = CellSeries::S1.cell_to_bus(CellMa(6395), true);
    assert_eq!(ibus_0958, BusMa(4380));
    assert_eq!(ibus_1631, BusMa(3197));

    let env_stop = compute_pps_env_new(PpsEnvInput {
        eff: &eff_pkx,
        gauge: &g,
        proto: FastProto::Pps,
        series: CellSeries::S1,
        vbat: CellMv(4551),
        ibat_ibus: ibus_0958,
        soc: 67,
        discharging: false,
        v_high_ok: true,
        ctx: PpsEnvContext::default(),
    })
    .map(|v| v.0)
    .unwrap_or(0);
    assert_eq!(
        env_stop, 4255,
        "1S STOP_ZONE fast-rise must clamp to cell-side -250mA (ibus-125 = 4255mA), not ibus-250 or 8511mA"
    );

    let cut = TwoStageArbiter::build_hard_red_cut(FastProto::Pps, false, ibus_1631, BusMa(4464), BusMa(4464));
    assert!(
        cut.target.0 <= ibus_1631.0 - 250,
        "1S HARD_RED must cut below ibus-250 ({}), got {}",
        ibus_1631.0 - 250,
        cut.target.0
    );
}

#[test]
fn test_diag_bundle_pure_rust_zip_crc32_and_dmesg_whitelist() {
    use crate::bundle::{crc32_ieee, filter_dmesg_charging_lines};

    // 1. Standard IEEE 802.3 CRC-32 test vector
    assert_eq!(crc32_ieee(b"123456789"), 0xcbf4_3926);
    assert_eq!(crc32_ieee(b""), 0);

    // 2. dmesg whitelist strictly keeps charging-driver lines & drops unrelated / cmdline lines
    let sample_dmesg = "\
[    0.000000] Kernel command line: androidboot.serialno=SECRET123 oplus_chg.debug=1\n\
[   10.100000] wlan0: connected to SSID_PRIVATE\n\
[  100.200000] [oplus_chg][INFO]: state_keep_update_cpa_power: cpa_power=55000\n\
[  101.300000] cvchg: warm_hook armed target=500\n\
[  102.400000] binder: 1234:5678 transaction failed\n\
[  103.500000] [oplus_pps]: wired_online=1 chg_type=8\n";
    let (filtered, count) = filter_dmesg_charging_lines(sample_dmesg, 2);
    assert_eq!(count, 2, "must cap at max_lines=2: {}", filtered);
    assert!(!filtered.contains("SECRET123"), "boot cmdline serialno must be excluded");
    assert!(!filtered.contains("SSID_PRIVATE"), "non-charging wlan line must be excluded");
    assert!(!filtered.contains("binder:"), "non-charging binder line must be excluded");
    assert!(filtered.contains("warm_hook armed"));
    assert!(filtered.contains("wired_online=1"));

    // 3. End-to-end WebUI `export bundle` builds valid PKZIP with verified CRC-32 & empty-CSV skip
    let (base, env) = make_temp_env("diag_bundle");
    fs::create_dir_all(&env.log_dir).unwrap();
    fs::write(env.log_file(), "[12:00:00] ENGAGE type=15 soc=50\n").unwrap();
    fs::write(env.state_file(), "PHASE=engaged\nENGAGED=1\n").unwrap();
    // 1-row empty CSV must be skipped; valid 3-row CSV must be included
    fs::write(
        env.log_dir.join("cvchg-run-1700000001.csv"),
        "epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n1700000001.0,init,,,,,,,start series=2S\n",
    )
    .unwrap();
    fs::write(
        env.log_dir.join("cvchg-run-1700000002.csv"),
        "epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n\
         1700000002.0,init,,,,,,,start series=2S\n\
         1700000003.0,50,4100,3000,320,8600,15,3000,adj=1 err=460 int=0\n\
         1700000004.0,50,4120,3500,321,8700,15,3500,adj=1 err=440 int=100\n",
    )
    .unwrap();

    let (rc, out) = dispatch_webui(&env, &["export".into(), "bundle".into(), "dmesg=0".into()]);
    assert_eq!(rc, 0, "export bundle failed: {}", out);
    assert!(out.contains("RESULT=ok\n"), "{}", out);
    assert!(out.contains("CSV_COUNT=1\n"), "must skip 1-row empty CSV: {}", out);
    assert!(out.contains("DMESG_LINES=0\n"), "dmesg=0 must skip dmesg: {}", out);

    assert!(out.contains("SIZE="), "unified SIZE key missing: {}", out);
    assert!(out.contains("BYTES="), "unified BYTES key missing: {}", out);
    let path = out
        .lines()
        .find_map(|l| l.strip_prefix("PATH="))
        .expect("PATH line missing");
    assert!(path.ends_with(".tar.gz"), "expected tar.gz bundle: {}", path);
    let raw = fs::read(path).expect("bundle file must exist");
    assert!(raw.len() > 100);
    assert_eq!(&raw[0..2], b"\x1f\x8b", "gzip magic expected");
    let listing = std::process::Command::new("tar")
        .args(["-tzf", path])
        .output()
        .expect("tar must be available");
    assert!(listing.status.success(), "tar -tzf failed");
    let names = String::from_utf8_lossy(&listing.stdout);
    assert!(names.contains("01_summary.txt"));
    assert!(names.contains("02_state/status.txt"));
    assert!(names.contains("03_votable.txt"));
    assert!(names.contains("04_config/"));
    assert!(names.contains("05_logs/"));
    assert!(names.contains("06_csv/"));
    assert!(names.contains("02_state/probe.txt"), "probe.txt missing: {}", names);
    let mf = std::process::Command::new("tar")
        .args(["-xzOf", path, "./manifest.txt"])
        .output()
        .expect("tar must be available");
    assert!(mf.status.success(), "tar -xzOf manifest.txt failed");
    let mf_txt = String::from_utf8_lossy(&mf.stdout);
    let declared: usize = mf_txt
        .lines()
        .find_map(|l| l.strip_prefix("files="))
        .and_then(|v| v.trim().parse().ok())
        .expect("manifest files= missing");
    let actual = names.lines().map(str::trim_end).filter(|l| !l.is_empty() && !l.ends_with('/')).count();
    assert_eq!(
        declared, actual,
        "manifest files= must equal archive file count: {}",
        mf_txt
    );

    // Unified redaction: serialno / 15-17 digit / MAC / secret key / email
    let red = crate::bundle::redact_text(
        "androidboot.serialno=SECRET123\nid=1234567890123456\nmac=AA:BB:CC:DD:EE:FF\ntoken=abc\nuser@example.com\n",
    );
    assert!(!red.contains("SECRET123"));
    assert!(!red.contains("1234567890123456"));
    assert!(!red.contains("AA:BB:CC:DD:EE:FF"));
    assert!(!red.contains("token=abc"));
    assert!(!red.contains("user@example.com"));
    assert!(red.contains("[REDACTED]"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_audit_fixes_failsafe_failclosed_last_written_and_single_observe() {
    use crate::control::{ControlOut, PidState, RegInput, TickEvent};

    // 1a. FAILSAFE latch (Option 1A): uses enter_phase(), releases control forces while keeping CHG_DISABLE=1
    {
        let (base, env) = make_temp_env("audit_fs_latch_1a");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let mk_obs = |now_ms: u64, vbat_mv: i64, ibat_ma: i64| TickObs {
            now_ms,
            usb_online: Some(true),
            adapter_power: 100_000,
            cpa_power: 100_000,
            batt: Some(BatteryLog {
                charge_type: 15,
                wired_online: 1,
                wired_vbus_mv: 9200,
                ui_soc: 50,
                vbat_mv,
                ibat_ma,
                batt_temp: 330,
                ..Default::default()
            }),
            ..TickObs::default()
        };
        let out1 = ctl.engine.step_tick(&mk_obs(1000, 4200, 3000));
        ctl.apply_tick_output(out1);
        assert_eq!(
            fs::read_to_string(env.vot_dir.join("UFCS_CURR/force_active")).unwrap().trim(),
            "1"
        );
        assert_eq!(ctl.engine.last_chgtype, 15);
        assert!(!ctl.engine.session.thermal.hist.is_empty());

        // Instant FAILSAFE (>= 4610mV) latches immediately
        let out2 = ctl.engine.step_tick(&mk_obs(2000, 4610, 3000));
        assert!(ctl.engine.is_failsafe_latched());
        assert_eq!(ctl.engine.last_chgtype, 0, "latch must run enter_phase() and clear last_chgtype");
        assert!(ctl.engine.session.thermal.hist.is_empty(), "latch must clear thermal history");
        let logs: Vec<&str> = out2
            .events
            .iter()
            .filter_map(|e| match e {
                TickEvent::Log(s) => Some(s.as_str()),
                _ => None,
            })
            .collect();
        assert!(
            logs.iter().any(|l| l.contains("control forces released, CHG_DISABLE kept")),
            "latch log must match Option 1A behavior: {:?}",
            logs
        );
        assert!(!logs.iter().any(|l| l.contains("(no release)")));

        ctl.apply_tick_output(out2);
        assert_eq!(
            fs::read_to_string(env.vot_dir.join("CHG_DISABLE/force_active")).unwrap().trim(),
            "1"
        );
        assert_eq!(
            fs::read_to_string(env.vot_dir.join("CHG_DISABLE/force_val")).unwrap().trim(),
            "1"
        );
        assert_eq!(
            fs::read_to_string(env.vot_dir.join("UFCS_CURR/force_active")).unwrap().trim(),
            "0"
        );
        assert_eq!(
            fs::read_to_string(env.vot_dir.join("FV_MAX/force_active")).unwrap().trim(),
            "0"
        );
        let _ = fs::remove_dir_all(&base);
    }

    // 1b. FAILSAFE fail-closed: if CHG_DISABLE write fails, must NOT release *_CURR / FV_MAX
    {
        let (base, env) = make_temp_env("audit_fs_failclosed");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let mk_obs = |now_ms: u64, vbat_mv: i64| TickObs {
            now_ms,
            usb_online: Some(true),
            adapter_power: 100_000,
            cpa_power: 100_000,
            batt: Some(BatteryLog {
                charge_type: 15,
                wired_online: 1,
                wired_vbus_mv: 9200,
                ui_soc: 50,
                vbat_mv,
                ibat_ma: 3000,
                batt_temp: 330,
                ..Default::default()
            }),
            ..TickObs::default()
        };
        let out1 = ctl.engine.step_tick(&mk_obs(1000, 4200));
        ctl.apply_tick_output(out1);
        for hk in ["full_hook", "warm_hook", "pdo_hook"] {
            assert_eq!(
                fs::read_to_string(env.cvchg_param_dir.join(hk)).unwrap().trim(),
                "1",
                "{} should be active after engage",
                hk
            );
        }
        // Force CHG_DISABLE/force_val write to fail regardless of UID (directory cannot be written as file)
        let fv = env.vot_dir.join("CHG_DISABLE/force_val");
        let _ = fs::remove_file(&fv);
        fs::create_dir(&fv).unwrap();

        let out2 = ctl.engine.step_tick(&mk_obs(2000, 4610));
        ctl.apply_tick_output(out2);
        assert!(ctl.engine.write_fail, "CHG_DISABLE write failure must mark write_fail");
        for hk in ["full_hook", "warm_hook", "pdo_hook"] {
            assert_eq!(
                fs::read_to_string(env.cvchg_param_dir.join(hk)).unwrap().trim(),
                "0",
                "fail-closed: {} must be cleared when CHG_DISABLE failed",
                hk
            );
        }
        assert_eq!(
            fs::read_to_string(env.vot_dir.join("UFCS_CURR/force_active")).unwrap().trim(),
            "1",
            "fail-closed: must NOT release UFCS_CURR when CHG_DISABLE failed"
        );
        assert_eq!(
            fs::read_to_string(env.vot_dir.join("FV_MAX/force_active")).unwrap().trim(),
            "1"
        );
        let _ = fs::remove_dir_all(&base);
    }

    // 2. Pre-latch FAILSAFE syncs a.last_written so next-tick light EMERG steps down a full 50mA UFCS quantum,
    //    and finish_timer_reset(-1) propagates force_write=true through PidOutput into ControlOut::Active.
    {
        let (base, env) = make_temp_env("audit_last_written_sync");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let mk_obs = |now_ms: u64, vbat_mv: i64, ibat_ma: i64| TickObs {
            now_ms,
            usb_online: Some(true),
            adapter_power: 100_000,
            cpa_power: 100_000,
            batt: Some(BatteryLog {
                charge_type: 15,
                wired_online: 1,
                wired_vbus_mv: 9200,
                ui_soc: 50,
                vbat_mv,
                ibat_ma,
                batt_temp: 330,
                ..Default::default()
            }),
            ..TickObs::default()
        };
        // Engage at 4200mV / 4000mA
        let _ = ctl.engine.step_tick(&mk_obs(1000, 4200, 4000));
        let lw_before = ctl.engine.active().unwrap().last_written;
        assert!(lw_before.0 >= 3000, "initial last_written should be synced: {:?}", lw_before);

        // Hit 1/3 FAILSAFE (exactly cfg.failsafe, below fs_instant) -> cuts target to derate_floor_ma (910 -> quantized 900)
        let fs_mv = ctl.engine.cfg.failsafe;
        let out_fs = ctl.engine.step_tick(&mk_obs(2000, fs_mv, 4000));
        assert!(!ctl.engine.is_failsafe_latched());
        assert_eq!(
            out_fs.hw.control,
            ControlOut::Active { proto: FastProto::Ufcs, bus_ma: 900, force_write: true }
        );
        assert_eq!(
            ctl.engine.active().unwrap().last_written,
            BusMa(900),
            "pre-latch FAILSAFE must sync a.last_written to quantized 900mA"
        );

        // Next tick drops slightly to light EMERG (volt_max + 2mV -> step_pct = 1 + 2/3 = 1%,
        // base = min(target=910, ibat_ibus=910) = 910 -> 910 * 99 / 100 = 900; without synced
        // last_written=900 pullback, UFCS stays stuck at target=900 / bus_ma=900!).
        let emerg_mv = ctl.engine.eff.volt_max + 2;
        let out_em = ctl.engine.step_tick(&mk_obs(3000, emerg_mv, 910));
        assert_eq!(
            ctl.engine.active().unwrap().target,
            BusMa(850),
            "UFCS EMERG overvolt_pullback must step target down from synced last_written (900 - 50 = 850)"
        );
        assert_eq!(
            out_em.hw.control,
            ControlOut::Active { proto: FastProto::Ufcs, bus_ma: 850, force_write: true },
            "UFCS EMERG overvolt_pullback must step bus_ma down to 850"
        );
        assert_eq!(ctl.engine.active().unwrap().last_written, BusMa(850));

        // Simulate post-TIMER_RESET where only engine.active.last_written is -1 (without relying on rec.last_hw_ma)
        ctl.engine.active_mut().unwrap().last_written = BusMa(-1);
        let sp_mv = ctl.engine.eff.setpoint;
        let out_fw = ctl.engine.step_tick(&mk_obs(4000, sp_mv, 850));
        match out_fw.hw.control {
            ControlOut::Active { force_write, bus_ma, .. } => {
                assert!(force_write, "PidOutput must propagate force_write=true when last_written < 0");
                assert_eq!(ctl.engine.active().unwrap().last_written, BusMa(bus_ma));
            }
            other => panic!("expected Active control output, got {:?}", other),
        }
        let _ = fs::remove_dir_all(&base);
    }

    // 3. PidState::step() does NOT redundantly call observe_dynamics() internally
    {
        let cfg = Config::default();
        let eff = compute_eff_thresholds(&cfg, 8);
        let mut g = GaugeTracker::default();
        g.update_sample(CellMv(4200), CellMa(1000), CellSeries::S2, true, 1000);
        g.update_sample(CellMv(4380), CellMa(2000), CellSeries::S2, true, 2000); // 180mOhm >= HIGH_R_MIN_VBAT_MV

        let mut pid = PidState::default();
        let _ = pid.step(&RegInput {
            cfg: &cfg,
            eff: &eff,
            gauge: &g,
            proto: FastProto::Pps,
            series: CellSeries::S2,
            vbat: CellMv(4380),
            vbus_mv: 9000,
            ibat_ibus: BusMa(2000),
            soc: 50,
            discharging: false,
            v_high_ok: true,
            cv_only: false,
            cap: BusMa(5000),
            tfg_protect: None,
            thermal_ceil: BusMa(5000),
            bright_cap: None,
            pps_env: None,
            kernel_safety: None,
            dt_ms: 1000,
            target: BusMa(2000),
            last_written: BusMa(2000),
            cool_mode: false,
        });
        assert!(
            pid.dcir.last_r_mohm == 0 && pid.dcir.r_est_mohm == 0,
            "PidState::step() must not call observe_dynamics() internally"
        );

        pid.observe_dynamics(&eff, &g, CellSeries::S2, CellMv(4380), true, false);
        assert_eq!(
            pid.dcir.last_r_mohm, 180,
            "explicit observe_dynamics() must compute 180mOhm cell DCIR"
        );
        assert!(pid.dcir.r_est_mohm > 0);
    }
}

#[test]
fn test_svooc_ap_unit_gates_quantization_cap_and_cleanup() {
    use crate::control::{parse_svooc_stat, read_kernel_safety};
    use crate::device::detect_ap_voocphy;
    use crate::power::{cap_for_proto_req, ProtoCapReq};
    use crate::sys::{clear_kernel_hooks, read_trimmed};

    // 1. 13-col svooc_stat parser + cp_fault & warm target extraction
    let st = parse_svooc_stat("1 1 1 42 73 30 120 4 1 1 440 495 500").unwrap();
    assert!(st.hooks_ready());
    assert_eq!(st.ap_seen, 42);
    assert_eq!(st.cp_fault_cap_ma(), Some(BusMa(3000)));
    assert_eq!(st.captured_warm_target(), Some(Temp01C(495)));
    assert!(parse_svooc_stat("1 1 1 short").is_none());

    // 2. FastProto::Svooc 100mA quantization & overvolt pullback
    assert_eq!(FastProto::from_chgtype(14), Some(FastProto::Svooc));
    assert_eq!(FastProto::Svooc.quantize_current(7380, false, 7300), 7300);
    assert_eq!(FastProto::Svooc.quantize_current(4190, false, 7300), 4100);
    assert_eq!(FastProto::Svooc.quantize_current(450, false, 7300), 500);
    assert_eq!(FastProto::Svooc.quantize_current(250, true, 7300), 300);
    assert_eq!(
        FastProto::Svooc.overvolt_pullback(5000, false, BusMa(5000), BusMa(5000), false),
        4900
    );

    // 3. SVOOC cap decoupled from low-UFCS ufcs_cap_max (Find X8: 44W UFCS=4000mA, 80W SVOOC=7300mA)
    let pc = cap_for_proto_req(ProtoCapReq {
        chgtype: 14,
        adp_mw: 80_000,
        cpa_mw: 80_000,
        ufcs_cap_max: 4000,
        pps_cap_max: 5000,
        svooc_cap_max: 7300,
        adapter_imax: 0,
        ufcs_base_max: 0,
        pps_55w_unlock_active: false,
    })
    .unwrap();
    assert_eq!(pc.cap_ma, 7300);
    let pc_hi = cap_for_proto_req(ProtoCapReq {
        chgtype: 14,
        adp_mw: 150_000,
        cpa_mw: 150_000,
        ufcs_cap_max: 9100,
        pps_cap_max: 5000,
        svooc_cap_max: 12700,
        adapter_imax: 0,
        ufcs_base_max: 0,
        pps_55w_unlock_active: false,
    })
    .unwrap();
    assert_eq!(pc_hi.cap_ma, 12700);

    // 4. DT big-endian oplus,voocphy_support detection (1=ADSP false, 2/3=AP true) + cleanup
    let (base, env) = make_temp_env("svooc_ap_unit");
    let vooc_dt = env.dt_root.join("soc/oplus,vooc");
    fs::create_dir_all(&vooc_dt).unwrap();

    // ADSP (1) -> false even if svooc_stat has ap_seen > 0
    fs::write(vooc_dt.join("oplus,voocphy_support"), 1u32.to_be_bytes()).unwrap();
    fs::write(env.cvchg_param_dir.join("svooc_stat"), "1 1 1 10 0 0 0 0 0 0 0 0 0\n").unwrap();
    assert!(!detect_ap_voocphy(&env));

    // AP dual-CP (3) -> true (clear cache first)
    let _ = fs::remove_file(env.voocphy_support_cache_file());
    fs::write(vooc_dt.join("oplus,voocphy_support"), 3u32.to_be_bytes()).unwrap();
    assert!(detect_ap_voocphy(&env));

    // VOOC_CURR KernelSafety parser catches BAD_SUBBOARD_VOTER
    let vooc_curr_dir = env.vot_dir.join("VOOC_CURR");
    fs::create_dir_all(&vooc_curr_dir).unwrap();
    fs::write(
        vooc_curr_dir.join("status"),
        "VOOC_CURR: DEF_VOTER:\t\ten=1 v=9500\nVOOC_CURR: BAD_SUBBOARD_VOTER:\t\ten=1 v=2500\nVOOC_CURR: effective=BAD_SUBBOARD_VOTER type=Min v=2500\n",
    )
    .unwrap();
    let ks = read_kernel_safety(&env, 14);
    assert_eq!(ks.vote.as_ref().map(|v| v.voter.as_str()), Some("BAD_SUBBOARD_VOTER"));
    assert_eq!(ks.vote.as_ref().map(|v| v.limit), Some(BusMa(2500)));

    // clear_kernel_hooks resets svooc_ibus_ma / svooc_init_cap_ma / svooc_full_hook / svooc_warm_hook to 0
    fs::write(env.cvchg_param_dir.join("svooc_ibus_ma"), "7300\n").unwrap();
    fs::write(env.cvchg_param_dir.join("svooc_init_cap_ma"), "7300\n").unwrap();
    fs::write(env.cvchg_param_dir.join("svooc_full_hook"), "1\n").unwrap();
    fs::write(env.cvchg_param_dir.join("svooc_warm_hook"), "1\n").unwrap();
    clear_kernel_hooks(&env);
    assert_eq!(read_trimmed(&env.cvchg_param_dir.join("svooc_ibus_ma")).as_deref(), Some("0"));
    assert_eq!(read_trimmed(&env.cvchg_param_dir.join("svooc_init_cap_ma")).as_deref(), Some("0"));
    assert_eq!(read_trimmed(&env.cvchg_param_dir.join("svooc_full_hook")).as_deref(), Some("0"));
    assert_eq!(read_trimmed(&env.cvchg_param_dir.join("svooc_warm_hook")).as_deref(), Some("0"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_svooc_txbuff_stat_19col_and_init_cap_sync() {
    use crate::config::Config;
    use crate::control::parse_svooc_stat;
    use crate::device::{lookup_profile, DevicePolicy};
    use crate::service::sync_svooc_init_cap_for;
    use crate::sys::read_trimmed;

    // 1. 18-col ABI=7 svooc_stat parsing + backward compat with legacy 19/16/13-col layouts
    let st18 = parse_svooc_stat("1 1 1 42 73 0 120 0 1 1 440 495 500 0 1 1 25 1").unwrap();
    assert!(st18.txbuff_ok && st18.vphy_warm_act && !st18.pcc_bypass);
    assert_eq!(st18.init_orig, 25);
    assert!(st18.init_sent);
    let st19 = parse_svooc_stat("1 1 1 42 73 0 120 0 1 1 440 495 500 1 0 1 1 25 1").unwrap();
    assert!(st19.txbuff_ok && st19.vphy_warm_act && !st19.pcc_bypass);
    assert_eq!(st19.init_orig, 25);
    assert!(st19.init_sent);
    let st16 = parse_svooc_stat("1 1 1 42 73 0 120 0 1 1 440 495 500 1 0 1").unwrap();
    assert!(!st16.txbuff_ok && st16.init_orig == 0 && !st16.init_sent);
    let st13 = parse_svooc_stat("1 1 1 42 73 0 120 0 1 1 440 495 500").unwrap();
    assert!(!st13.txbuff_ok && st13.init_orig == 0 && !st13.init_sent);

    // 2. sync_svooc_init_cap_for gates: AP vs ADSP, enable/vooc switches, cap fallback & clamp
    let (base, env) = make_temp_env("svooc_init_cap_sync");
    let param = env.cvchg_param_dir.join("svooc_init_cap_ma");
    let vooc_dt = env.dt_root.join("soc/oplus,vooc");
    fs::create_dir_all(&vooc_dt).unwrap();
    fs::write(&param, "0\n").unwrap();
    let policy = DevicePolicy::from_profile(lookup_profile("PKG110").unwrap(), "6.1-android14-11-4k");
    let mut cfg = Config::default_for(&policy);

    // AP dual-CP (3) + default SVOOC_CV_ENABLE=1 -> pre-arms policy 7300mA automatically
    fs::write(vooc_dt.join("oplus,voocphy_support"), 3u32.to_be_bytes()).unwrap();
    assert!(sync_svooc_init_cap_for(&env, &cfg, &policy));
    assert_eq!(read_trimmed(&param).as_deref(), Some("7300"));

    // Explicit SVOOC_CV_ENABLE=0 escape hatch -> clears to 0
    cfg.svooc_cv_enable = 0;
    assert!(sync_svooc_init_cap_for(&env, &cfg, &policy));
    assert_eq!(read_trimmed(&param).as_deref(), Some("0"));

    // AP dual-CP (3) + SVOOC_CV_ENABLE=1 -> writes configured 6000
    cfg.svooc_cv_enable = 1;
    cfg.vooc_enable = 1;
    cfg.svooc_cap_max = 6000;
    assert!(sync_svooc_init_cap_for(&env, &cfg, &policy));
    assert_eq!(read_trimmed(&param).as_deref(), Some("6000"));

    // SVOOC_CAP_MAX=0 falls back to policy.svooc_cap_max() (7300 for PKG110)
    cfg.svooc_cap_max = 0;
    assert!(sync_svooc_init_cap_for(&env, &cfg, &policy));
    assert_eq!(read_trimmed(&param).as_deref(), Some("7300"));

    // SVOOC_CAP_MAX > 12700 clamps to 12700; non-100mA step quantizes down cleanly
    cfg.svooc_cap_max = 6050;
    assert!(sync_svooc_init_cap_for(&env, &cfg, &policy));
    assert_eq!(read_trimmed(&param).as_deref(), Some("6000"));
    cfg.svooc_cap_max = 15000;
    assert!(sync_svooc_init_cap_for(&env, &cfg, &policy));
    assert_eq!(read_trimmed(&param).as_deref(), Some("12700"));

    // VOOC_ENABLE=0 -> clears to 0
    cfg.vooc_enable = 0;
    assert!(sync_svooc_init_cap_for(&env, &cfg, &policy));
    assert_eq!(read_trimmed(&param).as_deref(), Some("0"));

    // ADSP (1) -> always 0 even when enabled
    cfg.vooc_enable = 1;
    cfg.svooc_cap_max = 7300;
    let _ = fs::remove_file(env.voocphy_support_cache_file());
    fs::write(vooc_dt.join("oplus,voocphy_support"), 1u32.to_be_bytes()).unwrap();
    assert!(sync_svooc_init_cap_for(&env, &cfg, &policy));
    assert_eq!(read_trimmed(&param).as_deref(), Some("0"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_svooc_init_cap_lifecycle_startup_protolost_hold_and_status() {
    use crate::control::thresholds::SvoocStat;
    use crate::control::{StartupObs, TickObs, TickOutput};
    use crate::sys::{read_trimmed, BatteryLog};
    use crate::webui::dispatch_webui;

    let (base, env) = make_temp_env("svooc_init_cap_lifecycle");
    let vooc_dt = env.dt_root.join("soc/oplus,vooc");
    fs::create_dir_all(&vooc_dt).unwrap();
    fs::write(vooc_dt.join("oplus,voocphy_support"), 3u32.to_be_bytes()).unwrap();
    fs::write(env.device_model_cache_file(), "hw1:PKG110\n").unwrap();
    fs::write(&env.proc_modules, "cvchg 145808 0 - Live 0x0\n").unwrap();
    fs::write(&env.conf_path, "SVOOC_CV_ENABLE=1\nVOOC_ENABLE=1\nSVOOC_CAP_MAX=7300\n").unwrap();

    let init_param = env.cvchg_param_dir.join("svooc_init_cap_ma");
    let ibus_param = env.cvchg_param_dir.join("svooc_ibus_ma");
    // Distinct whitespace sentinel ("7300 \n") verifies startup reconcile silently syncs shadow
    // without issuing a redundant sysfs write when service.rs already pre-armed 7300.
    fs::write(&init_param, "7300 \n").unwrap();
    fs::write(&ibus_param, "0\n").unwrap();
    fs::write(
        env.cvchg_param_dir.join("svooc_stat"),
        "1 1 1 12 73 0 5 0 1 1 440 495 500 1 0 1 1 25 1\n",
    )
    .unwrap();

    // 1. P1 regression: Controller startup `init_session` + first `reconcile(Released)` MUST NOT
    //    wipe pre-armed `svooc_init_cap_ma` back to 0 when AP VOOCPHY + SVOOC_CV_ENABLE=1,
    //    and MUST silently adopt matching pre-armed value without redundant sysfs write.
    let mut ctl = Controller::new(env.clone());
    let (init_hw, init_ev) = ctl.engine.init_session(&StartupObs {
        now_ms: 1000,
        dry_run: false,
        cvchg_loaded: true,
        init_temp: Some(320),
        ht_hold_exists: false,
        plc_on: false,
        plc_status: "0".to_string(),
        warm_stat: None,
        svooc_stat: None,
    });
    assert_eq!(init_hw.hooks.svooc_init_cap_ma, 7300);
    ctl.apply_tick_output(TickOutput {
        hw: init_hw,
        events: init_ev,
        sleep_ms: 0,
        exit_code: None,
    });
    assert_eq!(
        fs::read_to_string(&init_param).unwrap(),
        "7300 \n",
        "startup reconcile must silently adopt matching pre-armed svooc_init_cap_ma without redundant write"
    );

    // 1b. Transient FETCH_FAIL x1 before the first valid BatteryLog must keep svooc_init_cap_ma armed
    let out_ff1 = ctl.engine.step_tick(&TickObs {
        now_ms: 1500,
        usb_online: Some(true),
        cvchg_loaded: true,
        batt: None,
        ..Default::default()
    });
    assert_eq!(
        out_ff1.hw.hooks.svooc_init_cap_ma, 7300,
        "transient startup FETCH_FAIL x1 must not zero pre-armed svooc_init_cap_ma"
    );
    ctl.apply_tick_output(out_ff1);
    assert_eq!(fs::read_to_string(&init_param).unwrap(), "7300 \n");

    // 2. WebUI status exposes SVOOC_INIT_CAP_MA for diagnostics
    let (rc, st_out) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    assert!(
        st_out.contains("SVOOC_INIT_CAP_MA=7300\n"),
        "status must report SVOOC_INIT_CAP_MA=7300:\n{}",
        st_out
    );

    // 3. Engage AP SVOOC, then drop to PROTO_LOST (usb_online=1, wired_online=0):
    //    svooc_init_cap_ma must remain armed for mid-session SVOOC re-handshake.
    let sv_ok = Some(SvoocStat {
        curr_ok: true,
        full_ok: true,
        warm_ok: true,
        ap_seen: 12,
        warm_cap: true,
        warm_act: true,
        warm_orig: Temp01C(440),
        warm_tgt: Temp01C(495),
        warm_hi: Temp01C(500),
        txbuff_ok: true,
        ..Default::default()
    });
    let out_eng = ctl.engine.step_tick(&TickObs {
        now_ms: 2000,
        usb_online: Some(true),
        adapter_power: 80_000,
        cpa_power: 80_000,
        cvchg_loaded: true,
        svooc_stat: sv_ok,
        batt: Some(BatteryLog {
            vbat_mv: 4200,
            ibat_ma: 4800,
            ui_soc: 60,
            batt_temp: 340,
            wired_online: 1,
            charge_type: 14,
            wired_vbus_mv: 9200,
            ..Default::default()
        }),
        ..Default::default()
    });
    ctl.apply_tick_output(out_eng);
    assert_eq!(read_trimmed(&init_param).as_deref(), Some("7300"));

    let out_lost = ctl.engine.step_tick(&TickObs {
        now_ms: 4000,
        usb_online: Some(true),
        cvchg_loaded: true,
        svooc_stat: sv_ok,
        batt: Some(BatteryLog {
            vbat_mv: 4180,
            ibat_ma: 0,
            ui_soc: 60,
            batt_temp: 340,
            wired_online: 0,
            charge_type: 0,
            wired_vbus_mv: 5000,
            ..Default::default()
        }),
        ..Default::default()
    });
    assert_eq!(out_lost.hw.hooks.svooc_init_cap_ma, 7300);
    ctl.apply_tick_output(out_lost);
    assert_eq!(
        read_trimmed(&init_param).as_deref(),
        Some("7300"),
        "PROTO_LOST release must keep svooc_init_cap_ma armed for re-handshake"
    );

    // 4. Hot-config update SVOOC_CAP_MAX=6500 updates live param; HighTemp Hold clears to 0
    let mut cfg2 = ctl.engine.cfg.clone();
    cfg2.svooc_cap_max = 6500;
    let pol2 = ctl.engine.policy.clone();
    let _ = ctl.engine.apply_config_update(cfg2, pol2, 5000, true);
    let out_cfg = ctl.engine.step_tick(&TickObs {
        now_ms: 5500,
        usb_online: Some(true),
        cvchg_loaded: true,
        svooc_stat: sv_ok,
        batt: Some(BatteryLog {
            vbat_mv: 4200,
            ibat_ma: 4800,
            ui_soc: 60,
            batt_temp: 340,
            wired_online: 1,
            charge_type: 14,
            wired_vbus_mv: 9200,
            ..Default::default()
        }),
        ..Default::default()
    });
    assert_eq!(out_cfg.hw.hooks.svooc_init_cap_ma, 6500);
    ctl.apply_tick_output(out_cfg);
    assert_eq!(read_trimmed(&init_param).as_deref(), Some("6500"));

    // High-temp handover (>= 495) must clear svooc_init_cap_ma to 0
    let out_ht = ctl.engine.step_tick(&TickObs {
        now_ms: 7000,
        usb_online: Some(true),
        cvchg_loaded: true,
        svooc_stat: sv_ok,
        batt: Some(BatteryLog {
            vbat_mv: 4200,
            ibat_ma: 4800,
            ui_soc: 60,
            batt_temp: 496,
            wired_online: 1,
            charge_type: 14,
            wired_vbus_mv: 9200,
            ..Default::default()
        }),
        ..Default::default()
    });
    assert_eq!(out_ht.hw.hooks.svooc_init_cap_ma, 0);
    assert!(!out_ht.hw.hooks.any_kernel_hook());
    ctl.apply_tick_output(out_ht);
    assert_eq!(read_trimmed(&init_param).as_deref(), Some("0"));

    // 5. Controller Drop cleanup clears svooc_init_cap_ma to 0
    fs::write(&init_param, "7300\n").unwrap();
    drop(ctl);
    assert_eq!(read_trimmed(&init_param).as_deref(), Some("0"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_svooc_p0_p1_p2_audit_fixes() {
    use crate::control::thresholds::{KernelSafetyParseResult, KernelSafetyVote, SvoocStat};
    use crate::control::{
        parse_svooc_stat, read_effective_temp_bounds, ControlOut, CurrentActuator,
    };
    use crate::device::detect_voocphy_mode;

    // 1. 18-col, legacy 16-col & 13-col svooc_stat parsing (pcc_bypass, vphy_warm_act, warm_hi)
    let st16 = parse_svooc_stat("1 1 1 42 73 30 120 4 1 1 440 495 500 1 1 1").unwrap();
    assert!(st16.hooks_ready() && st16.pcc_bypass && st16.vphy_warm_act);
    assert_eq!(st16.captured_warm_target(), Some(Temp01C(495)));
    assert_eq!(st16.captured_warm_hi(), Some(Temp01C(500)));

    let st13 = parse_svooc_stat("1 1 1 42 73 0 10 0 1 1 440 495 500").unwrap();
    assert!(!st13.pcc_bypass && !st13.vphy_warm_act);
    assert_eq!(st13.captured_warm_hi(), Some(Temp01C(500)));

    // 2. First-class CurrentActuator & min_active_bus_ma decoupling
    assert_eq!(FastProto::Ufcs.current_actuator(), CurrentActuator::Votable("UFCS_CURR"));
    assert_eq!(FastProto::Pps.current_actuator(), CurrentActuator::Votable("PPS_CURR"));
    assert_eq!(
        FastProto::Svooc.current_actuator(),
        CurrentActuator::KernelParam("svooc_ibus_ma")
    );
    assert_eq!(FastProto::Svooc.min_active_bus_ma(), 300);
    assert_eq!(FastProto::Ufcs.min_active_bus_ma(), 0);

    // 3. Config validation: SVOOC acceleration is governed uniformly by VOOC_ENABLE=0 without rejecting config save
    let pol = DevicePolicy::op13_baseline();
    let mut cfg = Config::default_for(&pol);
    assert_eq!(cfg.svooc_cv_enable, 1, "SVOOC acceleration must default to enabled");
    cfg.vooc_enable = 0;
    assert!(
        cfg.validate_for(&pol).is_ok(),
        "toggling VOOC_ENABLE=0 must validate cleanly even with default SVOOC_CV_ENABLE=1"
    );

    // 4. Recursive DT probe skips 0-byte boolean flags (like qcom,battery_charger) & finds nested 4-byte u32
    let (base, env) = make_temp_env("svooc_p0_p1_p2");
    fs::create_dir_all(env.dt_root.join("soc/qcom,battery_charger")).unwrap();
    fs::write(env.dt_root.join("soc/qcom,battery_charger/oplus,voocphy_support"), []).unwrap();
    fs::create_dir_all(env.dt_root.join("vendor_custom/nested_vooc")).unwrap();
    fs::write(
        env.dt_root.join("vendor_custom/nested_vooc/oplus,voocphy_support"),
        2u32.to_be_bytes(),
    )
    .unwrap();
    assert_eq!(detect_voocphy_mode(&env), (true, false));

    // DT=1 (ADSP) explicitly sets known_adsp=true even when svooc_stat reports ap_seen>0
    let _ = fs::remove_file(env.voocphy_support_cache_file());
    let _ = fs::remove_dir_all(env.dt_root.join("vendor_custom"));
    fs::create_dir_all(env.dt_root.join("soc/oplus,vooc")).unwrap();
    fs::write(env.dt_root.join("soc/oplus,vooc/oplus,voocphy_support"), 1u32.to_be_bytes()).unwrap();
    fs::write(
        env.cvchg_param_dir.join("svooc_stat"),
        "1 1 1 50 0 0 0 0 1 1 440 495 500 1 0 1\n",
    )
    .unwrap();
    assert_eq!(detect_voocphy_mode(&env), (false, true));

    // DT absent + svooc_stat ap_seen>0 -> runtime fallback detects (true, false)
    let _ = fs::remove_file(env.voocphy_support_cache_file());
    let _ = fs::remove_dir_all(env.dt_root.join("soc/oplus,vooc"));
    assert_eq!(detect_voocphy_mode(&env), (true, false));

    // DT absent + ap_seen=0 -> (false, false), leaving runtime ap_seen>0 fallback unblocked in proto_eligible
    let _ = fs::remove_file(env.voocphy_support_cache_file());
    fs::write(
        env.cvchg_param_dir.join("svooc_stat"),
        "1 1 1 0 0 0 0 0 0 0 0 0 0 0 0 0\n",
    )
    .unwrap();
    assert_eq!(detect_voocphy_mode(&env), (false, false));

    // 5. Controller::check_nodes succeeds on AP-VOOCPHY-only device (no UFCS_CURR / PPS_CURR)
    let _ = fs::remove_file(env.voocphy_support_cache_file());
    fs::create_dir_all(env.dt_root.join("soc/oplus,vooc")).unwrap();
    fs::write(env.dt_root.join("soc/oplus,vooc/oplus,voocphy_support"), 3u32.to_be_bytes()).unwrap();
    fs::remove_dir_all(env.vot_dir.join("UFCS_CURR")).unwrap();
    fs::remove_dir_all(env.vot_dir.join("PPS_CURR")).unwrap();
    let mut ctl_ap = Controller::new(env.clone());
    ctl_ap.disarm_cleanup_for_test();
    assert!(
        ctl_ap.check_nodes(),
        "AP-VOOCPHY-only device must pass check_nodes() without UFCS_CURR/PPS_CURR"
    );

    // 6. read_effective_temp_bounds honors svooc_stat 49.5C & WebUI status reports HT_HOLD=1 at 495
    fs::write(env.device_model_cache_file(), "hw1:PKB110\n").unwrap();
    fs::write(&env.conf_path, "SVOOC_CV_ENABLE=1\nVOOC_ENABLE=1\n").unwrap();
    fs::write(
        env.cvchg_param_dir.join("svooc_stat"),
        "1 1 1 20 73 0 10 0 1 1 440 495 500 1 1 1\n",
    )
    .unwrap();
    let (cfg_pkb, pol_pkb) = load_config_and_policy(&env);
    let tb_sv = read_effective_temp_bounds(&env, &cfg_pkb, &pol_pkb, Some(14));
    assert_eq!(tb_sv.engage_max, Temp01C(495));
    assert_eq!(tb_sv.full_hook_max, Temp01C(495));

    fs::write(
        &env.content_file,
        ",495,480,4350,4348,-8000,55,55,1,14,0,4000,9200,55,1,4500,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    let (rc, st_out) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    assert!(st_out.contains("HT_HOLD=1\n"), "SVOOC at 49.5C must report HT_HOLD=1:\n{}", st_out);
    assert!(st_out.contains("POLICY_WARM_TARGET=495\n"), "SVOOC takeover must report 495 warm target:\n{}", st_out);

    // 7. ENGAGE merges cp_fault_cap_ma on tick 1; KernelSafety 0mA / 200mA releases SVOOC; 400mA does NOT round up to 500mA
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let sv_fault = Some(SvoocStat {
        curr_ok: true,
        full_ok: true,
        warm_ok: true,
        ap_seen: 10,
        req_lvl: 30,
        cp_fault: 30,
        curr_patched: 1,
        full_blocked: 0,
        warm_cap: true,
        warm_act: true,
        warm_orig: Temp01C(440),
        warm_tgt: Temp01C(495),
        warm_hi: Temp01C(500),
        pcc_bypass: false,
        vphy_warm_act: true,
        ..Default::default()
    });
    let mk_sv_obs = |now_ms: u64, sv: Option<SvoocStat>, ks: Option<i64>| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 80_000,
        cpa_power: 80_000,
        cvchg_loaded: true,
        svooc_stat: sv,
        kernel_safety: KernelSafetyParseResult {
            vote: ks.map(|ma| KernelSafetyVote {
                voter: "BTB_TEMP_OVER_VOTER".to_string(),
                limit: BusMa(ma),
                hard_stop: ma == 0,
            }),
            malformed_lines: 0,
            node_missing: false,
        },
        batt: Some(BatteryLog {
            charge_type: 14,
            wired_online: 1,
            wired_vbus_mv: 9200,
            ui_soc: 45,
            vbat_mv: 4150,
            ibat_ma: 9000,
            batt_temp: 330,
            ..Default::default()
        }),
        ..TickObs::default()
    };

    // Tick 1 ENGAGE with cp_fault=30 (3000mA) while ibat=9000mA (4500mA bus on 1S) -> initial target must be <= 3000mA!
    let out1 = ctl.engine.step_tick(&mk_sv_obs(1000, sv_fault, None));
    match out1.hw.control {
        ControlOut::Active { proto: FastProto::Svooc, bus_ma, .. } => {
            assert!(
                (300..=3000).contains(&bus_ma),
                "ENGAGE tick 1 must apply cp_fault_cap_ma (<=3000mA), got {}",
                bus_ma
            );
        }
        other => panic!("expected Active SVOOC on ENGAGE, got {:?}", other),
    }

    // KernelSafety = 400mA in CC must write 400mA (NOT round up to 500mA!)
    let out400 = ctl.engine.step_tick(&mk_sv_obs(2000, sv_fault, Some(400)));
    assert_eq!(
        out400.hw.control,
        ControlOut::Active { proto: FastProto::Svooc, bus_ma: 400, force_write: false }
    );

    // KernelSafety = 200mA (< 300mA SVOOC wire min) must release to stock & turn off SVOOC hooks
    let out200 = ctl.engine.step_tick(&mk_sv_obs(3000, sv_fault, Some(200)));
    assert!(
        matches!(out200.hw.control, ControlOut::Released { .. }),
        "SVOOC KernelSafety=200mA must release to stock, got {:?}",
        out200.hw.control
    );
    assert!(!out200.hw.hooks.svooc_full && !out200.hw.hooks.svooc_warm);

    // KernelSafety = 0mA hard stop must also release to stock & turn off SVOOC hooks
    let out0 = ctl.engine.step_tick(&mk_sv_obs(4000, sv_fault, Some(0)));
    assert!(matches!(out0.hw.control, ControlOut::Released { .. }));
    assert!(!out0.hw.hooks.svooc_full && !out0.hw.hooks.svooc_warm);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_tfg_guard_adsp_assist_and_unified_495_temp_bounds() {
    use crate::control::thresholds::{KernelSafetyParseResult, KernelSafetyVote, TfgStat};
    use crate::control::{parse_tfg_stat, ControlOut, TfgGuardState, ADSP_VOOC_RATCHET_SOC};

    // 1. parse_tfg_stat + TfgGuardState smooth derate, hysteresis release & staleness guard
    let st = parse_tfg_stat("1 752 14").unwrap();
    assert!(st.ok && st.temp_01c == Temp01C(752) && st.seq == 14);
    assert!(parse_tfg_stat("1 2000 1").is_none());
    assert!(parse_tfg_stat("1 500 -1").is_none());

    let mut tg = TfgGuardState::default();
    assert_eq!(
        tg.step(Some(TfgStat { ok: true, temp_01c: Temp01C(650), seq: 1 }), BusMa(13_600), BusMa(910), 1000),
        None
    );
    let _ = tg.step(Some(TfgStat { ok: true, temp_01c: Temp01C(725), seq: 2 }), BusMa(13_600), BusMa(910), 3000);
    assert!(tg.active);
    let c1 = tg.step(Some(TfgStat { ok: true, temp_01c: Temp01C(760), seq: 3 }), BusMa(13_600), BusMa(910), 5000).unwrap();
    assert!(c1.0 < 13_600, "T_FG=76.0°C must cut ceiling below 13600mA, got {}", c1.0);
    let c2 = tg.step(Some(TfgStat { ok: true, temp_01c: Temp01C(780), seq: 4 }), BusMa(13_600), BusMa(910), 7000).unwrap();
    assert!(c2.0 <= c1.0 - 1000, "T_FG=78.0°C must rapidly pull back, c1={} c2={}", c1.0, c2.0);
    assert_eq!(
        tg.step(Some(TfgStat { ok: true, temp_01c: Temp01C(780), seq: 4 }), BusMa(13_600), BusMa(910), 25_000),
        None
    );
    assert!(!tg.active);

    // 2. Unified 49.5°C (495) ceiling across BOTH OP13 (OVER_HIGH=510) and MT6993 (OVER_HIGH=500)
    for model in ["PJZ110", "PLG110"] {
        let pol = DevicePolicy::from_profile(lookup_profile(model).unwrap(), "6.6-android15-8-4k");
        let mut cfg = Config::default_for(&pol);
        assert_eq!(cfg.engage_max_temp, 495);
        assert_eq!(cfg.engage_resume_temp, 475);
        assert_eq!(cfg.full_hook_max_temp, 495);
        cfg.thermal_target = 500;
        assert!(cfg.validate_for(&pol).is_ok());
        cfg.thermal_target = 501;
        assert_eq!(cfg.validate_for(&pol).unwrap_err().detail, "THERMAL_TARGET");
        cfg.thermal_target = 495;
        assert!(cfg.validate_for(&pol).is_ok());
        // Legacy v2.3.0 config migration: 500 stays 500 (V2.4.2 口径 300..=500，边界钳制不再重置为 450)
        cfg.thermal_target = 500;
        cfg.engage_max_temp = 500;
        cfg.full_hook_max_temp = 500;
        cfg.sanitize_for(&pol);
        assert_eq!(cfg.thermal_target, 500);
        assert_eq!(cfg.engage_max_temp, 495);
        assert_eq!(cfg.full_hook_max_temp, 495);
        // 越界值改为边界钳制：600 -> 500，200 -> 300
        cfg.thermal_target = 600;
        cfg.sanitize_for(&pol);
        assert_eq!(cfg.thermal_target, 500);
        cfg.thermal_target = 200;
        cfg.sanitize_for(&pol);
        assert_eq!(cfg.thermal_target, 300);
    }

    // 3. Unified SVOOC_CV_ENABLE=1 on ADSP PJZ110:
    //    - Enters AdspVoocAssist (VOOC_CURR + COOL_DOWN=0 + svooc_warm=49.5C + shell_back), NEVER touches FV_MAX or svooc_full
    //    - Anti-windup anchors ith_cur near live ibat_ibus when warming toward THERMAL_TARGET
    //    - At SOC >= 76%, ceiling is strictly non-increasing (matching stock pre_ret_info ratchet)
    //    - Releases ALL cleanly at 49.5°C (495) and resumes at <= 47.5°C (475)
    let (base, env) = make_temp_env("adsp_vooc_unified_495");
    fs::create_dir_all(env.dt_root.join("soc/oplus,vooc")).unwrap();
    fs::write(env.dt_root.join("soc/oplus,vooc/oplus,voocphy_support"), 1u32.to_be_bytes()).unwrap();
    fs::create_dir_all(env.vot_dir.join("VOOC_CURR")).unwrap();
    fs::write(env.vot_dir.join("VOOC_CURR/force_val"), "0\n").unwrap();
    fs::write(env.vot_dir.join("VOOC_CURR/force_active"), "0\n").unwrap();
    fs::write(
        &env.conf_path,
        "THERMAL_TARGET=460\nVOOC_ENABLE=1\nSVOOC_CV_ENABLE=1\nSHELL_TEMP_INJECT=1\nSHELL_TEMP_INJECT_VAL=360\n",
    )
    .unwrap();

    fs::write(env.cvchg_param_dir.join("tfg_stat"), "1 695 8\n").unwrap();
    let (rc, st_txt) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    assert!(st_txt.contains("CAPS_ADSP_VOOC_ASSIST=1\n"), "{}", st_txt);
    assert!(st_txt.contains("TFG_STAT=1 695 8\n"), "{}", st_txt);
    assert!(st_txt.contains("POLICY_ENGAGE_MAX_TEMP=495\n"), "{}", st_txt);

    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    assert!(ctl.engine.caps.supports_adsp_vooc_assist());

    let mk_obs = |now_ms: u64, soc: i64, temp: i64, ibat: i64, ks: Option<i64>| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        screen_on: false,
        kernel_safety: KernelSafetyParseResult {
            vote: ks.map(|ma| KernelSafetyVote {
                voter: "BAD_SUBBOARD_VOTER".to_string(),
                limit: BusMa(ma),
                hard_stop: ma == 0,
            }),
            malformed_lines: 0,
            node_missing: false,
        },
        batt: Some(BatteryLog {
            charge_type: 14,
            wired_online: 1,
            wired_vbus_mv: 9000,
            ui_soc: soc,
            vbat_mv: 4200,
            ibat_ma: ibat,
            batt_temp: temp,
            ..Default::default()
        }),
        ..TickObs::default()
    };

    // Cold plug-in at 45.5°C while still at 5V (both pre-negotiation DCP type=4 and SVOOC 5V type=14)
    // MUST proactively arm svooc_warm_hook + shell_back BEFORE v_high_ok so OEM 44°C WARM never blocks handshake.
    let mut cold_dcp = mk_obs(500, 50, 455, 0, None);
    cold_dcp.batt.as_mut().unwrap().charge_type = 4;
    cold_dcp.batt.as_mut().unwrap().wired_vbus_mv = 5150;
    let out_cold_dcp = ctl.engine.step_tick(&cold_dcp);
    assert!(!ctl.engine.is_adsp_assist());
    assert!(out_cold_dcp.hw.hooks.svooc_warm, "45.5°C 5V pre-negotiation must pre-arm svooc_warm_hook");
    assert_eq!(out_cold_dcp.hw.hooks.shell_inject_val, Some(360));

    let mut cold_sv5v = mk_obs(750, 50, 455, 0, None);
    cold_sv5v.batt.as_mut().unwrap().wired_vbus_mv = 5170;
    let out_cold_sv5v = ctl.engine.step_tick(&cold_sv5v);
    assert!(!ctl.engine.is_adsp_assist());
    assert!(out_cold_sv5v.hw.hooks.svooc_warm, "45.5°C SVOOC 5V must pre-arm svooc_warm_hook");
    assert_eq!(out_cold_sv5v.hw.hooks.shell_inject_val, Some(360));

    // At 45.0°C on SVOOC(14) (above old 43.8°C cap, below unified 49.5°C): active AdspVoocAssist + svooc_warm + shell_inject + CSV row!
    let out1 = ctl.engine.step_tick(&mk_obs(1000, 50, 450, 6000, None));
    assert!(ctl.engine.is_adsp_assist());
    assert!(out1.hw.hooks.svooc_warm, "ADSP assist must arm svooc_warm_hook (49.5°C)");
    assert!(!out1.hw.hooks.svooc_full && !out1.hw.hooks.full && !out1.hw.hooks.ladder);
    assert_eq!(out1.hw.hooks.shell_inject_val, Some(360));
    let csv_row = out1.events.iter().find_map(|e| match e {
        crate::control::TickEvent::Csv(r) => Some(r),
        _ => None,
    }).expect("AdspVoocAssist must emit CSV curve point each tick");
    assert_eq!(csv_row.chgtype, 14);
    assert!(csv_row.target_ma >= 8000 && csv_row.note.starts_with("adsp_assist"));
    match out1.hw.control {
        ControlOut::AdspAssist { vooc_curr_ma } => assert!(vooc_curr_ma >= 8000),
        other => panic!("expected AdspAssist, got {:?}", other),
    }
    ctl.apply_tick_output(out1);
    assert_eq!(fs::read_to_string(env.vot_dir.join("VOOC_CURR/force_active")).unwrap().trim(), "1");
    assert_eq!(fs::read_to_string(env.vot_dir.join("COOL_DOWN/force_active")).unwrap().trim(), "1");
    assert_eq!(fs::read_to_string(env.vot_dir.join("FV_MAX/force_active")).unwrap().trim(), "0");

    // Anti-windup anchor: when live ibat drops to 4000mA (ADSP curve) and temp approaches 46.0°C, ith_cur anchors near 4600mA
    let out_aw = ctl.engine.step_tick(&mk_obs(2000, 70, 456, 4000, None));
    match out_aw.hw.control {
        ControlOut::AdspAssist { vooc_curr_ma } => {
            assert!(
                vooc_curr_ma <= 4600,
                "anti-windup must anchor ADSP VOOC_CURR near ibat+600 (<=4600mA), got {}",
                vooc_curr_ma
            );
        }
        other => panic!("expected AdspAssist, got {:?}", other),
    }

    // At SOC >= 76% (ratchet zone), cooling down does NOT raise VOOC_CURR ceiling back up
    let mut prev_ma = match out_aw.hw.control {
        ControlOut::AdspAssist { vooc_curr_ma } => vooc_curr_ma,
        _ => unreachable!(),
    };
    for step in 1..=25u64 {
        let out_r = ctl.engine.step_tick(&mk_obs(2000 + step * 1000, ADSP_VOOC_RATCHET_SOC + 4, 410, prev_ma, None));
        if let ControlOut::AdspAssist { vooc_curr_ma } = out_r.hw.control {
            assert!(
                vooc_curr_ma <= prev_ma,
                "at SOC>=76% ADSP thermal ceiling must never creep up ({} -> {})",
                prev_ma,
                vooc_curr_ma
            );
            prev_ma = vooc_curr_ma;
        }
    }

    // VOOC_CURR KernelSafety=2500mA clamps vooc_curr_ma <= 2500
    let out_ks = ctl.engine.step_tick(&mk_obs(30_000, 60, 430, 4000, Some(2500)));
    assert_eq!(out_ks.hw.control, ControlOut::AdspAssist { vooc_curr_ma: 2500 });

    // At 49.5°C (495): global step_holds releases ALL (VOOC_CURR, COOL_DOWN, svooc_warm, shell_back) to stock ADSP
    let out_ht = ctl.engine.step_tick(&mk_obs(31_000, 60, 495, 4000, None));
    assert!(ctl.engine.is_high_temp_hold());
    assert!(matches!(out_ht.hw.control, ControlOut::Released { .. }));
    assert!(!out_ht.hw.hooks.svooc_warm);
    assert!(out_ht.hw.hooks.shell_inject_val.is_none());
    ctl.apply_tick_output(out_ht);
    assert_eq!(fs::read_to_string(env.vot_dir.join("VOOC_CURR/force_active")).unwrap().trim(), "0");

    // Resumes cleanly once cooled <= 47.5°C (475)
    let out_res = ctl.engine.step_tick(&mk_obs(36_000, 60, 475, 4000, None));
    assert!(ctl.engine.is_adsp_assist());
    assert!(matches!(out_res.hw.control, ControlOut::AdspAssist { .. }));

    // Regression: wired_online=0 while usb_online=true (protocol drop/re-negotiation) MUST release AdspVoocAssist!
    let mut offline_obs = mk_obs(37_000, 60, 460, 0, None);
    offline_obs.batt.as_mut().unwrap().wired_online = 0;
    let out_drop = ctl.engine.step_tick(&offline_obs);
    assert!(
        !ctl.engine.is_adsp_assist(),
        "step_offline must release AdspVoocAssist on wired_online=0 && usb_online=true"
    );
    assert!(matches!(out_drop.hw.control, ControlOut::Released { .. }));
    assert!(!out_drop.hw.hooks.svooc_warm && out_drop.hw.hooks.shell_inject_val.is_none());
    ctl.apply_tick_output(out_drop);
    assert_eq!(fs::read_to_string(env.vot_dir.join("VOOC_CURR/force_active")).unwrap().trim(), "0");
    assert_eq!(fs::read_to_string(env.vot_dir.join("COOL_DOWN/force_active")).unwrap().trim(), "0");

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_shell_temp_default_gate_hysteresis_ufcs_and_svooc() {
    // 1. Default config now enables SHELL_TEMP_INJECT=1 with batt_temp hysteresis gate
    let (base, env) = make_temp_env("shell_gate_hysteresis");
    fs::create_dir_all(env.dt_root.join("soc/oplus,vooc")).unwrap();
    fs::write(env.dt_root.join("soc/oplus,vooc/oplus,voocphy_support"), 1u32.to_be_bytes()).unwrap();
    fs::create_dir_all(env.vot_dir.join("VOOC_CURR")).unwrap();
    fs::write(env.vot_dir.join("VOOC_CURR/force_val"), "0\n").unwrap();
    fs::write(env.vot_dir.join("VOOC_CURR/force_active"), "0\n").unwrap();
    fs::write(&env.conf_path, "THERMAL_TARGET=450\nSVOOC_CV_ENABLE=1\n").unwrap();

    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    assert_eq!(ctl.engine.cfg.shell_temp_inject, 1);

    let mk = |now_ms: u64, ct: i64, temp: i64| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        batt: Some(BatteryLog {
            charge_type: ct,
            wired_online: 1,
            wired_vbus_mv: 9000,
            ui_soc: 30,
            vbat_mv: 4100,
            ibat_ma: 6000,
            batt_temp: temp,
            ..Default::default()
        }),
        ..TickObs::default()
    };

    // UFCS: cold 30.0°C -> real skin temp (no inject); 36.9°C -> still off
    let o1 = ctl.engine.step_tick(&mk(1000, 15, 300));
    assert_eq!(o1.hw.hooks.shell_inject_val, None);
    let o2 = ctl.engine.step_tick(&mk(2000, 15, SHELL_GATE_ON_01C - 1));
    assert_eq!(o2.hw.hooks.shell_inject_val, None);
    // UFCS hits 37.0°C -> arms 36.0°C inject; stays armed inside hysteresis band (36.0°C)
    let o3 = ctl.engine.step_tick(&mk(3000, 15, SHELL_GATE_ON_01C));
    assert_eq!(o3.hw.hooks.shell_inject_val, Some(360));
    let o4 = ctl.engine.step_tick(&mk(4000, 15, 360));
    assert_eq!(o4.hw.hooks.shell_inject_val, Some(360));
    // UFCS cools to <=35.0°C -> releases inject
    let o5 = ctl.engine.step_tick(&mk(5000, 15, SHELL_GATE_OFF_01C));
    assert_eq!(o5.hw.hooks.shell_inject_val, None);

    // SVOOC (SVOOC_CV_ENABLE=1): 32.9°C -> off; 33.0°C -> on; 32.0°C -> stays on; 31.5°C -> off
    let s1 = ctl.engine.step_tick(&mk(6000, 14, SHELL_GATE_SVOOC_ON_01C - 1));
    assert_eq!(s1.hw.hooks.shell_inject_val, None);
    let s2 = ctl.engine.step_tick(&mk(7000, 14, SHELL_GATE_SVOOC_ON_01C));
    assert_eq!(s2.hw.hooks.shell_inject_val, Some(360));
    let s3 = ctl.engine.step_tick(&mk(8000, 14, 320));
    assert_eq!(s3.hw.hooks.shell_inject_val, Some(360));
    let s4 = ctl.engine.step_tick(&mk(9000, 14, SHELL_GATE_SVOOC_OFF_01C));
    assert_eq!(s4.hw.hooks.shell_inject_val, None);

    // Explicit SHELL_TEMP_INJECT=0 disables injection even at 43.5°C
    ctl.engine.cfg.shell_temp_inject = 0;
    let off = ctl.engine.step_tick(&mk(10_000, 15, 435));
    assert_eq!(off.hw.hooks.shell_inject_val, None);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_timer_reset_poll_debounce_and_plk110_burst_rejection() {
    // 1. Transient wired_online=0 while usb/online=1 (PLK110 TIMER_RESET #3 vbus=1mV) must NOT break
    let mut hits = 0u32;
    for _ in 0..6 {
        assert!(!timer_reset_poll_should_break(Some(true), 0, &mut hits));
    }
    assert!(hits >= 6);
    // Recovering wired_online=1 clears offline_hits
    assert!(!timer_reset_poll_should_break(Some(true), 1, &mut hits));
    assert_eq!(hits, 0);
    // True unplug (usb_online=Some(false) && wired_online=0) breaks on 2nd consecutive poll
    assert!(!timer_reset_poll_should_break(Some(false), 0, &mut hits));
    assert!(timer_reset_poll_should_break(Some(false), 0, &mut hits));
    // Missing usb_online node breaks conservatively on 3rd consecutive poll
    hits = 0;
    assert!(!timer_reset_poll_should_break(None, 0, &mut hits));
    assert!(!timer_reset_poll_should_break(None, 0, &mut hits));
    assert!(timer_reset_poll_should_break(None, 0, &mut hits));

    // 2. PLK110 120W replay pattern: 15s burst at 10.75A followed by 8.85A plateau must NOT trigger throttle
    let mut pt = SustainedPeakTracker::default();
    for s in 0..15u64 {
        pt.observe(BusMa(10_750), s * 1000);
    }
    for s in 15..=160u64 {
        pt.observe(BusMa(8850), s * 1000);
    }
    assert_eq!(pt.peak_ibus, BusMa(8850));
    assert!(!eval_timer_reset_throttle(
        BusMa(10_900),
        BusMa(10_900),
        BusMa(10_900),
        pt.peak_ibus,
        BusMa(8850),
    ));
}

#[test]
fn test_stale_ko_hot_replace_plan_gates() {
    let (base, env) = make_temp_env("stale_ko_hot_replace");
    let osrel = "6.1.141-android14-11-o-g41d58e50fc53";
    let ko_dir = env.mod_dir.join("bin/ko");
    fs::create_dir_all(&ko_dir).unwrap();
    let ko_path = ko_dir.join("6.1-android14-11-4k.ko");
    fs::write(&ko_path, b"fake-ko-payload").unwrap();

    // 1. Module not loaded -> FreshLoad
    fs::write(&env.proc_modules, "oplus_chg_v2 100000 0 - Live 0x0\n").unwrap();
    assert!(matches!(
        plan_ko_load(&env, osrel, false),
        KoLoadPlan::FreshLoad(KoSelection::MatchedKmi { .. })
    ));

    // 2. Module loaded with matching ko_abi -> AlreadyCurrent
    fs::write(&env.proc_modules, "cvchg 65536 0 - Live 0x0\n").unwrap();
    fs::write(
        env.cvchg_param_dir.join("ko_abi"),
        format!("{}\n", EXPECTED_KO_ABI),
    )
    .unwrap();
    assert_eq!(
        plan_ko_load(&env, osrel, false),
        KoLoadPlan::AlreadyCurrent(EXPECTED_KO_ABI)
    );

    // 3. Stale module (missing ko_abi, e.g. v2.2.0 / v2.4.0-beta.1) -> HotReplace
    let _ = fs::remove_file(env.cvchg_param_dir.join("ko_abi"));
    assert!(matches!(
        plan_ko_load(&env, osrel, false),
        KoLoadPlan::HotReplace {
            loaded_abi: None,
            selection: KoSelection::MatchedKmi { .. }
        }
    ));

    // 4. Stale module with older numeric ko_abi=1 -> HotReplace
    fs::write(env.cvchg_param_dir.join("ko_abi"), "1\n").unwrap();
    assert!(matches!(
        plan_ko_load(&env, osrel, false),
        KoLoadPlan::HotReplace {
            loaded_abi: Some(1),
            selection: KoSelection::MatchedKmi { .. }
        }
    ));

    // 5. Controller actively running -> KeepStale (never rmmod underneath live controller)
    assert_eq!(
        plan_ko_load(&env, osrel, true),
        KoLoadPlan::KeepStale {
            loaded_abi: Some(1),
            reason: "controller_running",
        }
    );

    // 6. Crash-loop guard blocks replacement candidate -> KeepStale
    let sig = ko_guard_signature(&ko_path, osrel);
    fs::write(env.ko_guard_file(), format!("{}\n", sig)).unwrap();
    assert_eq!(
        plan_ko_load(&env, osrel, false),
        KoLoadPlan::KeepStale {
            loaded_abi: Some(1),
            reason: "insmod_guard",
        }
    );
    let _ = fs::remove_file(env.ko_guard_file());

    // 7. No matching ko on disk -> KeepStale (never unload working old ko with nothing to load)
    let _ = fs::remove_file(&ko_path);
    assert_eq!(
        plan_ko_load(&env, osrel, false),
        KoLoadPlan::KeepStale {
            loaded_abi: Some(1),
            reason: "no_replacement_ko",
        }
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_kernel_param_watchdog_compares_committed_last_hw_ma() {
    use crate::control::kernel_param_integrity_ok;

    // Uncommitted / cleared actuator (<=0) never triggers false FORCE_REARM
    assert!(kernel_param_integrity_ok(-1, Some("0")));
    assert!(kernel_param_integrity_ok(0, None));
    // Matches previously committed value even when new tick steps target up/down
    assert!(kernel_param_integrity_ok(3500, Some("3500")));
    // External overwrite / reset / missing sysfs param is caught
    assert!(!kernel_param_integrity_ok(3500, Some("0")));
    assert!(!kernel_param_integrity_ok(3500, Some("2500")));
    assert!(!kernel_param_integrity_ok(3500, None));
}

#[test]
fn test_ufcs_adapter_imax_and_oem_ocp_voters_respected() {
    use crate::control::parse_kernel_safety_votes;
    use crate::power::{cap_for_proto_req, ProtoCapReq};

    // 1. Respect ADAPTER_IMAX_VOTER without bypassing OEM OCP on 100W DTBO models
    let op13_100w = cap_for_proto_req(ProtoCapReq {
        chgtype: 15,
        adp_mw: 100_000,
        cpa_mw: 100_000,
        ufcs_cap_max: 13_700,
        pps_cap_max: 5000,
        svooc_cap_max: 9100,
        adapter_imax: 9100,
        ufcs_base_max: 0,
        pps_55w_unlock_active: false,
    })
    .unwrap();
    assert_eq!(op13_100w.cap_ma, 9100);

    // Native 120W models reporting higher adapter_imax & power_mw naturally reach 10900mA
    let op15_120w = cap_for_proto_req(ProtoCapReq {
        chgtype: 15,
        adp_mw: 120_000,
        cpa_mw: 120_000,
        ufcs_cap_max: 10_900,
        pps_cap_max: 5000,
        svooc_cap_max: 10_900,
        adapter_imax: 10_900,
        ufcs_base_max: 0,
        pps_55w_unlock_active: false,
    })
    .unwrap();
    assert_eq!(op15_120w.cap_ma, 10_900);

    // 2. OEM OCP safety voters (IBUS_OVER_VOTER, IBAT_OVER_VOTER, SVOOC_CURR_OCP_VOTER) are recognized
    let u_ocp = parse_kernel_safety_votes(
        "UFCS_CURR: ADAPTER_IMAX_VOTER:\t\ten=1 v=9100\n\
         UFCS_CURR: IBUS_OVER_VOTER:\t\ten=1 v=2000\n",
    );
    assert_eq!(u_ocp.vote.as_ref().map(|v| v.voter.as_str()), Some("IBUS_OVER_VOTER"));
    assert_eq!(u_ocp.vote.as_ref().map(|v| v.limit), Some(BusMa(2000)));

    let u_ibat = parse_kernel_safety_votes("UFCS_CURR: IBAT_OVER_VOTER:\t\ten=1 v=0\n");
    assert_eq!(u_ibat.vote.as_ref().map(|v| v.voter.as_str()), Some("IBAT_OVER_VOTER"));
    assert!(u_ibat.vote.as_ref().is_some_and(|v| v.hard_stop));

    let v_ocp = parse_kernel_safety_votes("VOOC_CURR: SVOOC_CURR_OCP_VOTER:\t\ten=1 v=3000\n");
    assert_eq!(
        v_ocp.vote.as_ref().map(|v| v.voter.as_str()),
        Some("SVOOC_CURR_OCP_VOTER")
    );
    assert_eq!(v_ocp.vote.as_ref().map(|v| v.limit), Some(BusMa(3000)));
}

#[test]
fn test_universal_cp_vbus_headroom_and_hw_trip_protection() {
    use crate::control::{
        cp_vbus_headroom_bounds, is_cp_vbus_in_11v_band, ControlOut, HwTripDetector, HwTripObs,
        PidState, RegInput, TickEvent,
    };
    use crate::webui::dispatch_webui;

    // 1. Fixed 11V rail VBUS headroom bounds (9780/9850mV); 20V & 0V/5V/spike are out of band
    assert_eq!(cp_vbus_headroom_bounds(), (9780, 9850));
    assert!(!is_cp_vbus_in_11v_band(0));
    assert!(!is_cp_vbus_in_11v_band(5150));
    assert!(is_cp_vbus_in_11v_band(6500));
    assert!(is_cp_vbus_in_11v_band(9850));
    assert!(!is_cp_vbus_in_11v_band(10_400));
    assert!(!is_cp_vbus_in_11v_band(10_980));
    assert!(!is_cp_vbus_in_11v_band(20_000));

    // 2. HwTripDetector: 11V rail spike + collapse (0V & GT7Pro partial collapse) & zero-FP gates
    let cfg = Config::default();
    let eff = compute_eff_thresholds(&cfg, 14);
    let mut det = HwTripDetector::default();
    let obs = |vbus_mv, vbat_mv, ibus, v_high_ok, now_ms| HwTripObs {
        vbus_mv,
        vbat_mv,
        ibat_ibus: BusMa(ibus),
        discharging: false,
        v_high_ok,
        saw_high_v: true,
        now_ms,
    };
    // Startup ibat=0 spike must NEVER fire
    assert!(det.observe(obs(8200, 3800, 0, true, 1000)).is_none());
    assert!(det.observe(obs(10_980, 3800, 0, true, 2000)).is_none());
    assert!(det.observe(obs(50, 3800, 0, false, 3000)).is_none());

    // GT8Pro mid-VBUS/mid-VBAT protocol switch drop (8535mV, 4197mV -> 8mV) must NEVER fire
    assert!(det.observe(obs(8535, 4197, 6784, true, 10_000)).is_none());
    assert!(det.observe(obs(8, 4198, 6799, false, 11_000)).is_none());

    // PKG110 11V rail spike (9935 -> 10991 -> 54mV) MUST fire
    assert!(det.observe(obs(9935, 4504, 7229, true, 20_000)).is_none());
    assert!(det.observe(obs(10_991, 4504, 7224, true, 21_000)).is_none());
    assert!(det.is_armed());
    let ev1 = det
        .observe(obs(54, 3889, 0, false, 22_000))
        .expect("11V spike + 0V drop must fire HwTripEvent");
    assert_eq!(ev1.pre_ibus, BusMa(7229));
    assert_eq!(ev1.spike_vbus_mv, 10_991);

    // GT7Pro 2S UFCS partial collapse (9113 -> 10945 -> 6965mV & 45mA) MUST also fire
    assert!(det.observe(obs(9113, 4546, 2646, true, 30_000)).is_none());
    assert!(det.observe(obs(10_945, 4548, 2403, true, 31_000)).is_none());
    let ev2 = det
        .observe(obs(6965, 4249, 45, true, 32_500))
        .expect("11V spike + 7V/45mA collapse must fire HwTripEvent");
    assert_eq!(ev2.pre_ibus, BusMa(2646));

    // Direct 0V drop without prior 11V open-circuit spike (e.g. normal unplug race) must NOT fire
    assert!(det.observe(obs(9620, 4450, 5800, true, 40_000)).is_none());
    assert!(
        det.observe(obs(80, 3920, 0, false, 41_000)).is_none(),
        "direct 0V without 11V open-circuit spike must not false-trigger HW_TRIP"
    );

    // 3. SoftRatchet recovery MUST pause during `ir_drop_hold` and when `vbus >= vbus_warn - 120mV`
    let mut pid = PidState::default();
    pid.latch_overvolt_soft_cap(BusMa(5500), false);
    pid.freeze_raise = false;
    pid.ir_drop_hold = true;
    let mut g = GaugeTracker::default();
    g.update_sample(CellMv(4350), CellMa(4500), CellSeries::S2, true, 1000);
    g.update_sample(CellMv(4360), CellMa(4550), CellSeries::S2, true, 2000);
    let step_at_vbus = |pid: &mut PidState, vbus: i64, gg: &GaugeTracker| {
        pid.step(&RegInput {
            cfg: &cfg,
            eff: &eff,
            gauge: gg,
            proto: FastProto::Svooc,
            series: CellSeries::S2,
            vbat: CellMv(4360),
            vbus_mv: vbus,
            ibat_ibus: BusMa(4550),
            soc: 40,
            discharging: false,
            v_high_ok: true,
            cv_only: false,
            cap: BusMa(7300),
            tfg_protect: None,
            thermal_ceil: BusMa(7300),
            bright_cap: None,
            pps_env: None,
            kernel_safety: None,
            dt_ms: 1000,
            target: BusMa(5500),
            last_written: BusMa(5500),
            cool_mode: false,
        })
    };
    let _ = step_at_vbus(&mut pid, 9000, &g);
    g.update_sample(CellMv(4365), CellMa(4560), CellSeries::S2, true, 3000);
    let _ = step_at_vbus(&mut pid, 9000, &g);
    assert_eq!(
        pid.ratchet.cap,
        Some(BusMa(5500)),
        "ir_drop_hold must pause SoftRatchet recovery"
    );

    pid.ir_drop_hold = false;
    // vbus=9790 >= vbus_warn(9780) blocks both upward raise and ratchet recovery
    g.update_sample(CellMv(4370), CellMa(4570), CellSeries::S2, true, 4000);
    let out_warn = step_at_vbus(&mut pid, 9790, &g);
    assert_eq!(out_warn.adjust, 0, "vbus >= vbus_warn must freeze upward raise");
    g.update_sample(CellMv(4375), CellMa(4580), CellSeries::S2, true, 5000);
    let _ = step_at_vbus(&mut pid, 9790, &g);
    assert_eq!(
        pid.ratchet.cap,
        Some(BusMa(5500)),
        "vbus near warn must pause SoftRatchet recovery"
    );

    // reset_after_timer_reset clears HwTripDetector armed state
    let _ = pid.hw_trip.observe(obs(9600, 4450, 4000, true, 6000));
    let _ = pid.hw_trip.observe(obs(10_980, 4450, 4000, true, 7000));
    assert!(pid.hw_trip.is_armed());
    pid.reset_after_timer_reset(&eff, CellMv(4100), 8000);
    assert!(!pid.hw_trip.is_armed());

    // 4. ControlEngine end-to-end: 20V immune, CP_HEADROOM step-down + 500ms fast poll,
    //    and 2x HW_TRIP locks SOFT_CAP_LOCKED & persists ovp_cap_ma across BUS_DROP.
    let (base, env) = make_temp_env("cp_headroom_hw_trip");
    let vooc_dt = env.dt_root.join("soc/oplus,vooc");
    fs::create_dir_all(&vooc_dt).unwrap();
    fs::write(vooc_dt.join("oplus,voocphy_support"), 3u32.to_be_bytes()).unwrap();
    fs::write(env.device_model_cache_file(), "hw1:PKG110\n").unwrap();
    fs::write(&env.proc_modules, "cvchg 145808 0 - Live 0x0\n").unwrap();
    fs::write(&env.conf_path, "SVOOC_CV_ENABLE=1\nVOOC_ENABLE=1\nSVOOC_CAP_MAX=7300\n").unwrap();

    let sv_ok = Some(crate::control::thresholds::SvoocStat {
        curr_ok: true,
        full_ok: true,
        warm_ok: true,
        ap_seen: 10,
        warm_cap: true,
        warm_act: true,
        warm_orig: Temp01C(440),
        warm_tgt: Temp01C(495),
        warm_hi: Temp01C(500),
        txbuff_ok: true,
        ..Default::default()
    });
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let mk_obs = |now_ms: u64, vbat_mv: i64, ibat_ma: i64, vbus_mv: i64| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 80_000,
        cpa_power: 80_000,
        cvchg_loaded: true,
        svooc_stat: sv_ok,
        batt: Some(BatteryLog {
            charge_type: 14,
            wired_online: 1,
            wired_vbus_mv: vbus_mv,
            ui_soc: 30,
            vbat_mv,
            ibat_ma,
            batt_temp: 390,
            ..Default::default()
        }),
        ..TickObs::default()
    };

    // Engage and verify 20V rail never triggers CP_HEADROOM
    let _ = ctl.engine.step_tick(&mk_obs(1000, 4050, 8000, 9000));
    let out_20v = ctl.engine.step_tick(&mk_obs(2000, 4100, 12_000, 20_000));
    assert!(
        !out_20v
            .events
            .iter()
            .any(|e| matches!(e, TickEvent::Csv(r) if r.note == "CP_HEADROOM" || r.note == "HW_TRIP")),
        "20V rail must not trigger 11V CP_HEADROOM or HW_TRIP"
    );

    // Fast polling (500ms) when vbus >= vbus_warn - 180 (9600mV) even while vbat < warn
    let out_fast = ctl.engine.step_tick(&mk_obs(3000, 4350, 11_000, 9650));
    assert_eq!(out_fast.sleep_ms, 500, "near-warn VBUS must accelerate poll to 500ms");

    // Proactive CP_HEADROOM step-down at vbus=9860 >= 9850mV
    let out_cp = ctl.engine.step_tick(&mk_obs(4000, 4440, 12_000, 9860));
    assert!(
        out_cp
            .events
            .iter()
            .any(|e| matches!(e, TickEvent::Csv(r) if r.note == "CP_HEADROOM")),
        "vbus=9860mV must trigger proactive CP_HEADROOM step-down"
    );
    assert!(matches!(out_cp.hw.control, ControlOut::Active { bus_ma, .. } if bus_ma < 6000));

    // Episode 1 & 2 HW_TRIP within 120s -> SOFT_CAP_LOCKED + persisted ovp_cap_ma
    let _ = ctl.engine.step_tick(&mk_obs(6000, 4460, 11_000, 9750));
    let _ = ctl.engine.step_tick(&mk_obs(7000, 4460, 11_000, 10_990));
    let out_t1 = ctl.engine.step_tick(&mk_obs(8000, 3900, 0, 54));
    assert!(out_t1.events.iter().any(|e| matches!(e, TickEvent::Csv(r) if r.note == "HW_TRIP")));
    assert!(ctl.engine.target_ma() <= 4700, "1st HW_TRIP must derate to ~85% of 5500mA, got {}", ctl.engine.target_ma());

    let _ = ctl.engine.step_tick(&mk_obs(15_000, 4420, 9000, 9600));
    let _ = ctl.engine.step_tick(&mk_obs(16_000, 4420, 9000, 10_985));
    let out_t2 = ctl.engine.step_tick(&mk_obs(17_000, 3910, 0, 62));
    assert!(
        out_t2.events.iter().any(|e| matches!(e, TickEvent::Csv(r) if r.note == "SOFT_CAP_LOCK")),
        "2nd HW_TRIP within 120s must lock SOFT_CAP_LOCKED"
    );
    assert!(
        ctl.engine.session.ovp_cap_ma.is_some_and(|c| c.0 <= 3900),
        "2nd HW_TRIP must persist locked cap into SessionMemory.ovp_cap_ma, got {:?}",
        ctl.engine.session.ovp_cap_ma
    );
    assert!(ctl.engine.session.conservative_cell);

    // WebUI csv_read counts HW_TRIP under PROTECT_HITS
    let csv_name = "cvchg-run-1799999998.csv";
    let csv_body = "\
epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n\
1799999998.0,init,,,,,,,start series=1S\n\
1799999998.5,35,4460,11000,390,9860,14,5600,CP_HEADROOM\n\
1799999999.0,35,3900,0,390,54,14,4700,HW_TRIP\n";
    fs::create_dir_all(&env.log_dir).unwrap();
    fs::write(env.log_dir.join(csv_name), csv_body).unwrap();
    let (rc, wout) = dispatch_webui(&env, &["csv_read".into(), csv_name.into()]);
    assert_eq!(rc, 0, "{}", wout);
    assert!(wout.contains("PROTECT_HITS=1\n"), "HW_TRIP must count in PROTECT_HITS:\n{}", wout);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_high_soc_coarse_lead_guards_and_calm_ocv_failsafe_recover() {
    use crate::control::{ControlOut, PidState, RegInput, TickEvent};

    let cfg = Config::default();
    let eff = compute_eff_thresholds(&cfg, 15); // sp=4560, warn=4500, stop=4530

    let step_pid = |pid: &mut PidState,
                    g: &GaugeTracker,
                    proto: FastProto,
                    series: CellSeries,
                    vbat: i64,
                    ibat_ibus: i64,
                    soc: i64,
                    target: i64| {
        pid.step(&RegInput {
            cfg: &cfg,
            eff: &eff,
            gauge: g,
            proto,
            series,
            vbat: CellMv(vbat),
            vbus_mv: 9200,
            ibat_ibus: BusMa(ibat_ibus),
            soc,
            discharging: false,
            v_high_ok: true,
            cv_only: false,
            cap: BusMa(7300),
            tfg_protect: None,
            thermal_ceil: BusMa(7300),
            bright_cap: None,
            pps_env: None,
            kernel_safety: None,
            dt_ms: 1000,
            target: BusMa(target),
            last_written: BusMa(target),
            cool_mode: false,
        })
    };

    // 1. Unchanged gauge frame (`!g.fresh`) near warn / high SOC must NOT take coarse step on UFCS
    let mut g = GaugeTracker::default();
    g.update_sample(CellMv(4440), CellMa(3500), CellSeries::S1, true, 1000);
    g.update_sample(CellMv(4465), CellMa(3600), CellSeries::S1, true, 2000);
    g.update_sample(CellMv(4465), CellMa(3600), CellSeries::S1, true, 3000); // !fresh, !stale
    assert!(!g.fresh && !g.stale && g.seen_fresh);
    let mut pid = PidState::default();
    let out_unfresh = step_pid(&mut pid, &g, FastProto::Ufcs, CellSeries::S1, 4465, 1800, 70, 2000);
    assert_eq!(
        out_unfresh.target_current,
        BusMa(2020),
        "unchanged gauge frame near warn/high SOC must take +1% fine step instead of coarse"
    );

    // 2. Post-warn near-warn dip (`seen_warn_vbat=true`, vbat in `[warn-80, warn)`) must pause coarse
    g.update_sample(CellMv(4473), CellMa(3576), CellSeries::S1, true, 4000); // fresh
    let mut pid_pw = PidState {
        seen_warn_vbat: true,
        integral: 200,
        last_error: eff.setpoint - 4473,
        ..PidState::default()
    };
    let out_pw = step_pid(&mut pid_pw, &g, FastProto::Ufcs, CellSeries::S1, 4473, 1788, 70, 2700);
    assert_eq!(
        out_pw.target_current,
        BusMa(2727),
        "post-warn near-warn dip must step +1% fine rather than +200mA coarse"
    );

    // 3. 1S high-SOC UFCS lead headroom cap (max +350mA bus over ibat_ibus) prevents runaway pre-command
    g.update_sample(CellMv(4390), CellMa(3800), CellSeries::S1, true, 5000);
    let mut pid_lead = PidState {
        integral: 200,
        last_error: eff.setpoint - 4390,
        ..PidState::default()
    };
    // ibat_ibus=1900, target=2100 -> remaining lead = 1900 + 350 - 2100 = 150mA (not +500mA)
    let out_lead = step_pid(&mut pid_lead, &g, FastProto::Ufcs, CellSeries::S1, 4390, 1900, 71, 2100);
    assert_eq!(
        out_lead.target_current,
        BusMa(2250),
        "1S high-SOC UFCS coarse step must respect +350mA bus lead cap"
    );
    // When target already exceeds ibat_ibus + 350mA, coarse is suppressed to +1% fine step
    let out_over = step_pid(&mut pid_lead, &g, FastProto::Ufcs, CellSeries::S1, 4390, 1900, 71, 2500);
    assert_eq!(
        out_over.target_current,
        BusMa(2525),
        "target already ahead of 1S lead cap must fall back to +1% fine step"
    );

    // 4. High-SOC FAILSAFE_HOLD calm-OCV recovery: resting OCV 4235mV (> 4200mV) recovers after 5s zero current
    let (base, env) = make_temp_env("calm_ocv_recover");
    fs::write(env.device_model_cache_file(), "hw1:PKX110\n").unwrap();
    let _ = fs::remove_file(&env.conf_path);
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let mk_obs = |now_ms: u64, vbat_mv: i64, ibat_ma: i64, vbus_mv: i64| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 80_000,
        cpa_power: 80_000,
        cvchg_loaded: true,
        batt: Some(BatteryLog {
            charge_type: 15,
            wired_online: 1,
            wired_vbus_mv: vbus_mv,
            ui_soc: 72,
            vbat_mv,
            ibat_ma,
            batt_temp: 365,
            ..Default::default()
        }),
        ..TickObs::default()
    };
    let _ = ctl.engine.step_tick(&mk_obs(1000, 4350, 4500, 9200));
    let _ = ctl.engine.step_tick(&mk_obs(2000, 4595, 5800, 9450)); // instant failsafe latch
    assert!(ctl.engine.is_failsafe_latched());

    // Active current (ibat=1400 > 50) at 4235mV must NOT start calm timer
    let _ = ctl.engine.step_tick(&mk_obs(3000, 4235, 1400, 5200));
    assert!(ctl.engine.is_failsafe_latched());

    // Zero current at 4450mV (> warn 4490 - 60 = 4430mV) must NOT recover in 5s
    let _ = ctl.engine.step_tick(&mk_obs(4000, 4450, 0, 5000));
    let _ = ctl.engine.step_tick(&mk_obs(10_000, 4450, 0, 5000));
    assert!(ctl.engine.is_failsafe_latched());

    // Zero current at 4380mV (<= 4430mV, realistic ~90% SOC OCV): stays latched at +4s, recovers cleanly at +5s
    let _ = ctl.engine.step_tick(&mk_obs(11_000, 4380, 0, 5000));
    let _ = ctl.engine.step_tick(&mk_obs(15_000, 4380, 0, 5000));
    assert!(ctl.engine.is_failsafe_latched(), "must wait full 5s calm window");
    let out_rec = ctl.engine.step_tick(&mk_obs(16_000, 4380, 0, 5000));
    assert!(!ctl.engine.is_failsafe_latched(), "calm-OCV must recover after 5s zero-current rest");
    assert!(
        out_rec.events.iter().any(|e| matches!(e, TickEvent::Log(m) if m.contains("calm_ocv"))),
        "recovery log must report calm_ocv"
    );
    assert!(matches!(out_rec.hw.control, ControlOut::Released { .. }));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_ufcs_cap_max_migration_and_legacy_alias() {
    use crate::config::conf_update_keys;

    let (base, env) = make_temp_env("ufcs_cap_max_migration");

    // 1. Legacy CAP_MAX reads cleanly into ufcs_cap_max
    fs::write(&env.conf_path, "# user comment\nCAP_MAX=7300\nTHERMAL_TARGET=440\n").unwrap();
    let cfg_legacy = Config::parse_file(&env.conf_path);
    assert_eq!(cfg_legacy.ufcs_cap_max, 7300);

    // 2. UFCS_CAP_MAX takes precedence over legacy CAP_MAX regardless of key ordering
    fs::write(&env.conf_path, "UFCS_CAP_MAX=8500\nCAP_MAX=5000\n").unwrap();
    assert_eq!(Config::parse_file(&env.conf_path).ufcs_cap_max, 8500);
    fs::write(&env.conf_path, "CAP_MAX=5000\nUFCS_CAP_MAX=8500\n").unwrap();
    assert_eq!(Config::parse_file(&env.conf_path).ufcs_cap_max, 8500);

    // 3. conf_update_keys migrates CAP_MAX= in-place to UFCS_CAP_MAX= without leaving duplicates
    fs::write(&env.conf_path, "# keep comment\nCAP_MAX=7300\nPPS_CAP_MAX=5000\n").unwrap();
    assert!(conf_update_keys(&env, &["UFCS_CAP_MAX=8000".into()], false));
    let migrated = fs::read_to_string(&env.conf_path).unwrap();
    assert!(migrated.contains("# keep comment\n"));
    assert!(migrated.contains("UFCS_CAP_MAX=8000\n"));
    assert!(!migrated.contains("\nCAP_MAX="));

    // 4. WebUI set_conf / status use UFCS_CAP_MAX and POLICY_UFCS_CAP_MAX
    let (rc, out) = dispatch_webui(&env, &["set_conf".into(), "UFCS_CAP_MAX=8800".into()]);
    assert_eq!(rc, 0, "{}", out);
    let (rc_s, st) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc_s, 0);
    assert!(st.contains("CFG_UFCS_CAP_MAX=8800\n"), "{}", st);
    assert!(st.contains("POLICY_UFCS_CAP_MAX=9100\n"), "{}", st);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_svooc_default_on_vooc_toggle_and_reset_conf_init_cap_sync() {
    use crate::sys::read_trimmed;

    let (base, env) = make_temp_env("svooc_default_reset_sync");
    let vooc_dt = env.dt_root.join("soc/oplus,vooc");
    fs::create_dir_all(&vooc_dt).unwrap();
    fs::write(vooc_dt.join("oplus,voocphy_support"), 3u32.to_be_bytes()).unwrap();
    fs::write(env.device_model_cache_file(), "hw1:PKG110\n").unwrap();
    let init_param = env.cvchg_param_dir.join("svooc_init_cap_ma");
    fs::write(&init_param, "0\n").unwrap();

    // 1. Default config enables SVOOC_CV_ENABLE=1
    let (cfg0, pol0) = load_config_and_policy(&env);
    assert_eq!(cfg0.svooc_cv_enable, 1);
    assert_eq!(pol0.svooc_cap_max(), BusMa(7300));

    // 2. Disabling VOOC_ENABLE=0 succeeds cleanly (no svooc_cv_needs_vooc rejection) & zeroes svooc_init_cap_ma
    let (rc0, out0) = dispatch_webui(&env, &["set_conf".into(), "VOOC_ENABLE=0".into()]);
    assert_eq!(rc0, 0, "VOOC_ENABLE=0 must succeed with default SVOOC_CV_ENABLE=1: {}", out0);
    assert_eq!(read_trimmed(&init_param).as_deref(), Some("0"));

    // 3. Re-enabling VOOC_ENABLE=1 restores pre-armed 7300mA
    let (rc1, out1) = dispatch_webui(&env, &["set_conf".into(), "VOOC_ENABLE=1".into()]);
    assert_eq!(rc1, 0, "{}", out1);
    assert_eq!(read_trimmed(&init_param).as_deref(), Some("7300"));

    // 4. reset_conf with ctl_pid==0 and !ht_hold must re-sync svooc_init_cap_ma back to policy 7300mA
    fs::write(&init_param, "5000\n").unwrap();
    let (rc_r, out_r) = dispatch_webui(&env, &["reset_conf".into()]);
    assert_eq!(rc_r, 0, "{}", out_r);
    assert_eq!(
        read_trimmed(&init_param).as_deref(),
        Some("7300"),
        "reset_conf must re-arm svooc_init_cap_ma to default policy when not in HT hold"
    );

    // 5. reset_conf during high-temp hold must leave svooc_init_cap_ma cleared at 0
    fs::write(
        &env.content_file,
        ",498,480,4350,4348,-4000,55,55,1,14,0,4000,9200,55,1,4500,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    let (rc_ht, out_ht) = dispatch_webui(&env, &["reset_conf".into()]);
    assert_eq!(rc_ht, 0, "{}", out_ht);
    assert!(out_ht.contains("DEFERRED_HIGH_TEMP=1\n"), "{}", out_ht);
    assert_eq!(read_trimmed(&init_param).as_deref(), Some("0"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_hook_gates_zero_leak_on_5v_dcp_pd_and_post_full_trickle() {
    use crate::control::thresholds::SvoocStat;

    let (base, env) = make_temp_env("hook_gates_zero_leak");
    let vooc_dt = env.dt_root.join("soc/oplus,vooc");
    fs::create_dir_all(&vooc_dt).unwrap();
    fs::write(vooc_dt.join("oplus,voocphy_support"), 3u32.to_be_bytes()).unwrap();
    fs::write(env.device_model_cache_file(), "hw1:PKG110\n").unwrap();
    fs::write(&env.conf_path, "VOOC_ENABLE=1\nSHELL_TEMP_INJECT=1\n").unwrap();

    let sv_ok = Some(SvoocStat {
        curr_ok: true,
        full_ok: true,
        warm_ok: true,
        ap_seen: 12,
        warm_cap: true,
        warm_act: true,
        warm_orig: Temp01C(440),
        warm_tgt: Temp01C(495),
        warm_hi: Temp01C(500),
        txbuff_ok: true,
        ..Default::default()
    });
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();

    let mk = |now_ms: u64, ct: i64, vbus: i64, temp: i64, soc: i64| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 80_000,
        cpa_power: 80_000,
        cvchg_loaded: true,
        svooc_stat: sv_ok,
        batt: Some(BatteryLog {
            charge_type: ct,
            wired_online: 1,
            wired_vbus_mv: vbus,
            ui_soc: soc,
            vbat_mv: 4200,
            ibat_ma: 1500,
            batt_temp: temp,
            ..Default::default()
        }),
        ..TickObs::default()
    };

    // 1. Steady 5V DCP (<41°C) must NOT arm warm / svooc_warm / shell_inject
    let o_dcp = ctl.engine.step_tick(&mk(1000, 4, 5150, 385, 50));
    assert!(!o_dcp.hw.hooks.warm && !o_dcp.hw.hooks.svooc_warm);
    assert_eq!(o_dcp.hw.hooks.shell_inject_val, None);

    // 2. 18W PD (type=6) even at 43.0°C must NOT leak warm / svooc_warm / shell_inject
    let o_pd = ctl.engine.step_tick(&mk(2000, 6, 9000, 430, 50));
    assert!(!o_pd.hw.hooks.warm && !o_pd.hw.hooks.svooc_warm);
    assert_eq!(o_pd.hw.hooks.shell_inject_val, None);

    // 3. Post-100% 5V trickle (DCP 5.15V & SVOOC 5.15V) must NOT arm warm / svooc_warm / shell_inject
    let o_full_dcp = ctl.engine.step_tick(&mk(3000, 4, 5150, 440, 100));
    assert!(!o_full_dcp.hw.hooks.warm && !o_full_dcp.hw.hooks.svooc_warm);
    assert_eq!(o_full_dcp.hw.hooks.shell_inject_val, None);

    let o_full_sv = ctl.engine.step_tick(&mk(4000, 14, 5150, 440, 100));
    assert!(!o_full_sv.hw.hooks.warm && !o_full_sv.hw.hooks.svooc_warm);
    assert_eq!(o_full_sv.hw.hooks.shell_inject_val, None);

    // 4. Hot cold-plug SVOOC pre-neg (DCP 5V at 45.5°C, soc=50) DOES pre-arm svooc_warm & shell_inject
    let o_hot = ctl.engine.step_tick(&mk(5000, 4, 5150, 455, 50));
    assert!(o_hot.hw.hooks.svooc_warm);
    assert_eq!(o_hot.hw.hooks.shell_inject_val, Some(360));

    // 5. desired_hw(&self) purity: repeated calls return identical snapshots without mutating state
    let hw_a = ctl.engine.desired_hw(None, sv_ok.as_ref(), None, true, false);
    let hw_b = ctl.engine.desired_hw(None, sv_ok.as_ref(), None, true, false);
    assert_eq!(hw_a, hw_b);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_adsp_vooc_assist_tfg_guard_ocp_and_vooc_curr_nodes() {
    use crate::control::thresholds::{KernelSafetyParseResult, KernelSafetyVote, TfgStat};
    use crate::control::{ControlOut, TickEvent};

    let (base, env) = make_temp_env("adsp_tfg_ocp_nodes");
    fs::create_dir_all(env.dt_root.join("soc/oplus,vooc")).unwrap();
    fs::write(env.dt_root.join("soc/oplus,vooc/oplus,voocphy_support"), 1u32.to_be_bytes()).unwrap();
    fs::create_dir_all(env.vot_dir.join("VOOC_CURR")).unwrap();
    fs::write(env.vot_dir.join("VOOC_CURR/force_val"), "0\n").unwrap();
    fs::write(env.vot_dir.join("VOOC_CURR/force_active"), "0\n").unwrap();
    fs::write(
        env.vot_dir.join("VOOC_CURR/status"),
        "VOOC_CURR: SVOOC_CURR_OCP_VOTER:\t\ten=1 v=3000\nVOOC_CURR: effective=SVOOC_CURR_OCP_VOTER type=Min v=3000\n",
    )
    .unwrap();
    fs::write(&env.conf_path, "THERMAL_TARGET=480\nVOOC_ENABLE=1\n").unwrap();

    // 1. webui nodes exposes VOOC_CURR when present
    let (rc_n, nodes_out) = dispatch_webui(&env, &["nodes".into()]);
    assert_eq!(rc_n, 0);
    assert!(nodes_out.contains("FAV=VOOC_CURR|0|0\n"), "{}", nodes_out);
    assert!(nodes_out.contains("EFF=VOOC_CURR|"), "{}", nodes_out);

    // 2. AdspVoocAssist enforces TfgGuardState & SVOOC_CURR_OCP_VOTER
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let mk = |now_ms: u64, tfg_t: i64, seq: u32, ks_ma: Option<i64>| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        tfg_stat: Some(TfgStat {
            ok: true,
            temp_01c: Temp01C(tfg_t),
            seq,
        }),
        kernel_safety: KernelSafetyParseResult {
            vote: ks_ma.map(|ma| KernelSafetyVote {
                voter: "SVOOC_CURR_OCP_VOTER".to_string(),
                limit: BusMa(ma),
                hard_stop: ma == 0,
            }),
            malformed_lines: 0,
            node_missing: false,
        },
        batt: Some(BatteryLog {
            charge_type: 14,
            wired_online: 1,
            wired_vbus_mv: 9200,
            ui_soc: 35,
            vbat_mv: 4180,
            ibat_ma: 8500,
            batt_temp: 370,
            ..Default::default()
        }),
        screen_on: false,
        ..TickObs::default()
    };

    let mut obs_on = mk(900, 680, 1, None);
    obs_on.screen_on = true;
    let o_bright = ctl.engine.step_tick(&obs_on);
    assert_eq!(o_bright.hw.control, ControlOut::AdspAssist { vooc_curr_ma: 8000 });

    let o1 = ctl.engine.step_tick(&mk(1000, 680, 1, None));
    assert_eq!(o1.hw.control, ControlOut::AdspAssist { vooc_curr_ma: 9100 });
    let snap_adsp = ctl.engine.state_snapshot();
    assert_eq!(snap_adsp.phase, "adsp_assist");
    assert_eq!(snap_adsp.target_ma, 9100, "AdspVoocAssist state_snapshot target_ma must match vooc_curr_ma");
    assert_eq!(snap_adsp.ceiling_ma, 9100);

    // recon includes VOOC_CURR and legacy C14/C15 SVOOC fallback symbols
    let recon_txt = crate::device::run_recon(&env);
    assert!(recon_txt.contains("VOOC_CURR=ok"), "recon must report VOOC_CURR:\n{}", recon_txt);
    assert!(crate::device::OPLUS_CHG_V2_SYMS.contains(&"oplus_vooc_query_temp_range"));
    assert!(crate::device::OPLUS_CHG_V2_SYMS.contains(&"oplus_vooc_get_temp_range"));
    assert!(crate::device::OPLUS_CHG_V2_SYMS.contains(&"oplus_vooc_is_allow_fast_chg"));

    // Hot T_FG ramp (74.0°C -> 77.5°C) must engage TFG_PROTECT and pull VOOC_CURR well below 9100mA
    let mut saw_tfg_log = false;
    let mut last_ma = 9100i64;
    for step in 1..=8u64 {
        let out = ctl.engine.step_tick(&mk(1000 + step * 1000, 735 + (step as i64) * 5, 1 + step as u32, None));
        if out.events.iter().any(|e| matches!(e, TickEvent::Log(m) if m.contains("TFG_PROTECT on"))) {
            saw_tfg_log = true;
        }
        if let ControlOut::AdspAssist { vooc_curr_ma } = out.hw.control {
            last_ma = vooc_curr_ma;
        }
    }
    assert!(saw_tfg_log, "AdspVoocAssist must engage TfgGuardState when T_FG rises");
    assert!(last_ma < 7500, "T_FG guard must derate ADSP VOOC_CURR below 7500mA, got {}", last_ma);

    // SVOOC_CURR_OCP_VOTER=3000mA must hard-cap ADSP VOOC_CURR <= 3000mA
    let o_ocp = ctl.engine.step_tick(&mk(12_000, 680, 20, Some(3000)));
    assert_eq!(o_ocp.hw.control, ControlOut::AdspAssist { vooc_curr_ma: 3000 });

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_shell_inject_state_matrix_and_failsafe_high_soc_30s_handover() {
    use crate::control::{ControlOut, TickEvent};

    // 1. WebUI SHELL_INJECT_STATE & SHELL_INJECT_GATE_TEMP semantic matrix
    let (base, env) = make_temp_env("shell_state_and_30s_rest");
    // Unplugged (wired_online=0, charge_type=0)
    fs::write(
        &env.content_file,
        ",320,310,4100,4098,100,60,60,0,0,0,0,0,60,0,4500,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    let (_, s_unplug) = dispatch_webui(&env, &["status".into()]);
    assert!(s_unplug.contains("SHELL_INJECT_STATE=unplugged\n"), "{}", s_unplug);

    // UFCS below 37.0°C -> standby with gate 370
    fs::write(
        &env.content_file,
        ",340,330,4200,4198,-5000,60,60,1,15,0,4000,9500,60,1,4500,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    let (_, s_ufcs) = dispatch_webui(&env, &["status".into()]);
    assert!(s_ufcs.contains("SHELL_INJECT_STATE=standby\n"), "{}", s_ufcs);
    assert!(s_ufcs.contains("SHELL_INJECT_GATE_TEMP=370\n"), "{}", s_ufcs);

    // SVOOC without AP/ADSP SVOOC capability -> idle_proto; with ADSP VOOC_CURR -> standby with gate 330
    fs::write(
        &env.content_file,
        ",310,300,4200,4198,-5000,60,60,1,14,0,4000,9200,60,1,4500,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    let (_, s_sv_nocap) = dispatch_webui(&env, &["status".into()]);
    assert!(s_sv_nocap.contains("SHELL_INJECT_STATE=idle_proto\n"), "{}", s_sv_nocap);

    fs::create_dir_all(env.vot_dir.join("VOOC_CURR")).unwrap();
    fs::create_dir_all(env.dt_root.join("soc/oplus,vooc")).unwrap();
    fs::write(
        env.dt_root.join("soc/oplus,vooc/oplus,voocphy_support"),
        1u32.to_be_bytes(),
    )
    .unwrap();
    let _ = fs::remove_file(env.voocphy_support_cache_file());
    let (_, s_sv) = dispatch_webui(&env, &["status".into()]);
    assert!(s_sv.contains("SHELL_INJECT_STATE=standby\n"), "{}", s_sv);
    assert!(s_sv.contains("SHELL_INJECT_GATE_TEMP=330\n"), "{}", s_sv);

    // Non-fastchg 5V DCP (type=4, normal temp <41°C) -> idle_proto; hot cold-plug DCP (>=41°C) -> standby
    fs::write(
        &env.content_file,
        ",340,330,4200,4198,-1500,60,60,1,4,0,1500,5100,60,1,4500,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    let (_, s_dcp) = dispatch_webui(&env, &["status".into()]);
    assert!(s_dcp.contains("SHELL_INJECT_STATE=idle_proto\n"), "{}", s_dcp);

    fs::write(
        &env.content_file,
        ",425,410,4200,4198,-1500,60,60,1,4,0,1500,5100,60,1,4500,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    let (_, s_hot_dcp) = dispatch_webui(&env, &["status".into()]);
    assert!(s_hot_dcp.contains("SHELL_INJECT_STATE=standby\n"), "{}", s_hot_dcp);

    // Active injection -> active (marker + thermal_zone42/temp match 36000mC)
    let tz42 = env.thermal_root.join("thermal_zone42");
    fs::write(env.shell_inject_file(), "360\n").unwrap();
    fs::write(tz42.join("temp"), "36000\n").unwrap();
    let (_, s_act) = dispatch_webui(&env, &["status".into()]);
    assert!(s_act.contains("SHELL_INJECT_STATE=active\n"), "{}", s_act);
    let _ = fs::remove_file(env.shell_inject_file());
    fs::write(tz42.join("temp"), "33000\n").unwrap();

    // Explicit SHELL_TEMP_INJECT=0 -> off
    fs::write(&env.conf_path, "SHELL_TEMP_INJECT=0\n").unwrap();
    let (_, s_off) = dispatch_webui(&env, &["status".into()]);
    assert!(s_off.contains("SHELL_INJECT_STATE=off\n"), "{}", s_off);

    // 2. High-SOC 30s resting FAILSAFE_HOLD handover (prevents late-CV deadlock when OCV > warn-60mV)
    fs::write(env.device_model_cache_file(), "hw1:PKX110\n").unwrap();
    let _ = fs::remove_file(&env.conf_path);
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let mk_obs = |now_ms: u64, vbat_mv: i64, ibat_ma: i64, vbus_mv: i64| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 80_000,
        cpa_power: 80_000,
        cvchg_loaded: true,
        batt: Some(BatteryLog {
            charge_type: 15,
            wired_online: 1,
            wired_vbus_mv: vbus_mv,
            ui_soc: 94,
            vbat_mv,
            ibat_ma,
            batt_temp: 360,
            ..Default::default()
        }),
        ..TickObs::default()
    };
    let _ = ctl.engine.step_tick(&mk_obs(1000, 4460, 2200, 9200));
    let _ = ctl.engine.step_tick(&mk_obs(2000, 4595, 2200, 9200)); // instant failsafe latch
    assert!(ctl.engine.is_failsafe_latched());

    // PKX110: warn=4490 -> calm_vbat_max=4430, stop=4520 -> rest_vbat_max=4490.
    // Resting OCV=4470mV at 94% SOC stays latched for 29s, then cleanly hands over to stock at 30s!
    let _ = ctl.engine.step_tick(&mk_obs(10_000, 4470, 0, 5000));
    let _ = ctl.engine.step_tick(&mk_obs(39_000, 4470, 0, 5000));
    assert!(ctl.engine.is_failsafe_latched(), "must wait full 30s before high_soc_rest handover");
    let out_ho = ctl.engine.step_tick(&mk_obs(40_000, 4470, 0, 5000));
    assert!(!ctl.engine.is_failsafe_latched(), "30s quiescent rest must unlock CHG_DISABLE");
    assert!(!out_ho.hw.chg_disable);
    assert!(matches!(out_ho.hw.control, ControlOut::Released { .. }));
    assert!(
        out_ho.events.iter().any(|e| matches!(e, TickEvent::Log(m) if m.contains("high_soc_rest"))),
        "handover log must report high_soc_rest"
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_timer_reset_strategy_isolation_fault_guards_and_renego_deadlock_fix() {
    use crate::control::thresholds::{
        KernelSafetyParseResult, KernelSafetyVote, SvoocStat, SvoocTrVerify, SvoocTrVerifyOutcome,
    };
    use crate::control::{
        eval_timer_reset_poll, svooc_tr_exit_ready, TickEvent, TimerResetPoll, TimerResetStrategy,
    };
    use crate::device::PlatformCaps;
    use crate::sys::read_trimmed;

    // 0. FastProto declarative strategy invariants (UFCS=MmiPulse, SVOOC=VoocDisableCycle, PPS=None)
    assert_eq!(FastProto::Ufcs.timer_reset_strategy(), TimerResetStrategy::MmiPulse);
    assert_eq!(FastProto::Svooc.timer_reset_strategy(), TimerResetStrategy::VoocDisableCycle);
    assert_eq!(FastProto::Pps.timer_reset_strategy(), TimerResetStrategy::None);
    assert!(FastProto::Ufcs.supports_timer_reset());
    assert!(FastProto::Svooc.supports_timer_reset());
    assert!(!FastProto::Pps.supports_timer_reset());
    assert_eq!(FastProto::Ufcs.tr_isolate_protos(), &[FastProto::Svooc]);
    assert_eq!(FastProto::Svooc.tr_isolate_protos(), &[FastProto::Ufcs, FastProto::Pps]);
    assert_eq!(FastProto::Pps.tr_isolate_protos(), &[]);
    assert!(FastProto::Ufcs.is_tr_crosstalk(14));
    assert!(!FastProto::Ufcs.is_tr_crosstalk(8));
    assert!(FastProto::Svooc.is_tr_crosstalk(15));
    assert!(FastProto::Svooc.is_tr_crosstalk(8));
    assert!(!FastProto::Svooc.is_tr_crosstalk(14));

    assert!(svooc_tr_exit_ready(2, 4900));
    assert!(svooc_tr_exit_ready(6, 5100));
    assert!(!svooc_tr_exit_ready(14, 4900));
    assert!(!svooc_tr_exit_ready(2, 6500));

    let caps_all = PlatformCaps {
        has_ufcs_curr: true,
        has_pps_curr: true,
        has_ap_voocphy: true,
        ..Default::default()
    };
    // Symmetric poll evaluator: UFCS vs SVOOC (including ap_seen & PPS/UFCS crosstalk)
    assert_eq!(eval_timer_reset_poll(FastProto::Ufcs, 15, 9200, 0, 0, &caps_all), TimerResetPoll::Renegotiated);
    assert_eq!(eval_timer_reset_poll(FastProto::Ufcs, 15, 5100, 0, 0, &caps_all), TimerResetPoll::Continue);
    assert_eq!(eval_timer_reset_poll(FastProto::Ufcs, 14, 9200, 0, 0, &caps_all), TimerResetPoll::CompetingProto);
    assert_eq!(eval_timer_reset_poll(FastProto::Svooc, 14, 9100, 101, 100, &caps_all), TimerResetPoll::Renegotiated);
    assert_eq!(eval_timer_reset_poll(FastProto::Svooc, 14, 9100, 100, 100, &caps_all), TimerResetPoll::Continue);
    assert_eq!(eval_timer_reset_poll(FastProto::Svooc, 14, 6800, 105, 100, &caps_all), TimerResetPoll::Continue);
    assert_eq!(eval_timer_reset_poll(FastProto::Svooc, 15, 9200, 105, 100, &caps_all), TimerResetPoll::CompetingProto);
    assert_eq!(eval_timer_reset_poll(FastProto::Svooc, 8, 9200, 105, 100, &caps_all), TimerResetPoll::CompetingProto);

    // 1. SvoocTrVerify matrix: 40s no-recovery latch, 3-tick relapse debounce, own-limit cancel, 60s pass
    let mut v_norec = SvoocTrVerify::new(BusMa(9000), 1000);
    assert_eq!(v_norec.step(39_000, BusMa(7200), false), SvoocTrVerifyOutcome::Pending);
    assert_eq!(v_norec.step(41_000, BusMa(7200), false), SvoocTrVerifyOutcome::LatchFailed("no_recovery_40s"));

    let mut v_rel = SvoocTrVerify::new(BusMa(9000), 1000);
    assert_eq!(v_rel.step(15_000, BusMa(8500), false), SvoocTrVerifyOutcome::Pending);
    assert_eq!(v_rel.step(20_000, BusMa(7200), false), SvoocTrVerifyOutcome::Pending);
    assert_eq!(v_rel.step(21_000, BusMa(7200), false), SvoocTrVerifyOutcome::Pending);
    assert_eq!(v_rel.step(22_000, BusMa(8500), false), SvoocTrVerifyOutcome::Pending); // glitch cleared
    assert_eq!(v_rel.step(30_000, BusMa(7200), false), SvoocTrVerifyOutcome::Pending);
    assert_eq!(v_rel.step(31_000, BusMa(7200), false), SvoocTrVerifyOutcome::Pending);
    assert_eq!(v_rel.step(32_000, BusMa(7200), false), SvoocTrVerifyOutcome::LatchFailed("relapse_under_60s"));

    let mut v_cancel = SvoocTrVerify::new(BusMa(9000), 1000);
    assert_eq!(v_cancel.step(10_000, BusMa(6000), true), SvoocTrVerifyOutcome::Cancelled);

    let mut v_ok = SvoocTrVerify::new(BusMa(9000), 1000);
    assert_eq!(v_ok.step(15_000, BusMa(8100), false), SvoocTrVerifyOutcome::Pending);
    assert_eq!(v_ok.step(74_000, BusMa(8900), false), SvoocTrVerifyOutcome::Pending);
    assert_eq!(v_ok.step(75_000, BusMa(8900), false), SvoocTrVerifyOutcome::Passed);

    let (base, mut env) = make_temp_env("svooc_vooc_disable_tr");
    let vooc_dt = env.dt_root.join("soc/oplus,vooc");
    fs::create_dir_all(&vooc_dt).unwrap();
    fs::write(vooc_dt.join("oplus,voocphy_support"), 2u32.to_be_bytes()).unwrap();
    fs::write(env.device_model_cache_file(), "hw1:PKJ110\n").unwrap();
    fs::write(&env.proc_modules, "cvchg 145808 0 - Live 0x0\n").unwrap();
    fs::write(&env.conf_path, "UFCS_ENABLE=1\nVOOC_ENABLE=1\nPPS_ENABLE=1\nTIMER_RESET_ENABLE=1\n").unwrap();

    // 2. REAL (dry_run=false) multi-node atomic isolation & clean_unplug_exit cleanup recovery
    let mut ctl_io = Controller::new(env.clone());
    ctl_io.disarm_cleanup_for_test();
    ctl_io.isolate_competing_proto_for_tr(FastProto::Svooc);
    assert!(ctl_io.temp_isolate_disable_node("VOOC_DISABLE"));
    assert_eq!(read_trimmed(&env.vot_dir.join("UFCS_DISABLE/force_active")).as_deref(), Some("1"));
    assert_eq!(read_trimmed(&env.vot_dir.join("PPS_DISABLE/force_active")).as_deref(), Some("1"));
    assert_eq!(read_trimmed(&env.vot_dir.join("VOOC_DISABLE/force_active")).as_deref(), Some("1"));
    // Stage 3 single release clears only VOOC_DISABLE while keeping UFCS/PPS isolated
    assert!(ctl_io.release_single_temp_disable("VOOC_DISABLE"));
    assert_eq!(read_trimmed(&env.vot_dir.join("VOOC_DISABLE/force_active")).as_deref(), Some("0"));
    assert_eq!(read_trimmed(&env.vot_dir.join("UFCS_DISABLE/force_active")).as_deref(), Some("1"));
    assert_eq!(read_trimmed(&env.vot_dir.join("PPS_DISABLE/force_active")).as_deref(), Some("1"));
    // Re-hold VOOC_DISABLE and simulate unplug exit mid-Stage-2: restore_temp_proto_disable clears all 3
    assert!(ctl_io.temp_isolate_disable_node("VOOC_DISABLE"));
    ctl_io.engine.clean_unplug_exit = true;
    ctl_io.restore_temp_proto_disable();
    assert_eq!(read_trimmed(&env.vot_dir.join("UFCS_DISABLE/force_active")).as_deref(), Some("0"));
    assert_eq!(read_trimmed(&env.vot_dir.join("PPS_DISABLE/force_active")).as_deref(), Some("0"));
    assert_eq!(read_trimmed(&env.vot_dir.join("VOOC_DISABLE/force_active")).as_deref(), Some("0"));

    // Respect user-disabled protocol (PPS_ENABLE=0 stays disabled after restore)
    fs::write(&env.conf_path, "UFCS_ENABLE=1\nVOOC_ENABLE=1\nPPS_ENABLE=0\nTIMER_RESET_ENABLE=1\n").unwrap();
    let mut ctl_dis = Controller::new(env.clone());
    ctl_dis.disarm_cleanup_for_test();
    assert!(crate::sys::set_disable_node(&env, "PPS_DISABLE", 1));
    ctl_dis.isolate_competing_proto_for_tr(FastProto::Svooc);
    assert!(ctl_dis.temp_isolate_disable_node("VOOC_DISABLE"));
    ctl_dis.restore_temp_proto_disable();
    assert_eq!(read_trimmed(&env.vot_dir.join("UFCS_DISABLE/force_active")).as_deref(), Some("0"));
    assert_eq!(read_trimmed(&env.vot_dir.join("VOOC_DISABLE/force_active")).as_deref(), Some("0"));
    assert_eq!(read_trimmed(&env.vot_dir.join("PPS_DISABLE/force_active")).as_deref(), Some("1"));
    assert!(crate::sys::set_disable_node(&env, "PPS_DISABLE", 0));

    // 3. SVOOC gates: cp_fault>0, vphy_warm_act=0 @ >=43.0°C block TR; healthy 9A->7.2A fires;
    //    renego=0 immediately exits Active -> Idle and latches session.
    fs::write(&env.conf_path, "UFCS_ENABLE=1\nVOOC_ENABLE=1\nPPS_ENABLE=1\nTIMER_RESET_ENABLE=1\n").unwrap();
    env.dry_run = true;
    let sv_base = SvoocStat {
        curr_ok: true,
        full_ok: true,
        warm_ok: true,
        ap_seen: 25,
        warm_cap: true,
        warm_act: true,
        warm_orig: Temp01C(440),
        warm_tgt: Temp01C(495),
        warm_hi: Temp01C(500),
        vphy_warm_act: true,
        txbuff_ok: true,
        ..Default::default()
    };
    let mut ctl_sv = Controller::new(env.clone());
    ctl_sv.disarm_cleanup_for_test();
    let mk_sv = |now_ms: u64, ibat: i64, temp: i64, st: SvoocStat| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        svooc_stat: Some(st),
        screen_on: false,
        batt: Some(BatteryLog {
            charge_type: 14,
            wired_online: 1,
            wired_vbus_mv: 9200,
            ui_soc: 45,
            vbat_mv: 4420,
            ibat_ma: ibat,
            batt_temp: temp,
            ..Default::default()
        }),
        ..TickObs::default()
    };
    for sec in [1u64, 15, 30, 160, 175] {
        let out = ctl_sv.engine.step_tick(&mk_sv(sec * 1000, 8900, 420, sv_base));
        ctl_sv.apply_tick_output(out);
    }
    let sv_fault = SvoocStat { cp_fault: 35, ..sv_base };
    for sec in 176u64..=179 {
        let out = ctl_sv.engine.step_tick(&mk_sv(sec * 1000, 2400, 420, sv_fault));
        assert!(!out.events.iter().any(|e| matches!(e, TickEvent::TimerReset(_))));
    }
    let sv_no_vphy = SvoocStat { vphy_warm_act: false, ..sv_base };
    if let Some(a) = ctl_sv.engine.active_mut() {
        a.target = BusMa(9100);
    }
    for sec in 180u64..=183 {
        let out = ctl_sv.engine.step_tick(&mk_sv(sec * 1000, 7200, 435, sv_no_vphy));
        assert!(
            !out.events.iter().any(|e| matches!(e, TickEvent::TimerReset(_))),
            "vphy_warm_act=0 at 43.5C must block SVOOC Timer Reset"
        );
    }
    // Re-trigger healthy SVOOC TR at 42.0C (even without vphy_warm_act) and simulate renego=0
    if let Some(a) = ctl_sv.engine.active_mut() {
        a.target = BusMa(9100);
    }
    let mut sv_fired = false;
    for sec in 185u64..=190 {
        let out = ctl_sv.engine.step_tick(&mk_sv(sec * 1000, 7200, 420, sv_no_vphy));
        if out.events.iter().any(|e| matches!(e, TickEvent::TimerReset("adapter_throttle"))) {
            sv_fired = true;
            break;
        }
    }
    assert!(sv_fired, "healthy SVOOC 9A->7.2A drop at 42.0C must trigger VOOC_DISABLE TR");
    let _ = ctl_sv.engine.finish_timer_reset(
        Some(BatteryLog {
            charge_type: 14,
            wired_online: 1,
            wired_vbus_mv: 4780,
            ui_soc: 45,
            vbat_mv: 4000,
            ibat_ma: 1000,
            batt_temp: 420,
            ..Default::default()
        }),
        200_000,
        false,
        8000,
        12,
        true,
    );
    assert!(!ctl_sv.engine.is_engaged(), "SVOOC renego=0 must exit Active to Idle immediately");
    assert!(ctl_sv.engine.session.is_tr_latched(FastProto::Svooc), "SVOOC renego=0 must latch session TR off");

    // 4. UFCS TR: non-cable OEM safety voter blocks TR; CABLE_MAX_VOTER allows;
    //    renego=0 at 5V exits Active cleanly after 8s grace window (no deadlock).
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let mk_ufcs = |now_ms: u64, vbus: i64, ibat: i64, ks: Option<(&str, i64)>| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        screen_on: false,
        kernel_safety: KernelSafetyParseResult {
            vote: ks.map(|(voter, ma)| KernelSafetyVote {
                voter: voter.to_string(),
                limit: BusMa(ma),
                hard_stop: ma == 0,
            }),
            malformed_lines: 0,
            node_missing: false,
        },
        batt: Some(BatteryLog {
            charge_type: 15,
            wired_online: 1,
            wired_vbus_mv: vbus,
            ui_soc: 45,
            vbat_mv: 4450,
            ibat_ma: ibat,
            batt_temp: 420,
            ..Default::default()
        }),
        ..TickObs::default()
    };
    for sec in [1u64, 15, 30, 160, 175] {
        let out = ctl.engine.step_tick(&mk_ufcs(sec * 1000, 9200, 8900, None));
        ctl.apply_tick_output(out);
    }
    for sec in 176u64..=179 {
        let out = ctl.engine.step_tick(&mk_ufcs(sec * 1000, 9200, 2400, Some(("BAD_SUBBOARD_VOTER", 3500))));
        assert!(
            !out.events.iter().any(|e| matches!(e, TickEvent::TimerReset(_))),
            "BAD_SUBBOARD_VOTER must block UFCS Timer Reset"
        );
    }
    if let Some(a) = ctl.engine.active_mut() {
        a.target = BusMa(9100);
    }
    let mut fired = false;
    for sec in 185u64..=192 {
        let out = ctl.engine.step_tick(&mk_ufcs(sec * 1000, 9200, 7200, Some(("CABLE_MAX_VOTER", 10_000))));
        if out.events.iter().any(|e| matches!(e, TickEvent::TimerReset("adapter_throttle"))) {
            fired = true;
            break;
        }
    }
    assert!(fired, "UFCS throttle with healthy CABLE_MAX_VOTER must trigger Timer Reset");

    // 4a. UFCS TR finishing on competing SVOOC (ct=14) must not arm 8s grace window
    let _ = ctl.engine.finish_timer_reset(
        Some(BatteryLog {
            charge_type: 14,
            wired_online: 1,
            wired_vbus_mv: 9200,
            ui_soc: 45,
            vbat_mv: 4200,
            ibat_ma: 3000,
            batt_temp: 420,
            ..Default::default()
        }),
        210_000,
        false,
        2000,
        2,
        true,
    );
    assert_eq!(ctl.engine.active().unwrap().renegotiate_until_ms, 0);

    // 4b. UFCS renego=0 stuck at 5V (ct=15, saw_high_v=false) must exit Active after 8s grace expires
    let _ = ctl.engine.finish_timer_reset(
        Some(BatteryLog {
            charge_type: 15,
            wired_online: 1,
            wired_vbus_mv: 4800,
            ui_soc: 45,
            vbat_mv: 4000,
            ibat_ma: 900,
            batt_temp: 420,
            ..Default::default()
        }),
        220_000,
        false,
        2000,
        12,
        true,
    );
    assert_eq!(ctl.engine.active().unwrap().renegotiate_until_ms, 228_000);
    let out_grace = ctl.engine.step_tick(&mk_ufcs(229_000, 4800, 900, None));
    assert!(!ctl.engine.is_engaged(), "UFCS renego=0 grace expiry at 5V must exit Active to Idle");
    assert!(
        out_grace.events.iter().any(|e| matches!(e, TickEvent::Log(m) if m.contains("TIMER_RESET_GRACE_EXPIRED"))),
        "must log TIMER_RESET_GRACE_EXPIRED"
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_svooc_tr_audit_fixes_restore_retry_pre_ap_seen_and_self_limits() {
    use crate::control::thresholds::{SvoocStat, SvoocTrVerify};
    use crate::control::TickEvent;
    use crate::sys::{read_trimmed, set_disable_node};

    let (base, mut env) = make_temp_env("svooc_tr_audit_fixes");
    let vooc_dt = env.dt_root.join("soc/oplus,vooc");
    fs::create_dir_all(&vooc_dt).unwrap();
    fs::write(vooc_dt.join("oplus,voocphy_support"), 2u32.to_be_bytes()).unwrap();
    fs::write(env.device_model_cache_file(), "hw1:PKJ110\n").unwrap();
    fs::write(&env.proc_modules, "cvchg 145808 0 - Live 0x0\n").unwrap();
    fs::write(&env.conf_path, "UFCS_ENABLE=1\nVOOC_ENABLE=1\nPPS_ENABLE=1\nTIMER_RESET_ENABLE=1\n").unwrap();
    fs::write(&env.usb_online_file, "1\n").unwrap();
    let head = ",batt_temp,shell_temp,vbat_mv,vbat_min_mv,ibat_ma,batt_soc,ui_soc,wired_online,charge_type,notify_code,wired_ibus_ma,wired_vbus_mv,smooth_soc,led_on,fv_mv,fcc_ma,wired_icl_ma,mmi_chg,batt_soh,batt_rm,batt_fcc\n";
    let sv_param = env.cvchg_param_dir.join("svooc_stat");
    fs::create_dir_all(&env.cvchg_param_dir).unwrap();
    fs::write(env.cvchg_param_dir.join("svooc_ibus_ma"), "0\n").unwrap();
    fs::write(env.cvchg_param_dir.join("svooc_full_hook"), "1\n").unwrap();
    fs::write(env.cvchg_param_dir.join("svooc_init_cap_ma"), "9100\n").unwrap();

    // 1. restore_temp_proto_disable() retains nodes on failure & succeeds on retry (normal + HT hold)
    let mut ctl_r = Controller::new(env.clone());
    ctl_r.disarm_cleanup_for_test();
    ctl_r.isolate_competing_proto_for_tr(FastProto::Svooc);
    assert!(ctl_r.temp_isolate_disable_node("VOOC_DISABLE"));
    let ufcs_fa = env.vot_dir.join("UFCS_DISABLE/force_active");
    let ufcs_orig = fs::read_to_string(&ufcs_fa).unwrap();
    fs::remove_file(&ufcs_fa).unwrap();
    fs::create_dir(&ufcs_fa).unwrap(); // triggers instant EISDIR on write -> sync returns false
    assert!(!ctl_r.restore_temp_proto_disable(), "failed sync must return false");
    assert_eq!(ctl_r.temp_disabled_nodes.len(), 3, "all 3 nodes must be retained for retry");
    fs::remove_dir(&ufcs_fa).unwrap();
    fs::write(&ufcs_fa, ufcs_orig).unwrap();
    ctl_r.run_tick_housekeeping();
    assert!(ctl_r.temp_disabled_nodes.is_empty(), "run_loop housekeeping must retry and clear retained nodes");
    assert_eq!(read_trimmed(&env.vot_dir.join("VOOC_DISABLE/force_active")).as_deref(), Some("0"));
    assert_eq!(read_trimmed(&env.vot_dir.join("UFCS_DISABLE/force_active")).as_deref(), Some("0"));
    assert_eq!(read_trimmed(&env.vot_dir.join("PPS_DISABLE/force_active")).as_deref(), Some("0"));

    // 1b. HT-hold restore retains only the node that failed to clear while releasing others
    ctl_r.isolate_competing_proto_for_tr(FastProto::Svooc);
    assert!(ctl_r.temp_isolate_disable_node("VOOC_DISABLE"));
    let pps_fa = env.vot_dir.join("PPS_DISABLE/force_active");
    let pps_orig = fs::read_to_string(&pps_fa).unwrap();
    fs::remove_file(&pps_fa).unwrap();
    fs::create_dir(&pps_fa).unwrap();
    ctl_r.engine.phase = ChargePhase::Hold(crate::control::engine::HoldState::HighTemp);
    assert!(!ctl_r.restore_temp_proto_disable());
    assert_eq!(ctl_r.temp_disabled_nodes, vec!["PPS_DISABLE"]);
    assert_eq!(read_trimmed(&env.vot_dir.join("UFCS_DISABLE/force_active")).as_deref(), Some("0"));
    assert_eq!(read_trimmed(&env.vot_dir.join("VOOC_DISABLE/force_active")).as_deref(), Some("0"));
    fs::remove_dir(&pps_fa).unwrap();
    fs::write(&pps_fa, pps_orig).unwrap();
    ctl_r.run_tick_housekeeping();
    assert!(ctl_r.temp_disabled_nodes.is_empty(), "run_loop housekeeping must also retry HT-hold restores");
    assert_eq!(read_trimmed(&env.vot_dir.join("PPS_DISABLE/force_active")).as_deref(), Some("0"));
    ctl_r.engine.phase = ChargePhase::Idle;

    // 2. Stage 2 transient VOOC_DISABLE=1 write failure keeps Active, does NOT latch or bump count
    let sv_base = SvoocStat {
        curr_ok: true,
        full_ok: true,
        warm_ok: true,
        ap_seen: 100,
        warm_cap: true,
        warm_act: true,
        warm_orig: Temp01C(440),
        warm_tgt: Temp01C(495),
        warm_hi: Temp01C(500),
        vphy_warm_act: true,
        txbuff_ok: true,
        ..Default::default()
    };
    let mk_sv = |now_ms: u64, vbus: i64, ibat: i64, vbat: i64| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        svooc_stat: Some(sv_base),
        batt: Some(BatteryLog {
            charge_type: 14,
            wired_online: 1,
            wired_vbus_mv: vbus,
            ui_soc: 45,
            vbat_mv: vbat,
            ibat_ma: ibat,
            batt_temp: 400,
            ..Default::default()
        }),
        ..TickObs::default()
    };
    for sec in [1u64, 15, 30] {
        let out = ctl_r.engine.step_tick(&mk_sv(sec * 1000, 9200, 8900, 4400));
        ctl_r.apply_tick_output(out);
    }
    let vooc_fa = env.vot_dir.join("VOOC_DISABLE/force_active");
    let vooc_orig = fs::read_to_string(&vooc_fa).unwrap();
    fs::remove_file(&vooc_fa).unwrap();
    fs::create_dir(&vooc_fa).unwrap();
    ctl_r.run_svooc_disable_timer_reset_io(FastProto::Svooc, "adapter_throttle");
    assert!(ctl_r.engine.is_engaged(), "transient VOOC_DISABLE=1 failure must keep Active");
    assert_eq!(ctl_r.engine.session.timer_reset_count, 0);
    assert!(!ctl_r.engine.session.is_tr_latched(FastProto::Svooc));
    fs::remove_dir(&vooc_fa).unwrap();
    fs::write(&vooc_fa, vooc_orig).unwrap();
    assert!(ctl_r.restore_temp_proto_disable());

    // 3. Stage 2 -> pre_ap_seen -> Stage 3 ordering rejects old-session tail frames
    fs::write(&env.head_file, head).unwrap();
    let write_batt = |ct: i64, vbus: i64| {
        let row = format!(",400,350,4350,4348,-4000,45,45,1,{},0,4000,{},45,0,4560,9100,4000,1,100,2500,5500\n", ct, vbus);
        fs::write(&env.content_file, row).unwrap();
    };
    let write_sv_ap = |ap_seen: i64| {
        fs::write(&sv_param, format!("1 1 1 {} 91 0 10 0 1 1 440 495 500 0 1 1 50 1\n", ap_seen)).unwrap();
    };
    write_sv_ap(100);
    write_batt(14, 9100);
    let content_bg = env.content_file.clone();
    let sv_bg = sv_param.clone();
    let bg = std::thread::spawn(move || {
        // Old session tail frame increments ap_seen 100 -> 105 before exiting to ct=2 / 4800mV
        fs::write(&sv_bg, "1 1 1 105 91 0 10 0 1 1 440 495 500 0 1 1 50 1\n").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        let row = ",400,350,4100,4098,-1000,45,45,1,2,0,1000,4800,45,0,4560,9100,2000,1,100,2500,5500\n";
        fs::write(&content_bg, row).unwrap();
    });
    let (exit_ok, _) = ctl_r.wait_svooc_soft_exit(2500, 15, 20);
    bg.join().unwrap();
    assert!(exit_ok, "Stage 2 must succeed once ct=2 && vbus=4800");
    let pre_ap_seen = crate::control::read_svooc_stat(&env).unwrap().ap_seen;
    assert_eq!(pre_ap_seen, 105, "pre_ap_seen sampled post-exit must capture tail frame count 105");
    write_batt(14, 9100);
    let (stale_ok, _, _) = ctl_r.poll_svooc_renegotiation(FastProto::Svooc, pre_ap_seen, 100, 20);
    assert!(!stale_ok, "ap_seen==pre_ap_seen (105) must not pass as fresh re-handshake");
    write_sv_ap(106);
    let (fresh_ok, _, _) = ctl_r.poll_svooc_renegotiation(FastProto::Svooc, pre_ap_seen, 100, 20);
    assert!(fresh_ok, "fresh ap_seen (106 > 105) at ct=14 && vbus=9100 must succeed");

    // 4. Stage 2 HV exit timeout (renego=0 while still ct=14 && vbus=8900) keeps Active & thermal.ith_cur
    ctl_r.engine.session.thermal.ith_cur = 6500;
    ctl_r.engine.session.thermal.ceil = 6500;
    let _ = ctl_r.engine.finish_timer_reset(
        Some(BatteryLog {
            charge_type: 14,
            wired_online: 1,
            wired_vbus_mv: 8900,
            ui_soc: 45,
            vbat_mv: 4350,
            ibat_ma: 7200,
            batt_temp: 420,
            ..Default::default()
        }),
        40_000,
        false,
        8000,
        8,
        true,
    );
    assert!(ctl_r.engine.is_engaged(), "HV ct=14 exit timeout must stay Active");
    assert_eq!(ctl_r.engine.session.thermal.ith_cur, 6500, "thermal.ith_cur must be preserved");
    assert!(ctl_r.engine.active().unwrap().saw_high_v);
    assert!(ctl_r.engine.session.is_tr_latched(FastProto::Svooc));

    // 5. SvoocTrVerify self-limit cancellations (ratchet.cap, eff.stop, same-tick CP_HEADROOM cut)
    env.dry_run = true;
    let mut ctl_v = Controller::new(env.clone());
    ctl_v.disarm_cleanup_for_test();
    for sec in [1u64, 15, 30] {
        let out = ctl_v.engine.step_tick(&mk_sv(sec * 1000, 9200, 8900, 4400));
        ctl_v.apply_tick_output(out);
    }
    // 5a: ratchet.cap < req cancels without latching
    ctl_v.engine.session.svooc_tr_verify = Some(SvoocTrVerify::new(BusMa(9000), 30_000));
    ctl_v.engine.active_mut().unwrap().pid.ratchet.cap = Some(BusMa(7000));
    let out_r = ctl_v.engine.step_tick(&mk_sv(31_000, 9200, 6800, 4400));
    assert!(ctl_v.engine.session.svooc_tr_verify.is_none());
    assert!(!ctl_v.engine.session.is_tr_latched(FastProto::Svooc));
    assert!(out_r.events.iter().any(|e| matches!(e, TickEvent::Log(m) if m.contains("SVOOC_TR_VERIFY cancelled"))));

    // 5b: vbat >= eff.stop cancels without latching
    ctl_v.engine.active_mut().unwrap().pid.ratchet.cap = None;
    ctl_v.engine.session.svooc_tr_verify = Some(SvoocTrVerify::new(BusMa(9000), 32_000));
    let stop_mv = ctl_v.engine.eff.stop;
    let _ = ctl_v.engine.step_tick(&mk_sv(33_000, 9200, 7200, stop_mv));
    assert!(ctl_v.engine.session.svooc_tr_verify.is_none());
    assert!(!ctl_v.engine.session.is_tr_latched(FastProto::Svooc));

    // 5c: same-tick ordering inversion — CP_HEADROOM on the 3rd relapse tick (ibat=7200 < req=8100)
    //     must cancel SvoocTrVerify before SvoocTrVerify::step() can latch `relapse_under_60s`.
    let mut v_rel2 = SvoocTrVerify::new(BusMa(9000), 30_000);
    v_rel2.recovered_at_ms = Some(30_000);
    v_rel2.relapse_hits = 2;
    ctl_v.engine.session.svooc_tr_verify = Some(v_rel2);
    ctl_v.engine.active_mut().unwrap().target = BusMa(8500);
    ctl_v.engine.active_mut().unwrap().pid.last_vbus_cut_ms = 0;
    let out_cp = ctl_v.engine.step_tick(&mk_sv(35_000, 9900, 7200, 4400));
    assert!(
        out_cp.events.iter().any(|e| matches!(e, TickEvent::Log(m) if m.contains("SVOOC_TR_VERIFY cancelled (cut=CP_HEADROOM"))),
        "CP_HEADROOM cut must cancel SvoocTrVerify on the same tick even on 3rd relapse hit"
    );
    assert!(ctl_v.engine.session.svooc_tr_verify.is_none());
    assert!(!ctl_v.engine.session.is_tr_latched(FastProto::Svooc));

    // 5d: PID raise limiters (vbat >= eff.warn, ir_drop_hold, vbus_hold_raise) cancel when target < req
    //     even past the 40s recovery deadline.
    let (vbus_warn, _) = crate::control::cp_vbus_headroom_bounds();
    let warn_mv = ctl_v.engine.eff.warn;
    ctl_v.engine.session.svooc_tr_verify = Some(SvoocTrVerify::new(BusMa(9000), 10_000));
    ctl_v.engine.active_mut().unwrap().target = BusMa(7000);
    let _ = ctl_v.engine.step_tick(&mk_sv(60_000, 9200, 7000, warn_mv));
    assert!(ctl_v.engine.session.svooc_tr_verify.is_none());
    assert!(!ctl_v.engine.session.is_tr_latched(FastProto::Svooc), "vbat>=eff.warn must cancel instead of latching");

    ctl_v.engine.session.svooc_tr_verify = Some(SvoocTrVerify::new(BusMa(9000), 10_000));
    ctl_v.engine.active_mut().unwrap().target = BusMa(7000);
    ctl_v.engine.active_mut().unwrap().pid.ir_drop_hold = true;
    let _ = ctl_v.engine.step_tick(&mk_sv(61_000, 9200, 7000, 4400));
    assert!(ctl_v.engine.session.svooc_tr_verify.is_none());
    assert!(!ctl_v.engine.session.is_tr_latched(FastProto::Svooc), "ir_drop_hold must cancel instead of latching");

    ctl_v.engine.active_mut().unwrap().pid.ir_drop_hold = false;
    ctl_v.engine.session.svooc_tr_verify = Some(SvoocTrVerify::new(BusMa(9000), 10_000));
    ctl_v.engine.active_mut().unwrap().target = BusMa(7000);
    let _ = ctl_v.engine.step_tick(&mk_sv(62_000, vbus_warn, 7000, 4400));
    assert!(ctl_v.engine.session.svooc_tr_verify.is_none());
    assert!(!ctl_v.engine.session.is_tr_latched(FastProto::Svooc), "vbus_hold_raise must cancel instead of latching");

    // 6. PROTO_SWITCH (14 -> 15 -> 14 after >40s) clears stale svooc_tr_verify so no false latch fires
    ctl_v.engine.session.svooc_tr_verify = Some(SvoocTrVerify::new(BusMa(9000), 62_000));
    let mut ufcs_obs = mk_sv(63_000, 9200, 7000, 4400);
    ufcs_obs.batt.as_mut().unwrap().charge_type = 15;
    let _ = ctl_v.engine.step_tick(&ufcs_obs);
    assert!(
        ctl_v.engine.session.svooc_tr_verify.is_none(),
        "PROTO_SWITCH 14->15 must clear stale svooc_tr_verify"
    );
    let _ = ctl_v.engine.step_tick(&mk_sv(120_000, 9200, 7000, 4400));
    assert!(
        !ctl_v.engine.session.is_tr_latched(FastProto::Svooc),
        "returning to SVOOC >40s after PROTO_SWITCH must not falsely latch no_recovery_40s"
    );

    let _ = set_disable_node(&env, "VOOC_DISABLE", 0);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_pps_stop_brake_series_scaling_and_vbus_floor_guard() {
    use crate::control::{
        PpsVbusFloorGuard, PPS_FLOOR_RELIEF_OFFSET_CELL_MA, PPS_KERNEL_DEADBAND_CELL_MA,
        PPS_STOP_BRAKE_CELL_MA, PPS_VBUS_FLOOR_DROP_RESET_MV, PPS_VBUS_FLOOR_HOLD_MS,
        PPS_VBUS_FLOOR_MARGIN_MV,
    };

    let cfg = Config::default();
    let eff_pps = compute_eff_thresholds(&cfg, 8); // setpoint=4550, stop=4530, warn=4495

    // 1. compute_pps_envelope fast-brake scales with CellSeries (cell-side -250mA):
    //    2S 1:1 -> ibus - 250, 1S 2:1 CP -> ibus - 125 (avoids 1S cell -500mA fast-cut trip).
    let mut g = GaugeTracker::default();
    g.update_sample(CellMv(4530), CellMa(2000), CellSeries::S2, true, 1000);
    g.update_sample(CellMv(4542), CellMa(2000), CellSeries::S2, true, 2000); // dv=+12, 4542+12>=4550
    let env_2s = compute_pps_env_new(PpsEnvInput {
        eff: &eff_pps,
        gauge: &g,
        proto: FastProto::Pps,
        series: CellSeries::S2,
        vbat: CellMv(4542),
        ibat_ibus: BusMa(2000),
        soc: 85,
        discharging: false,
        v_high_ok: true,
        ctx: PpsEnvContext::default(),
    });
    assert_eq!(env_2s, Some(BusMa(2000 - PPS_STOP_BRAKE_CELL_MA)));

    let env_1s = compute_pps_env_new(PpsEnvInput {
        eff: &eff_pps,
        gauge: &g,
        proto: FastProto::Pps,
        series: CellSeries::S1,
        vbat: CellMv(4542),
        ibat_ibus: BusMa(2000),
        soc: 85,
        discharging: false,
        v_high_ok: true,
        ctx: PpsEnvContext::default(),
    });
    assert_eq!(env_1s, Some(BusMa(2000 - PPS_STOP_BRAKE_CELL_MA / 2)));

    // 2. PpsVbusFloorGuard 2S & 1S direct unit verification
    let mut g_steady = GaugeTracker::default();
    g_steady.update_sample(CellMv(4447), CellMa(1190), CellSeries::S2, true, 10_000);
    g_steady.update_sample(CellMv(4448), CellMa(1200), CellSeries::S2, true, 11_000); // seen_fresh=true, dv=+1, !stale

    let pjd_cfg = Config {
        setpoint: 4470,
        pps_setpoint: 4460,
        stop_zone: 4440,
        warn_zone: 4410,
        volt_max: 4475,
        hard_red: 4480,
        failsafe: 4490,
        ..Config::default()
    };
    let eff_pjd = compute_eff_thresholds(&pjd_cfg, 8);
    assert_eq!(eff_pjd.setpoint, 4460);

    #[allow(clippy::too_many_arguments)]
    fn mk_reg<'a>(
        cfg: &'a Config,
        eff: &'a EffThresholds,
        gauge: &'a GaugeTracker,
        series: CellSeries,
        vbat: i64,
        vbus: i64,
        ibat_ibus: i64,
        target: i64,
        cv_only: bool,
        thermal: i64,
        ks: Option<BusMa>,
    ) -> RegInput<'a> {
        RegInput {
            cfg,
            eff,
            gauge,
            proto: FastProto::Pps,
            series,
            vbat: CellMv(vbat),
            vbus_mv: vbus,
            ibat_ibus: BusMa(ibat_ibus),
            soc: 93,
            discharging: false,
            v_high_ok: true,
            cv_only,
            cap: BusMa(5000),
            tfg_protect: None,
            thermal_ceil: BusMa(thermal),
            bright_cap: None,
            pps_env: Some(BusMa(ibat_ibus + 100)),
            kernel_safety: ks,
            dt_ms: 500,
            target: BusMa(target),
            last_written: BusMa(target),
            cool_mode: false,
        }
    }

    // 2a. 2S: armed at tick 0, accumulates 2000ms (4 x 500ms), aligns to ibat_ibus - 100
    let mut guard = PpsVbusFloorGuard::default();
    let inp_2s = mk_reg(&pjd_cfg, &eff_pjd, &g_steady, CellSeries::S2, 4448, 8896, 1200, 890, true, 5000, None);
    assert_eq!(guard.evaluate(&inp_2s, 500, false, None), None); // arm (elapsed=0)
    assert!(guard.armed);
    assert_eq!(guard.evaluate(&inp_2s, 500, false, None), None); // 500ms
    assert_eq!(guard.evaluate(&inp_2s, 500, false, None), None); // 1000ms
    assert_eq!(guard.evaluate(&inp_2s, 500, false, None), None); // 1500ms
    let r2s = guard.evaluate(&inp_2s, 500, false, None); // 2000ms -> fire!
    assert_eq!(r2s, Some(BusMa(1200 - PPS_FLOOR_RELIEF_OFFSET_CELL_MA)));
    assert!(!guard.armed, "guard must clear after issuing relief");

    // 2b. 1S 2:1 CP: bus deadband is 100mA (>100mA triggers), relief offset is 50mA
    let inp_1s_in_db = mk_reg(
        &pjd_cfg,
        &eff_pjd,
        &g_steady,
        CellSeries::S1,
        4448,
        8896,
        1000,
        1000 - PPS_KERNEL_DEADBAND_CELL_MA / 2, // diff == 100mA (inside deadband, must NOT arm)
        true,
        5000,
        None,
    );
    assert_eq!(guard.evaluate(&inp_1s_in_db, 500, false, None), None);
    assert!(!guard.armed, "1S diff == 100mA bus (200mA cell) is inside deadband");

    let inp_1s_stuck = mk_reg(&pjd_cfg, &eff_pjd, &g_steady, CellSeries::S1, 4448, 8896, 1000, 870, true, 5000, None);
    assert_eq!(guard.evaluate(&inp_1s_stuck, 500, false, None), None); // arm
    assert_eq!(
        guard.evaluate(&inp_1s_stuck, PPS_VBUS_FLOOR_HOLD_MS as i64, false, None),
        Some(BusMa(1000 - PPS_FLOOR_RELIEF_OFFSET_CELL_MA / 2))
    );

    // 2c. VBUS actively dropping >= 30mV resets elapsed timer & re-anchors (not stuck!)
    let inp_hi = mk_reg(&pjd_cfg, &eff_pjd, &g_steady, CellSeries::S2, 4448, 8950, 1200, 890, true, 5000, None);
    assert_eq!(guard.evaluate(&inp_hi, 500, false, None), None); // arm @ 8950
    assert_eq!(guard.evaluate(&inp_hi, 1500, false, None), None); // 1500ms
    let inp_dropped = mk_reg(
        &pjd_cfg,
        &eff_pjd,
        &g_steady,
        CellSeries::S2,
        4448,
        8950 - PPS_VBUS_FLOOR_DROP_RESET_MV,
        1200,
        890,
        true,
        5000,
        None,
    );
    assert_eq!(guard.evaluate(&inp_dropped, 600, false, None), None); // reset!
    assert_eq!(guard.elapsed_ms, 0, "actual VBUS drop >= 30mV must reset floor-stall timer");
    assert_eq!(guard.anchor_vbus_mv, 8920);

    // 2d. Strict gate invariants: !cv_only, vbat > setpoint-5, vbus > 2*vbat+60, rising_to_sp, SoftRatchet
    guard.clear();
    let inp_no_cv = mk_reg(&pjd_cfg, &eff_pjd, &g_steady, CellSeries::S2, 4448, 8896, 1200, 890, false, 5000, None);
    assert_eq!(guard.evaluate(&inp_no_cv, 2500, false, None), None);
    assert!(!guard.armed, "must not arm outside CV_ONLY");

    let inp_near_sp = mk_reg(&pjd_cfg, &eff_pjd, &g_steady, CellSeries::S2, 4456, 8912, 1200, 890, true, 5000, None);
    assert_eq!(guard.evaluate(&inp_near_sp, 2500, false, None), None);
    assert!(!guard.armed, "must not arm inside CV_DEADBAND_MV (4456 > 4455)");

    let inp_vbus_headroom = mk_reg(
        &pjd_cfg,
        &eff_pjd,
        &g_steady,
        CellSeries::S2,
        4448,
        4448 * 2 + PPS_VBUS_FLOOR_MARGIN_MV + 1,
        1200,
        890,
        true,
        5000,
        None,
    );
    assert_eq!(guard.evaluate(&inp_vbus_headroom, 2500, false, None), None);
    assert!(!guard.armed, "must not arm when VBUS has >60mV headroom above 2*vbat");

    let mut g_rise = GaugeTracker::default();
    g_rise.update_sample(CellMv(4440), CellMa(1200), CellSeries::S2, true, 10_000);
    g_rise.update_sample(CellMv(4452), CellMa(1200), CellSeries::S2, true, 11_000); // dv=+12, 4452+12>=4460
    let inp_rise = mk_reg(&pjd_cfg, &eff_pjd, &g_rise, CellSeries::S2, 4452, 8904, 1200, 890, true, 5000, None);
    assert_eq!(guard.evaluate(&inp_rise, 2500, false, None), None);
    assert!(!guard.armed, "must not arm on rising edge toward setpoint");

    // SoftRatchet cap <= target blocks relief
    guard.clear();
    assert_eq!(guard.evaluate(&inp_2s, 500, false, Some(BusMa(890))), None);
    assert_eq!(
        guard.evaluate(&inp_2s, 2500, false, Some(BusMa(890))),
        None,
        "SoftRatchet cap <= target must suppress floor relief"
    );

    // 3. Stage B safety/thermal ceiling strictly dominates PidState::step() floor relief
    let mut pid = PidState::default();
    let inp_th = mk_reg(&pjd_cfg, &eff_pjd, &g_steady, CellSeries::S2, 4448, 8896, 1200, 890, true, 890, None);
    let _ = pid.step(&inp_th); // arm
    let out_th = pid.step(&RegInput { dt_ms: 2500, ..inp_th });
    assert_eq!(out_th.target_current, BusMa(890), "thermal ceiling must still cap relief");
    assert!(!out_th.pps_floor_relief, "suppressed relief must not report pps_floor_relief");
    assert!(!out_th.should_write, "unchanged thermal-capped target must not rewrite");

    let inp_ks = mk_reg(&pjd_cfg, &eff_pjd, &g_steady, CellSeries::S2, 4448, 8896, 1200, 890, true, 5000, Some(BusMa(800)));
    let _ = pid.step(&inp_ks);
    let out_ks = pid.step(&RegInput { dt_ms: 2500, ..inp_ks });
    assert_eq!(out_ks.target_current, BusMa(800), "KernelSafety must strictly win over relief");
    assert!(!out_ks.pps_floor_relief);
}

#[test]
fn test_pjd110_pps_cv_only_vbus_floor_deadlock_relief_end_to_end() {
    use crate::control::{ControlEngine, StartupObs, TickEvent};

    // Reproduces the exact real-device PJD110 (4470mV / pps_sp=4460 / stop=4440) tail sequence
    // from cvchg-diag-PJD110-20261224-063543/csv/cvchg-run-1798065065.csv rows [812..948]:
    // 1) Enters CV_ONLY at vbat=4460mV;
    // 2) Brief load dip -> rebound triggers PPS_ENV fast-brake (1240 -> 899 -> 890mA);
    // 3) VBUS is pinned at 8894..8898mV (vbus_min = 2*vbat) with ibat=1181..1214mA (>890+200mA);
    // 4) After 2.0s stuck at floor, ControlEngine emits PPS_FLOOR_RELIEF aligning target to
    //    ibat - 100 = 1114mA (inside kernel ±200mA deadband, preventing 5x request vbus too low).
    let prof = lookup_profile("PJD110").expect("PJD110 profile");
    let policy = DevicePolicy::from_profile(prof, "6.1-android14-11-4k");
    let mut cfg = Config::default_for(&policy);
    cfg.pps_cap_max = 6000;
    let caps = PlatformCaps {
        has_ufcs_curr: true,
        has_pps_curr: true,
        has_vooc_curr: true,
        has_ap_voocphy: false,
        ap_voocphy_known_adsp: true,
        has_ufcs_disable: true,
        has_vooc_disable: true,
        has_pps_disable: true,
        has_fv_max: true,
        has_cool_down: true,
        has_gauge_update: true,
        has_chg_disable: true,
        has_plc_force_buck: true,
        has_shell_back_tz: true,
        has_wired_icl: true,
        has_wired_fcc: true,
    };
    let (mut engine, _) = ControlEngine::new(cfg, policy, caps, true);
    let _ = engine.init_session(&StartupObs {
        now_ms: 500,
        dry_run: false,
        cvchg_loaded: true,
        init_temp: Some(353),
        ht_hold_exists: false,
        plc_on: false,
        plc_status: "0".to_string(),
        warm_stat: None,
        svooc_stat: None,
    });

    let mk_obs = |now_ms: u64, soc: i64, vbat: i64, ibat: i64, vbus: i64| TickObs {
        now_ms,
        usb_online: Some(true),
        batt: Some(BatteryLog {
            batt_temp: 353,
            shell_temp: 353,
            vbat_mv: vbat,
            ibat_ma: ibat,
            discharging: false,
            ui_soc: soc,
            wired_online: 1,
            charge_type: 8,
            wired_vbus_mv: vbus,
            led_on: false,
            batt_rm: 3940,
            batt_fcc: 4420,
            batt_soh: 90,
            ..BatteryLog::default()
        }),
        adapter_power: 55_000,
        cpa_power: 55_000,
        cvchg_loaded: true,
        ..TickObs::default()
    };

    // Engage at SOC 92, then touch vbat=4460 to enter CV_ONLY
    let _ = engine.step_tick(&mk_obs(1_000, 92, 4445, 1320, 8910));
    let _ = engine.step_tick(&mk_obs(2_000, 92, 4450, 1327, 8915));
    let _ = engine.step_tick(&mk_obs(3_000, 92, 4460, 1327, 8925));
    assert!(
        engine.active().is_some_and(|a| a.cv_stage.is_cv_only()),
        "must enter CV_ONLY at vbat=4460"
    );

    // Load dip to 4423 / 920mA followed by rebound to 4447 / 1181mA -> PPS_ENV fast-brake cuts target
    let _ = engine.step_tick(&mk_obs(4_000, 92, 4423, 920, 8884));
    let _ = engine.step_tick(&mk_obs(5_000, 93, 4447, 1181, 8894));
    let cut_tgt = engine.active().unwrap().target.0;
    assert!(
        cut_tgt <= 950,
        "rebound fast-brake should cut target into <=950mA (creating >200mA floor stall), got {}",
        cut_tgt
    );

    // Hold 200ms ticks stuck at vbus=8894..8898mV (2*vbat=8894..8898mV) with ibat=1181..1214mA
    let mut saw_relief_log = false;
    let mut relief_at_ms = 0u64;
    for step in 1..=15u64 {
        let t = 5_000 + step * 200;
        let (vbat, ibat, vbus) = if step < 6 {
            (4447, 1181, 8894)
        } else if step < 11 {
            (4448, 1179, 8898)
        } else {
            (4449, 1214, 8896)
        };
        let out = engine.step_tick(&mk_obs(t, 93, vbat, ibat, vbus));
        for ev in &out.events {
            if let TickEvent::Log(msg) = ev {
                if msg.contains("PPS_FLOOR_RELIEF") {
                    saw_relief_log = true;
                    relief_at_ms = t;
                }
            }
        }
        if saw_relief_log {
            break;
        }
    }

    assert!(saw_relief_log, "engine must emit PPS_FLOOR_RELIEF after >=2s stuck at 2*vbat floor");
    assert!(
        (7_000..=7_600).contains(&relief_at_ms),
        "relief should fire right after 2.0s hold (expected 7000..7600ms, got {}ms)",
        relief_at_ms
    );
    let new_tgt = engine.active().unwrap().target.0;
    assert_eq!(
        new_tgt, 1114,
        "relief target must align inside kernel deadband at ibat(1214) - 100 = 1114mA"
    );
    assert!(
        1214 - new_tgt <= 200 && new_tgt < 1214,
        "new_tgt={} must clear >200mA kernel request-vbus-too-low without rising above ibat=1214",
        new_tgt
    );
}

// ============================================================================
// V3.0 梦华独占测试：PKR110 DTBO 5A 动态上限 / CAP_MAX 迁移 / 梦华键 / KMI 识别
// ============================================================================

#[test]
fn test_pkr110_dtbo_5a_dynamic_pps_cap_and_ufcs_13700() {
    let (base, env) = make_temp_env("pkr110_dtbo");
    fs::write(env.device_model_cache_file(), "hw1:PKR110\n").unwrap();

    // 非 5A（无 .dtbo_caps 缓存）→ PPS 默认 3000；UFCS 保持 13700，不被压回 9100
    let pol = DevicePolicy::resolve(&env, 0);
    assert_eq!(pol.model, "PKR110");
    assert_eq!(pol.ufcs_cap_max, BusMa(13700));
    assert_eq!(pol.pps_cap_max, BusMa(3000));
    let cfg = Config::default_for(&pol);
    assert_eq!(cfg.ufcs_cap_max, 13700);
    assert_eq!(cfg.pps_cap_max, 3000);

    // 5A DTBO 缓存 → PPS 默认 5000，硬上限仍 6000
    fs::write(
        env.log_dir.join(".dtbo_caps"),
        "DTBO_PPS_5A=1\nDTBO_PPS_MA=5000\n",
    )
    .unwrap();
    let pol5 = DevicePolicy::resolve(&env, 0);
    assert_eq!(pol5.pps_cap_max, BusMa(5000));
    let cfg5 = Config::default_for(&pol5);
    assert_eq!(cfg5.pps_cap_max, 5000);
    let mut ok = cfg5.clone();
    ok.pps_cap_max = 6000;
    assert!(ok.validate_for(&pol5).is_ok());
    ok.pps_cap_max = 6001;
    assert_eq!(ok.validate_for(&pol5).unwrap_err().code, "invalid_value");

    // 明确非 5A → 回落 3000
    fs::write(env.log_dir.join(".dtbo_caps"), "DTBO_PPS_5A=0\n").unwrap();
    assert_eq!(DevicePolicy::resolve(&env, 0).pps_cap_max, BusMa(3000));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_pkr110_cap_max_legacy_alias_and_migration() {
    let (base, env) = make_temp_env("pkr110_capmax");
    fs::write(env.device_model_cache_file(), "hw1:PKR110\n").unwrap();
    let (_, pol) = load_config_and_policy(&env);
    assert_eq!(pol.ufcs_cap_max, BusMa(13700));

    // 旧键 CAP_MAX 读入 → UFCS_CAP_MAX
    assert_eq!(
        Config::parse_str_for("CAP_MAX=12000\n", &pol).ufcs_cap_max,
        12000
    );
    // 两键并存时 UFCS_CAP_MAX 优先（与顺序无关）
    assert_eq!(
        Config::parse_str_for("UFCS_CAP_MAX=13000\nCAP_MAX=5000\n", &pol).ufcs_cap_max,
        13000
    );
    assert_eq!(
        Config::parse_str_for("CAP_MAX=5000\nUFCS_CAP_MAX=13000\n", &pol).ufcs_cap_max,
        13000
    );

    // 写回迁移：CAP_MAX= 原位改写为 UFCS_CAP_MAX=，不留重复旧键
    fs::write(&env.conf_path, "CAP_MAX=12000\nPPS_CAP_MAX=5000\n").unwrap();
    assert!(conf_update_keys(&env, &["UFCS_CAP_MAX=12500".into()], false));
    let txt = fs::read_to_string(&env.conf_path).unwrap();
    assert!(txt.contains("UFCS_CAP_MAX=12500\n"), "{}", txt);
    assert!(!txt.lines().any(|l| l.trim() == "CAP_MAX=12000"), "{}", txt);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_dream_exclusive_keys_defaults_parse_and_bounds() {
    let d = Config::default();
    assert_eq!(d.pps_5a_enable, 1);
    assert_eq!(d.pps_55w_ko_enable, 1);
    assert_eq!(d.bright_screen_cap_enable, 1);
    assert_eq!(d.bright_screen_cap_max, 8000);
    assert_eq!(d.screen_off_cap_max, 13700);
    assert_eq!(d.shutdown_enable, 0);
    assert_eq!(d.shutdown_term_enable, 0);
    assert_eq!(d.gauge_shutdown_voltage, 2800);
    assert_eq!(d.gauge_term_voltage, 2800);
    assert_eq!(d.low_batt_hold_enable, 0);
    assert_eq!(d.low_batt_hold_mode, "native");
    assert_eq!(d.touch_enable, 0);
    assert_eq!(d.touch_rate, 360);
    assert_eq!(d.touch_auto_switch, 0);
    assert_eq!(d.touch_rate_global, 0);
    assert_eq!(d.media_volume_steps, 30);
    assert_eq!(d.zram_enable, 0);
    assert_eq!(d.zram_algo, "zstd");
    assert_eq!(d.zram_size_mb, 16384);

    let (base, env) = make_temp_env("dream_keys");
    let pol = DevicePolicy::resolve(&env, 0);
    let _ = fs::remove_dir_all(&base);

    let txt = "PPS_5A_ENABLE=0\nBRIGHT_SCREEN_CAP_ENABLE=1\nBRIGHT_SCREEN_CAP_MAX=6000\n\
               SCREEN_OFF_CAP_MAX=12000\nSHUTDOWN_ENABLE=0\nSHUTDOWN_TERM_ENABLE=1\n\
               GAUGE_SHUTDOWN_VOLTAGE=2900\nGAUGE_TERM_VOLTAGE=3000\nLOW_BATT_HOLD_ENABLE=1\n\
               LOW_BATT_HOLD_MODE=dumpsys\nTOUCH_ENABLE=0\nTOUCH_RATE=240\nTOUCH_AUTO_SWITCH=1\n\
               TOUCH_RATE_GLOBAL=480\nMEDIA_VOLUME_STEPS=50\nZRAM_ENABLE=1\nZRAM_ALGO=lz4\n\
               ZRAM_SIZE_MB=12288\n";
    let cfg = Config::parse_str_for(txt, &pol);
    assert_eq!(cfg.pps_5a_enable, 0);
    assert_eq!(cfg.bright_screen_cap_enable, 1);
    assert_eq!(cfg.bright_screen_cap_max, 6000);
    assert_eq!(cfg.screen_off_cap_max, 12000);
    assert_eq!(cfg.shutdown_enable, 0);
    assert_eq!(cfg.shutdown_term_enable, 1);
    assert_eq!(cfg.gauge_shutdown_voltage, 2900);
    assert_eq!(cfg.gauge_term_voltage, 3000);
    assert_eq!(cfg.low_batt_hold_enable, 1);
    assert_eq!(cfg.low_batt_hold_mode, "dumpsys");
    assert_eq!(cfg.touch_enable, 0);
    assert_eq!(cfg.touch_rate, 240);
    assert_eq!(cfg.touch_auto_switch, 1);
    assert_eq!(cfg.touch_rate_global, 480);
    assert_eq!(cfg.media_volume_steps, 50);
    assert_eq!(cfg.zram_enable, 1);
    assert_eq!(cfg.zram_algo, "lz4");
    assert_eq!(cfg.zram_size_mb, 12288);
    assert!(cfg.validate_for(&pol).is_ok());

    // 越界/非法值在 sanitize 时回落现网 lib 默认值
    let bad = Config::parse_str_for(
        "BRIGHT_SCREEN_CAP_MAX=100\nTOUCH_RATE=59\nTOUCH_RATE_GLOBAL=1001\n\
         MEDIA_VOLUME_STEPS=4\nZRAM_ALGO=bad algo\nLOW_BATT_HOLD_MODE=foo\nZRAM_SIZE_MB=1\n",
        &pol,
    );
    assert_eq!(bad.bright_screen_cap_max, 8000);
    assert_eq!(bad.touch_rate, 360);
    assert_eq!(bad.touch_rate_global, 0);
    assert_eq!(bad.media_volume_steps, 30);
    assert_eq!(bad.zram_algo, "zstd");
    assert_eq!(bad.low_batt_hold_mode, "native");
    assert_eq!(bad.zram_size_mb, 16384);
}

#[test]
fn test_detect_kmi_status_matrix() {
    let u = "6.6.118-android15-8-g9bc34d5b0c79-abogki537459655-4k";
    let p = "Linux version 6.6.118-android15-8-g9bc34d5b0c79-abogki537459655-4k (kleaf@build-host) #1 SMP PREEMPT Wed Jul 22 09:32:35 UTC 2026";
    assert_eq!(detect_kmi_status(u, p), "ok");
    // uname 缺标准 KMI 而 /proc/version 有 → 疑似 SuSFS/uname 伪装
    assert_eq!(detect_kmi_status("6.6.118-4k", p), "uname_spoof_suspect");
    // 两者均非标准 → 内核本身非标准 KMI
    assert_eq!(
        detect_kmi_status(
            "6.6.118-4k",
            "Linux version 6.6.118-4k (kleaf@build-host) #1 SMP PREEMPT"
        ),
        "nonstandard_kmi"
    );
    // 两者都是标准 KMI 但不一致 → uname 被改写
    assert_eq!(
        detect_kmi_status(u, "Linux version 6.12.1-android16-6-gabc-4k (kleaf@build-host) #1"),
        "uname_spoof_suspect"
    );
    assert_eq!(detect_kmi_status("", ""), "unknown");
}

// ============================================================================
// V3.0 阶段 C1 梦华独占测试：亮屏软上限 / PPS 5A / UI-1 / 解容双电压 / KMI 门禁
// ============================================================================

#[test]
fn test_c1_bright_cap_arbiter_and_safety_priority() {
    let cand = StageACandidate {
        kind: CandidateKind::PidStep,
        target: BusMa(5000),
        adjust: 0,
        wants_write: true,
        force_write: false,
    };
    let mk_votes = |bright: Option<i64>, thermal: Option<i64>, ks: Option<i64>| StageBVotes {
        cap: Some(BusMa(5000)),
        tfg_protect: None,
        thermal: thermal.map(BusMa),
        bright_cap: bright.map(BusMa),
        pps_env: None,
        kernel_safety: ks.map(BusMa),
    };
    let d = TwoStageArbiter::arbitrate(cand, mk_votes(Some(3000), Some(4500), None), BusMa(5000));
    assert_eq!(
        (d.target, d.win_voter),
        (BusMa(3000), VoteSource::BrightCap)
    );
    // FAILSAFE/内核安全票优先级高于亮屏软上限
    let d_ks =
        TwoStageArbiter::arbitrate(cand, mk_votes(Some(3000), Some(4500), Some(2500)), BusMa(5000));
    assert_eq!(
        (d_ks.target, d_ks.win_voter),
        (BusMa(2500), VoteSource::KernelSafety)
    );
    // 高温温控优先级高于亮屏软上限
    let d_th =
        TwoStageArbiter::arbitrate(cand, mk_votes(Some(3000), Some(2000), None), BusMa(5000));
    assert_eq!(
        (d_th.target, d_th.win_voter),
        (BusMa(2000), VoteSource::Thermal)
    );

    let (base, env) = make_temp_env("c1_bright");
    let mut ctl = Controller::new(env.clone());
    ctl.engine.cfg.bright_screen_cap_enable = 1;
    ctl.engine.cfg.bright_screen_cap_max = 3000;
    ctl.engine.cfg.screen_off_cap_max = 13700;
    assert_eq!(ctl.engine.bright_cap_for_screen(true), Some(BusMa(3000)));
    assert_eq!(ctl.engine.bright_cap_for_screen(false), None);
    ctl.engine.cfg.screen_off_cap_max = 4000;
    assert_eq!(ctl.engine.bright_cap_for_screen(false), Some(BusMa(4000)));
    ctl.engine.cfg.bright_screen_cap_enable = 0;
    assert_eq!(ctl.engine.bright_cap_for_screen(true), None);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_c1_pps_5a_hard_cap_3000_vs_5000() {
    for (enable, expect_max) in [(0u8, 3000i64), (1u8, 5000i64)] {
        let (base, env) = make_temp_env(&format!("c1_pps5a_{}", enable));
        let mut ctl = Controller::new(env.clone());
        ctl.engine.cfg.pps_cap_max = 5000;
        ctl.engine.cfg.pps_5a_enable = enable;
        let _ = ctl.engine.step_tick(&TickObs {
            now_ms: 1000,
            adapter_power: 55_000,
            cpa_power: 55_000,
            batt: Some(BatteryLog {
                charge_type: 8,
                wired_online: 1,
                vbat_mv: 4100,
                ibat_ma: 3000,
                wired_vbus_mv: 9000,
                ui_soc: 50,
                batt_temp: 350,
                ..Default::default()
            }),
            ..TickObs::default()
        });
        assert_eq!(
            ctl.engine.effective_cap_ma(),
            expect_max,
            "pps_5a_enable={}",
            enable
        );
        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn test_c1_ui1_limit_attribution_codes() {
    let (base, env) = make_temp_env("c1_ui1");
    let mut ctl = Controller::new(env.clone());
    // 未插电
    assert_eq!(ctl.engine.limit_attribution().code, "unplugged");
    ctl.engine.batt.wired_online = 1;
    ctl.engine.batt.charge_type = 14;
    assert_eq!(ctl.engine.limit_attribution().code, "stock_auto");
    // 高温 hold
    ctl.engine.phase = ChargePhase::Hold(crate::control::engine::HoldState::HighTemp);
    assert_eq!(ctl.engine.limit_attribution().code, "high_temp");
    // 恢复 idle：PPS 3A DTBO / 关闭 5A 开关
    ctl.engine.phase = ChargePhase::Idle;
    ctl.engine.batt.charge_type = 8;
    ctl.engine.batt.ui_soc = 0;
    ctl.engine.dtbo_pps_5a = false;
    ctl.engine.cfg.pps_5a_enable = 1;
    assert_eq!(ctl.engine.limit_attribution().code, "dtbo_3a");
    ctl.engine.cfg.pps_5a_enable = 0;
    assert_eq!(ctl.engine.limit_attribution().code, "cfg_pps_3a");
    // 亮屏快充归因
    ctl.engine.batt.charge_type = 15;
    ctl.engine.cfg.pps_5a_enable = 1;
    ctl.engine.cfg.bright_screen_cap_enable = 1;
    ctl.engine.cfg.bright_screen_cap_max = 3000;
    ctl.engine.bright_fcc_active = true;
    ctl.engine.screen_on = true;
    let lim = ctl.engine.limit_attribution();
    assert_eq!((lim.code, lim.level), ("bright_fcc", "ok"));
    assert_eq!(lim.val_ma, 3000);
    assert!(lim.text.contains("3000"), "{}", lim.text);
    // 适配器协商能力
    ctl.engine.cfg.bright_screen_cap_enable = 0;
    ctl.engine.bright_fcc_active = false;
    ctl.engine.last_adapter_power = 30_000;
    let lim_adp = ctl.engine.limit_attribution();
    assert_eq!(lim_adp.code, "adapter_cap");
    assert!(lim_adp.text.contains("30W"), "{}", lim_adp.text);
    ctl.engine.last_adapter_power = 0;
    assert_eq!(ctl.engine.limit_attribution().code, "stock_auto");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_c1_shutdown_dual_voltage_bounds_and_legacy_migration() {
    const NODES: [&str; 4] = [
        "GAUGE_SHUTDOWN_VOLTAGE",
        "GAUGE_TERM_VOLTAGE",
        "TARGET_SHUTDOWN_VOLTAGE",
        "TARGET_TERM_VOLTAGE",
    ];
    let (base, env) = make_temp_env("c1_shutdown");
    for node in NODES {
        let d = env.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
    }
    // SHUTDOWN_ENABLE=1, TERM 关闭：SHUTDOWN 节点强制，TERM 节点释放
    assert!(sync_shutdown_voltage(&env, 1, 2800, 2900, 0));
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("GAUGE_SHUTDOWN_VOLTAGE/force_val"))
            .unwrap()
            .trim(),
        "2800"
    );
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("TARGET_SHUTDOWN_VOLTAGE/force_active"))
            .unwrap()
            .trim(),
        "1"
    );
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("GAUGE_TERM_VOLTAGE/force_active"))
            .unwrap()
            .trim(),
        "0"
    );
    // TERM 打开
    assert!(sync_shutdown_voltage(&env, 1, 2800, 2900, 1));
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("GAUGE_TERM_VOLTAGE/force_val"))
            .unwrap()
            .trim(),
        "2900"
    );
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("TARGET_TERM_VOLTAGE/force_active"))
            .unwrap()
            .trim(),
        "1"
    );
    // 越界回落 2800
    assert!(sync_shutdown_voltage(&env, 1, 1000, 9999, 1));
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("GAUGE_SHUTDOWN_VOLTAGE/force_val"))
            .unwrap()
            .trim(),
        "2800"
    );
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("GAUGE_TERM_VOLTAGE/force_val"))
            .unwrap()
            .trim(),
        "2800"
    );
    // 关闭 → 全部释放
    assert!(sync_shutdown_voltage(&env, 0, 2800, 2800, 1));
    for node in NODES {
        assert_eq!(
            fs::read_to_string(env.vot_dir.join(node).join("force_active"))
                .unwrap()
                .trim(),
            "0"
        );
    }
    // 旧键 SHUTDOWN_VOLTAGE 迁移
    let (base2, env2) = make_temp_env("c1_shutdown_cfg");
    fs::write(env2.device_model_cache_file(), "hw1:PKR110\n").unwrap();
    let (_, pol) = load_config_and_policy(&env2);
    let cfg = Config::parse_str_for("SHUTDOWN_VOLTAGE=2900\n", &pol);
    assert_eq!(
        (cfg.gauge_shutdown_voltage, cfg.gauge_term_voltage),
        (2900, 2900)
    );
    let cfg2 = Config::parse_str_for(
        "SHUTDOWN_VOLTAGE=2900\nGAUGE_SHUTDOWN_VOLTAGE=2700\n",
        &pol,
    );
    assert_eq!(
        (cfg2.gauge_shutdown_voltage, cfg2.gauge_term_voltage),
        (2700, 2900)
    );
    let _ = fs::remove_dir_all(&base);
    let _ = fs::remove_dir_all(&base2);
}

#[test]
fn test_c1_kmi_gate_and_hook_fail_reason() {
    assert_eq!(kmi_gate_decision("ok", false), None);
    assert_eq!(
        kmi_gate_decision("uname_spoof_suspect", false),
        Some("susfs_uname_spoof")
    );
    assert_eq!(
        kmi_gate_decision("nonstandard_kmi", false),
        Some("nonstandard_kmi")
    );
    assert_eq!(kmi_gate_decision("unknown", false), Some("nonstandard_kmi"));
    assert_eq!(
        kmi_gate_decision("ok", true),
        Some("insmod_pending_guard")
    );
    assert_eq!(
        classify_insmod_failure("avc: denied { module_request }"),
        "selinux_denied"
    );
    assert_eq!(
        classify_insmod_failure("insmod: Invalid module format"),
        "vermagic_crc_mismatch"
    );
    assert_eq!(
        classify_insmod_failure("no symbol version for module_layout"),
        "vermagic_crc_mismatch"
    );
    assert_eq!(
        classify_insmod_failure("some unknown failure"),
        "kprobe_register_failed"
    );
    // 端到端：SuSFS 伪装 uname → 拒绝盲插
    let proc_std = "Linux version 6.6.118-android15-8-g9bc34d5b0c79-abogki537459655-4k (kleaf@build-host) #1";
    let st = detect_kmi_status("6.6.118-4k", proc_std);
    assert_eq!(st, "uname_spoof_suspect");
    assert_eq!(kmi_gate_decision(st, false), Some("susfs_uname_spoof"));
    // 标准 KMI 放行
    let st_ok = detect_kmi_status(
        "6.6.118-android15-8-g9bc34d5b0c79-abogki537459655-4k",
        proc_std,
    );
    assert_eq!(st_ok, "ok");
    assert_eq!(kmi_gate_decision(st_ok, false), None);
}

// ============================================================================
// V3.0 阶段 C2 测试：status 契约 / 20402 预设 / 25 子命令 / diag_bundle / 探针 / 解容下限
// ============================================================================

#[test]
fn test_c2_status_contract_160_keys_and_no_duplicates() {
    let (base, env) = make_temp_env("c2_status");
    let (rc, out) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    assert!(out.starts_with("RESULT=ok\n"), "{}", out);
    let mut seen = std::collections::HashSet::new();
    let mut dup = Vec::new();
    let mut kv: std::collections::HashMap<&str, &str> = std::collections::HashMap::new();
    for line in out.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if !seen.insert(k.to_string()) {
                dup.push(k.to_string());
            }
            kv.insert(k, v);
        }
    }
    assert!(dup.is_empty(), "duplicate status keys: {:?}", dup);
    let required = [
        "MOD_VERSION", "MOD_DISABLED", "SVC_PID", "ZW_PID", "CW_PID", "CTL_PHASE", "HT_HOLD",
        "PLC_BYPASS", "PLC_STATUS", "HOOK_LOADED", "KO_FALLBACK", "EFF_THERMAL_TARGET",
        "EFF_SETPOINT", "EFF_PPS_SETPOINT", "EFF_FV_TARGET", "EFF_SHUTDOWN_VOLTAGE",
        "EFF_GAUGE_TERM_VOLTAGE", "EFF_SHUTDOWN_ENABLE", "FULL_HOOK", "LADDER_HOOK", "WARM_HOOK",
        "PUC_STAT", "FULL_STAT", "WARM_STAT", "PUC_PATCHED", "PUC_SKIPPED", "VBAT_MV", "IBAT_MA",
        "PACK_MW", "UI_SOC", "BATT_SOC", "BATT_TEMP", "SHELL_TEMP", "WIRED_ONLINE", "CHARGE_TYPE",
        "VBUS_MV", "BATT_RM", "BATT_FCC", "BATT_SOH", "HEALTH_CYCLE", "HEALTH_SOH", "HEALTH_RM",
        "HEALTH_FCC", "HEALTH_VDIFF", "HEALTH_MANU", "HEALTH_NOTIFY", "HEALTH_TTF", "ADAPTER_POWER",
        "DYN_CAP", "DYN_CEILING", "PPS_5A_ENABLE", "PPS_CAP_EFF", "THERMAL_PRED", "UFCS_DIS_ACTIVE",
        "UFCS_DIS_VAL", "VOOC_DIS_ACTIVE", "VOOC_DIS_VAL", "PPS_DIS_ACTIVE", "PPS_DIS_VAL",
        "LAST_TARGET_MA", "TIMER_COUNT", "DROP_COUNT", "RUN_MODE", "RUN_MODE_REASON",
        "WATCHDOG_ACTIVE", "PROT_FAILSAFE_COUNT", "PROT_DROP_COUNT", "PROT_LAST_EVENT", "LIMIT_CODE",
        "LIMIT_LEVEL", "LIMIT_TEXT", "LIMIT_VOTER", "LIMIT_VAL_MA", "DTBO_PPS_5A", "DTBO_PPS_MA",
        "DTBO_UFCS_7A", "DTBO_OC_HZ", "DTBO_TOOL_INSTALLED", "OTA_ALERT", "OTA_PREV_BUILD",
        "OTA_CUR_BUILD", "OTA_PREV_KERNEL", "OTA_CUR_KERNEL", "OTA_KO_STATUS", "OTA_DTBO_REVERTED",
        "OTA_SUPER_PS_WARN", "CFG_THERMAL_TARGET", "CFG_DERATE_FLOOR_MA", "CFG_ENGAGE_MAX_TEMP",
        "CFG_ENGAGE_RESUME_TEMP", "CFG_UFCS_ENABLE", "CFG_VOOC_ENABLE", "CFG_PPS_ENABLE",
        "CFG_PPS_5A_ENABLE", "CFG_FULL_HOOK_ENABLE", "CFG_LADDER_HOOK_ENABLE", "CFG_CAP_MAX",
        "CFG_PPS_55W_KO_ENABLE", "PPS_55W_KO_BACKEND", "POLICY_PPS_55W_UNLOCKABLE",
        "POLICY_PPS_IBAT_TARGET_MA", "PPS_UNLOCK_55W", "PPS_UNLOCK_STAT", "PPS_55W_KO_ACTIVE",
        "SVOOC_CANARY",
        "CFG_PPS_CAP_MAX", "CFG_RAMP_COARSE_MA", "CFG_RAMP_COARSE_BELOW_PCT", "CFG_SOC_CV_ONLY",
        "CFG_VBAT_CV_ONLY", "CFG_SETPOINT", "CFG_PPS_SETPOINT", "CFG_VOLT_MAX", "CFG_WARN_ZONE",
        "CFG_STOP_ZONE", "CFG_HARD_RED", "CFG_FAILSAFE", "CFG_FAILSAFE_HOLD_TICKS",
        "CFG_FAILSAFE_RECOVER_MV", "CFG_FV_TARGET", "CFG_MAX_REENGAGE", "CFG_KP", "CFG_KI",
        "CFG_KD", "CFG_TERM_CURR", "CFG_TERM_SOC", "CFG_TERM_COUNT", "CFG_GAUGE_RATE",
        "CFG_VOTABLE_DIV", "CFG_FULL_HOOK_MAX_TEMP", "CFG_LADDER_MV_MARGIN", "CFG_SHUTDOWN_ENABLE",
        "CFG_SHUTDOWN_TERM_ENABLE", "CFG_SHUTDOWN_VOLTAGE", "CFG_GAUGE_SHUTDOWN_VOLTAGE",
        "CFG_GAUGE_TERM_VOLTAGE", "CFG_LOW_BATT_HOLD_ENABLE", "CFG_LOW_BATT_HOLD_MODE",
        "SUPER_PS_NATIVE_APPLIED", "SUPER_PS_BACKUP_EXISTS", "LOW_BATT_PID", "CFG_TOUCH_ENABLE",
        "CFG_TOUCH_RATE", "CFG_TOUCH_AUTO_SWITCH", "CFG_TOUCH_RATE_GLOBAL",
        "CFG_BRIGHT_SCREEN_CAP_ENABLE", "CFG_BRIGHT_SCREEN_CAP_MAX", "CFG_SCREEN_OFF_CAP_MAX",
        "TOUCH_AVAILABLE", "TOUCH_ENABLED", "TOUCH_RATE", "TOUCH_APPLIED", "TOUCH_LOOP_PID",
        "TOUCH_NOTE", "TOUCH_OVERLAY_STATE", "CFG_MEDIA_VOLUME_STEPS", "MEDIA_VOLUME_ACTIVE", "MEDIA_VOLUME_RAW",
        "MEDIA_VOLUME_PROP_MANAGED", "CFG_ZRAM_ENABLE", "CFG_ZRAM_ALGO", "CFG_ZRAM_SIZE_MB",
        "ZRAM_SUPPORTED", "ZRAM_ACTIVE", "ZRAM_SIZE_ACTIVE_MB", "ZRAM_ALGO_ACTIVE",
        "ZRAM_AVAILABLE_ALGOS", "ZRAM_MANAGED", "CSV_SESSIONS",
        "CFG_DISPLAY_OC_RESTORE_ENABLE", "CFG_DISPLAY_OC_TARGET_HZ", "CFG_DISPLAY_OC_STEP_HZ",
        "CFG_DISPLAY_OC_TRIGGER", "CFG_DISPLAY_OC_DELAY_MS", "CFG_DISPLAY_OC_STEP_GAP_MS",
        "DISPLAY_MAX_HZ", "DISPLAY_ACTIVE_HZ", "DISPLAY_SUPPORTED_HZ", "DISPLAY_OC_RUNNING",
        "DISPLAY_OC_PID", "DISPLAY_OC_LAST_RESULT", "DISPLAY_OC_LAST_TS", "DISPLAY_OC_KICK_COUNT",
        "ZRAM_LZ4KDS_DETECTED", "ZRAM_LZ4KDS_CONFLICT",
        // V3.4.0（任务书 7.1）：状态契约元数据 + 三态摘要（16 键）
        "STATUS_SCHEMA_VER", "MODULE_ID", "DEVICE_TIER", "SAMPLE_EPOCH_MS", "SAMPLE_FRESH",
        "REQ_CHARGE_ENABLE", "REQ_MEDIA_VOL_STEPS", "REQ_SHUTDOWN_MV",
        "REQ_ZRAM_ENABLE", "REQ_ZRAM_SIZE_MB", "REQ_ZRAM_ALGO",
        "APP_CHARGE_ENABLE", "OBS_CHARGE_CONTROLLING", "OBS_MEDIA_VOL_STEPS",
        "OBS_SHUTDOWN_MV", "OBS_ZRAM_ACTIVE", "OBS_ZRAM_ALGO",
    ];
    let missing: Vec<&&str> = required.iter().filter(|k| !kv.contains_key(*k)).collect();
    assert!(missing.is_empty(), "missing status keys: {:?}", missing);
    assert_eq!(kv.get("CFG_CAP_MAX"), kv.get("CFG_UFCS_CAP_MAX"));
    for k in [
        "TFG_TEMP",
        "TFG_STAT",
        "SVOOC_STAT",
        "KMI_STATUS",
        "HOOK_FAIL_REASON",
        "BYPASS_FORCE_BUCK",
    ] {
        assert!(kv.contains_key(k), "missing new key {}", k);
    }
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_c2_quicktile_preset_roundtrip_cfg_cap_max_alias() {
    let (base, env) = make_temp_env("c2_preset");
    let preset = [
        ("THERMAL_TARGET", "450"),
        ("DERATE_FLOOR_MA", "910"),
        ("CAP_MAX", "13700"),
        ("PPS_CAP_MAX", "5000"),
        ("RAMP_COARSE_MA", "500"),
        ("RAMP_COARSE_BELOW_PCT", "85"),
        ("BRIGHT_SCREEN_CAP_ENABLE", "0"),
        ("BRIGHT_SCREEN_CAP_MAX", "8000"),
        ("SCREEN_OFF_CAP_MAX", "13700"),
    ];
    let mut cmd = vec!["set_conf".to_string()];
    for (k, v) in preset {
        cmd.push(format!("{}={}", k, v));
    }
    let (rc, out) = dispatch_webui(&env, &cmd);
    assert_eq!(rc, 0, "set_conf failed: {}", out);
    assert!(out.contains("RESULT=ok"), "{}", out);
    let (_, st) = dispatch_webui(&env, &["status".into()]);
    for (k, v) in preset {
        assert!(
            st.contains(&format!("CFG_{}={}\n", k, v)),
            "missing CFG_{}={} in status",
            k,
            v
        );
    }
    assert!(st.contains("CFG_CAP_MAX=13700\n"));
    assert!(st.contains("CFG_UFCS_CAP_MAX=13700\n"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_c2_all_25_subcommands_routing_and_unknown() {
    let (base, env) = make_temp_env("c2_routes");
    let cases: [&[&str]; 26] = [
        &["status"],
        &["nodes"],
        &["diag"],
        &["set_conf", "THERMAL_TARGET=450"],
        &["reset_conf"],
        &["super_ps_backup"],
        &["super_ps_restore"],
        &["stop_and_clear"],
        &["clear_forces"],
        &["restart_service"],
        &["set_hook", "full", "0"],
        &["touch_rules", "list"],
        &["touch_apps"],
        &["touch_names", "list"],
        &["logs", "50"],
        &["csv_read", "x.csv"],
        &["csv_sessions", "5"],
        &["csv_delete", "x.csv"],
        &["export", "log"],
        &["snapshot"],
        &["probe"],
        &["first_run_done"],
        &["install_apk"],
        &["ota_ack"],
        &["diag_bundle"],
        &["ui_prefs", "get"],
    ];
    assert_eq!(cases.len(), 26);
    for c in &cases {
        let args: Vec<String> = c.iter().map(|s| s.to_string()).collect();
        let (_, out) = dispatch_webui(&env, &args);
        assert!(
            !out.contains("CODE=unknown_cmd") && !out.contains("ERR=unknown_cmd"),
            "subcommand {} not routed: {}",
            c[0],
            out
        );
    }
    let (rc, out) = dispatch_webui(&env, &["definitely_not_a_cmd".into()]);
    assert_eq!(rc, 1);
    assert!(out.contains("CODE=unknown_cmd"));
    assert!(out.contains("ERR=unknown_cmd"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_c2_diag_bundle_dual_exit_and_redaction() {
    let (base, env) = make_temp_env("c2_diag");
    fs::write(env.log_file(), "androidboot.serialno=SECRET123\n").unwrap();
    let (rc1, out1) = dispatch_webui(&env, &["diag_bundle".into(), "dmesg=0".into()]);
    assert_eq!(rc1, 0, "diag_bundle failed: {}", out1);
    for key in ["RESULT=ok", "CODE=ok", "PATH=", "SIZE=", "BYTES=", "FILES=", "CSV_COUNT=", "DMESG_LINES="] {
        assert!(out1.contains(key), "diag_bundle missing {}: {}", key, out1);
    }
    let p1 = out1
        .lines()
        .find_map(|l| l.strip_prefix("PATH="))
        .expect("PATH missing");
    assert!(p1.ends_with(".tar.gz"));
    assert!(fs::metadata(p1).map(|m| m.len() > 100).unwrap_or(false));
    let (rc2, out2) = dispatch_webui(&env, &["export".into(), "bundle".into(), "dmesg=0".into()]);
    assert_eq!(rc2, 0, "export bundle failed: {}", out2);
    for key in ["RESULT=ok", "PATH=", "SIZE=", "BYTES="] {
        assert!(out2.contains(key), "export bundle missing {}: {}", key, out2);
    }
    assert!(out2
        .lines()
        .find_map(|l| l.strip_prefix("PATH="))
        .unwrap_or("")
        .ends_with(".tar.gz"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_c2_probe_snapshot_ota_ack_first_run_touch_rules() {
    let (base, env) = make_temp_env("c2_misc");
    let (_, p0) = dispatch_webui(&env, &["probe".into()]);
    assert!(p0.contains("RESULT=ok"));
    assert!(p0.contains("PROBE_FIRST_RUN_DONE=0"), "{}", p0);
    assert!(p0.contains("PROBE_MODEL="));
    for k in [
        "PROBE_MODEL",
        "PROBE_DEVICE",
        "PROBE_ANDROID",
        "PROBE_BUILD",
        "PROBE_KERNEL",
        "PROBE_KMI",
        "PROBE_ROOT",
        "PROBE_KO_KMI_OK",
        "PROBE_KO_LOADED",
        "PROBE_HOOK_OK",
        "PROBE_PUC_STAT",
        "PROBE_DTBO_5A",
        "PROBE_CURL",
        "PROBE_BUSYBOX",
        "PROBE_SOH",
        "PROBE_RAM_MB",
        "PROBE_ZRAM_ALGOS",
        "PROBE_ZRAM_DEFAULT_ALGO",
        "PROBE_ZRAM_DEFAULT_MB",
        "PROBE_APK_INSTALLED",
        "PROBE_APK_VERSION",
        "PROBE_APK_NAME",
        "PROBE_BUNDLED_APK",
        "PROBE_BUNDLED_VER",
        "PROBE_FIRST_RUN_DONE",
    ] {
        assert!(
            p0.contains(&format!("{}=", k)),
            "probe missing key {}: {}",
            k,
            p0
        );
    }
    let (rc, _) = dispatch_webui(&env, &["first_run_done".into()]);
    assert_eq!(rc, 0);
    let (_, p1) = dispatch_webui(&env, &["probe".into()]);
    assert!(p1.contains("PROBE_FIRST_RUN_DONE=1"), "{}", p1);

    let (_, r) = dispatch_webui(&env, &["touch_rules".into(), "add".into(), "com.example.game".into(), "240".into()]);
    assert!(r.contains("RESULT=ok"), "{}", r);
    let (_, l) = dispatch_webui(&env, &["touch_rules".into(), "list".into()]);
    assert!(l.contains("RULE_1_PKG=com.example.game"), "{}", l);
    assert!(l.contains("RULE_1_RATE=240"), "{}", l);
    let (_, d) = dispatch_webui(&env, &["touch_rules".into(), "del".into(), "com.example.game".into()]);
    assert!(d.contains("RESULT=ok"));
    let (_, l2) = dispatch_webui(&env, &["touch_rules".into(), "list".into()]);
    assert!(l2.contains("RULE_COUNT=0"), "{}", l2);

    let (rc, ota) = dispatch_webui(&env, &["ota_ack".into()]);
    assert_eq!(rc, 0, "{}", ota);
    assert!(ota.contains("RESULT=ok"));
    assert!(ota.contains("OTA_BASELINE_BUILD="));

    let (rc, snap) = dispatch_webui(&env, &["snapshot".into()]);
    assert_eq!(rc, 0, "snapshot failed: {}", snap);
    let p = snap
        .lines()
        .find_map(|l| l.strip_prefix("PATH="))
        .expect("snapshot PATH missing");
    assert!(p.ends_with(".tar.gz"));
    assert!(fs::metadata(p).map(|m| m.len() > 50).unwrap_or(false));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_c2_gauge_shutdown_lower_bound_2600() {
    let (base, env) = make_temp_env("c2_gauge");
    fs::write(env.device_model_cache_file(), "hw1:PKR110\n").unwrap();
    let (_, pol) = load_config_and_policy(&env);
    let cfg_lo = Config::parse_str_for("GAUGE_SHUTDOWN_VOLTAGE=2599\nGAUGE_TERM_VOLTAGE=2599\n", &pol);
    assert_eq!(cfg_lo.gauge_shutdown_voltage, 2800);
    assert_eq!(cfg_lo.gauge_term_voltage, 2800);
    let cfg_ok = Config::parse_str_for("GAUGE_SHUTDOWN_VOLTAGE=2600\nGAUGE_TERM_VOLTAGE=2600\n", &pol);
    assert_eq!(cfg_ok.gauge_shutdown_voltage, 2600);
    assert_eq!(cfg_ok.gauge_term_voltage, 2600);
    let mut bad = cfg_ok.clone();
    bad.gauge_shutdown_voltage = 2599;
    assert_eq!(
        bad.validate_for(&pol).unwrap_err().detail,
        "GAUGE_SHUTDOWN_VOLTAGE"
    );
    // service 侧同步收紧：2599 回落 2800，2600 通过
    for node in [
        "GAUGE_SHUTDOWN_VOLTAGE",
        "GAUGE_TERM_VOLTAGE",
        "TARGET_SHUTDOWN_VOLTAGE",
        "TARGET_TERM_VOLTAGE",
    ] {
        let d = env.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
    }
    assert!(sync_shutdown_voltage(&env, 1, 2599, 2599, 1));
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("GAUGE_SHUTDOWN_VOLTAGE/force_val"))
            .unwrap()
            .trim(),
        "2800"
    );
    assert!(sync_shutdown_voltage(&env, 1, 2600, 2600, 1));
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("GAUGE_SHUTDOWN_VOLTAGE/force_val"))
            .unwrap()
            .trim(),
        "2600"
    );
    let _ = fs::remove_dir_all(&base);
}

// ============================================================================
// V3.0 阶段 D1 测试：touch / zram / volume / low_batt / watchdog / 生命周期
// ============================================================================

#[test]
fn test_d1_touch_conf_rules_state_and_overlay_skip() {
    let (base, env) = make_temp_env("d1_touch");
    fs::write(
        &env.conf_path,
        "TOUCH_ENABLE=1\nTOUCH_RATE=360\nTOUCH_AUTO_SWITCH=1\nTOUCH_RATE_GLOBAL=240\n",
    )
    .unwrap();
    let cfg = crate::touch::read_touch_conf(&env);
    assert_eq!(
        (cfg.enable, cfg.rate, cfg.auto_switch, cfg.rate_global),
        (1, 360, 1, 240)
    );
    fs::write(
        env.mod_dir.join("touch_rules.conf"),
        "com.example.game=480\ncom.foo.apk=600\n",
    )
    .unwrap();
    assert_eq!(
        crate::touch::rule_rate_for(&env, "com.example.game"),
        Some(480)
    );
    assert_eq!(crate::touch::rule_rate_for(&env, "com.foo"), Some(600));
    assert_eq!(crate::touch::rule_rate_for(&env, "com.unknown"), None);
    assert!(crate::touch::write_state(&env, 1, 1, 480, 1, "applied"));
    let st = crate::touch::read_state(&env);
    assert_eq!(st.get("rate").map(|s| s.as_str()), Some("480"));
    assert_eq!(st.get("applied").map(|s| s.as_str()), Some("1"));
    assert_eq!(st.get("note").map(|s| s.as_str()), Some("applied"));
    let (rate_off, _) = crate::touch::eff_touch_rate(&env, &cfg, false);
    assert_eq!(rate_off, 240);
    fs::write(&env.conf_path, "TOUCH_ENABLE=0\nTOUCH_RATE=360\n").unwrap();
    let mut env2 = env.clone();
    env2.dry_run = true;
    let _ = crate::touch::apply_post_fs_data_mount(&env2);
    let mount_log = fs::read_to_string(env.log_dir.join("touch-mount.log")).unwrap_or_default();
    assert!(
        mount_log.contains("TOUCH_ENABLE=0, skip XML overlay"),
        "{}",
        mount_log
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_d1_zram_algo_fallback_mb_and_marker() {
    let (base, env) = make_temp_env("d1_zram");
    let root = base.join("zram0");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("disksize"), "0\n").unwrap();
    fs::write(root.join("comp_algorithm"), "lzo lz4 zstd [lz4]\n").unwrap();
    fs::write(root.join("reset"), "0\n").unwrap();
    let avail = crate::zram::available_algos(&root);
    assert_eq!(
        crate::zram::resolve_algo("bogus", &avail),
        Some("zstd".to_string())
    );
    assert_eq!(
        crate::zram::resolve_algo("lzo", &avail),
        Some("lzo".to_string())
    );
    assert_eq!(crate::zram::disksize_value(16384), "16384M");
    assert_eq!(crate::zram::active_algo(&root), "lz4");
    let mut env2 = env.clone();
    env2.dry_run = true;
    let cfg = Config {
        zram_enable: 1,
        zram_algo: "zstd".to_string(),
        zram_size_mb: 16384,
        ..Config::default()
    };
    let dev = std::path::Path::new("/dev/block/zram0");
    assert_eq!(crate::zram::apply(&env2, &cfg, &root, dev), 0);
    assert_eq!(
        fs::read_to_string(root.join("comp_algorithm"))
            .unwrap()
            .trim(),
        "zstd"
    );
    assert_eq!(
        fs::read_to_string(root.join("disksize")).unwrap().trim(),
        "16384M"
    );
    assert!(crate::zram::managed_marker(&env2).exists());
    assert_eq!(crate::zram::reset(&env2, &root, dev), 0);
    assert!(!crate::zram::managed_marker(&env2).exists());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_d1_volume_system_prop_write_and_zero_cleanup() {
    let (base, env) = make_temp_env("d1_volume");
    assert!(crate::volume::sync_media_volume_prop(&env, 30));
    let prop = crate::volume::system_prop_path(&env);
    let txt = fs::read_to_string(&prop).unwrap();
    assert!(txt.contains("ro.config.media_vol_steps=29"), "{}", txt);
    assert!(crate::volume::sync_media_volume_prop(&env, 0));
    assert!(!prop.exists());
    assert!(!crate::volume::sync_media_volume_prop(&env, 3));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_d1_low_batt_state_machine_and_ota_super_ps_warn() {
    let disabled = crate::low_batt::decide(0, "native", Some(50), false, true, true);
    assert!(disabled.reset_fake && disabled.restore_native && !disabled.apply_native);
    assert_eq!(disabled.sleep_secs, 30);
    let native = crate::low_batt::decide(1, "native", Some(50), false, false, false);
    assert!(native.apply_native && !native.restore_native);
    assert_eq!(native.sleep_secs, 60);
    let fake2 = crate::low_batt::decide(1, "dumpsys", Some(2), false, false, false);
    assert!(fake2.fake2 && !fake2.reset_fake);
    assert_eq!(fake2.sleep_secs, 3);
    let charging = crate::low_batt::decide(1, "dumpsys", Some(2), true, false, false);
    assert!(!charging.fake2);
    let reset = crate::low_batt::decide(1, "dumpsys", Some(50), false, true, false);
    assert!(reset.reset_fake && !reset.fake2);
    assert_eq!(reset.sleep_secs, 120);
    let no_soc = crate::low_batt::decide(1, "dumpsys", None, false, false, false);
    assert_eq!(no_soc.sleep_secs, 30);

    let (base, env) = make_temp_env("d1_superps");
    fs::create_dir_all(&env.log_dir).unwrap();
    fs::write(crate::low_batt::backup_file(&env), "orig").unwrap();
    fs::write(crate::low_batt::version_file(&env), "OLD_BUILD\n").unwrap();
    assert!(crate::low_batt::backup_old(&env, "NEW_BUILD", 1, "native"));
    assert!(!crate::low_batt::backup_old(&env, "OLD_BUILD", 1, "native"));
    assert!(!crate::low_batt::backup_old(&env, "NEW_BUILD", 0, "native"));
    assert!(!crate::low_batt::backup_old(
        &env, "NEW_BUILD", 1, "dumpsys"
    ));

    fs::write(
        &env.conf_path,
        "LOW_BATT_HOLD_ENABLE=1\nLOW_BATT_HOLD_MODE=native\n",
    )
    .unwrap();
    fs::write(
        env.log_dir.join(".ota_baseline"),
        "BUILD_ID=OLD_BUILD\nKERNEL=k1\nKMI=6.6-android15-8-4k\nDTBO_PPS_5A=unknown\nDTBO_UFCS_7A=unknown\nDTBO_OC_HZ=unknown\n",
    )
    .unwrap();
    let caps = crate::dtbo::DtboCaps::default();
    let alert = crate::dtbo::check_ota_boot(
        &env,
        "ok",
        "NEW_BUILD",
        "k2",
        "6.6-android15-8-4k",
        &caps,
    )
    .expect("OTA alert expected");
    assert!(alert.super_ps_warn);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_d1_watchdog_three_strikes_window_and_cooldown() {
    assert_eq!(
        crate::service::watchdog_next(0, 0, 100, 1),
        (1, 100, false)
    );
    assert_eq!(
        crate::service::watchdog_next(1, 100, 200, 1),
        (2, 200, false)
    );
    assert_eq!(
        crate::service::watchdog_next(2, 200, 300, 1),
        (3, 300, true)
    );
    assert_eq!(
        crate::service::watchdog_next(2, 100, 800, 1),
        (1, 800, false)
    );
    assert_eq!(
        crate::service::watchdog_next(2, 100, 300, 42),
        (0, 100, false)
    );
    assert_eq!(
        crate::service::watchdog_next(2, 100, 300, 0),
        (0, 100, false)
    );
    assert_eq!(
        crate::service::watchdog_next(2, 100, 0, 1),
        (0, 100, false)
    );
}

#[test]
fn test_d1_post_fs_data_and_uninstall_orchestration() {
    let (base, env) = make_temp_env("d1_lifecycle");
    fs::create_dir_all(&env.log_dir).unwrap();
    fs::write(&env.conf_path, "TOUCH_ENABLE=0\n").unwrap();
    for f in [
        ".state",
        ".thermal",
        ".touch_state",
        ".touch_fg",
        ".touch_fg.ts",
        ".low_batt.pid",
        ".watchdog",
    ] {
        fs::write(env.log_dir.join(f), "x\n").unwrap();
    }
    fs::write(env.log_dir.join(".ko_insmod_pending"), "guard\n").unwrap();
    let mut env2 = env.clone();
    env2.dry_run = true;
    assert_eq!(crate::service::run_post_fs_data(env2.clone()), 0);
    for f in [
        ".state",
        ".thermal",
        ".touch_state",
        ".touch_fg",
        ".touch_fg.ts",
        ".low_batt.pid",
        ".watchdog",
    ] {
        assert!(
            !env.log_dir.join(f).exists(),
            "post-fs-data must remove {}",
            f
        );
    }
    assert!(
        env.log_dir.join(".ko_insmod_pending").exists(),
        "post-fs-data must keep ko guard"
    );
    let mount_log = fs::read_to_string(env.log_dir.join("touch-mount.log")).unwrap_or_default();
    assert!(
        mount_log.contains("TOUCH_ENABLE=0, skip XML overlay"),
        "{}",
        mount_log
    );

    fs::write(&env.proc_modules, "").unwrap();
    fs::write(env.log_dir.join(".touch_state"), "x\n").unwrap();
    fs::write(env.log_dir.join(".low_batt.pid"), "0\n").unwrap();
    assert_eq!(crate::service::run_uninstall(env2), 0);
    assert!(!env.log_dir.join(".touch_state").exists());
    assert!(!env.log_dir.join(".low_batt.pid").exists());
    assert!(!env.log_dir.join(".ko_insmod_pending").exists());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_f1_touch_overlay_fail_closed_on_chcon_and_verify() {
    use std::cell::RefCell;
    let (base, env) = make_temp_env("f1_touch_overlay");
    // XML overlay 为 PKR110 专属（24811 面板）；本测试验证 PKR110 上的三门禁
    fs::write(env.device_model_cache_file(), "hw1:PKR110\n").unwrap();
    let src = env.mod_dir.join("touch/odm/firmware/tp/24811");
    let dst = base.join("odm_tp_24811");
    fs::create_dir_all(&src).unwrap();
    fs::create_dir_all(&dst).unwrap();
    for n in ["sys_edge_touch_config.xml", "sys_touch_scene_config.xml"] {
        fs::write(src.join(n), "<x/>").unwrap();
        fs::write(dst.join(n), "<stock/>").unwrap();
    }
    fs::write(&env.conf_path, "TOUCH_ENABLE=1\n").unwrap();

    // 1) chcon 退出码失败 -> 绝不 mount（fail-closed），并记录原因
    let calls: RefCell<Vec<String>> = RefCell::new(Vec::new());
    let run = |bin: &str, args: &[&str]| -> (bool, String) {
        calls.borrow_mut().push(format!("{} {}", bin, args.join(" ")));
        match bin {
            "chcon" => (false, String::new()),
            "ls" => (true, "u:object_r:vendor_configs_file:s0".to_string()),
            _ => (true, String::new()),
        }
    };
    crate::touch::apply_post_fs_data_mount_with(&env, &src, &dst, &run);
    assert!(
        !calls.borrow().iter().any(|c| c.starts_with("mount ")),
        "chcon failure must never mount: {:?}",
        calls.borrow()
    );
    assert!(
        !calls.borrow().iter().any(|c| c.contains("--reference")),
        "must not use toybox-unsupported --reference: {:?}",
        calls.borrow()
    );
    assert!(calls.borrow().iter().any(|c| c.starts_with("chmod 0644 ")));
    assert!(calls.borrow().iter().any(|c| c.starts_with("chown 0:0 ")));
    assert_eq!(crate::touch::read_overlay_state(&env), "chcon_failed");
    let log = fs::read_to_string(env.log_dir.join("touch-mount.log")).unwrap_or_default();
    assert!(log.contains("chcon failed"), "{}", log);

    // 2) chcon 成功但 ls -Z 回读不含 vendor_configs_file -> 绝不 mount（第二道门）
    let calls2: RefCell<Vec<String>> = RefCell::new(Vec::new());
    let run2 = |bin: &str, args: &[&str]| -> (bool, String) {
        calls2.borrow_mut().push(format!("{} {}", bin, args.join(" ")));
        match bin {
            "ls" => (true, "u:object_r:system_file:s0".to_string()),
            _ => (true, String::new()),
        }
    };
    crate::touch::apply_post_fs_data_mount_with(&env, &src, &dst, &run2);
    assert!(
        !calls2.borrow().iter().any(|c| c.starts_with("mount ")),
        "context verify failure must never mount: {:?}",
        calls2.borrow()
    );
    assert_eq!(crate::touch::read_overlay_state(&env), "chcon_failed");
    let log2 = fs::read_to_string(env.log_dir.join("touch-mount.log")).unwrap_or_default();
    assert!(log2.contains("context verify failed"), "{}", log2);

    // 3) 全绿 -> 才 mount，且状态 ok
    let calls3: RefCell<Vec<String>> = RefCell::new(Vec::new());
    let run3 = |bin: &str, args: &[&str]| -> (bool, String) {
        calls3.borrow_mut().push(format!("{} {}", bin, args.join(" ")));
        match bin {
            "ls" => (true, "u:object_r:vendor_configs_file:s0".to_string()),
            _ => (true, String::new()),
        }
    };
    crate::touch::apply_post_fs_data_mount_with(&env, &src, &dst, &run3);
    let mount_calls = calls3.borrow().iter().filter(|c| c.starts_with("mount --bind ")).count();
    assert_eq!(mount_calls, 2, "{:?}", calls3.borrow());
    assert!(calls3
        .borrow()
        .iter()
        .any(|c| c.starts_with("chcon u:object_r:vendor_configs_file:s0 ")));
    assert_eq!(crate::touch::read_overlay_state(&env), "ok");
    assert!(crate::touch::context_verified("u:object_r:vendor_configs_file:s0"));
    assert!(!crate::touch::context_verified("u:object_r:system_file:s0"));

    // 4) 非 PKR110 机型：即便各项门禁全绿也绝不挂载（skipped: non_pkr110）
    fs::write(env.device_model_cache_file(), "hw1:PJZ110\n").unwrap();
    let calls4: RefCell<Vec<String>> = RefCell::new(Vec::new());
    let run4 = |bin: &str, args: &[&str]| -> (bool, String) {
        calls4.borrow_mut().push(format!("{} {}", bin, args.join(" ")));
        (true, String::new())
    };
    assert_eq!(
        crate::touch::apply_post_fs_data_mount_with(&env, &src, &dst, &run4),
        0
    );
    assert!(calls4.borrow().is_empty(), "{:?}", calls4.borrow());
    assert_eq!(crate::touch::read_overlay_state(&env), "skipped");
    let raw_state = fs::read_to_string(env.log_dir.join(".touch_overlay")).unwrap_or_default();
    assert!(
        raw_state.contains("non_pkr110"),
        "expected non_pkr110 detail, got: {}",
        raw_state
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_f1_touch_state_writes_pid_and_overlay_state_roundtrip() {
    let (base, env) = make_temp_env("f1_touch_state");
    assert!(crate::touch::write_state(&env, 1, 1, 240, 1, "applied"));
    let raw = fs::read_to_string(env.log_dir.join(".touch_state")).unwrap_or_default();
    let pid_s = std::process::id().to_string();
    assert!(raw.contains(&format!("pid={}\n", pid_s)), "{}", raw);
    let st = crate::touch::read_state(&env);
    assert_eq!(st.get("pid").map(|s| s.as_str()), Some(pid_s.as_str()));

    assert_eq!(crate::touch::read_overlay_state(&env), "unknown");
    crate::touch::write_overlay_state(&env, "skipped", "dry_run");
    assert_eq!(crate::touch::read_overlay_state(&env), "skipped");
    let raw2 = fs::read_to_string(env.log_dir.join(".touch_overlay")).unwrap_or_default();
    assert!(raw2.contains("detail=dry_run"), "{}", raw2);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_f1_classify_menghua_core_subcommands_and_legacy() {
    let md = "/data/adb/modules/menghua_ace5pro/";
    let bin = "/data/adb/modules/menghua_ace5pro/bin/menghua_core";
    for (sub, role) in [
        ("service", "service"),
        ("run", "run"),
        ("wait", "wait"),
        ("touch", "touch"),
        ("low-batt", "low-batt"),
    ] {
        assert_eq!(
            classify_module_argv(md, &[bin.to_string(), sub.to_string()]),
            Some(role),
            "subcommand {}",
            sub
        );
    }
    assert_eq!(
        classify_module_argv(md, &[bin.to_string(), "webui".to_string(), "status".to_string()]),
        None
    );
    assert_eq!(
        classify_module_argv(md, &[bin.to_string(), "service-daemon".to_string()]),
        None
    );
    // legacy cvchg 二进制兼容保持不变
    assert_eq!(
        classify_module_argv(
            "/data/adb/modules/cvchg/",
            &["/data/adb/modules/cvchg/bin/cvchg".to_string(), "run".to_string()]
        ),
        Some("run")
    );
}

#[test]
fn test_f1_csv_name_dual_prefix_compat() {
    for n in [
        "cvchg-run-1700000000.csv",
        "cvchg-run-1700000000.csv.gz",
        "menghua_ace5pro-run-1700000000.csv",
        "menghua_ace5pro-run-1700000000.csv.gz",
    ] {
        assert!(validate_csv_name(n), "should accept {}", n);
    }
    for n in [
        "other-run-1700000000.csv",
        "../cvchg-run-1700000000.csv",
        "cvchg-run-abc.csv",
        "cvchg-run-.csv",
        "cvchg-run-1700000000.txt",
        "menghua_ace5pro-run-.csv.gz",
    ] {
        assert!(!validate_csv_name(n), "should reject {}", n);
    }
}

#[test]
fn test_f1_thermal_target_500_and_ramp_default_85() {
    let pol = DevicePolicy::op13_baseline();
    let cfg500 = Config::parse_str_for("THERMAL_TARGET=500\n", &pol);
    assert_eq!(cfg500.thermal_target, 500);
    assert!(cfg500.validate_for(&pol).is_ok());
    let cfg_hi = Config::parse_str_for("THERMAL_TARGET=600\n", &pol);
    assert_eq!(cfg_hi.thermal_target, 500);
    let cfg_lo = Config::parse_str_for("THERMAL_TARGET=200\n", &pol);
    assert_eq!(cfg_lo.thermal_target, 300);
    let cfg_def = Config::parse_str_for("", &pol);
    assert_eq!(cfg_def.ramp_coarse_below_pct, 85);
    let cfg_bad = Config::parse_str_for("RAMP_COARSE_BELOW_PCT=150\n", &pol);
    assert_eq!(cfg_bad.ramp_coarse_below_pct, 85);
}

#[test]
fn test_f2_redact_keeps_utf8_chinese() {
    let input = "# 梦华 Ace 5 Pro 工具箱\nMODEL=一加 Ace 5 Pro\n# 内核钩子已加载（KMI 匹配）\n";
    let out = crate::bundle::redact_text(input);
    assert!(out.contains("# 梦华 Ace 5 Pro 工具箱"), "{}", out);
    assert!(out.contains("MODEL=一加 Ace 5 Pro"), "{}", out);
    assert!(out.contains("# 内核钩子已加载（KMI 匹配）"), "{}", out);
    assert_eq!(out.len(), input.len(), "redaction must not expand UTF-8 bytes");
    assert!(!out.contains('\u{FFFD}'), "replacement char leaked: {}", out);
    assert!(!out.contains('Ã'), "latin-1 mojibake leaked: {}", out);
}

#[test]
fn test_f2_redact_digits_utf8_boundaries() {
    let out = crate::bundle::redact_text(
        "序列号=1234567890123456\n中文15位数字123456789012345结束\n手机号13800138000\n温度50℃\n",
    );
    assert!(!out.contains("1234567890123456"), "{}", out);
    assert!(!out.contains("123456789012345"), "{}", out);
    assert!(out.contains("序列号=[REDACTED]"), "{}", out);
    assert!(out.contains("中文15位数字"), "{}", out);
    assert!(out.contains("结束"), "{}", out);
    assert!(out.contains("手机号13800138000"), "11-digit phone must be kept: {}", out);
    assert!(out.contains("温度50℃"), "degree sign must be kept: {}", out);
}

#[test]
fn test_f2_redact_mac_after_chinese() {
    let out = crate::bundle::redact_text("地址：AA:BB:CC:DD:EE:FF 结束\n中文后接AA:BB:CC:DD:EE:FF\n");
    assert!(!out.contains("AA:BB:CC:DD:EE:FF"), "{}", out);
    assert!(out.contains("地址："), "{}", out);
    assert!(out.contains("结束"), "{}", out);
    assert!(out.contains("中文后接"), "{}", out);
    assert!(out.contains("[REDACTED]"), "{}", out);
}

#[test]
fn test_f2_redact_email_keeps_chinese() {
    let out = crate::bundle::redact_text("联系 user@example.com 或 微信测试\n");
    assert!(!out.contains("user@example.com"), "{}", out);
    assert!(out.contains("联系"), "{}", out);
    assert!(out.contains("微信测试"), "{}", out);
    assert!(out.contains("[REDACTED]"), "{}", out);
}

#[test]
fn test_f2_bundle_utf8_roundtrip_probe_and_manifest() {
    let (base, env) = make_temp_env("f2_bundle");
    fs::write(&env.conf_path, "# 梦华 Ace 5 Pro 配置\nTHERMAL_TARGET=500\n").unwrap();
    fs::write(env.log_file(), "[12:00:00] 内核钩子已加载（KMI 匹配）\n").unwrap();
    let (rc, out) = dispatch_webui(&env, &["diag_bundle".into(), "dmesg=0".into()]);
    assert_eq!(rc, 0, "diag_bundle failed: {}", out);
    let path = out
        .lines()
        .find_map(|l| l.strip_prefix("PATH="))
        .expect("PATH missing");
    let extract = |member: &str| -> String {
        let o = std::process::Command::new("tar")
            .args(["-xzOf", path, member])
            .output()
            .expect("tar must be available");
        assert!(o.status.success(), "tar -xzOf {} failed", member);
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    let conf = extract("./04_config/cvchg.conf");
    assert!(conf.contains("# 梦华 Ace 5 Pro 配置"), "config mojibake: {}", conf);
    assert!(conf.contains("THERMAL_TARGET=500"), "{}", conf);
    let log = extract("./05_logs/menghua_tempo.log");
    assert!(log.contains("内核钩子已加载（KMI 匹配）"), "log mojibake: {}", log);
    let probe = extract("./02_state/probe.txt");
    assert!(probe.contains("RESULT=ok"), "{}", probe);
    assert!(probe.contains("PROBE_MODEL="), "{}", probe);
    let listing = std::process::Command::new("tar")
        .args(["-tzf", path])
        .output()
        .expect("tar must be available");
    assert!(listing.status.success(), "tar -tzf failed");
    let names = String::from_utf8_lossy(&listing.stdout).into_owned();
    let actual = names.lines().map(str::trim_end).filter(|l| !l.is_empty() && !l.ends_with('/')).count();
    let manifest = extract("./manifest.txt");
    let declared: usize = manifest
        .lines()
        .find_map(|l| l.strip_prefix("files="))
        .and_then(|v| v.trim().parse().ok())
        .expect("manifest files= missing");
    assert_eq!(declared, actual, "manifest files= must equal archive file count: {}", manifest);
    let _ = fs::remove_dir_all(&base);
}

const F3_CMDLINE: &str = "console=ttyMSM0 msm_drm.dsi_display0=qcom,mdss_dsi_panel_TEST_dsc_cmd:PanelID-0x1: oplus_bsp_tp_custom.dsi_display0=mdss_dsi_panel_TEST_dsc_cmd:synaptics";

fn f3_write_be32(path: &std::path::Path, v: u32) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, v.to_be_bytes()).unwrap();
}

#[test]
fn test_f3_dtbo_detect_pps_5a_thresholds() {
    let (base, env) = make_temp_env("f3_pps");
    let pps = env.dt_root.join("soc/oplus,pps_charge/oplus,curr_max_ma");
    f3_write_be32(&pps, 5000);
    let caps = crate::dtbo::detect_dtbo_caps_with_cmdline(&env.dt_root, F3_CMDLINE);
    assert_eq!(caps.pps_5a, Some(true));
    assert_eq!(caps.pps_ma, 5000);

    f3_write_be32(&pps, 3000);
    let caps = crate::dtbo::detect_dtbo_caps_with_cmdline(&env.dt_root, F3_CMDLINE);
    assert_eq!(caps.pps_5a, Some(false));
    assert_eq!(caps.pps_ma, 3000);

    // root 级候选（legacy 第一候选）同样可命中
    fs::remove_dir_all(env.dt_root.join("soc/oplus,pps_charge")).unwrap();
    f3_write_be32(&env.dt_root.join("oplus,pps_charge/oplus,curr_max_ma"), 5000);
    let caps = crate::dtbo::detect_dtbo_caps_with_cmdline(&env.dt_root, F3_CMDLINE);
    assert_eq!(caps.pps_5a, Some(true));
    assert_eq!(caps.pps_ma, 5000);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_f3_dtbo_detect_ufcs_7a_thresholds() {
    let (base, env) = make_temp_env("f3_ufcs");
    let ufcs = env
        .dt_root
        .join("soc/oplus,ufcs_charge/oplus,ufcs_ibat_over_third");
    f3_write_be32(&ufcs, 7500);
    let caps = crate::dtbo::detect_dtbo_caps_with_cmdline(&env.dt_root, F3_CMDLINE);
    assert_eq!(caps.ufcs_7a, Some(true));

    f3_write_be32(&ufcs, 6500);
    let caps = crate::dtbo::detect_dtbo_caps_with_cmdline(&env.dt_root, F3_CMDLINE);
    assert_eq!(caps.ufcs_7a, Some(false));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_f3_dtbo_detect_oc_framerate() {
    let (base, env) = make_temp_env("f3_oc");
    let timings = env
        .dt_root
        .join("soc/qcom,mdss_mdp@ae00000/qcom,mdss_dsi_panel_TEST_dsc_cmd")
        .join("qcom,mdss-dsi-display-timings");
    for (timing, hz) in [
        ("timing@oplus_fhd_120", 120u32),
        ("timing@sdc_fhd_120", 120),
        ("timing@sdc_fhd_60", 60),
        ("timing@sdc_fhd_90", 90),
    ] {
        f3_write_be32(
            &timings
                .join(timing)
                .join("qcom,mdss-dsi-panel-framerate"),
            hz,
        );
    }
    let caps = crate::dtbo::detect_dtbo_caps_with_cmdline(&env.dt_root, F3_CMDLINE);
    assert_eq!(caps.oc_hz, Some(120));

    f3_write_be32(
        &timings
            .join("timing@oplus_fhd_144")
            .join("qcom,mdss-dsi-panel-framerate"),
        144,
    );
    let caps = crate::dtbo::detect_dtbo_caps_with_cmdline(&env.dt_root, F3_CMDLINE);
    assert_eq!(caps.oc_hz, Some(144));

    // cmdline 无激活面板 → unknown
    let caps = crate::dtbo::detect_dtbo_caps_with_cmdline(&env.dt_root, "console=ttyMSM0");
    assert_eq!(caps.oc_hz, None);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_f3_dtbo_detect_missing_nodes_unknown() {
    let (base, env) = make_temp_env("f3_unknown");
    let caps = crate::dtbo::detect_dtbo_caps_with_cmdline(&env.dt_root, F3_CMDLINE);
    assert_eq!(caps.pps_5a, None);
    assert_eq!(caps.pps_ma, 0);
    assert_eq!(caps.ufcs_7a, None);
    assert_eq!(caps.oc_hz, None);

    // fixup / symbol 镜像子树里的同名节点不得当作真实能力
    f3_write_be32(
        &env.dt_root
            .join("__local_fixups__/soc/oplus,pps_charge/oplus,curr_max_ma"),
        5000,
    );
    f3_write_be32(
        &env.dt_root
            .join("__symbols__/oplus,pps_charge/oplus,curr_max_ma"),
        5000,
    );
    let caps = crate::dtbo::detect_dtbo_caps_with_cmdline(&env.dt_root, F3_CMDLINE);
    assert_eq!(caps.pps_5a, None);
    assert_eq!(caps.pps_ma, 0);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_f3_dtbo_detect_write_read_roundtrip_and_ota_baseline_refresh() {
    let (base, env) = make_temp_env("f3_roundtrip");
    f3_write_be32(
        &env.dt_root
            .join("soc/oplus,pps_charge/oplus,curr_max_ma"),
        5000,
    );
    f3_write_be32(
        &env.dt_root
            .join("soc/oplus,ufcs_charge/oplus,ufcs_ibat_over_third"),
        7500,
    );
    f3_write_be32(
        &env.dt_root
            .join("soc/qcom,mdss_mdp@ae00000/qcom,mdss_dsi_panel_TEST_dsc_cmd")
            .join("qcom,mdss-dsi-display-timings/timing@oplus_fhd_120/qcom,mdss-dsi-panel-framerate"),
        120,
    );

    let caps = crate::dtbo::detect_dtbo_caps_with_cmdline(&env.dt_root, F3_CMDLINE);
    assert_eq!(caps.pps_5a, Some(true));
    assert_eq!(caps.pps_ma, 5000);
    assert_eq!(caps.ufcs_7a, Some(true));
    assert_eq!(caps.oc_hz, Some(120));
    assert!(crate::dtbo::write_dtbo_caps(&env, &caps));
    let loaded = crate::dtbo::read_dtbo_caps(&env);
    assert_eq!(loaded, caps);

    // 旧基线 0/0/120 → 同 build/kernel 下随 caps 1/1/120 静默刷新，不产生告警
    let old_base = crate::dtbo::OtaBaseline {
        build_id: "TEST_BUILD".to_string(),
        kernel: "TEST_KERNEL".to_string(),
        kmi: "6.6-android15-8-4k".to_string(),
        dtbo_pps_5a: "0".to_string(),
        dtbo_ufcs_7a: "0".to_string(),
        dtbo_oc_hz: "120".to_string(),
    };
    assert!(crate::dtbo::write_ota_baseline(&env, &old_base));
    let alert = crate::dtbo::check_ota_boot(
        &env,
        "ok",
        "TEST_BUILD",
        "TEST_KERNEL",
        "6.6-android15-8-4k",
        &loaded,
    );
    assert!(alert.is_none(), "same build/kernel must refresh silently");
    assert!(!env.log_dir.join(".ota_alert").exists());
    let refreshed = crate::dtbo::read_ota_baseline(&env).expect("baseline must exist");
    assert_eq!(refreshed.dtbo_pps_5a, "1");
    assert_eq!(refreshed.dtbo_ufcs_7a, "1");
    assert_eq!(refreshed.dtbo_oc_hz, "120");
    let _ = fs::remove_dir_all(&base);
}

// ============================================================================
// V3.0.1 阶段 1A 单测（T1–T17）
// ============================================================================

#[test]
fn test_v301_1a_t1_ufcs_cap_voters_single_read() {
    use crate::sys::{parse_ufcs_cap_voters, read_ufcs_cap_voters};
    let content = "UFCS_CURR: ADAPTER_IMAX_VOTER:\t\t\ten=1 v=9100\n\
                   UFCS_CURR: BASE_MAX_VOTER:\t\t\ten=1 v=4100\n\
                   UFCS_CURR: ADAPTER_IMAX_VOTER:\t\t\ten=0 v=5000\n\
                   UFCS_CURR: BASE_MAX_VOTER:\t\t\ten=1 v=0\n";
    assert_eq!(parse_ufcs_cap_voters(content), (9100, 4100));
    assert_eq!(parse_ufcs_cap_voters(""), (0, 0));
    let (base, env) = make_temp_env("v301_t1");
    fs::write(
        env.vot_dir.join("UFCS_CURR/status"),
        "UFCS_CURR: ADAPTER_IMAX_VOTER:\t\t\ten=1 v=9100\n\
         UFCS_CURR: BASE_MAX_VOTER:\t\t\ten=1 v=4100\n",
    )
    .unwrap();
    assert_eq!(read_ufcs_cap_voters(&env), (9100, 4100));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v301_1a_t2_power_ufcs_base_max_clamp() {
    use crate::power::{cap_for_proto_req, ProtoCapReq};
    let mk = |chgtype: i64, ufcs_base_max: i64| ProtoCapReq {
        chgtype,
        adp_mw: 100_000,
        cpa_mw: 100_000,
        ufcs_cap_max: 13_700,
        pps_cap_max: 5000,
        svooc_cap_max: 9100,
        adapter_imax: 10_950,
        ufcs_base_max,
        pps_55w_unlock_active: false,
    };
    let u = cap_for_proto_req(mk(15, 4100)).unwrap();
    assert_eq!(u.cap_ma, 4100);
    let p = cap_for_proto_req(mk(8, 4100)).unwrap();
    assert_eq!(p.cap_ma, 5000);
    let s = cap_for_proto_req(mk(14, 4100)).unwrap();
    assert_eq!(s.cap_ma, 9100);
    let u2 = cap_for_proto_req(mk(15, 0)).unwrap();
    assert_eq!(u2.cap_ma, 9100);
}

#[test]
fn test_v301_1a_t3_recon_ufcs_base_max_line() {
    let (base, env) = make_temp_env("v301_t3");
    fs::write(
        env.vot_dir.join("UFCS_CURR/status"),
        "UFCS_CURR: ADAPTER_IMAX_VOTER:\t\t\ten=1 v=10950\n\
         UFCS_CURR: BASE_MAX_VOTER:\t\t\ten=1 v=4100\n",
    )
    .unwrap();
    let recon = run_recon(&env);
    assert!(recon.contains("ufcs_adapter_imax_line=UFCS_CURR: ADAPTER_IMAX_VOTER:"));
    assert!(recon.contains("ufcs_base_max_line=UFCS_CURR: BASE_MAX_VOTER:"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v301_1a_t4_tr_latch_bit_isolation() {
    assert_eq!(FastProto::Pps.tr_latch_bit(), 1);
    assert_eq!(FastProto::Ufcs.tr_latch_bit(), 2);
    assert_eq!(FastProto::Svooc.tr_latch_bit(), 4);
    assert_ne!(FastProto::Pps.tr_latch_bit(), FastProto::Ufcs.tr_latch_bit());
    assert_ne!(FastProto::Ufcs.tr_latch_bit(), FastProto::Svooc.tr_latch_bit());
}

#[test]
fn test_v301_1a_t5_session_tr_latched_mask() {
    use crate::control::engine::SessionMemory;
    let mut s = SessionMemory::default();
    s.latch_tr(FastProto::Svooc);
    assert!(s.is_tr_latched(FastProto::Svooc));
    assert!(!s.is_tr_latched(FastProto::Ufcs));
    assert!(!s.is_tr_latched(FastProto::Pps));
    assert_eq!(s.tr_latched_mask, FastProto::Svooc.tr_latch_bit());
    s.latch_tr(FastProto::Ufcs);
    assert!(s.is_tr_latched(FastProto::Svooc));
    assert!(s.is_tr_latched(FastProto::Ufcs));
    assert!(!s.is_tr_latched(FastProto::Pps));
}

#[test]
fn test_v301_1a_t6_tr_throttle_tracker() {
    use crate::control::thresholds::{TrThrottleObs, TrThrottleTracker};
    let mk = |now_ms: u64, cur: i64| TrThrottleObs {
        now_ms,
        eligible: true,
        v_high: true,
        discharging: false,
        cap: BusMa(9100),
        target: BusMa(9100),
        ceiling: BusMa(9100),
        peak_ibus: BusMa(9100),
        cur_ibus: BusMa(cur),
    };
    let mut t = TrThrottleTracker::default();
    assert!(!t.step(mk(1000, 5000)));
    assert!(!t.step(mk(2000, 5000)));
    assert!(t.step(mk(3000, 5000)));
    assert_eq!(t.hits, 3);

    let mut dip = TrThrottleTracker::default();
    assert!(!dip.step(mk(1000, 1500)));
    assert!(!dip.step(mk(2000, 5000)));
    assert!(!dip.step(mk(5000, 5000)));
    assert!(!dip.step(mk(8000, 5000)));
    assert!(!dip.step(mk(17000, 5000)));
    assert!(!dip.step(mk(18000, 5000)));
    assert!(dip.step(mk(19000, 5000)));

    let mut rise = TrThrottleTracker::default();
    assert!(!rise.step(mk(1000, 4000)));
    assert_eq!(rise.hits, 1);
    assert!(!rise.step(mk(2000, 4200)));
    assert_eq!(rise.hits, 0);

    let mut inelig = TrThrottleTracker::default();
    let mut o = mk(1000, 5000);
    o.eligible = false;
    assert!(!inelig.step(o));
    assert_eq!(inelig.hits, 0);
}

#[test]
fn test_v301_1a_t7_classify_insmod_error() {
    use crate::service::classify_insmod_error;
    let osrel = "6.6.118-android15-8-4k";
    let (c, _) = classify_insmod_error(
        "",
        "cvchg: disagrees about version of symbol module_layout\n",
        osrel,
    );
    assert_eq!(c, "kmi_layout_mismatch");
    let (c, _) = classify_insmod_error("", "cvchg: Unknown symbol foo\n", osrel);
    assert_eq!(c, "missing_or_protected_symbol");
    let (c, _) = classify_insmod_error("insmod: Permission denied\n", "", osrel);
    assert_eq!(c, "permission_or_sig");
    let (c, _) = classify_insmod_error("insmod: File exists\n", "", osrel);
    assert_eq!(c, "already_loaded");
    let (c, _) = classify_insmod_error("invalid module format\n", "", osrel);
    assert_eq!(c, "invalid_format");
    let (c, _) = classify_insmod_error("", "", osrel);
    assert_eq!(c, "unknown");
    let (c, _) = classify_insmod_error("", "cvchg: version magic mismatch\n", osrel);
    assert_eq!(c, "vermagic_mismatch");
}

#[test]
fn test_v301_1a_t8_harden_ko_sysfs_dir() {
    use crate::service::harden_ko_sysfs_dir;
    use std::os::unix::fs::PermissionsExt;
    let (base, mut env) = make_temp_env("v301_t8");
    let mod_sys = base.join("sysmod").join("cvchg");
    let params_sys = mod_sys.join("parameters");
    fs::create_dir_all(&params_sys).unwrap();
    env.cvchg_param_dir = params_sys.clone();
    harden_ko_sysfs_dir(&env);
    assert_eq!(
        fs::metadata(&params_sys).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(&mod_sys).unwrap().permissions().mode() & 0o777,
        0o700
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v301_1a_t9_ko_last_err_persist_clear_status() {
    use crate::service::{clear_ko_last_err, record_ko_last_err};
    let (base, env) = make_temp_env("v301_t9");
    record_ko_last_err(&env, "kmi_layout_mismatch", "module_layout CRC mismatch second");
    let st1 = crate::webui::cmd_status(&env);
    assert!(st1.contains("KO_LAST_ERR=kmi_layout_mismatch: module_layout CRC mismatch second\n"));
    clear_ko_last_err(&env);
    let st2 = crate::webui::cmd_status(&env);
    assert!(st2.contains("KO_LAST_ERR=\n"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v301_1a_t10_ddrc_probe() {
    use crate::ddrc::{
        effective_restore_target_mv, factory_restore_target_mv, probe_ddrc_summary,
    };
    let (base, env) = make_temp_env("v301_t10");
    let mk_tbl = |rows: &[(u32, u32, u32)]| -> Vec<u8> {
        let mut t = Vec::new();
        for (thr, v0, v1) in rows {
            t.extend_from_slice(&thr.to_be_bytes());
            t.extend_from_slice(&v0.to_be_bytes());
            t.extend_from_slice(&v1.to_be_bytes());
            t.extend_from_slice(&0u32.to_be_bytes());
        }
        t
    };
    let ddrc = env.dt_root.join("soc/oplus,mms_gauge/ddrc_strategy");
    fs::create_dir_all(ddrc.join("strategy_ratio_range_min")).unwrap();
    let rows = [(0u32, 3000u32, 3000u32), (500, 3200, 3200)];
    fs::write(
        ddrc.join("strategy_ratio_range_min/strategy_temp_4"),
        mk_tbl(&rows),
    )
    .unwrap();

    // 1) <battery_type> subdir (silicon_1) takes priority over the top-level table
    fs::create_dir_all(ddrc.join("silicon_1/strategy_ratio_range_min")).unwrap();
    fs::write(
        ddrc.join("silicon_1/strategy_ratio_range_min/strategy_temp_4"),
        mk_tbl(&[(0, 3400, 3450)]),
    )
    .unwrap();
    fs::write(env.batt_dir.join("battery_type"), "silicon_1\n").unwrap();
    let s = probe_ddrc_summary(&env);
    assert!(s.has_ddrc);
    assert_eq!(s.orig_v0_mv, Some(3400));
    assert_eq!(s.orig_v1_mv, Some(3450));
    fs::remove_file(env.batt_dir.join("battery_type")).unwrap();

    // 2) high cycle (1020) hits cycle_thr=500 -> 3200, not cycle_thr=0 -> 3000
    fs::write(env.batt_dir.join("battery_cc"), "1020\n").unwrap();
    let s = probe_ddrc_summary(&env);
    assert_eq!(s.orig_v0_mv, Some(3200));
    assert_eq!(s.orig_v1_mv, Some(3200));

    // 3) no battery_cc -> conservative max over all rows
    fs::remove_file(env.batt_dir.join("battery_cc")).unwrap();
    let s = probe_ddrc_summary(&env);
    assert_eq!(s.orig_v0_mv, Some(3200));
    assert_eq!(s.orig_v1_mv, Some(3200));
    assert_eq!(factory_restore_target_mv(&s), 3200);

    // 4) effective_restore_target_mv picks up enabled vendor voter (ignores DEBUG_FORCE_CLIENT)
    let tgt = env.vot_dir.join("TARGET_SHUTDOWN_VOLTAGE");
    fs::create_dir_all(&tgt).unwrap();
    fs::write(
        tgt.join("status"),
        "TARGET_SHUTDOWN_VOLTAGE: DEEP_COUNT_VOTER:\t\ten=1 v=3200\n\
         TARGET_SHUTDOWN_VOLTAGE: DEBUG_FORCE_CLIENT:\ten=1 v=3500\n\
         TARGET_SHUTDOWN_VOLTAGE: SPEC_VOTER:\t\ten=1 v=3000\n",
    )
    .unwrap();
    assert_eq!(effective_restore_target_mv(&env, &s), 3200);
    fs::write(
        tgt.join("status"),
        "TARGET_SHUTDOWN_VOLTAGE: DEEP_COUNT_VOTER:\t\ten=1 v=3300\n",
    )
    .unwrap();
    assert_eq!(effective_restore_target_mv(&env, &s), 3300);

    // decoy outside mms_gauge must be ignored
    let (base2, env2) = make_temp_env("v301_t10_decoy");
    let decoy = env2.dt_root.join("soc/not_gauge/ddrc_strategy");
    fs::create_dir_all(decoy.join("strategy_ratio_range_min")).unwrap();
    fs::write(
        decoy.join("strategy_ratio_range_min/strategy_temp_4"),
        mk_tbl(&rows),
    )
    .unwrap();
    assert!(!probe_ddrc_summary(&env2).has_ddrc);
    let _ = fs::remove_dir_all(&base);
    let _ = fs::remove_dir_all(&base2);
}

#[test]
fn test_v301_1a_t11_uv_conflict() {
    use crate::ddrc::uv_conflict;
    let (base, env) = make_temp_env("v301_t11");
    assert_eq!(uv_conflict(&env), "none");
    let uvctl = base.join("uvctl");
    fs::create_dir_all(&uvctl).unwrap();
    assert_eq!(uv_conflict(&env), "uvctl");
    fs::write(uvctl.join("disable"), "").unwrap();
    assert_eq!(uv_conflict(&env), "none");
    fs::remove_file(uvctl.join("disable")).unwrap();
    fs::write(uvctl.join("remove"), "").unwrap();
    assert_eq!(uv_conflict(&env), "none");
    let uv2800 = base.join("uv2800");
    fs::create_dir_all(&uv2800).unwrap();
    assert_eq!(uv_conflict(&env), "uv2800");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v301_1a_t12_low_vbat_guard_and_uv_guard_persistence() {
    use crate::ddrc::low_vbat_guard_allow;
    assert!(low_vbat_guard_allow(3050, 3000));
    assert!(!low_vbat_guard_allow(3049, 3000));
    assert!(!low_vbat_guard_allow(0, 2800));

    let (base, env) = make_temp_env("v301_t12");
    for node in [
        "GAUGE_SHUTDOWN_VOLTAGE",
        "TARGET_SHUTDOWN_VOLTAGE",
        "GAUGE_TERM_VOLTAGE",
        "TARGET_TERM_VOLTAGE",
    ] {
        let d = env.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
    }
    let mk_row = |vbat: i64| {
        format!(
            ",385,372,{},4418,-6800,62,64,1,15,0,3400,10800,64,1,4560,6000,3000,1,98,3800,5900\n",
            vbat
        )
    };
    fs::write(&env.content_file, mk_row(2980)).unwrap();
    // enable unlock at 2800 (lower than default 3000): allowed, no guard
    assert!(sync_shutdown_voltage(&env, 1, 2800, 2800, 0));
    assert!(!env.log_dir.join(".uv_guard").exists());
    // lower 2800 -> 2600: allowed, never guarded
    assert!(sync_shutdown_voltage(&env, 1, 2600, 2600, 0));
    assert!(!env.log_dir.join(".uv_guard").exists());
    // raise 2600 -> 2950 needs 3000mV headroom; vbat 2980 -> blocked
    assert!(!sync_shutdown_voltage(&env, 1, 2950, 2950, 0));
    assert!(env.log_dir.join(".uv_guard").exists());
    let reason = fs::read_to_string(env.log_dir.join(".uv_guard")).unwrap();
    assert!(reason.contains("vbat=2980<need=3000"));
    let st = crate::webui::cmd_status(&env);
    assert!(st.contains("UV_LOW_VBAT_GUARD=1\n"));
    assert!(st.contains("UV_GUARD_REASON=vbat=2980<need=3000\n"));
    // closing unlock restores factory target (3000) -> needs 3050; vbat 2980 -> blocked
    assert!(!sync_shutdown_voltage(&env, 0, 0, 0, 0));
    assert!(env.log_dir.join(".uv_guard").exists());
    // vbat recovers -> restore allowed and guard file cleared
    fs::write(&env.content_file, mk_row(3100)).unwrap();
    assert!(sync_shutdown_voltage(&env, 0, 0, 0, 0));
    assert!(!env.log_dir.join(".uv_guard").exists());
    let st2 = crate::webui::cmd_status(&env);
    assert!(st2.contains("UV_LOW_VBAT_GUARD=0\n"));
    assert!(st2.contains("UV_GUARD_REASON=\n"));
    let _ = fs::remove_dir_all(&base);

    // 02C 追加 1/2：cur_active=false, cur=0, vbat=0 下，保持关闭与开启解容降压都必须放行
    let (base3, env3) = make_temp_env("v301_t12_unlock_off");
    for node in ["GAUGE_SHUTDOWN_VOLTAGE", "TARGET_SHUTDOWN_VOLTAGE"] {
        let d = env3.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
    }
    fs::write(
        &env3.content_file,
        ",385,372,0,4418,-6800,62,64,1,15,0,3400,10800,64,1,4560,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    // 本就关闭 (enable=0) -> 放行且不写 .uv_guard
    assert!(sync_shutdown_voltage(&env3, 0, 0, 0, 0));
    assert!(!env3.log_dir.join(".uv_guard").exists());
    // 开启解容降压 (enable=1, sval=2800 <= restore_target 3000) -> 放行且不写 .uv_guard
    assert!(sync_shutdown_voltage(&env3, 1, 2800, 2800, 0));
    assert!(!env3.log_dir.join(".uv_guard").exists());
    let _ = fs::remove_dir_all(&base3);

    // 02C 追加 3：cur_active=true, cur=2800 + DEEP_COUNT_VOTER=3200 + vbat=3100 关闭解容必须拦截
    let (base4, env4) = make_temp_env("v301_t12_deep_voter");
    for node in ["GAUGE_SHUTDOWN_VOLTAGE", "TARGET_SHUTDOWN_VOLTAGE"] {
        let d = env4.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
    }
    fs::write(
        env4.vot_dir.join("GAUGE_SHUTDOWN_VOLTAGE/force_active"),
        "1\n",
    )
    .unwrap();
    fs::write(
        env4.vot_dir.join("GAUGE_SHUTDOWN_VOLTAGE/force_val"),
        "2800\n",
    )
    .unwrap();
    fs::write(
        env4.vot_dir.join("TARGET_SHUTDOWN_VOLTAGE/status"),
        "TARGET_SHUTDOWN_VOLTAGE: DEEP_COUNT_VOTER:\t\ten=1 v=3200\n",
    )
    .unwrap();
    fs::write(&env4.content_file, mk_row(3100)).unwrap();
    assert!(!sync_shutdown_voltage(&env4, 0, 0, 0, 0));
    assert!(env4.log_dir.join(".uv_guard").exists());
    let reason4 = fs::read_to_string(env4.log_dir.join(".uv_guard")).unwrap();
    assert!(reason4.contains("vbat=3100<need=3250"));
    let _ = fs::remove_dir_all(&base4);
}

#[test]
fn test_v301_1a_t13_stock_csv_tracker() {
    use crate::control::engine::{StockCsvSample, StockCsvTracker};
    let mk = |now_ms: u64, ui_soc: i64, ibat_ma: i64, phase: &'static str| StockCsvSample {
        now_ms,
        ui_soc,
        ibat_ma,
        discharging: false,
        phase,
    };
    let mut t = StockCsvTracker::default();
    assert!(!t.step_tail(mk(0, 50, 2000, "idle")));
    t.arm();
    assert!(t.step_tail(mk(1000, 50, 2000, "idle")));
    assert!(!t.step_tail(mk(2000, 50, 2000, "idle")));
    assert!(t.step_tail(mk(11000, 50, 2000, "idle")));
    assert!(t.step_tail(mk(12000, 51, 2000, "idle")));

    let mut q = StockCsvTracker::default();
    q.arm();
    for now in [0u64, 10_000, 20_000, 30_000, 40_000, 50_000, 60_000] {
        assert!(q.step_tail(mk(now, 100, 0, "idle")));
    }
    assert!(!q.step_tail(mk(70_000, 100, 0, "idle")));
    assert!(q.quiesced);
    assert!(q.step_tail(mk(80_000, 100, 200, "idle")));
}

#[test]
fn test_v301_1a_t14_classify_idle_phase() {
    use crate::webui::classify_idle_phase;
    assert_eq!(classify_idle_phase(1, 15, 5189), "waiting_hv");
    assert_eq!(classify_idle_phase(1, 8, 5050), "waiting_hv");
    assert_eq!(classify_idle_phase(1, 14, 5200), "waiting_hv");
    assert_eq!(classify_idle_phase(1, 15, 9200), "idle");
    assert_eq!(classify_idle_phase(1, 8, 8600), "idle");
    assert_eq!(classify_idle_phase(0, 15, 5189), "idle");
    assert_eq!(classify_idle_phase(1, 4, 5189), "idle");
}

#[test]
fn test_v301_1a_t15_read_real_fcc() {
    use crate::sys::{parse_bs_update_fcc_from_dmesg, read_real_fcc};
    assert_eq!(
        parse_bs_update_fcc_from_dmesg("x bs_update_data fcc=5900 other\n"),
        Some(5900)
    );
    assert_eq!(
        parse_bs_update_fcc_from_dmesg("x bs_update_data fcc=400\n"),
        None
    );
    let (base, mut env) = make_temp_env("v301_t15");
    env.dry_run = true;
    fs::write(env.batt_dir.join("battery_fcc"), "6000\n").unwrap();
    let (v, src) = read_real_fcc(&env, Some(5900));
    assert_eq!(v, Some(5900));
    assert_eq!(src, "display");
    let (v2, src2) = read_real_fcc(&env, Some(1234));
    assert_eq!(v2, Some(5900));
    assert_eq!(src2, "display");
    fs::remove_file(env.fcc_cache_file()).unwrap();
    let (v3, src3) = read_real_fcc(&env, None);
    assert_eq!(v3, Some(6000));
    assert_eq!(src3, "display");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v301_1a_t16_batt_cycle_priority_and_deep_dischg() {
    let (base, env) = make_temp_env("v301_t16");
    let head_with_cycle = ",batt_temp,shell_temp,vbat_mv,vbat_min_mv,ibat_ma,batt_soc,ui_soc,wired_online,charge_type,notify_code,wired_ibus_ma,wired_vbus_mv,smooth_soc,led_on,fv_mv,fcc_ma,wired_icl_ma,mmi_chg,batt_soh,batt_rm,batt_fcc,chg_cycle\n";
    let row_with_cycle = ",385,372,4420,4418,-6800,62,64,1,15,0,3400,10800,64,1,4560,6000,3000,1,98,3800,5900,111\n";
    fs::write(&env.head_file, head_with_cycle).unwrap();
    fs::write(&env.content_file, row_with_cycle).unwrap();
    fs::write(env.ps_batt_dir.join("cycle_count"), "222\n").unwrap();
    let st = crate::webui::cmd_status(&env);
    assert!(st.contains("BATT_CYCLE=111\n"));
    fs::write(env.batt_dir.join("battery_cc"), "344\n").unwrap();
    let st = crate::webui::cmd_status(&env);
    assert!(st.contains("BATT_CYCLE=344\n"));
    fs::remove_file(env.batt_dir.join("battery_cc")).unwrap();
    let head_no_cycle = ",batt_temp,shell_temp,vbat_mv,vbat_min_mv,ibat_ma,batt_soc,ui_soc,wired_online,charge_type,notify_code,wired_ibus_ma,wired_vbus_mv,smooth_soc,led_on,fv_mv,fcc_ma,wired_icl_ma,mmi_chg,batt_soh,batt_rm,batt_fcc\n";
    let row_no_cycle = ",385,372,4420,4418,-6800,62,64,1,15,0,3400,10800,64,1,4560,6000,3000,1,98,3800,5900\n";
    fs::write(&env.head_file, head_no_cycle).unwrap();
    fs::write(&env.content_file, row_no_cycle).unwrap();
    let st = crate::webui::cmd_status(&env);
    assert!(st.contains("BATT_CYCLE=222\n"));
    fs::write(env.common_dir().join("deep_dischg_counts"), "1758\n").unwrap();
    let st = crate::webui::cmd_status(&env);
    assert!(st.contains("DEEP_DISCHG_COUNTS=1758\n"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v301_1a_t17_update_binary_contract() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("META-INF/com/google/android/update-binary");
    let s = fs::read_to_string(&p).unwrap();
    assert!(s.contains("UTIL_FUNCTIONS"));
    assert!(s.contains("MAGISKBIN"));
    assert!(s.contains("/data/adb/apatch/bin/util_functions.sh"));
    assert!(s.contains("case \"$OUTFD\" in"));
    assert!(s.contains(">> \"/proc/self/fd/$OUTFD\""));
    assert!(s.contains("export MODPATH BOOTMODE=true NVBASE=/data/adb"));
    assert!(s.contains("if [ -z \"$MODPATH\" ] || [ \"$MODPATH\" = \"/\" ]"));
    let layer2 = s.find("# ---- Layer 2").unwrap();
    let abort_def = s.find("abort() {").unwrap();
    assert!(
        abort_def > layer2,
        "abort must be lazily defined after the Layer 2 standard path"
    );
}

// ============================================================================
// V3.0.1 阶段 1B：Hook G（免 DTBO 55W PPS）/ ko_abi=10 / svooc_canary 单测
// ============================================================================

fn v301_1b_pkr110_env(
    name: &str,
    dt_pps_ma: Option<u32>,
    dtbo_cache: Option<&str>,
) -> (PathBuf, SysEnv) {
    let (base, env) = make_temp_env(name);
    fs::write(env.device_model_cache_file(), "hw1:PKR110\n").unwrap();
    if let Some(ma) = dt_pps_ma {
        f3_write_be32(
            &env.dt_root.join("soc/oplus,pps_charge/oplus,curr_max_ma"),
            ma,
        );
        f3_write_be32(&env.dt_root.join("soc/oplus,pps_charge/oplus,cp_ic"), 0x76);
        f3_write_be32(&env.dt_root.join("soc/oplus,ufcs_virtual_cp/phandle"), 0x76);
        let arr = env
            .dt_root
            .join("soc/oplus,ufcs_virtual_cp/oplus,input_curr_max_ma");
        fs::create_dir_all(arr.parent().unwrap()).unwrap();
        let mut buf = Vec::new();
        buf.extend_from_slice(&13700u32.to_be_bytes());
        buf.extend_from_slice(&0u32.to_be_bytes());
        fs::write(&arr, buf).unwrap();
    }
    if let Some(c) = dtbo_cache {
        fs::write(env.log_dir.join(".dtbo_caps"), c).unwrap();
    }
    (base, env)
}

fn v301_1b_pps_obs(now_ms: u64, stat: Option<&str>) -> TickObs {
    TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 55_000,
        cpa_power: 33_000,
        cvchg_loaded: true,
        pps_unlock_stat: stat.and_then(crate::control::parse_pps_unlock_stat),
        batt: Some(BatteryLog {
            charge_type: 8,
            wired_online: 1,
            wired_vbus_mv: 9000,
            vbat_mv: 4200,
            ibat_ma: 3000,
            batt_temp: 350,
            ui_soc: 50,
            ..Default::default()
        }),
        ..TickObs::default()
    }
}

#[test]
fn test_v301_1b_expected_ko_abi_is_10() {
    assert_eq!(EXPECTED_KO_ABI, 10);
    let (base, env) = make_temp_env("v301_1b_abi");
    fs::write(env.cvchg_param_dir.join("ko_abi"), "7\n").unwrap();
    assert!(matches!(
        plan_ko_load(&env, "6.6.118-android15-8-g-4k", false),
        KoLoadPlan::HotReplace { .. } | KoLoadPlan::KeepStale { .. }
    ));
    fs::write(env.cvchg_param_dir.join("ko_abi"), "10\n").unwrap();
    assert_eq!(
        plan_ko_load(&env, "6.6.118-android15-8-g-4k", false),
        KoLoadPlan::AlreadyCurrent(10)
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v301_1b_parse_pps_unlock_stat_and_ready_gate() {
    let ok = crate::control::parse_pps_unlock_stat("1 1 1 4400 6400 6400 0 1").unwrap();
    assert!(ok.is_ready_for_target(6400));
    assert!(!ok.is_ready_for_target(11400));
    let native = crate::control::parse_pps_unlock_stat("1 1 0 6400 6400 0 0 0").unwrap();
    assert!(native.is_ready_for_target(6400));
    let low = crate::control::parse_pps_unlock_stat("1 1 0 6400 4400 0 0 0").unwrap();
    assert!(!low.is_ready_for_target(6400));
    let canary = crate::control::parse_pps_unlock_stat("1 1 0 4400 4400 6400 1 1").unwrap();
    assert!(!canary.is_ready_for_target(6400));
    let noscan = crate::control::parse_pps_unlock_stat("0 0 0 0 0 6400 0 0").unwrap();
    assert!(!noscan.is_ready_for_target(6400));
    let nocap = crate::control::parse_pps_unlock_stat("1 0 0 4400 6400 6400 0 0").unwrap();
    assert!(!nocap.is_ready_for_target(6400));
    assert!(crate::control::parse_pps_unlock_stat("1 1 1").is_none());
}

#[test]
fn test_v301_1b_pps_55w_unlock_active_truth_table() {
    let (base, env) = v301_1b_pkr110_env("v301_1b_gate", Some(3000), Some("DTBO_PPS_5A=0\n"));
    let pol = DevicePolicy::resolve(&env, 0);
    assert!(pol.pps_55w_unlockable);
    let st_ok = crate::control::parse_pps_unlock_stat("1 1 1 4400 6400 6400 0 1");
    let cfg = Config::parse_str_for("PPS_55W_KO_ENABLE=1\nPPS_CAP_MAX=5000\n", &pol);
    let eval = |c: &Config| crate::control::pps_55w_unlock_active(8, c, &pol, true, st_ok);
    assert!(eval(&cfg));
    assert!(!crate::control::pps_55w_unlock_active(15, &cfg, &pol, true, st_ok));
    assert!(!crate::control::pps_55w_unlock_active(8, &cfg, &pol, false, st_ok));
    let mut c = cfg.clone();
    c.pps_enable = 0;
    assert!(!eval(&c));
    let mut c = cfg.clone();
    c.pps_5a_enable = 0;
    assert!(!eval(&c));
    let mut c = cfg.clone();
    c.pps_55w_ko_enable = 0;
    assert!(!eval(&c));
    assert!(!crate::control::pps_55w_unlock_active(
        8,
        &cfg,
        &pol,
        true,
        crate::control::parse_pps_unlock_stat("1 1 1 4400 6400 6400 1 1")
    ));
    assert!(!crate::control::pps_55w_unlock_active(
        8,
        &cfg,
        &pol,
        true,
        crate::control::parse_pps_unlock_stat("0 1 1 4400 6400 6400 0 1")
    ));
    assert!(!crate::control::pps_55w_unlock_active(8, &cfg, &pol, true, None));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v301_1b_dt_probe_priority_and_unlockable() {
    // 3A DT: no cache -> Some(false) + unlockable (cp_max 13700)
    let (base, env) = v301_1b_pkr110_env("v301_1b_dt3a", Some(3000), None);
    assert_eq!(crate::device::probe_dtbo_pps_5a(&env), Some(false));
    let pol = DevicePolicy::resolve(&env, 0);
    assert_eq!(pol.pps_cp_max_ma, Some(13700));
    assert!(pol.pps_55w_unlockable);
    assert_eq!(pol.pps_ibat_over_target_ma(), 6400);
    // 5A DT: Some(true) + not unlockable
    let (base5, env5) = v301_1b_pkr110_env("v301_1b_dt5a", Some(5000), None);
    assert_eq!(crate::device::probe_dtbo_pps_5a(&env5), Some(true));
    assert!(!DevicePolicy::resolve(&env5, 0).pps_55w_unlockable);
    // cache 5A + DT 3000 -> safety guard keeps 5A
    let (base6, env6) =
        v301_1b_pkr110_env("v301_1b_cache5a", Some(3000), Some("DTBO_PPS_5A=1\n"));
    assert_eq!(crate::device::probe_dtbo_pps_5a(&env6), Some(true));
    assert!(!DevicePolicy::resolve(&env6, 0).pps_55w_unlockable);
    // missing both -> None (fail-closed)
    let (base7, env7) = v301_1b_pkr110_env("v301_1b_dtmiss", None, None);
    assert_eq!(crate::device::probe_dtbo_pps_5a(&env7), None);
    assert!(!DevicePolicy::resolve(&env7, 0).pps_55w_unlockable);
    for b in [base, base5, base6, base7] {
        let _ = fs::remove_dir_all(b);
    }
}

#[test]
fn test_v301_1b_power_cap_respects_user_limit_and_3a_cable() {
    use crate::power::{cap_for_proto_req, ProtoCapReq};
    let mk = |adp_mw: i64, pps_cap: i64, active: bool| ProtoCapReq {
        chgtype: 8,
        adp_mw,
        cpa_mw: 33_000,
        ufcs_cap_max: 13_700,
        pps_cap_max: pps_cap,
        svooc_cap_max: 9100,
        adapter_imax: 0,
        ufcs_base_max: 0,
        pps_55w_unlock_active: active,
    };
    let pc = cap_for_proto_req(mk(55_000, 5000, true)).unwrap();
    assert_eq!((pc.power_mw, pc.cap_ma), (55_000, 5000));
    // user explicit PPS_CAP_MAX=4000 must be respected
    let pc = cap_for_proto_req(mk(55_000, 4000, true)).unwrap();
    assert_eq!(pc.cap_ma, 4000);
    // 3A cable/charger falls back to 33W
    let pc = cap_for_proto_req(mk(33_000, 5000, true)).unwrap();
    assert_eq!((pc.power_mw, pc.cap_ma), (33_000, 3000));
    // not active: DTBO cpa cap 33W -> 3000
    let pc = cap_for_proto_req(mk(55_000, 5000, false)).unwrap();
    assert_eq!((pc.power_mw, pc.cap_ma), (33_000, 3000));
}

#[test]
fn test_v301_1b_config_key_alias_and_default_cap_raise() {
    let (base, env) = v301_1b_pkr110_env("v301_1b_conf", Some(3000), Some("DTBO_PPS_5A=0\n"));
    let pol = DevicePolicy::resolve(&env, 0);
    // V3.2.0 默认拉满开启 PPS_55W_KO_ENABLE=1 -> 省略 PPS_CAP_MAX 时默认抬升至 5000
    let c = Config::parse_str_for("", &pol);
    assert_eq!((c.pps_55w_ko_enable, c.pps_cap_max), (1, 5000));
    // 显式关闭 -> pps_cap_max 保持 3000
    let c = Config::parse_str_for("PPS_55W_KO_ENABLE=0\n", &pol);
    assert_eq!((c.pps_55w_ko_enable, c.pps_cap_max), (0, 3000));
    // enabled + PPS_CAP_MAX omitted -> default raised to 5000
    let c = Config::parse_str_for("PPS_55W_KO_ENABLE=1\n", &pol);
    assert_eq!((c.pps_55w_ko_enable, c.pps_cap_max), (1, 5000));
    // enabled + explicit 4000 respected
    let c = Config::parse_str_for("PPS_55W_KO_ENABLE=1\nPPS_CAP_MAX=4000\n", &pol);
    assert_eq!(c.pps_cap_max, 4000);
    // alias inherited when explicit key absent
    let c = Config::parse_str_for("PPS_55W_UNLOCK=0\n", &pol);
    assert_eq!((c.pps_55w_ko_enable, c.pps_cap_max), (0, 3000));
    let c = Config::parse_str_for("PPS_55W_UNLOCK=1\n", &pol);
    assert_eq!((c.pps_55w_ko_enable, c.pps_cap_max), (1, 5000));
    // explicit key wins over alias regardless of order
    let c = Config::parse_str_for("PPS_55W_UNLOCK=0\nPPS_55W_KO_ENABLE=1\n", &pol);
    assert_eq!(c.pps_55w_ko_enable, 1);
    let c = Config::parse_str_for("PPS_55W_KO_ENABLE=1\nPPS_55W_UNLOCK=0\n", &pol);
    assert_eq!(c.pps_55w_ko_enable, 1);
    // invalid value rejected by set_conf
    let (rc, out) = dispatch_webui(
        &env,
        &["set_conf".into(), "PPS_55W_KO_ENABLE=2".into()],
    );
    assert_eq!(rc, 1, "{}", out);
    assert!(out.contains("PPS_55W_KO_ENABLE"), "{}", out);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v301_1b_dtbo_5a_never_arms_pps_unlock_55w() {
    let (base, env) =
        v301_1b_pkr110_env("v301_1b_noarm5a", Some(5000), Some("DTBO_PPS_5A=1\n"));
    fs::write(
        &env.conf_path,
        "PPS_55W_KO_ENABLE=1\nPPS_CAP_MAX=5000\nPPS_5A_ENABLE=1\n",
    )
    .unwrap();
    fs::write(env.cvchg_param_dir.join("pps_unlock_55w"), "0\n").unwrap();
    fs::write(env.cvchg_param_dir.join("pps_ibat_target_ma"), "0\n").unwrap();
    fs::write(
        env.cvchg_param_dir.join("pps_unlock_stat"),
        "1 1 1 4400 6400 6400 0 1\n",
    )
    .unwrap();
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let out = ctl.engine.step_tick(&v301_1b_pps_obs(
        1000,
        Some("1 1 1 4400 6400 6400 0 1"),
    ));
    assert!(!out.hw.hooks.pps_unlock_55w);
    assert_eq!(out.hw.hooks.pps_ibat_target_ma, 0);
    assert!(!out.hw.hooks.pps_unlock_canary);
    ctl.apply_tick_output(out);
    assert_eq!(
        fs::read_to_string(env.cvchg_param_dir.join("pps_unlock_55w"))
            .unwrap()
            .trim(),
        "0"
    );
    assert_eq!(
        fs::read_to_string(env.cvchg_param_dir.join("pps_ibat_target_ma"))
            .unwrap()
            .trim(),
        "0"
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v301_1b_controller_writes_clears_and_canary() {
    let (base, env) = v301_1b_pkr110_env("v301_1b_ctl", Some(3000), Some("DTBO_PPS_5A=0\n"));
    fs::write(
        &env.conf_path,
        "PPS_55W_KO_ENABLE=1\nPPS_CAP_MAX=5000\nPPS_5A_ENABLE=1\n",
    )
    .unwrap();
    fs::write(env.cvchg_param_dir.join("pps_unlock_55w"), "0").unwrap();
    fs::write(env.cvchg_param_dir.join("pps_ibat_target_ma"), "0").unwrap();
    fs::write(
        env.cvchg_param_dir.join("pps_unlock_stat"),
        "1 1 1 4400 6400 6400 0 1\n",
    )
    .unwrap();
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let out = ctl.engine.step_tick(&v301_1b_pps_obs(
        1000,
        Some("1 1 1 4400 6400 6400 0 1"),
    ));
    assert!(out.hw.hooks.pps_unlock_55w);
    assert_eq!(out.hw.hooks.pps_ibat_target_ma, 6400);
    assert!(!out.hw.hooks.pps_unlock_canary);
    ctl.apply_tick_output(out);
    assert_eq!(
        crate::sys::read_num_val(&env.cvchg_param_dir.join("pps_unlock_55w")),
        1
    );
    assert_eq!(
        crate::sys::read_num_val(&env.cvchg_param_dir.join("pps_ibat_target_ma")),
        6400
    );
    // canary trip via obs only (no sysfs re-read) disarms on the same tick
    let _ = fs::remove_file(env.cvchg_param_dir.join("pps_unlock_stat"));
    let out_c = ctl.engine.step_tick(&v301_1b_pps_obs(
        2000,
        Some("1 1 0 4400 4400 6400 1 1"),
    ));
    assert!(out_c.hw.hooks.pps_unlock_canary);
    assert!(!out_c.hw.hooks.pps_unlock_55w);
    assert_eq!(out_c.hw.hooks.pps_ibat_target_ma, 0);
    ctl.apply_tick_output(out_c);
    assert_eq!(
        crate::sys::read_num_val(&env.cvchg_param_dir.join("pps_unlock_55w")),
        0
    );
    assert_eq!(
        crate::sys::read_num_val(&env.cvchg_param_dir.join("pps_ibat_target_ma")),
        0
    );
    assert!(fs::read_to_string(env.cvchg_param_dir.join("pps_ibat_target_ma"))
        .unwrap()
        .starts_with("0"));
    // clear_kernel_hooks always resets pps_unlock_55w / pps_ibat_target_ma
    fs::write(env.cvchg_param_dir.join("pps_unlock_55w"), "1").unwrap();
    fs::write(env.cvchg_param_dir.join("pps_ibat_target_ma"), "6400").unwrap();
    crate::sys::clear_kernel_hooks(&env);
    assert_eq!(
        crate::sys::read_num_val(&env.cvchg_param_dir.join("pps_unlock_55w")),
        0
    );
    assert_eq!(
        crate::sys::read_num_val(&env.cvchg_param_dir.join("pps_ibat_target_ma")),
        0
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v301_1b_thermal_lift_on_cap_rise_and_limit_code() {
    let (base, env) = v301_1b_pkr110_env("v301_1b_thermal", Some(3000), Some("DTBO_PPS_5A=0\n"));
    fs::write(
        &env.conf_path,
        "PPS_55W_KO_ENABLE=1\nPPS_CAP_MAX=5000\nPPS_5A_ENABLE=1\n",
    )
    .unwrap();
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    // Tick 1: not ready -> cap 3000, dtbo_3a attribution
    let out1 = ctl
        .engine
        .step_tick(&v301_1b_pps_obs(1000, Some("0 0 0 0 0 0 0 0")));
    assert_eq!(ctl.engine.effective_cap_ma(), 3000);
    assert_eq!(ctl.engine.limit_attribution().code, "dtbo_3a");
    ctl.engine.session.thermal.init = true;
    ctl.engine.session.thermal.ith_cur = 3000;
    ctl.engine.session.thermal.ceil = 3000;
    // Tick 2: unlock ready -> cap 5000 and thermal PI lifted
    let _out2 = ctl.engine.step_tick(&v301_1b_pps_obs(
        2000,
        Some("1 1 1 4400 6400 6400 0 1"),
    ));
    assert_eq!(ctl.engine.effective_cap_ma(), 5000);
    assert_eq!(ctl.engine.session.thermal.ith_cur, 5000);
    assert_eq!(ctl.engine.session.thermal.ceil, 5000);
    assert_ne!(ctl.engine.limit_attribution().code, "dtbo_3a");
    let _ = out1;
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v301_1b_svooc_canary_skips_kernel_writes_and_recon_status() {
    let (base, env) = v301_1b_pkr110_env("v301_1b_canary", Some(3000), Some("DTBO_PPS_5A=0\n"));
    fs::write(env.cvchg_param_dir.join("svooc_init_cap_ma"), "0\n").unwrap();
    fs::write(env.cvchg_param_dir.join("svooc_canary"), "1\n").unwrap();
    let (cfg, pol) = crate::config::load_config_and_policy(&env);
    assert!(crate::service::sync_svooc_init_cap_for(&env, &cfg, &pol));
    assert_eq!(
        fs::read_to_string(env.cvchg_param_dir.join("svooc_init_cap_ma"))
            .unwrap()
            .trim(),
        "0"
    );
    // recon: svooc_canary printed only when node exists
    let recon = run_recon(&env);
    assert!(recon.contains("svooc_canary=1\n"), "{}", recon);
    assert!(recon.contains("pps_55w_unlockable=1\n"), "{}", recon);
    assert!(recon.contains("dt_pps_cp_max_ma=13700\n"), "{}", recon);
    fs::remove_file(env.cvchg_param_dir.join("svooc_canary")).unwrap();
    let recon2 = run_recon(&env);
    assert!(!recon2.contains("svooc_canary="), "{}", recon2);
    // warm_stat 15-col (and legacy 11-col) + svooc_stat 18-col backward compat
    assert!(crate::control::parse_warm_stat("1 1 1 440 1 1 0 440 20 2 0 495 510 495 510").is_some());
    assert!(crate::control::parse_warm_stat("1 1 1 440 1 0 0 0 20 2 0").is_some());
    assert!(crate::control::parse_svooc_stat("1 1 1 3 5 0 0 0 1 1 440 495 500 0 0 1 0 0").is_some());
    assert!(crate::control::parse_svooc_stat("1 1 1 3 5 0 0 0 1 1 440 495 500 0 0 1 0 0 0").is_some());
    // status keys
    let (rc, st) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    for line in [
        "CFG_PPS_55W_KO_ENABLE=1\n",
        "PPS_55W_KO_BACKEND=upstream_hook_g\n",
        "POLICY_PPS_55W_UNLOCKABLE=1\n",
        "POLICY_PPS_IBAT_TARGET_MA=6400\n",
        "PPS_UNLOCK_55W=0\n",
        "PPS_UNLOCK_STAT=\n",
        "PPS_55W_KO_ACTIVE=0\n",
        "SVOOC_CANARY=0\n",
    ] {
        assert!(st.contains(line), "missing {} in status:\n{}", line, st);
    }
    let _ = fs::remove_dir_all(&base);
}

// ============================================================================
// V3.0.1 阶段 1C 测试：display_oc 双数据源解析 / 跳板计划 / 边缘状态机 / lz4kds 检测
// 说明：SF 1264 原始切片取自 _handoff/REPORT_01_T0-3 §2.4；
//       1080×2376 fixture 由 §2.2 对照表逐字段重建（原报告未给完整原始切片）。
// ============================================================================

const SF_FIXTURE_MIXED: &str = r#"Pacesetter Display 4630946685746860179
    renderRate=144.00 Hz
    activeMode={id=4, hwcId=4, resolution=1264x2780, vsyncRate=144.00 Hz, dpi=452.19x449.76, group=0, vrrConfig=N/A, hdrOutputType=INVALID}
    displayModes=
        {id=0, hwcId=0, resolution=1264x2780, vsyncRate=120.00 Hz, group=0}
        {id=1, hwcId=1, resolution=1264x2780, vsyncRate=124.00 Hz, group=0}
        {id=2, hwcId=2, resolution=1264x2780, vsyncRate=130.00 Hz, group=0}
        {id=3, hwcId=3, resolution=1264x2780, vsyncRate=141.00 Hz, group=0}
        {id=4, hwcId=4, resolution=1264x2780, vsyncRate=144.00 Hz, group=0}
        {id=5, hwcId=5, resolution=1264x2780, vsyncRate=60.00 Hz, group=0}
        {id=6, hwcId=6, resolution=1264x2780, vsyncRate=90.00 Hz, group=0}
        {id=7, hwcId=7, resolution=1080x2376, vsyncRate=120.00 Hz, group=0}
    refresh info: HwcConfigIndex:0 name:120.00 Hz fps:120.000008 period:8333333 id:0 group:0 WxH=1264x2780 type:SA
    refresh info: HwcConfigIndex:1 name:124.00 Hz fps:124.000000 period:8064516 id:1 group:0 WxH=1264x2780 type:SA
    refresh info: HwcConfigIndex:2 name:130.00 Hz fps:130.000015 period:7692307 id:2 group:0 WxH=1264x2780 type:SA
    refresh info: HwcConfigIndex:3 name:141.00 Hz fps:141.000015 period:7092198 id:3 group:0 WxH=1264x2780 type:SA
    refresh info: HwcConfigIndex:4 name:144.00 Hz fps:144.000015 period:6944444 id:4 group:0 WxH=1264x2780 type:SA
    refresh info: HwcConfigIndex:5 name:60.00 Hz fps:60.000004 period:16666666 id:5 group:0 WxH=1264x2780 type:SM
    refresh info: HwcConfigIndex:6 name:90.00 Hz fps:90.000000 period:11111111 id:6 group:0 WxH=1264x2780 type:SA
    refresh info: HwcConfigIndex:7 name:120.00 Hz fps:120.000008 period:8333333 id:7 group:0 WxH=1080x2376 type:SA
    refresh info: HwcConfigIndex:8 name:124.00 Hz fps:124.000000 period:8064516 id:8 group:0 WxH=1080x2376 type:SA
    refresh info: HwcConfigIndex:9 name:130.00 Hz fps:130.000015 period:7692307 id:9 group:0 WxH=1080x2376 type:SA
    refresh info: HwcConfigIndex:10 name:141.00 Hz fps:141.000015 period:7092198 id:10 group:0 WxH=1080x2376 type:SA
    refresh info: HwcConfigIndex:11 name:144.00 Hz fps:144.000015 period:6944444 id:11 group:0 WxH=1080x2376 type:SA
    refresh info: HwcConfigIndex:12 name:60.00 Hz fps:60.000004 period:16666666 id:12 group:0 WxH=1080x2376 type:SM
    refresh info: HwcConfigIndex:13 name:90.00 Hz fps:90.000000 period:11111111 id:13 group:0 WxH=1080x2376 type:SA
"#;

const SF_FIXTURE_1080: &str = r#"Pacesetter Display 4630946685746860179
    renderRate=144.00 Hz
    activeMode={id=11, hwcId=11, resolution=1080x2376, vsyncRate=144.00 Hz, dpi=452.19x449.76, group=0, vrrConfig=N/A, hdrOutputType=INVALID}
    refresh info: HwcConfigIndex:7 name:120.00 Hz fps:120.000008 period:8333333 id:7 group:0 WxH=1080x2376 type:SA
    refresh info: HwcConfigIndex:8 name:124.00 Hz fps:124.000000 period:8064516 id:8 group:0 WxH=1080x2376 type:SA
    refresh info: HwcConfigIndex:9 name:130.00 Hz fps:130.000015 period:7692307 id:9 group:0 WxH=1080x2376 type:SA
    refresh info: HwcConfigIndex:10 name:141.00 Hz fps:141.000015 period:7092198 id:10 group:0 WxH=1080x2376 type:SA
    refresh info: HwcConfigIndex:11 name:144.00 Hz fps:144.000015 period:6944444 id:11 group:0 WxH=1080x2376 type:SA
    refresh info: HwcConfigIndex:12 name:60.00 Hz fps:60.000004 period:16666666 id:12 group:0 WxH=1080x2376 type:SM
    refresh info: HwcConfigIndex:13 name:90.00 Hz fps:90.000000 period:11111111 id:13 group:0 WxH=1080x2376 type:SA
"#;

const DISPLAY_FIXTURE_1264: &str = r#"DisplayDeviceInfo{"内置屏幕": uniqueId="local:4630946685746860179", 1264 x 2780, modeId 5, renderFrameRate 144.00002, hasArrSupport false, frameRateCategoryRate FrameRateCategoryRate {normal=60.0, high=90.0}, supportedRefreshRates [144.00002, 141.00002, 130.00002], defaultModeId 5, userPreferredModeId -1, supportedModes [{id=1, parentModeId=-1, sfModeId=0, flags=, width=1264, height=2780, fps=120.00001, vsync=120.00001}, {id=2, parentModeId=-1, sfModeId=1, flags=, width=1264, height=2780, fps=124.0, vsync=124.0}, {id=3, parentModeId=-1, sfModeId=2, flags=, width=1264, height=2780, fps=130.00002, vsync=130.00002}, {id=4, parentModeId=-1, sfModeId=3, flags=, width=1264, height=2780, fps=141.00002, vsync=141.00002}, {id=5, parentModeId=-1, sfModeId=4, flags=, width=1264, height=2780, fps=144.00002, vsync=144.00002}, {id=6, parentModeId=-1, sfModeId=5, flags=, width=1264, height=2780, fps=60.000004, vsync=60.000004}, {id=7, parentModeId=-1, sfModeId=6, flags=, width=1264, height=2780, fps=90.0, vsync=90.0}, {id=8, parentModeId=-1, sfModeId=7, flags=, width=1080, height=2376, fps=120.00001, vsync=120.00001}, {id=9, parentModeId=-1, sfModeId=8, flags=, width=1080, height=2376, fps=124.0, vsync=124.0}, {id=10, parentModeId=-1, sfModeId=9, flags=, width=1080, height=2376, fps=130.00002, vsync=130.00002}, {id=11, parentModeId=-1, sfModeId=10, flags=, width=1080, height=2376, fps=141.00002, vsync=141.00002}, {id=12, parentModeId=-1, sfModeId=11, flags=, width=1080, height=2376, fps=144.00002, vsync=144.00002}, {id=13, parentModeId=-1, sfModeId=12, flags=, width=1080, height=2376, fps=60.000004, vsync=60.000004}, {id=14, parentModeId=-1, sfModeId=13, flags=, width=1080, height=2376, fps=90.0, vsync=90.0}]}
mActiveModeId=5
mDefaultModeId=5
"#;

const DISPLAY_FIXTURE_1080: &str = r#"DisplayDeviceInfo{"内置屏幕": uniqueId="local:4630946685746860179", 1080 x 2376, modeId 12, renderFrameRate 144.00002, hasArrSupport false, defaultModeId 12, userPreferredModeId -1, supportedModes [{id=1, parentModeId=-1, sfModeId=0, flags=, width=1264, height=2780, fps=120.00001, vsync=120.00001}, {id=2, parentModeId=-1, sfModeId=1, flags=, width=1264, height=2780, fps=124.0, vsync=124.0}, {id=3, parentModeId=-1, sfModeId=2, flags=, width=1264, height=2780, fps=130.00002, vsync=130.00002}, {id=4, parentModeId=-1, sfModeId=3, flags=, width=1264, height=2780, fps=141.00002, vsync=141.00002}, {id=5, parentModeId=-1, sfModeId=4, flags=, width=1264, height=2780, fps=144.00002, vsync=144.00002}, {id=6, parentModeId=-1, sfModeId=5, flags=, width=1264, height=2780, fps=60.000004, vsync=60.000004}, {id=7, parentModeId=-1, sfModeId=6, flags=, width=1264, height=2780, fps=90.0, vsync=90.0}, {id=8, parentModeId=-1, sfModeId=7, flags=, width=1080, height=2376, fps=120.00001, vsync=120.00001}, {id=9, parentModeId=-1, sfModeId=8, flags=, width=1080, height=2376, fps=124.0, vsync=124.0}, {id=10, parentModeId=-1, sfModeId=9, flags=, width=1080, height=2376, fps=130.00002, vsync=130.00002}, {id=11, parentModeId=-1, sfModeId=10, flags=, width=1080, height=2376, fps=141.00002, vsync=141.00002}, {id=12, parentModeId=-1, sfModeId=11, flags=, width=1080, height=2376, fps=144.00002, vsync=144.00002}, {id=13, parentModeId=-1, sfModeId=12, flags=, width=1080, height=2376, fps=60.000004, vsync=60.000004}, {id=14, parentModeId=-1, sfModeId=13, flags=, width=1080, height=2376, fps=90.0, vsync=90.0}]}
mActiveModeId=12
mDefaultModeId=12
"#;

fn table_1264() -> crate::display_oc::DisplayModeTable {
    crate::display_oc::parse_mode_table(SF_FIXTURE_MIXED, DISPLAY_FIXTURE_1264).unwrap()
}

fn mht_1c_tmp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("mht_1c_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn test_1c_parse_sf_1264x2780_fixture() {
    let t = table_1264();
    assert_eq!((t.width, t.height), (1264, 2780));
    assert_eq!(t.max_hz, 144);
    assert_eq!(t.active_index, Some(4));
    assert_eq!(t.active_hz, 144);
    let hz: Vec<u32> = t.modes.iter().map(|m| m.hz).collect();
    assert_eq!(hz, vec![60, 90, 120, 124, 130, 141, 144]);
    let pairs: Vec<(u32, u32)> = t.modes.iter().map(|m| (m.sf_index, m.hz)).collect();
    assert_eq!(
        pairs,
        vec![(5, 60), (6, 90), (0, 120), (1, 124), (2, 130), (3, 141), (4, 144)]
    );
    assert!(t.modes.iter().all(|m| m.sf_index <= 6));
}

#[test]
fn test_1c_parse_display_1264x2780_fixture() {
    let t = crate::display_oc::parse_display_table(DISPLAY_FIXTURE_1264).unwrap();
    assert_eq!(t.active_index, Some(4));
    assert_eq!(t.active_hz, 144);
    assert_eq!(t.max_hz, 144);
    assert_eq!(t.modes.len(), 7);
    // 证明直读 sfModeId：构造 sfModeId != id-1 的合成 fixture，绝不做 id-1 推导
    let synthetic = r#"DisplayDeviceInfo{"x": 1, 1264 x 2780, modeId 10}
supportedModes [{id=10, parentModeId=-1, sfModeId=3, flags=, width=1264, height=2780, fps=144.0, vsync=144.0}]
mActiveModeId=10
"#;
    let t2 = crate::display_oc::parse_display_table(synthetic).unwrap();
    assert_eq!(t2.active_index, Some(3));
    assert_eq!(t2.max_hz, 144);
}

#[test]
fn test_1c_parse_1080x2376_no_cross_resolution() {
    let t = crate::display_oc::parse_mode_table(SF_FIXTURE_1080, DISPLAY_FIXTURE_1080).unwrap();
    assert_eq!((t.width, t.height), (1080, 2376));
    assert_eq!(t.active_index, Some(11));
    assert_eq!(t.max_hz, 144);
    assert!(t.modes.iter().all(|m| (7..=13).contains(&m.sf_index)));
    assert!(t.modes.iter().all(|m| m.hz > 0));
    let plan = crate::display_oc::resolve_kick_plan(&t, 0, 130);
    assert_eq!(
        plan,
        crate::display_oc::KickPlan::Jump {
            step_idx: 9,
            step_hz: 130,
            target_idx: 11,
            target_hz: 144
        }
    );
}

#[test]
fn test_1c_parse_mixed_both_resolutions() {
    let t = crate::display_oc::parse_mode_table(SF_FIXTURE_MIXED, DISPLAY_FIXTURE_1080).unwrap();
    assert_eq!(t.modes.len(), 7);
    assert!(t.modes.iter().all(|m| (7..=13).contains(&m.sf_index)));
    assert_eq!(t.active_index, Some(11));
    let plan = crate::display_oc::resolve_kick_plan(&t, 0, 130);
    assert_eq!(
        plan,
        crate::display_oc::KickPlan::Jump {
            step_idx: 9,
            step_hz: 130,
            target_idx: 11,
            target_hz: 144
        }
    );
    // 1264 侧同一份混合表不串台
    let t1264 = table_1264();
    let plan = crate::display_oc::resolve_kick_plan(&t1264, 0, 130);
    assert_eq!(
        plan,
        crate::display_oc::KickPlan::Jump {
            step_idx: 2,
            step_hz: 130,
            target_idx: 4,
            target_hz: 144
        }
    );
}

#[test]
fn test_1c_parse_mode_table_fallback_paths() {
    // SF 缺失 → display 兜底
    let t = crate::display_oc::parse_mode_table("", DISPLAY_FIXTURE_1264).unwrap();
    assert_eq!(t.max_hz, 144);
    assert_eq!(t.active_index, Some(4));
    // display 缺失 → SF 兜底（分辨率取 activeMode.resolution）
    let t = crate::display_oc::parse_mode_table(SF_FIXTURE_MIXED, "").unwrap();
    assert_eq!(t.active_index, Some(4));
    assert_eq!(t.max_hz, 144);
    // 两者皆空 → None
    assert!(crate::display_oc::parse_mode_table("", "").is_none());
    // 仅 displayModes 块（无 refresh info）→ 回退解析
    let sf_modes_only = "activeMode={id=4, hwcId=4, resolution=1264x2780, vsyncRate=144.00 Hz}\n        {id=0, hwcId=0, resolution=1264x2780, vsyncRate=120.00 Hz}\n        {id=4, hwcId=4, resolution=1264x2780, vsyncRate=144.00 Hz}\n";
    let t = crate::display_oc::parse_mode_table(sf_modes_only, DISPLAY_FIXTURE_1264).unwrap();
    assert_eq!(t.max_hz, 144);
    assert_eq!(t.active_index, Some(4));
}

#[test]
fn test_1c_resolve_kick_plan_target0_auto_144() {
    let t = table_1264();
    assert_eq!(
        crate::display_oc::resolve_kick_plan(&t, 0, 130),
        crate::display_oc::KickPlan::Jump {
            step_idx: 2,
            step_hz: 130,
            target_idx: 4,
            target_hz: 144
        }
    );
}

#[test]
fn test_1c_resolve_kick_plan_step_missing_fallback_120() {
    let mut t = table_1264();
    t.modes.retain(|m| m.hz != 130);
    assert_eq!(
        crate::display_oc::resolve_kick_plan(&t, 0, 130),
        crate::display_oc::KickPlan::Jump {
            step_idx: 0,
            step_hz: 120,
            target_idx: 4,
            target_hz: 144
        }
    );
}

#[test]
fn test_1c_resolve_kick_plan_step_zero_single() {
    let t = table_1264();
    assert_eq!(
        crate::display_oc::resolve_kick_plan(&t, 0, 0),
        crate::display_oc::KickPlan::Single {
            target_idx: 4,
            target_hz: 144
        }
    );
}

#[test]
fn test_1c_resolve_kick_plan_max120_skip() {
    let mut t = table_1264();
    t.modes.retain(|m| m.hz <= 120);
    t.max_hz = 120;
    assert_eq!(
        crate::display_oc::resolve_kick_plan(&t, 0, 130),
        crate::display_oc::KickPlan::Skip("no_oc_mode")
    );
    assert_eq!(
        crate::display_oc::resolve_kick_plan(&t, 144, 130),
        crate::display_oc::KickPlan::Skip("target_not_found")
    );
}

#[test]
fn test_1c_resolve_kick_plan_tolerance_and_degrade() {
    let t = table_1264();
    // ±1.5 容差内命中 141
    assert_eq!(
        crate::display_oc::resolve_kick_plan(&t, 141, 130),
        crate::display_oc::KickPlan::Jump {
            step_idx: 2,
            step_hz: 130,
            target_idx: 3,
            target_hz: 141
        }
    );
    // 超出容差
    assert_eq!(
        crate::display_oc::resolve_kick_plan(&t, 150, 130),
        crate::display_oc::KickPlan::Skip("target_not_found")
    );
    // step 与 target 同档 → 退化 Single
    assert_eq!(
        crate::display_oc::resolve_kick_plan(&t, 141, 141),
        crate::display_oc::KickPlan::Single {
            target_idx: 3,
            target_hz: 141
        }
    );
    // step 130 缺失、120 也缺失 → 退化 Single
    let mut t2 = table_1264();
    t2.modes.retain(|m| m.hz == 141 || m.hz == 144);
    assert_eq!(
        crate::display_oc::resolve_kick_plan(&t2, 144, 130),
        crate::display_oc::KickPlan::Single {
            target_idx: 4,
            target_hz: 144
        }
    );
}

#[test]
fn test_1e_resolve_kick_sequence_staircase() {
    let t = table_1264();
    // 130 -> 144 自动补入中间档 141：130 -> 141 -> 144
    let p_auto = crate::display_oc::resolve_kick_plan(&t, 0, 130);
    assert_eq!(
        crate::display_oc::resolve_kick_sequence(&t, &p_auto),
        vec![(2, 130), (3, 141), (4, 144)]
    );
    // 130 -> 141 中间无档，保持两步
    let p_141 = crate::display_oc::resolve_kick_plan(&t, 141, 130);
    assert_eq!(
        crate::display_oc::resolve_kick_sequence(&t, &p_141),
        vec![(2, 130), (3, 141)]
    );
    // 120 -> 144 逐级爬升 120 -> 124 -> 130 -> 141 -> 144
    let p_120 = crate::display_oc::resolve_kick_plan(&t, 144, 120);
    assert_eq!(
        crate::display_oc::resolve_kick_sequence(&t, &p_120),
        vec![(0, 120), (1, 124), (2, 130), (3, 141), (4, 144)]
    );
    // Single / Skip 保持原行为
    let p_single = crate::display_oc::resolve_kick_plan(&t, 0, 0);
    assert_eq!(
        crate::display_oc::resolve_kick_sequence(&t, &p_single),
        vec![(4, 144)]
    );
    assert!(crate::display_oc::resolve_kick_sequence(&t, &crate::display_oc::KickPlan::Skip("no_oc_mode")).is_empty());
}

#[test]
fn test_1c_parse_sf_latency_hz() {
    use crate::display_oc::parse_sf_latency_hz;
    assert_eq!(parse_sf_latency_hz("8333333\n"), Some(120));
    assert_eq!(parse_sf_latency_hz("7692307\n"), Some(130));
    assert_eq!(parse_sf_latency_hz("6944444\n"), Some(144));
    assert_eq!(parse_sf_latency_hz("  6944444  \n123\n"), Some(144));
    assert_eq!(parse_sf_latency_hz("0\n"), None);
    assert_eq!(parse_sf_latency_hz(""), None);
    assert_eq!(parse_sf_latency_hz("abc\n"), None);
    assert_eq!(parse_sf_latency_hz("-6944444\n"), None);
    assert_eq!(parse_sf_latency_hz("1\n"), None);
    assert_eq!(parse_sf_latency_hz("999999999\n"), None);
}

#[test]
fn test_1c_edge_unlock_trigger() {
    use crate::display_oc::{DisplayOcEdgeState, EdgeAction, Trigger};
    let mut s = DisplayOcEdgeState::new();
    assert_eq!(
        s.on_sample(true, true, 1000, Trigger::Unlock, 800),
        EdgeAction::None
    );
    assert_eq!(
        s.on_sample(true, false, 1000, Trigger::Unlock, 800),
        EdgeAction::Schedule(1800)
    );
    assert_eq!(
        s.on_sample(true, false, 1799, Trigger::Unlock, 800),
        EdgeAction::None
    );
    assert_eq!(
        s.on_sample(true, false, 1800, Trigger::Unlock, 800),
        EdgeAction::Fire
    );
}

#[test]
fn test_1c_edge_aod_direct_fingerprint_unlock() {
    use crate::display_oc::{DisplayOcEdgeState, EdgeAction, Trigger};
    let mut s = DisplayOcEdgeState::new();
    // 首帧息屏（即便调用方为省 getprop 传入 keyguard=false，状态机也应归位 prev_keyguard=true）
    assert_eq!(
        s.on_sample(false, false, 1000, Trigger::Unlock, 800),
        EdgeAction::None
    );
    // 息屏直按屏下指纹秒解锁（跨过亮屏锁屏帧直达桌面）-> 必须触发 Schedule
    assert_eq!(
        s.on_sample(true, false, 1600, Trigger::Unlock, 800),
        EdgeAction::Schedule(2400)
    );
    assert_eq!(
        s.on_sample(true, false, 2400, Trigger::Unlock, 800),
        EdgeAction::Fire
    );
    // 再次息屏 -> 亮屏仅看锁屏不解锁 -> 再次息屏：绝不误触发
    assert_eq!(
        s.on_sample(false, false, 6000, Trigger::Unlock, 800),
        EdgeAction::None
    );
    assert_eq!(
        s.on_sample(true, true, 6600, Trigger::Unlock, 800),
        EdgeAction::None
    );
    assert_eq!(
        s.on_sample(false, false, 7200, Trigger::Unlock, 800),
        EdgeAction::None
    );
}

#[test]
fn test_1c_edge_wake_trigger() {
    use crate::display_oc::{DisplayOcEdgeState, EdgeAction, Trigger};
    let mut s = DisplayOcEdgeState::new();
    assert_eq!(
        s.on_sample(true, true, 100, Trigger::Wake, 800),
        EdgeAction::None
    );
    assert_eq!(
        s.on_sample(false, true, 200, Trigger::Wake, 800),
        EdgeAction::None
    );
    assert_eq!(
        s.on_sample(true, true, 300, Trigger::Wake, 800),
        EdgeAction::Schedule(1100)
    );
    assert_eq!(
        s.on_sample(true, true, 1100, Trigger::Wake, 800),
        EdgeAction::Fire
    );
}

#[test]
fn test_1c_edge_screen_off_cancel() {
    use crate::display_oc::{DisplayOcEdgeState, EdgeAction, Trigger};
    let mut s = DisplayOcEdgeState::new();
    assert_eq!(
        s.on_sample(true, true, 0, Trigger::Unlock, 800),
        EdgeAction::None
    );
    assert_eq!(
        s.on_sample(true, false, 1000, Trigger::Unlock, 800),
        EdgeAction::Schedule(1800)
    );
    // 延迟 800ms 内息屏 → 立即取消
    assert_eq!(
        s.on_sample(false, true, 1200, Trigger::Unlock, 800),
        EdgeAction::Cancel
    );
    assert_eq!(
        s.on_sample(true, true, 1500, Trigger::Unlock, 800),
        EdgeAction::None
    );
    assert_eq!(
        s.on_sample(true, false, 1900, Trigger::Unlock, 800),
        EdgeAction::Schedule(2700)
    );
    assert_eq!(
        s.on_sample(true, false, 2700, Trigger::Unlock, 800),
        EdgeAction::Fire
    );
}

#[test]
fn test_1c_edge_screen_state_3_4_jitter() {
    use crate::display_oc::{
        parse_keyguard, parse_screen_state, DisplayOcEdgeState, EdgeAction, Trigger,
    };
    // screen_state 3/4 统一判 false
    assert!(!parse_screen_state("3"));
    assert!(!parse_screen_state("4"));
    assert!(!parse_screen_state(""));
    assert!(parse_screen_state("2"));
    assert!(!parse_keyguard("false"));
    assert!(!parse_keyguard("0"));
    assert!(parse_keyguard("true"));
    assert!(parse_keyguard(""));
    // wake 模式：3↔4 抖动不产生 false→true 边沿
    let mut s = DisplayOcEdgeState::new();
    assert_eq!(
        s.on_sample(false, true, 0, Trigger::Wake, 800),
        EdgeAction::None
    );
    assert_eq!(
        s.on_sample(false, true, 600, Trigger::Wake, 800),
        EdgeAction::None
    );
    assert_eq!(
        s.on_sample(true, true, 1200, Trigger::Wake, 800),
        EdgeAction::Schedule(2000)
    );
    assert_eq!(
        s.on_sample(true, true, 2000, Trigger::Wake, 800),
        EdgeAction::Fire
    );
    // unlock 模式：息屏期间 keyguard 翻转不触发
    let mut s2 = DisplayOcEdgeState::new();
    assert_eq!(
        s2.on_sample(true, true, 0, Trigger::Unlock, 800),
        EdgeAction::None
    );
    assert_eq!(
        s2.on_sample(false, true, 100, Trigger::Unlock, 800),
        EdgeAction::None
    );
    assert_eq!(
        s2.on_sample(false, false, 700, Trigger::Unlock, 800),
        EdgeAction::None
    );
}

#[test]
fn test_1c_edge_debounce_2500ms() {
    use crate::display_oc::{DisplayOcEdgeState, EdgeAction, Trigger};
    let mut s = DisplayOcEdgeState::new();
    assert_eq!(
        s.on_sample(true, true, 0, Trigger::Unlock, 800),
        EdgeAction::None
    );
    assert_eq!(
        s.on_sample(true, false, 1000, Trigger::Unlock, 800),
        EdgeAction::Schedule(1800)
    );
    assert_eq!(
        s.on_sample(true, false, 1800, Trigger::Unlock, 800),
        EdgeAction::Fire
    );
    // 距上次 Fire 不足 2500ms → 丢弃
    assert_eq!(
        s.on_sample(true, true, 2000, Trigger::Unlock, 800),
        EdgeAction::None
    );
    assert_eq!(
        s.on_sample(true, false, 2500, Trigger::Unlock, 800),
        EdgeAction::Schedule(3300)
    );
    assert_eq!(
        s.on_sample(true, false, 3300, Trigger::Unlock, 800),
        EdgeAction::Cancel
    );
    // 超过防抖窗口后可再次触发
    assert_eq!(
        s.on_sample(true, true, 5000, Trigger::Unlock, 800),
        EdgeAction::None
    );
    assert_eq!(
        s.on_sample(true, false, 5100, Trigger::Unlock, 800),
        EdgeAction::Schedule(5900)
    );
    assert_eq!(
        s.on_sample(true, false, 5900, Trigger::Unlock, 800),
        EdgeAction::Fire
    );
}

#[test]
fn test_1c_edge_first_sample_no_trigger() {
    use crate::display_oc::{DisplayOcEdgeState, EdgeAction, Trigger};
    let mut s = DisplayOcEdgeState::new();
    assert_eq!(
        s.on_sample(true, false, 0, Trigger::Unlock, 800),
        EdgeAction::None
    );
    let mut s2 = DisplayOcEdgeState::new();
    assert_eq!(
        s2.on_sample(true, false, 0, Trigger::Wake, 800),
        EdgeAction::None
    );
}

#[test]
fn test_1c_source_safety_assertions() {
    let src = include_str!("display_oc.rs");
    assert!(src
        .lines()
        .next()
        .unwrap()
        .contains("SPDX-License-Identifier: GPL-2.0-only"));
    assert!(!src.contains("dump_info"), "display_oc.rs must never read dump_info");
    let code: String = src
        .lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !code.contains("-1"),
        "display_oc.rs must never pass a negative mode index"
    );
    assert!(code.contains("\"1035\""));
    assert!(code.contains("\"i32\""));
    assert!(code.contains("&idx.to_string()"));
}

#[test]
fn test_1c_kick_once_dry_run_writes_state_without_exec() {
    let (base, mut env) = make_temp_env("c1_kick_dry");
    env.dry_run = true;
    let cfg = Config::default();
    let out = crate::display_oc::kick_once(&env, &cfg);
    assert_eq!(out.result, "skip");
    assert_eq!(out.code, "skip:dry_run");
    assert_eq!(out.exit_code(), 0);
    let st = crate::display_oc::read_state(&env);
    assert_eq!(st.last_result, "skip:dry_run");
    assert_eq!(st.kick_count, 0);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_1c_classify_kick_verify_and_outcome() {
    use crate::display_oc::{classify_kick_verify, KickOutcome};
    assert_eq!(classify_kick_verify(144, 144), "ok");
    assert_eq!(classify_kick_verify(144, 143), "ok");
    assert_eq!(classify_kick_verify(144, 120), "warn:verify_mismatch");
    assert_eq!(classify_kick_verify(144, 0), "warn:verify_mismatch");
    let warn = KickOutcome {
        result: "ok",
        code: "warn:verify_mismatch".into(),
        mode: "jump",
        target_hz: 144,
        step_hz: 130,
        active_hz: 120,
        detail: "active=120 target=144".into(),
    };
    assert_eq!(warn.exit_code(), 0);
    let kv = warn.to_kv();
    assert!(kv.contains("RESULT=ok\n"));
    assert!(kv.contains("CODE=warn:verify_mismatch\n"));
    assert!(kv.contains("DETAIL=active=120 target=144\n"));
    let err = KickOutcome {
        result: "error",
        code: "err:sf_call_failed".into(),
        mode: "single",
        target_hz: 144,
        step_hz: 0,
        active_hz: 0,
        detail: "x".into(),
    };
    assert_eq!(err.exit_code(), 1);
}

#[test]
fn test_1c_config_defaults_emit_and_template() {
    let cfg = Config::default_for(&DevicePolicy::op13_baseline());
    assert_eq!(cfg.display_oc_restore_enable, 0);
    assert_eq!(cfg.display_oc_target_hz, 0);
    assert_eq!(cfg.display_oc_step_hz, 130);
    assert_eq!(cfg.display_oc_trigger, "unlock");
    assert_eq!(cfg.display_oc_delay_ms, 800);
    assert_eq!(cfg.display_oc_step_gap_ms, 200);
    let kv = cfg.emit_cfg_kv();
    for line in [
        "CFG_DISPLAY_OC_RESTORE_ENABLE=0\n",
        "CFG_DISPLAY_OC_TARGET_HZ=0\n",
        "CFG_DISPLAY_OC_STEP_HZ=130\n",
        "CFG_DISPLAY_OC_DELAY_MS=800\n",
        "CFG_DISPLAY_OC_STEP_GAP_MS=200\n",
        "CFG_DISPLAY_OC_TRIGGER=unlock\n",
    ] {
        assert!(kv.contains(line), "missing {} in {}", line, kv);
    }
    let tmpl = crate::config::render_default_conf_for_policy(&DevicePolicy::op13_baseline());
    for k in [
        "DISPLAY_OC_RESTORE_ENABLE=0",
        "DISPLAY_OC_TARGET_HZ=0",
        "DISPLAY_OC_STEP_HZ=130",
        "DISPLAY_OC_TRIGGER=unlock",
        "DISPLAY_OC_DELAY_MS=800",
        "DISPLAY_OC_STEP_GAP_MS=200",
    ] {
        assert!(tmpl.contains(k), "missing {} in template", k);
    }
}

#[test]
fn test_1c_config_validate_bounds() {
    let base = Config::default();
    assert!(base.validate().is_ok());
    let check = |mutate: &dyn Fn(&mut Config), key: &str| {
        let mut c = Config::default();
        mutate(&mut c);
        let e = c.validate().unwrap_err();
        assert_eq!(e.code, "invalid_value");
        assert_eq!(e.detail, key);
    };
    check(&|c| c.display_oc_restore_enable = 2, "DISPLAY_OC_RESTORE_ENABLE");
    check(&|c| c.display_oc_target_hz = 59, "DISPLAY_OC_TARGET_HZ");
    check(&|c| c.display_oc_target_hz = 241, "DISPLAY_OC_TARGET_HZ");
    check(&|c| c.display_oc_step_hz = 59, "DISPLAY_OC_STEP_HZ");
    check(&|c| c.display_oc_step_hz = 241, "DISPLAY_OC_STEP_HZ");
    check(&|c| c.display_oc_trigger = "foo".into(), "DISPLAY_OC_TRIGGER");
    check(&|c| c.display_oc_delay_ms = 199, "DISPLAY_OC_DELAY_MS");
    check(&|c| c.display_oc_delay_ms = 3001, "DISPLAY_OC_DELAY_MS");
    check(&|c| c.display_oc_step_gap_ms = 49, "DISPLAY_OC_STEP_GAP_MS");
    check(&|c| c.display_oc_step_gap_ms = 1001, "DISPLAY_OC_STEP_GAP_MS");
    let ok = Config {
        display_oc_restore_enable: 1,
        display_oc_target_hz: 240,
        display_oc_step_hz: 60,
        display_oc_trigger: "wake".into(),
        display_oc_delay_ms: 200,
        display_oc_step_gap_ms: 1000,
        ..Config::default()
    };
    assert!(ok.validate().is_ok());
    let ok2 = Config {
        display_oc_target_hz: 60,
        display_oc_step_hz: 240,
        display_oc_delay_ms: 3000,
        display_oc_step_gap_ms: 50,
        ..Config::default()
    };
    assert!(ok2.validate().is_ok());
}

#[test]
fn test_1c_config_sanitize_and_parse() {
    let content = "DISPLAY_OC_RESTORE_ENABLE=9\nDISPLAY_OC_TARGET_HZ=999\nDISPLAY_OC_STEP_HZ=1\nDISPLAY_OC_TRIGGER=bogus\nDISPLAY_OC_DELAY_MS=10\nDISPLAY_OC_STEP_GAP_MS=9999\n";
    let cfg = Config::parse_str_for(content, &DevicePolicy::op13_baseline());
    assert_eq!(cfg.display_oc_restore_enable, 0);
    assert_eq!(cfg.display_oc_target_hz, 0);
    assert_eq!(cfg.display_oc_step_hz, 130);
    assert_eq!(cfg.display_oc_trigger, "unlock");
    assert_eq!(cfg.display_oc_delay_ms, 800);
    assert_eq!(cfg.display_oc_step_gap_ms, 200);
    let cfg2 = Config::parse_str_for(
        "DISPLAY_OC_RESTORE_ENABLE=1\nDISPLAY_OC_TARGET_HZ=141\nDISPLAY_OC_STEP_HZ=0\nDISPLAY_OC_TRIGGER=wake\nDISPLAY_OC_DELAY_MS=500\nDISPLAY_OC_STEP_GAP_MS=100\n",
        &DevicePolicy::op13_baseline(),
    );
    assert_eq!(cfg2.display_oc_restore_enable, 1);
    assert_eq!(cfg2.display_oc_target_hz, 141);
    assert_eq!(cfg2.display_oc_step_hz, 0);
    assert_eq!(cfg2.display_oc_trigger, "wake");
    assert_eq!(cfg2.display_oc_delay_ms, 500);
    assert_eq!(cfg2.display_oc_step_gap_ms, 100);
}

#[test]
fn test_1c_zram_lz4kds_detect_variants() {
    use crate::zram::{detect_lz4kds_at, lz4kds_conflict};
    let base = mht_1c_tmp("zram_detect");
    let modules = base.join("modules");
    let zroot = base.join("zram0");
    let self_mod = base.join("self");
    fs::create_dir_all(&modules).unwrap();
    fs::create_dir_all(&zroot).unwrap();
    fs::create_dir_all(&self_mod).unwrap();

    // 原厂 lz4kd（无 s）绝不误报
    fs::write(zroot.join("comp_algorithm"), "lzo-rle lz4 lz4kd [zstd]\n").unwrap();
    let st = detect_lz4kds_at(&modules, &zroot, &self_mod);
    assert!(!st.algo_present);
    assert!(!st.detected);
    assert!(!lz4kds_conflict(&st, 1));

    // lz4kds（带 s）→ 算法识别，但仅算法不算冲突
    fs::write(zroot.join("comp_algorithm"), "lz4 lz4kds [zstd]\n").unwrap();
    let st = detect_lz4kds_at(&modules, &zroot, &self_mod);
    assert!(st.algo_present);
    assert!(st.detected);
    assert!(!lz4kds_conflict(&st, 1));

    // 模块目录活跃
    fs::write(zroot.join("comp_algorithm"), "[zstd]\n").unwrap();
    let mdir = modules.join("lz4kds");
    fs::create_dir_all(&mdir).unwrap();
    let st = detect_lz4kds_at(&modules, &zroot, &self_mod);
    assert!(st.module_active);
    assert_eq!(st.external_module_id.as_deref(), Some("lz4kds"));
    assert!(st.detected);
    assert!(lz4kds_conflict(&st, 1));
    assert!(!lz4kds_conflict(&st, 0));

    // disable / remove → 非活跃
    fs::write(mdir.join("disable"), "").unwrap();
    assert!(!detect_lz4kds_at(&modules, &zroot, &self_mod).module_active);
    fs::remove_file(mdir.join("disable")).unwrap();
    fs::write(mdir.join("remove"), "").unwrap();
    assert!(!detect_lz4kds_at(&modules, &zroot, &self_mod).module_active);
    fs::remove_file(mdir.join("remove")).unwrap();

    // sddc_stat → 接管痕迹，算冲突
    fs::write(zroot.join("sddc_stat"), "x\n").unwrap();
    let st = detect_lz4kds_at(&modules, &zroot, &self_mod);
    assert!(st.sddc_present);
    assert!(st.detected);
    assert!(lz4kds_conflict(&st, 1));
    assert!(!lz4kds_conflict(&st, 0));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_1c_zram_apply_guarded_defers() {
    use crate::zram::{apply_guarded_at, APPLY_RC_DEFERRED_LZ4KDS};
    let base = mht_1c_tmp("zram_guarded");
    let modules = base.join("modules");
    let zroot = base.join("zram0");
    let self_mod = base.join("self");
    fs::create_dir_all(modules.join("lz4kds")).unwrap();
    fs::create_dir_all(&zroot).unwrap();
    fs::create_dir_all(&self_mod).unwrap();
    fs::write(zroot.join("disksize"), "1234\n").unwrap();
    fs::write(zroot.join("comp_algorithm"), "[zstd] lz4\n").unwrap();
    let (env_base, mut env) = make_temp_env("c1_guarded");
    env.dry_run = true;
    let cfg = Config {
        zram_enable: 1,
        zram_algo: "zstd".to_string(),
        zram_size_mb: 4096,
        ..Config::default()
    };
    let dev = std::path::Path::new("/dev/block/zram0");
    let rc = apply_guarded_at(&env, &cfg, &zroot, dev, &modules, &self_mod);
    assert_eq!(rc, APPLY_RC_DEFERRED_LZ4KDS);
    assert_eq!(fs::read_to_string(zroot.join("disksize")).unwrap().trim(), "1234");
    // 关闭开关 → 0，不触碰
    let mut off = cfg.clone();
    off.zram_enable = 0;
    assert_eq!(apply_guarded_at(&env, &off, &zroot, dev, &modules, &self_mod), 0);
    // 无独立模块 → 透传 apply
    let modules2 = base.join("modules2");
    fs::create_dir_all(&modules2).unwrap();
    let rc = apply_guarded_at(&env, &cfg, &zroot, dev, &modules2, &self_mod);
    assert_eq!(rc, 0);
    assert_eq!(fs::read_to_string(zroot.join("disksize")).unwrap().trim(), "4096M");
    let _ = fs::remove_dir_all(&base);
    let _ = fs::remove_dir_all(&env_base);
}

#[test]
fn test_1c_state_roundtrip_and_merge_preserves_history() {
    let (base, env) = make_temp_env("c1_state");
    let mut st = crate::display_oc::DisplayOcState {
        max_hz: 120,
        active_hz: 120,
        supported_hz: vec![60, 120],
        target_hz: 144,
        last_result: "ok".to_string(),
        last_ts: "2026-12-28 14:00:00".to_string(),
        kick_count: 5,
        pid: 4242,
    };
    assert!(crate::display_oc::write_state(&env, &st));
    assert_eq!(crate::display_oc::read_state(&env), st);
    let t = table_1264();
    crate::display_oc::merge_table_into_state(&mut st, &t);
    assert_eq!(st.max_hz, 144);
    assert_eq!(st.active_hz, 144);
    assert_eq!(st.supported_hz, vec![60, 90, 120, 124, 130, 141, 144]);
    assert_eq!(st.kick_count, 5);
    assert_eq!(st.last_result, "ok");
    assert_eq!(st.last_ts, "2026-12-28 14:00:00");
    assert_eq!(st.pid, 4242);
    assert_eq!(st.target_hz, 144);
    assert!(crate::display_oc::write_state(&env, &st));
    assert_eq!(crate::display_oc::read_state(&env), st);
    // cfg!(test) 下 probe_and_cache 不执行外部命令、不覆盖状态
    assert!(crate::display_oc::probe_and_cache(&env).is_none());
    assert_eq!(crate::display_oc::read_state(&env), st);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_1c_webui_display_oc_kick_and_probe_registered() {
    let (base, env) = make_temp_env("c1_cmds");
    let (rc, out) = dispatch_webui(&env, &["display_oc_kick".into()]);
    assert_eq!(rc, 0);
    for k in [
        "RESULT=",
        "CODE=",
        "MODE=",
        "TARGET_HZ=",
        "STEP_HZ=",
        "ACTIVE_HZ=",
        "DETAIL=",
    ] {
        assert!(out.contains(k), "missing {} in {}", k, out);
    }
    assert!(out.contains("RESULT=skip"));
    assert!(out.contains("CODE=skip:dry_run"));
    let (rc, out) = dispatch_webui(&env, &["display_oc_probe".into()]);
    assert_eq!(rc, 0);
    assert!(out.contains("RESULT=skip"));
    assert!(out.contains("CODE=skip:probe_unavailable"));
    assert!(out.contains("DISPLAY_MAX_HZ=0"));
    assert!(out.contains("DISPLAY_ACTIVE_HZ=0"));
    assert!(out.contains("DISPLAY_SUPPORTED_HZ="));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_1c_status_contract_new_keys_no_duplicates() {
    let (base, env) = make_temp_env("c1_status");
    let (rc, out) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    let mut seen = std::collections::HashSet::new();
    let mut dup = Vec::new();
    let mut kv = std::collections::HashMap::new();
    for line in out.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if !seen.insert(k.to_string()) {
                dup.push(k.to_string());
            }
            kv.insert(k, v);
        }
    }
    assert!(dup.is_empty(), "duplicate keys: {:?}", dup);
    for (k, v) in [
        ("CFG_DISPLAY_OC_RESTORE_ENABLE", "0"),
        ("CFG_DISPLAY_OC_TARGET_HZ", "0"),
        ("CFG_DISPLAY_OC_STEP_HZ", "130"),
        ("CFG_DISPLAY_OC_TRIGGER", "unlock"),
        ("CFG_DISPLAY_OC_DELAY_MS", "800"),
        ("CFG_DISPLAY_OC_STEP_GAP_MS", "200"),
        ("DISPLAY_MAX_HZ", "0"),
        ("DISPLAY_ACTIVE_HZ", "0"),
        ("DISPLAY_SUPPORTED_HZ", ""),
        ("DISPLAY_OC_RUNNING", "0"),
        ("DISPLAY_OC_PID", "0"),
        ("DISPLAY_OC_LAST_RESULT", ""),
        ("DISPLAY_OC_LAST_TS", ""),
        ("DISPLAY_OC_KICK_COUNT", "0"),
    ] {
        assert_eq!(kv.get(k).copied(), Some(v), "key {} mismatch", k);
    }
    for k in ["ZRAM_LZ4KDS_DETECTED", "ZRAM_LZ4KDS_CONFLICT"] {
        let v = kv.get(k).copied().unwrap_or("");
        assert!(v == "0" || v == "1", "key {} invalid value {:?}", k, v);
    }
    let _ = fs::remove_dir_all(&base);
}

// ==================== V3.1.0 2E-1：内置 LZ4KDS 零侵入后端单测 ====================

fn zram_lz4kds_gate_ok() -> crate::zram_lz4kds::PreinitGateContext {
    crate::zram_lz4kds::PreinitGateContext {
        device_model: "PKR110".to_string(),
        ksu_dir_exists: true,
        ksud_executable: true,
        late_load: false,
        arch: "aarch64".to_string(),
        page_size: 4096,
        kernel_release: "6.6.118-android15-8-g9bc34d5b0c79-abogki537459655-4k".to_string(),
        vendor_zsmalloc_exists: true,
        vendor_zsmalloc_exports_ok: true,
        ko_variant: Some(crate::zram_lz4kds::KoVariant::C17),
        ko_asset_exists: true,
        metadata_avail_kb: Some(10240),
        external_module_id: None,
    }
}

#[test]
fn test_2e1_preinit_gate_all_branches() {
    use crate::zram_lz4kds::check_preinit_gate;
    let ok = zram_lz4kds_gate_ok();
    assert_eq!(check_preinit_gate(&ok), Ok(()));

    let mut c = ok.clone();
    c.arch = "arm64".to_string();
    assert_eq!(check_preinit_gate(&c), Ok(()));

    let mut c = ok.clone();
    c.ksu_dir_exists = false;
    assert_eq!(check_preinit_gate(&c), Err("not_ksu".to_string()));

    let mut c = ok.clone();
    c.ksud_executable = false;
    assert_eq!(check_preinit_gate(&c), Err("not_ksu".to_string()));

    let mut c = ok.clone();
    c.late_load = true;
    assert_eq!(check_preinit_gate(&c), Err("ksu_late_load".to_string()));

    let mut c = ok.clone();
    c.arch = "x86_64".to_string();
    assert_eq!(check_preinit_gate(&c), Err("bad_arch".to_string()));

    let mut c = ok.clone();
    c.page_size = 16384;
    assert_eq!(check_preinit_gate(&c), Err("bad_pagesize".to_string()));

    let mut c = ok.clone();
    c.kernel_release = "6.6.118-android15-16-gabc-4k".to_string();
    assert_eq!(check_preinit_gate(&c), Err("kmi_mismatch".to_string()));

    let mut c = ok.clone();
    c.kernel_release = "6.6.118-android15-8".to_string();
    assert_eq!(check_preinit_gate(&c), Err("kmi_mismatch".to_string()));

    let mut c = ok.clone();
    c.ko_variant = None;
    assert_eq!(
        check_preinit_gate(&c),
        Err("export_crc_mismatch".to_string())
    );

    let mut c = ok.clone();
    c.vendor_zsmalloc_exists = false;
    assert_eq!(
        check_preinit_gate(&c),
        Err("vendor_zsmalloc_missing".to_string())
    );

    let mut c = ok.clone();
    c.vendor_zsmalloc_exports_ok = false;
    assert_eq!(
        check_preinit_gate(&c),
        Err("export_crc_mismatch".to_string())
    );

    let mut c = ok.clone();
    c.ko_asset_exists = false;
    assert_eq!(check_preinit_gate(&c), Err("ko_asset_missing".to_string()));

    let mut c = ok.clone();
    c.metadata_avail_kb = None;
    assert_eq!(check_preinit_gate(&c), Err("metadata_low_space".to_string()));

    let mut c = ok.clone();
    c.metadata_avail_kb = Some(10239);
    assert_eq!(check_preinit_gate(&c), Err("metadata_low_space".to_string()));

    let mut c = ok.clone();
    c.external_module_id = Some("lz4kds".to_string());
    assert_eq!(
        check_preinit_gate(&c),
        Err("external_conflict:lz4kds".to_string())
    );
}

#[test]
fn test_2e1_default_size_mb_from_meminfo() {
    use crate::zram_lz4kds::default_size_mb_from_meminfo;
    let f = |kb: i64| {
        default_size_mb_from_meminfo(&format!(
            "MemTotal:       {} kB\nMemFree: 1 kB\n",
            kb
        ))
    };
    assert_eq!(f(24_000_000), 24576);
    assert_eq!(f(16_000_000), 16384);
    assert_eq!(f(12_000_000), 12288);
    assert_eq!(f(8_000_000), 8192);
    assert_eq!(f(4_000_000), 0);
    // 严格大于边界：恰好等于阈值落到下一档
    assert_eq!(f(20_971_520), 16384);
    assert_eq!(f(13_631_488), 12288);
    assert_eq!(f(9_437_184), 8192);
    assert_eq!(f(6_291_456), 0);
    assert_eq!(default_size_mb_from_meminfo("MemTotal: abc kB\n"), 0);
    assert_eq!(default_size_mb_from_meminfo("MemFree: 1 kB\n"), 0);
    assert_eq!(default_size_mb_from_meminfo(""), 0);
}

#[test]
fn test_2e1_preinit_conf_render_parse_and_injection() {
    use crate::zram_lz4kds::{
        parse_preinit_conf, render_preinit_conf, valid_algo, valid_size_mb, VALID_ALGOS,
    };
    let conf = render_preinit_conf(16384, "lz4kds").unwrap();
    assert_eq!(
        conf,
        "# SPDX-License-Identifier: GPL-2.0-only\n# Managed by menghua_tempo (reuse stock zsmalloc, Fail-Closed fallback to vendor.modprobe)\ninsmod /vendor_dlkm/lib/modules/oplus_bsp_zsmalloc.ko\ninsmod oplus_bsp_hybridswap_zram.ko zram_size_mb=16384 zram_algo=lz4kds\n"
    );
    let zero = render_preinit_conf(0, "lz4kds").unwrap();
    assert!(zero.contains("insmod oplus_bsp_hybridswap_zram.ko zram_algo=lz4kds\n"));
    assert!(!zero.contains("zram_size_mb="));
    for algo in VALID_ALGOS {
        assert!(valid_algo(algo));
        let rendered = render_preinit_conf(8192, algo).unwrap();
        assert_eq!(
            parse_preinit_conf(&rendered),
            Some((8192, (*algo).to_string()))
        );
    }
    assert_eq!(parse_preinit_conf(&conf), Some((16384, "lz4kds".to_string())));
    assert_eq!(parse_preinit_conf(&zero), Some((0, "lz4kds".to_string())));

    for bad in [
        "lz4kds\ninsmod /evil.ko",
        "lz4kds;rm",
        "lz4 kds",
        "",
        "LZ4KDS",
        "lz4kds\0",
    ] {
        assert!(!valid_algo(bad), "bad algo accepted: {:?}", bad);
        assert!(render_preinit_conf(16384, bad).is_none());
    }
    assert!(!valid_size_mb(511));
    assert!(!valid_size_mb(65537));
    assert!(!valid_size_mb(-1));
    assert!(valid_size_mb(512));
    // V3.3.0 4F：ZRAM 容量统一收口为 0 或 512..=32768 MB。
    assert!(valid_size_mb(32768));
    assert!(!valid_size_mb(65536));
    assert!(!valid_size_mb(32769));
    assert!(render_preinit_conf(511, "lz4kds").is_none());

    let injected = "insmod /vendor_dlkm/lib/modules/oplus_bsp_zsmalloc.ko\ninsmod oplus_bsp_hybridswap_zram.ko zram_algo=lz4kds\ninsmod /evil.ko\n";
    assert_eq!(parse_preinit_conf(injected), None);
    assert_eq!(
        parse_preinit_conf(
            "insmod oplus_bsp_hybridswap_zram.ko zram_algo=lz4kds extra=1\n"
        ),
        None
    );
    assert_eq!(
        parse_preinit_conf(
            "insmod oplus_bsp_hybridswap_zram.ko zram_size_mb=511 zram_algo=lz4kds\n"
        ),
        None
    );
    assert_eq!(
        parse_preinit_conf("insmod oplus_bsp_hybridswap_zram.ko zram_algo=evil\n"),
        None
    );
    assert_eq!(parse_preinit_conf("hello world\n"), None);
    assert_eq!(parse_preinit_conf(""), None);
}

#[test]
fn test_2e1_enable_disable_and_metadata_cleanup() {
    use crate::zram_lz4kds::{
        cleanup_at, disable_builtin_preinit, enable_builtin_preinit_with, render_preinit_conf,
    };
    use std::os::unix::fs::PermissionsExt;
    let (base, env) = make_temp_env("2e1_enable");
    let ko_asset = env
        .mod_dir
        .join("lib/zram/oplus_bsp_hybridswap_zram.ko");
    fs::create_dir_all(ko_asset.parent().unwrap()).unwrap();
    fs::write(&ko_asset, b"KO").unwrap();

    let gate = zram_lz4kds_gate_ok();
    assert_eq!(
        enable_builtin_preinit_with(&env, &gate, 16384, "lz4kds"),
        Ok(())
    );
    let preinit = env.mod_dir.join("preinit");
    assert!(preinit.is_dir());
    assert_eq!(
        fs::metadata(&preinit).unwrap().permissions().mode() & 0o777,
        0o755
    );
    let ko_dst = preinit.join("oplus_bsp_hybridswap_zram.ko");
    let conf = preinit.join("preinit.conf");
    assert_eq!(fs::read(&ko_dst).unwrap(), b"KO");
    assert_eq!(
        fs::metadata(&ko_dst).unwrap().permissions().mode() & 0o777,
        0o644
    );
    assert_eq!(
        fs::metadata(&conf).unwrap().permissions().mode() & 0o777,
        0o644
    );
    assert_eq!(
        fs::read_to_string(&conf).unwrap(),
        render_preinit_conf(16384, "lz4kds").unwrap()
    );

    // 非法参数：拒绝
    assert_eq!(
        enable_builtin_preinit_with(&env, &gate, 16384, "evil"),
        Err("invalid_arg".to_string())
    );
    // 门禁失败：不创建 preinit
    let base2 = mht_1c_tmp("zram_2e1_gate_fail");
    let env2 = SysEnv {
        mod_dir: base2.clone(),
        ..env.clone()
    };
    let mut bad = gate.clone();
    bad.metadata_avail_kb = Some(1023);
    assert_eq!(
        enable_builtin_preinit_with(&env2, &bad, 16384, "lz4kds"),
        Err("metadata_low_space".to_string())
    );
    assert!(!base2.join("preinit").exists());
    let _ = fs::remove_dir_all(&base2);

    // 3 个 metadata 目录清理 + 保留 lib/zram 资产
    let meta = base.join("meta");
    let roots: Vec<PathBuf> = ["vold", "watchdog", ""]
        .iter()
        .map(|sub| {
            let r = if sub.is_empty() {
                meta.join("ksu/preinit/menghua_ace5pro")
            } else {
                meta.join(sub).join("ksu/preinit/menghua_ace5pro")
            };
            fs::create_dir_all(&r).unwrap();
            fs::write(r.join("preinit.conf"), "x").unwrap();
            r
        })
        .collect();
    cleanup_at(&preinit, &roots, &base.join("ksud"), false).unwrap();
    assert!(!preinit.exists());
    for r in &roots {
        assert!(!r.exists());
    }
    assert!(ko_asset.is_file(), "lib/zram asset must be preserved");

    // disable（本机真实 /metadata 不存在，安全 no-op）
    assert_eq!(disable_builtin_preinit(&env), Ok(()));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2e1_external_whitelist_priority_and_builtin_letgo() {
    use crate::zram::{
        apply_guarded_at, detect_lz4kds_at, lz4kds_conflict, APPLY_RC_DEFERRED_LZ4KDS,
    };
    let base = mht_1c_tmp("zram_2e1_ext");
    let modules = base.join("modules");
    let zroot = base.join("zram0");
    let self_mod = base.join("self");
    fs::create_dir_all(&modules).unwrap();
    fs::create_dir_all(&zroot).unwrap();
    fs::create_dir_all(&self_mod).unwrap();
    for id in [
        "ace5pro_lz4kds",
        "lz4kds",
        "lz4kds_sidecar",
        "op13_zram_extend",
    ] {
        fs::create_dir_all(modules.join(id)).unwrap();
    }
    let st = detect_lz4kds_at(&modules, &zroot, &self_mod);
    assert_eq!(st.external_module_id.as_deref(), Some("ace5pro_lz4kds"));
    assert!(st.module_active);
    fs::write(modules.join("ace5pro_lz4kds/disable"), "").unwrap();
    assert_eq!(
        detect_lz4kds_at(&modules, &zroot, &self_mod)
            .external_module_id
            .as_deref(),
        Some("lz4kds")
    );
    fs::remove_file(modules.join("ace5pro_lz4kds/disable")).unwrap();
    fs::write(modules.join("ace5pro_lz4kds/remove"), "").unwrap();
    assert_eq!(
        detect_lz4kds_at(&modules, &zroot, &self_mod)
            .external_module_id
            .as_deref(),
        Some("lz4kds")
    );
    for id in ["lz4kds", "lz4kds_sidecar", "op13_zram_extend"] {
        fs::remove_dir_all(modules.join(id)).unwrap();
    }
    assert_eq!(
        detect_lz4kds_at(&modules, &zroot, &self_mod).external_module_id,
        None
    );

    // 内置 preinit 开启
    let modules2 = base.join("modules2");
    fs::create_dir_all(&modules2).unwrap();
    let self2 = base.join("self2");
    fs::create_dir_all(self2.join("preinit")).unwrap();
    fs::write(self2.join("preinit/preinit.conf"), "x").unwrap();
    fs::write(self2.join("preinit/oplus_bsp_hybridswap_zram.ko"), "KO").unwrap();
    let st = detect_lz4kds_at(&modules2, &zroot, &self2);
    assert!(st.builtin_preinit_enabled);
    assert!(st.detected);
    assert!(!st.module_active);

    // 内置 preinit 开启后，即使有 sddc 痕迹也不再判冲突
    fs::write(zroot.join("sddc_stat"), "enabled: 1\n").unwrap();
    let st = detect_lz4kds_at(&modules2, &zroot, &self2);
    assert!(!lz4kds_conflict(&st, 1));
    // 外部模块活跃时仍冲突
    let st = detect_lz4kds_at(&modules, &zroot, &self_mod);
    assert!(lz4kds_conflict(&st, 1));

    // 让渡：内置 preinit 开启 → rc=7
    let (env_base, mut env) = make_temp_env("2e1_letgo");
    env.dry_run = true;
    let cfg = Config {
        zram_enable: 1,
        zram_algo: "zstd".to_string(),
        zram_size_mb: 4096,
        ..Config::default()
    };
    let dev = std::path::Path::new("/dev/block/zram0");
    fs::write(zroot.join("comp_algorithm"), "[zstd]\n").unwrap();
    let rc = apply_guarded_at(&env, &cfg, &zroot, dev, &modules2, &self2);
    assert_eq!(rc, APPLY_RC_DEFERRED_LZ4KDS);
    let _ = fs::remove_dir_all(&base);
    let _ = fs::remove_dir_all(&env_base);
}

#[test]
fn test_2e1_sddc_and_mm_stat_parse() {
    use crate::zram_lz4kds::{parse_mm_stat, parse_sddc_stat};
    let sddc = "enabled: 1\nqueued: 717956\ncoalesced: 0\nineligible: 0\nobserved: 717956\nindexed: 318033\nrefs: 36442\nref_bytes: 71171623\naliases: 157958\ndeltas: 54946\ndelta_bytes: 40058254\nalias_attempts: 309710\nalias_hits: 298296\ndelta_attempts: 110466\ndelta_hits: 101627\nsaved_bytes: 462895117\nsaved_bytes_total: 865354793\nconversion_failures: 0\ndecode_failures: 0\n";
    let st = parse_sddc_stat(sddc).unwrap();
    assert_eq!(st.enabled, 1);
    assert_eq!(st.aliases, 157958);
    assert_eq!(st.deltas, 54946);
    assert_eq!(st.saved_bytes, 462895117);
    assert_eq!(st.saved_bytes_total, 865354793);
    assert_eq!(st.conversion_failures, 0);
    assert_eq!(st.decode_failures, 0);
    assert!(parse_sddc_stat("garbage\n").is_none());
    assert!(parse_sddc_stat("enabled: abc\n").is_none());
    assert!(parse_sddc_stat("").is_none());
    assert!(parse_sddc_stat("enabled: 1\n").is_some());

    let mm = parse_mm_stat("123 45 67 1 2 3\n").unwrap();
    assert_eq!(
        (mm.orig_data_size, mm.compr_data_size, mm.mem_used_total),
        (123, 45, 67)
    );
    assert!(parse_mm_stat("123 45\n").is_none());
    assert!(parse_mm_stat("a b c\n").is_none());
}

#[test]
fn test_2e1_holders_and_module_params() {
    use crate::zram_lz4kds::{read_downstream_holders_with, read_module_params};
    let base = mht_1c_tmp("zram_2e1_holders");
    let sys = base.join("mod_sys");
    let params = sys.join("parameters");
    fs::create_dir_all(&params).unwrap();
    fs::write(params.join("selftest_codec"), "0\n").unwrap();
    fs::write(params.join("selftest_io"), "0\n").unwrap();
    fs::write(params.join("lz4kds_nodegrade"), "Y\n").unwrap();
    let p = read_module_params(&sys);
    assert_eq!(p.selftest_codec.as_deref(), Some("0"));
    assert_eq!(p.selftest_io.as_deref(), Some("0"));
    assert_eq!(p.lz4kds_nodegrade.as_deref(), Some("Y"));
    assert_eq!(read_module_params(&base.join("missing")).selftest_codec, None);

    let holders = sys.join("holders");
    for m in [
        "oplus_bsp_fg_protect",
        "oplus_bsp_zram_opt",
        "oplus_exit_mm_optimize",
    ] {
        fs::create_dir_all(holders.join(m)).unwrap();
    }
    let vendor = base.join("vendor");
    fs::create_dir_all(&vendor).unwrap();
    for m in [
        "oplus_bsp_fg_protect",
        "oplus_bsp_zram_opt",
        "oplus_exit_mm_optimize",
    ] {
        fs::write(vendor.join(format!("{}.ko", m)), b"KO").unwrap();
    }
    let h = read_downstream_holders_with(&sys, &vendor);
    assert_eq!(
        h.holders,
        vec![
            "oplus_bsp_fg_protect",
            "oplus_bsp_zram_opt",
            "oplus_exit_mm_optimize"
        ]
    );
    assert!(h.downstream_ok);
    fs::remove_dir_all(holders.join("oplus_exit_mm_optimize")).unwrap();
    let h = read_downstream_holders_with(&sys, &vendor);
    assert!(!h.downstream_ok);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2e1_builtin_reboot_pending_four_states() {
    use crate::zram_lz4kds::builtin_reboot_pending;
    // 开启未生效：enabled=1, active=0
    assert!(builtin_reboot_pending(true, false, false, false, false));
    // 运行中已生效：enabled=1, active=1
    assert!(!builtin_reboot_pending(true, true, false, true, true));
    // 刚关闭但内核仍驻留 sddc / lz4kds
    assert!(builtin_reboot_pending(false, false, false, true, false));
    assert!(builtin_reboot_pending(false, false, false, false, true));
    // 外部模块接管时不算内置待重启
    assert!(!builtin_reboot_pending(false, false, true, true, true));
    // 关闭且无驻留 → 不待重启
    assert!(!builtin_reboot_pending(false, false, false, false, false));
}

#[test]
fn test_2e1_bundle_exports_zram_report() {
    let (base, env) = make_temp_env("2e1_bundle");
    fs::create_dir_all(env.mod_dir.join("preinit")).unwrap();
    fs::write(
        env.mod_dir.join("preinit/preinit.conf"),
        "# test\ninsmod oplus_bsp_hybridswap_zram.ko zram_size_mb=8192 zram_algo=lz4kds\n",
    )
    .unwrap();
    let (rc, out) = dispatch_webui(&env, &["export".into(), "bundle".into()]);
    assert_eq!(rc, 0, "export failed: {}", out);
    let path = out
        .lines()
        .find_map(|l| l.strip_prefix("PATH="))
        .expect("PATH missing");
    let listing = std::process::Command::new("tar")
        .args(["-tzf", path])
        .output()
        .expect("tar must be available");
    assert!(listing.status.success());
    let names = String::from_utf8_lossy(&listing.stdout);
    assert!(
        names.contains("02_state/zram_lz4kds.txt"),
        "zram report missing: {}",
        names
    );
    let content = std::process::Command::new("tar")
        .args(["-xzOf", path, "./02_state/zram_lz4kds.txt"])
        .output()
        .expect("tar must be available");
    assert!(content.status.success());
    let txt = String::from_utf8_lossy(&content.stdout);
    assert!(txt.contains("=== mm_stat ==="));
    assert!(txt.contains("=== sddc_stat ==="));
    assert!(txt.contains("=== downstream_holders ==="));
    assert!(txt.contains("zram_algo=lz4kds"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2e1_status_contract_and_actions() {
    let (base, env) = make_temp_env("2e1_status");
    let (rc, out) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    let mut seen = std::collections::HashSet::new();
    let mut dup = Vec::new();
    let mut kv = std::collections::HashMap::new();
    for line in out.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if !seen.insert(k.to_string()) {
                dup.push(k.to_string());
            }
            kv.insert(k, v);
        }
    }
    assert!(dup.is_empty(), "duplicate keys: {:?}", dup);
    for k in [
        "ZRAM_LZ4KDS_EXT_ID",
        "ZRAM_LZ4KDS_BUILTIN_SUPPORTED",
        "ZRAM_LZ4KDS_BUILTIN_BLOCK_REASON",
        "ZRAM_LZ4KDS_BUILTIN_ENABLED",
        "ZRAM_LZ4KDS_BUILTIN_ACTIVE",
        "ZRAM_LZ4KDS_BUILTIN_REBOOT_PENDING",
        "ZRAM_LZ4KDS_BUILTIN_SIZE_MB",
        "ZRAM_LZ4KDS_BUILTIN_ALGO",
        "ZRAM_MM_ORIG_BYTES",
        "ZRAM_MM_COMPR_BYTES",
        "ZRAM_MM_MEM_USED_BYTES",
        "ZRAM_SDDC_PRESENT",
        "ZRAM_SDDC_ENABLED",
        "ZRAM_SDDC_ALIASES",
        "ZRAM_SDDC_DELTAS",
        "ZRAM_SDDC_SAVED_BYTES",
        "ZRAM_SDDC_SAVED_TOTAL_BYTES",
        "ZRAM_SDDC_CONV_FAIL",
        "ZRAM_SDDC_DECODE_FAIL",
        "ZRAM_LZ4KDS_SELFTEST_CODEC",
        "ZRAM_LZ4KDS_SELFTEST_IO",
        "ZRAM_LZ4KDS_NODEGRADE",
        "ZRAM_LZ4KDS_DOWNSTREAM_OK",
        "ZRAM_LZ4KDS_DOWNSTREAM_HOLDERS",
    ] {
        assert!(kv.contains_key(k), "missing status key {}", k);
    }
    let orig_str = kv.get("ZRAM_MM_ORIG_BYTES").copied().unwrap_or("");
    assert!(
        orig_str.parse::<u64>().is_ok(),
        "ZRAM_MM_ORIG_BYTES must be u64, got {:?}",
        orig_str
    );
    if !std::path::Path::new(crate::zram::ZRAM_ROOT)
        .join("mm_stat")
        .is_file()
    {
        assert_eq!(orig_str, "0");
    }
    assert_eq!(kv.get("ZRAM_LZ4KDS_BUILTIN_ENABLED").copied(), Some("0"));

    // 启用 preinit 后状态切换为 enabled=1 / reboot_pending=1
    fs::create_dir_all(env.mod_dir.join("preinit")).unwrap();
    fs::write(
        env.mod_dir.join("preinit/preinit.conf"),
        crate::zram_lz4kds::render_preinit_conf(8192, "lz4kds").unwrap(),
    )
    .unwrap();
    fs::write(env.mod_dir.join("preinit/oplus_bsp_hybridswap_zram.ko"), "KO").unwrap();
    let (_, out2) = dispatch_webui(&env, &["status".into()]);
    let kv2: std::collections::HashMap<&str, &str> =
        out2.lines().filter_map(|l| l.split_once('=')).collect();
    assert_eq!(kv2.get("ZRAM_LZ4KDS_BUILTIN_ENABLED").copied(), Some("1"));
    assert_eq!(kv2.get("ZRAM_LZ4KDS_BUILTIN_SIZE_MB").copied(), Some("8192"));
    assert_eq!(
        kv2.get("ZRAM_LZ4KDS_BUILTIN_ALGO").copied(),
        Some("lz4kds")
    );
    assert_eq!(
        kv2.get("ZRAM_LZ4KDS_BUILTIN_REBOOT_PENDING").copied(),
        Some("1")
    );

    // 失败协议格式：RESULT=err + CODE + ERR（绝不出现 RESULT=error）
    let (rc, out) = dispatch_webui(&env, &["zram_lz4kds_enable".into(), "size_mb=abc".into()]);
    assert_ne!(rc, 0);
    assert!(out.contains("RESULT=err\n"), "{}", out);
    assert!(out.contains("CODE=invalid_arg\n"), "{}", out);
    assert!(out.contains("ERR=invalid_arg\n"), "{}", out);
    assert!(!out.contains("RESULT=error"), "{}", out);

    let (rc, out) = dispatch_webui(&env, &["zram_lz4kds_enable".into()]);
    assert_ne!(rc, 0);
    assert!(out.contains("RESULT=err\n"), "{}", out);
    assert!(out.contains("ERR="), "{}", out);
    assert!(!out.contains("RESULT=error"), "{}", out);

    let (rc, out) = dispatch_webui(&env, &["zram_lz4kds_disable".into()]);
    assert_eq!(rc, 0);
    assert!(out.contains("RESULT=ok\n"), "{}", out);
    assert!(out.contains("ZRAM_LZ4KDS_BUILTIN_ENABLED=0\n"), "{}", out);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2e1_set_conf_preinit_sync() {
    let (base, env) = make_temp_env("2e1_sync");
    let conf_txt = fs::read_to_string(&env.conf_path).unwrap();
    fs::write(
        &env.conf_path,
        conf_txt
            .replace("ZRAM_ENABLE=0", "ZRAM_ENABLE=1")
            .replace("ZRAM_ALGO=zstd", "ZRAM_ALGO=lz4kds"),
    )
    .unwrap();
    fs::create_dir_all(env.mod_dir.join("preinit")).unwrap();
    let conf_path = env.mod_dir.join("preinit/preinit.conf");
    fs::write(
        &conf_path,
        crate::zram_lz4kds::render_preinit_conf(16384, "lz4kds").unwrap(),
    )
    .unwrap();
    // 单测环境默认无 /data/adb/ksu，此处验证非白名单算法拒绝覆写与底层 sync_preinit_conf 护栏；
    // 完整 4 象限算法驱动由 test_v320_3b_algo_driven_preinit_quadrants 覆盖。
    let before = fs::read_to_string(&conf_path).unwrap();
    assert!(crate::zram_lz4kds::sync_preinit_conf(&env, 8192, "lz4kds").is_ok());
    let txt = fs::read_to_string(&conf_path).unwrap();
    assert!(
        txt.contains("zram_size_mb=8192 zram_algo=lz4kds"),
        "{}",
        txt
    );

    // 非白名单算法：Fail-Closed 拒绝覆写
    let cur = fs::read_to_string(&conf_path).unwrap();
    assert!(crate::zram_lz4kds::sync_preinit_conf(&env, 8192, "evil").is_err());
    assert!(crate::zram_lz4kds::sync_preinit_conf(&env, 100, "lz4kds").is_err());
    assert_eq!(fs::read_to_string(&conf_path).unwrap(), cur);
    assert_ne!(before, cur);
    let _ = fs::remove_dir_all(&base);
}

// ==================== V3.1.0 2A：adv_info 多协议握手与链路阻抗单测 ====================

fn adv_log_4proto() -> &'static str {
    concat!(
        "[   0.0] Kernel command line: androidboot.serialno=SECRET123 OPLUS_CHG=1\n",
        "[10275.045575] [INFO]: OPLUS_CHG[TRACK]([oplus_chg_track_stats_emit_adapter][5092]): chg_stats_info adapter_stat type:general_record flag:AdapterInfo session:1798200964344 ts:1798200964794 stat[battery_type:silicon_p_770 power_mode:wired adapter_t:dcp last_adapter_t:unknow adapter_id:0x0 power:10000 emark_power:0 match_power:0 dock_type: ufcs_emark:oplus=0,id=0x0,adapter_power=0,emark_power=0 pps_adapter_info:]\n",
        "[10275.123902] [INFO]: OPLUS_CHG[UFCS]([oplus_ufcs_set_adapter_id][665]): set adapter_id=17986\n",
        "[10275.336210] [ERROR]: OPLUS_CHG[UFCS]([oplus_chg_ufcs_get_emark_info][1293]): emark_info=0x2aa07d004b0\n",
        "[10275.336215] [INFO]: OPLUS_CHG[UFCS]([oplus_ufcs_deal_emark_info][2456]): emark: cable_type=oplus, hw_ver=170, curr_max=12000 mA, vol_max=20000mV,\n",
        "[10275.433895] [INFO]: OPLUS_CHG[UFCS]([oplus_ufcs_switch_get_pdo_and_powerbank_info][2929]): pdo[0]: voltage[3600-5000mV, step:20mV], current[500-6000mA, step:50mA]\n",
        "[10275.433898] [INFO]: OPLUS_CHG[UFCS]([oplus_ufcs_switch_get_pdo_and_powerbank_info][2929]): pdo[1]: voltage[5000-11000mV, step:20mV], current[500-9100mA, step:50mA]\n",
        "[10275.434171] [INFO]: OPLUS_CHG[TRACK]([oplus_chg_track_stats_emit_adapter][5092]): chg_stats_info adapter_stat type:general_record flag:AdapterInfo session:1798200964344 ts:1798200965183 stat[battery_type:silicon_p_770 power_mode:wired adapter_t:ufcs_oplus last_adapter_t:unknow adapter_id:0x4642 power:100000 emark_power:132000 match_power:1 dock_type: ufcs_emark:oplus=1,id=0x4642,adapter_power=100000,emark_power=132000 pps_adapter_info:]\n",
        "[10277.041807] [ERROR]: OPLUS_CHG[UFCS]([oplus_ufcs_get_mos_node_impedance][8591]): r_mohm = 176, vchg = 8530, vbatt = 4155, batt_num = 2, iin = 1250\n",
        "[10277.630979] [ERROR]: OPLUS_CHG[UFCS]([oplus_ufcs_get_mos_node_impedance][8591]): r_mohm = 25, vchg = 8330, vbatt = 4154, batt_num = 2, iin = 850\n",
        "[10278.730311] [ERROR]: OPLUS_CHG[UFCS]([oplus_ufcs_get_mos_node_impedance][8591]): r_mohm = 100, vchg = 8620, vbatt = 4216, batt_num = 2, iin = 1880\n",
        "[10280.354009] [ERROR]: OPLUS_CHG[UFCS]([oplus_ufcs_get_mos_node_impedance][8591]): r_mohm = 109, vchg = 8690, vbatt = 4240, batt_num = 2, iin = 1920\n",
        "[10281.445363] [ERROR]: OPLUS_CHG[UFCS]([oplus_ufcs_get_mos_node_impedance][8591]): r_mohm = 95, vchg = 8690, vbatt = 4254, batt_num = 2, iin = 1910\n",
        "[10295.125368] [INFO]: OPLUS_CHG[ADSP]([handle_notification][3752]): PD_SOURCECAP_DONE\n",
        "[10295.125739] [INFO]: OPLUS_CHG[ADSP]([oplus_get_max_current_from_fixed_pdo][1522]): SourceCap[0]: 0801912C, FixedSupply PDO V=5000 mV, I=3000 mA,UsbCommCapable=0, USBSuspendSupported:0\n",
        "[10295.600413] [INFO]: OPLUS_CHG[UFCS]([oplus_ufcs_set_adapter_id][665]): set adapter_id=1\n",
        "[10295.706111] [INFO]: OPLUS_CHG[UFCS]([oplus_ufcs_switch_get_pdo_and_powerbank_info][2929]): pdo[0]: voltage[5000-11000mV, step:10mV], current[500-3000mA, step:20mA]\n",
        "[10295.706121] [INFO]: OPLUS_CHG[UFCS]([oplus_ufcs_switch_get_pdo_and_powerbank_info][2929]): pdo[1]: voltage[11000-20000mV, step:10mV], current[500-1650mA, step:20mA]\n",
        "[10295.712693] [INFO]: OPLUS_CHG[TRACK]([oplus_chg_track_stats_emit_adapter][5092]): chg_stats_info adapter_stat type:general_record flag:AdapterInfo session:1798200984944 ts:1798200985461 stat[battery_type:silicon_p_770 power_mode:wired adapter_t:ufcs_vivo last_adapter_t:unknow adapter_id:0x1 power:33000 emark_power:0 match_power:0 dock_type: ufcs_emark:oplus=0,id=0x1,adapter_power=33000,emark_power=0 pps_adapter_info:]\n",
        "[10299.544690] [ERROR]: OPLUS_CHG[UFCS]([oplus_ufcs_get_mos_node_impedance][8591]): r_mohm = 132, vchg = 8800, vbatt = 4268, batt_num = 2, iin = 2000\n",
        "[10300.090132] [ERROR]: OPLUS_CHG[UFCS]([oplus_ufcs_get_mos_node_impedance][8591]): r_mohm = 136, vchg = 8800, vbatt = 4261, batt_num = 2, iin = 2030\n",
        "[10301.724451] [ERROR]: OPLUS_CHG[UFCS]([oplus_ufcs_get_mos_node_impedance][8591]): r_mohm = 137, vchg = 8830, vbatt = 4275, batt_num = 2, iin = 2030\n",
        "[10330.418748] [INFO]: OPLUS_CHG[ADSP]([handle_notification][3752]): PD_SOURCECAP_DONE\n",
        "[10330.419027] [INFO]: OPLUS_CHG[ADSP]([oplus_get_max_current_from_fixed_pdo][1522]): SourceCap[0]: 0801912C, FixedSupply PDO V=5000 mV, I=3000 mA,UsbCommCapable=0, USBSuspendSupported:0\n",
        "[10331.009007] [INFO]: OPLUS_CHG[TRACK]([oplus_chg_track_stats_emit_adapter][5092]): chg_stats_info adapter_stat type:general_record flag:AdapterInfo session:1798201020226 ts:1798201020758 stat[battery_type:silicon_p_770 power_mode:wired adapter_t:pps last_adapter_t:unknow adapter_id:0x0 power:30000 emark_power:0 match_power:0 dock_type: ufcs_emark:oplus=0,id=0x0,adapter_power=0,emark_power=0 pps_adapter_info:]\n",
        "[10331.591875] [ERROR]: OPLUS_CHG[PPS]([oplus_pps_switch_check_work][2158]): pdo[5]: voltage[5000-20000mV,  max current[5000mA]\n",
        "[10355.417452] [INFO]: OPLUS_CHG[TRACK]([oplus_chg_track_stats_emit_adapter][5092]): chg_stats_info adapter_stat type:general_record flag:AdapterInfo session:1798201044708 ts:1798201045166 stat[battery_type:silicon_p_770 power_mode:wired adapter_t:dcp last_adapter_t:unknow adapter_id:0x0 power:10000 emark_power:0 match_power:0 dock_type: ufcs_emark:oplus=0,id=0x0,adapter_power=0,emark_power=0 pps_adapter_info:(0 5000mV 3000mA)(0 9000mV 3000mA)(0 12000mV 3000mA)(0 15000mV 3000mA)(0 20000mV 5000mA)(3 5000-20000mV 5000mA)]\n",
        "[10356.959221] [INFO]: OPLUS_CHG[CPA]([oplus_cpa_get_adapter_power][2667]): cur_sid = 0x69006413\n",
        "[10356.960076] [INFO]: OPLUS_CHG[TRACK]([oplus_chg_track_stats_emit_adapter][5092]): chg_stats_info adapter_stat type:general_record flag:AdapterInfo session:1798201044708 ts:1798201046709 stat[battery_type:silicon_p_770 power_mode:wired adapter_t:svooc last_adapter_t:unknow adapter_id:0x69 power:100000 emark_power:0 match_power:1 dock_type: ufcs_emark:oplus=0,id=0x0,adapter_power=0,emark_power=0 pps_adapter_info:(0 5000mV 3000mA)(0 9000mV 3000mA)(0 12000mV 3000mA)(0 15000mV 3000mA)(0 20000mV 5000mA)(3 5000-20000mV 5000mA)]\n",
    )
}

#[test]
fn test_2a_adv_info_real_4proto_parse_and_impedance() {
    use crate::adv_info::parse_dmesg_adv_info;
    let log = adv_log_4proto();

    // 1. 100W UFCS：E-Mark + PDOs + 高电流 MOS 阻抗中位数
    let s1_raw: String = log.lines().take(13).map(|l| format!("{}\n", l)).collect();
    let s1 = parse_dmesg_adv_info(&s1_raw, Some(10275.0));
    assert!(s1.captured);
    assert_eq!(s1.adapter_t, "ufcs_oplus");
    assert_eq!(s1.adapter_id, "0x4642");
    assert_eq!(s1.adapter_power_mw, 100_000);
    assert_eq!(s1.match_power, Some(true));
    assert_eq!(s1.emark_cable_type, "oplus");
    assert_eq!(s1.emark_hw_ver, "170");
    assert_eq!(s1.emark_curr_max_ma, 12_000);
    assert_eq!(s1.emark_vol_max_mv, 20_000);
    assert_eq!(s1.emark_power_mw, 132_000);
    assert_eq!(s1.emark_raw, "0x2aa07d004b0");
    assert_eq!(s1.ufcs_pdos.len(), 2);
    // 低 iin 样本（25@850mA、176@1250mA）被过滤；[95,100,109] 中位数 100
    assert_eq!(s1.mos_r_mohm, Some(100));
    assert_eq!(s1.mos_r_samples, 3);
    assert!(!s1.serialize_kv().contains("SECRET123"));

    // 2. 33W UFCS：不继承 100W E-Mark/PDO
    let s2_raw: String = log.lines().take(22).map(|l| format!("{}\n", l)).collect();
    let s2 = parse_dmesg_adv_info(&s2_raw, Some(10295.0));
    assert_eq!(s2.adapter_t, "ufcs_vivo");
    assert_eq!(s2.adapter_id, "0x1");
    assert_eq!(s2.adapter_power_mw, 33_000);
    assert_eq!(s2.match_power, Some(false));
    assert_eq!(s2.emark_cable_type, "");
    assert_eq!(s2.emark_power_mw, 0);
    assert_eq!(s2.ufcs_pdos.len(), 2);
    assert!(s2.ufcs_pdos[1].contains("11000-20000mV"));
    assert_eq!(s2.pd_source_caps.len(), 1);
    assert_eq!(s2.mos_r_mohm, Some(136));

    // 3. 55W PPS：缺失 `]` 归一化 + 无 MOS 样本
    let s3_raw: String = log.lines().take(26).map(|l| format!("{}\n", l)).collect();
    let s3 = parse_dmesg_adv_info(&s3_raw, Some(10330.0));
    assert_eq!(s3.adapter_t, "pps");
    assert_eq!(
        s3.pps_pdo_active,
        "pdo[5]: voltage[5000-20000mV], max current[5000mA]"
    );
    assert_eq!(s3.mos_r_mohm, None);

    // 4. 100W SVOOC：陈旧 pps_adapter_info 绝不泄漏
    let s4 = parse_dmesg_adv_info(log, None);
    assert_eq!(s4.adapter_t, "svooc");
    assert_eq!(s4.adapter_id, "0x69");
    assert_eq!(s4.cur_sid, "0x69006413");
    assert_eq!(s4.adapter_power_mw, 100_000);
    assert_eq!(s4.match_power, Some(true));
    assert!(s4.pps_pdos.is_empty());
    assert!(s4.ufcs_pdos.is_empty());
    assert!(s4.emark_cable_type.is_empty());

    // 5. input_node 阻抗采样与 <1800mA 过滤
    let input_raw = concat!(
        "[65000.0] OPLUS_CHG[PPS]([pps_input_node_impedance][1]): r_mohm = 88, iin = 2000\n",
        "[65001.0] OPLUS_CHG[PPS]([pps_input_node_impedance][1]): r_mohm = 300, iin = 1000\n",
        "[65002.0] OPLUS_CHG[PPS]([pps_input_node_impedance][1]): r_mohm = 92, iin = 2500\n",
    );
    let in_info = parse_dmesg_adv_info(input_raw, Some(64999.0));
    assert_eq!(in_info.input_r_mohm, Some(90));
    assert_eq!(in_info.input_r_samples, 2);
    assert_eq!(in_info.input_r_last_iin_ma, 2500);
}

#[test]
fn test_2a_adv_info_session_isolation_and_merge() {
    use crate::adv_info::parse_dmesg_adv_info;
    let log = adv_log_4proto();
    let s1_raw: String = log.lines().take(13).map(|l| format!("{}\n", l)).collect();
    let s1 = parse_dmesg_adv_info(&s1_raw, Some(10275.0));

    // 同会话（同 plug_ktime_ms、同 adapter_t）仅含 adapter_stat 的后续快照 → 补全缺失 E-Mark/PDO
    let stat_only = "[10275.434171] [INFO]: OPLUS_CHG[TRACK]([oplus_chg_track_stats_emit_adapter][5092]): chg_stats_info adapter_stat type:general_record flag:AdapterInfo session:1798200964344 ts:1798200965183 stat[battery_type:silicon_p_770 power_mode:wired adapter_t:ufcs_oplus last_adapter_t:unknow adapter_id:0x4642 power:100000 emark_power:132000 match_power:1 dock_type: ufcs_emark:oplus=1,id=0x4642,adapter_power=100000,emark_power=132000 pps_adapter_info:]\n";
    let mut same = parse_dmesg_adv_info(stat_only, Some(10275.0));
    assert!(same.captured);
    assert!(same.emark_cable_type.is_empty());
    same.merge_missing_from(&s1);
    assert_eq!(same.emark_cable_type, "oplus");
    assert_eq!(same.ufcs_pdos.len(), 2);
    assert_eq!(same.mos_r_mohm, Some(100));

    // 不同 plug_ktime_s 绝不串会话
    let stat_only_late = stat_only.replace("[10275.434171]", "[10300.000000]");
    let mut other = parse_dmesg_adv_info(&stat_only_late, Some(10295.0));
    assert!(other.captured);
    other.merge_missing_from(&s1);
    assert!(other.emark_cable_type.is_empty());
    assert!(other.ufcs_pdos.is_empty());

    // 协议切换（UFCS → PPS）：PPS 会话不继承 UFCS E-Mark/PDO
    let pps_raw = concat!(
        "[10330.418748] [INFO]: OPLUS_CHG[ADSP]([handle_notification][3752]): PD_SOURCECAP_DONE\n",
        "[10331.009007] [INFO]: OPLUS_CHG[TRACK]([oplus_chg_track_stats_emit_adapter][5092]): chg_stats_info adapter_stat type:general_record flag:AdapterInfo session:1798201020226 ts:1798201020758 stat[battery_type:silicon_p_770 power_mode:wired adapter_t:pps last_adapter_t:unknow adapter_id:0x0 power:30000 emark_power:0 match_power:0 dock_type: ufcs_emark:oplus=0,id=0x0,adapter_power=0,emark_power=0 pps_adapter_info:]\n",
    );
    let mut pps = parse_dmesg_adv_info(pps_raw, Some(10330.0));
    assert_eq!(pps.adapter_t, "pps");
    pps.merge_missing_from(&s1);
    assert!(pps.emark_cable_type.is_empty());
    assert!(pps.ufcs_pdos.is_empty());

    // adapter_id=0 仅在 UFCS/空会话时重置；PPS 会话不被抹掉
    let ufcs_zero = concat!(
        "[100.0] OPLUS_CHG[TRACK]([oplus_chg_track_stats_emit_adapter][5092]): chg_stats_info adapter_stat session:1 adapter_t:ufcs_oplus adapter_id:0x4642 power:100000 match_power:1\n",
        "[101.0] OPLUS_CHG[UFCS]([oplus_ufcs_set_adapter_id][665]): set adapter_id=0\n",
    );
    let z = parse_dmesg_adv_info(ufcs_zero, None);
    assert!(!z.captured);
    assert!(z.adapter_t.is_empty());
    let pps_zero = concat!(
        "[100.0] OPLUS_CHG[TRACK]([oplus_chg_track_stats_emit_adapter][5092]): chg_stats_info adapter_stat session:2 adapter_t:pps adapter_id:0x0 power:30000 match_power:0 pps_adapter_info:(0 5000mV 3000mA)\n",
        "[101.0] OPLUS_CHG[UFCS]([oplus_ufcs_set_adapter_id][665]): set adapter_id=0\n",
    );
    let pz = parse_dmesg_adv_info(pps_zero, None);
    assert_eq!(pz.adapter_t, "pps");
    assert_eq!(pz.pps_pdos.len(), 1);
}

#[test]
fn test_2a_adv_info_kv_roundtrip_and_sanitize() {
    use crate::adv_info::{parse_dmesg_adv_info, AdvSessionInfo};
    let log = adv_log_4proto();
    let s1_raw: String = log.lines().take(13).map(|l| format!("{}\n", l)).collect();
    let s1 = parse_dmesg_adv_info(&s1_raw, Some(10275.0));
    let rt = AdvSessionInfo::parse_kv(&s1.serialize_kv());
    assert_eq!(rt, s1);

    let dirty = AdvSessionInfo {
        captured: true,
        session_id: "sid\nINJECT=1\r\t".to_string(),
        adapter_t: "ufcs\u{0007}oplus".to_string(),
        emark_raw: "0x1\nX".to_string(),
        ..Default::default()
    };
    let kv = dirty.serialize_kv();
    assert!(!kv.contains("sid\nINJECT"));
    assert!(!kv.contains('\u{0007}'));
    let parsed = AdvSessionInfo::parse_kv(&kv);
    assert!(!parsed.session_id.contains('\n'));
    assert!(!parsed.adapter_t.contains('\u{0007}'));
    assert!(parsed.captured);

    let mp = AdvSessionInfo::parse_kv("MATCH_POWER=\nUNKNOWN_KEY=1\n");
    assert_eq!(mp.match_power, None);
    assert_eq!(AdvSessionInfo::parse_kv("MATCH_POWER=1\n").match_power, Some(true));
    assert_eq!(
        AdvSessionInfo::parse_kv("MATCH_POWER=0\n").match_power,
        Some(false)
    );
}

#[test]
fn test_2a_adv_info_tracker_state_machine() {
    use crate::adv_info::{AdvCaptureAction, AdvCaptureTracker, AdvSessionInfo};
    let mut tr = AdvCaptureTracker::default();
    assert_eq!(
        tr.observe(Some(false), 0, 1000, Some(10.0)),
        AdvCaptureAction::Clear
    );
    assert_eq!(
        tr.observe(Some(false), 0, 1200, Some(10.2)),
        AdvCaptureAction::None
    );
    assert_eq!(
        tr.observe(Some(true), 4, 2000, Some(11.0)),
        AdvCaptureAction::Clear
    );
    assert_eq!(
        tr.observe(Some(true), 15, 2500, Some(11.5)),
        AdvCaptureAction::None
    );
    assert_eq!(
        tr.observe(Some(true), 15, 5500, Some(14.5)),
        AdvCaptureAction::Capture {
            plug_ktime_s: Some(11.0),
            is_retry: false
        }
    );
    tr.note_capture_result(15, 5500, &AdvSessionInfo::default());
    assert_eq!(
        tr.observe(Some(true), 15, 15_500, Some(24.5)),
        AdvCaptureAction::Capture {
            plug_ktime_s: Some(11.0),
            is_retry: true
        }
    );
    assert_eq!(
        tr.observe(Some(false), 0, 16_000, Some(25.0)),
        AdvCaptureAction::Clear
    );

    // ct=14（SVOOC）缺 adapter_t/cur_sid 时 10s 重试
    let mut tr2 = AdvCaptureTracker::default();
    assert_eq!(
        tr2.observe(Some(true), 14, 1000, Some(1.0)),
        AdvCaptureAction::None
    );
    assert_eq!(
        tr2.observe(Some(true), 14, 4000, Some(4.0)),
        AdvCaptureAction::Capture {
            plug_ktime_s: None,
            is_retry: false
        }
    );
    tr2.note_capture_result(14, 4000, &AdvSessionInfo::default());
    assert_eq!(
        tr2.observe(Some(true), 14, 14_000, Some(14.0)),
        AdvCaptureAction::Capture {
            plug_ktime_s: None,
            is_retry: true
        }
    );

    // 交接 plug ktime + TIMER_RESET 重排期保留原始插线锚点
    let mut tr3 = AdvCaptureTracker::with_initial_plug_ktime(Some(500.0));
    assert_eq!(
        tr3.observe(Some(true), 15, 1000, Some(501.0)),
        AdvCaptureAction::Clear
    );
    assert_eq!(
        tr3.observe(Some(true), 15, 4000, Some(504.0)),
        AdvCaptureAction::Capture {
            plug_ktime_s: Some(500.0),
            is_retry: false
        }
    );
    tr3.schedule_renegotiation(10_000, Some(600.0), 15);
    assert_eq!(
        tr3.observe(Some(true), 15, 13_000, Some(603.0)),
        AdvCaptureAction::Capture {
            plug_ktime_s: Some(500.0),
            is_retry: false
        }
    );
}

#[test]
fn test_2a_battery_log_vooc_sid_adapter_id_hex_dec_missing() {
    let (base, env) = make_temp_env("2a_blog");
    let head = ",batt_temp,shell_temp,vbat_mv,ibat_ma,batt_soc,ui_soc,wired_online,charge_type,wired_vbus_mv,led_on,fv_mv,batt_rm,batt_fcc,batt_soh,vooc_sid,adapter_id\n";
    fs::write(&env.head_file, head).unwrap();
    fs::write(
        &env.content_file,
        ",350,340,4400,-2000,60,62,1,14,9000,0,4500,3900,4400,95,0x69006413,0x69\n",
    )
    .unwrap();
    let b = crate::sys::read_battery_log(&env).unwrap();
    assert_eq!(b.vooc_sid, Some(0x69006413));
    assert_eq!(b.adapter_id, Some(0x69));

    fs::write(
        &env.content_file,
        ",350,340,4400,-2000,60,62,1,14,9000,0,4500,3900,4400,95,12345,4660\n",
    )
    .unwrap();
    let b = crate::sys::read_battery_log(&env).unwrap();
    assert_eq!(b.vooc_sid, Some(12345));
    assert_eq!(b.adapter_id, Some(4660));

    fs::write(
        &env.content_file,
        ",350,340,4400,-2000,60,62,1,14,9000,0,4500,3900,4400,95,0x0,0\n",
    )
    .unwrap();
    let b = crate::sys::read_battery_log(&env).unwrap();
    assert_eq!(b.vooc_sid, None);
    assert_eq!(b.adapter_id, None);

    // 列缺失 → None
    fs::write(
        &env.head_file,
        ",batt_temp,shell_temp,vbat_mv,ibat_ma,batt_soc,ui_soc,wired_online,charge_type,wired_vbus_mv\n",
    )
    .unwrap();
    fs::write(
        &env.content_file,
        ",350,340,4400,-2000,60,62,1,14,9000\n",
    )
    .unwrap();
    let b = crate::sys::read_battery_log(&env).unwrap();
    assert_eq!(b.vooc_sid, None);
    assert_eq!(b.adapter_id, None);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2a_webui_adv_info_and_status_contract() {
    use crate::adv_info::parse_dmesg_adv_info;
    let (base, mut env) = make_temp_env("2a_webui");
    let log = adv_log_4proto();
    let s1_raw: String = log.lines().take(13).map(|l| format!("{}\n", l)).collect();
    let s1 = parse_dmesg_adv_info(&s1_raw, Some(10275.0));
    fs::write(env.session_adv_file(), s1.serialize_kv()).unwrap();

    // 离线 Fail-Closed：不返回旧 .session_adv
    fs::write(&env.usb_online_file, "0\n").unwrap();
    let (rc, out) = dispatch_webui(&env, &["adv_info".into()]);
    assert_eq!(rc, 0);
    assert!(out.contains("RESULT=ok\n"), "{}", out);
    assert!(out.contains("ONLINE=0\n"), "{}", out);
    assert!(out.contains("CAPTURED=0\n"), "{}", out);
    assert!(!out.contains("ADAPTER_T=ufcs_oplus"), "{}", out);

    // 在线态：会话缓存 + mock sysfs + UFCS voters
    fs::write(&env.usb_online_file, "1\n").unwrap();
    fs::write(env.ps_batt_dir.join("resistance"), "85000\n").unwrap();
    fs::write(
        env.vot_dir.join("UFCS_CURR/status"),
        "UFCS_CURR: MAX_VOTER: en=1 v=9100\nUFCS_CURR: BASE_MAX_VOTER: en=1 v=9100\nUFCS_CURR: CABLE_MAX_VOTER: en=1 v=12000\n",
    )
    .unwrap();
    fs::write(
        env.vot_dir.join("PPS_CURR/status"),
        "PPS_CURR: MAX_VOTER: en=1 v=5000\nPPS_CURR: CABLE_MAX_VOTER: en=1 v=6000\n",
    )
    .unwrap();
    let (_, out) = dispatch_webui(&env, &["adv_info".into()]);
    assert!(out.contains("ONLINE=1\n"), "{}", out);
    assert!(out.contains("ADAPTER_T=ufcs_oplus\n"), "{}", out);
    assert!(out.contains("EMARK_CURR_MAX_MA=12000\n"), "{}", out);
    assert!(out.contains("BATT_RESISTANCE_RAW=85000\n"), "{}", out);
    assert!(out.contains("UFCS_VOTERS="), "{}", out);
    assert!(out.contains("MAX_VOTER=en=1 v=9100"), "{}", out);
    assert!(out.contains("PPS_VOTERS=\n"), "{}", out);
    assert!(out.contains("BLOG_VOOC_SID=\n"), "{}", out);
    assert!(out.contains("ADV_REFRESH_MISS=0\n"), "{}", out);

    // 切 PPS：PPS_VOTERS 生效、UFCS_VOTERS 清空
    let pps_head = ",batt_temp,shell_temp,vbat_mv,ibat_ma,batt_soc,ui_soc,wired_online,charge_type,wired_vbus_mv\n";
    fs::write(&env.head_file, pps_head).unwrap();
    fs::write(&env.content_file, ",350,340,4400,-2000,60,62,1,8,9000\n").unwrap();
    let (_, out) = dispatch_webui(&env, &["adv_info".into()]);
    assert!(out.contains("UFCS_VOTERS=\n"), "{}", out);
    assert!(out.contains("PPS_VOTERS=MAX_VOTER=en=1 v=5000|CABLE_MAX_VOTER=en=1 v=6000\n"), "{}", out);

    // 切 SVOOC：BLOG_VOOC_SID/ADAPTER_ID 仅在 live VOOC/SVOOC 输出
    let vooc_head = ",batt_temp,shell_temp,vbat_mv,ibat_ma,batt_soc,ui_soc,wired_online,charge_type,wired_vbus_mv,vooc_sid,adapter_id\n";
    fs::write(&env.head_file, vooc_head).unwrap();
    fs::write(
        &env.content_file,
        ",350,340,4400,-2000,60,62,1,14,9000,0x69006413,0x69\n",
    )
    .unwrap();
    let (_, out) = dispatch_webui(&env, &["adv_info".into()]);
    assert!(out.contains("BLOG_VOOC_SID=0x69006413\n"), "{}", out);
    assert!(out.contains("BLOG_ADAPTER_ID=0x69\n"), "{}", out);
    assert!(out.contains("UFCS_VOTERS=\n"), "{}", out);
    assert!(out.contains("PPS_VOTERS=\n"), "{}", out);

    // refresh（dry_run 下不执行 dmesg）走缓存
    env.dry_run = true;
    let (rc, out) = dispatch_webui(&env, &["adv_info".into(), "refresh".into()]);
    assert_eq!(rc, 0);
    assert!(out.contains("RESULT=ok\n"), "{}", out);

    // status 含 ADV_SIG 且无重复键
    let (_, status) = dispatch_webui(&env, &["status".into()]);
    let mut seen = std::collections::HashSet::new();
    let mut dup = Vec::new();
    let mut kv = std::collections::HashMap::new();
    for line in status.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if !seen.insert(k.to_string()) {
                dup.push(k.to_string());
            }
            kv.insert(k, v);
        }
    }
    assert!(dup.is_empty(), "duplicate keys: {:?}", dup);
    let sig = kv.get("ADV_SIG").copied().unwrap_or("");
    assert!(sig.starts_with(&format!("{}:", fs::metadata(env.session_adv_file()).unwrap().len())), "ADV_SIG={:?}", sig);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2a_bundle_includes_adv_info_and_redaction() {
    let (base, env) = make_temp_env("2a_bundle");
    fs::write(
        env.session_adv_file(),
        "CAPTURED=1\nADAPTER_T=ufcs_oplus\nandroidboot.serialno=SECRET123\n",
    )
    .unwrap();
    let (rc, out) = dispatch_webui(&env, &["export".into(), "bundle".into()]);
    assert_eq!(rc, 0, "export failed: {}", out);
    let path = out
        .lines()
        .find_map(|l| l.strip_prefix("PATH="))
        .expect("PATH missing");
    let listing = std::process::Command::new("tar")
        .args(["-tzf", path])
        .output()
        .expect("tar must be available");
    assert!(listing.status.success());
    let names = String::from_utf8_lossy(&listing.stdout);
    assert!(names.contains("02_state/adv_info.txt"), "names: {}", names);
    assert!(names.contains("02_state/session_adv"), "names: {}", names);
    let adv = std::process::Command::new("tar")
        .args(["-xzOf", path, "./02_state/adv_info.txt"])
        .output()
        .expect("tar must be available");
    let adv_txt = String::from_utf8_lossy(&adv.stdout);
    assert!(adv_txt.contains("ADAPTER_T=ufcs_oplus"), "{}", adv_txt);
    let sess = std::process::Command::new("tar")
        .args(["-xzOf", path, "./02_state/session_adv"])
        .output()
        .expect("tar must be available");
    let sess_txt = String::from_utf8_lossy(&sess.stdout);
    assert!(!sess_txt.contains("SECRET123"), "{}", sess_txt);
    assert!(sess_txt.contains("[REDACTED]"), "{}", sess_txt);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2a_adv_info_worker_cancel_only_and_clear_and_sig() {
    use crate::adv_info::{
        collect_oplus_dmesg_tail_from_reader, session_adv_sig, AdvAsyncWorker,
    };
    let (base, env) = make_temp_env("2a_worker");
    assert_eq!(session_adv_sig(&env), "");
    fs::write(env.session_adv_file(), "CAPTURED=1\nADAPTER_T=ufcs_oplus\n").unwrap();
    let sig = session_adv_sig(&env);
    assert!(sig.starts_with(&format!("{}:", fs::metadata(env.session_adv_file()).unwrap().len())));

    let w = AdvAsyncWorker::default();
    w.cancel_only();
    assert!(env.session_adv_file().is_file(), "cancel_only must preserve .session_adv");
    assert_eq!(session_adv_sig(&env), sig);
    w.cancel_and_clear(&env);
    assert!(!env.session_adv_file().exists(), "cancel_and_clear must delete .session_adv");
    assert_eq!(session_adv_sig(&env), "");

    let mut dry = env.clone();
    dry.dry_run = true;
    assert!(!w.spawn_capture(dry, 15, Some(1.0), false));
    assert!(!w.is_in_flight());
    assert!(w.poll_outcome().is_none());

    // 流式 dmesg 尾部采集：>6000 行 + 非 UTF-8 + 敏感行过滤
    let mut stream: Vec<u8> = Vec::new();
    for i in 0..6500u32 {
        stream.extend_from_slice(format!("[{}.0] unrelated line\n", i).as_bytes());
    }
    stream.extend_from_slice(b"[65001.0] binary \xff\xfe line\n");
    stream.extend_from_slice(
        b"[65002.100] [INFO]: OPLUS_CHG[TRACK]([x]): adapter_t:ufcs_oplus adapter_id:0x4642 power:100000\n",
    );
    stream.extend_from_slice(b"[65003.0] OPLUS_CHG androidboot.serialno=SECRET123\n");
    let tail = collect_oplus_dmesg_tail_from_reader(std::io::Cursor::new(stream));
    assert!(tail.contains("ufcs_oplus"), "{}", tail);
    assert!(!tail.contains("SECRET123"));
    let _ = fs::remove_dir_all(&base);
}

// ==================== V3.1.0 2B：自定义停充阈值 / PLC 旁路 / 临时充满单测 ====================

fn charge_limit_obs(now_ms: u64, ct: i64, soc: i64, temp: i64) -> TickObs {
    TickObs {
        now_ms,
        usb_online: Some(true),
        batt: Some(BatteryLog {
            vbat_mv: 4300,
            ibat_ma: 3000,
            ui_soc: soc,
            batt_soc: soc,
            batt_temp: temp,
            wired_online: 1,
            charge_type: ct,
            wired_vbus_mv: 9000,
            ..Default::default()
        }),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        ..TickObs::default()
    }
}

#[test]
fn test_2b_config_charge_limit_defaults_bounds_sanitize_template() {
    use crate::config::{render_default_conf_for_policy, Config};
    use crate::device::DevicePolicy;
    let policy = DevicePolicy::op13_baseline();
    let cfg = Config::default_for(&policy);
    assert_eq!(cfg.charge_limit_enable, 0);
    assert_eq!(cfg.charge_limit_soc, 85);
    assert_eq!(cfg.charge_limit_hyst, 3);
    assert_eq!(cfg.charge_limit_mode, "plc_or_suspend");

    let mut c = Config::default();
    assert!(c.set_var("CHARGE_LIMIT_ENABLE", "1").is_ok());
    assert!(c.set_var("CHARGE_LIMIT_SOC", "70").is_ok());
    assert!(c.set_var("CHARGE_LIMIT_SOC", "95").is_ok());
    assert!(c.set_var("CHARGE_LIMIT_HYST", "1").is_ok());
    assert!(c.set_var("CHARGE_LIMIT_HYST", "10").is_ok());
    assert!(c.set_var("CHARGE_LIMIT_MODE", "suspend").is_ok());
    assert_eq!(c.charge_limit_mode, "suspend");
    assert!(c.set_var("CHARGE_LIMIT_MODE", "bogus").is_err());
    assert!(c.set_var("CHARGE_LIMIT_ENABLE", "2").is_err());
    assert!(c.validate_for(&policy).is_ok());

    let bad = Config {
        charge_limit_soc: 69,
        ..Config::default()
    };
    assert!(bad.validate_for(&policy).is_err());
    let bad = Config {
        charge_limit_soc: 96,
        ..Config::default()
    };
    assert!(bad.validate_for(&policy).is_err());
    let bad = Config {
        charge_limit_hyst: 0,
        ..Config::default()
    };
    assert!(bad.validate_for(&policy).is_err());
    let bad = Config {
        charge_limit_hyst: 11,
        ..Config::default()
    };
    assert!(bad.validate_for(&policy).is_err());
    let bad = Config {
        charge_limit_enable: 2,
        ..Config::default()
    };
    assert!(bad.validate_for(&policy).is_err());
    let bad = Config {
        charge_limit_enable: 1,
        charge_limit_mode: "weird".to_string(),
        ..Config::default()
    };
    assert!(bad.validate_for(&policy).is_err());

    let mut san = Config {
        charge_limit_enable: 9,
        charge_limit_soc: 200,
        charge_limit_hyst: 0,
        charge_limit_mode: "weird".to_string(),
        ..Config::default()
    };
    san.sanitize_for(&policy);
    assert_eq!(san.charge_limit_enable, 0);
    assert_eq!(san.charge_limit_soc, 85);
    assert_eq!(san.charge_limit_hyst, 3);
    assert_eq!(san.charge_limit_mode, "plc_or_suspend");

    let kv = cfg.emit_cfg_kv();
    for k in [
        "CFG_CHARGE_LIMIT_ENABLE=0",
        "CFG_CHARGE_LIMIT_SOC=85",
        "CFG_CHARGE_LIMIT_HYST=3",
        "CFG_CHARGE_LIMIT_MODE=plc_or_suspend",
    ] {
        assert!(kv.contains(k), "missing {} in {}", k, kv);
    }
    let tpl = render_default_conf_for_policy(&policy);
    for k in [
        "CHARGE_LIMIT_ENABLE=0",
        "CHARGE_LIMIT_SOC=85",
        "CHARGE_LIMIT_HYST=3",
        "CHARGE_LIMIT_MODE=plc_or_suspend",
    ] {
        assert!(tpl.contains(k), "missing {} in template", k);
    }
}

#[test]
fn test_2b_charge_limit_hysteresis_no_jitter() {
    use crate::charge_limit::{
        evaluate_charge_limit, ChargeLimitDecision, ChargeLimitInput, ChargeLimitMode,
    };
    let mk = |soc: i64, was_active: bool| ChargeLimitInput {
        enable: true,
        limit_soc: 85,
        hyst: 3,
        mode: ChargeLimitMode::PlcOrSuspend,
        ui_soc: soc,
        was_active,
        temp_full_once: false,
        plc_on: false,
        mmi_supported: true,
    };
    assert_eq!(evaluate_charge_limit(mk(84, false)), ChargeLimitDecision::Inactive);
    assert_eq!(evaluate_charge_limit(mk(85, false)), ChargeLimitDecision::SuspendMmi);
    // 已停充：85→84→83 保持停充（release = 82）
    assert_eq!(evaluate_charge_limit(mk(85, true)), ChargeLimitDecision::SuspendMmi);
    assert_eq!(evaluate_charge_limit(mk(84, true)), ChargeLimitDecision::SuspendMmi);
    assert_eq!(evaluate_charge_limit(mk(83, true)), ChargeLimitDecision::SuspendMmi);
    assert_eq!(evaluate_charge_limit(mk(82, true)), ChargeLimitDecision::Inactive);
    // 未激活时 84 不进入
    assert_eq!(evaluate_charge_limit(mk(84, false)), ChargeLimitDecision::Inactive);
}

#[test]
fn test_2b_charge_limit_modes_and_unavailable() {
    use crate::charge_limit::{
        evaluate_charge_limit, ChargeLimitDecision, ChargeLimitInput, ChargeLimitMode,
    };
    let mk = |mode: ChargeLimitMode, plc_on: bool, mmi: bool| ChargeLimitInput {
        enable: true,
        limit_soc: 85,
        hyst: 3,
        mode,
        ui_soc: 90,
        was_active: false,
        temp_full_once: false,
        plc_on,
        mmi_supported: mmi,
    };
    assert_eq!(
        evaluate_charge_limit(mk(ChargeLimitMode::PlcOrSuspend, true, true)),
        ChargeLimitDecision::PlcPassthrough
    );
    assert_eq!(
        evaluate_charge_limit(mk(ChargeLimitMode::PlcOrSuspend, false, true)),
        ChargeLimitDecision::SuspendMmi
    );
    assert_eq!(
        evaluate_charge_limit(mk(ChargeLimitMode::PlcOrSuspend, false, false)),
        ChargeLimitDecision::Unavailable
    );
    assert_eq!(
        evaluate_charge_limit(mk(ChargeLimitMode::Suspend, true, true)),
        ChargeLimitDecision::SuspendMmi
    );
    let mut off = mk(ChargeLimitMode::PlcOrSuspend, false, true);
    off.enable = false;
    assert_eq!(evaluate_charge_limit(off), ChargeLimitDecision::Off);
    assert!(!ChargeLimitDecision::Unavailable.is_hold());
    assert!(ChargeLimitDecision::SuspendMmi.is_hold());
    assert_eq!(ChargeLimitDecision::PlcPassthrough.mode_tag(), "plc_passthrough");
    assert_eq!(ChargeLimitDecision::Unavailable.mode_tag(), "unavailable");
    assert_eq!(ChargeLimitDecision::Inactive.mode_tag(), "off");
}

#[test]
fn test_2b_temp_full_bypass_and_conf_untouched() {
    use crate::charge_limit::{
        evaluate_charge_limit, temp_full_active, temp_full_set, ChargeLimitDecision,
        ChargeLimitInput, ChargeLimitMode,
    };
    let (base, env) = make_temp_env("2b_temp_full");
    let before = fs::read(&env.conf_path).unwrap();
    assert!(!temp_full_active(&env));
    assert!(temp_full_set(&env, true));
    assert!(temp_full_active(&env));
    assert_eq!(fs::read_to_string(env.temp_full_file()).unwrap(), "1\n");
    assert_eq!(fs::read(&env.conf_path).unwrap(), before);
    let d = evaluate_charge_limit(ChargeLimitInput {
        enable: true,
        limit_soc: 85,
        hyst: 3,
        mode: ChargeLimitMode::PlcOrSuspend,
        ui_soc: 95,
        was_active: true,
        temp_full_once: true,
        plc_on: false,
        mmi_supported: true,
    });
    assert_eq!(d, ChargeLimitDecision::TempFullBypass);
    assert!(temp_full_set(&env, false));
    assert!(!temp_full_active(&env));
    assert_eq!(fs::read(&env.conf_path).unwrap(), before);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2b_unplug_debounce_tracker() {
    use crate::charge_limit::UnplugDebounceTracker;
    let mut t = UnplugDebounceTracker::default();
    assert!(!t.observe(false, 1000));
    assert!(!t.observe(false, 2000));
    assert!(!t.observe(false, 3000));
    assert!(!t.observe(false, 4999));
    assert!(t.observe(false, 5000));
    // 触发后重新计时，不会立刻重复
    assert!(!t.observe(false, 5100));
    // 短暂闪断（2s 后恢复在线）不误清
    let mut t2 = UnplugDebounceTracker::default();
    assert!(!t2.observe(false, 0));
    assert!(!t2.observe(false, 2000));
    assert!(!t2.observe(true, 2000));
    assert!(!t2.observe(false, 3000));
    assert!(!t2.observe(false, 6999));
    assert!(t2.observe(false, 7000));
}

#[test]
fn test_2b_engine_charge_limit_all_protocols() {
    use crate::control::engine::{ChargePhase, HoldState};
    for ct in [15i64, 8, 0] {
        let (base, env) = make_temp_env(&format!("2b_cl_proto_{}", ct));
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        ctl.engine.cfg.charge_limit_enable = 1;
        ctl.engine.cfg.charge_limit_soc = 85;
        ctl.engine.cfg.charge_limit_hyst = 3;
        ctl.engine.cfg.charge_limit_mode = "plc_or_suspend".to_string();
        let out = ctl.engine.step_tick(&charge_limit_obs(1000, ct, 85, 350));
        assert_eq!(ctl.engine.phase_name(), "charge_limit", "ct={}", ct);
        assert!(out.hw.mmi_suspend, "ct={}", ct);
        assert!(!out.hw.chg_disable, "ct={}", ct);
        assert!(matches!(
            ctl.engine.phase,
            ChargePhase::Hold(HoldState::ChargeLimit {
                mode_tag: "suspend_mmi"
            })
        ));
        // 84 保持停充
        let out2 = ctl.engine.step_tick(&charge_limit_obs(3000, ct, 84, 350));
        assert_eq!(ctl.engine.phase_name(), "charge_limit");
        assert!(out2.hw.mmi_suspend);
        // 82 跌破回差恢复
        let out3 = ctl.engine.step_tick(&charge_limit_obs(5000, ct, 82, 350));
        assert_ne!(ctl.engine.phase_name(), "charge_limit");
        assert!(!out3.hw.mmi_suspend);
        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn test_2b_engine_safety_priority_over_charge_limit() {
    use crate::control::engine::{ChargePhase, HoldState};
    // 高温优先
    let (base, env) = make_temp_env("2b_cl_prio_ht");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.engine.cfg.charge_limit_enable = 1;
    ctl.engine.cfg.charge_limit_soc = 85;
    let _ = ctl.engine.step_tick(&charge_limit_obs(1000, 15, 85, 350));
    assert_eq!(ctl.engine.phase_name(), "charge_limit");
    let out_ht = ctl.engine.step_tick(&charge_limit_obs(3000, 15, 85, 520));
    assert_eq!(ctl.engine.phase_name(), "high_temp");
    assert!(!out_ht.hw.mmi_suspend);
    assert!(!out_ht.hw.chg_disable);
    let _ = fs::remove_dir_all(&base);

    // FAILSAFE 优先
    let (base2, env2) = make_temp_env("2b_cl_prio_fs");
    let mut ctl2 = Controller::new(env2.clone());
    ctl2.disarm_cleanup_for_test();
    ctl2.engine.cfg.charge_limit_enable = 1;
    ctl2.engine.phase = ChargePhase::Hold(HoldState::FailsafeLatch {
        calm_since_ms: 0,
        rest_since_ms: 0,
    });
    let out_fs = ctl2.engine.step_tick(&charge_limit_obs(1000, 15, 85, 350));
    assert_eq!(ctl2.engine.phase_name(), "failsafe");
    assert!(out_fs.hw.chg_disable);
    assert!(!out_fs.hw.mmi_suspend);
    let _ = fs::remove_dir_all(&base2);
}

#[test]
fn test_2b_stock_csv_quiet_under_charge_limit() {
    use crate::control::engine::{StockCsvSample, StockCsvTracker};
    let mut t = StockCsvTracker::default();
    t.arm();
    let mut emitted = 0;
    let mut last_emit_ms = None;
    for i in 0..20u64 {
        let s = StockCsvSample {
            now_ms: i * 10_000,
            ui_soc: 85,
            ibat_ma: 10,
            discharging: false,
            phase: "charge_limit",
        };
        if t.step_tail(s) {
            emitted += 1;
            last_emit_ms = Some(i * 10_000);
        }
    }
    // 与 bypass 同语义：静默区前 60s 内低频采样，随后彻底静默（不写爆 CSV）
    assert_eq!(emitted, 7, "charge_limit tail rows before quiesce");
    assert_eq!(last_emit_ms, Some(60_000));
}

#[test]
fn test_2b_engine_unavailable_does_not_block_fast_charge() {
    use crate::control::engine::TickEvent;
    let (base, env) = make_temp_env("2b_cl_unavail");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.engine.cfg.charge_limit_enable = 1;
    ctl.engine.cfg.charge_limit_soc = 85;
    let mut obs = charge_limit_obs(1000, 15, 85, 350);
    obs.mmi_supported = false;
    let out1 = ctl.engine.step_tick(&obs);
    assert_ne!(ctl.engine.phase_name(), "charge_limit");
    assert!(!out1.hw.mmi_suspend);
    let count_unavail = |ev: &[TickEvent]| {
        ev.iter()
            .filter(|e| matches!(e, TickEvent::Log(s) if s.contains("CHARGE_LIMIT_UNAVAILABLE")))
            .count()
    };
    assert_eq!(count_unavail(&out1.events), 1);
    let mut obs2 = obs.clone();
    obs2.now_ms = 3000;
    let out2 = ctl.engine.step_tick(&obs2);
    assert_eq!(count_unavail(&out2.events), 0);
    assert_ne!(ctl.engine.phase_name(), "charge_limit");
    assert!(!out2.hw.mmi_suspend);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2b_mmi_set_enable_idempotent_and_restore() {
    let (base, env) = make_temp_env("2b_mmi");
    assert!(crate::sys::mmi_set_enable(&env, true));
    assert_eq!(fs::read_to_string(&env.mmi_file).unwrap().trim(), "1");
    assert!(crate::sys::mmi_set_enable(&env, false));
    assert_eq!(fs::read_to_string(&env.mmi_file).unwrap().trim(), "0");
    crate::sys::clear_control_forces(&env, false);
    assert_eq!(
        fs::read_to_string(&env.mmi_file).unwrap().trim(),
        "1",
        "clear_control_forces must restore mmi=1"
    );
    let mut env2 = env.clone();
    env2.mmi_file = base.join("no_such_mmi");
    assert!(!crate::sys::mmi_set_enable(&env2, false));

    // 端到端：reconciler 写 mmi=0，temp_full_once 释放后恢复 mmi=1
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.engine.cfg.charge_limit_enable = 1;
    ctl.engine.cfg.charge_limit_soc = 85;
    let out = ctl.engine.step_tick(&charge_limit_obs(1000, 15, 85, 350));
    ctl.apply_tick_output(out);
    assert_eq!(fs::read_to_string(&env.mmi_file).unwrap().trim(), "0");
    let mut obs = charge_limit_obs(3000, 15, 85, 350);
    obs.temp_full_once = true;
    let out2 = ctl.engine.step_tick(&obs);
    ctl.apply_tick_output(out2);
    assert_eq!(fs::read_to_string(&env.mmi_file).unwrap().trim(), "1");
    let _ = fs::remove_dir_all(&base);
}

/* ================= V3.1.0 阶段 2E-2：协议互斥运行态预设 ================= */

#[test]
fn test_2e2_proto_preset_parse_read_write_roundtrip() {
    use crate::proto_preset::{proto_preset_active, proto_preset_read, proto_preset_set, ProtoPreset};
    let (base, env) = make_temp_env("2e2_proto_roundtrip");
    assert_eq!(proto_preset_read(&env), ProtoPreset::Auto);
    assert!(!proto_preset_active(&env));
    let conf = "UFCS_ENABLE=1\nVOOC_ENABLE=1\nPPS_ENABLE=1\n";
    fs::write(&env.conf_path, conf).unwrap();
    for p in [ProtoPreset::Ufcs, ProtoPreset::Pps, ProtoPreset::Svooc] {
        assert!(proto_preset_set(&env, p));
        let path = env.proto_preset_file();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("{}\n", p.as_str())
        );
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o644);
        assert_eq!(proto_preset_read(&env), p);
        assert!(proto_preset_active(&env));
    }
    assert!(proto_preset_set(&env, ProtoPreset::Auto));
    assert!(!env.proto_preset_file().exists());
    assert_eq!(proto_preset_read(&env), ProtoPreset::Auto);
    assert_eq!(fs::read_to_string(&env.conf_path).unwrap(), conf);
    for bad in ["garbage\n", "", "PPS\n", "auto extra\n", "svooc\nmore\n"] {
        fs::write(env.proto_preset_file(), bad).unwrap();
        assert_eq!(proto_preset_read(&env), ProtoPreset::Auto, "bad={:?}", bad);
        assert!(!proto_preset_active(&env));
    }
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2e2_proto_preset_resolve_fail_closed() {
    use crate::proto_preset::{resolve_effective_proto_switches, ProtoPreset};
    let mut cfg = Config {
        ufcs_enable: 1,
        vooc_enable: 1,
        pps_enable: 1,
        ..Config::default()
    };
    assert_eq!(
        resolve_effective_proto_switches(&cfg, ProtoPreset::Auto),
        (1, 1, 1)
    );
    assert_eq!(
        resolve_effective_proto_switches(&cfg, ProtoPreset::Ufcs),
        (1, 0, 0)
    );
    assert_eq!(
        resolve_effective_proto_switches(&cfg, ProtoPreset::Pps),
        (0, 0, 1)
    );
    assert_eq!(
        resolve_effective_proto_switches(&cfg, ProtoPreset::Svooc),
        (0, 1, 0)
    );
    cfg.ufcs_enable = 0;
    cfg.vooc_enable = 0;
    cfg.pps_enable = 0;
    assert_eq!(
        resolve_effective_proto_switches(&cfg, ProtoPreset::Auto),
        (0, 0, 1)
    );
    for p in [
        ProtoPreset::Auto,
        ProtoPreset::Ufcs,
        ProtoPreset::Pps,
        ProtoPreset::Svooc,
    ] {
        let (u, v, q) = resolve_effective_proto_switches(&cfg, p);
        assert!(u != 0 || v != 0 || q != 0, "all protocols disabled for {:?}", p);
    }
}

#[test]
fn test_2e2_proto_preset_active_and_zero_wait_guard() {
    use crate::charge_limit::{temp_full_active, UnplugDebounceTracker};
    use crate::proto_preset::{proto_preset_active, proto_preset_set, ProtoPreset};
    let (base, env) = make_temp_env("2e2_guard");
    assert!(!temp_full_active(&env));
    assert!(!proto_preset_active(&env));
    assert!(!(temp_full_active(&env) || proto_preset_active(&env)));
    assert!(proto_preset_set(&env, ProtoPreset::Pps));
    assert!(proto_preset_active(&env));
    let mut tr = UnplugDebounceTracker::default();
    assert!(!tr.observe(false, 1000));
    assert!(!tr.observe(false, 4500));
    assert!(tr.observe(false, 5100));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2e2_unplug_cleanup_clears_preset_and_restores_nodes() {
    use crate::proto_preset::{proto_preset_set, resolve_effective_proto_switches, ProtoPreset};
    use crate::sys::read_trimmed;
    let (base, env) = make_temp_env("2e2_unplug_cleanup");
    fs::write(
        &env.conf_path,
        "UFCS_ENABLE=1\nVOOC_ENABLE=1\nPPS_ENABLE=0\n",
    )
    .unwrap();
    assert!(proto_preset_set(&env, ProtoPreset::Pps));
    let (cfg, _) = load_config_and_policy(&env);
    let (u, v, p) = resolve_effective_proto_switches(&cfg, ProtoPreset::Pps);
    assert!(sync_protocol_disables(&env, u, v, p));
    assert_eq!(
        read_trimmed(&env.vot_dir.join("UFCS_DISABLE/force_active")).as_deref(),
        Some("1")
    );
    assert_eq!(
        read_trimmed(&env.vot_dir.join("VOOC_DISABLE/force_active")).as_deref(),
        Some("1")
    );
    assert_eq!(
        read_trimmed(&env.vot_dir.join("PPS_DISABLE/force_active")).as_deref(),
        Some("0")
    );
    let log = env.log_file();
    assert!(crate::service::clear_unplug_runtime_state(&env, &log));
    assert!(!env.proto_preset_file().exists());
    assert_eq!(
        read_trimmed(&env.vot_dir.join("UFCS_DISABLE/force_active")).as_deref(),
        Some("0")
    );
    assert_eq!(
        read_trimmed(&env.vot_dir.join("VOOC_DISABLE/force_active")).as_deref(),
        Some("0")
    );
    assert_eq!(
        read_trimmed(&env.vot_dir.join("PPS_DISABLE/force_active")).as_deref(),
        Some("1")
    );
    let logtxt = fs::read_to_string(&log).unwrap();
    assert!(logtxt.contains("PROTO_PRESET cleared"), "{}", logtxt);
    assert!(logtxt.contains("PROTO_PRESET restore"), "{}", logtxt);
    let _ = fs::remove_dir_all(&base);
}

fn mk_release_hw(apply_proto_switches: bool, clear_proto_disables: bool) -> crate::control::DesiredHw {
    use crate::control::{ControlOut, DesiredHooks, DesiredHw};
    DesiredHw {
        control: ControlOut::Released { clear_proto_disables },
        chg_disable: false,
        apply_proto_switches,
        ht_hold: false,
        mmi_suspend: false,
        fv_target: 0,
        gauge_rate: 0,
        hooks: DesiredHooks {
            full: false,
            ladder: false,
            ladder_mv: 0,
            warm: false,
            pdo: false,
            svooc_full: false,
            svooc_warm: false,
            svooc_init_cap_ma: 0,
            pps_unlock_55w: false,
            pps_unlock_canary: false,
            pps_ibat_target_ma: 0,
            shell_inject_val: None,
        },
    }
}

#[test]
fn test_2e2_reconciler_uses_effective_switches() {
    use crate::control::TickOutput;
    use crate::proto_preset::{proto_preset_set, ProtoPreset};
    use crate::sys::read_trimmed;
    let (base, env) = make_temp_env("2e2_reconciler_preset");
    fs::write(
        &env.conf_path,
        "UFCS_ENABLE=1\nVOOC_ENABLE=1\nPPS_ENABLE=1\n",
    )
    .unwrap();
    assert!(proto_preset_set(&env, ProtoPreset::Pps));
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.apply_tick_output(TickOutput {
        hw: mk_release_hw(true, false),
        events: vec![],
        sleep_ms: 0,
        exit_code: None,
    });
    assert_eq!(
        read_trimmed(&env.vot_dir.join("UFCS_DISABLE/force_val")).as_deref(),
        Some("1")
    );
    assert_eq!(
        read_trimmed(&env.vot_dir.join("VOOC_DISABLE/force_val")).as_deref(),
        Some("1")
    );
    assert_eq!(
        read_trimmed(&env.vot_dir.join("PPS_DISABLE/force_val")).as_deref(),
        Some("0")
    );
    // 高温交还原厂路径（apply_proto_switches=false）不覆写预设：全部协议节点清零
    ctl.apply_tick_output(TickOutput {
        hw: mk_release_hw(false, true),
        events: vec![],
        sleep_ms: 0,
        exit_code: None,
    });
    assert_eq!(
        read_trimmed(&env.vot_dir.join("UFCS_DISABLE/force_val")).as_deref(),
        Some("0")
    );
    assert_eq!(
        read_trimmed(&env.vot_dir.join("PPS_DISABLE/force_val")).as_deref(),
        Some("0")
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2e2_restore_temp_proto_disable_respects_preset() {
    use crate::proto_preset::{proto_preset_set, ProtoPreset};
    use crate::sys::read_trimmed;
    let (base, env) = make_temp_env("2e2_restore_preset");
    fs::write(
        &env.conf_path,
        "UFCS_ENABLE=1\nVOOC_ENABLE=1\nPPS_ENABLE=1\nTIMER_RESET_ENABLE=1\n",
    )
    .unwrap();
    fs::write(&env.proc_modules, "cvchg 1 0 - Live 0x0\n").unwrap();
    assert!(proto_preset_set(&env, ProtoPreset::Ufcs));
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    assert!(ctl.temp_isolate_disable_node("PPS_DISABLE"));
    assert!(ctl.temp_isolate_disable_node("VOOC_DISABLE"));
    assert!(ctl.restore_temp_proto_disable());
    // 预设 ufcs = (1,0,0)：VOOC/PPS 禁用，UFCS 可用
    assert_eq!(
        read_trimmed(&env.vot_dir.join("UFCS_DISABLE/force_val")).as_deref(),
        Some("0")
    );
    assert_eq!(
        read_trimmed(&env.vot_dir.join("VOOC_DISABLE/force_val")).as_deref(),
        Some("1")
    );
    assert_eq!(
        read_trimmed(&env.vot_dir.join("PPS_DISABLE/force_val")).as_deref(),
        Some("1")
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2e2_webui_proto_preset_contract() {
    let (base, env) = make_temp_env("2e2_webui_contract");
    let (rc, out) = dispatch_webui(&env, &["proto_preset".into(), "get".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("RESULT=ok\n"));
    assert!(out.contains("PROTO_PRESET=auto\n"));
    let (rc, out) = dispatch_webui(
        &env,
        &["proto_preset".into(), "set".into(), "pps".into()],
    );
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("RESULT=ok\n"));
    assert!(out.contains("PROTO_PRESET=pps\n"));
    assert!(out.contains("ONLINE="));
    assert!(out.contains("DEFERRED_HIGH_TEMP="));
    assert!(env.proto_preset_file().is_file());
    let (_, status) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(status.matches("PROTO_PRESET_ACTIVE=").count(), 1);
    assert!(status.contains("PROTO_PRESET_ACTIVE=pps\n"));
    let (rc, out) = dispatch_webui(&env, &["proto_preset".into(), "clear".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("PROTO_PRESET=auto\n"));
    assert!(!env.proto_preset_file().exists());
    let (rc, _) = dispatch_webui(
        &env,
        &["proto_preset".into(), "set".into(), "bogus".into()],
    );
    assert_eq!(rc, 1);
    assert!(!env.proto_preset_file().exists());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2e2_set_conf_protocol_change_respects_preset() {
    use crate::proto_preset::{proto_preset_set, ProtoPreset};
    use crate::sys::read_trimmed;
    let (base, env) = make_temp_env("2e2_setconf_preset");
    fs::write(
        &env.conf_path,
        "UFCS_ENABLE=1\nVOOC_ENABLE=1\nPPS_ENABLE=1\n",
    )
    .unwrap();
    assert!(proto_preset_set(&env, ProtoPreset::Pps));
    let (rc, out) = dispatch_webui(&env, &["set_conf".into(), "UFCS_ENABLE=0".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert_eq!(
        read_trimmed(&env.vot_dir.join("UFCS_DISABLE/force_val")).as_deref(),
        Some("1")
    );
    assert_eq!(
        read_trimmed(&env.vot_dir.join("VOOC_DISABLE/force_val")).as_deref(),
        Some("1")
    );
    assert_eq!(
        read_trimmed(&env.vot_dir.join("PPS_DISABLE/force_val")).as_deref(),
        Some("0")
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2e2_cleanup_transient_files_removes_preset() {
    use crate::proto_preset::{proto_preset_set, ProtoPreset};
    let (base, env) = make_temp_env("2e2_cleanup_transient");
    assert!(proto_preset_set(&env, ProtoPreset::Svooc));
    assert!(env.proto_preset_file().is_file());
    crate::service::cleanup_transient_files(&env, false);
    assert!(!env.proto_preset_file().exists());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2e2_stop_and_clear_and_clear_forces_reset_preset() {
    use crate::proto_preset::{proto_preset_active, proto_preset_read, proto_preset_set, ProtoPreset};
    let (base, env) = make_temp_env("2e2_clear_preset");
    assert!(proto_preset_set(&env, ProtoPreset::Pps));
    let (rc, out) = dispatch_webui(&env, &["stop_and_clear".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(!env.proto_preset_file().exists());
    assert!(!proto_preset_active(&env));
    assert_eq!(proto_preset_read(&env), ProtoPreset::Auto);
    assert!(proto_preset_set(&env, ProtoPreset::Ufcs));
    let (rc, out) = dispatch_webui(&env, &["clear_forces".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(!env.proto_preset_file().exists());
    assert_eq!(proto_preset_read(&env), ProtoPreset::Auto);
    let _ = fs::remove_dir_all(&base);
}

// ==================== V3.1.0 2C：分时段 / 夜间慢充调度单测 ====================

fn night_obs(now_ms: u64, hhmm: Option<u16>, ct: i64, soc: i64, temp: i64) -> TickObs {
    let mut o = charge_limit_obs(now_ms, ct, soc, temp);
    o.local_hhmm = hhmm;
    o
}

#[test]
fn test_2c_config_night_defaults_bounds_sanitize_template() {
    use crate::config::{render_default_conf_for_policy, Config};
    use crate::device::DevicePolicy;
    let policy = DevicePolicy::op13_baseline();
    let cfg = Config::default_for(&policy);
    assert_eq!(cfg.night_mode_enable, 0);
    assert_eq!(cfg.night_start_hm, "23:00");
    assert_eq!(cfg.night_end_hm, "07:00");
    assert_eq!(cfg.night_thermal_target, 380);
    assert_eq!(cfg.night_cap_max, 0);

    let mut c = Config::default();
    assert!(c.set_var("NIGHT_MODE_ENABLE", "1").is_ok());
    assert!(c.set_var("NIGHT_START_HM", "01:00").is_ok());
    assert!(c.set_var("NIGHT_END_HM", "06:00").is_ok());
    assert!(c.set_var("NIGHT_THERMAL_TARGET", "300").is_ok());
    assert!(c.set_var("NIGHT_THERMAL_TARGET", "500").is_ok());
    assert!(c.set_var("NIGHT_CAP_MAX", "1000").is_ok());
    assert!(c.set_var("NIGHT_CAP_MAX", "9100").is_ok());
    assert!(c.set_var("NIGHT_CAP_MAX", "0").is_ok());
    for bad in ["24:00", "7:00", "23:60", "25:00", "aa:bb", "2300", "23:0"] {
        assert!(
            c.set_var("NIGHT_START_HM", bad).is_err(),
            "bad HM accepted: {}",
            bad
        );
    }
    assert!(c.set_var("NIGHT_MODE_ENABLE", "2").is_err());

    // start == end 且启用 → validate 拒绝
    let eq = Config {
        night_mode_enable: 1,
        night_start_hm: "23:00".to_string(),
        night_end_hm: "23:00".to_string(),
        ..Config::default()
    };
    assert!(eq.validate_for(&policy).is_err());

    let mut bad = Config {
        night_thermal_target: 299,
        ..Config::default()
    };
    assert!(bad.validate_for(&policy).is_err());
    bad.night_thermal_target = 501;
    assert!(bad.validate_for(&policy).is_err());
    bad.night_thermal_target = 380;
    bad.night_cap_max = 999;
    assert!(bad.validate_for(&policy).is_err());
    bad.night_cap_max = 9101;
    assert!(bad.validate_for(&policy).is_err());
    bad.night_cap_max = 0;
    bad.night_start_hm = "7:00".to_string();
    assert!(bad.validate_for(&policy).is_err());

    // sanitize：越界回落；enable=1 且 start==end → 关闭 enable 并回落默认窗口
    let mut san = Config {
        night_mode_enable: 9,
        night_start_hm: "23:00".to_string(),
        night_end_hm: "23:00".to_string(),
        night_thermal_target: 999,
        night_cap_max: 999,
        ..Config::default()
    };
    san.night_mode_enable = 1;
    san.sanitize_for(&policy);
    assert_eq!(san.night_mode_enable, 0);
    assert_eq!(san.night_start_hm, "23:00");
    assert_eq!(san.night_end_hm, "07:00");
    assert_eq!(san.night_thermal_target, 380);
    assert_eq!(san.night_cap_max, 0);

    let kv = cfg.emit_cfg_kv();
    for k in [
        "CFG_NIGHT_MODE_ENABLE=0",
        "CFG_NIGHT_START_HM=23:00",
        "CFG_NIGHT_END_HM=07:00",
        "CFG_NIGHT_THERMAL_TARGET=380",
        "CFG_NIGHT_CAP_MAX=0",
    ] {
        assert!(kv.contains(k), "missing {} in {}", k, kv);
    }
    let tpl = render_default_conf_for_policy(&policy);
    for k in [
        "NIGHT_MODE_ENABLE=0",
        "NIGHT_START_HM=23:00",
        "NIGHT_END_HM=07:00",
        "NIGHT_THERMAL_TARGET=380",
        "NIGHT_CAP_MAX=0",
    ] {
        assert!(tpl.contains(k), "missing {} in template", k);
    }
}

#[test]
fn test_2c_night_window_cross_midnight_boundaries() {
    use crate::night_mode::is_in_night_window;
    let (start, end) = (2300u16, 700u16);
    assert!(!is_in_night_window(2259, start, end));
    assert!(is_in_night_window(2300, start, end));
    assert!(is_in_night_window(0, start, end));
    assert!(is_in_night_window(659, start, end));
    assert!(!is_in_night_window(700, start, end));
    assert!(!is_in_night_window(1200, start, end));
    // 非法/相等窗口恒 false
    assert!(!is_in_night_window(2300, 2300, 2300));
    assert!(!is_in_night_window(2400, start, end));
}

#[test]
fn test_2c_night_window_same_day_boundaries() {
    use crate::night_mode::is_in_night_window;
    let (start, end) = (100u16, 600u16);
    assert!(!is_in_night_window(59, start, end));
    assert!(is_in_night_window(100, start, end));
    assert!(is_in_night_window(559, start, end));
    assert!(!is_in_night_window(600, start, end));
    assert!(!is_in_night_window(1200, start, end));
    assert!(!is_in_night_window(100, 100, 100));
    assert!(!is_in_night_window(100, 760, 600));
}

#[test]
fn test_2c_local_hhmm_if_locked_failsafe_and_override() {
    use crate::sys::resolve_local_hhmm_if_locked;
    let epoch = 1_767_225_600u64; // 2026-01-01T00:00:00Z
    assert_eq!(resolve_local_hhmm_if_locked(epoch, 0, false, None), None);
    assert_eq!(resolve_local_hhmm_if_locked(epoch, 28800, true, None), Some(800));
    assert_eq!(
        resolve_local_hhmm_if_locked(epoch, 28800, false, Some("28800")),
        Some(800)
    );
    assert_eq!(
        resolve_local_hhmm_if_locked(epoch, -18000, false, Some("-18000")),
        Some(1900)
    );
    assert_eq!(resolve_local_hhmm_if_locked(epoch, 0, false, Some("50401")), None);
    assert_eq!(resolve_local_hhmm_if_locked(epoch, 0, false, Some("-50401")), None);
    assert_eq!(resolve_local_hhmm_if_locked(epoch, 0, false, Some("abc")), None);
    assert_eq!(
        resolve_local_hhmm_if_locked(epoch, 28800, true, Some("abc")),
        Some(800)
    );
    // 跨午夜 UTC+8：UTC 16:00 → 本地次日 00:00
    assert_eq!(
        resolve_local_hhmm_if_locked(epoch - 8 * 3600, 28800, true, None),
        Some(0)
    );
}

#[test]
fn test_2c_night_clamp_conservative_and_bright_cap_min() {
    use crate::config::Config;
    use crate::night_mode::{apply_night_cap, evaluate_night_mode};
    let cfg = Config {
        thermal_target: 430,
        night_mode_enable: 1,
        night_start_hm: "23:00".to_string(),
        night_end_hm: "07:00".to_string(),
        night_thermal_target: 450,
        night_cap_max: 3000,
        ..Config::default()
    };
    let st = evaluate_night_mode(&cfg, Some(2300));
    assert!(st.active);
    assert_eq!(st.eff_thermal_target, 430, "night must never raise target");
    assert_eq!(st.eff_cap_max, 3000);
    assert_eq!(apply_night_cap(8000, 3000), 3000, "bright cap 8000 min night 3000");
    assert_eq!(apply_night_cap(5000, 0), 5000);
    let off = evaluate_night_mode(&cfg, Some(700));
    assert!(!off.active);
    assert_eq!(off.eff_thermal_target, 430);
    assert_eq!(off.eff_cap_max, 0);
    let none = evaluate_night_mode(&cfg, None);
    assert!(!none.active);
    assert_eq!(none.eff_cap_max, 0);
}

#[test]
fn test_2c_engine_night_enter_cap_and_exit_recovery() {
    use crate::control::engine::TickEvent;
    for night_cap in [0i64, 3000] {
        let (base, env) = make_temp_env(&format!("2c_night_cap_{}", night_cap));
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        ctl.engine.cfg.thermal_target = 450;
        ctl.engine.cfg.night_mode_enable = 1;
        ctl.engine.cfg.night_start_hm = "23:00".to_string();
        ctl.engine.cfg.night_end_hm = "07:00".to_string();
        ctl.engine.cfg.night_thermal_target = 380;
        ctl.engine.cfg.night_cap_max = night_cap;
        let count_log = |ev: &[TickEvent], needle: &str| {
            ev.iter()
                .filter(|e| matches!(e, TickEvent::Log(s) if s.contains(needle)))
                .count()
        };

        let out = ctl.engine.step_tick(&night_obs(1000, Some(2300), 15, 50, 350));
        assert!(ctl.engine.state_snapshot().night_active, "cap={}", night_cap);
        assert_eq!(ctl.engine.effective_thermal_target(), 380);
        if night_cap > 0 {
            assert!(
                ctl.engine.cap_current <= night_cap,
                "cap={} cur={}",
                night_cap,
                ctl.engine.cap_current
            );
        } else {
            assert!(
                ctl.engine.cap_current > 3000,
                "night_cap=0 must not cap current: {}",
                ctl.engine.cap_current
            );
        }
        assert_eq!(count_log(&out.events, "NIGHT_MODE_ENTER"), 1);
        // 连续同值不重复日志
        let out2 = ctl.engine.step_tick(&night_obs(3000, Some(2300), 15, 50, 350));
        assert_eq!(count_log(&out2.events, "NIGHT_MODE_ENTER"), 0);

        // 模拟夜间热控已降档
        assert!(
            ctl.engine.session.thermal.init,
            "thermal must be initialized after engaging"
        );
        ctl.engine.session.thermal.ith_cur = 1500;
        ctl.engine.session.thermal.ceil = 1500;

        let out3 = ctl.engine.step_tick(&night_obs(5000, Some(700), 15, 50, 350));
        assert!(!ctl.engine.state_snapshot().night_active);
        assert_eq!(ctl.engine.effective_thermal_target(), 450);
        assert!(
            ctl.engine.cap_current > night_cap.max(3000),
            "cap must restore day value: cap={} cur={}",
            night_cap,
            ctl.engine.cap_current
        );
        assert_eq!(
            ctl.engine.session.thermal.ith_cur, ctl.engine.cap_current,
            "night exit must lift thermal ceiling after update_cap"
        );
        assert_eq!(count_log(&out3.events, "NIGHT_MODE_EXIT"), 1);

        // 关闭 NIGHT_MODE_ENABLE 立即恢复
        let _ = ctl.engine.step_tick(&night_obs(7000, Some(2300), 15, 50, 350));
        assert!(ctl.engine.state_snapshot().night_active);
        ctl.engine.cfg.night_mode_enable = 0;
        let out5 = ctl.engine.step_tick(&night_obs(9000, Some(2300), 15, 50, 350));
        assert!(!ctl.engine.state_snapshot().night_active);
        assert_eq!(ctl.engine.effective_thermal_target(), 450);
        assert!(ctl.engine.cap_current > night_cap.max(3000));
        assert_eq!(count_log(&out5.events, "NIGHT_MODE_EXIT"), 1);
        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn test_2c_engine_night_none_hhmm_no_trigger() {
    let (base, env) = make_temp_env("2c_night_none");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.engine.cfg.night_mode_enable = 1;
    ctl.engine.cfg.night_start_hm = "00:00".to_string();
    ctl.engine.cfg.night_end_hm = "23:59".to_string();
    ctl.engine.cfg.night_cap_max = 2000;
    let _ = ctl.engine.step_tick(&night_obs(1000, None, 15, 50, 350));
    assert!(!ctl.engine.state_snapshot().night_active);
    assert!(ctl.engine.cap_current > 2000);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2c_limit_attribution_night_not_dtbo_3a() {
    use crate::control::engine::{ChargePhase, HoldState};
    let (base, env) = make_temp_env("2c_attr");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.engine.batt.wired_online = 1;
    ctl.engine.batt.charge_type = 8;
    ctl.engine.batt.ui_soc = 50;
    ctl.engine.dtbo_pps_5a = false;
    ctl.engine.cfg.pps_5a_enable = 1;
    ctl.engine.cfg.night_cap_max = 3000;
    ctl.engine.cap_current = 3000;
    ctl.engine.session.night_active = true;
    assert_eq!(ctl.engine.limit_attribution().code, "night_mode");
    ctl.engine.session.night_active = false;
    assert_eq!(ctl.engine.limit_attribution().code, "dtbo_3a");
    ctl.engine.session.night_active = true;
    ctl.engine.phase = ChargePhase::Hold(HoldState::FailsafeLatch {
        calm_since_ms: 0,
        rest_since_ms: 0,
    });
    assert_eq!(ctl.engine.limit_attribution().code, "failsafe");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2c_webui_status_night_contract() {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    struct Restore(Option<String>);
    impl Drop for Restore {
        fn drop(&mut self) {
            match &self.0 {
                Some(v) => std::env::set_var("CVCHG_TZ_OFFSET_SECS", v),
                None => std::env::remove_var("CVCHG_TZ_OFFSET_SECS"),
            }
        }
    }
    let (base, env) = make_temp_env("2c_webui");
    let old = std::env::var("CVCHG_TZ_OFFSET_SECS").ok();
    let _r = Restore(old);
    // 计算使本地时间落到 23:30 的合法偏移（±14h 内）
    let now = crate::sys::epoch_secs();
    let target = 23 * 3600 + 30 * 60;
    let mut off = target as i64 - (now % 86400) as i64;
    while off > 50400 {
        off -= 86400;
    }
    while off < -50400 {
        off += 86400;
    }
    std::env::set_var("CVCHG_TZ_OFFSET_SECS", off.to_string());
    assert!(conf_update_keys(
        &env,
        &[
            "NIGHT_MODE_ENABLE=1".to_string(),
            "NIGHT_START_HM=23:00".to_string(),
            "NIGHT_END_HM=07:00".to_string(),
            "NIGHT_THERMAL_TARGET=380".to_string(),
            "NIGHT_CAP_MAX=3000".to_string(),
        ],
        false
    ));
    let (rc, out) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    let mut seen = std::collections::HashSet::new();
    let mut dup = Vec::new();
    let mut kv = std::collections::HashMap::new();
    for line in out.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if !seen.insert(k.to_string()) {
                dup.push(k.to_string());
            }
            kv.insert(k, v);
        }
    }
    assert!(dup.is_empty(), "duplicate keys: {:?}", dup);
    for k in [
        "CFG_NIGHT_MODE_ENABLE",
        "CFG_NIGHT_START_HM",
        "CFG_NIGHT_END_HM",
        "CFG_NIGHT_THERMAL_TARGET",
        "CFG_NIGHT_CAP_MAX",
        "NIGHT_MODE_ACTIVE",
        "NIGHT_EFF_THERMAL_TARGET",
        "NIGHT_EFF_CAP_MAX",
    ] {
        assert!(kv.contains_key(k), "missing status key {}", k);
    }
    assert_eq!(kv.get("NIGHT_MODE_ACTIVE").copied(), Some("1"));
    assert_eq!(kv.get("NIGHT_EFF_CAP_MAX").copied(), Some("3000"));
    assert_eq!(kv.get("NIGHT_EFF_THERMAL_TARGET").copied(), Some("380"));

    assert!(conf_update_keys(
        &env,
        &["NIGHT_MODE_ENABLE=0".to_string()],
        false
    ));
    let (_, out2) = dispatch_webui(&env, &["status".into()]);
    let kv2: std::collections::HashMap<&str, &str> =
        out2.lines().filter_map(|l| l.split_once('=')).collect();
    assert_eq!(kv2.get("NIGHT_MODE_ACTIVE").copied(), Some("0"));
    assert_eq!(kv2.get("NIGHT_EFF_CAP_MAX").copied(), Some("0"));
    let _ = fs::remove_dir_all(&base);
}

// ==================== V3.1.0 2D：前台应用联动充电策略单测 ====================

fn app_charge_obs(
    now_ms: u64,
    ct: i64,
    soc: i64,
    temp: i64,
    pkg: &str,
    rule: crate::app_charge::AppChargeProfile,
    screen_on: bool,
) -> TickObs {
    let mut o = charge_limit_obs(now_ms, ct, soc, temp);
    o.screen_on = screen_on;
    o.app_charge_fg_pkg = Some(pkg.to_string());
    o.app_charge_rule = Some(rule);
    o
}

#[test]
fn test_2d_config_app_charge_defaults_bounds_sanitize_template() {
    use crate::config::{render_default_conf_for_policy, Config};
    use crate::device::DevicePolicy;
    let policy = DevicePolicy::op13_baseline();
    let cfg = Config::default_for(&policy);
    assert_eq!(cfg.app_charge_enable, 0);
    assert_eq!(cfg.app_charge_gentle_thermal, 390);
    assert_eq!(cfg.app_charge_cap_ma, 3000);
    assert_eq!(cfg.app_charge_bypass_min_soc, 20);

    let mut c = Config::default();
    assert!(c.set_var("APP_CHARGE_ENABLE", "1").is_ok());
    assert!(c.set_var("APP_CHARGE_GENTLE_THERMAL", "300").is_ok());
    assert!(c.set_var("APP_CHARGE_GENTLE_THERMAL", "500").is_ok());
    assert!(c.set_var("APP_CHARGE_CAP_MA", "1000").is_ok());
    assert!(c.set_var("APP_CHARGE_CAP_MA", "9100").is_ok());
    assert!(c.set_var("APP_CHARGE_BYPASS_MIN_SOC", "10").is_ok());
    assert!(c.set_var("APP_CHARGE_BYPASS_MIN_SOC", "90").is_ok());
    assert!(c.validate_for(&policy).is_ok());
    assert!(c.set_var("APP_CHARGE_ENABLE", "2").is_err());

    let bad = Config {
        app_charge_enable: 2,
        ..Config::default()
    };
    assert!(bad.validate_for(&policy).is_err());
    let bad = Config {
        app_charge_gentle_thermal: 299,
        ..Config::default()
    };
    assert!(bad.validate_for(&policy).is_err());
    let bad = Config {
        app_charge_gentle_thermal: 501,
        ..Config::default()
    };
    assert!(bad.validate_for(&policy).is_err());
    let bad = Config {
        app_charge_cap_ma: 999,
        ..Config::default()
    };
    assert!(bad.validate_for(&policy).is_err());
    let bad = Config {
        app_charge_cap_ma: 9101,
        ..Config::default()
    };
    assert!(bad.validate_for(&policy).is_err());
    let bad = Config {
        app_charge_bypass_min_soc: 9,
        ..Config::default()
    };
    assert!(bad.validate_for(&policy).is_err());
    let bad = Config {
        app_charge_bypass_min_soc: 91,
        ..Config::default()
    };
    assert!(bad.validate_for(&policy).is_err());

    let mut san = Config {
        app_charge_enable: 9,
        app_charge_gentle_thermal: 999,
        app_charge_cap_ma: 1,
        app_charge_bypass_min_soc: 100,
        ..Config::default()
    };
    san.sanitize_for(&policy);
    assert_eq!(san.app_charge_enable, 0);
    assert_eq!(san.app_charge_gentle_thermal, 390);
    assert_eq!(san.app_charge_cap_ma, 3000);
    assert_eq!(san.app_charge_bypass_min_soc, 20);

    let kv = cfg.emit_cfg_kv();
    for k in [
        "CFG_APP_CHARGE_ENABLE=0",
        "CFG_APP_CHARGE_GENTLE_THERMAL=390",
        "CFG_APP_CHARGE_CAP_MA=3000",
        "CFG_APP_CHARGE_BYPASS_MIN_SOC=20",
    ] {
        assert!(kv.contains(k), "missing {} in {}", k, kv);
    }
    let tpl = render_default_conf_for_policy(&policy);
    for k in [
        "APP_CHARGE_ENABLE=0",
        "APP_CHARGE_GENTLE_THERMAL=390",
        "APP_CHARGE_CAP_MA=3000",
        "APP_CHARGE_BYPASS_MIN_SOC=20",
    ] {
        assert!(tpl.contains(k), "missing {} in template", k);
    }
}

#[test]
fn test_2d_app_charge_rules_parse_and_validate() {
    use crate::app_charge::{lookup_rule, parse_rules, valid_pkg, AppChargeProfile};
    let txt = "# comment\n\ncom.foo=gentle\ncom.bar.apk=cap\nbad pkg=gentle\ncom.x=weird\ncom.y=bypass # inline\n=gentle\ncom.foo=bypass\n";
    let rules = parse_rules(txt);
    assert_eq!(rules.len(), 3);
    assert_eq!(
        lookup_rule(&rules, "com.foo"),
        Some(AppChargeProfile::Bypass)
    );
    assert_eq!(lookup_rule(&rules, "com.bar"), Some(AppChargeProfile::Cap));
    assert_eq!(lookup_rule(&rules, "com.y"), Some(AppChargeProfile::Bypass));
    assert_eq!(lookup_rule(&rules, "bad pkg"), None);
    assert_eq!(lookup_rule(&rules, "com.x"), None);
    assert!(!valid_pkg("bad pkg"));
    assert!(!valid_pkg("a;rm"));
    assert!(!valid_pkg(""));
    assert!(valid_pkg("com.example_app.v2"));
}

#[test]
fn test_2d_evaluate_app_charge_matrix() {
    use crate::app_charge::{evaluate_app_charge, AppChargeInput, AppChargeProfile};
    let base = |rule: Option<AppChargeProfile>,
                screen_on: bool,
                plc_on: bool,
                ui_soc: i64,
                mmi: bool| AppChargeInput {
        enable: true,
        screen_on,
        fg_pkg: Some("com.game"),
        rule,
        gentle_thermal: 390,
        cap_ma: 3000,
        bypass_min_soc: 20,
        plc_on,
        ui_soc,
        mmi_supported: mmi,
        was_low_soc: false,
    };
    let off = evaluate_app_charge(AppChargeInput {
        enable: false,
        ..base(Some(AppChargeProfile::Gentle), true, false, 50, true)
    });
    assert!(!off.active);
    assert_eq!(off.tag, "off");
    let off = evaluate_app_charge(base(Some(AppChargeProfile::Gentle), false, false, 50, true));
    assert!(!off.active);
    assert_eq!(off.tag, "off");
    let off = evaluate_app_charge(base(None, true, false, 50, true));
    assert!(!off.active);
    assert_eq!(off.tag, "off");
    let def = evaluate_app_charge(base(Some(AppChargeProfile::Default), true, false, 50, true));
    assert!(!def.active);
    assert_eq!(def.tag, "default");

    let g = evaluate_app_charge(base(Some(AppChargeProfile::Gentle), true, false, 50, true));
    assert!(g.active);
    assert_eq!(g.tag, "gentle");
    assert_eq!(g.thermal_cap, Some(390));
    assert_eq!(g.curr_cap, None);
    assert!(!g.mmi_suspend);

    let c = evaluate_app_charge(base(Some(AppChargeProfile::Cap), true, false, 50, true));
    assert!(c.active);
    assert_eq!(c.tag, "cap");
    assert_eq!(c.curr_cap, Some(3000));
    assert_eq!(c.thermal_cap, None);
    assert!(!c.mmi_suspend);

    let b = evaluate_app_charge(base(Some(AppChargeProfile::Bypass), true, true, 50, true));
    assert!(b.active);
    assert_eq!(b.tag, "bypass");
    assert!(b.hold_plc);
    assert!(!b.mmi_suspend);
    assert_eq!(b.curr_cap, None);

    let b = evaluate_app_charge(base(Some(AppChargeProfile::Bypass), true, false, 19, true));
    assert_eq!(b.tag, "bypass_low_soc");
    assert_eq!(b.curr_cap, Some(3000));
    assert!(!b.mmi_suspend);
    assert!(b.want_bypass);

    let b = evaluate_app_charge(base(Some(AppChargeProfile::Bypass), true, false, 50, false));
    assert_eq!(b.tag, "bypass_unavail");
    assert_eq!(b.curr_cap, Some(3000));
    assert!(!b.mmi_suspend);

    let b = evaluate_app_charge(base(Some(AppChargeProfile::Bypass), true, false, 50, true));
    assert_eq!(b.tag, "bypass");
    assert!(b.mmi_suspend);
    assert!(!b.hold_plc);
}

#[test]
fn test_2d_touch_fg_plan_matrix_and_clear() {
    use crate::touch::{
        clear_fg_cache, fg_refresh_due, plan_app_charge_fg, refresh_fg_if_due, AppChargeFgAction,
    };
    assert_eq!(
        plan_app_charge_fg(1, 1, 0, true, true),
        AppChargeFgAction::None
    );
    assert_eq!(
        plan_app_charge_fg(0, 0, 0, false, false),
        AppChargeFgAction::None
    );
    assert_eq!(
        plan_app_charge_fg(0, 0, 1, false, true),
        AppChargeFgAction::Clear
    );
    assert_eq!(
        plan_app_charge_fg(1, 1, 1, false, true),
        AppChargeFgAction::Clear
    );
    assert_eq!(
        plan_app_charge_fg(1, 0, 1, false, false),
        AppChargeFgAction::Clear
    );
    assert_eq!(
        plan_app_charge_fg(1, 1, 1, true, true),
        AppChargeFgAction::None
    );
    assert_eq!(
        plan_app_charge_fg(0, 1, 1, true, true),
        AppChargeFgAction::Refresh
    );
    assert_eq!(
        plan_app_charge_fg(0, 0, 1, true, false),
        AppChargeFgAction::Refresh
    );
    assert_eq!(
        plan_app_charge_fg(1, 0, 1, true, true),
        AppChargeFgAction::Refresh
    );
    assert_eq!(
        plan_app_charge_fg(1, 1, 1, true, false),
        AppChargeFgAction::Refresh
    );

    assert!(!fg_refresh_due(0, 0, 6));
    assert!(fg_refresh_due(100, 0, 6));
    assert!(fg_refresh_due(100, 94, 6));
    assert!(!fg_refresh_due(100, 95, 6));
    assert!(fg_refresh_due(100, 200, 6));

    let (base, env) = make_temp_env("2d_touch_fg");
    let fg = env.log_dir.join(".touch_fg");
    let ts = env.log_dir.join(".touch_fg.ts");
    fs::write(&fg, "com.foo\n").unwrap();
    fs::write(&ts, "100\n").unwrap();
    assert!(!refresh_fg_if_due(&env, 101));
    assert!(fg.exists());
    clear_fg_cache(&env);
    assert!(!fg.exists());
    assert!(!ts.exists());
    clear_fg_cache(&env);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2d_app_charge_rules_cache_refresh() {
    use crate::app_charge::{AppChargeProfile, AppChargeRulesCache};
    let (base, env) = make_temp_env("2d_rules_cache");
    let path = env.mod_dir.join("app_charge_rules.conf");
    let mut cache = AppChargeRulesCache::default();
    cache.refresh_from_file(&path);
    assert_eq!(cache.lookup("com.foo"), None);
    fs::write(&path, "com.foo=gentle\n").unwrap();
    cache.refresh_from_file(&path);
    assert_eq!(cache.lookup("com.foo"), Some(AppChargeProfile::Gentle));
    fs::write(&path, "com.foo=bypass\ncom.bar=cap\n").unwrap();
    cache.refresh_from_file(&path);
    assert_eq!(cache.lookup("com.foo"), Some(AppChargeProfile::Bypass));
    assert_eq!(cache.lookup("com.bar"), Some(AppChargeProfile::Cap));
    fs::remove_file(&path).unwrap();
    cache.refresh_from_file(&path);
    assert_eq!(cache.lookup("com.foo"), None);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2d_engine_app_charge_all_profiles_and_recovery() {
    use crate::app_charge::AppChargeProfile;
    let (base, env) = make_temp_env("2d_engine");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.engine.cfg.thermal_target = 450;
    ctl.engine.cfg.app_charge_enable = 1;
    ctl.engine.cfg.app_charge_gentle_thermal = 390;
    ctl.engine.cfg.app_charge_cap_ma = 3000;
    ctl.engine.cfg.app_charge_bypass_min_soc = 20;

    // gentle：压低有效温控目标
    let out = ctl.engine.step_tick(&app_charge_obs(
        1000,
        15,
        50,
        350,
        "com.game",
        AppChargeProfile::Gentle,
        true,
    ));
    assert!(ctl.engine.state_snapshot().app_charge_active);
    assert_eq!(ctl.engine.state_snapshot().app_charge_profile, "gentle");
    assert_eq!(ctl.engine.effective_thermal_target(), 390);
    assert!(!out.hw.mmi_suspend);
    assert!(ctl.engine.session.thermal.init);

    // cap：压低电流上限
    let out = ctl.engine.step_tick(&app_charge_obs(
        3000,
        15,
        50,
        350,
        "com.game",
        AppChargeProfile::Cap,
        true,
    ));
    assert_eq!(ctl.engine.state_snapshot().app_charge_profile, "cap");
    assert!(ctl.engine.cap_current <= 3000, "cap={}", ctl.engine.cap_current);
    assert!(!out.hw.mmi_suspend);

    // cap -> gentle 热切档：释放电流封顶并抬升 ith_cur（无滞留）
    ctl.engine.session.thermal.ith_cur = 1500;
    ctl.engine.session.thermal.ceil = 1500;
    let _ = ctl.engine.step_tick(&app_charge_obs(
        5000,
        15,
        50,
        350,
        "com.game",
        AppChargeProfile::Gentle,
        true,
    ));
    assert!(
        ctl.engine.cap_current > 3000,
        "cap must be released: {}",
        ctl.engine.cap_current
    );
    assert_eq!(
        ctl.engine.session.thermal.ith_cur, ctl.engine.cap_current,
        "cap->gentle must lift ith_cur"
    );
    assert_eq!(ctl.engine.effective_thermal_target(), 390);

    // 切出应用（未命中规则）→ 恢复日间目标
    let mut obs = app_charge_obs(
        7000,
        15,
        50,
        350,
        "com.other",
        AppChargeProfile::Gentle,
        true,
    );
    obs.app_charge_rule = None;
    let _ = ctl.engine.step_tick(&obs);
    assert!(!ctl.engine.state_snapshot().app_charge_active);
    assert_eq!(ctl.engine.effective_thermal_target(), 450);

    // bypass：mmi_suspend=true，绝不碰 CHG_DISABLE
    let out = ctl.engine.step_tick(&app_charge_obs(
        9000,
        15,
        50,
        350,
        "com.game",
        AppChargeProfile::Bypass,
        true,
    ));
    assert!(out.hw.mmi_suspend);
    assert!(!out.hw.chg_disable);
    assert_eq!(ctl.engine.phase_name(), "app_bypass");
    assert_eq!(ctl.engine.state_snapshot().app_charge_profile, "bypass");
    ctl.apply_tick_output(out);
    assert_eq!(fs::read_to_string(&env.mmi_file).unwrap().trim(), "0");
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("CHG_DISABLE/force_active"))
            .unwrap()
            .trim(),
        "0"
    );

    // 息屏 → Off，恢复 mmi 并抬升 ith_cur/ceil
    ctl.engine.session.thermal.ith_cur = 1200;
    ctl.engine.session.thermal.ceil = 1200;
    let out = ctl.engine.step_tick(&app_charge_obs(
        11000,
        15,
        50,
        350,
        "com.game",
        AppChargeProfile::Bypass,
        false,
    ));
    assert!(!out.hw.mmi_suspend);
    assert_ne!(ctl.engine.phase_name(), "app_bypass");
    assert!(!ctl.engine.state_snapshot().app_charge_active);
    assert_eq!(ctl.engine.session.thermal.ith_cur, ctl.engine.cap_current);
    ctl.apply_tick_output(out);
    assert_eq!(fs::read_to_string(&env.mmi_file).unwrap().trim(), "1");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2d_engine_app_bypass_unplug_clears_mmi_suspend() {
    use crate::app_charge::AppChargeProfile;
    let (base, env) = make_temp_env("2d_unplug");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.engine.cfg.app_charge_enable = 1;
    ctl.engine.cfg.app_charge_bypass_min_soc = 20;
    let out = ctl.engine.step_tick(&app_charge_obs(
        1000,
        15,
        50,
        350,
        "com.game",
        AppChargeProfile::Bypass,
        true,
    ));
    assert!(out.hw.mmi_suspend);
    assert_eq!(ctl.engine.phase_name(), "app_bypass");

    let mut obs = app_charge_obs(
        3000,
        15,
        50,
        350,
        "com.game",
        AppChargeProfile::Bypass,
        true,
    );
    obs.usb_online = Some(false);
    if let Some(b) = obs.batt.as_mut() {
        b.wired_online = 0;
    }
    let out = ctl.engine.step_tick(&obs);
    assert!(!out.hw.mmi_suspend);
    assert_ne!(ctl.engine.phase_name(), "app_bypass");
    assert!(!ctl.engine.state_snapshot().app_charge_active);
    assert_eq!(ctl.engine.state_snapshot().app_charge_profile, "off");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2d_engine_priority_with_charge_limit_and_failsafe() {
    use crate::app_charge::AppChargeProfile;
    use crate::control::engine::{ChargePhase, HoldState};
    let (base, env) = make_temp_env("2d_prio");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.engine.cfg.thermal_target = 450;
    ctl.engine.cfg.app_charge_enable = 1;
    ctl.engine.cfg.charge_limit_enable = 1;
    ctl.engine.cfg.charge_limit_soc = 85;
    // soc 90：ChargeLimit 先于 AppCharge bypass
    let out = ctl.engine.step_tick(&app_charge_obs(
        1000,
        15,
        90,
        350,
        "com.game",
        AppChargeProfile::Bypass,
        true,
    ));
    assert_eq!(ctl.engine.phase_name(), "charge_limit");
    assert!(out.hw.mmi_suspend);
    // FAILSAFE 压过一切
    ctl.engine.phase = ChargePhase::Hold(HoldState::FailsafeLatch {
        calm_since_ms: 0,
        rest_since_ms: 0,
    });
    let out = ctl.engine.step_tick(&app_charge_obs(
        3000,
        15,
        90,
        350,
        "com.game",
        AppChargeProfile::Bypass,
        true,
    ));
    assert_eq!(ctl.engine.phase_name(), "failsafe");
    assert!(out.hw.chg_disable);
    assert!(!out.hw.mmi_suspend);
    // 关闭 ChargeLimit 后 AppCharge bypass 接管
    ctl.engine.phase = ChargePhase::Idle;
    ctl.engine.cfg.charge_limit_enable = 0;
    let out = ctl.engine.step_tick(&app_charge_obs(
        5000,
        15,
        90,
        350,
        "com.game",
        AppChargeProfile::Bypass,
        true,
    ));
    assert_eq!(ctl.engine.phase_name(), "app_bypass");
    assert!(out.hw.mmi_suspend);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2d_limit_attribution_app_charge_not_dtbo_3a() {
    use crate::app_charge::AppChargeDecision;
    let (base, env) = make_temp_env("2d_attr");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.engine.batt.wired_online = 1;
    ctl.engine.batt.charge_type = 8;
    ctl.engine.batt.ui_soc = 50;
    ctl.engine.dtbo_pps_5a = false;
    ctl.engine.cfg.pps_5a_enable = 1;
    ctl.engine.cap_current = 3000;
    ctl.engine.session.app_charge = AppChargeDecision {
        active: true,
        curr_cap: Some(3000),
        tag: "cap",
        ..Default::default()
    };
    assert_eq!(ctl.engine.limit_attribution().code, "app_charge");
    ctl.engine.session.night_active = true;
    assert_eq!(ctl.engine.limit_attribution().code, "app_charge");
    ctl.engine.session.app_charge = AppChargeDecision::default();
    assert_eq!(ctl.engine.limit_attribution().code, "night_mode");
    ctl.engine.session.night_active = false;
    assert_eq!(ctl.engine.limit_attribution().code, "dtbo_3a");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2d_webui_app_charge_rules_crud_and_status_contract() {
    let (base, env) = make_temp_env("2d_webui");
    let (rc, out) = dispatch_webui(
        &env,
        &[
            "app_charge_rules".into(),
            "add".into(),
            "com.foo".into(),
            "gentle".into(),
        ],
    );
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("RESULT=ok\n"));
    assert_eq!(
        fs::read_to_string(env.mod_dir.join("app_charge_rules.conf")).unwrap(),
        "com.foo=gentle\n"
    );
    let (rc, _) = dispatch_webui(
        &env,
        &[
            "app_charge_rules".into(),
            "add".into(),
            "com.foo".into(),
            "cap".into(),
        ],
    );
    assert_eq!(rc, 0);
    let (_, list) = dispatch_webui(&env, &["app_charge_rules".into(), "list".into()]);
    assert!(list.contains("RULE_1_PKG=com.foo\n"), "{}", list);
    assert!(list.contains("RULE_1_PROFILE=cap\n"), "{}", list);
    assert!(list.contains("RULE_COUNT=1\n"), "{}", list);
    let (rc, out) = dispatch_webui(
        &env,
        &[
            "app_charge_rules".into(),
            "add".into(),
            "bad pkg".into(),
            "gentle".into(),
        ],
    );
    assert_ne!(rc, 0);
    assert!(out.contains("CODE=bad_pkg\n"), "{}", out);
    let (rc, out) = dispatch_webui(
        &env,
        &[
            "app_charge_rules".into(),
            "add".into(),
            "com.bar".into(),
            "bogus".into(),
        ],
    );
    assert_ne!(rc, 0);
    assert!(out.contains("CODE=bad_profile\n"), "{}", out);
    let (rc, _) = dispatch_webui(
        &env,
        &["app_charge_rules".into(), "del".into(), "com.foo".into()],
    );
    assert_eq!(rc, 0);
    assert_eq!(
        fs::read_to_string(env.mod_dir.join("app_charge_rules.conf")).unwrap(),
        ""
    );
    let (rc, _) = dispatch_webui(&env, &["app_charge_rules".into(), "clear".into()]);
    assert_eq!(rc, 0);
    let (rc, out) = dispatch_webui(&env, &["app_charge_rules".into(), "bogus".into()]);
    assert_ne!(rc, 0);
    assert!(out.contains("CODE=unknown_action\n"));

    assert!(conf_update_keys(
        &env,
        &[
            "APP_CHARGE_ENABLE=1".to_string(),
            "APP_CHARGE_GENTLE_THERMAL=390".to_string(),
            "APP_CHARGE_CAP_MA=3000".to_string(),
            "APP_CHARGE_BYPASS_MIN_SOC=20".to_string(),
        ],
        false
    ));
    fs::write(env.mod_dir.join("app_charge_rules.conf"), "com.foo=gentle\n").unwrap();
    fs::write(env.log_dir.join(".touch_fg"), "com.foo\n").unwrap();
    let (rc, status) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    let mut seen = std::collections::HashSet::new();
    let mut dup = Vec::new();
    let mut kv = std::collections::HashMap::new();
    for line in status.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if !seen.insert(k.to_string()) {
                dup.push(k.to_string());
            }
            kv.insert(k, v);
        }
    }
    assert!(dup.is_empty(), "duplicate keys: {:?}", dup);
    for k in [
        "CFG_APP_CHARGE_ENABLE",
        "CFG_APP_CHARGE_GENTLE_THERMAL",
        "CFG_APP_CHARGE_CAP_MA",
        "CFG_APP_CHARGE_BYPASS_MIN_SOC",
        "APP_CHARGE_ACTIVE",
        "APP_CHARGE_FG_PKG",
        "APP_CHARGE_PROFILE",
        "APP_CHARGE_RULE_COUNT",
    ] {
        assert!(kv.contains_key(k), "missing status key {}", k);
    }
    if crate::sys::screen_is_on(&env) {
        assert_eq!(kv.get("APP_CHARGE_ACTIVE").copied(), Some("1"));
        assert_eq!(kv.get("APP_CHARGE_FG_PKG").copied(), Some("com.foo"));
        assert_eq!(kv.get("APP_CHARGE_PROFILE").copied(), Some("gentle"));
    } else {
        assert_eq!(kv.get("APP_CHARGE_ACTIVE").copied(), Some("0"));
        assert_eq!(kv.get("APP_CHARGE_PROFILE").copied(), Some("off"));
    }
    assert_eq!(kv.get("APP_CHARGE_RULE_COUNT").copied(), Some("1"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2b_hot_disable_charge_limit_restores_mmi() {
    let (base, env) = make_temp_env("2b_cl_hot");
    assert!(conf_update_keys(
        &env,
        &[
            "CHARGE_LIMIT_ENABLE=1".to_string(),
            "CHARGE_LIMIT_SOC=85".to_string(),
            "CHARGE_LIMIT_HYST=3".to_string(),
        ],
        false
    ));
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let out = ctl.engine.step_tick(&charge_limit_obs(1000, 15, 85, 350));
    ctl.apply_tick_output(out);
    assert_eq!(ctl.engine.phase_name(), "charge_limit");
    assert_eq!(fs::read_to_string(&env.mmi_file).unwrap().trim(), "0");
    std::thread::sleep(std::time::Duration::from_millis(15));
    assert!(conf_update_keys(
        &env,
        &["CHARGE_LIMIT_ENABLE=0".to_string()],
        false
    ));
    ctl.reload_conf_if_changed();
    assert_eq!(ctl.engine.cfg.charge_limit_enable, 0);
    let out2 = ctl.engine.step_tick(&charge_limit_obs(3000, 15, 85, 350));
    assert_ne!(ctl.engine.phase_name(), "charge_limit");
    ctl.apply_tick_output(out2);
    assert_eq!(
        fs::read_to_string(&env.mmi_file).unwrap().trim(),
        "1",
        "hot-disabling CHARGE_LIMIT_ENABLE must restore mmi=1 on next tick"
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_2b_webui_temp_full_and_status_contract() {
    let (base, env) = make_temp_env("2b_webui");
    // 准备 mmi=0 以验证开启临时充满时秒恢复
    fs::write(&env.mmi_file, "0\n").unwrap();
    let conf_before = fs::read(&env.conf_path).unwrap();
    let (rc, out) = dispatch_webui(&env, &["charge_limit_temp_full".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("RESULT=ok\n"), "{}", out);
    assert!(out.contains("CODE=ok\n"), "{}", out);
    assert!(out.contains("TEMP_FULL_ONCE_ACTIVE=1\n"), "{}", out);
    assert!(env.temp_full_file().is_file());
    assert_eq!(fs::read(&env.conf_path).unwrap(), conf_before);
    assert_eq!(
        fs::read_to_string(&env.mmi_file).unwrap().trim(),
        "1",
        "temp full enable must restore mmi=1"
    );

    let (rc, out) = dispatch_webui(&env, &["charge_limit_temp_full".into(), "0".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("TEMP_FULL_ONCE_ACTIVE=0\n"), "{}", out);
    assert!(!env.temp_full_file().exists());

    let (rc, out) = dispatch_webui(&env, &["charge_limit_temp_full".into(), "x".into()]);
    assert_ne!(rc, 0);
    assert!(out.contains("RESULT=err\n"), "{}", out);
    assert!(out.contains("CODE=invalid_arg\n"), "{}", out);
    assert!(out.contains("ERR=invalid_arg\n"), "{}", out);
    assert!(out.contains("DETAIL=x\n"), "{}", out);
    assert_eq!(fs::read(&env.conf_path).unwrap(), conf_before);

    // status 契约与无重复键
    let (rc, status) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    let mut seen = std::collections::HashSet::new();
    let mut dup = Vec::new();
    let mut kv = std::collections::HashMap::new();
    for line in status.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if !seen.insert(k.to_string()) {
                dup.push(k.to_string());
            }
            kv.insert(k, v);
        }
    }
    assert!(dup.is_empty(), "duplicate keys: {:?}", dup);
    for k in [
        "CFG_CHARGE_LIMIT_ENABLE",
        "CFG_CHARGE_LIMIT_SOC",
        "CFG_CHARGE_LIMIT_HYST",
        "CFG_CHARGE_LIMIT_MODE",
        "CHARGE_LIMIT_ACTIVE",
        "CHARGE_LIMIT_ACT_MODE",
        "TEMP_FULL_ONCE_ACTIVE",
        "CTL_PHASE",
    ] {
        assert!(kv.contains_key(k), "missing status key {}", k);
    }
    assert_eq!(kv.get("CHARGE_LIMIT_ACTIVE").copied(), Some("0"));
    assert_eq!(kv.get("CHARGE_LIMIT_ACT_MODE").copied(), Some("off"));
    assert_eq!(kv.get("TEMP_FULL_ONCE_ACTIVE").copied(), Some("0"));

    // 启用配置 + temp_full → temp_full_bypass
    assert!(conf_update_keys(
        &env,
        &["CHARGE_LIMIT_ENABLE=1".to_string()],
        false
    ));
    let (_, _) = dispatch_webui(&env, &["charge_limit_temp_full".into(), "1".into()]);
    let (_, status2) = dispatch_webui(&env, &["status".into()]);
    let kv2: std::collections::HashMap<&str, &str> =
        status2.lines().filter_map(|l| l.split_once('=')).collect();
    assert_eq!(kv2.get("TEMP_FULL_ONCE_ACTIVE").copied(), Some("1"));
    assert_eq!(kv2.get("CHARGE_LIMIT_ACT_MODE").copied(), Some("temp_full_bypass"));

    // stop_and_clear 清理 .temp_full_once 并恢复 mmi=1
    fs::write(&env.mmi_file, "0\n").unwrap();
    let (rc, out) = dispatch_webui(&env, &["stop_and_clear".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(!env.temp_full_file().exists());
    assert_eq!(fs::read_to_string(&env.mmi_file).unwrap().trim(), "1");
    let _ = fs::remove_dir_all(&base);
}

// ============================================================================
// V3.2.0 3B 测试：ZRAM 单开关算法驱动 4 象限 + 全链路冲突模块扫描器
// ============================================================================

#[test]
fn test_v320_3b_algo_driven_preinit_quadrants() {
    use crate::zram_lz4kds::{
        sync_algo_driven_preinit_with, PreinitGateContext, KO_ASSET_REL, PREINIT_CONF, PREINIT_DIR,
    };
    let (base, env) = make_temp_env("v320_3b_quad");
    let ko_asset = env.mod_dir.join(KO_ASSET_REL);
    fs::create_dir_all(ko_asset.parent().unwrap()).unwrap();
    fs::write(&ko_asset, b"FAKE_LZ4KDS_KO").unwrap();

    let ok_gate = PreinitGateContext {
        device_model: "PKR110".into(),
        ksu_dir_exists: true,
        ksud_executable: true,
        late_load: false,
        arch: "aarch64".into(),
        page_size: 4096,
        kernel_release: "6.6.118-android15-8-g123456".into(),
        vendor_zsmalloc_exists: true,
        vendor_zsmalloc_exports_ok: true,
        ko_variant: Some(crate::zram_lz4kds::KoVariant::C17),
        ko_asset_exists: true,
        metadata_avail_kb: Some(65536),
        external_module_id: None,
    };

    // 象限 1：ZRAM_ENABLE=1 + lz4kds -> 自动启用 preinit
    let r1 = sync_algo_driven_preinit_with(&env, &ok_gate, 1, 16384, "lz4kds");
    assert!(r1.synced && r1.action == "enabled" && r1.reboot_required);
    let pconf = env.mod_dir.join(PREINIT_DIR).join(PREINIT_CONF);
    assert!(pconf.is_file());
    assert!(fs::read_to_string(&pconf).unwrap().contains("zram_size_mb=16384 zram_algo=lz4kds"));

    // 象限 1b：修改容量与切 lz4kd -> 自动热同步 updated
    let r1b = sync_algo_driven_preinit_with(&env, &ok_gate, 1, 20480, "lz4kd");
    assert!(r1b.synced && r1b.action == "updated" && r1b.reboot_required);
    assert!(fs::read_to_string(&pconf).unwrap().contains("zram_size_mb=20480 zram_algo=lz4kd"));

    // 象限 2：ZRAM_ENABLE=1 + 原厂 lz4 -> 自动清理 preinit
    let r2 = sync_algo_driven_preinit_with(&env, &ok_gate, 1, 16384, "lz4");
    assert!(r2.synced && r2.action == "disabled" && r2.reboot_required);
    assert!(!env.mod_dir.join(PREINIT_DIR).exists());

    // 重新开启后再测象限 3：ZRAM_ENABLE=0 -> 自动清理 preinit
    let _ = sync_algo_driven_preinit_with(&env, &ok_gate, 1, 16384, "lz4kds");
    assert!(pconf.is_file());
    let r3 = sync_algo_driven_preinit_with(&env, &ok_gate, 0, 16384, "lz4kds");
    assert!(r3.synced && r3.action == "disabled" && r3.reboot_required);
    assert!(!env.mod_dir.join(PREINIT_DIR).exists());

    // 象限 4：外部冲突模块活跃 -> Fail-Closed 禁止双加载
    let mut ext_gate = ok_gate.clone();
    ext_gate.external_module_id = Some("ace5pro_lz4kds".into());
    let r4 = sync_algo_driven_preinit_with(&env, &ext_gate, 1, 16384, "lz4kds");
    assert!(!r4.synced && r4.action == "blocked");
    assert_eq!(r4.block_reason.as_deref(), Some("external_conflict:ace5pro_lz4kds"));
    assert!(!env.mod_dir.join(PREINIT_DIR).exists());

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_3b_conflict_scanner_and_cli() {
    let (base, env) = make_temp_env("v320_3b_conflicts");
    let root = base.join("mods_root");
    fs::create_dir_all(root.join("menghua_ace5pro")).unwrap();
    // 1. 高危充电冲突
    fs::create_dir_all(root.join("op13-cvchg")).unwrap();
    fs::write(
        root.join("op13-cvchg/module.prop"),
        "id=op13-cvchg\nname=OP13 CVCHG\nversion=v2.5\n",
    )
    .unwrap();
    // 2. 高危 ZRAM 冲突
    fs::create_dir_all(root.join("my_zram/preinit")).unwrap();
    fs::write(
        root.join("my_zram/module.prop"),
        "id=my_zram\nname=Custom ZRAM\nversion=1.0\n",
    )
    .unwrap();
    fs::write(
        root.join("my_zram/preinit/oplus_bsp_hybridswap_zram.ko"),
        b"KO",
    )
    .unwrap();
    // 3. 音量重叠提示
    fs::create_dir_all(root.join("vol_mod")).unwrap();
    fs::write(root.join("vol_mod/module.prop"), "id=vol_mod\nname=VolMod\nversion=1\n").unwrap();
    fs::write(root.join("vol_mod/system.prop"), "ro.config.media_vol_steps=29\n").unwrap();
    // 4. 已禁用模块应忽略冲突
    fs::create_dir_all(root.join("acc")).unwrap();
    fs::write(root.join("acc/module.prop"), "id=acc\nname=ACC\nversion=1\n").unwrap();
    fs::write(root.join("acc/disable"), "").unwrap();

    let rep = crate::conflicts::scan_conflicts_at(&root, "menghua_ace5pro");
    assert_eq!(rep.scanned_total, 4);
    assert_eq!(rep.active_total, 3);
    assert_eq!(rep.conflicts.len(), 3);
    assert_eq!(rep.conflicts[0].level, "high");
    assert_eq!(rep.conflicts[1].level, "high");
    assert_eq!(rep.conflicts[2].level, "warn");
    assert!(!rep.conflicts.iter().any(|c| c.id == "acc"));

    let kv = crate::conflicts::format_kv(&rep);
    assert!(kv.contains("CONFLICT_COUNT=3\n"), "{}", kv);
    assert!(kv.contains("HIGH_COUNT=2\n"), "{}", kv);
    assert!(kv.contains("WARN_COUNT=1\n"), "{}", kv);
    let txt = crate::conflicts::format_text_report(&rep);
    assert!(txt.contains("op13-cvchg") && txt.contains("my_zram") && txt.contains("vol_mod"));

    // WebUI CLI 分发正常
    let (rc, out) = dispatch_webui(&env, &["conflicts".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("RESULT=ok\n"), "{}", out);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_3e_wallpaper_chunk_magic_and_clear() {
    let (base, env) = make_temp_env("v320_3e_wp");
    // 初始不存在
    let (rc, out) = dispatch_webui(&env, &["wallpaper".into(), "status".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("WALLPAPER_EXISTS=0\n"), "{}", out);

    // 构造合法最小 JPEG 头（FF D8 FF E0 + 16 字节负载），标准 base64 编码："/9j/4AAQSkZJRgABAQAA"
    let b64 = "/9j/4AAQSkZJRgABAQAA";
    let (p1, p2) = b64.split_at(10);
    let (rc, out) = dispatch_webui(&env, &["wallpaper".into(), "chunk_begin".into(), p1.into()]);
    assert_eq!(rc, 0, "{}", out);
    let (rc, out) = dispatch_webui(&env, &["wallpaper".into(), "chunk_append".into(), p2.into()]);
    assert_eq!(rc, 0, "{}", out);
    let (rc, out) = dispatch_webui(&env, &["wallpaper".into(), "chunk_commit".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("WALLPAPER_EXISTS=1\n"), "{}", out);
    assert!(crate::wallpaper::wallpaper_path(&env).is_file());

    // 首页状态卡独立背景图槽（hero_*）分片上传、status 双槽上报与清理互不干扰
    let (rc, out) = dispatch_webui(&env, &["wallpaper".into(), "hero_chunk_begin".into(), p1.into()]);
    assert_eq!(rc, 0, "{}", out);
    let (rc, out) = dispatch_webui(&env, &["wallpaper".into(), "hero_chunk_append".into(), p2.into()]);
    assert_eq!(rc, 0, "{}", out);
    let (rc, out) = dispatch_webui(&env, &["wallpaper".into(), "hero_chunk_commit".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("HERO_BG_EXISTS=1\n"), "{}", out);
    assert!(crate::wallpaper::hero_bg_path(&env).is_file());
    let (rc, out) = dispatch_webui(&env, &["wallpaper".into(), "status".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("WALLPAPER_EXISTS=1\n") && out.contains("HERO_BG_EXISTS=1\n"), "{}", out);
    let (rc, out) = dispatch_webui(&env, &["wallpaper".into(), "hero_clear".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("HERO_BG_EXISTS=0\n"), "{}", out);
    assert!(crate::wallpaper::wallpaper_path(&env).is_file());

    // 非法魔数拒绝（纯文本 "hello world 1234" 的 base64）
    let (rc, out) = dispatch_webui(
        &env,
        &["wallpaper".into(), "set".into(), "aGVsbG8gd29ybGQgMTIzNA==".into()],
    );
    assert_eq!(rc, 1, "{}", out);
    assert!(out.contains("ERR=unsupported_image_format"), "{}", out);

    // 越权路径拒绝
    let (rc, out) = dispatch_webui(
        &env,
        &["wallpaper".into(), "set_path".into(), "/etc/passwd".into()],
    );
    assert_eq!(rc, 1, "{}", out);
    assert!(out.contains("ERR=invalid_path"), "{}", out);

    // 清理成功
    let (rc, out) = dispatch_webui(&env, &["wallpaper".into(), "clear".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("WALLPAPER_EXISTS=0\n"), "{}", out);
    assert!(!crate::wallpaper::wallpaper_path(&env).exists());

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_3f_system_wallpaper_stage_and_clear() {
    use crate::wallpaper::stage_system_wallpaper_from;

    let (base, env) = make_temp_env("v320_3f_syswp");
    let sys_dir = base.join("sys_user0");
    let thumb = base.join("oplus_thumb.png");
    fs::create_dir_all(&sys_dir).unwrap();

    // 1. 无任何系统壁纸 -> 返回 no_system_wallpaper
    assert_eq!(
        stage_system_wallpaper_from(&env, &sys_dir, &thumb).err(),
        Some("no_system_wallpaper")
    );

    // 2. 静态 WebP 壁纸（模拟 PKR110 /data/system/users/0/wallpaper）
    let fake_webp = b"RIFF\x24\x00\x00\x00WEBPVP8X\x00\x00\x00\x00";
    fs::write(sys_dir.join("wallpaper"), fake_webp).unwrap();
    fs::write(sys_dir.join("wallpaper_info.xml"), b"ABX ImageWallpaper").unwrap();
    let st = stage_system_wallpaper_from(&env, &sys_dir, &thumb).expect("stage webp");
    assert_eq!(st.file_name, ".sys_wp_stage.webp");
    assert_eq!(st.mode, "static");
    assert_eq!(st.size, fake_webp.len() as u64);
    assert!(env.mod_dir.join("webroot/.sys_wp_stage.webp").is_file());

    // 3. 动态壁纸静帧回退（移除 wallpaper，提供 wallpaper_screenshot.png 为 JPEG）
    fs::remove_file(sys_dir.join("wallpaper")).unwrap();
    fs::write(sys_dir.join("wallpaper_info.xml"), b"ABX ColorfulWallpaperService").unwrap();
    let fake_jpg = [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0x01];
    fs::write(sys_dir.join("wallpaper_screenshot.png"), fake_jpg).unwrap();
    let st2 = stage_system_wallpaper_from(&env, &sys_dir, &thumb).expect("stage fallback jpg");
    assert_eq!(st2.file_name, ".sys_wp_stage.jpg");
    assert_eq!(st2.mode, "live_fallback");
    assert!(env.mod_dir.join("webroot/.sys_wp_stage.jpg").is_file());
    // 旧 webp 暂存已被自动替换清理
    assert!(!env.mod_dir.join("webroot/.sys_wp_stage.webp").exists());

    // 3b. read_sys_chunk 分片 Base64 读取校验与非法路径拦截
    let (rc, c1) = dispatch_webui(
        &env,
        &["wallpaper".into(), "read_sys_chunk".into(), ".sys_wp_stage.jpg".into(), "0".into(), "6".into()],
    );
    assert_eq!(rc, 0, "{}", c1);
    assert!(c1.contains("NEXT_OFFSET=6\n") && c1.contains("EOF=0\n"), "{}", c1);
    let (rc, c2) = dispatch_webui(
        &env,
        &["wallpaper".into(), "read_sys_chunk".into(), ".sys_wp_stage.jpg".into(), "6".into(), "6".into()],
    );
    assert_eq!(rc, 0, "{}", c2);
    assert!(c2.contains("NEXT_OFFSET=12\n") && c2.contains("EOF=1\n"), "{}", c2);
    let d1 = c1.lines().find_map(|l| l.strip_prefix("DATA=")).unwrap();
    let d2 = c2.lines().find_map(|l| l.strip_prefix("DATA=")).unwrap();
    let mut joined = crate::wallpaper::decode_base64_image(d1).unwrap();
    joined.extend(crate::wallpaper::decode_base64_image(d2).unwrap());
    assert_eq!(joined.as_slice(), &fake_jpg);
    let (rc, bad) = dispatch_webui(
        &env,
        &["wallpaper".into(), "read_sys_chunk".into(), "../module.prop".into(), "0".into(), "16".into()],
    );
    assert_eq!(rc, 1, "{}", bad);
    assert!(bad.contains("ERR=invalid_path"), "{}", bad);

    // 4. clear_sys_stage 清理全部暂存文件
    let (rc, out) = dispatch_webui(&env, &["wallpaper".into(), "clear_sys_stage".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(!env.mod_dir.join("webroot/.sys_wp_stage.jpg").exists());

    let _ = fs::remove_dir_all(&base);
}

// ============================================================================
// V3.2.0 变体路由测试：合成最小 ELF64 .ko（__versions / __ksymtab_gpl）
// ============================================================================

fn fake_ko_place(out: &mut Vec<u8>, data: &[u8]) -> (usize, usize) {
    while out.len() % 8 != 0 {
        out.push(0);
    }
    let off = out.len();
    out.extend_from_slice(data);
    (off, data.len())
}

/// 合成最小合法 ELF64(LE, AArch64) .ko：
/// 节 `.shstrtab / __versions / .symtab / .strtab / __ksymtab_gpl / __kcrctab_gpl`。
fn fake_ko_elf(versions: &[(&str, u64)], exports: &[(&str, u32)]) -> Vec<u8> {
    let names = [
        "",
        ".shstrtab",
        "__versions",
        ".symtab",
        ".strtab",
        "__ksymtab_gpl",
        "__kcrctab_gpl",
    ];
    let mut shstrtab = Vec::new();
    let mut name_off = Vec::new();
    for n in names {
        name_off.push(shstrtab.len());
        shstrtab.extend_from_slice(n.as_bytes());
        shstrtab.push(0);
    }
    let mut vers = Vec::new();
    for (sym, crc) in versions {
        vers.extend_from_slice(&crc.to_le_bytes());
        let mut nm = [0u8; 56];
        let b = sym.as_bytes();
        let len = b.len().min(55);
        nm[..len].copy_from_slice(&b[..len]);
        vers.extend_from_slice(&nm);
    }
    let mut strtab = vec![0u8];
    let mut sym_names: Vec<(u32, u64)> = Vec::new();
    for (i, (sym, _)) in exports.iter().enumerate() {
        let nm = format!("__ksymtab_{}", sym);
        let off = strtab.len() as u32;
        strtab.extend_from_slice(nm.as_bytes());
        strtab.push(0);
        sym_names.push((off, (i * 12) as u64));
    }
    let mut symtab = vec![0u8; 24];
    for (st_name, value) in &sym_names {
        symtab.extend_from_slice(&st_name.to_le_bytes());
        symtab.push(0x11);
        symtab.push(0);
        symtab.extend_from_slice(&5u16.to_le_bytes());
        symtab.extend_from_slice(&value.to_le_bytes());
        symtab.extend_from_slice(&0u64.to_le_bytes());
    }
    let ksymtab = vec![0u8; exports.len() * 12];
    let mut kcrctab = Vec::new();
    for (_, crc) in exports {
        kcrctab.extend_from_slice(&crc.to_le_bytes());
    }
    let mut out = vec![0u8; 64];
    let (o_shstr, s_shstr) = fake_ko_place(&mut out, &shstrtab);
    let (o_ver, s_ver) = fake_ko_place(&mut out, &vers);
    let (o_sym, s_sym) = fake_ko_place(&mut out, &symtab);
    let (o_str, s_str) = fake_ko_place(&mut out, &strtab);
    let (o_ks, s_ks) = fake_ko_place(&mut out, &ksymtab);
    let (o_kc, s_kc) = fake_ko_place(&mut out, &kcrctab);
    while out.len() % 8 != 0 {
        out.push(0);
    }
    let shoff = out.len();
    let secs: [(usize, u32, usize, usize, u32, u64); 7] = [
        (0, 0, 0, 0, 0, 0),
        (name_off[1], 3, o_shstr, s_shstr, 0, 0),
        (name_off[2], 1, o_ver, s_ver, 0, 0),
        (name_off[3], 2, o_sym, s_sym, 4, 24),
        (name_off[4], 3, o_str, s_str, 0, 0),
        (name_off[5], 1, o_ks, s_ks, 0, 0),
        (name_off[6], 1, o_kc, s_kc, 0, 0),
    ];
    for (sh_name, sh_type, sh_off, sh_size, sh_link, sh_entsize) in secs {
        let mut h = Vec::with_capacity(64);
        h.extend_from_slice(&(sh_name as u32).to_le_bytes());
        h.extend_from_slice(&sh_type.to_le_bytes());
        h.extend_from_slice(&0u64.to_le_bytes());
        h.extend_from_slice(&0u64.to_le_bytes());
        h.extend_from_slice(&(sh_off as u64).to_le_bytes());
        h.extend_from_slice(&(sh_size as u64).to_le_bytes());
        h.extend_from_slice(&sh_link.to_le_bytes());
        h.extend_from_slice(&0u32.to_le_bytes());
        h.extend_from_slice(&8u64.to_le_bytes());
        h.extend_from_slice(&sh_entsize.to_le_bytes());
        out.extend_from_slice(&h);
    }
    out[0..4].copy_from_slice(b"\x7fELF");
    out[4] = 2;
    out[5] = 1;
    out[6] = 1;
    out[16..18].copy_from_slice(&3u16.to_le_bytes());
    out[18..20].copy_from_slice(&183u16.to_le_bytes());
    out[20..24].copy_from_slice(&1u32.to_le_bytes());
    out[40..48].copy_from_slice(&(shoff as u64).to_le_bytes());
    out[52..54].copy_from_slice(&64u16.to_le_bytes());
    out[58..60].copy_from_slice(&64u16.to_le_bytes());
    out[60..62].copy_from_slice(&7u16.to_le_bytes());
    out[62..64].copy_from_slice(&1u16.to_le_bytes());
    out
}

fn v320_memcg_versions(c17: bool) -> Vec<(&'static str, u64)> {
    crate::zram_lz4kds::MEMCG_EXPORT_CRCS
        .iter()
        .map(|(s, c17c, c16c)| (*s, if c17 { *c17c as u64 } else { *c16c as u64 }))
        .collect()
}

#[test]
fn test_v320_ko_elf_parser_basic() {
    use crate::ko_elf::Elf64;
    let bytes = fake_ko_elf(
        &[("get_next_memcg", 0xcd83_0fec)],
        &[("get_next_memcg", 0x5479_186f)],
    );
    let elf = Elf64::parse(&bytes).unwrap();
    assert_eq!(
        elf.versions().unwrap(),
        vec![("get_next_memcg", 0xcd83_0fec)]
    );
    assert_eq!(elf.export_crcs(), vec![("get_next_memcg", 0x5479_186f)]);
    // 截断/非 ELF 必须 fail-closed，不得 panic
    assert!(Elf64::parse(&bytes[..32]).is_err());
    assert!(Elf64::parse(b"not an elf").is_err());
    assert!(Elf64::parse(&bytes[..bytes.len() - 40]).is_err());
}

#[test]
fn test_v320_ko_variant_routing_cases() {
    use crate::zram_lz4kds::{select_ko_variant_at, KoVariant, CRC_FREE_ZRAM_IS_OK};
    let base = mht_1c_tmp("v320_ko_route");

    // C15：只有 zram_opt，free_zram_is_ok 匹配 → C16
    let d15 = base.join("c15");
    fs::create_dir_all(&d15).unwrap();
    fs::write(
        d15.join("oplus_bsp_zram_opt.ko"),
        fake_ko_elf(&[("free_zram_is_ok", CRC_FREE_ZRAM_IS_OK)], &[]),
    )
    .unwrap();
    assert_eq!(select_ko_variant_at(&d15), Ok(KoVariant::C16));

    // C16：exit_mm 的 4 个 memcg CRC → C16
    let d16 = base.join("c16");
    fs::create_dir_all(&d16).unwrap();
    fs::write(
        d16.join("oplus_exit_mm_optimize.ko"),
        fake_ko_elf(&v320_memcg_versions(false), &[]),
    )
    .unwrap();
    assert_eq!(select_ko_variant_at(&d16), Ok(KoVariant::C16));

    // C17：只有 fg_protect，4 个 memcg CRC → C17
    let d17 = base.join("c17");
    fs::create_dir_all(&d17).unwrap();
    fs::write(
        d17.join("oplus_bsp_fg_protect.ko"),
        fake_ko_elf(&v320_memcg_versions(true), &[]),
    )
    .unwrap();
    assert_eq!(select_ko_variant_at(&d17), Ok(KoVariant::C17));

    // 未知 CRC → export_crc_mismatch
    let dbad = base.join("bad");
    fs::create_dir_all(&dbad).unwrap();
    fs::write(
        dbad.join("oplus_exit_mm_optimize.ko"),
        fake_ko_elf(&[("get_next_memcg", 0x1234_5678)], &[]),
    )
    .unwrap();
    assert_eq!(
        select_ko_variant_at(&dbad),
        Err("export_crc_mismatch".to_string())
    );

    // 组内矛盾（C17 + C16 混用）→ export_crc_mismatch
    let dmix = base.join("mix");
    fs::create_dir_all(&dmix).unwrap();
    fs::write(
        dmix.join("oplus_exit_mm_optimize.ko"),
        fake_ko_elf(
            &[
                ("get_next_memcg", 0x5479_186f),
                ("get_next_memcg_break", 0x0442_00e2),
            ],
            &[],
        ),
    )
    .unwrap();
    assert_eq!(
        select_ko_variant_at(&dmix),
        Err("export_crc_mismatch".to_string())
    );

    // 原厂 KO 兜底：下游缺失，stock __kcrctab_gpl get_next_memcg=0xcd830fec → C16
    let dstock = base.join("stock");
    fs::create_dir_all(&dstock).unwrap();
    fs::write(
        dstock.join("oplus_bsp_hybridswap_zram.ko"),
        fake_ko_elf(&[], &[("get_next_memcg", 0xcd83_0fec)]),
    )
    .unwrap();
    assert_eq!(select_ko_variant_at(&dstock), Ok(KoVariant::C16));

    // 无任何文件 → Fail-Closed
    let dempty = base.join("empty");
    fs::create_dir_all(&dempty).unwrap();
    assert_eq!(
        select_ko_variant_at(&dempty),
        Err("export_crc_mismatch".to_string())
    );

    // 诊断串包含实际 CRC 与选中结果
    let diag = crate::zram_lz4kds::describe_ko_variant_probe(&d16);
    assert!(diag.contains("get_next_memcg=0xcd830fec"), "{}", diag);
    assert!(diag.contains("selected=c16"), "{}", diag);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_kmi_family_gate() {
    use crate::zram_lz4kds::{check_preinit_gate, kmi_supported};
    assert!(kmi_supported("6.6.30-android15-8-o-4k"));
    assert!(kmi_supported("6.6.89-android15-8-g123-ab-4k"));
    assert!(kmi_supported(
        "6.6.118-android15-8-g9bc34d5b0c79-abogki537459655-4k"
    ));
    assert!(!kmi_supported("6.6.118-android15-16-gabc-4k"));
    assert!(!kmi_supported("6.6.118-android15-8"));
    assert!(!kmi_supported("6.7.1-android15-8-gabc-4k"));
    assert!(!kmi_supported("5.15.118-android15-8-gabc-4k"));

    let mut c = zram_lz4kds_gate_ok();
    c.kernel_release = "6.6.30-android15-8-o-4k".to_string();
    assert_eq!(check_preinit_gate(&c), Ok(()));
    c.kernel_release = "6.6.89-android15-8-o-4k".to_string();
    assert_eq!(check_preinit_gate(&c), Ok(()));
    c.kernel_release = "6.6.118-android15-16-gabc-4k".to_string();
    assert_eq!(check_preinit_gate(&c), Err("kmi_mismatch".to_string()));
}

#[test]
fn test_v320_gate_variant_and_asset() {
    use crate::zram_lz4kds::{check_preinit_gate, KoVariant};
    let ok = zram_lz4kds_gate_ok();
    let mut c = ok.clone();
    c.ko_variant = None;
    assert_eq!(
        check_preinit_gate(&c),
        Err("export_crc_mismatch".to_string())
    );
    let mut c = ok.clone();
    c.ko_variant = Some(KoVariant::C16);
    c.ko_asset_exists = false;
    assert_eq!(check_preinit_gate(&c), Err("ko_asset_missing".to_string()));
}

#[test]
fn test_v320_c15_holders_single_module() {
    use crate::zram_lz4kds::read_downstream_holders_with;
    let base = mht_1c_tmp("v320_holders_c15");
    let sys = base.join("mod_sys");
    let vendor = base.join("vendor");
    fs::create_dir_all(sys.join("holders/oplus_bsp_zram_opt")).unwrap();
    fs::create_dir_all(&vendor).unwrap();
    fs::write(vendor.join("oplus_bsp_zram_opt.ko"), b"KO").unwrap();
    let h = read_downstream_holders_with(&sys, &vendor);
    assert!(h.downstream_ok, "C15 仅 zram_opt 且已挂载应判正常");
    fs::remove_dir_all(sys.join("holders/oplus_bsp_zram_opt")).unwrap();
    let h = read_downstream_holders_with(&sys, &vendor);
    assert!(!h.downstream_ok, "zram_opt 存在但未挂载应判异常");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_blocked_algo_not_persisted() {
    use crate::zram_lz4kds::{blocked_algo_revert, sync_algo_driven_preinit_with};
    assert_eq!(
        blocked_algo_revert("zstd", "lz4kds", true),
        Some("zstd".to_string())
    );
    assert_eq!(
        blocked_algo_revert("lz4", "lz4kd", true),
        Some("lz4".to_string())
    );
    assert_eq!(
        blocked_algo_revert("lz4kds", "lz4kds", true),
        Some("zstd".to_string())
    );
    assert_eq!(blocked_algo_revert("zstd", "lz4kds", false), None);
    assert_eq!(blocked_algo_revert("zstd", "zstd", true), None);

    // 门禁 blocked（ko_variant=None → export_crc_mismatch）后按 helper 回滚 conf
    let (base, env) = make_temp_env("v320_blocked_conf");
    let mut gate = zram_lz4kds_gate_ok();
    gate.ko_variant = None;
    let r = sync_algo_driven_preinit_with(&env, &gate, 1, 16384, "lz4kds");
    assert_eq!(r.action, "blocked");
    assert_eq!(r.block_reason.as_deref(), Some("export_crc_mismatch"));
    let _ = crate::config::conf_update_keys(&env, &["ZRAM_ALGO=lz4kds".to_string()], false);
    let fallback = blocked_algo_revert("zstd", "lz4kds", r.action == "blocked").unwrap();
    let _ = crate::config::conf_update_keys(&env, &[format!("ZRAM_ALGO={}", fallback)], false);
    let conf = fs::read_to_string(&env.conf_path).unwrap();
    assert!(conf.contains("ZRAM_ALGO=zstd"), "{}", conf);
    assert!(!conf.contains("ZRAM_ALGO=lz4kds"), "{}", conf);

    // 端到端：单测环境无 KSU → set_conf 被门禁拒绝后 conf 不保留 lz4kds
    // （设备门禁在 KSU 门禁之前，这里指定 PKR110 以保留 not_ksu 语义）
    fs::write(env.device_model_cache_file(), "hw1:PKR110\n").unwrap();
    let (rc, out) = dispatch_webui(
        &env,
        &[
            "set_conf".into(),
            "ZRAM_ENABLE=1".into(),
            "ZRAM_ALGO=lz4kds".into(),
        ],
    );
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("ZRAM_LZ4KDS_ACTION=blocked"), "{}", out);
    assert!(out.contains("ZRAM_LZ4KDS_BLOCK_REASON=not_ksu"), "{}", out);
    assert!(
        out.contains("ZRAM_LZ4KDS_ALGO_REVERTED=zstd"),
        "{}",
        out
    );
    let conf = fs::read_to_string(&env.conf_path).unwrap();
    assert!(conf.contains("ZRAM_ALGO=zstd"), "{}", conf);
    assert!(!conf.contains("ZRAM_ALGO=lz4kds"), "{}", conf);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_resolve_install_ko_rel() {
    use crate::zram_lz4kds::{
        resolve_install_ko_rel_at, CRC_FREE_ZRAM_IS_OK, KO_ASSET_C16_REL, KO_ASSET_C17_REL,
        KO_ASSET_REL, ZSMALLOC_REQUIRED_EXPORT_CRCS,
    };
    let (base, env) = make_temp_env("v320_install_ko");
    let vendor_c15 = base.join("vendor_c15");
    fs::create_dir_all(&vendor_c15).unwrap();
    fs::write(
        vendor_c15.join("oplus_bsp_zram_opt.ko"),
        fake_ko_elf(&[("free_zram_is_ok", CRC_FREE_ZRAM_IS_OK)], &[]),
    )
    .unwrap();
    // 缺少上游 zsmalloc → vendor_zsmalloc_missing
    assert_eq!(
        resolve_install_ko_rel_at(&env, &vendor_c15),
        Err("vendor_zsmalloc_missing".to_string())
    );
    fs::write(
        vendor_c15.join("oplus_bsp_zsmalloc.ko"),
        fake_ko_elf(&[], &ZSMALLOC_REQUIRED_EXPORT_CRCS),
    )
    .unwrap();
    // 只有旧单文件时 C16 必须拒绝（不猜测）
    let legacy = env.mod_dir.join(KO_ASSET_REL);
    fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    fs::write(&legacy, b"C17KO").unwrap();
    assert_eq!(
        resolve_install_ko_rel_at(&env, &vendor_c15),
        Err("ko_asset_missing".to_string())
    );
    // 放入 c16 资产后选中 c16
    fs::write(env.mod_dir.join(KO_ASSET_C16_REL), b"C16KO").unwrap();
    assert_eq!(
        resolve_install_ko_rel_at(&env, &vendor_c15),
        Ok(KO_ASSET_C16_REL)
    );

    // C17：仅旧单文件 → 回退 legacy；有 c17 文件时优先 c17
    let vendor_c17 = base.join("vendor_c17");
    fs::create_dir_all(&vendor_c17).unwrap();
    fs::write(
        vendor_c17.join("oplus_bsp_zsmalloc.ko"),
        fake_ko_elf(&[], &ZSMALLOC_REQUIRED_EXPORT_CRCS),
    )
    .unwrap();
    fs::write(
        vendor_c17.join("oplus_bsp_fg_protect.ko"),
        fake_ko_elf(&v320_memcg_versions(true), &[]),
    )
    .unwrap();
    assert_eq!(
        resolve_install_ko_rel_at(&env, &vendor_c17),
        Ok(KO_ASSET_REL)
    );
    fs::write(env.mod_dir.join(KO_ASSET_C17_REL), b"C17KO").unwrap();
    assert_eq!(
        resolve_install_ko_rel_at(&env, &vendor_c17),
        Ok(KO_ASSET_C17_REL)
    );

    // 非 6.6-android15-8 内核 → kmi_mismatch
    fs::write(&env.osrelease_file, "6.12.1-android16-8-gabc-4k\n").unwrap();
    assert_eq!(
        resolve_install_ko_rel_at(&env, &vendor_c17),
        Err("kmi_mismatch".to_string())
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_preinit_ko_refresh_on_variant_change() {
    use crate::zram_lz4kds::{
        sync_algo_driven_preinit_with, KoVariant, KO_ASSET_C16_REL, PREINIT_DIR, PREINIT_KO,
    };
    let (base, env) = make_temp_env("v320_ko_refresh");
    let c16 = env.mod_dir.join(KO_ASSET_C16_REL);
    fs::create_dir_all(c16.parent().unwrap()).unwrap();
    fs::write(&c16, b"C16KO").unwrap();
    let mut gate = zram_lz4kds_gate_ok();
    gate.ko_variant = Some(KoVariant::C16);

    let r1 = sync_algo_driven_preinit_with(&env, &gate, 1, 16384, "lz4kds");
    assert!(r1.synced && r1.action == "enabled" && r1.reboot_required);
    let preinit_ko = env.mod_dir.join(PREINIT_DIR).join(PREINIT_KO);
    assert_eq!(fs::read(&preinit_ko).unwrap(), b"C16KO");

    // 内容不变 → none
    let r2 = sync_algo_driven_preinit_with(&env, &gate, 1, 16384, "lz4kds");
    assert_eq!(r2.action, "none");

    // 资产更新 → updated 并重写 preinit KO
    fs::write(&c16, b"C16KO_V2").unwrap();
    let r3 = sync_algo_driven_preinit_with(&env, &gate, 1, 16384, "lz4kds");
    assert!(r3.synced && r3.action == "updated" && r3.reboot_required);
    assert_eq!(fs::read(&preinit_ko).unwrap(), b"C16KO_V2");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_limit_attribution_svooc_engaged_and_hold_states() {
    use crate::control::engine::{ChargePhase, HoldState};
    use crate::control::thresholds::SvoocStat;
    let (base, env) = make_temp_env("v320_limit_attr");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.engine.batt.wired_online = 1;
    ctl.engine.batt.charge_type = 14;
    ctl.engine.batt.wired_vbus_mv = 9200;
    ctl.engine.batt.vbat_mv = 4350;
    ctl.engine.batt.batt_temp = 320;
    ctl.engine.batt.ui_soc = 50;
    ctl.engine.last_cvchg_loaded = true;
    ctl.engine.caps.has_ap_voocphy = true;
    ctl.engine.cfg.vooc_enable = 1;
    ctl.engine.cfg.svooc_cv_enable = 1;

    // 未接管（Idle）仍回报 stock_auto（不误称模块完全不接管）
    let idle_lim = ctl.engine.limit_attribution();
    assert_eq!(idle_lim.code, "stock_auto");
    assert!(!idle_lim.text.contains("模块不接管"), "{}", idle_lim.text);

    // 真实 step_tick 进入 SVOOC Active 接管后，绝不能被 stock_auto 截胡
    let sv_ok = Some(SvoocStat {
        curr_ok: true,
        full_ok: true,
        warm_ok: true,
        ap_seen: 12,
        txbuff_ok: true,
        ..Default::default()
    });
    let _ = ctl.engine.step_tick(&TickObs {
        now_ms: 1000,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        svooc_stat: sv_ok,
        batt: Some(BatteryLog {
            wired_online: 1,
            charge_type: 14,
            wired_vbus_mv: 9200,
            vbat_mv: 4350,
            ibat_ma: 4500,
            batt_temp: 320,
            ui_soc: 50,
            ..Default::default()
        }),
        ..Default::default()
    });
    assert!(ctl.engine.is_engaged(), "SVOOC should enter Active phase");
    // V3.2.0 默认开启亮屏快充且 TickObs::default().screen_on=true -> 准确归因为 bright_fcc 且不暴露裸 voter
    let bf_lim = ctl.engine.limit_attribution();
    assert_eq!(bf_lim.code, "bright_fcc", "got: {:?}", bf_lim);
    assert_eq!(bf_lim.voter, "");

    // 关闭亮屏快充后 -> 准确归因为 normal_fast（不再被 stock_auto 截胡）
    ctl.engine.cfg.bright_screen_cap_enable = 0;
    let act_lim = ctl.engine.limit_attribution();
    assert_eq!(act_lim.code, "normal_fast", "got: {:?}", act_lim);

    // 进入高电量 CV 阶段应准确归因为 cv_stage
    ctl.engine.batt.ui_soc = 91;
    let cv_lim = ctl.engine.limit_attribution();
    assert_eq!(cv_lim.code, "cv_stage", "got: {:?}", cv_lim);

    // ChargeLimit / AppChargeBypass / LowTemp / DropLatched 均准确归因
    ctl.engine.phase = ChargePhase::Hold(HoldState::ChargeLimit { mode_tag: "suspend_mmi" });
    assert_eq!(ctl.engine.limit_attribution().code, "charge_limit");
    ctl.engine.phase = ChargePhase::Hold(HoldState::AppChargeBypass);
    assert_eq!(ctl.engine.limit_attribution().code, "app_bypass");
    ctl.engine.phase = ChargePhase::Hold(HoldState::LowTemp);
    assert_eq!(ctl.engine.limit_attribution().code, "low_temp");
    ctl.engine.phase = ChargePhase::Hold(HoldState::DropLatched);
    assert_eq!(ctl.engine.limit_attribution().code, "drop_latched");

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_defer_online_conflict_proto_prevents_5v_drop() {
    use crate::control::TickOutput;
    use crate::proto_preset::{defer_online_conflict_proto, ProtoPreset};
    use crate::sys::read_trimmed;

    // 1. 纯函数边界覆盖
    assert_eq!(
        defer_online_conflict_proto(true, ProtoPreset::Auto, Some(15), (0, 1, 0)),
        ((1, 1, 0), Some("UFCS_DISABLE"))
    );
    assert_eq!(
        defer_online_conflict_proto(true, ProtoPreset::Auto, Some(14), (1, 0, 1)),
        ((1, 1, 1), Some("VOOC_DISABLE"))
    );
    assert_eq!(
        defer_online_conflict_proto(true, ProtoPreset::Auto, Some(8), (1, 1, 0)),
        ((1, 1, 1), Some("PPS_DISABLE"))
    );
    // 未插电 / 非 Auto 预设 / 协议一致时不暂缓
    assert_eq!(
        defer_online_conflict_proto(false, ProtoPreset::Auto, Some(15), (0, 1, 0)),
        ((0, 1, 0), None)
    );
    assert_eq!(
        defer_online_conflict_proto(true, ProtoPreset::Svooc, Some(15), (0, 1, 0)),
        ((0, 1, 0), None)
    );
    assert_eq!(
        defer_online_conflict_proto(true, ProtoPreset::Auto, Some(14), (0, 1, 0)),
        ((0, 1, 0), None)
    );

    // 2. 模拟关机充电开机（usb_online=1 且 battery_log 已握手 UFCS type=15，但配置 UFCS_ENABLE=0 VOOC_ENABLE=1 PPS_ENABLE=0）
    let (base, env) = make_temp_env("v320_defer_online_proto");
    fs::write(
        &env.conf_path,
        "UFCS_ENABLE=0\nVOOC_ENABLE=1\nPPS_ENABLE=0\n",
    )
    .unwrap();
    fs::write(&env.usb_online_file, "1\n").unwrap();
    let log = env.log_file();
    let _ = crate::service::apply_protocol_modes(&env, &log);
    // 必须暂缓写 UFCS_DISABLE=1（保住 UFCS 快充不掉 5V），同时照常写入 PPS_DISABLE=1
    assert_eq!(
        read_trimmed(&env.vot_dir.join("UFCS_DISABLE/force_val")).as_deref(),
        Some("0")
    );
    assert_eq!(
        read_trimmed(&env.vot_dir.join("PPS_DISABLE/force_val")).as_deref(),
        Some("1")
    );
    assert_eq!(
        read_trimmed(&env.vot_dir.join("VOOC_DISABLE/force_val")).as_deref(),
        Some("0")
    );
    let log_txt = fs::read_to_string(&log).unwrap();
    assert!(
        log_txt.contains("BOOT_ONLINE_PROTO_DEFER cur_type=15 -> defer UFCS_DISABLE"),
        "{}",
        log_txt
    );

    // 3. Reconciler 运行期同样不掐断当前在线的 UFCS=15
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.engine.batt.wired_online = 1;
    ctl.engine.batt.charge_type = 15;
    ctl.apply_tick_output(TickOutput {
        hw: mk_release_hw(true, false),
        events: vec![],
        sleep_ms: 0,
        exit_code: None,
    });
    assert_eq!(
        read_trimmed(&env.vot_dir.join("UFCS_DISABLE/force_val")).as_deref(),
        Some("0")
    );
    assert_eq!(
        read_trimmed(&env.vot_dir.join("PPS_DISABLE/force_val")).as_deref(),
        Some("1")
    );

    // 4. 物理拔线后（usb_online=0）再次同步，立即补写完整 UFCS_DISABLE=1
    fs::write(&env.usb_online_file, "0\n").unwrap();
    let _ = crate::service::apply_protocol_modes(&env, &log);
    assert_eq!(
        read_trimmed(&env.vot_dir.join("UFCS_DISABLE/force_val")).as_deref(),
        Some("1")
    );
    assert_eq!(
        read_trimmed(&env.vot_dir.join("PPS_DISABLE/force_val")).as_deref(),
        Some("1")
    );

    let _ = fs::remove_dir_all(&base);
}

// ============================================================================
// V3.2.0 阶段 3G 新增单测（解容事务 / CHARGE_ENABLE / RUN_MODE / 冲突引擎 / 裁决）
// ============================================================================

#[test]
fn test_v320_3g_uv_low_vbat_blocks_and_uv_force_not_persisted() {
    let (base, env) = make_temp_env("v320_3g_uv_low");
    assert!(conf_update_keys(&env, &["SHUTDOWN_ENABLE=1".into()], true));
    // 低电压：单芯 2820mV（优先 voltage_now，而非 battery_log 的 4420mV）
    fs::write(env.ps_batt_dir.join("voltage_now"), "2820000\n").unwrap();
    let conf_before = fs::read_to_string(&env.conf_path).unwrap();

    // 1) 关闭解容 1->0（恢复目标 3000mV，2820 <= 3050）→ 拦截且不改写磁盘
    let (rc, out) = dispatch_webui(&env, &["set_conf".into(), "SHUTDOWN_ENABLE=0".into()]);
    assert_eq!(rc, 1, "{}", out);
    assert!(out.contains("CODE=uv_low_vbat"), "{}", out);
    assert_eq!(fs::read_to_string(&env.conf_path).unwrap(), conf_before);

    // 2) 抬高门槛 2800->3050（2820 <= 3100）→ 拦截
    let (rc, out) = dispatch_webui(
        &env,
        &["set_conf".into(), "GAUGE_SHUTDOWN_VOLTAGE=3050".into()],
    );
    assert_eq!(rc, 1, "{}", out);
    assert!(out.contains("CODE=uv_low_vbat"), "{}", out);

    // 3) 下调门槛 2800->2700：不需要 50mV 裕量 → 放行
    let (rc, out) = dispatch_webui(
        &env,
        &["set_conf".into(), "GAUGE_SHUTDOWN_VOLTAGE=2700".into()],
    );
    assert_eq!(rc, 0, "{}", out);

    // 4) UV_FORCE=1 放行关闭解容，且 UV_FORCE 绝不落盘
    let (rc, out) = dispatch_webui(
        &env,
        &[
            "set_conf".into(),
            "SHUTDOWN_ENABLE=0".into(),
            "UV_FORCE=1".into(),
        ],
    );
    assert_eq!(rc, 0, "{}", out);
    let conf_after = fs::read_to_string(&env.conf_path).unwrap();
    assert!(!conf_after.contains("UV_FORCE"), "{}", conf_after);
    assert!(conf_after.contains("SHUTDOWN_ENABLE=0"), "{}", conf_after);
    let (chk_rc, chk_out) = check_conf_file(&env);
    assert_eq!(chk_rc, 0, "{}", chk_out);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_3g_read_live_vbat_2s_disambiguation() {
    let (base, env) = make_temp_env("v320_3g_vbat2s");
    // 2S 深放包压 5100mV → 单芯 2550
    fs::write(env.ps_batt_dir.join("voltage_now"), "5100000\n").unwrap();
    assert_eq!(
        crate::ddrc::read_live_vbat_cell_mv(&env, CellSeries::S2),
        Some(2550)
    );
    // 1S 下 5100mV 非单芯 → 弃用该读数，回退 battery_log.vbat_mv
    assert_eq!(
        crate::ddrc::read_live_vbat_cell_mv(&env, CellSeries::S1),
        Some(4420)
    );
    // 单芯 <=4700mV 不折半
    fs::write(env.ps_batt_dir.join("voltage_now"), "4400000\n").unwrap();
    assert_eq!(
        crate::ddrc::read_live_vbat_cell_mv(&env, CellSeries::S2),
        Some(4400)
    );
    // >9400mV 非法 → 回退 battery_log
    fs::write(env.ps_batt_dir.join("voltage_now"), "9900000\n").unwrap();
    assert_eq!(
        crate::ddrc::read_live_vbat_cell_mv(&env, CellSeries::S2),
        Some(4420)
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_3g_uv_hot_sync_rollback_and_uninstall_release() {
    let (base, env) = make_temp_env("v320_3g_uv_sync");
    fs::write(env.log_dir.join(".device_model"), "hw1:PKR110\n").unwrap();
    assert!(conf_write_default(&env, true));
    fs::write(env.ps_batt_dir.join("voltage_now"), "4200000\n").unwrap();
    for node in [
        "GAUGE_SHUTDOWN_VOLTAGE",
        "GAUGE_TERM_VOLTAGE",
        "TARGET_SHUTDOWN_VOLTAGE",
        "TARGET_TERM_VOLTAGE",
    ] {
        let d = env.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
        fs::write(d.join("status"), format!("{}: effective=0\n", node)).unwrap();
    }

    // 1) 热同步：写盘前已把 4 个节点同步为 2700/1
    let (rc, out) = dispatch_webui(
        &env,
        &["set_conf".into(), "GAUGE_SHUTDOWN_VOLTAGE=2700".into()],
    );
    assert_eq!(rc, 0, "{}", out);
    for node in ["GAUGE_SHUTDOWN_VOLTAGE", "TARGET_SHUTDOWN_VOLTAGE"] {
        assert_eq!(
            read_trimmed(&env.vot_dir.join(node).join("force_active")).as_deref(),
            Some("1"),
            "{}",
            node
        );
        assert_eq!(
            read_trimmed(&env.vot_dir.join(node).join("force_val")).as_deref(),
            Some("2700"),
            "{}",
            node
        );
    }

    // 2) 写盘失败 → 回滚旧节点状态（conf 路径被目录占位导致原子写失败；读不到 conf 时旧值=默认 2800/1）
    fs::remove_file(&env.conf_path).unwrap();
    fs::create_dir_all(&env.conf_path).unwrap();
    let (rc, out) = dispatch_webui(
        &env,
        &[
            "set_conf".into(),
            "SHUTDOWN_ENABLE=0".into(),
            "UV_FORCE=1".into(),
        ],
    );
    assert_eq!(rc, 1, "{}", out);
    assert!(out.contains("CODE=write_failed"), "{}", out);
    assert_eq!(
        read_trimmed(&env.vot_dir.join("GAUGE_SHUTDOWN_VOLTAGE/force_active")).as_deref(),
        Some("1")
    );
    assert_eq!(
        read_trimmed(&env.vot_dir.join("GAUGE_SHUTDOWN_VOLTAGE/force_val")).as_deref(),
        Some("2800")
    );
    let _ = fs::remove_dir_all(&env.conf_path);

    // 3) 卸载释放解容投票
    assert_eq!(crate::service::run_uninstall(env.clone()), 0);
    for node in [
        "GAUGE_SHUTDOWN_VOLTAGE",
        "GAUGE_TERM_VOLTAGE",
        "TARGET_SHUTDOWN_VOLTAGE",
        "TARGET_TERM_VOLTAGE",
    ] {
        assert_eq!(
            read_trimmed(&env.vot_dir.join(node).join("force_active")).as_deref(),
            Some("0"),
            "{}",
            node
        );
    }
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_3g_reset_conf_clears_preinit_and_once_flags() {
    let (base, env) = make_temp_env("v320_3g_reset");
    let pre = env.mod_dir.join("preinit");
    fs::create_dir_all(&pre).unwrap();
    fs::write(pre.join("preinit.conf"), "x\n").unwrap();
    fs::write(env.log_dir.join(".temp_full_once"), "").unwrap();
    fs::write(env.log_dir.join(".proto_preset_once"), "pps\n").unwrap();
    let _ = conf_update_keys(
        &env,
        &["ZRAM_ENABLE=1".to_string(), "ZRAM_ALGO=lz4kds".to_string()],
        false,
    );
    let (rc, out) = dispatch_webui(&env, &["reset_conf".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(!pre.exists(), "reset_conf must remove preinit/");
    assert!(!env.log_dir.join(".temp_full_once").exists());
    assert!(!env.log_dir.join(".proto_preset_once").exists());
    let (cfg, _) = load_config_and_policy(&env);
    assert_eq!(cfg.zram_enable, 0);
    assert_eq!(cfg.zram_algo, "zstd");
    assert_eq!(cfg.charge_enable, 1);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_3g_cleanup_at_metadata_and_mock_ksud() {
    let (base, env) = make_temp_env("v320_3g_meta");
    let roots: Vec<PathBuf> = ["meta_vold", "meta_watchdog", "meta_ksu"]
        .iter()
        .map(|r| {
            let p = base.join(r).join("preinit/menghua_ace5pro");
            fs::create_dir_all(&p).unwrap();
            fs::write(p.join("preinit.conf"), "x\n").unwrap();
            p
        })
        .collect();
    let preinit = env.mod_dir.join("preinit");
    fs::create_dir_all(&preinit).unwrap();
    let ksud_args = base.join("ksud_args.txt");
    let mock = base.join("ksud_mock.sh");
    fs::write(
        &mock,
        format!("#!/bin/sh\necho \"$@\" > {}\n", ksud_args.display()),
    )
    .unwrap();
    let mut perms = fs::metadata(&mock).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&mock, perms).unwrap();
    crate::zram_lz4kds::cleanup_at(&preinit, &roots, &mock, true).unwrap();
    assert!(!preinit.exists());
    for r in &roots {
        assert!(!r.exists(), "{}", r.display());
    }
    assert_eq!(
        fs::read_to_string(&ksud_args).unwrap().trim(),
        "initrc refresh"
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_3g_run_mode_precedence() {
    use crate::webui::decide_run_mode;
    // disabled 最高优先
    assert_eq!(
        decide_run_mode(0, "failsafe_latched", 1, 0, 0, 1).0,
        "disabled"
    );
    // failsafe 优先于 watchdog / 钩子状态
    assert_eq!(
        decide_run_mode(1, "failsafe_latched", 1, 0, 1, 0).0,
        "failsafe"
    );
    assert_eq!(decide_run_mode(1, "failsafe", 0, 0, 1, 0).0, "failsafe");
    // watchdog 优先于 hook_ld / ko_fb
    assert_eq!(decide_run_mode(1, "engaged", 1, 0, 1, 0).0, "watchdog");
    assert_eq!(decide_run_mode(1, "stopped", 1, 0, 0, 1).0, "watchdog");
    // KO 未加载
    assert_eq!(
        decide_run_mode(1, "stopped", 0, 0, 0, 1).0,
        "user_fallback"
    );
    // 阶梯钩子未就绪
    assert_eq!(
        decide_run_mode(1, "engaged", 0, 0, 1, 1).0,
        "user_fallback"
    );
    // 就绪
    assert_eq!(decide_run_mode(1, "engaged", 0, 0, 1, 0).0, "ko_ready");
}

#[test]
fn test_v320_3g_proto_preset_auto_plan() {
    use crate::webui::proto_preset_sync_plan;
    // 控充运行中切 Auto：仅删标记，不同步节点
    assert_eq!(
        proto_preset_sync_plan(true, true, false, true, Some(15), (0, 1, 1)),
        (true, false, (0, 1, 1))
    );
    // 在线且无控充进程：套用在线防毛刺（UFCS 当前握手 → 暂缓写禁用）
    assert_eq!(
        proto_preset_sync_plan(true, false, false, true, Some(15), (0, 1, 1)),
        (false, false, (1, 1, 1))
    );
    // 高温保持：deferred
    assert_eq!(
        proto_preset_sync_plan(true, false, true, true, Some(15), (0, 1, 1)),
        (false, true, (0, 1, 1))
    );
    // 非 Auto 显式预设：立即按原值同步
    assert_eq!(
        proto_preset_sync_plan(false, false, false, true, Some(15), (0, 0, 1)),
        (false, false, (0, 0, 1))
    );
}

#[test]
fn test_v320_3g_charge_enable_default_validate_emit_and_status_disabled() {
    let (base, env) = make_temp_env("v320_3g_charge_enable");
    let cfg = Config::default();
    assert_eq!(cfg.charge_enable, 1);
    assert!(cfg.emit_cfg_kv().contains("CFG_CHARGE_ENABLE=1\n"));
    let mut bad = Config::default();
    assert_eq!(
        bad.set_var("CHARGE_ENABLE", "2").unwrap_err().code,
        "invalid_value"
    );
    assert!(bad.set_var("CHARGE_ENABLE", "0").is_ok());
    assert!(bad.validate().is_ok());

    // 1 -> 0 热切换：精准停控充 + 释放节点（mmi 恢复 1）
    fs::write(&env.mmi_file, "0\n").unwrap();
    let (rc, out) = dispatch_webui(&env, &["set_conf".into(), "CHARGE_ENABLE=0".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert_eq!(read_trimmed(&env.mmi_file).as_deref(), Some("1"));
    let (_, status) = dispatch_webui(&env, &["status".into()]);
    assert!(
        status.contains("RUN_MODE=disabled\n"),
        "{}",
        status
    );
    assert!(status.contains("CFG_CHARGE_ENABLE=0\n"), "{}", status);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_3g_conflict_engine_dual_root_boundary_overlay_elf_and_extreme() {
    let (base, _env) = make_temp_env("v320_3g_conf");
    let root_a = base.join("mods");
    let root_b = base.join("mods_update");
    fs::create_dir_all(&root_a).unwrap();
    fs::create_dir_all(&root_b).unwrap();
    let write_mod = |root: &std::path::Path, id: &str, prop: &str, files: &[(&str, &[u8])]| {
        let d = root.join(id);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("module.prop"), prop).unwrap();
        for (rel, body) in files {
            let p = d.join(rel);
            if let Some(parent) = p.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::write(p, body).unwrap();
        }
    };
    // 1. 短缩写词边界：NikGapps / hw_accel / account 绝不命中 pps / acc
    write_mod(
        &root_a,
        "NikGapps",
        "id=NikGapps\nname=NikGapps Core\nversion=1\n",
        &[("service.sh", b"#!/system/bin/sh\necho gapps\n")],
    );
    write_mod(
        &root_a,
        "hw_accel",
        "id=hw_accel\nname=hw_accel\nversion=1\n",
        &[("service.sh", b"#!/system/bin/sh\necho accel\n")],
    );
    write_mod(
        &root_a,
        "account",
        "id=account\nname=account\nversion=1\n",
        &[("service.sh", b"#!/system/bin/sh\necho account\n")],
    );
    // 2. 纯静态 UI overlay（无任何载荷）→ 豁免
    write_mod(
        &root_a,
        "battery_icon_overlay",
        "id=battery_icon_overlay\nname=Battery Icon Overlay\nversion=1\n",
        &[],
    );
    // 2b. description 仅泛提 battery / touch 的普通调度/墓碑模块 → 绝不误报
    write_mod(
        &root_a,
        "noactive_tombstone",
        "id=noactive_tombstone\nname=NoActive Tombstone\nversion=1\ndescription=Save battery life and keep touch smooth\n",
        &[("service.sh", b"#!/system/bin/sh\necho freezer\n")],
    );
    // 3. 闭源 ELF 二进制（\x7fELF + /proc/oplus-votable）→ charging high
    let mut elf = b"\x7fELF".to_vec();
    elf.extend_from_slice(&[0u8; 64]);
    elf.extend_from_slice(b"/proc/oplus-votable");
    write_mod(
        &root_a,
        "wild_chg_bin",
        "id=wild_chg_bin\nname=WildChg\nversion=1\n",
        &[("bin/wild", &elf)],
    );
    // 4. extreme_gt_ab：仅 shell_temp 域且 warn（绝不误判 high / 不误禁）
    write_mod(
        &root_a,
        "extreme_gt_ab",
        "id=extreme_gt_ab\nname=Extreme GT AB\nversion=2\n",
        &[
            (
                "service.sh",
                b"#!/system/bin/sh\necho 295 > /proc/shell-temp\n",
            ),
            (
                "action.sh",
                b"#!/system/bin/sh\nmount --bind /tmp/a /sys/class/oplus_chg/battery/mmi_charging_enable\n",
            ),
        ],
    );
    // 5. 双根合并：modules 旧版 / modules_update 活跃新版（覆盖视图）
    write_mod(
        &root_a,
        "lz4kds",
        "id=lz4kds\nname=LZ4KDS\nversion=1.0\n",
        &[("preinit/preinit.conf", b"zram_algo=lz4kds\n")],
    );
    write_mod(
        &root_b,
        "lz4kds",
        "id=lz4kds\nname=LZ4KDS\nversion=1.1\n",
        &[("preinit/preinit.conf", b"zram_algo=lz4kds\n")],
    );
    // 6. 双根 disable 继承：modules_update 有新版无 disable，但 modules 下已被用户点禁用 → 非活跃，绝不误报
    write_mod(
        &root_a,
        "updated_then_disabled_chg",
        "id=updated_then_disabled_chg\nname=Updated Chg\nversion=1.0\n",
        &[
            ("disable", b""),
            ("service.sh", b"#!/system/bin/sh\necho 1 > /proc/oplus-votable/WIRED_FCC/force_active\n"),
        ],
    );
    write_mod(
        &root_b,
        "updated_then_disabled_chg",
        "id=updated_then_disabled_chg\nname=Updated Chg\nversion=2.0\n",
        &[(
            "service.sh",
            b"#!/system/bin/sh\necho 1 > /proc/oplus-votable/WIRED_FCC/force_active\n",
        )],
    );

    let cfg = Config::default();
    let decisions = std::collections::HashMap::new();
    let rep = crate::conflicts::scan_conflicts_in_roots(
        &[root_a.as_path(), root_b.as_path()],
        "menghua_ace5pro",
        &cfg,
        &decisions,
    );
    for bad in [
        "NikGapps",
        "hw_accel",
        "account",
        "battery_icon_overlay",
        "noactive_tombstone",
        "updated_then_disabled_chg",
    ] {
        assert!(
            !rep.conflicts.iter().any(|c| c.id == bad),
            "false positive {}: {:?}",
            bad,
            rep.conflicts.iter().map(|c| c.id.clone()).collect::<Vec<_>>()
        );
    }
    let wild = rep
        .conflicts
        .iter()
        .find(|c| c.id == "wild_chg_bin")
        .expect("ELF binary conflict missing");
    assert_eq!(wild.level, "high");
    assert!(wild.domains.contains(&"charging"));
    let gt = rep
        .conflicts
        .iter()
        .find(|c| c.id == "extreme_gt_ab")
        .expect("extreme_gt_ab conflict missing");
    assert_eq!(gt.level, "warn");
    assert_eq!(gt.domains, vec!["shell_temp"]);
    assert!(gt.reason.contains("/proc/shell-temp"), "{}", gt.reason);
    let lz: Vec<_> = rep.conflicts.iter().filter(|c| c.id == "lz4kds").collect();
    assert_eq!(lz.len(), 1);
    assert_eq!(lz[0].version, "1.1");
    assert!(lz[0].our_yielded);
    // 词边界纯函数
    assert!(!crate::conflicts::has_word_token("nikgapps", "pps"));
    assert!(crate::conflicts::has_word_token("my_pps_mod", "pps"));
    assert!(crate::conflicts::has_word_token("acc", "acc"));
    assert!(!crate::conflicts::has_word_token("hw_accel", "acc"));
    assert!(!crate::conflicts::has_word_token("account", "acc"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_3g_conflict_resolve_validation_and_actions() {
    let (base, env) = make_temp_env("v320_3g_resolve");
    let tgt = base.join("rival_zram");
    fs::create_dir_all(tgt.join("preinit")).unwrap();
    fs::write(
        tgt.join("module.prop"),
        "id=rival_zram\nname=Rival ZRAM\nversion=1\n",
    )
    .unwrap();
    fs::write(tgt.join("preinit/preinit.conf"), "zram_algo=lz4kds\n").unwrap();
    fs::write(env.log_dir.join("install_yields.conf"), "zram\trival_zram\tRival ZRAM\n").unwrap();

    // 路径/参数校验
    for bad in ["../evil", "menghua_ace5pro", "menghua_tempo", "a/b", ".hidden", "x\\y"] {
        let (rc, out) = dispatch_webui(
            &env,
            &[
                "conflict_resolve".into(),
                "uninstall_theirs".into(),
                bad.into(),
                "zram".into(),
            ],
        );
        assert_eq!(rc, 1, "{} -> {}", bad, out);
        assert!(out.contains("CODE=invalid_module_id"), "{}", out);
    }
    let (rc, out) = dispatch_webui(
        &env,
        &[
            "conflict_resolve".into(),
            "keep_theirs".into(),
            "missing_mod".into(),
            "zram".into(),
        ],
    );
    assert_eq!(rc, 1, "{}", out);
    assert!(out.contains("CODE=module_not_found"), "{}", out);
    let (rc, out) = dispatch_webui(
        &env,
        &[
            "conflict_resolve".into(),
            "keep_theirs".into(),
            "rival_zram".into(),
            "bogus".into(),
        ],
    );
    assert_eq!(rc, 1, "{}", out);
    assert!(out.contains("CODE=invalid_domains"), "{}", out);

    // keep_theirs：置 0 我方域 + 写裁决记录
    let _ = conf_update_keys(&env, &["ZRAM_ENABLE=1".to_string()], false);
    let (rc, out) = dispatch_webui(
        &env,
        &[
            "conflict_resolve".into(),
            "keep_theirs".into(),
            "rival_zram".into(),
            "zram".into(),
        ],
    );
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("ACTION=keep_theirs"), "{}", out);
    let (cfg, _) = load_config_and_policy(&env);
    assert_eq!(cfg.zram_enable, 0);
    let decisions = crate::conflicts::read_decisions(&env);
    assert_eq!(
        decisions.get("rival_zram").map(|s| s.as_str()),
        Some("zram")
    );
    assert!(crate::conflicts::pending_conflict_ids(&env)
        .iter()
        .all(|id| id != "rival_zram"));

    // uninstall_theirs：仅打 disable+remove，绝不 rm -rf，并重开我方域
    let (rc, out) = dispatch_webui(
        &env,
        &[
            "conflict_resolve".into(),
            "uninstall_theirs".into(),
            "rival_zram".into(),
            "zram".into(),
        ],
    );
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("ACTION=uninstall_theirs"), "{}", out);
    assert!(tgt.join("disable").exists());
    assert!(tgt.join("remove").exists());
    assert!(tgt.is_dir(), "target module dir must be preserved");
    let (cfg, _) = load_config_and_policy(&env);
    assert_eq!(cfg.zram_enable, 1);
    assert!(!crate::conflicts::read_decisions(&env).contains_key("rival_zram"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_3g_export_snapshot_csv_cleanup_bundle() {
    use crate::sys::read_trimmed;
    let (base, env) = make_temp_env("v320_3g_misc");

    // 1) export log 新前缀
    fs::write(env.log_file(), "hello\n").unwrap();
    let (rc, out) = dispatch_webui(&env, &["export".into(), "log".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("menghua_tempo-"), "{}", out);

    // 2) snapshot 全面脱敏
    fs::write(
        env.log_file(),
        "serialno=ABCDEF123456\nmail a@b.com\nGAUGE_SHUTDOWN_VOLTAGE=2800\n",
    )
    .unwrap();
    let (rc, out) = dispatch_webui(&env, &["snapshot".into()]);
    assert_eq!(rc, 0, "{}", out);
    let path = out
        .lines()
        .find_map(|l| l.strip_prefix("PATH="))
        .expect("snapshot PATH missing")
        .to_string();
    let ex = base.join("snap_x");
    fs::create_dir_all(&ex).unwrap();
    assert!(Command::new("tar")
        .args(["-xzf", &path, "-C", ex.to_str().unwrap()])
        .status()
        .unwrap()
        .success());
    let tail = fs::read_to_string(ex.join("log-tail.txt")).unwrap();
    assert!(!tail.contains("ABCDEF123456"), "{}", tail);
    assert!(!tail.contains("a@b.com"), "{}", tail);
    assert!(tail.contains("[REDACTED]"), "{}", tail);
    let summary = fs::read_to_string(ex.join("summary.txt")).unwrap();
    assert!(!summary.contains("a@b.com"), "{}", summary);
    let conf_snap = fs::read_to_string(ex.join("menghua_tempo.conf")).unwrap();
    assert!(conf_snap.contains("GAUGE_SHUTDOWN_VOLTAGE=2800"), "{}", conf_snap);

    // 3) cmd_csv_sessions 峰值功率遵循 cell_series
    fs::write(
        env.log_dir.join("menghua_ace5pro-run-1.csv"),
        "epoch,soc,vbat_mv,ibat_ma,temp\n1000,50,4000,2000,300\n",
    )
    .unwrap();
    let _ = conf_update_keys(&env, &["CELL_SERIES=1".to_string()], false);
    let (rc, out) = dispatch_webui(&env, &["csv_sessions".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("PEAK_W=8.0"), "{}", out);

    // 4) cleanup_transient_files 清 .sys_wp_stage.* 与 .wp_*_upload.b64
    let webroot = env.mod_dir.join("webroot");
    fs::create_dir_all(&webroot).unwrap();
    fs::write(webroot.join(".sys_wp_stage.123.jpg"), "x").unwrap();
    fs::write(env.log_dir.join(".wp_abc_upload.b64"), "x").unwrap();
    crate::service::cleanup_transient_files(&env, false);
    assert!(!webroot.join(".sys_wp_stage.123.jpg").exists());
    assert!(!env.log_dir.join(".wp_abc_upload.b64").exists());

    // 5) bundle 含 app_charge_rules.conf 与 VOOC_CURR / WIRED_FCC
    fs::write(env.mod_dir.join("app_charge_rules.conf"), "com.foo=cap\n").unwrap();
    for node in ["VOOC_CURR", "WIRED_FCC"] {
        let d = env.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
        fs::write(d.join("status"), format!("{}: effective=0\n", node)).unwrap();
    }
    let rep = crate::bundle::export_diag_bundle(&env, None, false).expect("bundle");
    let ex2 = base.join("bundle_x");
    fs::create_dir_all(&ex2).unwrap();
    assert!(Command::new("tar")
        .args(["-xzf", rep.path.to_str().unwrap(), "-C", ex2.to_str().unwrap()])
        .status()
        .unwrap()
        .success());
    assert!(ex2.join("04_config/app_charge_rules.conf").is_file());
    let vot = fs::read_to_string(ex2.join("03_votable.txt")).unwrap();
    assert!(
        vot.contains("VOOC_CURR/") && vot.contains("WIRED_FCC/"),
        "{}",
        vot
    );
    // 避免未使用导入告警
    assert_eq!(read_trimmed(&env.mmi_file).as_deref(), Some("1"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v320_3g_review_fixes_uv_guard_and_resolve_dedup() {
    let (base, env) = make_temp_env("v320_3g_rev_fix");
    // 1) SHUTDOWN_TERM_ENABLE=0 时仅抬高 GAUGE_SHUTDOWN_VOLTAGE 2800->2900，
    //    实测单芯 2980mV（高于 2900+50=2950，但低于 restore_target 3000+50=3050）→ 必须放行！
    let _ = conf_update_keys(
        &env,
        &[
            "SHUTDOWN_ENABLE=1".into(),
            "SHUTDOWN_TERM_ENABLE=0".into(),
            "GAUGE_SHUTDOWN_VOLTAGE=2800".into(),
            "GAUGE_TERM_VOLTAGE=2850".into(),
        ],
        false,
    );
    fs::write(env.ps_batt_dir.join("voltage_now"), "2980000\n").unwrap();
    let (rc, out) = dispatch_webui(
        &env,
        &["set_conf".into(), "GAUGE_SHUTDOWN_VOLTAGE=2900".into()],
    );
    assert_eq!(rc, 0, "should not be falsely blocked by disabled term target: {}", out);

    // 继续抬高到 2950（2980 <= 2950+50=3000）→ 必须精确按 target_mv=2950 拦截
    let (rc, out) = dispatch_webui(
        &env,
        &["set_conf".into(), "GAUGE_SHUTDOWN_VOLTAGE=2950".into()],
    );
    assert_eq!(rc, 1, "{}", out);
    assert!(out.contains("CODE=uv_low_vbat"), "{}", out);
    assert!(out.contains("target_mv=2950"), "{}", out);

    // 2) keep_theirs 重复点击同一模块 → conflict_decisions.conf 去重为单行，且 charging 域清壳温注入
    let tgt = base.join("rival_chg");
    fs::create_dir_all(&tgt).unwrap();
    fs::write(
        tgt.join("module.prop"),
        "id=rival_chg\nname=Rival Charging\nversion=1\n",
    )
    .unwrap();
    fs::write(
        tgt.join("service.sh"),
        "#!/system/bin/sh\necho 1 > /proc/oplus-votable/WIRED_FCC/force_active\n",
    )
    .unwrap();
    for _ in 0..2 {
        let (rc, out) = dispatch_webui(
            &env,
            &[
                "conflict_resolve".into(),
                "keep_theirs".into(),
                "rival_chg".into(),
                "charging".into(),
            ],
        );
        assert_eq!(rc, 0, "{}", out);
    }
    let dec_txt = fs::read_to_string(env.log_dir.join("conflict_decisions.conf")).unwrap();
    let lines: Vec<&str> = dec_txt
        .lines()
        .filter(|l| l.starts_with("rival_chg="))
        .collect();
    assert_eq!(lines, vec!["rival_chg=charging"], "duplicate decision lines: {}", dec_txt);

    // 3) uninstall_theirs 恢复 jierong 时立即同步 shutdown_voltage 节点，不等重启
    let _ = conf_update_keys(
        &env,
        &[
            "SHUTDOWN_ENABLE=0".into(),
            "GAUGE_SHUTDOWN_VOLTAGE=2800".into(),
        ],
        false,
    );
    let tgt_uv = base.join("rival_uv");
    fs::create_dir_all(&tgt_uv).unwrap();
    fs::write(
        tgt_uv.join("module.prop"),
        "id=rival_uv\nname=Rival UV\nversion=1\n",
    )
    .unwrap();
    fs::write(
        tgt_uv.join("service.sh"),
        "#!/system/bin/sh\necho GAUGE_SHUTDOWN_VOLTAGE=2800\n",
    )
    .unwrap();
    let (rc, out) = dispatch_webui(
        &env,
        &[
            "conflict_resolve".into(),
            "uninstall_theirs".into(),
            "rival_uv".into(),
            "jierong".into(),
        ],
    );
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("REBOOT_REQUIRED=1"), "{}", out);
    let (cfg, _) = load_config_and_policy(&env);
    assert_eq!(cfg.shutdown_enable, 1);
    let _ = fs::remove_dir_all(&base);
}

// ============================================================================
// V3.3.0 阶段 4D-1 新增单测：uv_unlock 纯函数决策层
// ============================================================================

#[test]
fn test_v330_4d1_uv_guard_allows_normal_step_down() {
    use crate::uv_unlock::{evaluate_uv_guard, UvGuardDecision, UvGuardInput};
    // ① 正常降压（2800 < 当前 3000）：不需要 50mV 裕量，低电压也放行
    let d = evaluate_uv_guard(&UvGuardInput {
        is_term: false,
        cur_active: true,
        cur_mv: 3000,
        force: true,
        target_mv: 2800,
        restore_target_mv: 3000,
        vbat_mv: 2700,
        uv_force: false,
    });
    assert_eq!(d, UvGuardDecision::Allow);
}

#[test]
fn test_v330_4d1_uv_guard_allows_raise_with_headroom() {
    use crate::uv_unlock::{evaluate_uv_guard, UvGuardDecision, UvGuardInput};
    // ② 抬高目标 2800 -> 2900，vbat 2950 >= 2900 + 50：放行
    let d = evaluate_uv_guard(&UvGuardInput {
        is_term: false,
        cur_active: true,
        cur_mv: 2800,
        force: true,
        target_mv: 2900,
        restore_target_mv: 3000,
        vbat_mv: 2950,
        uv_force: false,
    });
    assert_eq!(d, UvGuardDecision::Allow);
}

#[test]
fn test_v330_4d1_uv_guard_blocks_raise_without_headroom() {
    use crate::uv_unlock::{evaluate_uv_guard, UvGuardDecision, UvGuardInput};
    // ③ 抬高目标但 vbat 2949 < 2900 + 50：拦截并给出原因
    let d = evaluate_uv_guard(&UvGuardInput {
        is_term: false,
        cur_active: true,
        cur_mv: 2800,
        force: true,
        target_mv: 2900,
        restore_target_mv: 3000,
        vbat_mv: 2949,
        uv_force: false,
    });
    assert_eq!(
        d,
        UvGuardDecision::Block {
            reason: "vbat=2949<need=2950".to_string()
        }
    );
}

#[test]
fn test_v330_4d1_uv_guard_blocks_restore_without_headroom() {
    use crate::uv_unlock::{evaluate_uv_guard, UvGuardDecision, UvGuardInput};
    // ④ 关闭解容恢复原厂 3000，vbat 3049 < 3000 + 50：拦截
    let d = evaluate_uv_guard(&UvGuardInput {
        is_term: false,
        cur_active: true,
        cur_mv: 2800,
        force: false,
        target_mv: 0,
        restore_target_mv: 3000,
        vbat_mv: 3049,
        uv_force: false,
    });
    assert_eq!(
        d,
        UvGuardDecision::Block {
            reason: "vbat=3049<need=3050".to_string()
        }
    );
}

#[test]
fn test_v330_4d1_uv_guard_force_bypasses() {
    use crate::uv_unlock::{evaluate_uv_guard, UvGuardDecision, UvGuardInput};
    // ⑤ force = true 显式放行
    let d = evaluate_uv_guard(&UvGuardInput {
        is_term: false,
        cur_active: true,
        cur_mv: 2800,
        force: true,
        target_mv: 2900,
        restore_target_mv: 3000,
        vbat_mv: 2949,
        uv_force: true,
    });
    assert_eq!(d, UvGuardDecision::Allow);
}

#[test]
fn test_v330_4d1_uv_guard_term_node_never_blocks() {
    use crate::uv_unlock::{evaluate_uv_guard, UvGuardDecision, UvGuardInput};
    // ⑥ TERM 节点即使需要裕量、vbat 极低也不拦截
    let d = evaluate_uv_guard(&UvGuardInput {
        is_term: true,
        cur_active: true,
        cur_mv: 2800,
        force: true,
        target_mv: 2900,
        restore_target_mv: 3000,
        vbat_mv: 1000,
        uv_force: false,
    });
    assert_eq!(d, UvGuardDecision::Allow);
}

#[test]
fn test_v330_4d1_uv_guard_vbat_unavailable_blocks() {
    use crate::uv_unlock::{evaluate_uv_guard, UvGuardDecision, UvGuardInput};
    // ⑦ vbat 不可用（0 哨兵）：需要裕量时 fail-closed 拦截
    let d = evaluate_uv_guard(&UvGuardInput {
        is_term: false,
        cur_active: true,
        cur_mv: 2800,
        force: true,
        target_mv: 2900,
        restore_target_mv: 3000,
        vbat_mv: 0,
        uv_force: false,
    });
    assert_eq!(
        d,
        UvGuardDecision::Block {
            reason: "vbat_unavailable(need>2950mV)".to_string()
        }
    );
}

#[test]
fn test_v330_4d1_uv_guard_boundary_allows_at_exact_margin() {
    use crate::uv_unlock::{evaluate_uv_guard, UvGuardDecision, UvGuardInput};
    // ⑧ 节点层边界语义：vbat == target + 50 放行（low_vbat_guard_allow 的 >=）
    let base = UvGuardInput {
        is_term: false,
        cur_active: true,
        cur_mv: 2800,
        force: true,
        target_mv: 2900,
        restore_target_mv: 3000,
        vbat_mv: 2950,
        uv_force: false,
    };
    assert_eq!(evaluate_uv_guard(&base), UvGuardDecision::Allow);
    assert!(matches!(
        evaluate_uv_guard(&UvGuardInput {
            vbat_mv: 2949,
            ..base
        }),
        UvGuardDecision::Block { .. }
    ));
}

#[test]
fn test_v330_4d1_uv_guard_inactive_unlock_lowering_allowed() {
    use crate::uv_unlock::{evaluate_uv_guard, UvGuardDecision, UvGuardInput};
    // ⑨ 当前在原厂档且开启解容降压（2800 <= 3000）：永不拦截
    let d = evaluate_uv_guard(&UvGuardInput {
        is_term: false,
        cur_active: false,
        cur_mv: 0,
        force: true,
        target_mv: 2800,
        restore_target_mv: 3000,
        vbat_mv: 0,
        uv_force: false,
    });
    assert_eq!(d, UvGuardDecision::Allow);
    // 但高于原厂档的强制目标仍需裕量
    let high = evaluate_uv_guard(&UvGuardInput {
        is_term: false,
        cur_active: false,
        cur_mv: 0,
        force: true,
        target_mv: 3100,
        restore_target_mv: 3000,
        vbat_mv: 3100,
        uv_force: false,
    });
    assert_eq!(
        high,
        UvGuardDecision::Block {
            reason: "vbat=3100<need=3150".to_string()
        }
    );
}

#[test]
fn test_v330_4d1_uv_conf_guard_boundary_blocks_at_exact_margin() {
    use crate::uv_unlock::{evaluate_uv_conf_guard, UvConfGuardDecision, UvConfGuardInput};
    // ⑩ 事务层边界语义：vbat == target + 50 仍拦截（沿用原 `<=` 比较方向）
    let base = UvConfGuardInput {
        old_enable: 1,
        new_enable: 0,
        old_term_enable: 0,
        new_term_enable: 0,
        old_gauge_shutdown_mv: 2800,
        new_gauge_shutdown_mv: 2800,
        old_gauge_term_mv: 0,
        new_gauge_term_mv: 0,
        restore_target_mv: 3000,
        vbat_mv: Some(3050),
        uv_force: false,
    };
    assert_eq!(
        evaluate_uv_conf_guard(&base),
        UvConfGuardDecision::Block {
            detail: "vbat_cell_mv=3050;target_mv=3000".to_string()
        }
    );
    assert_eq!(
        evaluate_uv_conf_guard(&UvConfGuardInput {
            vbat_mv: Some(3051),
            ..base
        }),
        UvConfGuardDecision::Allow
    );
}

#[test]
fn test_v330_4d1_uv_conf_guard_force_and_no_raise_allowed() {
    use crate::uv_unlock::{evaluate_uv_conf_guard, UvConfGuardDecision, UvConfGuardInput};
    // ⑪ 显式 force 放行 / 未抬高不设门槛 / vbat 不可用映射为 unavailable
    let force = UvConfGuardInput {
        old_enable: 1,
        new_enable: 0,
        old_term_enable: 0,
        new_term_enable: 0,
        old_gauge_shutdown_mv: 2800,
        new_gauge_shutdown_mv: 2800,
        old_gauge_term_mv: 0,
        new_gauge_term_mv: 0,
        restore_target_mv: 3000,
        vbat_mv: Some(2000),
        uv_force: true,
    };
    assert_eq!(evaluate_uv_conf_guard(&force), UvConfGuardDecision::Allow);
    // 2800 -> 2700（未抬高）：target = 0，直接放行
    let no_raise = UvConfGuardInput {
        old_enable: 1,
        new_enable: 1,
        old_gauge_shutdown_mv: 2800,
        new_gauge_shutdown_mv: 2700,
        vbat_mv: Some(1000),
        uv_force: false,
        ..force
    };
    assert_eq!(
        evaluate_uv_conf_guard(&no_raise),
        UvConfGuardDecision::Allow
    );
    // vbat 不可用 + 需要门槛：拦截且 detail 写 unavailable
    let unavailable = UvConfGuardInput {
        vbat_mv: None,
        uv_force: false,
        ..force
    };
    assert_eq!(
        evaluate_uv_conf_guard(&unavailable),
        UvConfGuardDecision::Block {
            detail: "vbat_cell_mv=unavailable;target_mv=3000".to_string()
        }
    );
}

// ───────────────── V3.3.0 阶段 4A/4C：真健康度与 Votable 选票后端 ─────────────────

fn te_bytes(rows: &[(u32, i32, i32)]) -> Vec<u8> {
    let mut v = Vec::new();
    for &(uv, fcc, soh) in rows {
        v.extend_from_slice(&uv.to_be_bytes());
        v.extend_from_slice(&fcc.to_be_bytes());
        v.extend_from_slice(&soh.to_be_bytes());
    }
    v
}

fn csv_header() -> &'static str {
    "epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n"
}

fn csv_valid(dt: f64, rows: usize, soc0: i64, soc1: i64, ibat: f64) -> String {
    let mut s = String::from(csv_header());
    for i in 0..=rows {
        let ts = 1_700_000_000.0 + i as f64 * dt;
        let soc = soc0 + (soc1 - soc0) * i as i64 / rows as i64;
        s.push_str(&format!(
            "{},{},{},{},350,10000,15,3000,adj=0 err=0 int=0\n",
            ts, soc, 4200, ibat
        ));
    }
    s
}

fn batt_status(env: &SysEnv) -> String {
    let (cfg, policy) = load_config_and_policy(env);
    let all = crate::webui::list_csv_files_sorted(&env.log_dir, false);
    let cands: Vec<crate::batt_health::CsvCandidate<'_>> = all
        .iter()
        .map(|f| crate::batt_health::CsvCandidate {
            name: f.0.as_str(),
            path: f.1.as_path(),
            size: f.2,
            mtime: f.3,
        })
        .collect();
    crate::batt_health::status_kv(
        env,
        &cfg,
        policy.cell_series,
        &cands,
        crate::webui::read_csv_text,
    )
}

#[test]
fn test_430_4a_term_coeff_parse_big_endian_signed() {
    use crate::batt_health::{parse_term_coeff, TermCoeff};
    // 同时兼容 mV（如 Ace 5 Pro 真机 3000..=3300）与 µV（3_100_000）并过滤越界项（1_000）。
    let mut b = te_bytes(&[
        (3_100_000, 210, 3),
        (3_200_000, -50, -2),
        (3_000, 800, 4),
        (1_000, 1, 1),
    ]);
    b.extend_from_slice(&[1, 2, 3, 4, 5]);
    let t = parse_term_coeff(&b);
    assert_eq!(t.len(), 3);
    assert_eq!(
        t[0],
        TermCoeff {
            vbat_uv: 3_100_000,
            fcc_offset: 210,
            soh_offset: 3
        }
    );
    assert_eq!(
        t[1],
        TermCoeff {
            vbat_uv: 3_200_000,
            fcc_offset: -50,
            soh_offset: -2
        }
    );
    assert_eq!(
        t[2],
        TermCoeff {
            vbat_uv: 3_000_000,
            fcc_offset: 800,
            soh_offset: 4
        }
    );
    assert!(parse_term_coeff(&[0u8; 11]).is_empty());
}

#[test]
fn test_430_4a_term_level_select() {
    use crate::batt_health::{select_term_level, TermCoeff};
    let mk = |uv: u32, fcc: i32, soh: i32| TermCoeff {
        vbat_uv: uv,
        fcc_offset: fcc,
        soh_offset: soh,
    };
    let t = vec![
        mk(3_000_000, 800, 4),
        mk(3_100_000, 900, 6),
        mk(3_200_000, 1000, 9),
    ];
    assert_eq!(select_term_level(&t, 3_100_000).unwrap(), mk(3_100_000, 900, 6));
    assert_eq!(select_term_level(&t, 3_150_000).unwrap(), mk(3_100_000, 900, 6));
    // 低于表最低档（如解容 2800/2900 mV < 3000 mV）：内核不加补偿，返回零偏移档
    assert_eq!(select_term_level(&t, 2_900_000).unwrap(), mk(2_900_000, 0, 0));
    assert!(select_term_level(&[], 3_100_000).is_none());
}

#[test]
fn test_430_4a_raw_soh_capped_and_clamp() {
    use crate::batt_health::{compute_raw_soh, soh_is_capped};
    // 封顶 100% 且正偏移：合法最小整数下界 r_min=98（98 + 98*3/100 = 100）
    let v = compute_raw_soh(100, 3).unwrap();
    assert_eq!(format!("{:.1}", v), "98.0");
    assert!(soh_is_capped(100, 3));
    // 未封顶：对齐内核整数公式 r + r * 3 / 100 = 96 -> 精确唯一整数解 r = 94（94 + 2 = 96）
    let v2 = compute_raw_soh(96, 3).unwrap();
    assert_eq!(format!("{:.1}", v2), "94.0");
    assert!(!soh_is_capped(96, 3));
    // 零偏移：原样返回表显值
    assert_eq!(compute_raw_soh(88, 0).unwrap(), 88.0);
    // 负偏移反推超过 100% → 限幅 100.0
    assert_eq!(compute_raw_soh(99, -5).unwrap(), 100.0);
    assert!(compute_raw_soh(0, 3).is_none());
    assert!(compute_raw_soh(50, -100).is_none());
    assert!(!soh_is_capped(100, 0));
    assert!(!soh_is_capped(100, -1));
}

#[test]
fn test_430_4a_raw_fcc_formula() {
    use crate::batt_health::compute_raw_fcc;
    // 对齐内核整数截断除法：5900 - (210 * 97) / 100 = 5900 - 203 = 5697
    assert_eq!(compute_raw_fcc(5900, 210, 97.087), Some(5697));
    assert_eq!(compute_raw_fcc(4844, 0, 88.0), Some(4844));
    assert_eq!(compute_raw_fcc(5900, -100, 95.0), Some(5995));
    assert_eq!(compute_raw_fcc(100, 5000, 100.0), None);
    assert_eq!(compute_raw_fcc(0, 210, 97.0), None);
    assert_eq!(compute_raw_fcc(5900, 210, 0.0), None);
}

#[test]
fn test_430_4a_bcc_cells_bounds() {
    use crate::batt_health::parse_bcc_cells;
    let mut p = vec!["0"; 19];
    p[6] = "4125";
    p[11] = "4118";
    assert_eq!(parse_bcc_cells(&p.join(",")), (Some(4125), Some(4118)));
    let mut short = vec!["0"; 18];
    short[6] = "4125";
    assert_eq!(parse_bcc_cells(&short.join(",")), (None, None));
    let mut hi = vec!["0"; 19];
    hi[6] = "4701";
    hi[11] = "4118";
    assert_eq!(parse_bcc_cells(&hi.join(",")), (None, Some(4118)));
    let mut lo = vec!["0"; 19];
    lo[6] = "4125";
    lo[11] = "2499";
    assert_eq!(parse_bcc_cells(&lo.join(",")), (Some(4125), None));
}

#[test]
fn test_430_4a_qmax_normalize_and_dual() {
    use crate::batt_health::{normalize_qmax, parse_qmax_logs};
    assert_eq!(normalize_qmax(59_200, Some(6100)), Some(5920));
    assert_eq!(normalize_qmax(5920, Some(6100)), Some(5920));
    assert_eq!(normalize_qmax(59_200, None), Some(5920));
    assert_eq!(normalize_qmax(100, Some(6100)), None);
    assert_eq!(normalize_qmax(0, Some(6100)), None);
    assert_eq!(
        parse_qmax_logs("a,batt_qmax,c", "1,59200,3", Some(6100)),
        Some(5920)
    );
    assert_eq!(
        parse_qmax_logs("batt_qmax0,batt_qmax1", "59200,59200", Some(6100)),
        Some(5920)
    );
    assert_eq!(
        parse_qmax_logs(",batt_qmax", ",5920", Some(6100)),
        Some(5920)
    );
    assert_eq!(parse_qmax_logs("foo,bar", "1,2", None), None);
}

#[test]
fn test_430_4a_dec_cv_cc_parse() {
    use crate::batt_health::parse_dec_cv_cc;
    assert_eq!(parse_dec_cv_cc("20"), Some(20));
    assert_eq!(parse_dec_cv_cc("0\n"), Some(0));
    assert_eq!(parse_dec_cv_cc("dec_cv_cc=20"), Some(20));
    assert_eq!(parse_dec_cv_cc("DEC_CV_CC: 20 mV"), Some(20));
    // 多键值行：不得误取 dec_cc
    assert_eq!(parse_dec_cv_cc("dec_cv=20, dec_cc=100"), Some(20));
    assert_eq!(parse_dec_cv_cc("fv_dec=15 cc_dec=50"), Some(15));
    assert_eq!(parse_dec_cv_cc("-5"), None);
    assert_eq!(parse_dec_cv_cc("N/A"), None);
    assert_eq!(parse_dec_cv_cc("501"), None);
    assert_eq!(parse_dec_cv_cc("abc"), None);
}

#[test]
fn test_430_4a_design_cap_units() {
    use crate::batt_health::parse_design_cap;
    assert_eq!(parse_design_cap("6100000"), Some(6100));
    assert_eq!(parse_design_cap("6100\n"), Some(6100));
    assert_eq!(parse_design_cap("99999"), None);
    assert_eq!(parse_design_cap("0"), None);
    assert_eq!(parse_design_cap("abc"), None);
}

#[test]
fn test_430_4a_csv_coulomb_integral() {
    use crate::batt_health::parse_csv_session;
    let s = csv_valid(30.0, 40, 20, 80, -6000.0);
    let ses = parse_csv_session(&s).unwrap();
    assert!(
        (ses.raw_est_fcc_mah - 3333.33).abs() < 1.0,
        "{}",
        ses.raw_est_fcc_mah
    );
    assert!(ses.ir_mohm.is_none());
}

#[test]
fn test_430_4a_csv_session_rejects() {
    use crate::batt_health::parse_csv_session;
    let mk = |gap: f64, dsoc: i64, rows: usize, reverse: bool| -> String {
        let mut s = String::from(csv_header());
        for i in 0..=rows {
            let mut ts = 1_700_000_000.0 + i as f64 * 30.0;
            if reverse && i == 5 {
                ts -= 100.0;
            }
            if i == 10 {
                ts += gap;
            }
            let soc = 20 + dsoc * i as i64 / rows as i64;
            s.push_str(&format!(
                "{},{},4200,-6000,350,10000,15,3000,adj=0 err=0 int=0\n",
                ts, soc
            ));
        }
        s
    };
    assert!(parse_csv_session(&mk(120.0, 60, 40, false)).is_none());
    assert!(parse_csv_session(&mk(0.0, 60, 40, true)).is_none());
    assert!(parse_csv_session(&mk(0.0, 29, 40, false)).is_none());
    assert!(parse_csv_session(&mk(0.0, 60, 18, false)).is_none());
}

#[test]
fn test_430_4a_csv_ir_estimate() {
    use crate::batt_health::parse_csv_session;
    let mut s = String::from(csv_header());
    for i in 0..=40 {
        let ts = 1_700_000_000.0 + i as f64 * 30.0;
        let soc = 20 + 60 * i as i64 / 40;
        let (v, cur) = if i % 2 == 0 {
            (4200.0, -4000.0)
        } else {
            (4250.0, -5000.0)
        };
        s.push_str(&format!(
            "{},{},{},{},350,10000,15,3000,adj=0 err=0 int=0\n",
            ts, soc, v, cur
        ));
    }
    let ses = parse_csv_session(&s).unwrap();
    let ir = ses.ir_mohm.expect("ir");
    assert!((ir - 50.0).abs() < 0.001, "{}", ir);
}

#[test]
fn test_430_4a_2s_csv_align() {
    use crate::batt_health::align_est_fcc;
    // 2S + 系统按等效 1S 双倍容量（6100）上报：单芯 3000 → 6000
    assert_eq!(align_est_fcc(3000.0, CellSeries::S2, Some(6100)), Some(6000.0));
    // 2S 老化后 battery_fcc 跌破 4500（实机 4386）：单芯 2332 → 4664
    assert_eq!(align_est_fcc(2332.0, CellSeries::S2, Some(4386)), Some(4664.0));
    // 2S 临界参考 3600 且 raw=3000 更接近 3600 而非 6000：不误翻倍
    assert_eq!(align_est_fcc(3000.0, CellSeries::S2, Some(3600)), Some(3000.0));
    // 系统按单芯口径（3050）上报：保持原值
    assert_eq!(align_est_fcc(3000.0, CellSeries::S2, Some(3050)), Some(3000.0));
    // 1S 机：不做 ×2
    assert_eq!(align_est_fcc(3000.0, CellSeries::S1, Some(6100)), Some(3000.0));
    // 无参考容量：保持原值
    assert_eq!(align_est_fcc(3000.0, CellSeries::S2, None), Some(3000.0));
    // 对齐后仍超出 2500..8000 → 丢弃
    assert_eq!(align_est_fcc(1000.0, CellSeries::S2, Some(6100)), None);
}

#[test]
fn test_430_4a_csv_cache_hit_no_reopen() {
    let (base, env) = make_temp_env("4a_csv_cache_hit");
    let p = env.log_dir.join("cvchg-run-1700000000.csv");
    fs::write(&p, csv_valid(30.0, 40, 20, 80, -6000.0)).unwrap();
    let calls = std::cell::Cell::new(0usize);
    let read = |path: &std::path::Path| -> Option<String> {
        calls.set(calls.get() + 1);
        crate::webui::read_csv_text(path)
    };
    let (cfg, policy) = load_config_and_policy(&env);
    let all = crate::webui::list_csv_files_sorted(&env.log_dir, false);
    let cands: Vec<crate::batt_health::CsvCandidate<'_>> = all
        .iter()
        .map(|f| crate::batt_health::CsvCandidate {
            name: f.0.as_str(),
            path: f.1.as_path(),
            size: f.2,
            mtime: f.3,
        })
        .collect();
    let out1 = crate::batt_health::status_kv(&env, &cfg, policy.cell_series, &cands, read);
    assert_eq!(calls.get(), 1);
    assert!(out1.contains("CSV_EST_SAMPLES=1\n"));
    assert!(env.log_dir.join(".csv_health_cache").is_file());
    let est1 = out1
        .lines()
        .find(|l| l.starts_with("CSV_EST_FCC_MAH="))
        .unwrap()
        .to_string();
    // 同长度改写 CSV 并还原 mtime：签名不变 → 命中缓存，0 次打开 CSV
    let md = fs::metadata(&p).unwrap();
    let mt = md.modified().unwrap();
    let orig = fs::read_to_string(&p).unwrap();
    let changed = orig.replace("-6000", "-5000");
    assert_eq!(changed.len(), orig.len());
    fs::write(&p, &changed).unwrap();
    let f = fs::OpenOptions::new().write(true).open(&p).unwrap();
    f.set_modified(mt).unwrap();
    drop(f);
    let out2 = crate::batt_health::status_kv(&env, &cfg, policy.cell_series, &cands, read);
    assert_eq!(calls.get(), 1, "cache hit must not reopen CSV");
    let est2 = out2
        .lines()
        .find(|l| l.starts_with("CSV_EST_FCC_MAH="))
        .unwrap()
        .to_string();
    assert_eq!(est1, est2);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_430_4a_csv_cache_invalidates_new_file() {
    let (base, env) = make_temp_env("4a_csv_cache_new");
    fs::write(
        env.log_dir.join("cvchg-run-1700000000.csv"),
        csv_valid(30.0, 40, 20, 80, -6000.0),
    )
    .unwrap();
    let out1 = batt_status(&env);
    assert!(out1.contains("CSV_EST_SAMPLES=1\n"));
    fs::write(
        env.log_dir.join("cvchg-run-1700001000.csv"),
        csv_valid(30.0, 40, 20, 80, -6000.0),
    )
    .unwrap();
    let out2 = batt_status(&env);
    assert!(out2.contains("CSV_EST_SAMPLES=2\n"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_430_4a_dt_cache_boot_invalidation() {
    let (base, mut env) = make_temp_env("4a_dt_boot");
    let p = base.join("term.bin");
    fs::write(&p, te_bytes(&[(3_100_000, 210, 3)])).unwrap();
    env.dt_term_coeff_file = Some(p.clone());
    fs::write(&env.boot_id_file, "bootA\n").unwrap();
    let out1 = batt_status(&env);
    assert!(out1.contains("BATT_TERM_COEFF_OK=1\n"));
    assert!(out1.contains("BATT_TERM_FCC_OFFSET=210\n"));
    // 重启（boot_id 变化）+ 新表内容 → 缓存失效并重读
    fs::write(&p, te_bytes(&[(3_100_000, 111, 3)])).unwrap();
    fs::write(&env.boot_id_file, "bootB\n").unwrap();
    let out2 = batt_status(&env);
    assert!(out2.contains("BATT_TERM_COEFF_OK=1\n"));
    assert!(out2.contains("BATT_TERM_FCC_OFFSET=111\n"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_430_4a_status_kv_full_offline() {
    let (base, env) = make_temp_env("4a_full");
    fs::write(env.batt_dir.join("battery_soh"), "100\n").unwrap();
    fs::write(env.batt_dir.join("battery_fcc"), "5900\n").unwrap();
    fs::write(env.batt_dir.join("charge_full_design"), "6100000\n").unwrap();
    fs::write(env.batt_dir.join("battery_type"), "battery\n").unwrap();
    let mut p = vec!["0"; 19];
    p[6] = "4125";
    p[11] = "4118";
    fs::write(env.bcc_parms_file.clone(), p.join(",")).unwrap();
    fs::write(&env.dec_cv_cc_file, "20\n").unwrap();
    let tp = env
        .dt_root
        .join("soc/oplus,mms_gauge/battery/deep_spec,term_coeff");
    fs::create_dir_all(tp.parent().unwrap()).unwrap();
    fs::write(&tp, te_bytes(&[(3_100_000, 210, 3)])).unwrap();
    fs::write(&env.boot_id_file, "bootA\n").unwrap();
    fs::write(
        &env.head_file,
        ",batt_temp,shell_temp,vbat_mv,ibat_ma,batt_soc,ui_soc,wired_online,charge_type,wired_vbus_mv,batt_qmax\n",
    )
    .unwrap();
    fs::write(
        &env.content_file,
        ",385,372,4420,-6800,62,64,1,15,10800,5920\n",
    )
    .unwrap();
    let out = batt_status(&env);
    // V3.3.0 4G：再增 BATT_FCC_DELTA_MIN / MAX / BATT_TERM_VBAT_SRC / BATT_TERM_TABLE_MATCH。
    assert_eq!(out.lines().count(), 24);
    for want in [
        "BATT_DESIGN_CAP=6100",
        "BATT_TERM_COEFF_OK=1",
        "BATT_TERM_VBAT_UV=3100000",
        "BATT_TERM_FCC_OFFSET=210",
        "BATT_TERM_SOH_OFFSET=3",
        "BATT_TERM_BELOW_MIN=0",
        "BATT_RAW_SOH=98.0",
        "BATT_RAW_SOH_CAPPED=1",
        "BATT_RAW_FCC=5690",
        "BATT_RAW_FCC_MIN=5690",
        "BATT_RAW_FCC_MAX=5695",
        "BATT_FCC_ACTUAL_DELTA=210",
        "BATT_FCC_DELTA_MIN=205",
        "BATT_FCC_DELTA_MAX=210",
        "BATT_TERM_VBAT_SRC=default_3100",
        "BATT_TERM_TABLE_MATCH=exact_model",
        "BATT_QMAX_MAH=5920",
        "CELL1_MV=4125",
        "CELL2_MV=4118",
        "CELL_DIFF_MV=7",
        "BATT_FV_DEC_MV=20",
        "CSV_EST_SAMPLES=0",
        "CSV_EST_FCC_MAH=",
        "CSV_AVG_IR_MOHM=",
    ] {
        assert!(out.contains(&format!("{}\n", want)), "missing {}\n{}", want, out);
    }
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_430_4a_status_kv_degraded() {
    let (base, env) = make_temp_env("4a_degraded");
    let out = batt_status(&env);
    assert_eq!(out.lines().count(), 24);
    assert!(out.contains("BATT_TERM_COEFF_OK=0\n"));
    assert!(out.contains("BATT_TERM_VBAT_SRC=default_3100\n"));
    assert!(out.contains("BATT_TERM_TABLE_MATCH=none\n"));
    assert!(out.contains("BATT_RAW_SOH_CAPPED=0\n"));
    assert!(out.contains("CSV_EST_SAMPLES=0\n"));
    assert!(out.contains("BATT_RAW_SOH=\n"));
    assert!(out.contains("CELL1_MV=\n"));
    assert!(out.contains("BATT_FV_DEC_MV=\n"));
    let (rc, st) = dispatch_webui(&env, &["status".to_string()]);
    assert_eq!(rc, 0);
    assert!(st.contains("HEALTH_SOH="));
    assert!(st.contains("BATT_TERM_COEFF_OK=0\n"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_430_4c_whitelist_rejects_traversal() {
    use crate::webui::voter_node_allowed;
    assert!(voter_node_allowed("PPS_CURR"));
    assert!(voter_node_allowed("GAUGE_TERM_VOLTAGE"));
    assert!(voter_node_allowed("USB_ICL"));
    for bad in [
        "",
        "A",
        "../UFCS_CURR",
        "ufcs_curr",
        "UFCS_CURR\n",
        "UFCS_CURR ",
        "FOO",
        "CHG_DISABLE_X",
        "0123456789012345678901234567890123456789012345678901234567890123456789",
    ] {
        assert!(!voter_node_allowed(bad), "should reject {:?}", bad);
    }
    let (base, env) = make_temp_env("4c_whitelist");
    let (rc, out) = crate::webui::cmd_node_voters(&env, "../UFCS_CURR");
    assert_eq!(rc, 1);
    assert!(out.contains("CODE=invalid_arg\n"));
    let (rc2, out2) = crate::webui::cmd_node_voters(&env, "");
    assert_eq!(rc2, 1);
    assert!(out2.contains("CODE=invalid_arg\n"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_430_4c_node_voters_min_kernel_format() {
    use crate::webui::{
        format_node_voters_kv, parse_node_voters, NodeVoter, NodeVoters, VoterAux,
    };
    let status = "\
PPS_CURR: BATT_TEMP_VOTER:\t\t\ten=1 v=2600
PPS_CURR: ADAPTER_IMAX_VOTER:\t\t\ten=1 v=5000
PPS_CURR: USER_VOTER:\t\t\ten=1 v=5000
PPS_CURR: BTB_TEMP_OVER_VOTER:\t\t\ten=0 v=1000
PPS_CURR: effective=BATT_TEMP_VOTER type=MIN v=2600
";
    let got = parse_node_voters("PPS_CURR", status, &VoterAux::default());
    let want = NodeVoters {
        node: "PPS_CURR".to_string(),
        vote_type: "Min",
        effective_val: "2600".to_string(),
        effective_client: "BATT_TEMP_VOTER".to_string(),
        force_active: false,
        force_val: "0".to_string(),
        voters: vec![
            NodeVoter {
                client: "BATT_TEMP_VOTER".to_string(),
                enabled: true,
                val: 2600,
            },
            NodeVoter {
                client: "ADAPTER_IMAX_VOTER".to_string(),
                enabled: true,
                val: 5000,
            },
            NodeVoter {
                client: "USER_VOTER".to_string(),
                enabled: true,
                val: 5000,
            },
            NodeVoter {
                client: "BTB_TEMP_OVER_VOTER".to_string(),
                enabled: false,
                val: 1000,
            },
        ],
        active_voter_count: 3,
        effective_tied: false,
    };
    assert_eq!(got, want);
    let kv = format_node_voters_kv(&got);
    assert!(kv.contains("RESULT=ok\n"));
    assert!(kv.contains("CODE=ok\n"));
    assert!(kv.contains("NODE=PPS_CURR\n"));
    assert!(kv.contains("VOTE_TYPE=Min\n"));
    assert!(kv.contains("EFFECTIVE_VAL=2600\n"));
    assert!(kv.contains("EFFECTIVE_CLIENT=BATT_TEMP_VOTER\n"));
    assert!(kv.contains("FORCE_ACTIVE=0\n"));
    assert!(kv.contains("VOTER_COUNT=4\n"));
    assert!(kv.contains("VOTER_1_CLIENT=BATT_TEMP_VOTER\n"));
    assert!(kv.contains("VOTER_1_VAL=2600\n"));
    assert!(kv.contains("VOTER_1_EN=1\n"));
    assert!(kv.contains("VOTER_4_EN=0\n"));
}

#[test]
fn test_430_4c_node_voters_max_bool_unknown() {
    use crate::webui::{parse_node_voters, VoterAux};
    let max_status = "COOL_DOWN: COOL_DOWN_VOTER:\t\t\ten=1 v=100\nCOOL_DOWN: effective=COOL_DOWN_VOTER type=MAX v=100\n";
    let v = parse_node_voters("COOL_DOWN", max_status, &VoterAux::default());
    assert_eq!(v.vote_type, "Max");
    assert_eq!(v.effective_val, "100");
    assert_eq!(v.effective_client, "COOL_DOWN_VOTER");

    let bool_status = "CHG_DISABLE: DEBUG_FORCE_CLIENT:\t\t\ten=1 v=1\nCHG_DISABLE: effective=DEBUG_FORCE_CLIENT type=BOOL v=1\n";
    let v = parse_node_voters("CHG_DISABLE", bool_status, &VoterAux::default());
    assert_eq!(v.vote_type, "Bool");
    assert!(v.force_active);

    let unknown_status = "FV_MAX: USER_VOTER:\t\t\ten=1 v=4500\nFV_MAX: effective=4500\n";
    let v = parse_node_voters("FV_MAX", unknown_status, &VoterAux::default());
    assert_eq!(v.vote_type, "Unknown");
    assert_eq!(v.effective_val, "4500");
    assert_eq!(v.effective_client, "");
}

#[test]
fn test_430_4c_force_override() {
    use crate::webui::{parse_node_voters, VoterAux};
    let status = "UFCS_CURR: DEBUG_FORCE_CLIENT:\t\t\ten=1 v=9100\nUFCS_CURR: ADAPTER_IMAX_VOTER:\t\t\ten=1 v=9100\nUFCS_CURR: effective=DEBUG_FORCE_CLIENT type=MIN v=9100\n";
    let aux = VoterAux {
        force_active: "1".to_string(),
        force_val: "5000".to_string(),
        ..VoterAux::default()
    };
    let v = parse_node_voters("UFCS_CURR", status, &aux);
    assert!(v.force_active);
    assert_eq!(v.force_val, "5000");
    assert_eq!(v.effective_client, "DEBUG_FORCE_CLIENT");
    assert_eq!(v.effective_val, "9100");

    let status2 = "UFCS_CURR: ADAPTER_IMAX_VOTER:\t\t\ten=1 v=9100\nUFCS_CURR: effective=9100\n";
    let aux2 = VoterAux {
        force_active: "1".to_string(),
        force_val: "0".to_string(),
        ..VoterAux::default()
    };
    let v2 = parse_node_voters("UFCS_CURR", status2, &aux2);
    assert!(v2.force_active);
    assert_eq!(v2.effective_client, "DEBUG_FORCE_CLIENT");
    assert_eq!(v2.force_val, "0");
}

#[test]
fn test_430_4c_aux_files_fill() {
    use crate::webui::{parse_node_voters, VoterAux};
    let status = "PPS_CURR: BATT_TEMP_VOTER:\t\t\ten=1 v=3200\n";
    let aux = VoterAux {
        effective_result: "3200".to_string(),
        effective_client: "BATT_TEMP_VOTER".to_string(),
        ..VoterAux::default()
    };
    let v = parse_node_voters("PPS_CURR", status, &aux);
    assert_eq!(v.effective_val, "3200");
    assert_eq!(v.effective_client, "BATT_TEMP_VOTER");
    assert_eq!(v.vote_type, "Unknown");
    // 汇总行 effective=0 时数值以汇总为准，客户端仍可由辅助文件补齐
    let v2 = parse_node_voters("PPS_CURR", "PPS_CURR: effective=0\n", &aux);
    assert_eq!(v2.effective_val, "0");
    assert_eq!(v2.effective_client, "BATT_TEMP_VOTER");
}

#[test]
fn test_430_4c_node_not_found() {
    let (base, env) = make_temp_env("4c_not_found");
    let (rc, out) = crate::webui::cmd_node_voters(&env, "USB_ICL");
    assert_eq!(rc, 1);
    assert!(out.contains("RESULT=err\n"));
    assert!(out.contains("CODE=node_not_found\n"));
    assert!(out.contains("DETAIL=USB_ICL\n"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_430_4c_voter_cap_64() {
    use crate::webui::{format_node_voters_kv, parse_node_voters, VoterAux};
    let mut s = String::new();
    for i in 0..80 {
        s.push_str(&format!("PPS_CURR: VOTER_{}:\t\t\ten=1 v={}\n", i, 1000 + i));
    }
    s.push_str("PPS_CURR: effective=VOTER_0 type=MIN v=1000\n");
    let v = parse_node_voters("PPS_CURR", &s, &VoterAux::default());
    assert_eq!(v.voters.len(), 64);
    let kv = format_node_voters_kv(&v);
    assert!(kv.contains("VOTER_COUNT=64\n"));
    assert!(kv.contains("VOTER_64_CLIENT="));
    assert!(!kv.contains("VOTER_65_"));
}

#[test]
fn test_430_4c_dispatch_and_not_polluted() {
    let (base, env) = make_temp_env("4c_dispatch");
    let dir = env.vot_dir.join("PPS_CURR");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("status"),
        "PPS_CURR: A_VOTER:\t\t\ten=1 v=3000\nPPS_CURR: effective=A_VOTER type=MIN v=3000\n",
    )
    .unwrap();
    let (rc, out) = dispatch_webui(
        &env,
        &["node_voters".to_string(), "PPS_CURR".to_string()],
    );
    assert_eq!(rc, 0);
    assert!(out.contains("RESULT=ok\n"));
    assert!(out.contains("NODE=PPS_CURR\n"));
    assert!(out.contains("VOTER_COUNT=1\n"));
    let (_rc, st) = dispatch_webui(&env, &["status".to_string()]);
    assert!(!st.contains("VOTER_"));
    let _ = fs::remove_dir_all(&base);
}

// ============================================================================
// V3.3.0 阶段 4B：普通有线 / 固定档 PD(6) 9V 充电提速（WIRED_ICL + WIRED_FCC）
// ============================================================================

fn pd_boost_test_env(name: &str) -> (PathBuf, SysEnv) {
    let (base, env) = make_temp_env(name);
    for node in ["WIRED_ICL", "WIRED_FCC", "VOOC_CURR"] {
        let d = env.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
        // V3.3.0 4G（N14）：夹具必须提供合法原厂选票行，否则 verified=false 触发 Fail-Closed。
        fs::write(
            d.join("status"),
            format!(
                "{n}: DEFAULT_VOTER:\t\t\ten=1 v=2000\n{n}: effective=DEFAULT_VOTER type=MIN v=2000\n",
                n = node
            ),
        )
        .unwrap();
    }
    (base, env)
}

/// 追加配置行（保留既有模板内容；后写行覆盖先写行）。
fn pd_boost_conf(env: &SysEnv, extra: &str) {
    let mut txt = fs::read_to_string(&env.conf_path).unwrap_or_default();
    txt.push('\n');
    txt.push_str(extra);
    fs::write(&env.conf_path, txt).unwrap();
}

fn pd_force(env: &SysEnv, node: &str) -> (String, String) {
    let rd = |f: &str| {
        fs::read_to_string(env.vot_dir.join(node).join(f))
            .unwrap_or_default()
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string()
    };
    (rd("force_active"), rd("force_val"))
}

fn pd_obs(now_ms: u64, charge_type: i64, vbus_mv: i64, temp: i64, soc: i64) -> TickObs {
    TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        screen_on: false,
        batt: Some(BatteryLog {
            charge_type,
            wired_online: 1,
            wired_vbus_mv: vbus_mv,
            ui_soc: soc,
            vbat_mv: 4200,
            ibat_ma: 1500,
            batt_temp: temp,
            ..Default::default()
        }),
        wired_boost_oem_gate: crate::control::thresholds::verified_bench_gate(),
        ..TickObs::default()
    }
}

#[test]
fn test_4b_pd_boost_config_defaults_validation_and_template() {
    let cfg = Config::default();
    assert_eq!(cfg.pd_wired_boost_enable, 0);
    assert_eq!(cfg.pd_wired_icl_ma, 2200);
    assert_eq!(cfg.pd_wired_fcc_ma, 2200);

    // set_var 范围边界
    let mut c = cfg.clone();
    assert_eq!(
        c.set_var("PD_WIRED_BOOST_ENABLE", "2").unwrap_err().detail,
        "PD_WIRED_BOOST_ENABLE"
    );
    assert_eq!(
        c.set_var("PD_WIRED_ICL_MA", "999").unwrap_err().detail,
        "PD_WIRED_ICL_MA"
    );
    assert_eq!(
        c.set_var("PD_WIRED_ICL_MA", "3001").unwrap_err().detail,
        "PD_WIRED_ICL_MA"
    );
    assert_eq!(
        c.set_var("PD_WIRED_FCC_MA", "999").unwrap_err().detail,
        "PD_WIRED_FCC_MA"
    );
    assert_eq!(
        c.set_var("PD_WIRED_FCC_MA", "4501").unwrap_err().detail,
        "PD_WIRED_FCC_MA"
    );
    c.set_var("PD_WIRED_BOOST_ENABLE", "1").unwrap();
    c.set_var("PD_WIRED_ICL_MA", "3000").unwrap();
    c.set_var("PD_WIRED_FCC_MA", "4500").unwrap();
    assert!(c.validate().is_ok());

    // validate_for 越界
    let mut bad = cfg.clone();
    bad.pd_wired_icl_ma = 999;
    assert_eq!(bad.validate().unwrap_err().detail, "PD_WIRED_ICL_MA");
    bad = cfg.clone();
    bad.pd_wired_fcc_ma = 4501;
    assert_eq!(bad.validate().unwrap_err().detail, "PD_WIRED_FCC_MA");
    bad = cfg.clone();
    bad.pd_wired_boost_enable = 2;
    assert_eq!(
        bad.validate().unwrap_err().detail,
        "PD_WIRED_BOOST_ENABLE"
    );

    // sanitize_for 越界回落默认
    let mut dirty = cfg.clone();
    dirty.pd_wired_boost_enable = 9;
    dirty.pd_wired_icl_ma = 5000;
    dirty.pd_wired_fcc_ma = 10;
    dirty.sanitize();
    assert_eq!(dirty.pd_wired_boost_enable, 0);
    assert_eq!(dirty.pd_wired_icl_ma, 2200);
    assert_eq!(dirty.pd_wired_fcc_ma, 2200);

    // 解析
    let parsed = Config::parse_str_for(
        "PD_WIRED_BOOST_ENABLE=1\nPD_WIRED_ICL_MA=2500\nPD_WIRED_FCC_MA=3000\n",
        &DevicePolicy::op13_baseline(),
    );
    assert_eq!(parsed.pd_wired_boost_enable, 1);
    assert_eq!(parsed.pd_wired_icl_ma, 2500);
    assert_eq!(parsed.pd_wired_fcc_ma, 3000);

    // 默认模板
    let tpl = render_default_conf_for_policy(&DevicePolicy::op13_baseline());
    assert!(tpl.contains("PD_WIRED_BOOST_ENABLE=0\n"));
    assert!(tpl.contains("PD_WIRED_ICL_MA=2200\n"));
    assert!(tpl.contains("PD_WIRED_FCC_MA=2200\n"));
    assert!(tpl.contains("固定档 PD (9V) 充电提速"));
    let tmpl_cfg = Config::parse_str_for(&tpl, &DevicePolicy::op13_baseline());
    assert_eq!(tmpl_cfg, Config::default_for(&DevicePolicy::op13_baseline()));

    // set_conf 白名单 / 校验 / 落盘，reset_conf 还原默认
    let (base, env) = pd_boost_test_env("4b_cfg");
    let (rc, out) = dispatch_webui(
        &env,
        &[
            "set_conf".to_string(),
            "PD_WIRED_BOOST_ENABLE=1".to_string(),
            "PD_WIRED_ICL_MA=2600".to_string(),
            "PD_WIRED_FCC_MA=3300".to_string(),
        ],
    );
    assert_eq!(rc, 0, "{}", out);
    let (c2, _) = load_config_and_policy(&env);
    assert_eq!(c2.pd_wired_boost_enable, 1);
    assert_eq!(c2.pd_wired_icl_ma, 2600);
    assert_eq!(c2.pd_wired_fcc_ma, 3300);
    let (rc_bad, _) = dispatch_webui(&env, &["set_conf".to_string(), "PD_WIRED_ICL_MA=999".to_string()]);
    assert_ne!(rc_bad, 0);
    let (c3, _) = load_config_and_policy(&env);
    assert_eq!(c3.pd_wired_icl_ma, 2600, "非法值不得落盘");
    let (rc_r, _) = dispatch_webui(&env, &["reset_conf".to_string()]);
    assert_eq!(rc_r, 0);
    let (c4, _) = load_config_and_policy(&env);
    assert_eq!(c4.pd_wired_boost_enable, 0);
    assert_eq!(c4.pd_wired_icl_ma, 2200);
    assert_eq!(c4.pd_wired_fcc_ma, 2200);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4b_pd_boost_default_off_never_engages() {
    let (base, env) = pd_boost_test_env("4b_off");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();

    let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
    assert!(!ctl.engine.is_pd_boost());
    assert_eq!(ctl.engine.phase_name(), "idle");
    let snap = ctl.engine.state_snapshot();
    assert_eq!(snap.pd_boost_state, "off");
    assert!(!snap.pd_boost_active);
    assert_eq!(snap.pd_eff_icl_ma, 0);
    assert_eq!(snap.pd_eff_fcc_ma, 0);
    ctl.apply_tick_output(out);

    for node in ["WIRED_ICL", "WIRED_FCC"] {
        assert_eq!(pd_force(&env, node), ("0".to_string(), "0".to_string()));
    }
    let st = fs::read_to_string(env.state_file()).unwrap();
    assert!(st.contains("PD_WIRED_BOOST_ACTIVE=0\n"), "{}", st);
    assert!(st.contains("PD_WIRED_BOOST_STATE=off\n"), "{}", st);
    assert!(st.contains("PD_WIRED_EFF_ICL_MA=0\n"), "{}", st);
    assert!(st.contains("PD_WIRED_EFF_FCC_MA=0\n"), "{}", st);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4b_pd_boost_never_touches_5v_and_fast_protos() {
    let (base, env) = pd_boost_test_env("4b_protos");
    pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();

    // SDP(1) / CDP(2) / DCP(4) 5V 口绝不误触
    for ct in [1_i64, 2, 4] {
        let out = ctl.engine.step_tick(&pd_obs(1000, ct, 5000, 350, 50));
        assert!(!ctl.engine.is_pd_boost(), "charge_type={} must never enter pd_boost", ct);
        assert_eq!(ctl.engine.state_snapshot().pd_boost_state, "standby");
        ctl.apply_tick_output(out);
        for node in ["WIRED_ICL", "WIRED_FCC"] {
            assert_eq!(pd_force(&env, node), ("0".to_string(), "0".to_string()));
        }
    }
    // PPS(8) / SVOOC(14) / UFCS(15) 绝不进入 pd_boost，也不碰两个 WIRED 节点
    for ct in [8_i64, 14, 15] {
        let out = ctl.engine.step_tick(&pd_obs(2000, ct, 9000, 350, 50));
        assert!(!ctl.engine.is_pd_boost(), "charge_type={} must never enter pd_boost", ct);
        ctl.apply_tick_output(out);
        for node in ["WIRED_ICL", "WIRED_FCC"] {
            assert_eq!(pd_force(&env, node), ("0".to_string(), "0".to_string()));
        }
    }
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4b_pd_boost_low_vbus_gate_and_boundaries() {
    let (base, env) = pd_boost_test_env("4b_lowvbus");
    pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();

    // PD(6) + 5V：拦截为 low_vbus，不写任何节点
    let out = ctl.engine.step_tick(&pd_obs(1000, 6, 5000, 350, 50));
    assert!(!ctl.engine.is_pd_boost());
    let snap = ctl.engine.state_snapshot();
    assert_eq!(snap.pd_boost_state, "low_vbus");
    assert_eq!(snap.limit_code, "pd_boost_low_vbus");
    ctl.apply_tick_output(out);
    for node in ["WIRED_ICL", "WIRED_FCC"] {
        assert_eq!(pd_force(&env, node), ("0".to_string(), "0".to_string()));
    }

    // 7999mV 仍未达进入门槛
    let out = ctl.engine.step_tick(&pd_obs(2000, 6, 7999, 350, 50));
    assert!(!ctl.engine.is_pd_boost());
    ctl.apply_tick_output(out);

    // 8000mV 恰好进入
    let out = ctl.engine.step_tick(&pd_obs(3000, 6, 8000, 350, 50));
    assert!(ctl.engine.is_pd_boost());
    assert_eq!(ctl.engine.phase_name(), "pd_boost");
    assert_eq!(ctl.engine.state_snapshot().pd_boost_state, "active");
    ctl.apply_tick_output(out);
    assert_eq!(pd_force(&env, "WIRED_ICL"), ("1".to_string(), "2200".to_string()));
    assert_eq!(pd_force(&env, "WIRED_FCC"), ("1".to_string(), "2200".to_string()));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4b_pd_boost_active_writes_only_wired_nodes() {
    let (base, env) = pd_boost_test_env("4b_active");
    pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
    // 预置“被污染”的其它控制节点与内核钩子参数，验证 pd_boost 当拍全部归零
    for (name, val) in [
        ("full_hook", "1"),
        ("ladder_hook", "1"),
        ("warm_hook", "1"),
        ("pdo_hook", "1"),
        ("svooc_full_hook", "1"),
        ("svooc_warm_hook", "1"),
        ("svooc_init_cap_ma", "6400"),
        ("pps_unlock_55w", "1"),
        ("pps_ibat_target_ma", "6400"),
    ] {
        fs::write(env.cvchg_param_dir.join(name), format!("{}\n", val)).unwrap();
    }
    for node in ["FV_MAX", "COOL_DOWN", "GAUGE_UPDATE", "UFCS_CURR", "PPS_CURR"] {
        fs::write(env.vot_dir.join(node).join("force_active"), "1\n").unwrap();
        fs::write(env.vot_dir.join(node).join("force_val"), "5000\n").unwrap();
    }
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();

    let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
    assert!(ctl.engine.is_pd_boost());
    assert_eq!(
        out.hw.control,
        ControlOut::PdBoost {
            icl_ma: 2200,
            fcc_ma: 2200
        }
    );
    assert!(
        !out.hw.hooks.any_kernel_hook(),
        "pd_boost must keep every kernel hook off: {:?}",
        out.hw.hooks
    );
    assert_eq!(out.hw.hooks.svooc_init_cap_ma, 0);
    let snap = ctl.engine.state_snapshot();
    assert_eq!(snap.phase, "pd_boost");
    assert_eq!(snap.pd_boost_state, "active");
    assert!(snap.pd_boost_active);
    assert_eq!(snap.pd_eff_icl_ma, 2200);
    assert_eq!(snap.pd_eff_fcc_ma, 2200);
    assert!(snap.limit_code.starts_with("pd_boost"), "code={}", snap.limit_code);

    ctl.apply_tick_output(out);
    assert_eq!(pd_force(&env, "WIRED_ICL"), ("1".to_string(), "2200".to_string()));
    assert_eq!(pd_force(&env, "WIRED_FCC"), ("1".to_string(), "2200".to_string()));
    for node in [
        "FV_MAX",
        "COOL_DOWN",
        "GAUGE_UPDATE",
        "UFCS_CURR",
        "PPS_CURR",
        "VOOC_CURR",
    ] {
        assert_eq!(
            pd_force(&env, node),
            ("0".to_string(), "0".to_string()),
            "pd_boost must never force {}",
            node
        );
    }
    for (name, val) in [
        ("full_hook", "0"),
        ("ladder_hook", "0"),
        ("warm_hook", "0"),
        ("pdo_hook", "0"),
        ("svooc_full_hook", "0"),
        ("svooc_warm_hook", "0"),
        ("svooc_init_cap_ma", "0"),
        ("pps_unlock_55w", "0"),
        ("pps_ibat_target_ma", "0"),
    ] {
        let got = fs::read_to_string(env.cvchg_param_dir.join(name))
            .unwrap_or_default()
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        assert_eq!(got, val, "kernel param {} must be cleared during pd_boost", name);
    }
    let st = fs::read_to_string(env.state_file()).unwrap();
    assert!(st.contains("PD_WIRED_BOOST_ACTIVE=1\n"), "{}", st);
    assert!(st.contains("PD_WIRED_BOOST_STATE=active\n"), "{}", st);
    assert!(st.contains("PD_WIRED_EFF_ICL_MA=2200\n"), "{}", st);
    assert!(st.contains("PD_WIRED_EFF_FCC_MA=2200\n"), "{}", st);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4b_pd_boost_schmitt_hysteresis_7500() {
    let (base, env) = pd_boost_test_env("4b_schmitt");
    pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();

    let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
    assert!(ctl.engine.is_pd_boost());
    ctl.apply_tick_output(out);

    // 7500..8000 回差带内保持
    let out = ctl.engine.step_tick(&pd_obs(2000, 6, 7800, 350, 50));
    assert!(ctl.engine.is_pd_boost(), "hysteresis band must keep pd_boost");
    ctl.apply_tick_output(out);
    assert_eq!(pd_force(&env, "WIRED_ICL").0, "1");

    // 掉回 < 7500：释放
    let out = ctl.engine.step_tick(&pd_obs(3000, 6, 7400, 350, 50));
    assert!(!ctl.engine.is_pd_boost());
    assert_eq!(ctl.engine.state_snapshot().pd_boost_state, "low_vbus");
    ctl.apply_tick_output(out);
    assert_eq!(pd_force(&env, "WIRED_ICL"), ("0".to_string(), "0".to_string()));
    assert_eq!(pd_force(&env, "WIRED_FCC"), ("0".to_string(), "0".to_string()));

    // 释放后 7800 不足以重新进入
    let out = ctl.engine.step_tick(&pd_obs(4000, 6, 7800, 350, 50));
    assert!(!ctl.engine.is_pd_boost());
    ctl.apply_tick_output(out);

    // 8000 重新进入
    let out = ctl.engine.step_tick(&pd_obs(5000, 6, 8000, 350, 50));
    assert!(ctl.engine.is_pd_boost());
    ctl.apply_tick_output(out);
    assert_eq!(pd_force(&env, "WIRED_ICL").0, "1");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4b_pd_boost_high_and_low_temp_release() {
    let (base, env) = pd_boost_test_env("4b_temp");
    pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();

    let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
    assert!(ctl.engine.is_pd_boost());
    ctl.apply_tick_output(out);
    assert_eq!(pd_force(&env, "WIRED_ICL").0, "1");

    // 超温退回：释放两个节点
    let out = ctl.engine.step_tick(&pd_obs(2000, 6, 9000, 495, 50));
    assert!(ctl.engine.is_high_temp_hold());
    assert!(!ctl.engine.is_pd_boost());
    assert_eq!(ctl.engine.state_snapshot().pd_boost_state, "high_temp");
    ctl.apply_tick_output(out);
    assert_eq!(pd_force(&env, "WIRED_ICL"), ("0".to_string(), "0".to_string()));
    assert_eq!(pd_force(&env, "WIRED_FCC"), ("0".to_string(), "0".to_string()));

    // 降温到 ENGAGE_RESUME_TEMP 自动恢复
    let out = ctl.engine.step_tick(&pd_obs(3000, 6, 9000, 475, 50));
    assert!(ctl.engine.is_pd_boost(), "cooled down must resume pd_boost");
    ctl.apply_tick_output(out);
    assert_eq!(pd_force(&env, "WIRED_ICL").0, "1");

    // 低温（< 15.0°C）：释放，契约无 low_temp 枚举 → standby
    let out = ctl.engine.step_tick(&pd_obs(4000, 6, 9000, 149, 50));
    assert!(!ctl.engine.is_pd_boost());
    assert_eq!(ctl.engine.phase_name(), "low_temp");
    assert_eq!(ctl.engine.state_snapshot().pd_boost_state, "standby");
    ctl.apply_tick_output(out);
    assert_eq!(pd_force(&env, "WIRED_ICL"), ("0".to_string(), "0".to_string()));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4b_pd_boost_charge_limit_plc_and_app_bypass_release() {
    // 1) 自定义停充（suspend_mmi）
    {
        let (base, env) = pd_boost_test_env("4b_climit");
        pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\nCHARGE_LIMIT_ENABLE=1\nCHARGE_LIMIT_SOC=85\n");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
        assert!(ctl.engine.is_pd_boost());
        ctl.apply_tick_output(out);
        let out = ctl.engine.step_tick(&pd_obs(2000, 6, 9000, 350, 90));
        assert_eq!(ctl.engine.phase_name(), "charge_limit");
        assert!(!ctl.engine.is_pd_boost());
        assert_eq!(ctl.engine.state_snapshot().pd_boost_state, "bypass");
        ctl.apply_tick_output(out);
        assert_eq!(pd_force(&env, "WIRED_ICL"), ("0".to_string(), "0".to_string()));
        assert_eq!(pd_force(&env, "WIRED_FCC"), ("0".to_string(), "0".to_string()));
        let _ = fs::remove_dir_all(&base);
    }
    // 2) PLC 旁路
    {
        let (base, env) = pd_boost_test_env("4b_plc");
        pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
        assert!(ctl.engine.is_pd_boost());
        ctl.apply_tick_output(out);
        let mut obs = pd_obs(2000, 6, 9000, 350, 50);
        obs.plc_on = true;
        obs.plc_status = "4".to_string();
        let out = ctl.engine.step_tick(&obs);
        assert_eq!(ctl.engine.phase_name(), "bypass");
        assert!(!ctl.engine.is_pd_boost());
        assert_eq!(ctl.engine.state_snapshot().pd_boost_state, "bypass");
        ctl.apply_tick_output(out);
        assert_eq!(pd_force(&env, "WIRED_ICL"), ("0".to_string(), "0".to_string()));
        let _ = fs::remove_dir_all(&base);
    }
    // 3) 前台应用联动旁路
    {
        use crate::app_charge::AppChargeProfile;
        let (base, env) = pd_boost_test_env("4b_appbypass");
        pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\nAPP_CHARGE_ENABLE=1\n");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
        assert!(ctl.engine.is_pd_boost());
        ctl.apply_tick_output(out);
        let mut obs = pd_obs(2000, 6, 9000, 350, 50);
        obs.screen_on = true;
        obs.app_charge_fg_pkg = Some("com.example.game".to_string());
        obs.app_charge_rule = Some(AppChargeProfile::Bypass);
        let out = ctl.engine.step_tick(&obs);
        assert_eq!(ctl.engine.phase_name(), "app_bypass");
        assert!(!ctl.engine.is_pd_boost());
        assert_eq!(ctl.engine.state_snapshot().pd_boost_state, "bypass");
        ctl.apply_tick_output(out);
        assert_eq!(pd_force(&env, "WIRED_ICL"), ("0".to_string(), "0".to_string()));
        assert_eq!(pd_force(&env, "WIRED_FCC"), ("0".to_string(), "0".to_string()));
        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn test_4b_pd_boost_hot_reload_off_and_param_change() {
    // 1) 开关 1 -> 0：下一拍即时释放
    {
        let (base, env) = pd_boost_test_env("4b_hotoff");
        pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
        assert!(ctl.engine.is_pd_boost());
        ctl.apply_tick_output(out);
        assert_eq!(pd_force(&env, "WIRED_ICL").0, "1");

        pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=0\n# hot-reload off\n");
        ctl.reload_conf_if_changed();
        assert!(!ctl.engine.is_pd_boost(), "hot-reload off must drop PdBoost immediately");
        let out = ctl.engine.step_tick(&pd_obs(2000, 6, 9000, 350, 50));
        ctl.apply_tick_output(out);
        assert_eq!(pd_force(&env, "WIRED_ICL"), ("0".to_string(), "0".to_string()));
        assert_eq!(pd_force(&env, "WIRED_FCC"), ("0".to_string(), "0".to_string()));
        let st = fs::read_to_string(env.state_file()).unwrap();
        assert!(st.contains("PD_WIRED_BOOST_STATE=off\n"), "{}", st);
        assert!(st.contains("PD_WIRED_BOOST_ACTIVE=0\n"), "{}", st);
        let _ = fs::remove_dir_all(&base);
    }
    // 2) 激活中调整 FCC：下一拍写入新值且保持相位
    {
        let (base, env) = pd_boost_test_env("4b_hotparam");
        pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
        ctl.apply_tick_output(out);
        assert_eq!(pd_force(&env, "WIRED_FCC"), ("1".to_string(), "2200".to_string()));

        pd_boost_conf(&env, "PD_WIRED_ICL_MA=2600\n");
        ctl.reload_conf_if_changed();
        let out = ctl.engine.step_tick(&pd_obs(2000, 6, 9000, 350, 50));
        assert!(ctl.engine.is_pd_boost());
        ctl.apply_tick_output(out);
        assert_eq!(pd_force(&env, "WIRED_ICL"), ("1".to_string(), "2600".to_string()));
        assert_eq!(pd_force(&env, "WIRED_FCC"), ("1".to_string(), "2200".to_string()));
        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn test_4b_pd_boost_unified_arbitration_caps() {
    // 1) 温控严重降流：FCC 低于配置值，且不低于 min(DERATE_FLOOR_MA, cfg)，ICL 按功率等效下调
    {
        let (base, env) = pd_boost_test_env("4b_thermal");
        pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\nTHERMAL_TARGET=300\n");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 420, 50));
        ctl.apply_tick_output(out);
        let out = ctl.engine.step_tick(&pd_obs(6000, 6, 9000, 420, 50));
        ctl.apply_tick_output(out);
        let snap = ctl.engine.state_snapshot();
        assert!(snap.pd_boost_active);
        assert!(snap.pd_eff_fcc_ma < 2200, "thermal must derate fcc, got {}", snap.pd_eff_fcc_ma);
        assert!(snap.pd_eff_fcc_ma >= 910, "fcc must not fall below DERATE_FLOOR_MA");
        assert!(snap.pd_eff_icl_ma < 2200, "icl must follow derated fcc by power equivalence");
        assert!(snap.pd_eff_icl_ma >= 1000);
        assert_eq!(snap.limit_code, "pd_boost_cap");
        let _ = fs::remove_dir_all(&base);
    }
    // 2) 亮屏软上限
    {
        let (base, env) = pd_boost_test_env("4b_bright");
        pd_boost_conf(
            &env,
            "PD_WIRED_BOOST_ENABLE=1\nBRIGHT_SCREEN_CAP_ENABLE=1\nBRIGHT_SCREEN_CAP_MAX=1500\n",
        );
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let mut obs = pd_obs(1000, 6, 9000, 350, 50);
        obs.screen_on = true;
        let out = ctl.engine.step_tick(&obs);
        assert!(ctl.engine.is_pd_boost());
        assert!(
            ctl.engine.state_snapshot().pd_eff_fcc_ma <= 1500,
            "bright cap must bound fcc"
        );
        ctl.apply_tick_output(out);
        let _ = fs::remove_dir_all(&base);
    }
    // 3) 夜间慢充封顶
    {
        let (base, env) = pd_boost_test_env("4b_night");
        pd_boost_conf(
            &env,
            "PD_WIRED_BOOST_ENABLE=1\nNIGHT_MODE_ENABLE=1\nNIGHT_START_HM=23:00\nNIGHT_END_HM=07:00\nNIGHT_CAP_MAX=1200\n",
        );
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let mut obs = pd_obs(1000, 6, 9000, 350, 50);
        obs.local_hhmm = Some(2300);
        let out = ctl.engine.step_tick(&obs);
        assert!(ctl.engine.is_pd_boost());
        assert!(
            ctl.engine.state_snapshot().pd_eff_fcc_ma <= 1200,
            "night cap must bound fcc"
        );
        ctl.apply_tick_output(out);
        let _ = fs::remove_dir_all(&base);
    }
    // 4) 前台应用联动 cap 档
    {
        use crate::app_charge::AppChargeProfile;
        let (base, env) = pd_boost_test_env("4b_appcap");
        pd_boost_conf(
            &env,
            "PD_WIRED_BOOST_ENABLE=1\nAPP_CHARGE_ENABLE=1\nAPP_CHARGE_CAP_MA=1100\n",
        );
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let mut obs = pd_obs(1000, 6, 9000, 350, 50);
        obs.screen_on = true;
        obs.app_charge_fg_pkg = Some("com.example.game".to_string());
        obs.app_charge_rule = Some(AppChargeProfile::Cap);
        let out = ctl.engine.step_tick(&obs);
        assert!(ctl.engine.is_pd_boost());
        assert!(
            ctl.engine.state_snapshot().pd_eff_fcc_ma <= 1100,
            "app cap must bound fcc"
        );
        ctl.apply_tick_output(out);
        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn test_4b_pd_boost_node_unavail_fail_closed() {
    // 1) 节点缺失：不进入相位、不写节点、状态 node_unavail
    {
        let (base, env) = pd_boost_test_env("4b_nodeunavail");
        pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
        fs::remove_dir_all(env.vot_dir.join("WIRED_ICL")).unwrap();
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
        assert!(!ctl.engine.is_pd_boost());
        assert_eq!(ctl.engine.state_snapshot().pd_boost_state, "node_unavail");
        ctl.apply_tick_output(out);
        assert_eq!(pd_force(&env, "WIRED_FCC"), ("0".to_string(), "0".to_string()));
        let _ = fs::remove_dir_all(&base);
    }
    // 2) 写失败（force_val 被移除）：write_fail → 当拍 ACTIVE=0/STATE=node_unavail，下一拍 exit
    {
        let (base, env) = pd_boost_test_env("4b_writefail");
        pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        fs::remove_file(env.vot_dir.join("WIRED_ICL").join("force_val")).unwrap();
        let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
        ctl.apply_tick_output(out);
        let snap = ctl.engine.state_snapshot();
        assert!(!snap.pd_boost_active, "write failure must not report active");
        assert_eq!(snap.pd_boost_state, "node_unavail");
        assert_eq!(snap.pd_eff_icl_ma, 0);
        assert_eq!(snap.pd_eff_fcc_ma, 0);
        let out2 = ctl.engine.step_tick(&pd_obs(2000, 6, 9000, 350, 50));
        assert_eq!(out2.exit_code, Some(1), "write_fail must exit controller fail-closed");
        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn test_4b_pd_boost_unplug_proto_switch_and_direct_active_switch() {
    // 1) 拔线（wired_online=0）
    {
        let (base, env) = pd_boost_test_env("4b_unplug");
        pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
        ctl.apply_tick_output(out);
        assert_eq!(pd_force(&env, "WIRED_ICL").0, "1");
        let mut obs = pd_obs(2000, 6, 9000, 350, 50);
        obs.batt.as_mut().unwrap().wired_online = 0;
        let out = ctl.engine.step_tick(&obs);
        assert!(!ctl.engine.is_pd_boost());
        ctl.apply_tick_output(out);
        assert_eq!(pd_force(&env, "WIRED_ICL"), ("0".to_string(), "0".to_string()));
        assert_eq!(pd_force(&env, "WIRED_FCC"), ("0".to_string(), "0".to_string()));
        let _ = fs::remove_dir_all(&base);
    }
    // 2) 协议切换 PD(6) -> DCP(4)
    {
        let (base, env) = pd_boost_test_env("4b_protoswitch");
        pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
        ctl.apply_tick_output(out);
        let out = ctl.engine.step_tick(&pd_obs(2000, 4, 5000, 350, 50));
        assert!(!ctl.engine.is_pd_boost());
        ctl.apply_tick_output(out);
        assert_eq!(pd_force(&env, "WIRED_ICL"), ("0".to_string(), "0".to_string()));
        assert_eq!(pd_force(&env, "WIRED_FCC"), ("0".to_string(), "0".to_string()));
        let _ = fs::remove_dir_all(&base);
    }
    // 3) PdBoost -> Active(PPS) 单拍直切：同拍释放两个 WIRED 节点
    {
        let (base, env) = pd_boost_test_env("4b_direct_active");
        pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
        ctl.apply_tick_output(out);
        assert_eq!(pd_force(&env, "WIRED_ICL").0, "1");
        assert_eq!(pd_force(&env, "WIRED_FCC").0, "1");

        let out = ctl.engine.step_tick(&pd_obs(2000, 8, 9000, 350, 50));
        assert!(!ctl.engine.is_pd_boost());
        assert!(ctl.engine.is_engaged(), "PPS must take over on the same tick");
        ctl.apply_tick_output(out);
        assert_eq!(
            pd_force(&env, "WIRED_ICL"),
            ("0".to_string(), "0".to_string()),
            "PdBoost -> Active must release WIRED_ICL in the same tick"
        );
        assert_eq!(
            pd_force(&env, "WIRED_FCC"),
            ("0".to_string(), "0".to_string()),
            "PdBoost -> Active must release WIRED_FCC in the same tick"
        );
        assert_eq!(pd_force(&env, "PPS_CURR").0, "1", "PPS control must be active");
        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn test_4b_pd_boost_status_kv_all_states() {
    // 1) 纯函数 8 值枚举全覆盖
    let base_in = PdBoostClassifyInput {
        charge_enable: 1,
        pd_enable: 1,
        nodes_ok: true,
        oem_unverified: false,
        online: true,
        charge_type: 6,
        vbus_mv: 9000,
        failsafe: false,
        high_temp: false,
        bypass: false,
        in_boost: false,
        write_fail: false,
    };
    assert_eq!(classify_pd_boost_state(&base_in), "standby");
    let mut i = base_in;
    i.charge_enable = 0;
    assert_eq!(classify_pd_boost_state(&i), "off");
    let mut i = base_in;
    i.pd_enable = 0;
    assert_eq!(classify_pd_boost_state(&i), "off");
    let mut i = base_in;
    i.failsafe = true;
    assert_eq!(classify_pd_boost_state(&i), "failsafe");
    let mut i = base_in;
    i.nodes_ok = false;
    assert_eq!(classify_pd_boost_state(&i), "node_unavail");
    let mut i = base_in;
    i.write_fail = true;
    assert_eq!(classify_pd_boost_state(&i), "node_unavail");
    let mut i = base_in;
    i.high_temp = true;
    assert_eq!(classify_pd_boost_state(&i), "high_temp");
    let mut i = base_in;
    i.bypass = true;
    assert_eq!(classify_pd_boost_state(&i), "bypass");
    let mut i = base_in;
    i.in_boost = true;
    assert_eq!(classify_pd_boost_state(&i), "active");
    let mut i = base_in;
    i.vbus_mv = 5000;
    assert_eq!(classify_pd_boost_state(&i), "low_vbus");

    // 2) webui status 7 键（停守护态，现场推导）
    let (base, env) = pd_boost_test_env("4b_status");
    let (rc, st) = dispatch_webui(&env, &["status".to_string()]);
    assert_eq!(rc, 0);
    for k in [
        "CFG_PD_WIRED_BOOST_ENABLE=0\n",
        "CFG_PD_WIRED_ICL_MA=2200\n",
        "CFG_PD_WIRED_FCC_MA=2200\n",
        "PD_WIRED_BOOST_ACTIVE=0\n",
        "PD_WIRED_BOOST_STATE=off\n",
        "PD_WIRED_EFF_ICL_MA=0\n",
        "PD_WIRED_EFF_FCC_MA=0\n",
    ] {
        assert!(st.contains(k), "status missing {}:\n{}", k, st);
    }

    // 开启开关：默认电池日志为 UFCS(15) → standby
    pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
    let (_, st) = dispatch_webui(&env, &["status".to_string()]);
    assert!(st.contains("CFG_PD_WIRED_BOOST_ENABLE=1\n"), "{}", st);
    assert!(st.contains("PD_WIRED_BOOST_STATE=standby\n"), "{}", st);
    assert!(st.contains("PD_WIRED_BOOST_ACTIVE=0\n"));

    // PD(6) + 5V → low_vbus
    fs::write(
        &env.content_file,
        ",385,372,4420,4418,-6800,62,64,1,6,0,3400,5000,64,1,4560,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    let (_, st) = dispatch_webui(&env, &["status".to_string()]);
    assert!(st.contains("PD_WIRED_BOOST_STATE=low_vbus\n"), "{}", st);

    // 超温 → high_temp
    fs::write(
        &env.content_file,
        ",495,372,4420,4418,-6800,62,64,1,6,0,3400,9000,64,1,4560,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    let (_, st) = dispatch_webui(&env, &["status".to_string()]);
    assert!(st.contains("PD_WIRED_BOOST_STATE=high_temp\n"), "{}", st);

    // 节点缺失 → node_unavail
    fs::write(
        &env.content_file,
        ",385,372,4420,4418,-6800,62,64,1,6,0,3400,9000,64,1,4560,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    fs::remove_dir_all(env.vot_dir.join("WIRED_FCC")).unwrap();
    let (_, st) = dispatch_webui(&env, &["status".to_string()]);
    assert!(st.contains("PD_WIRED_BOOST_STATE=node_unavail\n"), "{}", st);

    // 恢复节点 + PLC 旁路 → bypass
    let d = env.vot_dir.join("WIRED_FCC");
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("force_active"), "0\n").unwrap();
    fs::write(d.join("force_val"), "0\n").unwrap();
    fs::write(&env.plc_file, "status=4\n").unwrap();
    let (_, st) = dispatch_webui(&env, &["status".to_string()]);
    assert!(st.contains("PD_WIRED_BOOST_STATE=bypass\n"), "{}", st);

    // CHARGE_ENABLE=0 → off（即使开关为 1）
    fs::write(&env.plc_file, "status=2\n").unwrap();
    pd_boost_conf(&env, "CHARGE_ENABLE=0\n");
    let (_, st) = dispatch_webui(&env, &["status".to_string()]);
    assert!(st.contains("PD_WIRED_BOOST_STATE=off\n"), "{}", st);
    assert!(st.contains("PD_WIRED_BOOST_ACTIVE=0\n"));
    assert!(st.contains("PD_WIRED_EFF_ICL_MA=0\n"));
    assert!(st.contains("PD_WIRED_EFF_FCC_MA=0\n"));
    let _ = fs::remove_dir_all(&base);

    // 3) 控制器在线态：`.state` 4 键全量落盘（active / low_vbus / high_temp / bypass）
    {
        let (base, env) = pd_boost_test_env("4b_statekeys");
        pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();

        let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
        ctl.apply_tick_output(out);
        let st = fs::read_to_string(env.state_file()).unwrap();
        assert!(st.contains("PHASE=pd_boost\n"), "{}", st);
        assert!(st.contains("PD_WIRED_BOOST_ACTIVE=1\n"), "{}", st);
        assert!(st.contains("PD_WIRED_BOOST_STATE=active\n"), "{}", st);
        assert!(st.contains("PD_WIRED_EFF_ICL_MA=2200\n"), "{}", st);
        assert!(st.contains("PD_WIRED_EFF_FCC_MA=2200\n"), "{}", st);

        let out = ctl.engine.step_tick(&pd_obs(2000, 6, 5000, 350, 50));
        ctl.apply_tick_output(out);
        let st = fs::read_to_string(env.state_file()).unwrap();
        assert!(st.contains("PD_WIRED_BOOST_ACTIVE=0\n"), "{}", st);
        assert!(st.contains("PD_WIRED_BOOST_STATE=low_vbus\n"), "{}", st);
        assert!(st.contains("PD_WIRED_EFF_ICL_MA=0\n"), "{}", st);
        assert!(st.contains("PD_WIRED_EFF_FCC_MA=0\n"), "{}", st);

        let out = ctl.engine.step_tick(&pd_obs(3000, 6, 9000, 495, 50));
        ctl.apply_tick_output(out);
        let st = fs::read_to_string(env.state_file()).unwrap();
        assert!(st.contains("PD_WIRED_BOOST_STATE=high_temp\n"), "{}", st);

        let mut obs = pd_obs(4000, 6, 9000, 350, 50);
        obs.plc_on = true;
        obs.plc_status = "4".to_string();
        let out = ctl.engine.step_tick(&obs);
        ctl.apply_tick_output(out);
        let st = fs::read_to_string(env.state_file()).unwrap();
        assert!(st.contains("PD_WIRED_BOOST_STATE=bypass\n"), "{}", st);
        let _ = fs::remove_dir_all(&base);
    }
}

// ===================== V3.3.0 阶段 4D-2：epoll 零周期唤醒事件驱动 =====================

#[cfg(target_os = "linux")]
fn ew_temp_dir(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("cvchg_ew_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    base
}

#[cfg(target_os = "linux")]
#[test]
fn test_4d2_epoll_event_abi_layout_and_kernel_roundtrip() {
    use crate::event_wait::EpollEvent;

    // x86_64 内核 uapi 里 struct epoll_event 是 packed（12 字节）；aarch64 是自然对齐（16 字节）。
    #[cfg(target_arch = "x86_64")]
    {
        assert_eq!(core::mem::size_of::<EpollEvent>(), 12);
        assert_eq!(core::mem::align_of::<EpollEvent>(), 1);
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        assert_eq!(core::mem::size_of::<EpollEvent>(), 16);
        assert_eq!(core::mem::align_of::<EpollEvent>(), 8);
    }

    // 真实内核往返：布局错了 epoll_ctl 会直接 EINVAL，或 data 被写错。
    let (events, data) = crate::event_wait::epoll_roundtrip_probe().expect("epoll roundtrip");
    assert_eq!(data, 0x1234);
    assert_ne!(events & 0x001, 0, "EPOLLIN expected, got {:#x}", events);
}

#[cfg(target_os = "linux")]
#[test]
fn test_4d2_parse_inotify_events_bounds() {
    use crate::event_wait::{parse_inotify_events, InotifyHit};

    const IN_CLOSE_WRITE: u32 = 0x008;
    const IN_MOVED_TO: u32 = 0x080;
    const IN_CREATE: u32 = 0x100;
    const IN_Q_OVERFLOW: u32 = 0x4000;

    fn ev(wd: i32, mask: u32, name: &[u8], pad: usize) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&wd.to_ne_bytes());
        v.extend_from_slice(&mask.to_ne_bytes());
        v.extend_from_slice(&0u32.to_ne_bytes());
        v.extend_from_slice(&((name.len() + pad) as u32).to_ne_bytes());
        v.extend_from_slice(name);
        v.extend(std::iter::repeat(0u8).take(pad));
        v
    }

    let conf = b"menghua_ace5pro.conf";
    // 精确命中（write_atomic 的 rename 落点）
    let h = parse_inotify_events(&ev(1, IN_MOVED_TO, conf, 0), conf);
    assert!(h.conf_hit && !h.overflow);
    // NUL 填充名字仍命中
    assert!(parse_inotify_events(&ev(1, IN_CLOSE_WRITE, conf, 3), conf).conf_hit);
    // 备份后缀绝不能命中
    assert!(!parse_inotify_events(&ev(1, IN_CREATE, b"menghua_ace5pro.conf.bak", 0), conf).conf_hit);
    // 无关文件
    assert!(!parse_inotify_events(&ev(1, IN_CREATE, b"module.prop", 0), conf).conf_hit);
    // 队列溢出（wd = -1）只报告 overflow
    let h = parse_inotify_events(&ev(-1, IN_Q_OVERFLOW, b"", 0), conf);
    assert!(h.overflow && !h.conf_hit);
    // 头部不足 16 字节
    assert_eq!(parse_inotify_events(&[0u8; 5], conf), InotifyHit::default());
    // 尾部被截断
    let mut trunc = ev(1, IN_MOVED_TO, conf, 0);
    trunc.truncate(trunc.len() - 2);
    assert!(!parse_inotify_events(&trunc, conf).conf_hit);
    // len = u32::MAX：不得溢出、不得 panic
    let mut bad = ev(1, IN_MOVED_TO, conf, 0);
    bad[12..16].copy_from_slice(&u32::MAX.to_ne_bytes());
    assert_eq!(parse_inotify_events(&bad, conf), InotifyHit::default());
    // 连续两个事件：第二个才是配置
    let mut two = ev(1, IN_CREATE, b"other", 3);
    two.extend_from_slice(&ev(1, IN_MOVED_TO, conf, 0));
    assert!(parse_inotify_events(&two, conf).conf_hit);
}

#[cfg(target_os = "linux")]
#[test]
fn test_4d2_conf_fingerprint_changes_on_same_size_atomic_rewrite() {
    use crate::event_wait::conf_fingerprint;

    let dir = ew_temp_dir("fp");
    let conf = dir.join("menghua_ace5pro.conf");
    fs::write(&conf, "CHARGE_ENABLE=1\n").unwrap();
    let before = conf_fingerprint(&conf).unwrap();
    assert_eq!(conf_fingerprint(&conf).unwrap(), before, "untouched file is stable");

    // 同尺寸、同秒的原子替换：只有 inode 能保证区分（修正 2）。
    crate::sys::write_atomic(&conf, "CHARGE_ENABLE=0\n", 0o644, false).unwrap();
    let after = conf_fingerprint(&conf).unwrap();
    assert_ne!(before.3, after.3, "atomic rename must change the inode");
    assert_ne!(before, after);
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(target_os = "linux")]
#[test]
fn test_4d2_atomic_conf_replace_triggers_config_changed() {
    use crate::event_wait::{conf_fingerprint, EventWaiter, StopPipe, WaitWakeReason};
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    let dir = ew_temp_dir("atomic");
    let conf = dir.join("menghua_ace5pro.conf");
    let online = dir.join("usb_online");
    fs::write(&conf, "CHARGE_ENABLE=1\n").unwrap();
    fs::write(&online, "0\n").unwrap();

    let stop = Arc::new(StopPipe::new().unwrap());
    let waiter = EventWaiter::new(stop.read_fd(), &conf, &online, false).unwrap();
    let fp = conf_fingerprint(&conf);

    // 看门狗：3s 后强制 stop，避免用例挂死（正常路径 80ms 就唤醒）。
    let stop_wd = Arc::clone(&stop);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(3));
        stop_wd.request();
    });
    let conf_w = conf.clone();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(80));
        crate::sys::write_atomic(&conf_w, "CHARGE_ENABLE=0\n", 0o644, false).unwrap();
    });

    let t0 = Instant::now();
    let reason = waiter.wait(&fp, &AtomicBool::new(false));
    let elapsed = t0.elapsed();
    writer.join().unwrap();
    assert_eq!(reason, WaitWakeReason::ConfigChanged);
    assert!(
        elapsed < Duration::from_secs(2),
        "config change wake too slow: {:?}",
        elapsed
    );
    drop(waiter);
    drop(stop);
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(target_os = "linux")]
#[test]
fn test_4d2_unrelated_files_do_not_wake() {
    use crate::event_wait::{conf_fingerprint, EventWaiter, StopPipe, WaitOnce};

    let dir = ew_temp_dir("unrelated");
    let conf = dir.join("menghua_ace5pro.conf");
    let online = dir.join("usb_online");
    fs::write(&conf, "CHARGE_ENABLE=1\n").unwrap();
    fs::write(&online, "0\n").unwrap();
    let stop = StopPipe::new().unwrap();
    let waiter = EventWaiter::new(stop.read_fd(), &conf, &online, false).unwrap();
    let fp = conf_fingerprint(&conf);

    fs::write(dir.join("module.prop"), "id=menghua\n").unwrap();
    fs::write(dir.join("menghua_ace5pro.conf.tmp.1.0"), "CHARGE_ENABLE=0\n").unwrap();
    fs::write(dir.join("menghua_ace5pro.conf.bak"), "CHARGE_ENABLE=0\n").unwrap();
    fs::create_dir_all(dir.join("logs")).unwrap();
    fs::write(dir.join("logs/.wait.pid"), "123\n").unwrap();

    let mut timed_out = false;
    let mut trace = Vec::new();
    let t0 = std::time::Instant::now();
    for i in 0..5 {
        let res = waiter.wait_once(250, &fp);
        trace.push((i, t0.elapsed().as_millis(), res));
        match res {
            WaitOnce::Timeout => {
                timed_out = true;
                break;
            }
            WaitOnce::Ignored => continue,
            other => panic!("unrelated file woke waiter: {:?}, trace={:?}", other, trace),
        }
    }
    assert!(
        timed_out,
        "filtered events must be drained without spinning: trace={:?}",
        trace
    );
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(target_os = "linux")]
#[test]
fn test_4d2_stop_pipe_and_signal_path_wake_stopped() {
    use crate::event_wait::{
        conf_fingerprint, request_stop_from_signal, EventWaiter, StopPipe, WaitWakeReason,
    };
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    let dir = ew_temp_dir("stop");
    let conf = dir.join("menghua_ace5pro.conf");
    let online = dir.join("usb_online");
    fs::write(&conf, "CHARGE_ENABLE=1\n").unwrap();
    fs::write(&online, "0\n").unwrap();
    let fp = conf_fingerprint(&conf);

    // 1) 程序化写入 StopPipe::request（等价于处理器里那 1 字节 write(2)）
    let stop = Arc::new(StopPipe::new().unwrap());
    let waiter = EventWaiter::new(stop.read_fd(), &conf, &online, false).unwrap();
    let stop_t = Arc::clone(&stop);
    let trigger = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(80));
        stop_t.request();
    });
    let t0 = Instant::now();
    let r = waiter.wait(&fp, &AtomicBool::new(false));
    assert_eq!(r, WaitWakeReason::Stopped);
    assert!(t0.elapsed() < Duration::from_secs(2), "stop wake too slow");
    trigger.join().unwrap();

    // 2) arm() 后的全局槽位路径（信号处理器只做 atomic load + write(2)）
    let stop2 = StopPipe::new().unwrap();
    stop2.arm();
    let waiter2 = EventWaiter::new(stop2.read_fd(), &conf, &online, false).unwrap();
    let t1 = Instant::now();
    request_stop_from_signal();
    let r2 = waiter2.wait(&fp, &AtomicBool::new(false));
    assert_eq!(r2, WaitWakeReason::Stopped);
    assert!(t1.elapsed() < Duration::from_secs(2), "signal-path stop too slow");
    stop2.disarm();
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(target_os = "linux")]
#[test]
fn test_4d2_netlink_fd_only_when_enabled() {
    use crate::event_wait::{EventWaiter, StopPipe};

    let dir = ew_temp_dir("netlink");
    let conf = dir.join("menghua_ace5pro.conf");
    let online = dir.join("usb_online");
    fs::write(&conf, "CHARGE_ENABLE=1\n").unwrap();
    fs::write(&online, "0\n").unwrap();
    let stop = StopPipe::new().unwrap();

    let off = EventWaiter::new(stop.read_fd(), &conf, &online, false).unwrap();
    assert!(
        off.netlink_fd().is_none(),
        "watch_netlink=false must not create an AF_NETLINK fd"
    );

    match EventWaiter::new(stop.read_fd(), &conf, &online, true) {
        Ok(on) => assert!(on.netlink_fd().is_some()),
        // 仅「bind 组订阅被沙箱禁止」可接受；其余错误码一律视为失败。
        Err(3) => {}
        Err(code) => panic!("unexpected event waiter init failure rc={}", code),
    }
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(target_os = "linux")]
#[test]
fn test_4d2_waiter_init_failure_returns_err() {
    use crate::event_wait::{EventWaiter, StopPipe};

    let dir = ew_temp_dir("initfail");
    let online = dir.join("usb_online");
    fs::write(&online, "0\n").unwrap();
    let stop = StopPipe::new().unwrap();

    // 配置目录不存在 → inotify_add_watch 失败 → Err(5)（legacy 降级码）
    let conf = dir.join("nope").join("menghua_ace5pro.conf");
    assert_eq!(EventWaiter::new(stop.read_fd(), &conf, &online, false).err(), Some(5));

    // 路径没有文件名（`..` 指向目录本身）→ 无法过滤配置名 → Err(5)
    // 注意：inotify 允许监控普通文件，所以「父路径是文件」不构成失败条件。
    let conf2 = dir.join("..");
    assert_eq!(EventWaiter::new(stop.read_fd(), &conf2, &online, false).err(), Some(5));
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(target_os = "linux")]
#[test]
fn test_4d2_wait_subcommand_already_online_returns_zero() {
    let dir = ew_temp_dir("wait_online");
    let online = dir.join("usb_online");
    fs::write(&online, "1\n").unwrap();
    let rc = crate::netlink::wait_for_charger(&online, true);
    assert_eq!(rc, 0, "already-online `wait` must return 0 immediately");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_4d2_wait_step_rc_mapping() {
    use crate::service::{map_wait_rc, WaitStep};
    assert_eq!(map_wait_rc(0, false), WaitStep::Plugged);
    assert_eq!(map_wait_rc(6, false), WaitStep::ConfigChanged);
    assert_eq!(map_wait_rc(2, false), WaitStep::Failed(2));
    assert_eq!(map_wait_rc(3, false), WaitStep::Failed(3));
    assert_eq!(map_wait_rc(4, false), WaitStep::Failed(4));
    assert_eq!(map_wait_rc(5, false), WaitStep::Failed(5));
    assert_eq!(map_wait_rc(0, true), WaitStep::Stopped);
    assert_eq!(map_wait_rc(2, true), WaitStep::Stopped);
}

#[test]
fn test_4d2_pid_role_and_kill_wait_done() {
    use crate::sys::{kill_wait_done, pid_file_role_matches};

    // CW_PID 兼容：wait 角色同时接受内联等待的 service 进程
    assert!(pid_file_role_matches("wait", Some("service")));
    assert!(pid_file_role_matches("wait", Some("wait")));
    assert!(!pid_file_role_matches("wait", Some("run")));
    assert!(!pid_file_role_matches("wait", None));
    assert!(pid_file_role_matches("service", Some("service")));
    assert!(!pid_file_role_matches("service", Some("wait")));
    assert!(!pid_file_role_matches("run", Some("service")));

    // 修正 1：include_service=false 且 wait_pid == svc_pid 不得白等 3 秒
    assert!(kill_wait_done(false, 0, 0, false));
    assert!(kill_wait_done(false, 100, 100, false));
    assert!(!kill_wait_done(false, 101, 100, false));
    assert!(kill_wait_done(true, 100, 100, true));
    assert!(!kill_wait_done(true, 101, 100, false));
}

#[test]
fn test_4e_4a_pkr110_real_hardware_mv_table_and_votable_status() {
    use crate::batt_health::parse_votable_effective_mv;

    // 真机 GAUGE_TERM_VOLTAGE/status 解析
    let st_2800 = "GAUGE_TERM_VOLTAGE: READY_VOTER:\t\ten=0 v=0\n\
                   GAUGE_TERM_VOLTAGE: DEEP_COUNT_VOTER:\t\ten=1 v=2800\n\
                   GAUGE_TERM_VOLTAGE: effective=DEBUG_FORCE_CLIENT type=Max v=2800\n";
    assert_eq!(parse_votable_effective_mv(st_2800), Some(2800));
    let st_3200 = "GAUGE_TERM_VOLTAGE: effective=DEEP_COUNT_VOTER type=Max v=3200\n";
    assert_eq!(parse_votable_effective_mv(st_3200), Some(3200));

    // 场景 1：Ace 5 Pro 实机 48 字节 mV 表 + 解容 2800 mV（< 3000 最低档）→ 零偏移，绝不冤枉倒扣
    let (base1, env1) = make_temp_env("4e_pkr110_2800");
    let tp1 = env1.dt_root.join("soc/oplus,mms_gauge/deep_spec,term_coeff");
    fs::create_dir_all(tp1.parent().unwrap()).unwrap();
    let pkr110_table = te_bytes(&[
        (3000, 800, 4),
        (3100, 900, 6),
        (3200, 1000, 9),
        (3300, 1100, 10),
    ]);
    fs::write(&tp1, &pkr110_table).unwrap();
    fs::write(&env1.boot_id_file, "bootPkr1\n").unwrap();
    fs::create_dir_all(env1.vot_dir.join("GAUGE_TERM_VOLTAGE")).unwrap();
    fs::write(env1.vot_dir.join("GAUGE_TERM_VOLTAGE/status"), st_2800).unwrap();
    fs::write(env1.batt_dir.join("battery_soh"), "88\n").unwrap();
    fs::write(env1.batt_dir.join("battery_fcc"), "4844\n").unwrap();
    fs::write(env1.batt_dir.join("design_capacity"), "6100\n").unwrap();
    fs::write(
        &env1.bcc_parms_file,
        "9256,9264,92,2683,2680,92,3874,196,-144,0,0,3870,0,0,0,0,0,0,0\n",
    )
    .unwrap();
    fs::write(&env1.dec_cv_cc_file, "delta=0, dbg_cc=0, fv_dec=40, vct=0\n").unwrap();
    let out1 = batt_status(&env1);
    for want in [
        "BATT_DESIGN_CAP=6100",
        "BATT_TERM_COEFF_OK=1",
        "BATT_TERM_VBAT_UV=2800000",
        "BATT_TERM_FCC_OFFSET=0",
        "BATT_TERM_SOH_OFFSET=0",
        "BATT_RAW_SOH=88.0",
        "BATT_RAW_SOH_CAPPED=0",
        "BATT_RAW_FCC=4844",
        "CELL1_MV=3874",
        "CELL2_MV=3870",
        "CELL_DIFF_MV=4",
        "BATT_FV_DEC_MV=40",
    ] {
        assert!(out1.contains(&format!("{}\n", want)), "missing {}\n{}", want, out1);
    }
    let _ = fs::remove_dir_all(&base1);

    // 场景 2：同一真机表 + 原厂 3200 mV 档（fcc_coeff=1000, soh_coeff=9）→ 精准逆推零误差
    // 正向：raw_soh=90, raw_fcc=4900 -> soh_comp = 90 + 90*9/100 = 98, fcc_comp = 4900 + 1000*90/100 = 5800
    let (base2, env2) = make_temp_env("4e_pkr110_3200");
    let tp2 = env2.dt_root.join("soc/oplus,mms_gauge/deep_spec,term_coeff");
    fs::create_dir_all(tp2.parent().unwrap()).unwrap();
    fs::write(&tp2, &pkr110_table).unwrap();
    fs::write(&env2.boot_id_file, "bootPkr2\n").unwrap();
    fs::create_dir_all(env2.vot_dir.join("GAUGE_TERM_VOLTAGE")).unwrap();
    fs::write(env2.vot_dir.join("GAUGE_TERM_VOLTAGE/status"), st_3200).unwrap();
    fs::write(env2.batt_dir.join("battery_soh"), "98\n").unwrap();
    fs::write(env2.batt_dir.join("battery_fcc"), "5800\n").unwrap();
    fs::write(env2.batt_dir.join("design_capacity"), "6100\n").unwrap();
    let out2 = batt_status(&env2);
    for want in [
        "BATT_TERM_COEFF_OK=1",
        "BATT_TERM_VBAT_UV=3200000",
        "BATT_TERM_FCC_OFFSET=1000",
        "BATT_TERM_SOH_OFFSET=9",
        "BATT_RAW_SOH=90.0",
        "BATT_RAW_SOH_CAPPED=0",
        "BATT_RAW_FCC=4900",
    ] {
        assert!(out2.contains(&format!("{}\n", want)), "missing {}\n{}", want, out2);
    }
    let _ = fs::remove_dir_all(&base2);
}

#[test]
fn test_4e_not_allow_nodes_readonly_and_whitelist() {
    use crate::webui::{cmd_node_voters, cmd_nodes, voter_node_allowed};

    // 1. VOT_NODES 硬红线：保持 9 节点分区不变，绝不含 *_NOT_ALLOW
    assert_eq!(VOT_NODES.len(), 9);
    assert_eq!(CONTROL_VOT_NODES.len() + PROTO_DISABLE_NODES.len(), 9);
    for n in ["VOOC_NOT_ALLOW", "PPS_NOT_ALLOW", "UFCS_NOT_ALLOW"] {
        assert!(!VOT_NODES.contains(&n), "VOT_NODES must not contain {}", n);
        assert!(voter_node_allowed(n), "4C whitelist must allow {}", n);
    }

    // 2. 节点目录缺席时静默跳过，不污染现有 nodes 输出
    let (base, env) = make_temp_env("4e_not_allow");
    let out_absent = cmd_nodes(&env);
    assert!(!out_absent.contains("VOOC_NOT_ALLOW"));
    assert!(!out_absent.contains("PPS_NOT_ALLOW"));
    assert!(!out_absent.contains("UFCS_NOT_ALLOW"));

    // 3. 仅当目录存在时，emit_nodes_body 追加只读 FAV= 与 EFF= 行，且 node_voters 可透视
    let vooc_na = env.vot_dir.join("VOOC_NOT_ALLOW");
    fs::create_dir_all(&vooc_na).unwrap();
    fs::write(vooc_na.join("force_active"), "0\n").unwrap();
    fs::write(vooc_na.join("force_val"), "0\n").unwrap();
    fs::write(
        vooc_na.join("status"),
        "VOOC_NOT_ALLOW: SWITCH_TEMP_RANGE:\t\t\ten=1 v=1\n\
         VOOC_NOT_ALLOW: USER_VOTER:\t\t\ten=0 v=0\n\
         VOOC_NOT_ALLOW: effective=SWITCH_TEMP_RANGE type=Set_any v=1\n",
    )
    .unwrap();

    let out_present = cmd_nodes(&env);
    assert!(out_present.contains("FAV=VOOC_NOT_ALLOW|0|0\n"), "{}", out_present);
    assert!(
        out_present.contains("EFF=VOOC_NOT_ALLOW|SWITCH_TEMP_RANGE type=Set_any v=1\n"),
        "{}",
        out_present
    );
    // 未创建的 PPS_NOT_ALLOW / UFCS_NOT_ALLOW 仍静默跳过
    assert!(!out_present.contains("PPS_NOT_ALLOW"));
    assert!(!out_present.contains("UFCS_NOT_ALLOW"));

    let (rc, v_out) = cmd_node_voters(&env, "VOOC_NOT_ALLOW");
    assert_eq!(rc, 0, "{}", v_out);
    assert!(v_out.contains("NODE=VOOC_NOT_ALLOW\n"), "{}", v_out);
    assert!(v_out.contains("VOTE_TYPE=Bool\n"), "{}", v_out);
    assert!(v_out.contains("EFFECTIVE_VAL=1\n"), "{}", v_out);
    assert!(v_out.contains("EFFECTIVE_CLIENT=SWITCH_TEMP_RANGE\n"), "{}", v_out);
    assert!(v_out.contains("VOTER_1_CLIENT=SWITCH_TEMP_RANGE\n"), "{}", v_out);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4e_pps_low_power_adapter_reports_adapter_cap_not_dtbo_3a() {
    let (base, env) = v301_1b_pkr110_env("4e_pps_22w", Some(3000), Some("DTBO_PPS_5A=0\n"));
    fs::write(
        &env.conf_path,
        "PPS_55W_KO_ENABLE=1\nPPS_CAP_MAX=5000\nPPS_5A_ENABLE=1\n",
    )
    .unwrap();
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    // 22W PPS 充电宝（22000 mW -> 2000 mA）：即使 DTBO 未解锁，无论 55W 补丁是否已激活，
    // 均应准确归因为 adapter_cap（约 22W），绝不误报 dtbo_3a。
    let mut obs = v301_1b_pps_obs(1000, Some("1 1 1 4400 6400 6400 0 1"));
    obs.adapter_power = 22000;
    let _ = ctl.engine.step_tick(&obs);
    let attr1 = ctl.engine.limit_attribution();
    assert_eq!(attr1.code, "adapter_cap", "got {:?}", attr1);
    assert!(attr1.text.contains("22W"), "got {}", attr1.text);

    let mut obs2 = v301_1b_pps_obs(2000, Some("0 0 0 0 0 0 0 0"));
    obs2.adapter_power = 22000;
    let _ = ctl.engine.step_tick(&obs2);
    let attr2 = ctl.engine.limit_attribution();
    assert_eq!(attr2.code, "adapter_cap", "got {:?}", attr2);
    let _ = fs::remove_dir_all(&base);
}

// ============================================================================
// V3.3.0 阶段 4F-RUST：后端与控流安全专项修补回归单测
// ============================================================================

fn pd_obs_with_gate(
    now_ms: u64,
    charge_type: i64,
    vbus_mv: i64,
    temp: i64,
    soc: i64,
    gate: crate::control::WiredBoostOemGate,
) -> TickObs {
    let mut o = pd_obs(now_ms, charge_type, vbus_mv, temp, soc);
    o.wired_boost_oem_gate = gate;
    o
}

#[test]
fn test_4f_pd_boost_yields_on_oem_safety_voter() {
    use crate::control::parse_wired_boost_oem_gate;
    let (base, env) = pd_boost_test_env("4f_oem_safety");
    pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();

    // A 类硬阻断：USBTEMP_VOTER en=1 → 无视 val 立即让渡
    let gate = parse_wired_boost_oem_gate(
        Some("WIRED_ICL: USBTEMP_VOTER:\t\t\ten=1 v=0\nWIRED_ICL: effective=USBTEMP_VOTER type=MIN v=0\n"),
        Some("WIRED_FCC: DEFAULT_VOTER:\t\t\ten=1 v=2000\nWIRED_FCC: effective=DEFAULT_VOTER type=MIN v=2000\n"),
    );
    assert_eq!(gate.blocker.as_deref(), Some("USBTEMP_VOTER"));
    let out = ctl.engine.step_tick(&pd_obs_with_gate(1000, 6, 9000, 350, 50, gate));
    assert!(!ctl.engine.is_pd_boost());
    assert_eq!(ctl.engine.state_snapshot().pd_boost_state, "standby");
    ctl.apply_tick_output(out);
    for node in ["WIRED_ICL", "WIRED_FCC"] {
        assert_eq!(pd_force(&env, node), ("0".to_string(), "0".to_string()));
    }

    // 纠偏 1：LED_ON_VOTER(1200) + CABLE_MAX_VOTER(3000) + DEBUG_FORCE_CLIENT 不得误退/误钳
    let gate = parse_wired_boost_oem_gate(
        Some("WIRED_ICL: LED_ON_VOTER:\t\t\ten=1 v=1200\nWIRED_ICL: CABLE_MAX_VOTER:\t\t\ten=1 v=3000\nWIRED_ICL: DEBUG_FORCE_CLIENT:\t\t\ten=1 v=1000\nWIRED_ICL: effective=0\n"),
        Some("WIRED_FCC: LED_ON_VOTER:\t\t\ten=1 v=1200\nWIRED_FCC: DEFAULT_VOTER:\t\t\ten=1 v=2000\nWIRED_FCC: effective=0\n"),
    );
    assert!(gate.blocker.is_none());
    let out = ctl.engine.step_tick(&pd_obs_with_gate(2000, 6, 9000, 350, 50, gate));
    assert!(ctl.engine.is_pd_boost());
    let snap = ctl.engine.state_snapshot();
    assert_eq!(snap.pd_eff_icl_ma, 2200, "LED_ON_VOTER must not clamp ICL");
    assert_eq!(snap.pd_eff_fcc_ma, 2200, "LED_ON_VOTER must not clamp FCC");
    ctl.apply_tick_output(out);
    assert_eq!(pd_force(&env, "WIRED_ICL"), ("1".to_string(), "2200".to_string()));
    assert_eq!(pd_force(&env, "WIRED_FCC"), ("1".to_string(), "2200".to_string()));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_pd_boost_yields_on_full_soc_and_oem_cap() {
    use crate::control::parse_wired_boost_oem_gate;
    let (base, env) = pd_boost_test_env("4f_oem_cap");
    pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();

    // 满充让渡
    let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 100));
    assert!(!ctl.engine.is_pd_boost());
    assert_eq!(ctl.engine.state_snapshot().pd_boost_state, "standby");
    ctl.apply_tick_output(out);

    // CABLE_MAX 1500 在 WIRED_ICL → 仅钳制 ICL（量纲独立）
    let gate = parse_wired_boost_oem_gate(
        Some("WIRED_ICL: CABLE_MAX_VOTER:\t\t\ten=1 v=1500\nWIRED_ICL: effective=0\n"),
        Some("WIRED_FCC: DEFAULT_VOTER:\t\t\ten=1 v=2000\nWIRED_FCC: effective=DEFAULT_VOTER type=MIN v=2000\n"),
    );
    let out = ctl.engine.step_tick(&pd_obs_with_gate(2000, 6, 9000, 350, 50, gate));
    assert!(ctl.engine.is_pd_boost());
    let snap = ctl.engine.state_snapshot();
    assert_eq!(snap.pd_eff_icl_ma, 1500);
    assert_eq!(snap.pd_eff_fcc_ma, 2200);
    ctl.apply_tick_output(out);
    assert_eq!(pd_force(&env, "WIRED_ICL"), ("1".to_string(), "1500".to_string()));
    assert_eq!(pd_force(&env, "WIRED_FCC"), ("1".to_string(), "2200".to_string()));

    // CABLE_MAX 500 → 低于可执行下限，oem_cap_low 同拍退相
    let gate = parse_wired_boost_oem_gate(
        Some("WIRED_ICL: CABLE_MAX_VOTER:\t\t\ten=1 v=500\nWIRED_ICL: effective=0\n"),
        Some("WIRED_FCC: DEFAULT_VOTER:\t\t\ten=1 v=2000\nWIRED_FCC: effective=DEFAULT_VOTER type=MIN v=2000\n"),
    );
    let out = ctl.engine.step_tick(&pd_obs_with_gate(3000, 6, 9000, 350, 50, gate));
    assert!(!ctl.engine.is_pd_boost());
    ctl.apply_tick_output(out);
    assert_eq!(pd_force(&env, "WIRED_ICL"), ("0".to_string(), "0".to_string()));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_failsafe_covers_pd_boost_and_adsp_assist() {
    use crate::control::engine::{AdspAssistSession, HoldState};
    let (base, env) = pd_boost_test_env("4f_fs_nonactive");
    pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let fs_mv = ctl.engine.cfg.failsafe;

    // PdBoost 相位过压
    let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
    assert!(ctl.engine.is_pd_boost());
    ctl.apply_tick_output(out);
    let mut hot = pd_obs(2000, 6, 9000, 350, 50);
    hot.batt.as_mut().unwrap().vbat_mv = fs_mv + 50;
    let out = ctl.engine.step_tick(&hot);
    assert!(matches!(
        ctl.engine.phase,
        ChargePhase::Hold(HoldState::FailsafeLatch { .. })
    ));
    assert_eq!(ctl.engine.session.failsafe_trip_count, 1);
    assert!(out.hw.chg_disable);
    ctl.apply_tick_output(out);
    for node in ["WIRED_ICL", "WIRED_FCC"] {
        assert_eq!(pd_force(&env, node), ("0".to_string(), "0".to_string()));
    }

    // AdspVoocAssist 相位过压（直接置相位，验证 active_mut()? 不再短路）
    ctl.engine.phase = ChargePhase::AdspVoocAssist(Box::new(AdspAssistSession {
        vooc_curr_ma: BusMa(2000),
        ceiling: BusMa(2000),
        safety_shadow: Default::default(),
    }));
    ctl.engine.session.failsafe_trip_count = 0;
    let out = ctl.engine.step_tick(&hot);
    assert!(matches!(
        ctl.engine.phase,
        ChargePhase::Hold(HoldState::FailsafeLatch { .. })
    ));
    assert_eq!(ctl.engine.session.failsafe_trip_count, 1);
    assert!(out.hw.chg_disable);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_failsafe_breaker_blocks_pd_and_adsp() {
    use crate::control::engine::HoldState;
    let (base, env) = pd_boost_test_env("4f_breaker");
    pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.engine.session.failsafe_trip_count = FAILSAFE_MAX_TRIPS;
    let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
    assert!(!ctl.engine.is_pd_boost());
    assert!(matches!(
        ctl.engine.phase,
        ChargePhase::Hold(HoldState::FailsafeBreaker)
    ));
    ctl.apply_tick_output(out);
    for node in ["WIRED_ICL", "WIRED_FCC"] {
        assert_eq!(pd_force(&env, node), ("0".to_string(), "0".to_string()));
    }
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_pd_boost_direct_switch_releases_old_phase() {
    use crate::control::engine::AdspAssistSession;
    let (base, env) = pd_boost_test_env("4f_direct_switch");
    pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();

    // Active(PPS) → PD(6)，且提速总闸关闭：必须首帧退相并释放 PPS_CURR
    let out = ctl.engine.step_tick(&pd_obs(1000, 8, 9000, 350, 50));
    assert!(ctl.engine.is_engaged());
    ctl.apply_tick_output(out);
    assert_eq!(pd_force(&env, "PPS_CURR").0, "1");
    ctl.engine.cfg.pd_wired_boost_enable = 0;
    let out = ctl.engine.step_tick(&pd_obs(2000, 6, 9000, 350, 50));
    assert!(!ctl.engine.is_pd_boost());
    assert!(!ctl.engine.is_engaged());
    ctl.apply_tick_output(out);
    assert_eq!(
        pd_force(&env, "PPS_CURR"),
        ("0".to_string(), "0".to_string())
    );

    // AdspVoocAssist → PD(6)：同拍释放旧相位并进入 PdBoost
    ctl.engine.phase = ChargePhase::AdspVoocAssist(Box::new(AdspAssistSession {
        vooc_curr_ma: BusMa(2000),
        ceiling: BusMa(2000),
        safety_shadow: Default::default(),
    }));
    ctl.engine.cfg.pd_wired_boost_enable = 1;
    let out = ctl.engine.step_tick(&pd_obs(3000, 6, 9000, 350, 50));
    assert!(ctl.engine.is_pd_boost());
    ctl.apply_tick_output(out);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_pd_boost_second_node_fail_rolls_back_first() {
    let (base, env) = pd_boost_test_env("4f_rollback");
    pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
    // 让 WIRED_FCC/force_val 变为目录 → 写入必败
    let fcc_fv = env.vot_dir.join("WIRED_FCC").join("force_val");
    fs::remove_file(&fcc_fv).unwrap();
    fs::create_dir(&fcc_fv).unwrap();
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
    assert!(ctl.engine.is_pd_boost());
    ctl.apply_tick_output(out);
    assert_eq!(
        pd_force(&env, "WIRED_ICL"),
        ("0".to_string(), "0".to_string()),
        "WIRED_ICL must be rolled back when WIRED_FCC write fails"
    );
    assert!(ctl.engine.write_fail);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_charge_enable_zero_lifecycle_and_conf_gate() {
    let (base, env) = make_temp_env("4f_charge_zero");
    // 协议节点：若 apply_protocol_modes 被调用会写 UFCS_DISABLE=1
    for node in ["UFCS_DISABLE", "PPS_DISABLE", "VOOC_DISABLE", "PLC_FORCE_BUCK"] {
        let d = env.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
    }
    for node in ["WIRED_ICL", "WIRED_FCC"] {
        let d = env.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "1\n").unwrap();
        fs::write(d.join("force_val"), "2000\n").unwrap();
    }
    fs::write(
        &env.conf_path,
        "CHARGE_ENABLE=0\nUFCS_ENABLE=0\nPD_WIRED_BOOST_ENABLE=0\n",
    )
    .unwrap();
    let (sync, _cfg) = crate::service::service_sync_lifecycle(&env, &env.log_file(), true);
    assert_eq!(
        sync,
        crate::service::LifecycleSync::Disabled,
        "charge_enable=0 must report lifecycle Disabled"
    );
    assert_eq!(
        pd_force(&env, "UFCS_DISABLE"),
        ("0".to_string(), "0".to_string()),
        "apply_protocol_modes must not run when charge_enable=0"
    );
    assert_eq!(
        pd_force(&env, "WIRED_ICL"),
        ("0".to_string(), "0".to_string()),
        "charge_enable=0 must release module forces"
    );

    // conf.rs：charge_enable=0 且未改总开关时，改独立配置不得越界清理 WIRED_ICL/FCC
    let d = env.vot_dir.join("WIRED_ICL");
    crate::sys::chmod_mode(&d.join("force_active"), 0o644);
    crate::sys::chmod_mode(&d.join("force_val"), 0o644);
    fs::write(d.join("force_active"), "1\n").unwrap();
    fs::write(d.join("force_val"), "2000\n").unwrap();
    let (rc, out) = dispatch_webui(&env, &["set_conf".into(), "MEDIA_VOLUME_STEPS=30".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert_eq!(
        pd_force(&env, "WIRED_ICL"),
        ("1".to_string(), "2000".to_string()),
        "independent conf change must not clear WIRED_ICL while charge_enable=0"
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_sync_proto_switches_failure_not_cached() {
    use crate::control::merge_proto_cache;
    let want = (1u8, 1u8, 1u8, 0u8);
    assert_eq!(merge_proto_cache(want, true), Some(want));
    assert_eq!(merge_proto_cache(want, false), None);
}

#[test]
fn test_4f_watchdog_three_exits_within_600s_window() {
    use crate::service::watchdog_window;
    let mut v = Vec::new();
    assert_eq!(watchdog_window(&mut v, 100, 1), (1, false));
    assert_eq!(watchdog_window(&mut v, 200, 1), (2, false));
    assert_eq!(watchdog_window(&mut v, 300, 1), (3, true));
    // 首尾跨度 900-200=700 > 600 → 不触发
    let mut v2 = Vec::new();
    watchdog_window(&mut v2, 100, 1);
    watchdog_window(&mut v2, 200, 1);
    assert_eq!(watchdog_window(&mut v2, 900, 1), (3, false));
    // 正常退出清空窗口
    let mut v3 = Vec::new();
    watchdog_window(&mut v3, 100, 1);
    watchdog_window(&mut v3, 200, 1);
    assert_eq!(watchdog_window(&mut v3, 300, 0), (0, false));
    assert!(v3.is_empty());
}

#[test]
fn test_4f_touch_fg_fail_streak_invalidates_cache() {
    let (base, env) = make_temp_env("4f_touch_fg");
    fs::create_dir_all(&env.log_dir).unwrap();
    assert!(!crate::touch::fg_fail_threshold_reached(2));
    assert!(crate::touch::fg_fail_threshold_reached(3));
    fs::write(env.log_dir.join(".touch_fg"), "com.example.game\n").unwrap();
    fs::write(env.log_dir.join(".touch_fg.ts"), "123\n").unwrap();
    assert_eq!(
        crate::touch::fg_pkg(&env).as_deref(),
        Some("com.example.game")
    );
    crate::touch::clear_fg_cache(&env);
    assert!(crate::touch::fg_pkg(&env).is_none());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_hot_dcp_preneg_accepts_type_2_and_4() {
    let (base, env) = make_temp_env("4f_dcp_preneg");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    for ct in [2_i64, 4] {
        let out = ctl.engine.step_tick(&pd_obs(1000, ct, 5000, 415, 50));
        assert!(
            out.hw.hooks.warm,
            "charge_type={} must arm pre-negotiation warm hook",
            ct
        );
    }
    let out = ctl.engine.step_tick(&pd_obs(2000, 1, 5000, 415, 50));
    assert!(!out.hw.hooks.warm, "SDP(1) must not arm hot DCP preneg");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_conf_unlocked_no_deadlock_and_plc_cleared() {
    let (base, env) = make_temp_env("4f_conf_unlock");
    for node in ["PLC_FORCE_BUCK", "WIRED_ICL", "WIRED_FCC"] {
        let d = env.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "1\n").unwrap();
        fs::write(d.join("force_val"), "1\n").unwrap();
    }
    fs::write(&env.conf_path, "CHARGE_ENABLE=1\n").unwrap();
    let t0 = std::time::Instant::now();
    let (rc, out) = dispatch_webui(&env, &["set_conf".into(), "CHARGE_ENABLE=0".into()]);
    let elapsed = t0.elapsed();
    assert_eq!(rc, 0, "{}", out);
    assert!(
        elapsed.as_secs() < 5,
        "set_conf must not self-deadlock on DirLock: {:?}",
        elapsed
    );
    assert_eq!(
        pd_force(&env, "PLC_FORCE_BUCK"),
        ("0".to_string(), "0".to_string())
    );
    assert_eq!(
        pd_force(&env, "WIRED_ICL"),
        ("0".to_string(), "0".to_string())
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_csv_read_failure_keeps_file_and_no_cache() {
    let (base, env) = make_temp_env("4f_csv_fail");
    fs::create_dir_all(&env.log_dir).unwrap();
    let gz = env.log_dir.join("cvchg-run-123.csv.gz");
    fs::write(&gz, b"not a gzip stream").unwrap();
    assert_eq!(crate::webui::count_csv_rows(&gz), None);
    // 列表输出（status/diag 内嵌）不得把失败当 0 行写入缓存
    let (_rc, _list) = dispatch_webui(&env, &["diag".into()]);
    let cache_path = env.csv_cache_file();
    let cache = fs::read_to_string(&cache_path).unwrap_or_default();
    assert!(!cache.contains("cvchg-run-123.csv.gz"), "{}", cache);
    // 清理不得误删读取失败的文件
    let (rc, out) = dispatch_webui(&env, &["csv_prune_empty".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(gz.is_file(), "unreadable csv.gz must be preserved");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_zram_swap_active_multiline_and_active_gate() {
    let (base, env) = make_temp_env("4f_zram_swaps");
    let hdr_only = base.join("swaps_hdr");
    fs::write(&hdr_only, "Filename\tType\tSize\tUsed\tPriority\n").unwrap();
    assert!(!crate::zram::swap_active_at(&hdr_only));
    let with_zram = base.join("swaps_zram");
    fs::write(
        &with_zram,
        "Filename\tType\tSize\tUsed\tPriority\n/dev/block/zram0 partition 4194304 0 -2\n",
    )
    .unwrap();
    assert!(
        crate::zram::swap_active_at(&with_zram),
        "zram0 on line 2 must be detected (read_full)"
    );
    assert_eq!(crate::zram::compute_zram_active(0, true), 0);
    assert_eq!(crate::zram::compute_zram_active(4_194_304, false), 0);
    assert_eq!(crate::zram::compute_zram_active(4_194_304, true), 1);
    let _ = fs::remove_dir_all(&base);
    let _ = env;
}

#[test]
fn test_4f_zram_rollback_restores_old_size_and_algo() {
    let (base, _env) = make_temp_env("4f_zram_rb");
    let root = base.join("zram0");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("reset"), "").unwrap();
    fs::write(root.join("comp_algorithm"), "[lz4] zstd\n").unwrap();
    fs::write(root.join("disksize"), "4294967296\n").unwrap();
    let dev = base.join("dev_zram0");
    crate::zram::rollback_zram(&root, &dev, 2048, "lz4", true);
    assert_eq!(fs::read_to_string(root.join("disksize")).unwrap(), "2048M");
    assert_eq!(
        fs::read_to_string(root.join("comp_algorithm")).unwrap(),
        "lz4"
    );
    // was_swap=false 不动作
    fs::write(root.join("disksize"), "1M").unwrap();
    crate::zram::rollback_zram(&root, &dev, 2048, "lz4", false);
    assert_eq!(fs::read_to_string(root.join("disksize")).unwrap(), "1M");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_zram_uninstall_respects_managed_marker() {
    let (base, env) = make_temp_env("4f_uninstall_owner");
    fs::create_dir_all(&env.log_dir).unwrap();
    let marker = crate::zram::managed_marker(&env);
    assert!(!marker.exists());
    assert_eq!(crate::service::run_uninstall(env.clone()), 0);
    assert!(!marker.exists());
    fs::write(&marker, "").unwrap();
    assert_eq!(crate::service::run_uninstall(env.clone()), 0);
    assert!(!marker.exists(), "managed zram marker must be reset on uninstall");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_low_batt_restore_verifies_and_no_idle_loop() {
    let (base, env) = make_temp_env("4f_low_batt");
    fs::create_dir_all(&env.log_dir).unwrap();
    // 还原目标为目录 → copy 必败，必须保留备份并返回 false
    let xml_dir = base.join("xml_is_dir");
    fs::create_dir_all(&xml_dir).unwrap();
    let bf = crate::low_batt::backup_file(&env);
    fs::write(&bf, "orig").unwrap();
    fs::write(crate::low_batt::orig_state_file(&env), "existed\n").unwrap();
    assert!(!crate::low_batt::native_restore(&env, &xml_dir));
    assert!(bf.is_file());
    assert!(crate::low_batt::orig_state_file(&env).is_file());
    fs::remove_file(crate::low_batt::orig_state_file(&env)).unwrap();
    fs::remove_file(&bf).unwrap();

    // 关闭且未应用：hold_loop 立即退出，ensure 不拉起
    let xml = base.join("policy.xml");
    assert_eq!(crate::low_batt::hold_loop(&env, 0, &xml), 0);
    assert_eq!(crate::low_batt::ensure(&env, &xml), 0);
    assert!(!env.log_dir.join(".low_batt.pid").exists());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_bundle_votable_wired_and_multiline_status() {
    let (base, env) = make_temp_env("4f_bundle_vot");
    for node in ["WIRED_ICL", "WIRED_FCC"] {
        let d = env.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
        fs::write(
            d.join("status"),
            format!(
                "{n}: A_VOTER:\t\t\ten=1 v=100\n{n}: B_VOTER:\t\t\ten=0 v=0\n{n}: effective=A_VOTER type=MIN v=100\n",
                n = node
            ),
        )
        .unwrap();
    }
    let rep = crate::bundle::export_diag_bundle(&env, None, false).expect("bundle");
    let ex = base.join("bx");
    fs::create_dir_all(&ex).unwrap();
    assert!(Command::new("tar")
        .args([
            "-xzf",
            rep.path.to_str().unwrap(),
            "-C",
            ex.to_str().unwrap()
        ])
        .status()
        .unwrap()
        .success());
    let vot = fs::read_to_string(ex.join("03_votable.txt")).unwrap();
    assert!(vot.contains("WIRED_ICL/status="), "{}", vot);
    assert!(vot.contains("WIRED_FCC/status="), "{}", vot);
    assert!(
        vot.contains("B_VOTER"),
        "status must be multi-line (read_full): {}",
        vot
    );
    let nodes = crate::webui::cmd_nodes(&env);
    assert!(nodes.contains("FAV=WIRED_ICL|0|0\n"), "{}", nodes);
    assert!(nodes.contains("FAV=WIRED_FCC|0|0\n"), "{}", nodes);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_batt_health_capped_range_and_cache_groups() {
    use crate::batt_health::{
        probe_term_coeff_path, raw_soh_range, read_term_cache, select_term_level_src, TermCoeff,
        TermLevelSource, TERM_COEFF_CACHE_FILE,
    };
    assert_eq!(raw_soh_range(100, 5), Some((96, 100)));
    assert_eq!(raw_soh_range(99, 5), Some((95, 95)));
    assert_eq!(raw_soh_range(100, 0), None);
    let t = vec![TermCoeff {
        vbat_uv: 3_100_000,
        fcc_offset: 200,
        soh_offset: 5,
    }];
    let (lv, src) = select_term_level_src(&t, 2_900_000).unwrap();
    assert_eq!(lv.vbat_uv, 2_900_000);
    assert_eq!(src, TermLevelSource::BelowMin);

    // 多表不一致 → fail-closed；一致 → 可匹配
    let (base, env) = make_temp_env("4f_batt_failclosed");
    let g = env.dt_root.join("soc/oplus,mms_gauge");
    fs::create_dir_all(g.join("b1")).unwrap();
    fs::create_dir_all(g.join("b2")).unwrap();
    fs::write(
        g.join("b1/deep_spec,term_coeff"),
        te_bytes(&[(3_100_000, 210, 3)]),
    )
    .unwrap();
    fs::write(
        g.join("b2/deep_spec,term_coeff"),
        te_bytes(&[(3_100_000, 220, 4)]),
    )
    .unwrap();
    assert!(probe_term_coeff_path(&env).is_none());
    fs::write(
        g.join("b2/deep_spec,term_coeff"),
        te_bytes(&[(3_100_000, 210, 3)]),
    )
    .unwrap();
    assert!(probe_term_coeff_path(&env).is_some());

    // 缓存声明组数与实际不符 → 拒绝缓存
    let cache = env.log_dir.join(TERM_COEFF_CACHE_FILE);
    fs::write(&cache, "v1|bootA|/dt|-|0|0|2\nT|3100000|210|3\n").unwrap();
    assert!(read_term_cache(&env).is_none());
    fs::write(
        &cache,
        "v1|bootA|/dt|-|0|0|1\nT|3100000|210|3\nT|9999999|0|0\n",
    )
    .unwrap();
    assert!(read_term_cache(&env).is_none(), "extra T| rows must reject cache");
    fs::write(&cache, "v1|bootA|/dt|-|0|0|1\nT|3100000|210|3\n").unwrap();
    assert!(read_term_cache(&env).is_some());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_batt_health_capped_outputs_min_max_delta() {
    let (base, env) = make_temp_env("4f_batt_capped");
    fs::write(env.batt_dir.join("battery_soh"), "100\n").unwrap();
    fs::write(env.batt_dir.join("battery_fcc"), "6000\n").unwrap();
    fs::write(env.batt_dir.join("battery_type"), "battery\n").unwrap();
    let tp = env
        .dt_root
        .join("soc/oplus,mms_gauge/battery/deep_spec,term_coeff");
    fs::create_dir_all(tp.parent().unwrap()).unwrap();
    fs::write(&tp, te_bytes(&[(3_100_000, 200, 5)])).unwrap();
    fs::write(&env.boot_id_file, "bootB\n").unwrap();
    let out = batt_status(&env);
    assert!(out.contains("BATT_RAW_SOH=96.0\n"), "{}", out);
    assert!(out.contains("BATT_RAW_SOH_CAPPED=1\n"), "{}", out);
    assert!(out.contains("BATT_RAW_FCC=5800\n"), "{}", out);
    assert!(out.contains("BATT_RAW_FCC_MIN=5800\n"), "{}", out);
    assert!(out.contains("BATT_RAW_FCC_MAX=5808\n"), "{}", out);
    assert!(out.contains("BATT_FCC_ACTUAL_DELTA=200\n"), "{}", out);
    assert!(out.contains("BATT_TERM_BELOW_MIN=0\n"), "{}", out);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_status_precision_b01_b11_b12_u07() {
    let (base, env) = make_temp_env("4f_status_prec");
    // B01：回读内核实际解容节点生效值
    let sd = env.vot_dir.join("GAUGE_SHUTDOWN_VOLTAGE");
    fs::create_dir_all(&sd).unwrap();
    fs::write(
        sd.join("status"),
        "GAUGE_SHUTDOWN_VOLTAGE: effective=DEBUG_FORCE_CLIENT type=MIN v=2900\n",
    )
    .unwrap();
    // B12：真实已加载 ko_abi
    fs::write(env.cvchg_param_dir.join("ko_abi"), "10\n").unwrap();
    let (rc, st) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    assert!(st.contains("EFF_SHUTDOWN_VOLTAGE=2900\n"), "{}", st);
    assert!(st.contains("FAILSAFE_MODE=none\n"), "{}", st);
    assert!(st.contains("KO_ABI=10\n"), "{}", st);

    // B12：CHARGE_ENABLE=0 不虚算 PPS_CAP_EFF
    fs::write(&env.conf_path, "CHARGE_ENABLE=0\n").unwrap();
    let (_rc, st2) = dispatch_webui(&env, &["status".into()]);
    assert!(st2.contains("PPS_CAP_EFF=0\n"), "{}", st2);

    // U07：活跃票数与并列胜出
    let pd = env.vot_dir.join("PPS_CURR");
    fs::create_dir_all(&pd).unwrap();
    fs::write(
        pd.join("status"),
        "PPS_CURR: A_VOTER:\t\t\ten=1 v=2600\nPPS_CURR: B_VOTER:\t\t\ten=1 v=2600\nPPS_CURR: C_VOTER:\t\t\ten=0 v=900\nPPS_CURR: effective=A_VOTER type=MIN v=2600\n",
    )
    .unwrap();
    let (rc, nv) = dispatch_webui(&env, &["node_voters".into(), "PPS_CURR".into()]);
    assert_eq!(rc, 0, "{}", nv);
    assert!(nv.contains("ACTIVE_VOTER_COUNT=2\n"), "{}", nv);
    assert!(nv.contains("EFFECTIVE_TIED=1\n"), "{}", nv);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_zram_lz4kds_cleanup_verify() {
    use crate::zram_lz4kds::cleanup_at;
    let (base, _env) = make_temp_env("4f_lz4kds_cleanup");
    let meta_file = base.join("meta_file");
    fs::write(&meta_file, "x").unwrap();
    let ksud_missing = base.join("ksud_missing");
    // metadata 根删除失败 → Err
    assert_eq!(
        cleanup_at(
            &base.join("no_preinit"),
            std::slice::from_ref(&meta_file),
            &ksud_missing,
            false
        ),
        Err("metadata_remove_failed".to_string())
    );
    // ksud 刷新失败 → Err
    assert_eq!(
        cleanup_at(&base.join("no_preinit"), &[], &ksud_missing, true),
        Err("ksud_refresh_failed".to_string())
    );
    // 无外部刷新 → Ok
    assert_eq!(
        cleanup_at(&base.join("no_preinit"), &[], &ksud_missing, false),
        Ok(())
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_volume_touch_rules_verify_results() {
    let (base, env) = make_temp_env("4f_verify_io");
    // volume: system.prop 为目录 → 删除失败返回 false
    let sp = env.mod_dir.join("system.prop");
    let _ = fs::remove_file(&sp);
    fs::create_dir_all(&sp).unwrap();
    assert!(!crate::volume::sync_media_volume_prop(&env, 0));
    let _ = fs::remove_dir_all(&sp);
    // touch_rules clear：规则文件为目录 → 写失败返回 err
    let rules = env.mod_dir.join("touch_rules.conf");
    let _ = fs::remove_file(&rules);
    fs::create_dir_all(&rules).unwrap();
    let (rc, out) = dispatch_webui(&env, &["touch_rules".into(), "clear".into()]);
    assert_eq!(rc, 1, "{}", out);
    assert!(out.contains("RESULT=err"), "{}", out);
    let (rc, out) = dispatch_webui(&env, &["touch_rules".into(), "del".into(), "com.example.a".into()]);
    assert_eq!(rc, 1, "{}", out);
    assert!(out.contains("RESULT=err"), "{}", out);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4f_csv_sessions_init_series_and_spark_endpoints() {
    let (base, env) = make_temp_env("4f_csv_sessions");
    fs::create_dir_all(&env.log_dir).unwrap();
    let mut body = String::from(
        "epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n1700000000.0,init,,,,,,,start series=1S\n",
    );
    for i in 0..30i64 {
        body.push_str(&format!(
            "{}.0,{},{},2000,350,9000,8,2000,\n",
            1_700_000_001 + i,
            50 + i,
            4000
        ));
    }
    fs::write(env.log_dir.join("cvchg-run-999.csv"), &body).unwrap();
    let (rc, out) = dispatch_webui(&env, &["csv_sessions".into()]);
    assert_eq!(rc, 0, "{}", out);
    let spark_line = out
        .lines()
        .find(|l| l.contains("_SPARK="))
        .expect("spark line");
    let vals: Vec<i64> = spark_line
        .split('=')
        .nth(1)
        .unwrap()
        .split_whitespace()
        .map(|s| s.parse::<i64>().unwrap())
        .collect();
    assert_eq!(vals.len(), 24);
    assert_eq!(vals[0], 50, "first point must be preserved");
    assert_eq!(vals[23], 79, "last point must be preserved");
    // 会话 #init series=1S 优先于当前策略（默认 2S）：1 * 4.0V * 2.0A = 8.0W
    assert!(out.contains("PEAK_W=8.0"), "{}", out);
    let _ = fs::remove_dir_all(&base);
}

// ============================================================================
// V3.3.0 阶段 4G-RUST：21 项复审问题闭环单测
// ============================================================================

fn write_exec_script(path: &std::path::Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, body).unwrap();
    let mut p = fs::metadata(path).unwrap().permissions();
    p.set_mode(0o755);
    fs::set_permissions(path, p).unwrap();
}

#[test]
fn test_4g_a01_timer_reset_grace_pd_switch_releases_old_proto() {
    use crate::control::thresholds::KernelSafetyParseResult;
    use crate::control::TickEvent;
    let mk = |now_ms: u64, ct: i64, vbus: i64| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        screen_on: false,
        kernel_safety: KernelSafetyParseResult::default(),
        batt: Some(BatteryLog {
            charge_type: ct,
            wired_online: 1,
            wired_vbus_mv: vbus,
            ui_soc: 45,
            vbat_mv: 4200,
            ibat_ma: 2400,
            batt_temp: 350,
            ..Default::default()
        }),
        ..TickObs::default()
    };
    let grace_batt = || BatteryLog {
        charge_type: 15,
        wired_online: 1,
        wired_vbus_mv: 4800,
        ui_soc: 45,
        vbat_mv: 4000,
        ibat_ma: 900,
        batt_temp: 350,
        ..Default::default()
    };
    // (a) 221s 切到固定 PD(6) → 当拍退相并释放旧 UFCS 输出
    {
        let (base, env) = make_temp_env("4g_a01_pd");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let out = ctl.engine.step_tick(&mk(1000, 15, 9200));
        assert!(ctl.engine.is_engaged(), "must engage UFCS first");
        ctl.apply_tick_output(out);
        let _ = ctl
            .engine
            .finish_timer_reset(Some(grace_batt()), 220_000, false, 2000, 12, true);
        assert_eq!(ctl.engine.active().unwrap().renegotiate_until_ms, 228_000);
        let out = ctl.engine.step_tick(&mk(221_000, 6, 9000));
        assert!(
            !ctl.engine.is_engaged(),
            "PD(6) switch during grace must release old UFCS phase"
        );
        assert!(!matches!(out.hw.control, ControlOut::Active { .. }));
        assert!(out
            .events
            .iter()
            .any(|e| matches!(e, TickEvent::Log(m) if m.contains("TIMER_RESET_GRACE_EXIT"))));
        ctl.apply_tick_output(out);
        assert_eq!(
            pd_force(&env, "UFCS_CURR"),
            ("0".to_string(), "0".to_string())
        );
        let _ = fs::remove_dir_all(&base);
    }
    // (b) 221s 保持未握手 chgtype=0 → 仍保持 8s 宽限等待
    {
        let (base, env) = make_temp_env("4g_a01_zero");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let out = ctl.engine.step_tick(&mk(1000, 15, 9200));
        ctl.apply_tick_output(out);
        let _ = ctl
            .engine
            .finish_timer_reset(Some(grace_batt()), 220_000, false, 2000, 12, true);
        let _out = ctl.engine.step_tick(&mk(221_000, 0, 4800));
        assert!(
            ctl.engine.is_engaged(),
            "unnegotiated chgtype=0 must keep grace wait"
        );
        assert_ne!(ctl.engine.active().unwrap().renegotiate_until_ms, 0);
        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn test_4g_a02_pd_boost_fail_clears_both_and_exits_phase() {
    let (base, env) = pd_boost_test_env("4g_a02");
    pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
    assert!(ctl.engine.is_pd_boost());
    ctl.apply_tick_output(out);
    assert_eq!(
        pd_force(&env, "WIRED_ICL"),
        ("1".to_string(), "2200".to_string())
    );
    assert_eq!(
        pd_force(&env, "WIRED_FCC"),
        ("1".to_string(), "2200".to_string())
    );
    // 已激活后调参 2500/2500，令 WIRED_ICL 写失败
    pd_boost_conf(&env, "PD_WIRED_ICL_MA=2500\nPD_WIRED_FCC_MA=2500\n");
    ctl.reload_conf_if_changed();
    let icl_fv = env.vot_dir.join("WIRED_ICL/force_val");
    crate::sys::chmod_mode(&icl_fv, 0o644);
    let _ = fs::remove_file(&icl_fv);
    fs::create_dir(&icl_fv).unwrap();
    let out = ctl.engine.step_tick(&pd_obs(2000, 6, 9000, 350, 50));
    ctl.apply_tick_output(out);
    assert!(
        !ctl.engine.is_pd_boost(),
        "write fail must exit PdBoost phase immediately"
    );
    assert!(ctl.engine.write_fail);
    assert_eq!(
        pd_force(&env, "WIRED_FCC"),
        ("0".to_string(), "0".to_string()),
        "old WIRED_FCC must be cleared on same tick"
    );
    assert_eq!(pd_force(&env, "WIRED_ICL").0, "0");
    // 修复节点后连续 2 拍 battery_log 缺样：绝不重发 PdBoost 目标
    let _ = fs::remove_dir(&icl_fv);
    crate::sys::chmod_mode(&env.vot_dir.join("WIRED_ICL/force_active"), 0o644);
    fs::write(&icl_fv, "0\n").unwrap();
    for i in 0..2u64 {
        let obs = TickObs {
            now_ms: 3000 + i * 1000,
            usb_online: Some(true),
            batt: None,
            ..TickObs::default()
        };
        let out = ctl.engine.step_tick(&obs);
        assert!(
            matches!(out.hw.control, ControlOut::Released { .. }),
            "FETCH_FAIL tick must stay Released"
        );
        assert!(!matches!(out.hw.control, ControlOut::PdBoost { .. }));
        ctl.apply_tick_output(out);
        assert_eq!(
            pd_force(&env, "WIRED_ICL"),
            ("0".to_string(), "0".to_string())
        );
        assert_eq!(
            pd_force(&env, "WIRED_FCC"),
            ("0".to_string(), "0".to_string())
        );
    }
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4g_a03_conf_charge_disabled_never_writes_nodes() {
    let (base, env) = make_temp_env("4g_a03_conf");
    fs::write(
        &env.conf_path,
        "CHARGE_ENABLE=1\nUFCS_ENABLE=1\nPPS_ENABLE=1\nVOOC_ENABLE=1\n",
    )
    .unwrap();
    let (rc, out) = dispatch_webui(
        &env,
        &[
            "set_conf".into(),
            "CHARGE_ENABLE=0".into(),
            "BYPASS_FORCE_BUCK=1".into(),
            "UFCS_ENABLE=0".into(),
        ],
    );
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("CHARGE_CLEANUP_OK=1\n"), "{}", out);
    for node in ["UFCS_DISABLE", "PPS_DISABLE", "VOOC_DISABLE", "PLC_FORCE_BUCK"] {
        assert_eq!(
            pd_force(&env, node),
            ("0".to_string(), "0".to_string()),
            "node {} must stay released while CHARGE_ENABLE=0",
            node
        );
    }
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4g_a03_service_lifecycle_enum_and_start_gate() {
    let (base, env) = make_temp_env("4g_a03_life");
    fs::write(&env.conf_path, "CHARGE_ENABLE=0\n").unwrap();
    let (sync, _cfg) = crate::service::service_sync_lifecycle(&env, &env.log_file(), true);
    assert_eq!(sync, crate::service::LifecycleSync::Disabled);
    assert!(!crate::service::controller_start_allowed(false, 1));
    assert!(!crate::service::controller_start_allowed(true, 0));
    assert!(crate::service::controller_start_allowed(true, 1));
    // 控制器入口发现总开关关闭：零触碰任何节点立即退出
    for node in ["UFCS_DISABLE", "PPS_DISABLE"] {
        let fa = env.vot_dir.join(node).join("force_active");
        crate::sys::chmod_mode(&fa, 0o644);
        fs::write(&fa, "1\n").unwrap();
    }
    let mut ctl = Controller::new(env.clone());
    assert_eq!(ctl.run_loop_for_test(), 0);
    assert_eq!(pd_force(&env, "UFCS_DISABLE").0, "1");
    assert_eq!(pd_force(&env, "PPS_DISABLE").0, "1");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4g_n11_first_tick_failsafe_blocks_pd_and_adsp() {
    // PdBoost 首拍过压线
    {
        let (base, env) = pd_boost_test_env("4g_n11_pd");
        pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let fs_mv = ctl.engine.cfg.failsafe;
        let mut obs = pd_obs(1000, 6, 9000, 350, 50);
        obs.batt.as_mut().unwrap().vbat_mv = fs_mv;
        let out = ctl.engine.step_tick(&obs);
        assert!(!ctl.engine.is_pd_boost());
        assert!(matches!(out.hw.control, ControlOut::Released { .. }));
        let _ = fs::remove_dir_all(&base);
    }
    // AdspVoocAssist 首拍过压线
    {
        let (base, env) = make_temp_env("4g_n11_adsp");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        ctl.engine.caps.ap_voocphy_known_adsp = true;
        ctl.engine.caps.has_vooc_curr = true;
        ctl.engine.caps.has_cool_down = true;
        ctl.engine.caps.has_ap_voocphy = false;
        let fs_mv = ctl.engine.cfg.failsafe;
        let obs = TickObs {
            now_ms: 1000,
            usb_online: Some(true),
            adapter_power: 100_000,
            cpa_power: 100_000,
            cvchg_loaded: true,
            screen_on: false,
            batt: Some(BatteryLog {
                charge_type: 14,
                wired_online: 1,
                wired_vbus_mv: 9000,
                ui_soc: 50,
                vbat_mv: fs_mv,
                ibat_ma: 1000,
                batt_temp: 350,
                ..Default::default()
            }),
            ..TickObs::default()
        };
        let out = ctl.engine.step_tick(&obs);
        assert!(!ctl.engine.is_adsp_assist());
        assert!(matches!(out.hw.control, ControlOut::Released { .. }));
        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn test_4g_n12_breaker_rest_handover_locks_session_until_unplug() {
    use crate::control::engine::HoldState;
    let (base, env) = make_temp_env("4g_n12");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let mk = |now_ms: u64, vbat: i64, ibat: i64, ct: i64, vbus: i64| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        screen_on: false,
        batt: Some(BatteryLog {
            charge_type: ct,
            wired_online: 1,
            wired_vbus_mv: vbus,
            ui_soc: 50,
            vbat_mv: vbat,
            ibat_ma: ibat,
            batt_temp: 350,
            ..Default::default()
        }),
        ..TickObs::default()
    };
    let fs_mv = ctl.engine.cfg.failsafe;
    let out = ctl.engine.step_tick(&mk(1000, 4000, 1500, 15, 9200));
    assert!(ctl.engine.is_engaged(), "must engage first");
    ctl.apply_tick_output(out);
    let out = ctl.engine.step_tick(&mk(2000, fs_mv + 50, 1500, 15, 9200));
    assert!(ctl.engine.is_failsafe_latched());
    assert_eq!(ctl.engine.session.failsafe_trip_count, 1);
    ctl.apply_tick_output(out);
    // 30s 静置 → rest_handover 熔断（trip_count==1）
    let rest_vbat = (ctl.engine.cfg.stop_zone - 30)
        .max((ctl.engine.cfg.warn_zone - 60).max(ctl.engine.cfg.failsafe_recover_mv));
    let out = ctl.engine.step_tick(&mk(10_000, rest_vbat, 0, 15, 5000));
    ctl.apply_tick_output(out);
    let out = ctl.engine.step_tick(&mk(40_000, rest_vbat, 0, 15, 5000));
    assert!(matches!(
        ctl.engine.phase,
        ChargePhase::Hold(HoldState::FailsafeBreaker)
    ));
    assert_eq!(ctl.engine.session.failsafe_trip_count, 1);
    assert!(ctl.engine.session.failsafe_session_locked);
    assert_eq!(ctl.engine.phase_name(), "failsafe_latched");
    ctl.apply_tick_output(out);
    // 电压回落正常后续跑多拍并切协议：全程不接管
    for (i, ct) in [6i64, 8, 15].iter().enumerate() {
        let out = ctl.engine.step_tick(&mk(50_000 + i as u64 * 1000, 4000, 1000, *ct, 9000));
        assert!(!ctl.engine.is_engaged() && !ctl.engine.is_pd_boost() && !ctl.engine.is_adsp_assist());
        assert!(matches!(out.hw.control, ControlOut::Released { .. }));
        assert_eq!(ctl.engine.phase_name(), "failsafe_latched");
        ctl.apply_tick_output(out);
    }
    // 物理拔线重置会话锁存，重插后可恢复接管
    let mut off = mk(60_000, 4000, 0, 8, 5000);
    off.usb_online = Some(false);
    off.batt.as_mut().unwrap().wired_online = 0;
    let out = ctl.engine.step_tick(&off);
    assert_eq!(out.exit_code, Some(0));
    assert!(!ctl.engine.session.failsafe_session_locked);
    let _out = ctl.engine.step_tick(&mk(61_000, 4000, 1000, 8, 9000));
    assert!(ctl.engine.is_engaged(), "after unplug reset, PPS must re-engage");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4g_n13_user_cap_vs_oem_cap_and_no_churn() {
    use crate::control::parse_wired_boost_oem_gate;
    use crate::control::TickEvent;
    // 用户亮屏上限 800mA：连续多拍不进相、零重复进退事件、不报 oem_cap_low
    {
        let (base, env) = pd_boost_test_env("4g_n13_800");
        pd_boost_conf(
            &env,
            "PD_WIRED_BOOST_ENABLE=1\nBRIGHT_SCREEN_CAP_ENABLE=1\nBRIGHT_SCREEN_CAP_MAX=800\n",
        );
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let mut enter_or_exit = 0usize;
        let mut yield_logs = 0usize;
        for i in 0..5u64 {
            let mut obs = pd_obs(1000 + i * 1000, 6, 9000, 350, 50);
            obs.screen_on = true;
            let out = ctl.engine.step_tick(&obs);
            assert!(!ctl.engine.is_pd_boost(), "user cap 800mA must not enter PdBoost");
            let snap = ctl.engine.state_snapshot();
            assert_eq!(snap.limit_code, "pd_boost_user_target_low");
            for e in &out.events {
                if let TickEvent::Log(m) = e {
                    if m.contains("PD_BOOST_EXIT") || m.contains("PD_BOOST on ") {
                        enter_or_exit += 1;
                    }
                    if m.contains("PD_BOOST_YIELD") {
                        yield_logs += 1;
                    }
                }
            }
        }
        assert_eq!(enter_or_exit, 0, "no repeated enter/exit events");
        assert!(yield_logs <= 1, "yield log must be edge-triggered, got {}", yield_logs);
        let _ = fs::remove_dir_all(&base);
    }
    // 1000mA 与 1500mA：允许进入 PdBoost
    for cap in [1000i64, 1500] {
        let (base, env) = pd_boost_test_env(&format!("4g_n13_{}", cap));
        pd_boost_conf(
            &env,
            &format!(
                "PD_WIRED_BOOST_ENABLE=1\nBRIGHT_SCREEN_CAP_ENABLE=1\nBRIGHT_SCREEN_CAP_MAX={}\n",
                cap
            ),
        );
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let mut obs = pd_obs(1000, 6, 9000, 350, 50);
        obs.screen_on = true;
        let _ = ctl.engine.step_tick(&obs);
        assert!(ctl.engine.is_pd_boost(), "user cap {}mA must allow PdBoost", cap);
        assert_eq!(ctl.engine.state_snapshot().pd_eff_fcc_ma, cap);
        let _ = fs::remove_dir_all(&base);
    }
    // 真实原厂 CABLE_MAX=500 → oem_cap_low
    {
        let (base, env) = pd_boost_test_env("4g_n13_oem");
        pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let gate = parse_wired_boost_oem_gate(
            Some("WIRED_ICL: CABLE_MAX_VOTER:\t\t\ten=1 v=500\nWIRED_ICL: effective=0\n"),
            Some("WIRED_FCC: DEFAULT_VOTER:\t\t\ten=1 v=2000\nWIRED_FCC: effective=0\n"),
        );
        let _ = ctl
            .engine
            .step_tick(&pd_obs_with_gate(1000, 6, 9000, 350, 50, gate));
        assert!(!ctl.engine.is_pd_boost());
        assert_eq!(ctl.engine.state_snapshot().limit_code, "pd_boost_oem_cap_low");
        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn test_4g_n14_oem_gate_fail_closed() {
    use crate::control::parse_wired_boost_oem_gate;
    let (base, env) = pd_boost_test_env("4g_n14");
    pd_boost_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let normal = "WIRED_ICL: DEFAULT_VOTER:\t\t\ten=1 v=2000\nWIRED_ICL: effective=DEFAULT_VOTER type=MIN v=2000\n";
    let normal_fcc = "WIRED_FCC: DEFAULT_VOTER:\t\t\ten=1 v=2000\nWIRED_FCC: effective=DEFAULT_VOTER type=MIN v=2000\n";
    let cases: Vec<(Option<&str>, Option<&str>)> = vec![
        // 一路 status 不可读
        (Some(normal), None),
        // 格式截断不完整（缺 v=）
        (
            Some("WIRED_ICL: CABLE_MAX_VOTER:\t\t\ten=1\n"),
            Some(normal_fcc),
        ),
        // 两路为空无选票
        (
            Some("WIRED_ICL: effective=0\n"),
            Some("WIRED_FCC: effective=0\n"),
        ),
    ];
    for (icl, fcc) in cases {
        let gate = parse_wired_boost_oem_gate(icl, fcc);
        assert!(!gate.verified);
        let out = ctl.engine.step_tick(&pd_obs_with_gate(1000, 6, 9000, 350, 50, gate));
        assert!(!ctl.engine.is_pd_boost());
        let snap = ctl.engine.state_snapshot();
        assert_eq!(snap.pd_boost_state, "oem_unverified");
        assert_eq!(snap.limit_code, "pd_boost_oem_unverified");
        ctl.apply_tick_output(out);
    }
    // 正常有效限额 → 允许提速
    let gate = parse_wired_boost_oem_gate(Some(normal), Some(normal_fcc));
    assert!(gate.verified);
    let _ = ctl.engine.step_tick(&pd_obs_with_gate(2000, 6, 9000, 350, 50, gate));
    assert!(ctl.engine.is_pd_boost());
    assert_eq!(ctl.engine.state_snapshot().pd_boost_state, "active");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4g_b11_failsafe_reasons_split() {
    use crate::control::engine::HoldState;
    use crate::webui::decide_run_mode;
    let (m, r) = decide_run_mode(1, "failsafe", 0, 0, 1, 0);
    assert_eq!(m, "failsafe");
    assert_eq!(
        r,
        "FAILSAFE 过压锁存：已请求停充（CHG_DISABLE=1），待电压回落或重新插拔"
    );
    let (m, r) = decide_run_mode(1, "failsafe_latched", 0, 0, 1, 0);
    assert_eq!(m, "failsafe");
    assert_eq!(
        r,
        "FAILSAFE 过压熔断：已释放停充并交还原厂接管，本次插电不再重接管"
    );
    let (base, env) = make_temp_env("4g_b11");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.engine.batt.wired_online = 1;
    ctl.engine.phase = ChargePhase::Hold(HoldState::FailsafeBreaker);
    let snap = ctl.engine.state_snapshot();
    assert_eq!(snap.limit_code, "failsafe_breaker");
    assert_eq!(snap.limit_text, "过压保护熔断，已交还原厂控制（拔线重置）");
    ctl.engine.phase = ChargePhase::Hold(HoldState::FailsafeLatch {
        calm_since_ms: 0,
        rest_since_ms: 0,
    });
    let snap = ctl.engine.state_snapshot();
    assert_eq!(snap.limit_code, "failsafe");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4g_a06_zram_rollback_all_failures() {
    use crate::zram::{apply_with, ZramOps, APPLY_RC_ROLLBACK_FAILED, APPLY_RC_SWAPOFF_FAILED};
    use std::cell::Cell;
    use std::path::Path;
    struct Fake {
        swap: Cell<bool>,
        fail_write: Option<&'static str>,
        fail_cmd_once: Cell<Option<&'static str>>,
        fail_rollback_swapon: Cell<bool>,
    }
    impl ZramOps for Fake {
        fn swap_active(&self) -> bool {
            self.swap.get()
        }
        fn run(&self, cmd: &str, _arg: &str) -> bool {
            if self.fail_cmd_once.get() == Some(cmd) {
                // 只失败一次：后续回滚调用成功
                self.fail_cmd_once.set(None);
                return false;
            }
            match cmd {
                "swapoff" => {
                    self.swap.set(false);
                    true
                }
                "swapon" => {
                    if self.fail_rollback_swapon.get() {
                        self.fail_rollback_swapon.set(false);
                        return false;
                    }
                    self.swap.set(true);
                    true
                }
                _ => true,
            }
        }
        fn write(&self, path: &Path, content: &str) -> bool {
            if let Some(f) = self.fail_write {
                if path.file_name().and_then(|s| s.to_str()) == Some(f) {
                    return false;
                }
            }
            fs::write(path, content).is_ok()
        }
    }
    let (base, env) = make_temp_env("4g_a06");
    let root = base.join("zram0");
    let cfg = Config {
        zram_enable: 1,
        zram_algo: "zstd".to_string(),
        zram_size_mb: 4096,
        ..Config::default()
    };
    let dev = Path::new("/dev/block/zram0");
    let setup = |root: &Path| {
        let _ = fs::remove_dir_all(root);
        fs::create_dir_all(root).unwrap();
        fs::write(root.join("comp_algorithm"), "[lz4] zstd\n").unwrap();
        fs::write(root.join("disksize"), (2048i64 * 1_048_576).to_string()).unwrap();
        fs::write(root.join("reset"), "0\n").unwrap();
        fs::write(root.join("mem_limit"), "0\n").unwrap();
    };
    // rc=3：comp_algorithm 写失败 → 回滚恢复旧 swap/算法/容量
    setup(&root);
    let ops = Fake {
        swap: Cell::new(true),
        fail_write: Some("comp_algorithm"),
        fail_cmd_once: Cell::new(None),
        fail_rollback_swapon: Cell::new(false),
    };
    assert_eq!(apply_with(&env, &cfg, &root, dev, &ops), 3);
    assert_eq!(crate::zram::active_algo(&root), "lz4");
    assert_eq!(crate::zram::current_mb(&root), 2048);
    assert!(ops.swap.get(), "old swap must be re-activated by rollback");
    // rc=4：disksize 写失败 → 回滚
    setup(&root);
    let ops = Fake {
        swap: Cell::new(true),
        fail_write: Some("disksize"),
        fail_cmd_once: Cell::new(None),
        fail_rollback_swapon: Cell::new(false),
    };
    assert_eq!(apply_with(&env, &cfg, &root, dev, &ops), 4);
    assert_eq!(
        fs::read_to_string(root.join("comp_algorithm")).unwrap().trim(),
        "lz4"
    );
    assert_eq!(crate::zram::current_mb(&root), 2048);
    assert!(ops.swap.get());
    // rc=5：mkswap 失败 → 回滚
    setup(&root);
    let ops = Fake {
        swap: Cell::new(true),
        fail_write: None,
        fail_cmd_once: Cell::new(Some("mkswap")),
        fail_rollback_swapon: Cell::new(false),
    };
    assert_eq!(apply_with(&env, &cfg, &root, dev, &ops), 5);
    assert!(ops.swap.get());
    // rc=6：swapon 失败 → 回滚
    setup(&root);
    let ops = Fake {
        swap: Cell::new(true),
        fail_write: None,
        fail_cmd_once: Cell::new(Some("swapon")),
        fail_rollback_swapon: Cell::new(false),
    };
    assert_eq!(apply_with(&env, &cfg, &root, dev, &ops), 6);
    assert!(ops.swap.get());
    // 回滚自身 swapon 失败 → rc=8 且清除过期标记
    setup(&root);
    let _ = fs::write(crate::zram::managed_marker(&env), "stale\n");
    let ops = Fake {
        swap: Cell::new(true),
        fail_write: None,
        fail_cmd_once: Cell::new(Some("swapon")),
        fail_rollback_swapon: Cell::new(true),
    };
    assert_eq!(
        apply_with(&env, &cfg, &root, dev, &ops),
        APPLY_RC_ROLLBACK_FAILED
    );
    assert!(!crate::zram::managed_marker(&env).exists());
    // swapoff 失败立即中止，不写 reset
    setup(&root);
    let ops = Fake {
        swap: Cell::new(true),
        fail_write: None,
        fail_cmd_once: Cell::new(Some("swapoff")),
        fail_rollback_swapon: Cell::new(false),
    };
    assert_eq!(apply_with(&env, &cfg, &root, dev, &ops), APPLY_RC_SWAPOFF_FAILED);
    assert_eq!(fs::read_to_string(root.join("reset")).unwrap(), "0\n");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4g_a05_ownership_credentials() {
    use crate::zram::{apply_with, managed_owned, ZramOps};
    use std::cell::Cell;
    use std::path::Path;
    struct Fake {
        swap: Cell<bool>,
    }
    impl ZramOps for Fake {
        fn swap_active(&self) -> bool {
            self.swap.get()
        }
        fn run(&self, cmd: &str, _arg: &str) -> bool {
            match cmd {
                "swapoff" => {
                    self.swap.set(false);
                    true
                }
                "swapon" => {
                    self.swap.set(true);
                    true
                }
                _ => true,
            }
        }
        fn write(&self, path: &Path, content: &str) -> bool {
            fs::write(path, content).is_ok()
        }
    }
    let (base, env) = make_temp_env("4g_a05_zram");
    fs::write(&env.boot_id_file, "bootA\n").unwrap();
    let root = base.join("zram0");
    let dev = Path::new("/dev/block/zram0");
    let setup = || {
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("comp_algorithm"), "[lz4] zstd\n").unwrap();
        fs::write(root.join("disksize"), (2048i64 * 1_048_576).to_string()).unwrap();
        fs::write(root.join("reset"), "0\n").unwrap();
    };
    let cfg = Config {
        zram_enable: 1,
        zram_algo: "zstd".to_string(),
        zram_size_mb: 4096,
        ..Config::default()
    };
    // ① 从未开启：无标记 reset 零触碰
    setup();
    assert_eq!(crate::zram::reset(&env, &root, dev), 0);
    assert_eq!(fs::read_to_string(root.join("reset")).unwrap(), "0\n");
    // ② 跨重启旧 boot_id 标记：只清标记不碰节点
    fs::write(
        crate::zram::managed_marker(&env),
        "boot_id=oldboot\nalgo=zstd\nsize_mb=4096\nold_mb=2048\nold_algo=lz4\ncur_mb=4096\ncur_algo=zstd\n",
    )
    .unwrap();
    assert!(!managed_owned(&env, &root));
    assert_eq!(crate::zram::reset(&env, &root, dev), 0);
    assert!(!crate::zram::managed_marker(&env).exists());
    assert_eq!(fs::read_to_string(root.join("reset")).unwrap(), "0\n");
    // ③ 外部已改写容量 → 不归属，不重置
    let ops = Fake { swap: Cell::new(false) };
    assert_eq!(apply_with(&env, &cfg, &root, dev, &ops), 0);
    assert!(managed_owned(&env, &root));
    fs::write(root.join("disksize"), (8192i64 * 1_048_576).to_string()).unwrap();
    assert!(!managed_owned(&env, &root));
    let reset_before = fs::read_to_string(root.join("reset")).unwrap();
    assert_eq!(crate::zram::reset(&env, &root, dev), 0);
    assert!(!crate::zram::managed_marker(&env).exists());
    assert_eq!(
        fs::read_to_string(root.join("reset")).unwrap(),
        reset_before,
        "external takeover must not be reset by us"
    );
    // ④ 本模块真实接管 → reset 执行并清标记
    setup();
    let ops = Fake { swap: Cell::new(false) };
    assert_eq!(apply_with(&env, &cfg, &root, dev, &ops), 0);
    assert!(managed_owned(&env, &root));
    assert_eq!(crate::zram::reset(&env, &root, dev), 0);
    assert!(!crate::zram::managed_marker(&env).exists());
    // 触控归属
    fs::write(&env.conf_path, "TOUCH_ENABLE=0\n").unwrap();
    let _ = fs::remove_file(env.log_dir.join(".touch_state"));
    assert_eq!(crate::touch::apply_once(&env), 0);
    assert!(
        !env.log_dir.join(".touch_state").exists(),
        "closed first round without owned state must not create .touch_state"
    );
    crate::touch::write_state(&env, 1, 1, 360, 1, "applied");
    assert!(crate::touch::owned_state(&env));
    fs::write(&env.boot_id_file, "bootB\n").unwrap();
    assert!(!crate::touch::owned_state(&env), "cross-boot state must not be owned");
    // 恢复失败诚实上报
    fs::write(&env.boot_id_file, "bootA\n").unwrap();
    crate::touch::write_state(&env, 1, 0, 360, 0, "restore_failed");
    let (_rc, st) = dispatch_webui(&env, &["status".into()]);
    assert!(st.contains("TOUCH_NOTE=restore_failed\n"), "{}", st);
    assert!(st.contains("TOUCH_RESTORE_FAILED=1\n"), "{}", st);
    // cvchg 同名模块归属核验
    fs::write(env.cvchg_param_dir.join("ko_abi"), "10\n").unwrap();
    let _ = fs::remove_file(env.cvchg_param_dir.join("pps_unlock_stat"));
    let _ = fs::remove_file(env.cvchg_param_dir.join("svooc_canary"));
    assert!(!crate::sys::cvchg_module_owned(&env));
    fs::write(env.cvchg_param_dir.join("pps_unlock_stat"), "x\n").unwrap();
    assert!(crate::sys::cvchg_module_owned(&env));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4g_n21_out_of_range_pauses_and_plain_zero_rejected() {
    for (mb, want) in [(384i64, "ZRAM_SIZE_OUT_OF_RANGE_MB=384\n"), (49152, "ZRAM_SIZE_OUT_OF_RANGE_MB=49152\n")] {
        let (base, env) = make_temp_env(&format!("4g_n21_{}", mb));
        fs::write(
            &env.conf_path,
            format!("ZRAM_ENABLE=1\nZRAM_ALGO=zstd\nZRAM_SIZE_MB={}\n", mb),
        )
        .unwrap();
        let (cfg, _) = load_config_and_policy(&env);
        assert_eq!(cfg.zram_enable, 0, "out-of-range legacy size must pause auto rebuild");
        assert_eq!(cfg.zram_size_out_of_range_mb, mb);
        let (_rc, st) = dispatch_webui(&env, &["status".into()]);
        assert!(st.contains(want), "{}", st);
        // 开机应用路径因 zram_enable=0 不触发重建
        assert_eq!(
            crate::zram::apply_guarded(
                &env,
                &cfg,
                std::path::Path::new(crate::zram::ZRAM_ROOT),
                std::path::Path::new(crate::zram::ZRAM_DEV)
            ),
            0
        );
        let _ = fs::remove_dir_all(&base);
    }
    let (base, env) = make_temp_env("4g_n21_save");
    let (rc, out) = dispatch_webui(
        &env,
        &[
            "set_conf".into(),
            "ZRAM_ENABLE=1".into(),
            "ZRAM_ALGO=zstd".into(),
            "ZRAM_SIZE_MB=0".into(),
        ],
    );
    assert_eq!(rc, 1, "{}", out);
    assert!(out.contains("CODE=invalid_zram_size"), "{}", out);
    assert!(out.contains("DETAIL=0_only_for_builtin_lz4kds"), "{}", out);
    for bad in ["511", "32769"] {
        let (rc, out) = dispatch_webui(
            &env,
            &[
                "set_conf".into(),
                "ZRAM_ENABLE=1".into(),
                "ZRAM_ALGO=zstd".into(),
                format!("ZRAM_SIZE_MB={}", bad),
            ],
        );
        assert_eq!(rc, 1, "{}", out);
        assert!(out.contains("CODE=invalid_value"), "{}", out);
    }
    for ok in ["512", "32768"] {
        let (rc, out) = dispatch_webui(
            &env,
            &[
                "set_conf".into(),
                "ZRAM_ENABLE=1".into(),
                "ZRAM_ALGO=zstd".into(),
                format!("ZRAM_SIZE_MB={}", ok),
            ],
        );
        assert_eq!(rc, 0, "{}", out);
    }
    // 内置 lz4kds 允许 0
    let (rc, out) = dispatch_webui(
        &env,
        &[
            "set_conf".into(),
            "ZRAM_ENABLE=1".into(),
            "ZRAM_ALGO=lz4kds".into(),
            "ZRAM_SIZE_MB=0".into(),
        ],
    );
    assert_eq!(rc, 0, "{}", out);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4g_b05_b07_defer_source_and_refresh_pending() {
    use crate::zram::{
        apply_guarded_at, detect_lz4kds_at, lz4kds_conflict, lz4kds_conflict_kind,
        lz4kds_defer_source, APPLY_RC_DEFERRED_LZ4KDS,
    };
    use crate::zram_lz4kds::{
        refresh_pending_path, sync_algo_driven_preinit_paths, KoVariant, KO_ASSET_C17_REL,
        PREINIT_CONF, PREINIT_DIR, PREINIT_KO, REFRESH_PENDING_FILE,
    };
    let base = mht_1c_tmp("4g_b05");
    let zroot = base.join("zram0");
    fs::create_dir_all(&zroot).unwrap();
    fs::write(zroot.join("comp_algorithm"), "[lz4] zstd\n").unwrap();
    fs::write(zroot.join("disksize"), "0\n").unwrap();
    let (eb, mut env) = make_temp_env("4g_b05_env");
    env.dry_run = true;
    let cfg = Config {
        zram_enable: 1,
        zram_algo: "zstd".to_string(),
        zram_size_mb: 4096,
        ..Config::default()
    };
    let dev = std::path::Path::new("/dev/block/zram0");
    let mk_dirs = |tag: &str, external: bool, builtin: bool, sddc: bool| {
        let modules = base.join(format!("modules_{}", tag));
        let self_mod = base.join(format!("self_{}", tag));
        let zr = base.join(format!("zroot_{}", tag));
        let _ = fs::remove_dir_all(&modules);
        let _ = fs::remove_dir_all(&self_mod);
        let _ = fs::remove_dir_all(&zr);
        fs::create_dir_all(&modules).unwrap();
        fs::create_dir_all(&self_mod).unwrap();
        fs::create_dir_all(&zr).unwrap();
        fs::write(zr.join("comp_algorithm"), "[lz4] zstd\n").unwrap();
        fs::write(zr.join("disksize"), "0\n").unwrap();
        if external {
            fs::create_dir_all(modules.join("lz4kds")).unwrap();
        }
        if builtin {
            fs::create_dir_all(self_mod.join(PREINIT_DIR)).unwrap();
            fs::write(self_mod.join(PREINIT_DIR).join(PREINIT_CONF), "x\n").unwrap();
            fs::write(self_mod.join(PREINIT_DIR).join(PREINIT_KO), "KO").unwrap();
        }
        if sddc {
            fs::write(zr.join("sddc_stat"), "enabled: 1\n").unwrap();
        }
        (modules, self_mod, zr)
    };
    // 仅 SDDC
    let (m, s, z) = mk_dirs("sddc", false, false, true);
    let st = detect_lz4kds_at(&m, &z, &s);
    assert_eq!(lz4kds_defer_source(&st), "sddc");
    assert_eq!(lz4kds_conflict_kind(&st, 1), "sddc");
    assert!(lz4kds_conflict(&st, 1));
    assert_eq!(apply_guarded_at(&env, &cfg, &z, dev, &m, &s), APPLY_RC_DEFERRED_LZ4KDS);
    // 仅内置
    let (m, s, z) = mk_dirs("builtin", false, true, false);
    let st = detect_lz4kds_at(&m, &z, &s);
    assert_eq!(lz4kds_defer_source(&st), "builtin");
    assert_eq!(lz4kds_conflict_kind(&st, 1), "none");
    assert!(!lz4kds_conflict(&st, 1));
    assert_eq!(apply_guarded_at(&env, &cfg, &z, dev, &m, &s), APPLY_RC_DEFERRED_LZ4KDS);
    // 仅外部（真机上 sddc_stat 必然同时存在，仍归 external 而非 both）
    let (m, s, z) = mk_dirs("external", true, false, true);
    let st = detect_lz4kds_at(&m, &z, &s);
    assert_eq!(lz4kds_defer_source(&st), "external");
    assert_eq!(lz4kds_conflict_kind(&st, 1), "external");
    assert!(lz4kds_conflict(&st, 1));
    assert_eq!(apply_guarded_at(&env, &cfg, &z, dev, &m, &s), APPLY_RC_DEFERRED_LZ4KDS);
    // 二者共存
    let (m, s, z) = mk_dirs("both", true, true, true);
    let st = detect_lz4kds_at(&m, &z, &s);
    assert_eq!(lz4kds_defer_source(&st), "both");
    assert_eq!(lz4kds_conflict_kind(&st, 1), "both");
    assert_eq!(apply_guarded_at(&env, &cfg, &z, dev, &m, &s), APPLY_RC_DEFERRED_LZ4KDS);

    // B07：第 1 次 ksud 刷新失败留 pending 标记；第 2 次同参数重试必须再次刷新并清标记
    let (tb, tenv) = make_temp_env("4g_b07");
    let ko = tenv.mod_dir.join(KO_ASSET_C17_REL);
    fs::create_dir_all(ko.parent().unwrap()).unwrap();
    fs::write(&ko, b"KO").unwrap();
    let pre = tenv.mod_dir.join(PREINIT_DIR);
    fs::create_dir_all(&pre).unwrap();
    fs::write(pre.join(PREINIT_KO), b"KO").unwrap();
    fs::write(
        pre.join(PREINIT_CONF),
        crate::zram_lz4kds::render_preinit_conf(16384, "lz4kds").unwrap(),
    )
    .unwrap();
    let counter = tb.join("ksud_count");
    let mock = tb.join("ksud_mock.sh");
    write_exec_script(
        &mock,
        &format!(
            "#!/bin/sh\nn=$(cat \"{c}\" 2>/dev/null || echo 0); n=$((n+1)); echo $n > \"{c}\"; if [ \"$n\" -lt 2 ]; then exit 1; fi\nexit 0\n",
            c = counter.display()
        ),
    );
    let mut gate = zram_lz4kds_gate_ok();
    gate.ko_variant = Some(KoVariant::C17);
    // 同参数 + 无 pending：直接 none
    let r0 = sync_algo_driven_preinit_paths(&tenv, &gate, 1, 16384, "lz4kds", &mock, true);
    assert_eq!(r0.action, "none");
    // 模拟上次刷新失败留下的 pending 标记
    fs::write(refresh_pending_path(&tenv), "refresh\n").unwrap();
    assert!(tenv.log_dir.join(REFRESH_PENDING_FILE).is_file());
    let r1 = sync_algo_driven_preinit_paths(&tenv, &gate, 1, 16384, "lz4kds", &mock, true);
    assert_eq!(r1.action, "blocked");
    assert_eq!(r1.block_reason.as_deref(), Some("ksud_refresh_failed"));
    assert!(refresh_pending_path(&tenv).is_file(), "pending marker must stay on failure");
    let r2 = sync_algo_driven_preinit_paths(&tenv, &gate, 1, 16384, "lz4kds", &mock, true);
    assert_eq!(r2.action, "updated");
    assert!(!refresh_pending_path(&tenv).is_file(), "pending marker must be cleared on success");
    assert_eq!(fs::read_to_string(&counter).unwrap().trim(), "2");
    let _ = fs::remove_dir_all(&base);
    let _ = fs::remove_dir_all(&eb);
    let _ = fs::remove_dir_all(&tb);
}

#[test]
fn test_4g_a08_csv_cache_v2_and_realtime_prune() {
    use std::os::unix::fs::MetadataExt;
    let (base, env) = make_temp_env("4g_a08");
    fs::create_dir_all(&env.log_dir).unwrap();
    let header = "epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n";
    let init = "1700000000.0,init,,,,,,,start series=2S\n";
    // 纯表头 + init 的普通 csv → 0 条真实数据行，可删
    let empty_csv = env.log_dir.join("cvchg-run-1700000001.csv");
    fs::write(&empty_csv, format!("{}{}", header, init)).unwrap();
    // 含 1 条真实采样 + 匹配 size/mtime 的旧无版本 0 行毒缓存 → 必须保留
    let real_csv = env.log_dir.join("cvchg-run-1700000002.csv");
    fs::write(
        &real_csv,
        format!("{}{}1700000005.0,50,4000,2000,350,9000,8,2000,\n", header, init),
    )
    .unwrap();
    // 真实 gzip 空会话
    let plain = base.join("empty.csv");
    fs::write(&plain, format!("{}{}", header, init)).unwrap();
    let gz_out = Command::new("gzip")
        .args(["-9", "-c"])
        .arg(&plain)
        .output()
        .expect("gzip available");
    assert!(gz_out.status.success());
    let gz_empty = env.log_dir.join("cvchg-run-1700000003.csv.gz");
    fs::write(&gz_empty, &gz_out.stdout).unwrap();
    // 损坏不可读 gz
    let gz_bad = env.log_dir.join("cvchg-run-1700000004.csv.gz");
    fs::write(&gz_bad, b"not a gzip stream").unwrap();
    // 旧无版本毒缓存（声称 real_csv 0 行）
    let m = fs::metadata(&real_csv).unwrap();
    fs::write(
        env.csv_cache_file(),
        format!(
            "cvchg-run-1700000002.csv|{}|{}|0\ncvchg-run-1700000004.csv.gz|1|1|0\n",
            m.len(),
            m.mtime()
        ),
    )
    .unwrap();
    let (rc, out) = dispatch_webui(&env, &["csv_prune_empty".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(!empty_csv.exists(), "header+init only csv must be pruned");
    assert!(real_csv.is_file(), "csv with real sample must be preserved despite poison cache");
    assert!(!gz_empty.exists(), "empty gz must be pruned after realtime re-read");
    assert!(gz_bad.is_file(), "corrupt gz must be preserved");
    // 缓存升级为 #v3（旧无版本 0 行毒条目被重读刷新为真实 1 行摘要，损坏 gz 毒条目被丢弃）
    let cache = fs::read_to_string(env.csv_cache_file()).unwrap_or_default();
    assert!(cache.starts_with("#v3\n") || cache.is_empty(), "{}", cache);
    assert!(
        !cache.contains(&format!(
            "cvchg-run-1700000002.csv|{}|{}|0\n",
            m.len(),
            m.mtime()
        )) && cache.contains(&format!(
            "cvchg-run-1700000002.csv|{}|{}|1|",
            m.len(),
            m.mtime()
        )) && !cache.contains("cvchg-run-1700000004.csv.gz|"),
        "poison 0-row/corrupt entries must be dropped or refreshed to real #v3 summary: {}",
        cache
    );
    // 数据行计数口径
    assert_eq!(crate::webui::csv_data_rows(&format!("{}{}", header, init)), 0);
    assert_eq!(
        crate::webui::csv_data_rows(&format!(
            "{}{}1700000005.0,50,4000,2000,350,9000,8,2000,\n",
            header, init
        )),
        1
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4g_a09_n22_low_batt_key_restore_and_reset() {
    use crate::low_batt::{extract_policy_fragment, merge_policy_key, HoldRuntime, HoldStep};
    // 纯函数：只恢复目标键，保留系统后增无关键
    let backup = "<root><item name=\"oplus_diable_super_power_saving_mode\">false</item></root>";
    let current = "<root><item name=\"oplus_diable_super_power_saving_mode\">true</item><item name=\"keep_me\">1</item></root>";
    let frag = extract_policy_fragment(backup).unwrap();
    let merged = merge_policy_key(current, Some(&frag)).unwrap();
    assert!(merged.contains(">false</item>"), "{}", merged);
    assert!(merged.contains("keep_me"), "{}", merged);
    // absent：系统后增文件仅删目标键
    let merged_absent = merge_policy_key(current, None).unwrap();
    assert!(!merged_absent.contains("oplus_diable_super_power_saving_mode"), "{}", merged_absent);
    assert!(merged_absent.contains("keep_me"), "{}", merged_absent);
    // existed 但备份丢失 → 保留标记并失败
    {
        let (base, env) = make_temp_env("4g_a09_missing");
        fs::write(crate::low_batt::orig_state_file(&env), "existed\n").unwrap();
        fs::write(crate::low_batt::applied_file(&env), "").unwrap();
        let xml = base.join("policy.xml");
        assert!(!crate::low_batt::native_restore(&env, &xml));
        assert!(crate::low_batt::orig_state_file(&env).is_file());
        assert!(crate::low_batt::applied_file(&env).is_file());
        let _ = fs::remove_dir_all(&base);
    }
    // 目标被目录顶替 → 立即失败（不吞 EISDIR）
    {
        let (base, env) = make_temp_env("4g_a09_dir");
        fs::write(crate::low_batt::backup_file(&env), backup).unwrap();
        fs::write(crate::low_batt::orig_state_file(&env), "existed\n").unwrap();
        let xml_dir = base.join("xml_is_dir");
        fs::create_dir_all(&xml_dir).unwrap();
        assert!(!crate::low_batt::native_restore(&env, &xml_dir));
        assert!(crate::low_batt::backup_file(&env).is_file());
        assert!(crate::low_batt::orig_state_file(&env).is_file());
        let _ = fs::remove_dir_all(&base);
    }
    // absent + 系统新建含无关键 XML → 仅删目标键保留文件
    {
        let (base, env) = make_temp_env("4g_a09_absent");
        fs::write(crate::low_batt::orig_state_file(&env), "absent\n").unwrap();
        let xml = base.join("policy.xml");
        fs::write(&xml, current).unwrap();
        assert!(crate::low_batt::native_restore(&env, &xml));
        let after = fs::read_to_string(&xml).unwrap();
        assert!(!after.contains("oplus_diable_super_power_saving_mode"), "{}", after);
        assert!(after.contains("keep_me"), "{}", after);
        let _ = fs::remove_dir_all(&base);
    }
    // N22：直接改 conf 关闭（不走 WebUI）→ 退出前必先 dumpsys battery reset
    {
        let (base, env) = make_temp_env("4g_n22");
        fs::write(&env.conf_path, "LOW_BATT_HOLD_ENABLE=0\n").unwrap();
        let args_log = base.join("dumpsys_args.txt");
        let ok_mock = base.join("dumpsys_ok.sh");
        write_exec_script(
            &ok_mock,
            &format!("#!/bin/sh\necho \"$@\" >> \"{}\"\nexit 0\n", args_log.display()),
        );
        fs::write(crate::low_batt::faked_marker(&env), "1\n").unwrap();
        let xml = base.join("policy.xml");
        let mut rt = HoldRuntime { faked: true, ..Default::default() };
        let step = crate::low_batt::step_hold_once(&env, &xml, &mut rt, &ok_mock);
        assert_eq!(step, HoldStep::Exit);
        assert!(!crate::low_batt::faked_marker(&env).exists());
        let logged = fs::read_to_string(&args_log).unwrap_or_default();
        assert!(logged.contains("battery reset"), "{}", logged);
        // 复位失败时不得退出且保留标记
        let bad_mock = base.join("dumpsys_bad.sh");
        write_exec_script(&bad_mock, "#!/bin/sh\nexit 1\n");
        fs::write(crate::low_batt::faked_marker(&env), "1\n").unwrap();
        let mut rt2 = HoldRuntime { faked: true, ..Default::default() };
        let step2 = crate::low_batt::step_hold_once(&env, &xml, &mut rt2, &bad_mock);
        assert!(matches!(step2, HoldStep::Continue(_)));
        assert!(crate::low_batt::faked_marker(&env).is_file());
        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn test_4g_n31_rules_read_failure_preserves_and_clear_verify() {
    let (base, env) = make_temp_env("4g_n31");
    // 规则路径被目录顶替 → 读取异常（root/nobody 一致）
    let touch_rules = env.mod_dir.join("touch_rules.conf");
    let _ = fs::remove_file(&touch_rules);
    fs::create_dir_all(touch_rules.join("inner")).unwrap();
    fs::write(touch_rules.join("inner/keep"), b"ORIGINAL").unwrap();
    for args in [
        vec!["touch_rules", "add", "com.example.a", "360"],
        vec!["touch_rules", "del", "com.example.a"],
    ] {
        let (rc, out) = dispatch_webui(
            &env,
            &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        );
        assert_eq!(rc, 1, "{}", out);
        assert!(out.contains("CODE=read_failed"), "{}", out);
    }
    assert_eq!(
        fs::read(touch_rules.join("inner/keep")).unwrap(),
        b"ORIGINAL",
        "existing rule bytes must not be overwritten"
    );
    let app_rules = env.mod_dir.join("app_charge_rules.conf");
    let _ = fs::remove_file(&app_rules);
    fs::create_dir_all(app_rules.join("inner")).unwrap();
    fs::write(app_rules.join("inner/keep"), b"ORIGINAL").unwrap();
    for args in [
        vec!["app_charge_rules", "add", "com.example.a", "cap"],
        vec!["app_charge_rules", "del", "com.example.a"],
    ] {
        let (rc, out) = dispatch_webui(
            &env,
            &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        );
        assert_eq!(rc, 1, "{}", out);
        assert!(out.contains("CODE=read_failed"), "{}", out);
    }
    let (rc, out) = dispatch_webui(&env, &["app_charge_rules".into(), "clear".into()]);
    assert_eq!(rc, 1, "{}", out);
    assert!(out.contains("CODE=write_failed"), "{}", out);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4g_b01_uv_missing_node_and_rollback_codes() {
    use crate::units::CellSeries;
    // 缺截止节点：启用强制截止 → false；不强制截止 → true
    {
        let (base, env) = make_temp_env("4g_b01_term");
        let _ = fs::remove_dir_all(env.vot_dir.join("GAUGE_TERM_VOLTAGE"));
        assert!(!crate::service::sync_shutdown_voltage_with_opts(
            &env,
            1,
            2800,
            2800,
            1,
            CellSeries::S2,
            true
        ));
        assert!(crate::service::sync_shutdown_voltage_with_opts(
            &env,
            1,
            2800,
            2800,
            0,
            CellSeries::S2,
            true
        ));
        let _ = fs::remove_dir_all(&base);
    }
    // 请求开启但连关机电压节点都没有 → 失败
    {
        let (base, env) = make_temp_env("4g_b01_no_shutdown");
        let _ = fs::remove_dir_all(env.vot_dir.join("GAUGE_SHUTDOWN_VOLTAGE"));
        assert!(!crate::service::sync_shutdown_voltage_with_opts(
            &env,
            1,
            2800,
2800,
            0,
            CellSeries::S2,
            true
        ));
        let _ = fs::remove_dir_all(&base);
    }
    // 回读不符 → 回滚成功 → sync_failed（old enable=0 无节点可写，回滚视为成功）
    {
        let (base, env) = make_temp_env("4g_b01_rollback_ok");
        fs::write(&env.conf_path, "SHUTDOWN_ENABLE=0\nSHUTDOWN_TERM_ENABLE=0\n").unwrap();
        let _ = fs::remove_dir_all(env.vot_dir.join("GAUGE_SHUTDOWN_VOLTAGE"));
        let (rc, out) = dispatch_webui(
            &env,
            &[
                "set_conf".into(),
                "SHUTDOWN_ENABLE=1".into(),
                "GAUGE_SHUTDOWN_VOLTAGE=2800".into(),
            ],
        );
        assert_eq!(rc, 1, "{}", out);
        assert!(out.contains("CODE=sync_failed"), "{}", out);
        let _ = fs::remove_dir_all(&base);
    }
    // 回滚自身也失败 → sync_rollback_failed
    {
        let (base, env) = make_temp_env("4g_b01_rollback_fail");
        fs::write(&env.conf_path, "SHUTDOWN_ENABLE=1\nSHUTDOWN_TERM_ENABLE=0\n").unwrap();
        let _ = fs::remove_dir_all(env.vot_dir.join("GAUGE_SHUTDOWN_VOLTAGE"));
        let (rc, out) = dispatch_webui(
            &env,
            &[
                "set_conf".into(),
                "SHUTDOWN_ENABLE=0".into(),
                "UV_FORCE=1".into(),
            ],
        );
        assert_eq!(rc, 1, "{}", out);
        assert!(out.contains("CODE=sync_rollback_failed"), "{}", out);
        assert!(out.contains("DETAIL=shutdown_voltage_rollback_unconfirmed"), "{}", out);
        let _ = fs::remove_dir_all(&base);
    }
    // 生效电压来源
    {
        let (base, env) = make_temp_env("4g_b01_src");
        let sd = env.vot_dir.join("GAUGE_SHUTDOWN_VOLTAGE");
        fs::write(
            sd.join("status"),
            "GAUGE_SHUTDOWN_VOLTAGE: effective=DEBUG_FORCE_CLIENT type=MIN v=2900\n",
        )
        .unwrap();
        let (_rc, st) = dispatch_webui(&env, &["status".into()]);
        assert!(st.contains("EFF_SHUTDOWN_VOLTAGE_SRC=votable\n"), "{}", st);
        assert!(st.contains("EFF_GAUGE_TERM_VOLTAGE_SRC=config_fallback\n"), "{}", st);
        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn test_4g_b03_watchdog_rc42_clears_window_and_remain() {
    use crate::service::watchdog_window;
    use crate::webui::decide_run_mode;
    let mut v = Vec::new();
    assert_eq!(watchdog_window(&mut v, 100, 1), (1, false));
    assert_eq!(watchdog_window(&mut v, 200, 1), (2, false));
    assert_eq!(watchdog_window(&mut v, 300, 42), (0, false));
    assert!(v.is_empty(), "rc==42 must clear the crash window");
    assert_eq!(watchdog_window(&mut v, 400, 1), (1, false));
    let mut v2 = Vec::new();
    watchdog_window(&mut v2, 100, 1);
    watchdog_window(&mut v2, 200, 1);
    assert_eq!(watchdog_window(&mut v2, 300, 1), (3, true));
    let (m, r) = decide_run_mode(1, "engaged", 1, 123, 1, 0);
    assert_eq!(m, "watchdog");
    assert!(r.contains("冷却期内已交还原厂充电"), "{}", r);
    assert!(r.contains("（剩余 123s）"), "{}", r);
    let (base, env) = make_temp_env("4g_b03");
    let now_s = (crate::sys::now_ms() / 1000) as i64;
    fs::write(
        env.log_dir.join(".watchdog"),
        format!(
            "tripped_at={}\nrc=1\nstreak=3\ncooldown=300\nuntil_mono={}\n",
            now_s - 10,
            now_s + 300
        ),
    )
    .unwrap();
    let (_rc, st) = dispatch_webui(&env, &["status".into()]);
    let remain: u64 = st
        .lines()
        .find_map(|l| l.strip_prefix("WATCHDOG_COOLDOWN_REMAIN_SEC="))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    assert!((280..=300).contains(&remain), "remain={} st={}", remain, st);
    assert!(st.contains("RUN_MODE=watchdog\n"), "{}", st);
    assert!(st.contains("已交还原厂充电"), "{}", st);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4g_b04_fg_ttl_timeout_and_recovery() {
    let (base, env) = make_temp_env("4g_b04");
    fs::create_dir_all(&env.log_dir).unwrap();
    // ① 查询卡死超时：kill+wait 回收，不更新 LAST_OK_MONO_MS
    let hang = base.join("dumpsys_hang.sh");
    write_exec_script(&hang, "#!/bin/sh\nsleep 10\necho never\n");
    let t0 = std::time::Instant::now();
    assert!(crate::touch::fg_pkg_query_with_bin(&env, &hang, 200).is_none());
    assert!(t0.elapsed().as_secs() < 3, "timeout must abort hung query");
    assert!(!env.log_dir.join(".touch_fg.ok").exists());
    // ② 正常识别
    let ok = base.join("dumpsys_ok.sh");
    write_exec_script(
        &ok,
        "#!/bin/sh\necho 'ResumedActivity: ActivityRecord{123 u0 com.example.game/.MainActivity t1}'\n",
    );
    assert_eq!(
        crate::touch::fg_pkg_query_with_bin(&env, &ok, 2000).as_deref(),
        Some("com.example.game")
    );
    assert!(env.log_dir.join(".touch_fg.ok").is_file());
    assert_eq!(
        crate::touch::fg_pkg_fresh(&env, crate::touch::FG_TTL_MS).as_deref(),
        Some("com.example.game")
    );
    // ③ TTL 过期 → 按无命中回退并清缓存
    let stale = crate::sys::now_ms() as i64 - 16_000;
    fs::write(env.log_dir.join(".touch_fg.ok"), format!("{}\n", stale)).unwrap();
    assert!(crate::touch::fg_pkg_fresh(&env, crate::touch::FG_TTL_MS).is_none());
    assert!(crate::touch::fg_pkg(&env).is_none());
    // ④ 连续失败达到阈值清缓存
    assert_eq!(
        crate::touch::fg_pkg_query_with_bin(&env, &ok, 2000).as_deref(),
        Some("com.example.game")
    );
    let bad = base.join("dumpsys_bad.sh");
    write_exec_script(&bad, "#!/bin/sh\nexit 1\n");
    for _ in 0..3 {
        assert!(crate::touch::fg_pkg_query_with_bin(&env, &bad, 2000).is_none());
    }
    assert!(crate::touch::fg_pkg(&env).is_none());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_4g_b08_b09_term_coeff_ranges_sources_and_retry() {
    let (base, env) = make_temp_env("4g_b08");
    fs::write(env.batt_dir.join("battery_soh"), "100\n").unwrap();
    fs::write(env.batt_dir.join("battery_fcc"), "6000\n").unwrap();
    fs::write(env.batt_dir.join("battery_type"), "battery\n").unwrap();
    let tp = env
        .dt_root
        .join("soc/oplus,mms_gauge/battery/deep_spec,term_coeff");
    fs::create_dir_all(tp.parent().unwrap()).unwrap();
    // 负 FCC 系数 + 正 SOH 系数（封顶态）：区间两端必须按数值升序
    fs::write(&tp, te_bytes(&[(3_100_000, -200, 5)])).unwrap();
    fs::write(&env.boot_id_file, "bootN\n").unwrap();
    let out = batt_status(&env);
    let num = |key: &str| -> Option<i64> {
        out.lines()
            .find_map(|l| l.strip_prefix(&format!("{}=", key)))
            .and_then(|v| v.parse().ok())
    };
    let (rmin, rmax) = (num("BATT_RAW_FCC_MIN").unwrap(), num("BATT_RAW_FCC_MAX").unwrap());
    assert!(rmin <= rmax, "negative coeff must not invert range: {} {}", rmin, rmax);
    let (dmin, dmax) = (
        num("BATT_FCC_DELTA_MIN").unwrap(),
        num("BATT_FCC_DELTA_MAX").unwrap(),
    );
    assert!(dmin <= dmax, "delta range must be ordered: {} {}", dmin, dmax);
    assert_eq!((rmin, rmax), (6192, 6200));
    // 零系数
    fs::write(&tp, te_bytes(&[(3_100_000, 0, 0)])).unwrap();
    fs::write(&env.boot_id_file, "bootZ\n").unwrap();
    let out0 = batt_status(&env);
    assert!(out0.contains("BATT_RAW_FCC=6000\n"), "{}", out0);
    assert!(out0.contains("BATT_FCC_DELTA_MIN=0\n"), "{}", out0);
    assert!(out0.contains("BATT_FCC_DELTA_MAX=0\n"), "{}", out0);
    // 截止电压来源四值
    assert!(out0.contains("BATT_TERM_VBAT_SRC=default_3100\n"), "{}", out0);
    let gtv = env.vot_dir.join("GAUGE_TERM_VOLTAGE");
    fs::write(
        gtv.join("status"),
        "GAUGE_TERM_VOLTAGE: effective=DEBUG_FORCE_CLIENT type=Max v=2800\n",
    )
    .unwrap();
    let o1 = batt_status(&env);
    assert!(o1.contains("BATT_TERM_VBAT_SRC=votable\n"), "{}", o1);
    fs::write(gtv.join("status"), "GAUGE_TERM_VOLTAGE: effective=0\n").unwrap();
    fs::write(gtv.join("force_active"), "1\n").unwrap();
    fs::write(gtv.join("force_val"), "2900\n").unwrap();
    let o2 = batt_status(&env);
    assert!(o2.contains("BATT_TERM_VBAT_SRC=votable\n"), "{}", o2);
    fs::write(gtv.join("force_active"), "0\n").unwrap();
    let mut conf = fs::read_to_string(&env.conf_path).unwrap_or_default();
    conf.push_str("\nSHUTDOWN_ENABLE=1\nSHUTDOWN_TERM_ENABLE=1\nGAUGE_TERM_VOLTAGE=2850\n");
    fs::write(&env.conf_path, &conf).unwrap();
    let o3 = batt_status(&env);
    assert!(o3.contains("BATT_TERM_VBAT_SRC=config\n"), "{}", o3);
    // 关闭解容配置后回落 sysfs vbat_uv
    let mut conf_off = conf.clone();
    conf_off.push_str("\nSHUTDOWN_ENABLE=0\n");
    fs::write(&env.conf_path, &conf_off).unwrap();
    fs::write(env.batt_dir.join("vbat_uv"), "3000\n").unwrap();
    let o4 = batt_status(&env);
    assert!(o4.contains("BATT_TERM_VBAT_SRC=sysfs\n"), "{}", o4);
    // 恢复配置（后续表匹配用例不受影响）
    fs::write(&env.conf_path, &conf).unwrap();
    // 表匹配方式四值
    let g = env.dt_root.join("soc/oplus,mms_gauge");
    let _ = fs::remove_file(g.join("battery/deep_spec,term_coeff"));
    fs::create_dir_all(g.join("b1")).unwrap();
    fs::write(g.join("b1/deep_spec,term_coeff"), te_bytes(&[(3_100_000, 200, 3)])).unwrap();
    let o5 = batt_status(&env);
    assert!(o5.contains("BATT_TERM_TABLE_MATCH=single_fallback\n"), "{}", o5);
    fs::create_dir_all(g.join("b2")).unwrap();
    fs::write(g.join("b2/deep_spec,term_coeff"), te_bytes(&[(3_100_000, 200, 3)])).unwrap();
    let o6 = batt_status(&env);
    assert!(o6.contains("BATT_TERM_TABLE_MATCH=consensus_fallback\n"), "{}", o6);
    fs::write(g.join("b2/deep_spec,term_coeff"), te_bytes(&[(3_100_000, 250, 3)])).unwrap();
    let o7 = batt_status(&env);
    assert!(o7.contains("BATT_TERM_TABLE_MATCH=none\n"), "{}", o7);
    let _ = fs::remove_dir_all(&base);
    // B09：首次无 DT 表不落盘空缓存，稍后补齐可重探
    {
        let (base2, env2) = make_temp_env("4g_b09_retry");
        fs::write(env2.batt_dir.join("battery_soh"), "100\n").unwrap();
        fs::write(env2.batt_dir.join("battery_fcc"), "6000\n").unwrap();
        let out1 = batt_status(&env2);
        assert!(out1.contains("BATT_TERM_COEFF_OK=0\n"), "{}", out1);
        let cache = env2.log_dir.join(crate::batt_health::TERM_COEFF_CACHE_FILE);
        assert!(!cache.exists(), "empty table must not write permanent negative cache");
        let tp2 = env2
            .dt_root
            .join("soc/oplus,mms_gauge/battery/deep_spec,term_coeff");
        fs::create_dir_all(tp2.parent().unwrap()).unwrap();
        fs::write(&tp2, te_bytes(&[(3_100_000, 200, 3)])).unwrap();
        let out2 = batt_status(&env2);
        assert!(out2.contains("BATT_TERM_COEFF_OK=1\n"), "{}", out2);
        assert!(cache.exists(), "valid table must be cached");
        let _ = fs::remove_dir_all(&base2);
    }
}

#[test]
fn test_4g_b12_ko_abi_and_tfg_fresh_derating() {
    use crate::control::thresholds::TfgStat;
    let (base, env) = make_temp_env("4g_b12");
    // KO_ABI：缺失/空/0/负/非数字 → 空 + KO_TARGET_ABI=10
    for bad in ["", "0", "-1", "abc"] {
        fs::write(env.cvchg_param_dir.join("ko_abi"), format!("{}\n", bad)).unwrap();
        assert!(crate::sys::loaded_ko_abi(&env).is_none(), "ko_abi={}", bad);
        let (_rc, st) = dispatch_webui(&env, &["status".into()]);
        assert!(st.contains("KO_ABI=\n"), "{}", st);
        assert!(st.contains("KO_TARGET_ABI=10\n"), "{}", st);
    }
    let _ = fs::remove_file(env.cvchg_param_dir.join("ko_abi"));
    assert!(crate::sys::loaded_ko_abi(&env).is_none());
    fs::write(env.cvchg_param_dir.join("ko_abi"), "10\n").unwrap();
    assert_eq!(crate::sys::loaded_ko_abi(&env), Some(10));
    // TFG 新鲜度：序号冻结 16s → FRESH=0/DERATING=0；新样本恢复 → FRESH=1
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let mut obs = pd_obs(1000, 15, 5000, 350, 50);
    obs.tfg_stat = Some(TfgStat {
        ok: true,
        temp_01c: Temp01C(760),
        seq: 1,
    });
    let out = ctl.engine.step_tick(&obs);
    ctl.apply_tick_output(out);
    let snap = ctl.engine.state_snapshot();
    assert!(snap.tfg_fresh, "fresh seq must be detected");
    let st = fs::read_to_string(env.state_file()).unwrap();
    assert!(st.contains("TFG_FRESH=1\n"), "{}", st);
    let mut frozen = pd_obs(17_000, 15, 5000, 350, 50);
    frozen.tfg_stat = Some(TfgStat {
        ok: true,
        temp_01c: Temp01C(760),
        seq: 1,
    });
    let out = ctl.engine.step_tick(&frozen);
    ctl.apply_tick_output(out);
    let snap = ctl.engine.state_snapshot();
    assert!(!snap.tfg_fresh, "frozen seq >15s must be stale");
    assert!(!snap.tfg_derating);
    let st = fs::read_to_string(env.state_file()).unwrap();
    assert!(st.contains("TFG_FRESH=0\n"), "{}", st);
    assert!(st.contains("TFG_DERATING=0\n"), "{}", st);
    let mut recovered = pd_obs(18_000, 15, 5000, 350, 50);
    recovered.tfg_stat = Some(TfgStat {
        ok: true,
        temp_01c: Temp01C(760),
        seq: 2,
    });
    let _ = ctl.engine.step_tick(&recovered);
    assert!(ctl.engine.state_snapshot().tfg_fresh, "new seq must recover freshness");
    let _ = fs::remove_dir_all(&base);
}

// ============================================================================
// V3.4.0 Wave 1（W1-RUST-SHELL）：新名片 / 三态 KV / ui_prefs / 写回执
// ============================================================================

fn v340_kv(out: &str, key: &str) -> String {
    let pat = format!("{}=", key);
    out.lines()
        .find_map(|l| l.strip_prefix(&pat))
        .unwrap_or("")
        .to_string()
}

#[test]
fn test_v340_status_schema_meta_and_freshness() {
    let (base, env) = make_temp_env("v340_status_meta");
    let st = crate::webui::cmd_status(&env);
    assert!(st.contains("STATUS_SCHEMA_VER=2\n"), "{}", st);
    assert!(st.contains("MODULE_ID=menghua_tempo\n"), "{}", st);
    let epoch = v340_kv(&st, "SAMPLE_EPOCH_MS");
    assert!(
        epoch.len() >= 13 && epoch.bytes().all(|b| b.is_ascii_digit()),
        "epoch={}",
        epoch
    );
    assert_eq!(v340_kv(&st, "SAMPLE_FRESH"), "1");
    assert_eq!(v340_kv(&st, "OBS_CHARGE_CONTROLLING"), "0");
    assert_eq!(v340_kv(&st, "REQ_CHARGE_ENABLE"), "1");
    assert!(!v340_kv(&st, "REQ_MEDIA_VOL_STEPS").is_empty());
    assert!(!v340_kv(&st, "OBS_MEDIA_VOL_STEPS").is_empty());
    assert!(!v340_kv(&st, "REQ_SHUTDOWN_MV").is_empty());
    assert!(!v340_kv(&st, "OBS_SHUTDOWN_MV").is_empty());
    assert!(!v340_kv(&st, "REQ_ZRAM_ALGO").is_empty());
    assert!(st.contains("OBS_ZRAM_ALGO="), "{}", st);
    assert!(st.contains("OBS_ZRAM_ACTIVE="), "{}", st);

    fs::write(&env.content_file, "").unwrap();
    let st2 = crate::webui::cmd_status(&env);
    assert_eq!(v340_kv(&st2, "SAMPLE_FRESH"), "0");
    assert_eq!(v340_kv(&st2, "BATT_LOG_OK"), "0");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v340_ui_prefs_get_set_contract() {
    let (base, env) = make_temp_env("v340_ui_prefs");
    let p = env.log_dir.join(".ui_prefs.json");
    let _ = fs::remove_file(&p);

    let (rc, out) = dispatch_webui(&env, &["ui_prefs".into(), "get".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("EXISTS=0"), "{}", out);
    assert!(out.ends_with("---BEGIN---\n{}\n"), "{}", out);

    let (rc, out) = dispatch_webui(
        &env,
        &["ui_prefs".into(), "set".into(), "{\"theme\":\"dark\"}".into()],
    );
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("RESULT=ok"), "{}", out);

    let (rc, out) = dispatch_webui(&env, &["ui_prefs".into(), "get".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("EXISTS=1"), "{}", out);
    assert!(out.contains("{\"theme\":\"dark\"}"), "{}", out);

    for bad in ["", "[]", "{\"a\":1", "{}x", "{\"a\":1}\u{0}"] {
        let (rc, out) = dispatch_webui(&env, &["ui_prefs".into(), "set".into(), bad.into()]);
        assert_eq!(rc, 1, "bad={:?} out={}", bad, out);
        assert!(out.contains("CODE=invalid_json"), "{}", out);
    }
    let big = format!("{{\"a\":\"{}\"}}", "x".repeat(17000));
    let (rc, out) = dispatch_webui(&env, &["ui_prefs".into(), "set".into(), big]);
    assert_eq!(rc, 1);
    assert!(out.contains("CODE=invalid_json"), "{}", out);

    // 存在但读取异常（目录顶替）→ read_failed
    let _ = fs::remove_file(&p);
    fs::create_dir(&p).unwrap();
    let (rc, out) = dispatch_webui(&env, &["ui_prefs".into(), "get".into()]);
    assert_eq!(rc, 1, "{}", out);
    assert!(out.contains("CODE=read_failed"), "{}", out);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v340_write_receipt_fields() {
    let (base, env) = make_temp_env("v340_receipts");

    let (rc, out) = dispatch_webui(&env, &["set_conf".into(), "THERMAL_TARGET=440".into()]);
    assert_eq!(rc, 0, "{}", out);
    for key in ["APPLY_STAGE=", "NEED_REBOOT=", "NEED_REPLUG=", "ROLLED_BACK="] {
        assert!(out.contains(key), "missing {} in {}", key, out);
    }
    assert!(out.contains("REPLUG_REQUIRED="), "{}", out);
    assert_eq!(v340_kv(&out, "NEED_REBOOT"), "0", "{}", out);
    assert_eq!(v340_kv(&out, "ROLLED_BACK"), "0", "{}", out);
    assert_eq!(v340_kv(&out, "APPLY_STAGE"), "saved_and_applied", "{}", out);

    let (rc, out) = dispatch_webui(&env, &["reset_conf".into()]);
    assert_eq!(rc, 0, "{}", out);
    // 单测宿主无触控设备 → TOUCH_APPLY_OK=0 → 落盘成功但即时应用失败。
    let expect_stage = if v340_kv(&out, "TOUCH_APPLY_OK") == "0" {
        "saved_apply_failed"
    } else {
        "saved_pending_reboot"
    };
    assert_eq!(v340_kv(&out, "APPLY_STAGE"), expect_stage, "{}", out);
    assert_eq!(v340_kv(&out, "NEED_REBOOT"), "1", "{}", out);
    assert_eq!(v340_kv(&out, "ROLLED_BACK"), "0", "{}", out);

    let (rc, out) = dispatch_webui(&env, &["zram_lz4kds_disable".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert_eq!(v340_kv(&out, "APPLY_STAGE"), "saved_pending_reboot", "{}", out);
    assert_eq!(v340_kv(&out, "NEED_REBOOT"), "1", "{}", out);

    // 协议开关切换 + 插电 → NEED_REPLUG=1（收口为 saved_pending_replug 或更高优先级）
    fs::write(&env.usb_online_file, "1\n").unwrap();
    let (rc, out) = dispatch_webui(&env, &["set_conf".into(), "PPS_ENABLE=0".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert_eq!(v340_kv(&out, "NEED_REPLUG"), "1", "{}", out);
    assert_eq!(v340_kv(&out, "APPLY_STAGE"), "saved_pending_replug", "{}", out);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v340_default_conf_and_log_names_with_legacy_fallback() {
    let (base, mut env) = make_temp_env("v340_names");
    let md = env.mod_dir.clone();
    env.conf_path = md.join("menghua_tempo.conf");
    let _ = fs::remove_file(md.join("cvchg.conf"));

    // 仅旧名配置存在 → 读取回退旧名，写入落新名
    fs::write(md.join("menghua_ace5pro.conf"), "THERMAL_TARGET=440\n").unwrap();
    assert_eq!(env.conf_read_path(), md.join("menghua_ace5pro.conf"));
    let (cfg, _) = load_config_and_policy(&env);
    assert_eq!(cfg.thermal_target, 440);
    assert!(conf_update_keys(&env, &["THERMAL_TARGET=450".to_string()], false));
    assert!(md.join("menghua_tempo.conf").is_file());
    assert_eq!(env.conf_read_path(), md.join("menghua_tempo.conf"));

    // 日志名：仅旧日志存在 → 回退旧名；新日志出现后优先新名
    let logs = md.join("logs");
    let _ = fs::remove_file(logs.join("menghua_tempo.log"));
    fs::write(logs.join("menghua_ace5pro.log"), "x\n").unwrap();
    assert_eq!(env.log_file(), logs.join("menghua_ace5pro.log"));
    fs::write(logs.join("menghua_tempo.log"), "y\n").unwrap();
    assert_eq!(env.log_file(), logs.join("menghua_tempo.log"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v340_export_and_diag_bundle_names() {
    let (base, env) = make_temp_env("v340_names_export");
    fs::write(env.log_file(), "hello\n").unwrap();
    let (rc, out) = dispatch_webui(&env, &["export".into(), "log".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("menghua_tempo-"), "{}", out);

    let (rc, out) = dispatch_webui(&env, &["diag_bundle".into(), "dmesg=0".into()]);
    assert_eq!(rc, 0, "{}", out);
    let path = v340_kv(&out, "PATH");
    assert!(path.contains("menghua-tempo-diag-"), "{}", path);
    assert!(path.ends_with(".tar.gz"), "{}", path);

    // 包内应含 02_state/ui_prefs.json 与 04_config/<conf>
    fs::write(env.log_dir.join(".ui_prefs.json"), "{\"k\":1}").unwrap();
    let (rc, out) = dispatch_webui(&env, &["diag_bundle".into(), "dmesg=0".into()]);
    assert_eq!(rc, 0, "{}", out);
    let path2 = v340_kv(&out, "PATH");
    let listing = std::process::Command::new("tar")
        .args(["-tzf", &path2])
        .output()
        .expect("tar available");
    let names = String::from_utf8_lossy(&listing.stdout).into_owned();
    assert!(names.contains("02_state/ui_prefs.json"), "{}", names);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v340_preinit_metadata_roots_both_ids() {
    assert_eq!(crate::zram_lz4kds::METADATA_PREINIT_ROOTS.len(), 3);
    assert!(crate::zram_lz4kds::METADATA_PREINIT_ROOTS
        .iter()
        .all(|p| p.ends_with("/ksu/preinit/menghua_tempo")));
    assert_eq!(crate::zram_lz4kds::LEGACY_METADATA_PREINIT_ROOTS.len(), 3);
    assert!(crate::zram_lz4kds::LEGACY_METADATA_PREINIT_ROOTS
        .iter()
        .all(|p| p.ends_with("/ksu/preinit/menghua_ace5pro")));
}

#[test]
fn test_v340_conflict_legacy_predecessor_retired_vs_active() {
    let base = std::env::temp_dir().join(format!("v340_conflict_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let root = base.join("mods");
    let legacy = root.join("menghua_ace5pro");
    fs::create_dir_all(&legacy).unwrap();
    fs::write(
        legacy.join("module.prop"),
        "id=menghua_ace5pro\nname=梦华工具箱\nversion=3.3\n",
    )
    .unwrap();
    fs::write(
        legacy.join("service.sh"),
        "#!/system/bin/sh\necho 1 > /sys/module/cvchg/parameters/full_hook\n",
    )
    .unwrap();

    // 退役态（disable/remove）→ 视为本家已退役前身，跳过冲突
    fs::write(legacy.join("disable"), "").unwrap();
    let rep = crate::conflicts::scan_conflicts_at(&root, "menghua_tempo");
    assert!(
        rep.conflicts.iter().all(|c| c.id != "menghua_ace5pro"),
        "retired legacy must be skipped"
    );
    assert_eq!(rep.scanned_total, 0);

    // 启用态 → 同源旧版并存提示停用旧版
    fs::remove_file(legacy.join("disable")).unwrap();
    let rep = crate::conflicts::scan_conflicts_at(&root, "menghua_tempo");
    let c = rep
        .conflicts
        .iter()
        .find(|c| c.id == "menghua_ace5pro")
        .expect("legacy active conflict expected");
    assert!(c.reason.contains("同源旧版并存"), "{}", c.reason);
    assert!(c.domains.contains(&"charging"));

    // 自身 menghua_tempo 永远排除
    fs::create_dir_all(root.join("menghua_tempo")).unwrap();
    let rep = crate::conflicts::scan_conflicts_at(&root, "other_self");
    assert!(rep.conflicts.iter().all(|c| c.id != "menghua_tempo"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v340_install_apk_prefers_new_name() {
    let (base, env) = make_temp_env("v340_apk");
    let (rc, out) = crate::webui::cmd_install_apk(&env);
    assert_eq!(rc, 1);
    assert!(out.contains("CODE=no_apk"), "{}", out);

    let apk_dir = env.mod_dir.join("apk");
    fs::create_dir_all(&apk_dir).unwrap();
    fs::write(apk_dir.join("menghua_ace5pro_toolbox.apk"), b"PK").unwrap();
    let (rc, out) = crate::webui::cmd_install_apk(&env);
    assert_eq!(rc, 1);
    assert!(out.contains("CODE=install_failed"), "{}", out);

    fs::write(apk_dir.join("menghua_tempo.apk"), b"PK").unwrap();
    let (rc, out) = crate::webui::cmd_install_apk(&env);
    assert_eq!(rc, 1);
    assert!(out.contains("CODE=install_failed"), "{}", out);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v340_5c5_kmi_gate_fallback_and_ko_not_available() {
    let (base, env) = make_temp_env("v340_5c5_kmi");
    let _ = fs::remove_file(env.kmi_gate_file());

    // 1) 缺 .kmi_gate 时，cmd_status 走只读 detect_kmi_status 现算兜底（不再误报 unknown）
    let st_ok = crate::webui::cmd_status(&env);
    assert!(st_ok.contains("\nKMI_STATUS=ok\n"), "{}", st_ok);
    assert!(st_ok.contains("\nHOOK_FAIL_REASON=none\n"), "{}", st_ok);

    // SuSFS 伪装 uname 场景（无 .kmi_gate 也能现算检出）
    fs::write(&env.osrelease_file, "6.6.118-4k\n").unwrap();
    let st_spoof = crate::webui::cmd_status(&env);
    assert!(
        st_spoof.contains("\nKMI_STATUS=uname_spoof_suspect\n"),
        "{}",
        st_spoof
    );

    // osrelease 与 proc_version 均为空时才回落 unknown
    fs::write(&env.osrelease_file, "\n").unwrap();
    fs::write(&env.proc_version_file, "\n").unwrap();
    let st_unk = crate::webui::cmd_status(&env);
    assert!(st_unk.contains("\nKMI_STATUS=unknown\n"), "{}", st_unk);

    // 2) .kmi_gate 已落盘（如 CHARGE_ENABLE=0 开机或热开刷新）时优先读文件
    env.write_kmi_gate("ok", "ko_not_available");
    let st_gate = crate::webui::cmd_status(&env);
    assert!(st_gate.contains("\nKMI_STATUS=ok\n"), "{}", st_gate);
    assert!(
        st_gate.contains("\nHOOK_FAIL_REASON=ko_not_available\n"),
        "{}",
        st_gate
    );

    // 3) KoSelection::MajorMismatch / NoneAvailable 拆分为独立原因码 ko_not_available（区别于 nonstandard_kmi）
    let log_path = env.log_file();
    let r_major = crate::service::insmod_selected_ko(
        &env,
        &log_path,
        "6.12.1-android16-6-g123456789abc-4k",
        KoSelection::MajorMismatch {
            path: env.mod_dir.join("bin/cvchg.ko"),
            ko_ver: "6.6".into(),
            kernel_ver: "6.12".into(),
        },
    );
    assert_eq!(r_major, "ko_not_available");

    let r_none = crate::service::insmod_selected_ko(
        &env,
        &log_path,
        "6.12.1-android16-6-g123456789abc-4k",
        KoSelection::NoneAvailable {
            kmi: Some("6.12-android16-6-4k".into()),
        },
    );
    assert_eq!(r_none, "ko_not_available");

    let _ = fs::remove_dir_all(&base);
}

use std::path::Path;

// ============================================================================
// V3.4.0 Wave 2：跨三端预设 SSOT / 多 KMI / 多机型 DT 标定 / LZ4KDS 硬锁单测
// ============================================================================

fn w2_repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn w2_quoted_list(body: &str) -> Vec<String> {
    body.split('"')
        .skip(1)
        .step_by(2)
        .map(|s| s.to_string())
        .collect()
}

fn w2_between<'a>(s: &'a str, start: &str, end: &str) -> &'a str {
    let i = s.find(start).unwrap_or_else(|| panic!("missing marker {}", start));
    let rest = &s[i + start.len()..];
    let j = rest.find(end).unwrap_or_else(|| panic!("missing end {}", end));
    &rest[..j]
}

/// 解析 APK `ShellState.java` 的 (PRESET_IDS, PRESET_FIELDS, PRESET_VALUES)。
fn w2_parse_java_presets(src: &str) -> (Vec<String>, Vec<String>, Vec<Vec<i64>>) {
    let ids = w2_quoted_list(w2_between(src, "PRESET_IDS = {", "};"));
    let fields = w2_quoted_list(w2_between(src, "PRESET_FIELDS = {", "};"));
    let vals_body = w2_between(src, "PRESET_VALUES = {", "};");
    let mut rows = Vec::new();
    for line in vals_body.lines() {
        let t = line.trim();
        if !t.starts_with('{') {
            continue;
        }
        let inner = t
            .trim_start_matches('{')
            .trim_end_matches(['}', ',']);
        let row: Vec<i64> = inner
            .split(',')
            .filter_map(|x| x.trim().parse::<i64>().ok())
            .collect();
        if !row.is_empty() {
            rows.push(row);
        }
    }
    (ids, fields, rows)
}

type W2Preset = (String, Vec<(String, i64)>);

/// 解析 WebUI `presets.js` 的 (PRESET_FIELDS, [(id, [(field, value)])])。
fn w2_parse_js_presets(src: &str) -> (Vec<String>, Vec<W2Preset>) {
    let fields = w2_quoted_list(w2_between(src, "PRESET_FIELDS = [", "];"));
    let body = w2_between(src, "PRESETS = [", "\n];");
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(i) = rest.find("id: \"") {
        let after = &rest[i + 5..];
        let id_end = after.find('"').expect("preset id end");
        let id = after[..id_end].to_string();
        let vstart = after.find("values: {").expect("values block");
        let vrest = &after[vstart + "values: {".len()..];
        let vend = vrest.find('}').expect("values end");
        let mut pairs = Vec::new();
        for part in vrest[..vend].split(',') {
            if let Some((k, v)) = part.split_once(':') {
                let key = k.trim().trim_matches('"').to_string();
                let val: i64 = v.trim().parse().expect("preset value int");
                pairs.push((key, val));
            }
        }
        out.push((id, pairs));
        rest = &vrest[vend..];
    }
    (fields, out)
}

#[test]
fn test_v340_w2_cross_stack_preset_ssot() {
    let root = w2_repo_root();
    let java_src =
        fs::read_to_string(root.join("apk/src/com/menghua/tempo/ShellState.java")).unwrap();
    let js_src = fs::read_to_string(root.join("webroot-src/js/presets.js")).unwrap();

    let (j_ids, j_fields, j_vals) = w2_parse_java_presets(&java_src);
    let (js_fields, js_presets) = w2_parse_js_presets(&js_src);

    assert_eq!(j_ids, vec!["daily", "turbo", "gentle", "gaming"]);
    assert_eq!(j_fields.len(), 10, "Java PRESET_FIELDS 必须为 10 字段");
    assert_eq!(js_fields, j_fields, "Java / JS 预设字段名与顺序必须一致");
    assert_eq!(js_presets.len(), 4, "JS 必须为 4 档预设");
    assert_eq!(j_vals.len(), 4, "Java PRESET_VALUES 必须为 4 行");

    for (idx, (id, pairs)) in js_presets.iter().enumerate() {
        assert_eq!(*id, j_ids[idx], "预设 id 顺序必须一致");
        assert_eq!(pairs.len(), 10, "{} 预设必须为 10 字段", id);
        for (fi, (fname, fval)) in pairs.iter().enumerate() {
            assert_eq!(fname, &j_fields[fi], "{} 字段名顺序不一致", id);
            assert_eq!(*fval, j_vals[idx][fi], "{} / {} 取值两端不一致", id, fname);
        }
    }

    // 每组预设喂入 Rust Config：解析后逐字段零裁剪 + validate_for(op13_baseline) 合法
    let base_policy = DevicePolicy::op13_baseline();
    for (idx, (id, pairs)) in js_presets.iter().enumerate() {
        let mut txt = String::new();
        for (k, v) in pairs {
            txt.push_str(&format!("{}={}\n", k, v));
        }
        let cfg = Config::parse_str_for(&txt, &base_policy);
        let got = [
            cfg.thermal_target,
            cfg.derate_floor_ma,
            cfg.ufcs_cap_max,
            cfg.pps_cap_max,
            cfg.svooc_cap_max,
            cfg.ramp_coarse_ma,
            cfg.ramp_coarse_below_pct,
            i64::from(cfg.bright_screen_cap_enable),
            cfg.bright_screen_cap_max,
            cfg.screen_off_cap_max,
        ];
        assert_eq!(
            got.as_slice(),
            j_vals[idx].as_slice(),
            "{} 预设经 Rust Config 解析后被裁剪/改写",
            id
        );
        assert!(
            cfg.validate_for(&base_policy).is_ok(),
            "{} 预设必须零裁剪合法通过 validate_for",
            id
        );
    }
}

#[test]
fn test_v340_w2_lz4kds_locked_to_pkr110_only() {
    use crate::device::is_pkr110_model;
    use crate::zram_lz4kds::{check_preinit_gate, collect_gate_context};

    // 1) 机型判定正反例
    for m in ["PKR110", "PKR110-11", "PKR110_11", "OP60EBL1", "OnePlus Ace 5 Pro", "pkr110"] {
        assert!(is_pkr110_model(m), "model={} 应识别为 PKR110", m);
    }
    for m in ["PKR1100", "PKR110A", "PJZ110", "PLR110", "CPH2653", "", "UNKNOWN"] {
        assert!(!is_pkr110_model(m), "model={} 不得识别为 PKR110", m);
    }

    // 2) 门禁：即便内核 6.6.118-android15-8-4k 且 CRC 全匹配，外机也必须被第 1 道门拒绝
    let ok = zram_lz4kds_gate_ok();
    for m in ["PKR110", "PKR110_11", "PKR110-CN", "OP60EBL1", "OnePlus Ace 5 Pro"] {
        let mut c = ok.clone();
        c.device_model = m.to_string();
        assert_eq!(check_preinit_gate(&c), Ok(()), "model={} 应放行", m);
    }
    for m in ["PJZ110", "PLR110", "CPH2653", "PLK110", "UNKNOWN", "", "PKR1100", "PKR110A"] {
        let mut c = ok.clone();
        c.device_model = m.to_string();
        assert_eq!(
            check_preinit_gate(&c),
            Err("unsupported_device_model".to_string()),
            "model={} 必须被硬锁拒绝",
            m
        );
    }

    // 3) 真机采集路径：collect_gate_context 通过 get_device_model 取机型；status 输出供前端隐藏
    let (base, env) = make_temp_env("w2_gate_ctx");
    fs::write(env.device_model_cache_file(), "hw1:PJZ110\n").unwrap();
    let status = crate::zram::detect_lz4kds(&env);
    let ctx = collect_gate_context(&env, &status);
    assert_eq!(ctx.device_model, "PJZ110");
    assert_eq!(
        check_preinit_gate(&ctx),
        Err("unsupported_device_model".to_string())
    );
    let (rc, st) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    assert!(
        st.contains("ZRAM_LZ4KDS_BUILTIN_SUPPORTED=0\n"),
        "status 必须输出 SUPPORTED=0: {}",
        st
    );
    assert!(
        st.contains("ZRAM_LZ4KDS_BUILTIN_BLOCK_REASON=unsupported_device_model\n"),
        "status 必须输出 BLOCK_REASON=unsupported_device_model: {}",
        st
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v340_w2_dt_runtime_policy_non_pkr110_vs_pkr110_deep() {
    use crate::device::{is_pkr110_model, probe_dt_chg_cal, DevicePolicy};

    let (base, env) = make_temp_env("w2_dt_runtime");
    // 夹具外真实欧加机型码（不命中 test_fixtures 的静态档案）
    fs::write(env.device_model_cache_file(), "hw1:PLR110\n").unwrap();
    // 1S 拓扑（走 qcom,vbatt_num 回退路径）
    f3_write_be32(
        &env.dt_root
            .join("soc/pmic-glink/qcom,battery_charger/qcom,vbatt_num"),
        1,
    );
    f3_write_be32(
        &env.dt_root
            .join("soc/oplus,ufcs_charge/oplus,ufcs_full_normal_sw_vbat"),
        4500,
    );
    f3_write_be32(
        &env.dt_root
            .join("soc/oplus,pps_charge/oplus,curr_max_ma"),
        5000,
    );
    f3_write_be32(
        &env.dt_root
            .join("soc/oplus,ufcs_charge/oplus,curr_max_ma"),
        8000,
    );
    f3_write_be32(
        &env.dt_root
            .join("soc/oplus,wired/oplus_spec,vbus_ov_thr_mv"),
        10500,
    );
    // pps_charge_third_strategy 5 元组：[x, vbat, y, z, w] → 倒数第 4 位（索引 1）= last_vbat 4460
    let strat = env.dt_root.join(
        "soc/oplus,pps_charge/pps_charge_third_strategy/strategy_soc_range_min/strategy_temp_normal_high",
    );
    fs::create_dir_all(strat.parent().unwrap()).unwrap();
    let mut buf = Vec::new();
    for v in [0u32, 4460, 0, 0, 0] {
        buf.extend_from_slice(&v.to_be_bytes());
    }
    fs::write(&strat, buf).unwrap();

    let pol = DevicePolicy::resolve(&env, 0);
    assert!(!is_pkr110_model(&pol.model));
    assert_eq!(pol.cell_series.as_u8(), 1);
    assert_eq!(pol.cell_series_source, "dt");
    assert_eq!(pol.fv_default, CellMv(4500));
    assert_eq!(pol.ufcs_cap_max, BusMa(8000));
    assert_eq!(pol.pps_cap_max, BusMa(5000));
    assert_eq!(pol.vbus_ov_thr_mv, 10500);
    assert_eq!(pol.pps_no_ladder_clamp, CellMv(4460));
    assert!(
        pol.profile_label.starts_with("auto (dt"),
        "profile_label={}",
        pol.profile_label
    );
    assert!(pol.is_valid_voltage_hierarchy());

    let cal = probe_dt_chg_cal(&env);
    assert_eq!(cal.ufcs_sw_vbat, Some(4500));
    assert_eq!(cal.pps_third_nh_vbat, Some(4460));
    assert_eq!(cal.ufcs_curr_max_ma, Some(8000));
    assert_eq!(cal.pps_curr_max_ma, Some(5000));
    assert_eq!(cal.vbus_ov_thr_mv, Some(10500));

    let (rc, st) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    assert!(st.contains("DEVICE_TIER=oplus_universal\n"), "{}", st);

    // 2) 同一 DT 下 PKR110 仍走旗舰深度分支：DTBO_PPS_5A 动态上限 + 13700 UFCS + 白名单兜底
    fs::write(env.device_model_cache_file(), "hw1:PKR110\n").unwrap();
    fs::write(env.log_dir.join(".dtbo_caps"), "DTBO_PPS_5A=1\nDTBO_PPS_MA=5000\n").unwrap();
    let pkr = DevicePolicy::resolve(&env, 0);
    assert!(is_pkr110_model(&pkr.model));
    assert_eq!(pkr.profile_label, "PKR110 (calibrated)");
    assert_eq!(pkr.ufcs_cap_max, BusMa(13700));
    assert_eq!(pkr.pps_cap_max, BusMa(5000));
    assert!(!pkr.pps_55w_unlockable, "5A DTBO 不得触发 55W 解锁");
    let (rc2, st2) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc2, 0);
    assert!(st2.contains("DEVICE_TIER=flagship_pkr110\n"), "{}", st2);

    // 3) 39 列 battery_log 缺 BATT_FCC：battery_fcc -> charge_full -> real_fcc 回退
    let (base2, env2) = make_temp_env("w2_fcc_fallback");
    fs::write(
        env2.head_file.clone(),
        ",batt_temp,shell_temp,vbat_mv,vbat_min_mv,ibat_ma,batt_soc,ui_soc,wired_online,charge_type,notify_code,wired_ibus_ma,wired_vbus_mv,smooth_soc,led_on,fv_mv,fcc_ma,wired_icl_ma,mmi_chg,batt_soh,batt_rm\n",
    )
    .unwrap();
    fs::write(
        env2.content_file.clone(),
        ",385,372,4420,4418,-6800,62,64,1,15,0,3400,10800,64,1,4560,6000,3000,1,98,3800\n",
    )
    .unwrap();
    fs::write(env2.batt_dir.join("battery_fcc"), "5000\n").unwrap();
    let (_, s1) = dispatch_webui(&env2, &["status".into()]);
    assert!(s1.contains("BATT_FCC=5000\n"), "{}", s1);
    fs::remove_file(env2.batt_dir.join("battery_fcc")).unwrap();
    fs::write(env2.ps_batt_dir.join("charge_full"), "4800000\n").unwrap();
    let (_, s2) = dispatch_webui(&env2, &["status".into()]);
    assert!(s2.contains("BATT_FCC=4800\n"), "{}", s2);

    let _ = fs::remove_dir_all(&base);
    let _ = fs::remove_dir_all(&base2);
}

fn w2_python(
    args: &[&str],
    cwd: Option<&Path>,
    envs: &[(&str, &str)],
) -> Option<std::process::Output> {
    let mut cmd = Command::new("python3");
    cmd.args(args);
    if let Some(d) = cwd {
        cmd.current_dir(d);
    }
    for (k, v) in envs {
        cmd.env(k, v);
    }
    cmd.output().ok()
}

/// 从 release.yml 抽取 `Build module ZIP` 步的内联 python heredoc（按 YAML 缩进去缩进）。
fn w2_extract_zip_script(yml: &str) -> String {
    let step = yml
        .find("name: Build module ZIP")
        .expect("release.yml 缺少 Build module ZIP 步骤");
    let rest = &yml[step..];
    let h = rest
        .find("python3 - <<'PY'\n")
        .expect("Build module ZIP 缺少 python heredoc");
    let after = &rest[h + "python3 - <<'PY'\n".len()..];
    let end = after.find("\n          PY\n").expect("python heredoc 未闭合");
    after[..end]
        .lines()
        .map(|l| l.strip_prefix("          ").unwrap_or(l))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn test_v340_w2_verify_ko_elf_multikmi_args_and_release_zip_dry_run() {
    let root = w2_repo_root();
    let yml = fs::read_to_string(root.join(".github/workflows/release.yml")).unwrap();
    let yaml_mod = fs::read_to_string(root.join("module.yaml")).unwrap();

    // ---- 静态契约 ----
    assert!(yml.contains("out_name = 'menghua-tempo-%s.zip' % version"));
    assert!(!yml.contains("menghua-tempo-ace5pro"), "ZIP 名仍带 ace5pro");
    assert!(!yml.contains("｜一加 Ace 5 Pro"), "Release 标题仍带机型后缀");
    assert!(yml.contains("name: cvchg-ko-${{ matrix.kmi }}"), "artifact 必须 cvchg-ko- 前缀");
    assert!(yml.contains("pattern: cvchg-ko-*"), "build 必须按 cvchg-ko-* 下载");
    assert!(yml.contains("ko-zram-lz4kds-pkr110"), "ZRAM artifact 名必须保留");
    assert!(yml.contains("PROD_KMIS = ('6.6-android15-8-4k', '6.12-android16-6-4k', '6.12-android16-5-4k')"));
    assert!(yml.contains("'6.1-android14-11-4k', '6.18-android17-5-4k',"));
    assert!(yaml_mod.contains("assetPattern: \"menghua-tempo-*.zip\""), "module.yaml assetPattern 未更新");
    assert!(yml.contains("llvm-strip\" --strip-debug"), "缺少 llvm-strip --strip-debug");
    assert!(yml.contains("--skip-pac-note"), "缺少 --skip-pac-note 传递");

    // ---- Python 离线自检：py_compile + --help + --self-check ----
    let py = root.join("tools/verify_ko_elf.py");
    let tmp = std::env::temp_dir().join(format!("mht_w2_pyc_{}", std::process::id()));
    fs::create_dir_all(&tmp).unwrap();
    let pyc = tmp.join("verify_ko_elf.pyc");
    let compile = w2_python(
        &[
            "-c",
            "import py_compile,sys; py_compile.compile(sys.argv[1], cfile=sys.argv[2], doraise=True)",
            py.to_str().unwrap(),
            pyc.to_str().unwrap(),
        ],
        None,
        &[],
    );
    match compile {
        None => eprintln!("[skip] python3 不可用：跳过 verify_ko_elf.py 离线自检"),
        Some(out) => {
            assert!(
                out.status.success(),
                "py_compile 失败: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            let help = w2_python(&[py.to_str().unwrap(), "--help"], None, &[]).unwrap();
            let help_s = String::from_utf8_lossy(&help.stdout);
            assert!(help_s.contains("--skip-pac-note"), "{}", help_s);
            assert!(help_s.contains("--self-check"), "{}", help_s);
            let sc = w2_python(&[py.to_str().unwrap(), "--self-check"], None, &[]).unwrap();
            let sc_s = String::from_utf8_lossy(&sc.stdout);
            assert!(sc.status.success(), "self-check 失败: {}", String::from_utf8_lossy(&sc.stderr));
            assert!(sc_s.contains("SELFCHECK=ok"), "{}", sc_s);
        }
    }
    let _ = fs::remove_dir_all(&tmp);

    // ---- release.yml ZIP 白名单离线干跑 ----
    let script = w2_extract_zip_script(&yml);
    let script_path = std::env::temp_dir().join(format!("mht_w2_zip_{}.py", std::process::id()));
    fs::write(&script_path, &script).unwrap();

    let fx = std::env::temp_dir().join(format!("mht_w2_zipfx_{}", std::process::id()));
    let _ = fs::remove_dir_all(&fx);
    let mk = |rel: &str, body: &str| {
        let p = fx.join(rel);
        if let Some(par) = p.parent() {
            fs::create_dir_all(par).unwrap();
        }
        fs::write(&p, body).unwrap();
    };
    for rel in [
        "customize.sh", "action.sh", "service.sh", "post-fs-data.sh", "uninstall.sh",
        "menghua_tempo.conf", "README.md", "banner_custom.jpg", "LICENSE",
        "META-INF/com/google/android/update-binary", "META-INF/com/google/android/updater-script",
        "bin/menghua_tempo_webui.sh", "bin/menghua_ace5pro_webui.sh",
        "webroot/app.js", "webroot/style.css", "webroot/material.css",
        "apk/menghua-tempo-V3.4.0.apk",
        "_artifacts/core/menghua_core",
        "_artifacts/zram/oplus_bsp_hybridswap_zram_c17.ko",
        "_artifacts/zram/oplus_bsp_hybridswap_zram_c16.ko",
    ] {
        mk(rel, "x");
    }
    mk(
        "webroot/index.html",
        "<link href=\"style.css\"><link href=\"material.css\"><script src=\"app.js\"></script>",
    );
    mk("module.prop", "id=menghua_tempo\nversion=V3.4.0\nversionCode=30400\n");
    mk("apk/shell.prop", "versionName=2.5.3\nversionCode=20503\n");
    mk("touch/.keep", "");
    for kmi in [
        "6.6-android15-8-4k", "6.12-android16-6-4k", "6.12-android16-5-4k",
        "6.1-android14-11-4k", "6.18-android17-5-4k",
    ] {
        mk(&format!("_artifacts/ko/{}.ko", kmi), "KO");
    }
    let gh_out = fx.join("gh_output.txt");
    fs::write(&gh_out, "").unwrap();

    let gh_out_s = gh_out.to_str().unwrap().to_string();
    match w2_python(
        &[script_path.to_str().unwrap()],
        Some(&fx),
        &[("GITHUB_OUTPUT", gh_out_s.as_str())],
    ) {
        None => eprintln!("[skip] python3 不可用：跳过 release.yml ZIP 白名单干跑"),
        Some(out) => {
            assert!(
                out.status.success(),
                "ZIP 干跑失败:\n{}\n{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            let zip_name = "menghua-tempo-V3.4.0.zip";
            assert!(fx.join(zip_name).is_file(), "未生成 {}", zip_name);
            let gh = fs::read_to_string(&gh_out).unwrap();
            assert!(gh.contains(&format!("zip={}", zip_name)), "{}", gh);
            let listing = w2_python(
                &[
                    "-c",
                    "import zipfile,sys;z=zipfile.ZipFile(sys.argv[1]);print('\\n'.join('%s|%o'%(i.filename,(i.external_attr>>16)&0o7777) for i in z.infolist()))",
                    fx.join(zip_name).to_str().unwrap(),
                ],
                None,
                &[],
            )
            .unwrap();
            let ls = String::from_utf8_lossy(&listing.stdout);
            for kmi in [
                "6.6-android15-8-4k", "6.12-android16-6-4k", "6.12-android16-5-4k",
                "6.1-android14-11-4k", "6.18-android17-5-4k",
            ] {
                assert!(
                    ls.contains(&format!("bin/ko/{}.ko|644", kmi)),
                    "ZIP 缺少 bin/ko/{}.ko (0644):\n{}",
                    kmi,
                    ls
                );
            }
            assert!(ls.contains("bin/menghua_core|755"), "{}", ls);
            assert!(!ls.contains("preinit/"), "ZIP 不得包含 preinit/: {}", ls);
        }
    }
    let _ = fs::remove_file(&script_path);
    let _ = fs::remove_dir_all(&fx);
}

#[test]
fn test_v340_w2_display_oc_external_yield_and_lhbm_parse() {
    use crate::display_oc::{
        detect_external_oc_daemon_at, is_display_hbm_active_at, is_external_display_oc_name,
        parse_hbm_active,
    };

    // 1) 外部高刷模块/守护命名匹配（排除自身，不误杀系统常规进程）
    assert!(is_external_display_oc_name("vendor_display_oc"));
    assert!(is_external_display_oc_name("/data/adb/bin/panel_ltps"));
    assert!(is_external_display_oc_name("ltps_daemon"));
    assert!(!is_external_display_oc_name("menghua_core"));
    assert!(!is_external_display_oc_name("/data/adb/modules/menghua_tempo/bin/menghua_core"));
    assert!(!is_external_display_oc_name("surfaceflinger"));
    assert!(!is_external_display_oc_name(""));

    // 2) 离线目录探测：/sys/module 与 /proc 双通道 + 排除自身 PID / menghua_core
    let base = std::env::temp_dir().join(format!("mht_doc_ext_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let sys_mod = base.join("sys_module");
    let proc_dir = base.join("proc");
    fs::create_dir_all(&sys_mod).unwrap();
    fs::create_dir_all(proc_dir.join("100")).unwrap();
    fs::write(proc_dir.join("100/comm"), "menghua_core\n").unwrap();
    fs::write(
        proc_dir.join("100/cmdline"),
        b"/data/adb/modules/menghua_tempo/bin/menghua_core\0display-oc\0",
    )
    .unwrap();
    assert_eq!(detect_external_oc_daemon_at(&sys_mod, &proc_dir, 100), None);

    // 外部 LTPS 守护进程命中
    fs::create_dir_all(proc_dir.join("202")).unwrap();
    fs::write(proc_dir.join("202/comm"), "custom_ltps\n").unwrap();
    fs::write(proc_dir.join("202/cmdline"), b"/data/adb/custom_ltps\0").unwrap();
    assert_eq!(
        detect_external_oc_daemon_at(&sys_mod, &proc_dir, 100).as_deref(),
        Some("proc:custom_ltps")
    );
    // 若该 PID 是自身进程则忽略
    assert_eq!(detect_external_oc_daemon_at(&sys_mod, &proc_dir, 202), None);

    // 外部内核模块命中优先
    fs::create_dir_all(sys_mod.join("panel_display_oc")).unwrap();
    assert_eq!(
        detect_external_oc_daemon_at(&sys_mod, &proc_dir, 202).as_deref(),
        Some("ko:panel_display_oc")
    );

    // 3) 屏下指纹 LHBM 节点解析
    assert!(!parse_hbm_active(""));
    assert!(!parse_hbm_active("0\n"));
    assert!(parse_hbm_active("1\n"));
    assert!(parse_hbm_active("2"));
    let disp_dir = base.join("oplus_display");
    fs::create_dir_all(&disp_dir).unwrap();
    assert!(!is_display_hbm_active_at(&disp_dir));
    fs::write(disp_dir.join("hbm"), "0\n").unwrap();
    assert!(!is_display_hbm_active_at(&disp_dir));
    fs::write(disp_dir.join("hbm"), "1\n").unwrap();
    assert!(is_display_hbm_active_at(&disp_dir));
    fs::write(disp_dir.join("hbm"), "0\n").unwrap();
    fs::write(disp_dir.join("oplus_notify_hbm"), "1\n").unwrap();
    assert!(is_display_hbm_active_at(&disp_dir));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v340_webui_apk_install_uninstall_and_probe_pkg() {
    let (base, env) = make_temp_env("v340_apk_entry_ops");

    // 1) 无内置 APK 时 install_apk 明确返回 no_apk
    let (c_inst, out_inst) = crate::webui::dispatch_webui(&env, &["install_apk".to_string()]);
    assert_eq!(c_inst, 1);
    assert!(out_inst.contains("CODE=no_apk"), "out={}", out_inst);

    // 2) 宿主机未安装目标包时 uninstall_apk 幂等成功返回 RESULT=ok
    let (c_uninst, out_uninst) =
        crate::webui::dispatch_webui(&env, &["uninstall_apk".to_string()]);
    assert_eq!(c_uninst, 0);
    assert!(out_uninst.contains("RESULT=ok"), "out={}", out_uninst);

    // 3) probe 输出包含 PROBE_APK_PKG 与 PROBE_BUNDLED_APK=1（内置 menghua_tempo.apk 时）
    let apk_dir = env.mod_dir.join("apk");
    fs::create_dir_all(&apk_dir).unwrap();
    fs::write(apk_dir.join("menghua_tempo.apk"), b"dummy_apk").unwrap();
    fs::write(apk_dir.join("version"), "20503\n").unwrap();
    let (c_probe, out_probe) = crate::webui::dispatch_webui(&env, &["probe".to_string()]);
    assert_eq!(c_probe, 0);
    assert!(out_probe.contains("PROBE_BUNDLED_APK=1\n"), "out={}", out_probe);
    assert!(out_probe.contains("PROBE_BUNDLED_VER=20503\n"), "out={}", out_probe);
    assert!(out_probe.contains("PROBE_APK_PKG="), "out={}", out_probe);

    let _ = fs::remove_dir_all(&base);
}

// ===========================================================================
// V3.5.0（5C.7 & 5C.6）：跨大版本 OTA preinit 开机自愈与诊断包全子系统兼容采证单测
// ===========================================================================

fn make_v350_preinit_gate(variant: Option<crate::zram_lz4kds::KoVariant>) -> crate::zram_lz4kds::PreinitGateContext {
    crate::zram_lz4kds::PreinitGateContext {
        device_model: "PKR110".to_string(),
        ksu_dir_exists: true,
        ksud_executable: true,
        late_load: false,
        arch: "aarch64".to_string(),
        page_size: 4096,
        kernel_release: "6.6.118-android15-8-g123456-ab123-4k".to_string(),
        vendor_zsmalloc_exists: true,
        vendor_zsmalloc_exports_ok: true,
        ko_variant: variant,
        ko_asset_exists: true,
        metadata_avail_kb: Some(65536),
        external_module_id: None,
    }
}

fn write_mock_ksud_script(dir: &Path) -> (PathBuf, PathBuf) {
    let log_file = dir.join("mock_ksud.log");
    let bin = dir.join("mock_ksud.sh");
    let script = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\nexit 0\n",
        log_file.display()
    );
    fs::write(&bin, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut p = fs::metadata(&bin).unwrap().permissions();
        p.set_mode(0o755);
        fs::set_permissions(&bin, p).unwrap();
    }
    (bin, log_file)
}

#[test]
fn test_v350_reconcile_preinit_auto_repairs_stale_c16_on_c17() {
    use crate::zram::Lz4kdsStatus;
    use crate::zram_lz4kds::{
        check_preinit_ko_match, reconcile_builtin_preinit_on_boot_paths, refresh_pending_path,
        render_preinit_conf, KoVariant, PreinitBootReconcileOutcome, KO_ASSET_C16_REL,
        KO_ASSET_C17_REL, PREINIT_CONF, PREINIT_DIR, PREINIT_KO,
    };

    let (base, env) = make_temp_env("v350_reconcile_c16_to_c17");
    let zram_lib = env.mod_dir.join("lib/zram");
    fs::create_dir_all(&zram_lib).unwrap();
    fs::write(env.mod_dir.join(KO_ASSET_C16_REL), b"STALE_C16_KO_PAYLOAD").unwrap();
    fs::write(env.mod_dir.join(KO_ASSET_C17_REL), b"FRESH_C17_KO_PAYLOAD_V118").unwrap();

    // 模拟 ColorOS 16 时期已启用内置 preinit（写入了 c16.ko），随后 OTA 升至 ColorOS 17
    let preinit_dir = env.mod_dir.join(PREINIT_DIR);
    fs::create_dir_all(&preinit_dir).unwrap();
    fs::write(
        preinit_dir.join(PREINIT_CONF),
        render_preinit_conf(16384, "lz4kds").unwrap(),
    )
    .unwrap();
    fs::write(preinit_dir.join(PREINIT_KO), b"STALE_C16_KO_PAYLOAD").unwrap();

    // 构造模拟 C17 vendor_dlkm 模块目录，修复前 check_preinit_ko_match 应报 stale_variant
    let vendor_c17 = base.join("vendor_c17");
    fs::create_dir_all(&vendor_c17).unwrap();
    fs::write(
        vendor_c17.join("oplus_bsp_fg_protect.ko"),
        fake_ko_elf(&v320_memcg_versions(true), &[]),
    )
    .unwrap();
    assert_eq!(check_preinit_ko_match(&env, &vendor_c17), "stale_variant");

    let (mock_ksud, ksud_log) = write_mock_ksud_script(&base);
    let cfg = Config {
        zram_enable: 1,
        zram_size_mb: 16384,
        zram_algo: "lz4kds".to_string(),
        ..Default::default()
    };

    let status = Lz4kdsStatus {
        external_module_id: None,
        module_active: false,
        builtin_preinit_enabled: true,
        sddc_present: false,
        algo_present: false,
        detected: true,
    };
    let gate = make_v350_preinit_gate(Some(KoVariant::C17));

    let outcome = reconcile_builtin_preinit_on_boot_paths(
        &env,
        &cfg,
        &status,
        &gate,
        &[],
        &mock_ksud,
        true,
    );
    assert_eq!(
        outcome,
        PreinitBootReconcileOutcome::Repaired { variant: "c17" }
    );
    assert_eq!(
        fs::read(preinit_dir.join(PREINIT_KO)).unwrap(),
        b"FRESH_C17_KO_PAYLOAD_V118"
    );
    assert_eq!(check_preinit_ko_match(&env, &vendor_c17), "ok");
    assert!(!refresh_pending_path(&env).exists());
    let logged = fs::read_to_string(&ksud_log).unwrap_or_default();
    assert_eq!(logged.trim(), "initrc refresh");

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v350_reconcile_preinit_noop_when_variant_matches_or_active() {
    use crate::zram::Lz4kdsStatus;
    use crate::zram_lz4kds::{
        reconcile_builtin_preinit_on_boot_paths, render_preinit_conf, KoVariant,
        PreinitBootReconcileOutcome, KO_ASSET_C17_REL, PREINIT_CONF, PREINIT_DIR, PREINIT_KO,
    };

    let (base, env) = make_temp_env("v350_reconcile_noop");
    fs::create_dir_all(env.mod_dir.join("lib/zram")).unwrap();
    fs::write(env.mod_dir.join(KO_ASSET_C17_REL), b"MATCHED_C17_KO").unwrap();

    let preinit_dir = env.mod_dir.join(PREINIT_DIR);
    fs::create_dir_all(&preinit_dir).unwrap();
    fs::write(
        preinit_dir.join(PREINIT_CONF),
        render_preinit_conf(16384, "lz4kds").unwrap(),
    )
    .unwrap();
    fs::write(preinit_dir.join(PREINIT_KO), b"MATCHED_C17_KO").unwrap();

    let (mock_ksud, ksud_log) = write_mock_ksud_script(&base);
    let cfg = Config {
        zram_enable: 1,
        zram_algo: "lz4kds".to_string(),
        ..Default::default()
    };
    let gate = make_v350_preinit_gate(Some(KoVariant::C17));

    // 1) 未激活但 KO 字节已完全一致且无挂起刷新 -> Noop，不写盘不调 ksud
    let st_inactive = Lz4kdsStatus {
        builtin_preinit_enabled: true,
        detected: true,
        ..Lz4kdsStatus::default()
    };
    assert_eq!(
        reconcile_builtin_preinit_on_boot_paths(
            &env,
            &cfg,
            &st_inactive,
            &gate,
            &[],
            &mock_ksud,
            true,
        ),
        PreinitBootReconcileOutcome::Noop
    );
    assert!(!ksud_log.exists());

    // 2) 即使字节不同，但本机当前已激活 lz4kds（sddc_present 或 algo_present）或有外部冲突 -> Noop
    fs::write(preinit_dir.join(PREINIT_KO), b"DIFFERENT_BYTES").unwrap();
    let mut st_active = st_inactive.clone();
    st_active.sddc_present = true;
    assert_eq!(
        reconcile_builtin_preinit_on_boot_paths(
            &env,
            &cfg,
            &st_active,
            &gate,
            &[],
            &mock_ksud,
            true,
        ),
        PreinitBootReconcileOutcome::Noop
    );
    let mut st_ext = st_inactive;
    st_ext.module_active = true;
    st_ext.external_module_id = Some("ace5pro_lz4kds".to_string());
    assert_eq!(
        reconcile_builtin_preinit_on_boot_paths(
            &env,
            &cfg,
            &st_ext,
            &gate,
            &[],
            &mock_ksud,
            true,
        ),
        PreinitBootReconcileOutcome::Noop
    );
    assert!(!ksud_log.exists());

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v350_reconcile_preinit_fail_closed_cleanup_on_gate_reject() {
    use crate::zram::Lz4kdsStatus;
    use crate::zram_lz4kds::{
        reconcile_builtin_preinit_on_boot_paths, refresh_pending_path, render_preinit_conf,
        KoVariant, PreinitBootReconcileOutcome, KO_ASSET_C17_REL, PREINIT_CONF, PREINIT_DIR,
        PREINIT_KO,
    };

    let (base, env) = make_temp_env("v350_reconcile_gate_reject");
    fs::create_dir_all(env.mod_dir.join("lib/zram")).unwrap();
    fs::write(env.mod_dir.join(KO_ASSET_C17_REL), b"C17_KO_ASSET").unwrap();

    let preinit_dir = env.mod_dir.join(PREINIT_DIR);
    fs::create_dir_all(&preinit_dir).unwrap();
    fs::write(
        preinit_dir.join(PREINIT_CONF),
        render_preinit_conf(16384, "lz4kds").unwrap(),
    )
    .unwrap();
    fs::write(preinit_dir.join(PREINIT_KO), b"OLD_KO").unwrap();
    fs::write(refresh_pending_path(&env), "stale_pending\n").unwrap();

    let meta_new = base.join("metadata_tempo");
    let meta_old = base.join("metadata_ace5pro");
    fs::create_dir_all(&meta_new).unwrap();
    fs::create_dir_all(&meta_old).unwrap();
    fs::write(meta_new.join(PREINIT_CONF), "x").unwrap();
    fs::write(meta_old.join(PREINIT_CONF), "y").unwrap();

    let (mock_ksud, ksud_log) = write_mock_ksud_script(&base);
    let cfg = Config {
        zram_enable: 1,
        zram_algo: "lz4kds".to_string(),
        ..Default::default()
    };
    let status = Lz4kdsStatus {
        builtin_preinit_enabled: true,
        detected: true,
        ..Lz4kdsStatus::default()
    };
    let mut gate = make_v350_preinit_gate(Some(KoVariant::C17));
    gate.kernel_release = "6.12.23-android16-6-g999-4k".to_string();

    let outcome = reconcile_builtin_preinit_on_boot_paths(
        &env,
        &cfg,
        &status,
        &gate,
        &[meta_new.clone(), meta_old.clone()],
        &mock_ksud,
        true,
    );
    assert_eq!(
        outcome,
        PreinitBootReconcileOutcome::Cleaned {
            reason: "kmi_mismatch".to_string()
        }
    );
    assert!(!preinit_dir.exists(), "preinit/ must be removed");
    assert!(!meta_new.exists(), "new metadata root must be removed");
    assert!(!meta_old.exists(), "legacy metadata root must be removed");
    assert!(!refresh_pending_path(&env).exists());
    assert!(
        env.mod_dir.join(KO_ASSET_C17_REL).is_file(),
        "lib/zram asset must remain intact"
    );
    assert_eq!(
        fs::read_to_string(&ksud_log).unwrap_or_default().trim(),
        "initrc refresh"
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v350_dmesg_boot_compat_head_cap_and_redaction() {
    use crate::bundle::{filter_dmesg_boot_compat_lines, redact_text};

    let mut raw = String::new();
    raw.push_str("[    0.000000] Kernel command line: console=ttyMSM0 ksu_preinit=1 zram=1\n");
    raw.push_str("[    0.001000] bootconfig: androidboot.serialno=SECRET998877 zram_algo=lz4\n");
    raw.push_str("[    0.002000] socinfo: serialno=deadbeef1234 hybridswap=1\n");
    raw.push_str("[    0.850000] ksu_preinit: loading /metadata/vold/ksu/preinit/menghua_tempo/oplus_bsp_hybridswap_zram.ko\n");
    raw.push_str("[    0.854120] oplus_bsp_hybridswap_zram: Unknown symbol zs_lookup_class_index (err -2)\n");
    raw.push_str("[    1.200000] type=1400 audit(0.0:12): avc: denied { read } for comm=\"com.tencent.mm\" name=\"secret\" scontext=u:r:untrusted_app:s0\n");
    raw.push_str("[    1.210000] type=1400 audit(0.0:13): avc: denied { open } for comm=\"ksud\" path=\"/metadata/vold/ksu/preinit/menghua_tempo\" mac=aa:bb:cc:dd:ee:ff imei=861234567890123\n");
    for i in 0..450 {
        raw.push_str(&format!("[  120.{:06}] cvchg: charging tick #{}\n", i, i));
    }

    let (filtered, count) = filter_dmesg_boot_compat_lines(&raw, 200);
    assert_eq!(count, 200, "must cap at head 200 lines");
    assert!(
        filtered.contains("ksu_preinit: loading"),
        "early boot ksu_preinit line must be preserved at head"
    );
    assert!(
        filtered.contains("Unknown symbol zs_lookup_class_index (err -2)"),
        "early boot Unknown symbol error must not be evicted by 450 trailing cvchg lines"
    );
    assert!(
        filtered.contains("comm=\"ksud\""),
        "module-related SELinux avc must be kept"
    );
    assert!(
        !filtered.contains("com.tencent.mm"),
        "unrelated third-party app avc must be excluded"
    );
    assert!(!filtered.contains("command line:"));
    assert!(!filtered.contains("androidboot."));
    assert!(!filtered.contains("serialno="));
    assert!(
        !filtered.contains("charging tick #449"),
        "tail overflow lines past 200 must be dropped instead of head"
    );

    let redacted = redact_text(&filtered);
    assert!(!redacted.contains("aa:bb:cc:dd:ee:ff"), "{}", redacted);
    assert!(!redacted.contains("861234567890123"), "{}", redacted);
    assert!(redacted.contains("[REDACTED]"), "{}", redacted);
}

#[test]
fn test_v350_bundle_compat_probe_and_summary_rebrand() {
    use crate::bundle::{
        build_compat_probe_report_at, build_zram_lz4kds_report_at, export_diag_bundle,
        CompatProbePaths,
    };
    use crate::zram_lz4kds::{
        check_preinit_ko_match, KO_ASSET_C17_REL, PREINIT_CONF, PREINIT_DIR, PREINIT_KO,
    };

    let (base, mut env) = make_temp_env("v350_bundle_compat");
    fs::write(
        &env.proc_version_file,
        "Linux version 6.6.118-android15-8-g123-4k (kleaf@build) mac=11:22:33:44:55:66\n",
    )
    .unwrap();
    fs::write(&env.dec_cv_cc_file, "15\n").unwrap();
    fs::write(&env.bcc_parms_file, "4250,4248\n").unwrap();
    let tc_file = base.join("term_coeff.bin");
    fs::write(&tc_file, [0u8, 0, 0x0c, 0x1c, 0, 0, 0, 200, 0, 0, 0, 4]).unwrap();
    env.dt_term_coeff_file = Some(tc_file);

    // 1) 上游 zsmalloc 导出 CRC + metadata preinit 巡检 + preinit_ko_match
    let vendor_dir = base.join("vendor_modules");
    fs::create_dir_all(&vendor_dir).unwrap();
    fs::write(
        vendor_dir.join("oplus_bsp_fg_protect.ko"),
        fake_ko_elf(&v320_memcg_versions(true), &[]),
    )
    .unwrap();
    fs::write(
        vendor_dir.join("oplus_bsp_zsmalloc.ko"),
        fake_ko_elf(
            &[],
            &[
                ("zs_create_pool_oplus", 0x5566_7788),
                ("zs_lookup_class_index_oplus", 0x1122_3344),
            ],
        ),
    )
    .unwrap();
    fs::create_dir_all(env.mod_dir.join("lib/zram")).unwrap();
    fs::write(env.mod_dir.join(KO_ASSET_C17_REL), b"C17_ASSET").unwrap();
    let preinit_dir = env.mod_dir.join(PREINIT_DIR);
    fs::create_dir_all(&preinit_dir).unwrap();
    fs::write(preinit_dir.join(PREINIT_CONF), "insmod oplus_bsp_hybridswap_zram.ko zram_algo=lz4kds\n").unwrap();
    fs::write(preinit_dir.join(PREINIT_KO), b"OLD_C16_ASSET").unwrap();
    assert_eq!(check_preinit_ko_match(&env, &vendor_dir), "stale_variant");

    let meta_tempo = base.join("meta/vold/ksu/preinit/menghua_tempo");
    let meta_legacy = base.join("meta/vold/ksu/preinit/menghua_ace5pro");
    fs::create_dir_all(&meta_tempo).unwrap();
    fs::write(meta_tempo.join(PREINIT_CONF), "conf").unwrap();
    let zram_rep = build_zram_lz4kds_report_at(
        &env,
        &base.join("zram0"),
        &base.join("mod_sys"),
        &vendor_dir,
        &[meta_tempo.clone(), meta_legacy.clone()],
    );
    assert!(zram_rep.contains("preinit_ko_match=stale_variant\n"), "{}", zram_rep);
    assert!(zram_rep.contains("=== upstream zsmalloc exports ==="), "{}", zram_rep);
    assert!(
        zram_rep.contains("zs_lookup_class_index_oplus=present (0x11223344)"),
        "{}",
        zram_rep
    );
    assert!(zram_rep.contains("zs_lookup_class_index=absent"), "{}", zram_rep);
    assert!(zram_rep.contains("=== metadata preinit inspection ==="), "{}", zram_rep);
    assert!(zram_rep.contains("present=1"), "{}", zram_rep);
    assert!(zram_rep.contains("present=0"), "{}", zram_rep);

    // 2) compat_probe 四大分区与前台隐私零泄露
    let odm_bin = base.join("odm_bin");
    let tp_fw = base.join("tp_fw");
    let proc_tp = base.join("proc_tp");
    fs::create_dir_all(&odm_bin).unwrap();
    fs::create_dir_all(tp_fw.join("24811")).unwrap();
    fs::create_dir_all(&proc_tp).unwrap();
    fs::write(odm_bin.join("touchHidlTest"), b"#!/bin/sh\n").unwrap();
    fs::write(odm_bin.join("unrelated_tool"), b"x").unwrap();
    fs::write(proc_tp.join("game_switch_enable"), "0\n").unwrap();
    let policy_xml = base.join("oplus_devicepolicy.xml");
    fs::write(&policy_xml, "<root/>").unwrap();

    let bin_slice: [&Path; 1] = [&odm_bin];
    let cp_paths = CompatProbePaths {
        bin_dirs: &bin_slice,
        tp_fw_dir: &tp_fw,
        proc_tp_dir: &proc_tp,
        policy_xml: &policy_xml,
        media_vol_ro: Some("29"),
        media_vol_persist: Some(""),
        service_list_raw: Some(
            "1\thttp_proxy: [android.net.IProxy]\n2\tvendor.oplus.hardware.touch-V2: [ITouch]\n",
        ),
        dumpsys_display_raw: Some(
            "  mBaseDisplayInfo=DisplayInfo{\"内置屏幕\", 1264 x 2780}\n  activeModeId=1\n  supportedModes=[{id=1, fps=120.0}, {id=2, fps=60.0}]\n  unrelatedNoise=123\n",
        ),
        fg_window_raw: Some(
            "  topResumedActivity=ActivityRecord{12ab u0 com.private.banking.app/.SecretActivity t99}\n",
        ),
    };
    let cp_txt = build_compat_probe_report_at(&env, &cp_paths);
    assert!(cp_txt.contains("[CHARGING_AND_BATTERY_NODES]"), "{}", cp_txt);
    assert!(cp_txt.contains("deep_spec,term_coeff: present=1"), "{}", cp_txt);
    assert!(cp_txt.contains("dec_cv_cc: present=1"), "{}", cp_txt);
    assert!(cp_txt.contains("bcc_parms: present=1"), "{}", cp_txt);
    assert!(cp_txt.contains("[TOUCH_COMPAT]"), "{}", cp_txt);
    assert!(cp_txt.contains("touchHidlTest"), "{}", cp_txt);
    assert!(!cp_txt.contains("unrelated_tool"), "{}", cp_txt);
    assert!(cp_txt.contains("odm_firmware_tp=24811"), "{}", cp_txt);
    assert!(cp_txt.contains("proc_touchpanel=game_switch_enable"), "{}", cp_txt);
    assert!(cp_txt.contains("vendor.oplus.hardware.touch-V2"), "{}", cp_txt);
    assert!(!cp_txt.contains("http_proxy"), "tp token must not match http_proxy: {}", cp_txt);
    assert!(cp_txt.contains("[DISPLAY_COMPAT]"), "{}", cp_txt);
    assert!(cp_txt.contains("activeModeId=1"), "{}", cp_txt);
    assert!(!cp_txt.contains("unrelatedNoise"), "{}", cp_txt);
    assert!(cp_txt.contains("[SYSTEM_ENHANCE_COMPAT]"), "{}", cp_txt);
    assert!(cp_txt.contains("fg_probe=ok\n"), "{}", cp_txt);
    assert!(
        !cp_txt.contains("com.private.banking.app") && !cp_txt.contains("SecretActivity"),
        "must NEVER leak third-party app package names: {}",
        cp_txt
    );

    // 3) 完整打包验证：01_summary.txt 品牌去 ace5pro + compat_probe.txt + 6 个新增隐藏/状态文件收集且脱敏
    fs::write(env.log_dir.join(".touch_overlay"), "mounted=24811 imei=869988776655443\n").unwrap();
    fs::write(env.log_dir.join(".zram_managed"), "algo=zstd\n").unwrap();
    fs::write(env.log_dir.join(".lz4kds_refresh_pending"), "boot_repair\n").unwrap();
    fs::write(env.log_dir.join(".ko_last_err"), "insmod err=-2\n").unwrap();
    fs::write(env.mod_dir.join("install_yields.conf"), "YIELD_ZRAM=0\n").unwrap();
    fs::write(
        env.log_dir.join("conflict_decisions.conf"),
        "some_mod=keep mac=aa:bb:cc:dd:ee:ff\n",
    )
    .unwrap();

    let rep = export_diag_bundle(&env, None, false).expect("export bundle");
    let ex = base.join("extracted");
    fs::create_dir_all(&ex).unwrap();
    assert!(Command::new("tar")
        .args(["-xzf", rep.path.to_str().unwrap(), "-C", ex.to_str().unwrap()])
        .status()
        .unwrap()
        .success());

    let summary = fs::read_to_string(ex.join("01_summary.txt")).unwrap();
    assert!(
        summary.starts_with("=== 梦华萤律 (Menghua Tempo) 脱敏诊断包摘要 ===\n"),
        "{}",
        summary
    );
    assert!(!summary.contains("梦华 Ace 5 Pro 脱敏诊断包摘要"), "{}", summary);
    for key in [
        "PRJNAME=",
        "SOC_PLATFORM=",
        "ANDROID_RELEASE=",
        "PROC_VERSION=",
        "ROOT_VERSION=",
        "SELINUX=",
        "UPTIME_S=",
    ] {
        assert!(summary.contains(key), "missing {} in:\n{}", key, summary);
    }
    assert!(!summary.contains("11:22:33:44:55:66"), "summary must redact MAC: {}", summary);

    assert!(ex.join("02_state/compat_probe.txt").is_file());
    for expected in [
        "02_state/touch_overlay",
        "02_state/zram_managed",
        "02_state/lz4kds_refresh_pending",
        "02_state/ko_last_err",
        "02_state/install_yields.conf",
        "02_state/conflict_decisions.conf",
    ] {
        assert!(ex.join(expected).is_file(), "missing {}", expected);
    }
    let ov_txt = fs::read_to_string(ex.join("02_state/touch_overlay")).unwrap();
    assert!(!ov_txt.contains("869988776655443") && ov_txt.contains("[REDACTED]"), "{}", ov_txt);
    let cd_txt = fs::read_to_string(ex.join("02_state/conflict_decisions.conf")).unwrap();
    assert!(!cd_txt.contains("aa:bb:cc:dd:ee:ff") && cd_txt.contains("[REDACTED]"), "{}", cd_txt);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v351_zsmalloc_exports_verify_and_hybrid_abi() {
    use crate::zram_lz4kds::{
        resolve_install_ko_rel_at, select_ko_variant_at, verify_zsmalloc_exports_at, KoVariant,
        KO_ASSET_C16_REL, ZSMALLOC_REQUIRED_EXPORT_CRCS,
    };
    let (base, env) = make_temp_env("v351_hybrid_abi");
    let vendor = base.join("vendor_16_0_10_500");
    fs::create_dir_all(&vendor).unwrap();
    let c16_asset = env.mod_dir.join(KO_ASSET_C16_REL);
    fs::create_dir_all(c16_asset.parent().unwrap()).unwrap();
    fs::write(&c16_asset, b"UNIVERSAL_C16_KO").unwrap();

    // 模拟 ColorOS 16.0.10.500 混合 ABI：
    // 上游 oplus_bsp_zsmalloc.ko 仅导出 6.6.118 的 *_oplus（无无后缀 zs_lookup_class_index），
    // 下游 oplus_exit_mm_optimize.ko 仍要求 C16 memcg CRC。
    let mut zsmalloc_c17_exports = ZSMALLOC_REQUIRED_EXPORT_CRCS.to_vec();
    zsmalloc_c17_exports.push(("zs_lookup_class_index_oplus", 0x3fdd_185c));
    let zs_path = vendor.join("oplus_bsp_zsmalloc.ko");
    fs::write(&zs_path, fake_ko_elf(&[], &zsmalloc_c17_exports)).unwrap();
    fs::write(
        vendor.join("oplus_exit_mm_optimize.ko"),
        fake_ko_elf(&v320_memcg_versions(false), &[]),
    )
    .unwrap();

    assert_eq!(verify_zsmalloc_exports_at(&zs_path), Ok(()));
    assert_eq!(select_ko_variant_at(&vendor), Ok(KoVariant::C16));
    assert_eq!(
        resolve_install_ko_rel_at(&env, &vendor),
        Ok(KO_ASSET_C16_REL)
    );

    // 6.6.89 老版 zsmalloc（导出无后缀 zs_lookup_class_index + 相同 4 个核心 _oplus）同样通过
    let mut zsmalloc_c16_exports = ZSMALLOC_REQUIRED_EXPORT_CRCS.to_vec();
    zsmalloc_c16_exports.push(("zs_lookup_class_index", 0x5957_cddb));
    fs::write(&zs_path, fake_ko_elf(&[], &zsmalloc_c16_exports)).unwrap();
    assert_eq!(verify_zsmalloc_exports_at(&zs_path), Ok(()));
    assert_eq!(
        resolve_install_ko_rel_at(&env, &vendor),
        Ok(KO_ASSET_C16_REL)
    );

    // 核心 _oplus CRC 漂移时必须 Fail-Closed 拒绝
    let bad_exports = [
        ("zs_create_pool_oplus", 0xdead_beef),
        ("zs_malloc_oplus", 0x236f_a0ce),
        ("zs_free_oplus", 0xbb05_eff9),
        ("zs_map_object_oplus", 0xa216_982b),
    ];
    fs::write(&zs_path, fake_ko_elf(&[], &bad_exports)).unwrap();
    assert_eq!(
        verify_zsmalloc_exports_at(&zs_path),
        Err("export_crc_mismatch")
    );
    assert_eq!(
        resolve_install_ko_rel_at(&env, &vendor),
        Err("export_crc_mismatch".to_string())
    );

    // 缺少 zsmalloc 文件 → vendor_zsmalloc_missing
    fs::remove_file(&zs_path).unwrap();
    assert_eq!(
        verify_zsmalloc_exports_at(&zs_path),
        Err("vendor_zsmalloc_missing")
    );
    assert_eq!(
        resolve_install_ko_rel_at(&env, &vendor),
        Err("vendor_zsmalloc_missing".to_string())
    );

    let _ = fs::remove_dir_all(&base);
}

// ============================================================================
// V3.6.0（Phase 9）Wave 2A + Wave 2B 全栈 N01 回归单测（13 组）
// ============================================================================

#[test]
fn test_v360_p1_04_charge_disable_hot_stop_all_5_phases_and_dead_limit_guard() {
    use crate::control::engine::HoldState;
    use crate::control::thresholds::{KernelSafetyParseResult, WiredBoostOemGate};

    let (base, env) = make_temp_env("v360_p1_04");

    let mk_obs = |now_ms: u64, ct: i64, vbus_mv: i64, vbat_mv: i64| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        kernel_safety: KernelSafetyParseResult::default(),
        wired_boost_oem_gate: WiredBoostOemGate {
            verified: true,
            ..Default::default()
        },
        batt: Some(BatteryLog {
            wired_online: 1,
            charge_type: ct,
            wired_vbus_mv: vbus_mv,
            ui_soc: 45,
            vbat_mv,
            ibat_ma: 4000,
            batt_temp: 350,
            ..Default::default()
        }),
        ..TickObs::default()
    };

    // 1) Idle 相位收到 CHARGE_ENABLE=0 → 立即 exit_code=Some(0) 释放
    {
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let _ = ctl.engine.step_tick(&mk_obs(1000, 0, 5000, 3900));
        let mut off_cfg = ctl.engine.cfg.clone();
        off_cfg.charge_enable = 0;
        let pol = ctl.engine.policy.clone();
        let _ = ctl.engine.apply_config_update(off_cfg, pol, 1500, true);
        let out = ctl.engine.step_tick(&mk_obs(2000, 0, 5000, 3900));
        assert_eq!(out.exit_code, Some(0));
        assert!(matches!(out.hw.control, ControlOut::Released { .. }));
        assert!(!out.hw.chg_disable);
    }

    // 2) Active (Controlled UFCS) 相位收到 CHARGE_ENABLE=0 → 热停释放
    {
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        let o1 = ctl.engine.step_tick(&mk_obs(1000, 15, 10800, 4100));
        assert!(matches!(o1.hw.control, ControlOut::Active { .. }));
        let mut off_cfg = ctl.engine.cfg.clone();
        off_cfg.charge_enable = 0;
        let pol = ctl.engine.policy.clone();
        let _ = ctl.engine.apply_config_update(off_cfg, pol, 1500, true);
        let o2 = ctl.engine.step_tick(&mk_obs(1500, 15, 10800, 4100));
        assert_eq!(o2.exit_code, Some(0));
        assert!(matches!(o2.hw.control, ControlOut::Released { .. }));
        assert!(!o2.hw.chg_disable);
    }

    // 3) AdspVoocAssist 相位收到 CHARGE_ENABLE=0 → 热停释放
    {
        fs::write(env.log_dir.join(".voocphy_support"), "1\n").unwrap();
        let vd = env.vot_dir.join("VOOC_CURR");
        fs::create_dir_all(&vd).unwrap();
        fs::write(vd.join("force_active"), "0\n").unwrap();
        fs::write(vd.join("force_val"), "0\n").unwrap();
        fs::write(vd.join("status"), "VOOC_CURR: effective=0\n").unwrap();

        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        ctl.engine.cfg.vooc_enable = 1;
        let o1 = ctl.engine.step_tick(&mk_obs(1000, 14, 9200, 4100));
        assert!(matches!(o1.hw.control, ControlOut::AdspAssist { .. }));
        let mut off_cfg = ctl.engine.cfg.clone();
        off_cfg.charge_enable = 0;
        let pol = ctl.engine.policy.clone();
        let _ = ctl.engine.apply_config_update(off_cfg, pol, 1500, true);
        let o2 = ctl.engine.step_tick(&mk_obs(1500, 14, 9200, 4100));
        assert_eq!(o2.exit_code, Some(0));
        assert!(matches!(o2.hw.control, ControlOut::Released { .. }));
    }

    // 4) PdBoost 相位收到 CHARGE_ENABLE=0 → 热停释放
    {
        for node in ["WIRED_ICL", "WIRED_FCC"] {
            let d = env.vot_dir.join(node);
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("force_active"), "0\n").unwrap();
            fs::write(d.join("force_val"), "0\n").unwrap();
            fs::write(d.join("status"), format!("{}: effective=0\n", node)).unwrap();
        }
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        ctl.engine.cfg.pd_wired_boost_enable = 1;
        let o1 = ctl.engine.step_tick(&mk_obs(1000, 6, 9000, 4050));
        assert!(matches!(o1.hw.control, ControlOut::PdBoost { .. }));
        let mut off_cfg = ctl.engine.cfg.clone();
        off_cfg.charge_enable = 0;
        let pol = ctl.engine.policy.clone();
        let _ = ctl.engine.apply_config_update(off_cfg, pol, 1500, true);
        let o2 = ctl.engine.step_tick(&mk_obs(1500, 6, 9000, 4050));
        assert_eq!(o2.exit_code, Some(0));
        assert!(matches!(o2.hw.control, ControlOut::Released { .. }));
    }

    // 5) 在线 FailsafeLatch 相位收到 CHARGE_ENABLE=0 → 热停退出但严格保留 chg_disable=true
    {
        let mut ctl = Controller::new(env.clone());
        ctl.disarm_cleanup_for_test();
        ctl.engine.phase = ChargePhase::Hold(HoldState::FailsafeLatch {
            calm_since_ms: 0,
            rest_since_ms: 0,
        });
        let mut off_cfg = ctl.engine.cfg.clone();
        off_cfg.charge_enable = 0;
        let pol = ctl.engine.policy.clone();
        let _ = ctl.engine.apply_config_update(off_cfg, pol, 1500, true);
        let o2 = ctl.engine.step_tick(&mk_obs(1500, 15, 10800, 4490));
        assert_eq!(o2.exit_code, Some(0));
        assert!(o2.hw.chg_disable, "online FailsafeLatch must preserve CHG_DISABLE");
        assert!(ctl.engine.preserve_chg_disable);
    }

    // 6) WebUI status 死会话守卫：ctl_pid==0 或 CHARGE_ENABLE=0 时绝不透出陈旧 .state 的 LIMIT_*
    fs::write(
        env.state_file(),
        "PHASE=active\nLIMIT_CODE=thermal_derate\nLIMIT_LEVEL=warn\nLIMIT_TEXT=stale\nLIMIT_VOTER=THERMAL\nLIMIT_VAL_MA=3200\n",
    )
    .unwrap();
    let (rc, st_dead) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc, 0);
    assert!(
        !st_dead.contains("LIMIT_CODE=thermal_derate\n"),
        "dead controller .state LIMIT_* must be ignored:\n{}",
        st_dead
    );

    let (rc_off, out_off) = dispatch_webui(&env, &["set_conf".into(), "CHARGE_ENABLE=0".into()]);
    assert_eq!(rc_off, 0, "{}", out_off);
    assert!(!env.state_file().exists(), "set_conf CHARGE_ENABLE=0 must purge .state");

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_p1_05_non_pd_write_fail_preempts_fetch_fail_and_pd_cleanup_blocks_switch() {
    use crate::control::thresholds::WiredBoostOemGate;

    let (base, env) = make_temp_env("v360_p1_05");
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();

    // 1) 非 PD Active 写失败后立即退 Idle，且下一拍即使 obs.batt=None 缺样也在 FETCH_FAIL 前 exit_fatal
    let obs_ufcs = TickObs {
        now_ms: 1000,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        batt: Some(BatteryLog {
            wired_online: 1,
            charge_type: 15,
            wired_vbus_mv: 10800,
            ui_soc: 40,
            vbat_mv: 4100,
            ibat_ma: 5000,
            batt_temp: 350,
            ..Default::default()
        }),
        ..TickObs::default()
    };
    let o1 = ctl.engine.step_tick(&obs_ufcs);
    assert!(matches!(o1.hw.control, ControlOut::Active { .. }));

    ctl.engine.mark_write_fail();
    assert!(matches!(ctl.engine.phase, ChargePhase::Idle));

    let mut obs_missing = obs_ufcs.clone();
    obs_missing.now_ms = 1200;
    obs_missing.batt = None;
    let o_fatal = ctl.engine.step_tick(&obs_missing);
    assert_eq!(
        o_fatal.exit_code,
        Some(1),
        "write_fail must preempt FETCH_FAIL early return"
    );
    assert!(matches!(o_fatal.hw.control, ControlOut::Released { .. }));

    // 2) PdBoost 切 Active(UFCS) 时若 WIRED_ICL/WIRED_FCC 清理失败，置 pd_cleanup_pending 并立即 return，绝不写 UFCS_CURR
    for node in ["WIRED_ICL", "WIRED_FCC"] {
        let d = env.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
        fs::write(d.join("status"), format!("{}: effective=0\n", node)).unwrap();
    }
    let mut ctl_pd = Controller::new(env.clone());
    ctl_pd.disarm_cleanup_for_test();
    ctl_pd.engine.cfg.pd_wired_boost_enable = 1;

    let obs_pd = TickObs {
        now_ms: 2000,
        usb_online: Some(true),
        adapter_power: 27_000,
        cpa_power: 27_000,
        cvchg_loaded: true,
        wired_boost_oem_gate: WiredBoostOemGate {
            verified: true,
            ..Default::default()
        },
        batt: Some(BatteryLog {
            wired_online: 1,
            charge_type: 6,
            wired_vbus_mv: 9000,
            ui_soc: 40,
            vbat_mv: 4050,
            ibat_ma: 2000,
            batt_temp: 350,
            ..Default::default()
        }),
        ..TickObs::default()
    };
    let out_pd = ctl_pd.engine.step_tick(&obs_pd);
    assert!(matches!(out_pd.hw.control, ControlOut::PdBoost { .. }));
    ctl_pd.apply_tick_output(out_pd);
    assert_eq!(
        read_trimmed(&env.vot_dir.join("WIRED_ICL/force_active")).as_deref(),
        Some("1")
    );

    // 注入 WIRED_ICL/force_active 释放失败（将其删除并建为非空目录，使写失败但保留非 0 force_val?
    // 注意 pd_nodes_released 检查 !d.join("force_active").exists() 会视为不存在；
    // 所以让 force_val 变为目录，force_active 保持文件但写后回读校验在 clear_vot_pair 失败！）
    let fv_path = env.vot_dir.join("WIRED_ICL/force_val");
    fs::remove_file(&fv_path).unwrap();
    fs::create_dir_all(fv_path.join("blocker")).unwrap();

    fs::write(env.vot_dir.join("UFCS_CURR/force_active"), "0\n").unwrap();
    fs::write(env.vot_dir.join("UFCS_CURR/force_val"), "0\n").unwrap();

    let mut obs_to_ufcs = obs_ufcs;
    obs_to_ufcs.now_ms = 3000;
    let out_ufcs = ctl_pd.engine.step_tick(&obs_to_ufcs);
    assert!(matches!(out_ufcs.hw.control, ControlOut::Active { .. }));
    ctl_pd.apply_tick_output(out_ufcs);

    assert_eq!(
        read_trimmed(&env.vot_dir.join("UFCS_CURR/force_active")).as_deref(),
        Some("0"),
        "UFCS_CURR must NOT be driven while PD nodes cleanup failed"
    );

    // 修复 WIRED_ICL/force_val 为普通文件后，下一拍自动完成 PD 清理重试
    // （write_sysfs 在写失败路径可能对目标节点执行 chmod 0644，非 root CI 下删目录前需恢复 0755）
    let _ = fs::set_permissions(&fv_path, <fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o755));
    fs::remove_dir_all(&fv_path).unwrap();
    fs::write(&fv_path, "3000\n").unwrap();
    let mut obs_retry = obs_to_ufcs;
    obs_retry.now_ms = 3500;
    let out_retry = ctl_pd.engine.step_tick(&obs_retry);
    ctl_pd.apply_tick_output(out_retry);
    assert_eq!(
        read_trimmed(&env.vot_dir.join("WIRED_ICL/force_active")).as_deref(),
        Some("0")
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_p1_06_pd_boost_floor_topology_2s_no_sawtooth_1s_no_lockup_and_keep_thermal() {
    use crate::control::thresholds::WiredBoostOemGate;

    // 1) 2S 拓扑 derate_floor_ma=910：高温降额地板钳在 >=1000mA，绝不跌破 1000mA 产生 9V 退出/重入锯齿震荡
    let (base2, env2) = make_temp_env("v360_p1_06_2s");
    for node in ["WIRED_ICL", "WIRED_FCC"] {
        let d = env2.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
        fs::write(d.join("status"), format!("{}: effective=0\n", node)).unwrap();
    }
    let mut ctl2 = Controller::new(env2);
    ctl2.disarm_cleanup_for_test();
    ctl2.engine.cfg.pd_wired_boost_enable = 1;
    ctl2.engine.cfg.derate_floor_ma = 910;
    ctl2.engine.cfg.thermal_target = 380;

    for step in 0..14u64 {
        let temp = if step == 0 { 365 } else { 415 };
        let obs = TickObs {
            now_ms: 1000 + step * 1000,
            usb_online: Some(true),
            adapter_power: 27_000,
            cpa_power: 27_000,
            cvchg_loaded: true,
            wired_boost_oem_gate: WiredBoostOemGate {
                verified: true,
                ..Default::default()
            },
            batt: Some(BatteryLog {
                wired_online: 1,
                charge_type: 6,
                wired_vbus_mv: 9000,
                ui_soc: 50,
                vbat_mv: 4100,
                ibat_ma: 2600,
                batt_temp: temp,
                ..Default::default()
            }),
            ..TickObs::default()
        };
        let out = ctl2.engine.step_tick(&obs);
        match out.hw.control {
            ControlOut::PdBoost { fcc_ma, .. } => {
                assert!(
                    fcc_ma >= 1000,
                    "2S PdBoost floor must stay >= 1000mA (got {})",
                    fcc_ma
                );
            }
            other => panic!("2S PdBoost must not exit into sawtooth at step {}: {:?}", step, other),
        }
    }
    // 用户在 2S 下将亮屏上限压至 800mA（< PD_BOOST_FCC_MIN_MA 1000mA）→ user_target_below_pd_min 退出但保留 ThermalState
    ctl2.engine.cfg.bright_screen_cap_enable = 1;
    ctl2.engine.cfg.bright_screen_cap_max = 800;
    let o_exit2 = ctl2.engine.step_tick(&TickObs {
        now_ms: 20_000,
        usb_online: Some(true),
        adapter_power: 27_000,
        cpa_power: 27_000,
        cvchg_loaded: true,
        screen_on: true,
        wired_boost_oem_gate: WiredBoostOemGate {
            verified: true,
            ..Default::default()
        },
        batt: Some(BatteryLog {
            wired_online: 1,
            charge_type: 6,
            wired_vbus_mv: 9000,
            ui_soc: 50,
            vbat_mv: 4100,
            ibat_ma: 2000,
            batt_temp: 415,
            ..Default::default()
        }),
        ..TickObs::default()
    });
    assert!(matches!(o_exit2.hw.control, ControlOut::Released { .. }));
    assert!(
        ctl2.engine.session.thermal.init,
        "user_target_below_pd_min exit must preserve ThermalState"
    );
    let _ = fs::remove_dir_all(&base2);

    // 2) 1S 拓扑（PKB110）derate_floor_ma=1200（电芯侧 -> 总线折半 600 -> 钳 1000），用户压低目标至 1050 不锁死；
    //    进一步把亮屏目标压到电芯 1600mA（9V 总线 800mA < 1000mA）触发 user_target_below_pd_min 退出时保留 ThermalState
    let (base1, env1) = make_temp_env("v360_p1_06_1s");
    for node in ["WIRED_ICL", "WIRED_FCC"] {
        let d = env1.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
        fs::write(d.join("status"), format!("{}: effective=0\n", node)).unwrap();
    }
    fs::write(env1.log_dir.join(".device_model"), "hw1:PKB110\n").unwrap();
    fs::write(env1.ps_batt_dir.join("voltage_max_design"), "4500000\n").unwrap();
    assert!(conf_write_default(&env1, true));

    let mut ctl1 = Controller::new(env1);
    ctl1.disarm_cleanup_for_test();
    assert_eq!(ctl1.engine.policy.cell_series, CellSeries::S1);
    ctl1.engine.cfg.pd_wired_boost_enable = 1;
    ctl1.engine.cfg.derate_floor_ma = 1200;
    ctl1.engine.cfg.bright_screen_cap_enable = 1;
    ctl1.engine.cfg.bright_screen_cap_max = 1050; // 1S 9V CP bus 1050mA -> cell 2100mA

    let mk1 = |now_ms: u64| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 27_000,
        cpa_power: 27_000,
        cvchg_loaded: true,
        screen_on: true,
        wired_boost_oem_gate: WiredBoostOemGate {
            verified: true,
            ..Default::default()
        },
        batt: Some(BatteryLog {
            wired_online: 1,
            charge_type: 6,
            wired_vbus_mv: 9000,
            ui_soc: 50,
            vbat_mv: 4100,
            ibat_ma: 4000,
            batt_temp: 400,
            ..Default::default()
        }),
        ..TickObs::default()
    };
    let o_in = ctl1.engine.step_tick(&mk1(1000));
    assert!(
        matches!(o_in.hw.control, ControlOut::PdBoost { fcc_ma: 2000..=2200, .. }),
        "1S PdBoost must engage cleanly at cell ~2100mA without floor=1200 lockup: {:?}",
        o_in.hw.control
    );
    assert!(ctl1.engine.session.thermal.init);

    let _ = fs::remove_dir_all(&base1);
}

#[test]
fn test_v360_p1_07_offline_mmi_hold_unlock_and_app_bypass_min_soc_hysteresis() {
    use crate::app_charge::{evaluate_app_charge, AppChargeInput, AppChargeProfile};

    // 1) step_offline 在 mmi=0 导致 wired_online=0 但物理 usb_online==Some(true) 时：
    //    - obs.batt == None 时维持 Hold，绝不用默认 0 误解锁（总控微调 #3）；
    //    - obs.batt == Some(ui_soc <= resume) 时正常解锁恢复 mmi_suspend=false！
    let (base, env) = make_temp_env("v360_p1_07");
    let mut ctl = Controller::new(env);
    ctl.disarm_cleanup_for_test();
    ctl.engine.cfg.charge_limit_enable = 1;
    ctl.engine.cfg.charge_limit_soc = 80;
    ctl.engine.cfg.charge_limit_hyst = 3;

    let mk_obs = |now_ms: u64, wired_online: i64, soc: i64| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        mmi_supported: true,
        batt: Some(BatteryLog {
            wired_online,
            charge_type: 15,
            wired_vbus_mv: if wired_online == 1 { 10800 } else { 5000 },
            ui_soc: soc,
            vbat_mv: 4250,
            ibat_ma: if wired_online == 1 { 3000 } else { 0 },
            batt_temp: 340,
            ..Default::default()
        }),
        ..TickObs::default()
    };

    // ui_soc=81 -> 进入 Hold(ChargeLimit) 且 mmi_suspend=true
    let o_hold = ctl.engine.step_tick(&mk_obs(1000, 1, 81));
    assert!(o_hold.hw.mmi_suspend);
    assert_eq!(ctl.engine.state_snapshot().phase, "charge_limit");

    // mmi=0 生效后驱动上报 wired_online=0，且某拍采样缺失 obs.batt=None → 绝不误解锁！
    let mut obs_none = mk_obs(2000, 0, 0);
    obs_none.batt = None;
    let o_none = ctl.engine.step_tick(&obs_none);
    assert!(
        o_none.hw.mmi_suspend,
        "obs.batt=None during usb_online=Some(true) must NOT prematurely unlock Hold(ChargeLimit)"
    );
    assert_eq!(ctl.engine.state_snapshot().phase, "charge_limit");

    // 电量仍在 79%（> 80-3=77%）且 wired_online=0 → 继续保持 Hold
    let o_79 = ctl.engine.step_tick(&mk_obs(3000, 0, 79));
    assert!(o_79.hw.mmi_suspend);

    // 电量跌至 77%（<= 77%）且 wired_online=0、usb_online=Some(true) → 正常解锁消除离线死锁！
    let o_77 = ctl.engine.step_tick(&mk_obs(4000, 0, 77));
    assert!(!o_77.hw.mmi_suspend, "Hold(ChargeLimit) must unlock at 77% even when wired_online=0");
    assert_eq!(ctl.engine.state_snapshot().phase, "idle");
    let _ = fs::remove_dir_all(&base);

    // 2) app_charge bypass_min_soc +2% 恢复回差
    let eval_soc = |ui_soc: i64, was_low_soc: bool| {
        evaluate_app_charge(AppChargeInput {
            enable: true,
            screen_on: true,
            fg_pkg: Some("com.game.demo"),
            rule: Some(AppChargeProfile::Bypass),
            gentle_thermal: 390,
            cap_ma: 3000,
            bypass_min_soc: 20,
            plc_on: false,
            ui_soc,
            mmi_supported: true,
            was_low_soc,
        })
    };
    assert_eq!(eval_soc(19, false).tag, "bypass_low_soc");
    assert_eq!(eval_soc(20, true).tag, "bypass_low_soc");
    assert_eq!(eval_soc(21, true).tag, "bypass_low_soc");
    assert_eq!(eval_soc(22, true).tag, "bypass");
}

#[test]
fn test_v360_p1_08_adsp_vooc_assist_respects_bright_and_screen_off_caps() {
    let (base, env) = make_temp_env("v360_p1_08");
    fs::write(env.log_dir.join(".voocphy_support"), "1\n").unwrap();
    let vd = env.vot_dir.join("VOOC_CURR");
    fs::create_dir_all(&vd).unwrap();
    fs::write(vd.join("force_active"), "0\n").unwrap();
    fs::write(vd.join("force_val"), "0\n").unwrap();
    fs::write(vd.join("status"), "VOOC_CURR: effective=0\n").unwrap();

    let mut ctl = Controller::new(env);
    ctl.disarm_cleanup_for_test();
    ctl.engine.cfg.vooc_enable = 1;
    ctl.engine.cfg.bright_screen_cap_enable = 1;
    ctl.engine.cfg.bright_screen_cap_max = 6200;
    ctl.engine.cfg.screen_off_cap_max = 8500;

    let mk = |now_ms: u64, screen_on: bool| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        screen_on,
        batt: Some(BatteryLog {
            wired_online: 1,
            charge_type: 14,
            wired_vbus_mv: 9200,
            ui_soc: 35,
            vbat_mv: 4100,
            ibat_ma: 8000,
            batt_temp: 350,
            ..Default::default()
        }),
        ..TickObs::default()
    };

    let o_on = ctl.engine.step_tick(&mk(1000, true));
    assert_eq!(o_on.hw.control, ControlOut::AdspAssist { vooc_curr_ma: 6200 });
    assert!(ctl.engine.bright_fcc_active);

    let o_off = ctl.engine.step_tick(&mk(2000, false));
    assert_eq!(o_off.hw.control, ControlOut::AdspAssist { vooc_curr_ma: 8500 });
    assert!(ctl.engine.bright_fcc_active);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_p1_09_proto_switch_gates_vbus_preserves_ovp_and_usb_none_vs_false() {
    let (base, env) = make_temp_env("v360_p1_09");
    let mut ctl = Controller::new(env);
    ctl.disarm_cleanup_for_test();

    let mk = |now_ms: u64, usb: Option<bool>, onl: i64, ct: i64, vbus_mv: i64| TickObs {
        now_ms,
        usb_online: usb,
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        batt: Some(BatteryLog {
            wired_online: onl,
            charge_type: ct,
            wired_vbus_mv: vbus_mv,
            ui_soc: 45,
            vbat_mv: 4150,
            ibat_ma: if onl == 1 { 4000 } else { 0 },
            batt_temp: 355,
            ..Default::default()
        }),
        ..TickObs::default()
    };

    // 1) 进入 PPS Active 并锁存过压回退状态
    let o_pps = ctl.engine.step_tick(&mk(1000, Some(true), 1, 8, 9500));
    assert!(matches!(
        o_pps.hw.control,
        ControlOut::Active {
            proto: FastProto::Pps,
            ..
        }
    ));
    ctl.engine.session.ovp_cap_ma = Some(BusMa(3600));
    ctl.engine.session.ovp_backoff_mv = 20;
    ctl.engine.session.conservative_cell = true;

    // 2) PROTO_SWITCH 切至 UFCS 但 VBUS 尚在 5000mV（未过 v_high_ok）→ 必须先退 Idle 等高压握手，且保留 OVP 锁存
    let o_sw_low = ctl.engine.step_tick(&mk(2000, Some(true), 1, 15, 5000));
    assert!(
        matches!(o_sw_low.hw.control, ControlOut::Released { .. }),
        "PROTO_SWITCH at 5V VBUS must re-gate through Idle instead of direct Active: {:?}",
        o_sw_low.hw.control
    );
    assert_eq!(ctl.engine.session.ovp_cap_ma, Some(BusMa(3600)));
    assert_eq!(ctl.engine.session.ovp_backoff_mv, 20);
    assert!(ctl.engine.session.conservative_cell);

    // VBUS 升至 10800mV 后标准门禁接入 UFCS，且 OVP 上限 3600mA 继续生效
    let o_sw_hi = ctl.engine.step_tick(&mk(3000, Some(true), 1, 15, 10800));
    match o_sw_hi.hw.control {
        ControlOut::Active {
            proto: FastProto::Ufcs,
            bus_ma,
            ..
        } => assert!(bus_ma <= 3600, "OVP cap must survive PROTO_SWITCH, got {}", bus_ma),
        other => panic!("expected UFCS Active after VBUS rose, got {:?}", other),
    }

    // 3) usb_online=None（读失败）+ wired_online=0：安全释放控制票但前 2 拍不退出进程且保留 OVP 锁存，
    //    满 3 拍安全退出进程仍保留 OVP 锁存；只有 Some(false) 真物理拔线才清空 OVP 锁存！
    let o_none1 = ctl.engine.step_tick(&mk(4000, None, 0, 0, 0));
    assert_eq!(o_none1.exit_code, None, "1st usb_online=None hit must retry without exit");
    assert_eq!(ctl.engine.session.ovp_cap_ma, Some(BusMa(3600)));
    let o_none2 = ctl.engine.step_tick(&mk(4500, None, 0, 0, 0));
    assert_eq!(o_none2.exit_code, None, "2nd usb_online=None hit must retry without exit");
    assert_eq!(ctl.engine.session.ovp_cap_ma, Some(BusMa(3600)));
    let o_none3 = ctl.engine.step_tick(&mk(5000, None, 0, 0, 0));
    assert_eq!(o_none3.exit_code, Some(1));
    assert!(matches!(o_none3.hw.control, ControlOut::Released { .. }));
    assert_eq!(
        ctl.engine.session.ovp_cap_ma,
        Some(BusMa(3600)),
        "usb_online=None safety exit must preserve OVP latch"
    );

    let _ = ctl.engine.step_tick(&mk(6000, Some(false), 0, 0, 0));
    assert_eq!(ctl.engine.session.ovp_cap_ma, None);
    assert_eq!(ctl.engine.session.ovp_backoff_mv, 0);
    assert!(!ctl.engine.session.conservative_cell);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_p1_13_daemon_robustness_suite() {
    use crate::service::cleanup_transient_files;
    use crate::sys::{should_kill_module_role, DirLock};

    let (base, env) = make_temp_env("v360_p1_13");

    // 1) conf_read_path：cvchg.conf 不存在而旧 menghua_ace5pro.conf 存在时指向旧配置
    fs::remove_file(&env.conf_path).unwrap();
    let legacy_conf = env.mod_dir.join("menghua_ace5pro.conf");
    fs::write(&legacy_conf, "THERMAL_TARGET=430\n").unwrap();
    assert_eq!(env.conf_read_path(), legacy_conf);

    // 2) conf_update_keys：仅 NotFound 按新建处理，遇 IsADirectory 等其他读错必须直接返回 false
    fs::remove_file(&legacy_conf).unwrap();
    fs::create_dir_all(&env.conf_path).unwrap();
    assert!(!conf_update_keys(&env, &["THERMAL_TARGET=430".into()], false));
    assert!(env.conf_path.is_dir());
    fs::remove_dir_all(&env.conf_path).unwrap();
    assert!(conf_update_keys(&env, &["THERMAL_TARGET=430".into()], false));
    assert!(env.conf_path.is_file());

    // 3) DirLock：锁目录被存活非模块进程（PID 1）冒名占用时校验 cmdline 回收孤儿锁
    let lock_dir = base.join("test_orphan.lock");
    fs::create_dir_all(&lock_dir).unwrap();
    fs::write(lock_dir.join("pid"), "1\n").unwrap();
    let guard = DirLock::acquire(lock_dir.clone(), 6);
    assert!(guard.is_some(), "DirLock must reclaim lock held by foreign PID 1");
    drop(guard);

    // 4) cleanup_transient_files：必须同步清除 .dt_chg_fv 与 .touch_loop.pid
    let dt_fv = env.log_dir.join(".dt_chg_fv");
    let tl_pid = env.touch_loop_pid_file();
    fs::write(&dt_fv, "4560\n").unwrap();
    fs::write(&tl_pid, "99999\n").unwrap();
    cleanup_transient_files(&env, false);
    assert!(!dt_fv.exists());
    assert!(!tl_pid.exists());

    // 5) should_kill_module_role：卸载/停服务（include_service=true）覆盖全部子守护角色
    for role in ["service", "run", "wait", "touch", "low-batt", "display-oc"] {
        assert!(should_kill_module_role(role, true), "role {} must be killed", role);
    }
    assert!(!should_kill_module_role("touch", false));
    assert!(!should_kill_module_role("low-batt", false));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_p1_14_default_conf_pps_55w_5000ma_and_non_pkr110_safe_defaults() {
    let (base, env) = v301_1b_pkr110_env("v360_p1_14", Some(3000), Some("DTBO_PPS_5A=0\n"));

    // 1) PKR110（Ace 5 Pro，pps_55w_unlockable=true）：默认 pps_cap_max=5000，解容与触控默认开启
    let pol_pkr = DevicePolicy::resolve(&env, 0);
    assert!(pol_pkr.pps_55w_unlockable);
    let cfg_pkr = Config::default_for(&pol_pkr);
    assert_eq!(cfg_pkr.pps_cap_max, 5000);
    assert_eq!(cfg_pkr.shutdown_enable, 1);
    assert_eq!(cfg_pkr.touch_enable, 1);

    // 显式关闭 PPS_55W_KO_ENABLE=0 且省略 PPS_CAP_MAX 时回落原厂 3000mA
    let cfg_pkr_off = Config::parse_str_for("PPS_55W_KO_ENABLE=0\n", &pol_pkr);
    assert_eq!(cfg_pkr_off.pps_cap_max, 3000);

    // 2) 非 PKR110 外机（PJZ110）：默认关闭解容与触控；若外机具备 pps_55w_unlockable 同样默认 5000mA
    fs::write(env.log_dir.join(".device_model"), "hw1:PJZ110\n").unwrap();
    let mut pol_ext = DevicePolicy::resolve(&env, 0);
    let cfg_ext = Config::default_for(&pol_ext);
    assert_eq!(cfg_ext.shutdown_enable, 0);
    assert_eq!(cfg_ext.touch_enable, 0);

    pol_ext.pps_cap_max = BusMa(3000);
    pol_ext.pps_55w_unlockable = true;
    let cfg_ext_55w = Config::default_for(&pol_ext);
    assert_eq!(cfg_ext_55w.pps_cap_max, 5000);
    assert_eq!(cfg_ext_55w.shutdown_enable, 0);
    assert_eq!(cfg_ext_55w.touch_enable, 0);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_p1_10_12_customize_and_update_binary_offline_contracts() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let customize = fs::read_to_string(repo.join("customize.sh")).unwrap();
    let update_bin =
        fs::read_to_string(repo.join("META-INF/com/google/android/update-binary")).unwrap();
    let uninstall = fs::read_to_string(repo.join("uninstall.sh")).unwrap();
    let action = fs::read_to_string(repo.join("action.sh")).unwrap();
    let mod_yaml = fs::read_to_string(repo.join("module.yaml")).unwrap();

    // MHT-P1-10：customize.sh 补齐 low_batt 6 个真实恢复文件 + conflict_decisions.conf + 先退役再刷新 + 双写 .shell_prefs_mig
    for required in [
        "devicepolicy.orig.xml",
        ".devicepolicy.orig",
        ".devicepolicy.applied",
        ".devicepolicy.ver",
        ".devicepolicy.fp",
        ".low_batt_faked",
        "conflict_decisions.conf",
        "$MODPATH/logs/.shell_prefs_mig",
        "$_old_mod_dir/logs/.shell_prefs_mig",
    ] {
        assert!(
            customize.contains(required),
            "customize.sh missing required migration contract: {}",
            required
        );
    }
    let pos_retire = customize
        .find("rm -rf \"$_old_mod_dir/preinit\"")
        .expect("old preinit removal in customize.sh");
    let pos_refresh = customize
        .rfind("initrc refresh")
        .expect("ksud initrc refresh in customize.sh");
    assert!(
        pos_retire < pos_refresh,
        "S4.6 old preinit removal/retire must happen BEFORE S4.5 ksud initrc refresh"
    );

    // MHT-P1-12：update-binary 默认 menghua_tempo、备份还原 preinit/preinit.conf、逐项核验后才删备份
    assert!(update_bin.contains("_modid=menghua_tempo"));
    assert!(update_bin.contains("preinit/preinit.conf"));
    assert!(update_bin.contains("_restore_ok=1"));

    // 第 6 板块：uninstall.sh 先删 $MODDIR/preinit 再刷 ksud initrc refresh，action.sh 守卫 $0，module.yaml 放行 Android 14 (API 34)
    let pos_rm_preinit = uninstall
        .find("rm -rf \"$MODDIR/preinit\"")
        .expect("uninstall.sh rm preinit");
    let pos_uninst_refresh = uninstall
        .find("initrc refresh")
        .expect("uninstall.sh ksud initrc refresh");
    assert!(pos_rm_preinit < pos_uninst_refresh);
    assert!(action.contains("case \"$0\" in"));
    assert!(mod_yaml.contains("androidMinApi: 34"));
}

#[test]
fn test_v360_p1_11_low_batt_xml_attr_preserve_pid_fail_closed_and_parent_gone_reset() {
    use crate::low_batt::{
        applied_file, handle_parent_gone, is_xml_effectively_empty, low_batt_argv_is_ours,
        native_restore, orig_state_file, HoldRuntime,
    };

    // 1) 结构化 XML 空判定：含属性/自闭合子元素绝不判空
    assert!(is_xml_effectively_empty(""));
    assert!(is_xml_effectively_empty("<?xml version=\"1.0\" encoding=\"utf-8\"?><!-- c --><map/>"));
    assert!(is_xml_effectively_empty("<filter-conf>\n  \n</filter-conf>"));
    assert!(!is_xml_effectively_empty(
        "<filter-conf><item name=\"keep_other\" value=\"true\"/></filter-conf>"
    ));
    assert!(!is_xml_effectively_empty(
        "<boolean name=\"keep_attr\" value=\"true\" />"
    ));

    // 2) absent 还原：移除我方键后若仍有纯属性自闭合子节点，必须保留文件且清标记；若仅剩空根则安全删除
    let (base, mut env) = make_temp_env("v360_p1_11");
    env.dry_run = true;
    let xml_keep = base.join("policy_keep.xml");
    fs::write(
        &xml_keep,
        "<?xml version=\"1.0\"?><root><item name=\"oplus_diable_super_power_saving_mode\">true</item><item name=\"other_rule\" enable=\"1\"/></root>",
    )
    .unwrap();
    fs::write(orig_state_file(&env), "absent\n").unwrap();
    fs::write(applied_file(&env), "").unwrap();
    assert!(native_restore(&env, &xml_keep));
    assert!(
        xml_keep.is_file(),
        "XML with remaining attribute-only child must NOT be deleted"
    );
    let kept_body = fs::read_to_string(&xml_keep).unwrap();
    assert!(kept_body.contains("other_rule") && !kept_body.contains("oplus_diable_super_power_saving_mode"));

    let xml_empty = base.join("policy_empty.xml");
    fs::write(
        &xml_empty,
        "<?xml version=\"1.0\"?><root><item name=\"oplus_diable_super_power_saving_mode\">true</item></root>",
    )
    .unwrap();
    fs::write(orig_state_file(&env), "absent\n").unwrap();
    fs::write(applied_file(&env), "").unwrap();
    assert!(native_restore(&env, &xml_empty));
    assert!(!xml_empty.exists(), "truly empty root XML under absent state must be removed");

    // 3) low_batt_argv_is_ours Fail-Closed：空 cmdline 或其他进程一律 false
    let md = "/data/adb/modules/menghua_tempo";
    assert!(!low_batt_argv_is_ours(md, None));
    assert!(!low_batt_argv_is_ours(md, Some(&[])));
    assert!(!low_batt_argv_is_ours(
        md,
        Some(&[format!("{}/bin/menghua_core", md), "service".into()])
    ));
    assert!(low_batt_argv_is_ours(
        md,
        Some(&[
            format!("{}/bin/menghua_core", md),
            "low-batt".into(),
            "--parent".into(),
            "123".into()
        ])
    ));

    // 4) HoldRuntime 父进程消亡时（parent_alive=false）若处于 faked 态必须先复位 dumpsys battery reset
    let mut env_live = env.clone();
    env_live.dry_run = false;
    let mock_dumpsys = base.join("mock_dumpsys.sh");
    let ds_log = base.join("dumpsys_calls.log");
    fs::write(
        &mock_dumpsys,
        format!("#!/bin/sh\necho \"$*\" >> \"{}\"\nexit 0\n", ds_log.display()),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&mock_dumpsys, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let mut rt = HoldRuntime { faked: true, ..Default::default() };
    fs::write(env_live.log_dir.join(".low_batt_faked"), "1\n").unwrap();
    assert!(!handle_parent_gone(&env_live, true, &mock_dumpsys, &mut rt));
    assert!(rt.faked);
    // 下一拍 parent_alive=false → 必须立即执行 battery reset 并清除标记
    assert!(handle_parent_gone(&env_live, false, &mock_dumpsys, &mut rt));
    assert!(!rt.faked);
    assert!(!env_live.log_dir.join(".low_batt_faked").exists());
    let calls = fs::read_to_string(&ds_log).unwrap_or_default();
    assert!(
        calls.contains("battery reset"),
        "parent death while faked must invoke dumpsys battery reset, got:\n{}",
        calls
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_p1_15_webui_receipts_rc7_orphan_preinit_vol_reboot_conflict_dir_and_uv_1s() {
    let (base, env) = make_temp_env("v360_p1_15");

    // 1) 音量 NEED_REBOOT 修复：已存在 system.prop 时仅改温控 NEED_REBOOT=0；改音量步进 NEED_REBOOT=1 + saved_pending_reboot
    let _ = crate::volume::sync_media_volume_prop(&env, 30);
    let (rc1, out1) = dispatch_webui(&env, &["set_conf".into(), "THERMAL_TARGET=440".into()]);
    assert_eq!(rc1, 0, "{}", out1);
    assert!(out1.contains("NEED_REBOOT=0\n"), "{}", out1);
    assert!(out1.contains("APPLY_STAGE=saved_and_applied\n"), "{}", out1);

    let (rc2, out2) = dispatch_webui(&env, &["set_conf".into(), "MEDIA_VOLUME_STEPS=45".into()]);
    assert_eq!(rc2, 0, "{}", out2);
    assert!(out2.contains("VOLUME_SYNC_OK=1\n"), "{}", out2);
    assert!(out2.contains("NEED_REBOOT=1\n"), "{}", out2);
    assert!(
        out2.contains("APPLY_STAGE=saved_pending_reboot\n"),
        "volume change must report saved_pending_reboot:\n{}",
        out2
    );

    // 2) 门禁拒绝 lz4kds 回退算法时同步清理残留孤儿 preinit/ 目录
    let orphan_preinit = env.mod_dir.join("preinit");
    fs::create_dir_all(&orphan_preinit).unwrap();
    fs::write(
        orphan_preinit.join("preinit.conf"),
        "insmod oplus_bsp_hybridswap_zram.ko zram_algo=lz4kds\n",
    )
    .unwrap();
    // PJZ110 外机门禁不支持内置 LZ4KDS → blocked 回退 zstd 并清孤儿 preinit/
    let (rc3, out3) = dispatch_webui(
        &env,
        &[
            "set_conf".into(),
            "ZRAM_ENABLE=1".into(),
            "ZRAM_ALGO=lz4kds".into(),
        ],
    );
    assert_eq!(rc3, 0, "{}", out3);
    assert!(out3.contains("ZRAM_LZ4KDS_ACTION=blocked\n"), "{}", out3);
    assert!(
        !orphan_preinit.exists(),
        "orphan preinit/ directory must be cleaned up when lz4kds is blocked and reverted"
    );

    // 3) cmd_proto_preset 在 CHARGE_ENABLE=0 时绝不偷偷改写硬件协议禁用节点
    let _ = dispatch_webui(&env, &["set_conf".into(), "CHARGE_ENABLE=0".into()]);
    fs::write(env.usb_online_file.as_path(), "0\n").unwrap();
    fs::write(env.vot_dir.join("VOOC_DISABLE/force_active"), "0\n").unwrap();
    fs::write(env.vot_dir.join("PPS_DISABLE/force_active"), "0\n").unwrap();
    let (rc_pp, out_pp) = dispatch_webui(
        &env,
        &["proto_preset".into(), "set".into(), "ufcs".into()],
    );
    assert_eq!(rc_pp, 0, "{}", out_pp);
    assert_eq!(
        read_trimmed(&env.vot_dir.join("VOOC_DISABLE/force_active")).as_deref(),
        Some("0"),
        "proto_preset must NOT touch hardware disable votables while CHARGE_ENABLE=0"
    );

    // 4) touch_names 读写保留含 `#` 的应用显示名不截断
    let (rc_tnw, out_tnw) = dispatch_webui(
        &env,
        &[
            "touch_names".into(),
            "setname".into(),
            "com.demo.csharp".into(),
            "C# Studio #1".into(),
        ],
    );
    assert_eq!(rc_tnw, 0, "{}", out_tnw);
    let (rc_tnr, out_tnr) = dispatch_webui(&env, &["touch_names".into(), "list".into()]);
    assert_eq!(rc_tnr, 0, "{}", out_tnr);
    assert!(
        out_tnr.contains("NAME_1_PKG=com.demo.csharp\nNAME_1_VAL=C# Studio #1\n"),
        "app name containing '#' must not be truncated:\n{}",
        out_tnr
    );

    // 5) uv_unlock 1S 拓扑（PKB110，voltage_now=4200mV）同步解容成功，不被 S2 硬编码误伤
    let (base1s, env1s) = make_temp_env("v360_p1_15_1s");
    fs::write(env1s.log_dir.join(".device_model"), "hw1:PKB110\n").unwrap();
    fs::write(env1s.ps_batt_dir.join("voltage_max_design"), "4500000\n").unwrap();
    fs::write(env1s.ps_batt_dir.join("voltage_now"), "4200000\n").unwrap();
    assert!(conf_write_default(&env1s, true));
    for node in [
        "GAUGE_SHUTDOWN_VOLTAGE",
        "GAUGE_TERM_VOLTAGE",
        "TARGET_SHUTDOWN_VOLTAGE",
        "TARGET_TERM_VOLTAGE",
    ] {
        let d = env1s.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
        fs::write(d.join("status"), format!("{}: effective=0\n", node)).unwrap();
    }
    let (rc_uv, out_uv) = dispatch_webui(
        &env1s,
        &[
            "set_conf".into(),
            "SHUTDOWN_ENABLE=1".into(),
            "GAUGE_SHUTDOWN_VOLTAGE=2750".into(),
        ],
    );
    assert_eq!(rc_uv, 0, "{}", out_uv);
    assert_eq!(
        read_trimmed(&env1s.vot_dir.join("GAUGE_SHUTDOWN_VOLTAGE/force_val")).as_deref(),
        Some("2750")
    );

    let _ = fs::remove_dir_all(&base);
    let _ = fs::remove_dir_all(&base1s);
}

#[test]
fn test_v360_p2_priv_bundle_midline_kv_identifiers_pkg_anonymizer_and_fallback() {
    use crate::bundle::{export_diag_bundle, redact_line};

    // 1) 行中段敏感键值、连字符 MAC、ICCID、真实 IPv4 全面脱敏
    let raw_mid = "tag=chg serialno=REALSN9988 battery_sn: BAT776655 sn=DEV112233 iccid=89860123456789012345 mac=AA-BB-CC-DD-EE-FF peer=192.168.31.88 ok=1";
    let red_mid = redact_line(raw_mid);
    for secret in [
        "REALSN9988",
        "BAT776655",
        "DEV112233",
        "89860123456789012345",
        "AA-BB-CC-DD-EE-FF",
        "192.168.31.88",
    ] {
        assert!(
            !red_mid.contains(secret),
            "secret {} leaked in redacted line: {}",
            secret,
            red_mid
        );
    }
    assert!(red_mid.contains("tag=chg") && red_mid.contains("ok=1"), "{}", red_mid);

    // 2) 总控微调 #2：四段系统版本号 / ROM / 内核 / OTA 属性上下文零误伤
    for ver_line in [
        "ro.build.display.id=PKR110_16.0.3.200",
        "ro.vendor.oplus.rom=16.0.3.200",
        "ROM=ColorOS 16.0.10.500",
        "vermagic=6.6.118.1 SMP preempt mod_unload aarch64",
        "OTA_CUR_BUILD=16.0.3.200",
    ] {
        assert_eq!(
            redact_line(ver_line),
            ver_line,
            "four-segment system version must NOT be mis-redacted as IPv4: {}",
            ver_line
        );
    }

    // 3) 诊断包第三方应用包名与中文名稳定匿名化 + 主目录不可写自动回退 env.export_dir
    let (base, env) = make_temp_env("v360_p2_priv");
    fs::write(
        env.mod_dir.join("app_charge_rules.conf"),
        "com.miHoYo.Yuanshen=bypass\ncom.oplus.battery=default\n",
    )
    .unwrap();
    fs::write(
        env.mod_dir.join("touch_apps.conf"),
        "com.miHoYo.Yuanshen=720\n",
    )
    .unwrap();
    fs::write(
        env.mod_dir.join("app_names.conf"),
        "com.miHoYo.Yuanshen=原神\ncom.oplus.battery=电池\n",
    )
    .unwrap();
    fs::write(
        env.state_file(),
        "PHASE=bypass\nAPP_CHARGE_ACTIVE=1\nAPP_CHARGE_FG_PKG=com.miHoYo.Yuanshen\nAPP_CHARGE_PROFILE=bypass\n",
    )
    .unwrap();

    // 将 MHT_DIAG_OUT_DIR 指向一个普通文件路径（使其作为目录建子文件必失败），验证自动回退 env.export_dir
    let unwritable_target = base.join("occupied_by_file");
    fs::write(&unwritable_target, b"not_a_dir").unwrap();
    std::env::set_var("MHT_DIAG_OUT_DIR", &unwritable_target);
    let rep = export_diag_bundle(&env, None, false).expect("fallback to env.export_dir must succeed");
    std::env::remove_var("MHT_DIAG_OUT_DIR");
    assert!(rep.path.starts_with(&env.export_dir));

    let ex = base.join("extracted_priv");
    fs::create_dir_all(&ex).unwrap();
    assert!(Command::new("tar")
        .args(["-xzf", rep.path.to_str().unwrap(), "-C", ex.to_str().unwrap()])
        .status()
        .unwrap()
        .success());

    let rules_txt = fs::read_to_string(ex.join("04_config/app_charge_rules.conf")).unwrap();
    let names_txt = fs::read_to_string(ex.join("04_config/app_names.conf")).unwrap();
    let state_txt = fs::read_to_string(ex.join("02_state/state")).unwrap();

    for txt in [&rules_txt, &names_txt, &state_txt] {
        assert!(
            !txt.contains("com.miHoYo.Yuanshen") && !txt.contains("原神"),
            "third-party package/display name must be anonymized:\n{}",
            txt
        );
    }
    assert!(rules_txt.contains("app_001=bypass"), "{}", rules_txt);
    assert!(rules_txt.contains("com.oplus.battery=default"), "{}", rules_txt);
    assert!(names_txt.contains("app_001=[APP_NAME_001]"), "{}", names_txt);
    assert!(state_txt.contains("APP_CHARGE_FG_PKG=app_001"), "{}", state_txt);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_p1_17_and_sec6_csv_5col_cache_batt_health_path_and_tfg_derating() {
    use crate::control::thresholds::TfgStat;

    let (base, mut env) = make_temp_env("v360_p1_17_sec6");

    // 1) 总控微调 #1：webui/csv.rs 5 列输出
    //    - estCapMah 复用 align_est_fcc 对齐 2S 双电芯整机等效容量（2335 * 2 = 4670 mAh，绝非单串半值 ~2335）；
    //    - peakVbatV 统一输出单芯峰值电压（4480mV -> 4.48，绝不乘 series 变成 8.96）。
    let csv_name = "cvchg-run-1700099999.csv";
    let mut buf = String::from(
        "epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n1700090000.0,init,,,,,,,start series=2S\n",
    );
    // 41 个采样点（40 段 × 60s = 2400s = 2/3 h），SOC 10% -> 90%（ΔSOC = 80%），恒流 2802mA：
    // 单串积分 mah = 2802 * (2/3) = 1868 mAh -> raw_est = 1868 * 100 / 80 = 2335 mAh -> 2S 对齐后 = 4670 mAh；
    // 峰值温度 425（42.5°C），单芯峰值电压 4480mV（4.48V）。
    for i in 0..=40i64 {
        let ts = 1_700_090_000 + i * 60;
        let soc = 10 + i * 2;
        let vbat = if i == 40 { 4480 } else { 4100 + i * 8 };
        let temp = if i == 30 { 425 } else { 360 + i };
        buf.push_str(&format!(
            "{}.0,{},{},2802,{},10800,15,2802,\n",
            ts, soc, vbat, temp
        ));
    }
    fs::write(env.log_dir.join(csv_name), &buf).unwrap();

    let (rc_d, diag) = dispatch_webui(&env, &["diag".into()]);
    assert_eq!(rc_d, 0);
    let expected_line = format!("CSV={}|41|4670|42.5|4.48", csv_name);
    assert!(
        diag.lines().any(|l| l == expected_line),
        "expected exact 2S-aligned estCapMah & single-cell peakVbatV line `{}`, got:\n{}",
        expected_line,
        diag
    );
    let cache_txt = fs::read_to_string(env.csv_cache_file()).unwrap();
    assert!(cache_txt.starts_with("#v3\n"), "{}", cache_txt);

    // 2) BC06：batt_health 正缓存必须核对当前探测出的 term_coeff 路径与缓存路径一致
    env.boot_id_file = base.join("boot_id");
    fs::write(&env.boot_id_file, "boot-uuid-001\n").unwrap();
    let dir_a = env.dt_root.join("soc/oplus,mms_gauge/batt_model_a");
    fs::create_dir_all(&dir_a).unwrap();
    let p_a = dir_a.join("deep_spec,term_coeff");
    // 3 列 × 4 字节 big-endian i32：(3_000_000uV, 100mAh, 2%)
    let mut row_a = Vec::new();
    for v in [3_000_000i32, 100, 2] {
        row_a.extend_from_slice(&v.to_be_bytes());
    }
    fs::write(&p_a, &row_a).unwrap();
    let kv1 = crate::batt_health::status_kv(&env, &Config::default(), CellSeries::S2, &[], |_| None);
    assert!(kv1.contains("BATT_TERM_COEFF_OK=1\n"), "{}", kv1);

    // 同一 dt_root + boot_id 下删除节点 A、换上同字节长度但内容不同的新路径 B → 绝不能命中 A 的旧正缓存！
    fs::remove_dir_all(&dir_a).unwrap();
    let dir_b = env.dt_root.join("soc/oplus,mms_gauge/batt_model_b");
    fs::create_dir_all(&dir_b).unwrap();
    let p_b = dir_b.join("deep_spec,term_coeff");
    let mut row_b = Vec::new();
    for v in [2_800_000i32, 450, 8] {
        row_b.extend_from_slice(&v.to_be_bytes());
    }
    fs::write(&p_b, &row_b).unwrap();
    let kv2 = crate::batt_health::status_kv(&env, &Config::default(), CellSeries::S2, &[], |_| None);
    assert!(kv2.contains("BATT_TERM_COEFF_OK=1\n"), "{}", kv2);
    let cached_after =
        fs::read_to_string(env.log_dir.join(crate::batt_health::TERM_COEFF_CACHE_FILE))
            .unwrap_or_default();
    assert!(
        cached_after.contains("batt_model_b"),
        "term_coeff cache must refresh when probed path changes:\n{}",
        cached_after
    );

    // 3) BC05：TFG_DERATING 仅在 tfg_protect 真实压低上限（< cap_ma）时才为 true
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let obs_cool_tfg = TickObs {
        now_ms: 1000,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        tfg_stat: Some(TfgStat {
            ok: true,
            temp_01c: Temp01C(650),
            seq: 1,
        }),
        batt: Some(BatteryLog {
            wired_online: 1,
            charge_type: 15,
            wired_vbus_mv: 10800,
            ui_soc: 40,
            vbat_mv: 4100,
            ibat_ma: 5000,
            batt_temp: 350,
            ..Default::default()
        }),
        ..TickObs::default()
    };
    let _ = ctl.engine.step_tick(&obs_cool_tfg);
    assert!(!ctl.engine.state_snapshot().tfg_derating);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_chief_stitch_delayed_apk_swap_self_heal_and_ops_read_err() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cust = fs::read_to_string(repo.join("customize.sh")).expect("read customize.sh");
    let pos_perm = cust
        .find("set_perm_recursive \"$MODPATH/bin\"")
        .expect("set_perm_recursive bin");
    let pos_uninstall = cust
        .find("pm uninstall com.menghua.ace5pro")
        .expect("delayed pm uninstall");
    assert!(
        pos_uninstall > pos_perm,
        "S4.7 pm uninstall must run AFTER set_perm_recursive bin to prevent online-update self-kill truncation"
    );
    assert!(
        cust.contains("sleep 3; pm uninstall com.menghua.ace5pro"),
        "pm uninstall must be detached and delayed so ksud finishes cleanly"
    );

    for sh_name in ["service.sh", "post-fs-data.sh"] {
        let txt = fs::read_to_string(repo.join(sh_name)).expect("read boot wrapper");
        assert!(
            txt.contains("chmod 0755 \"$CORE\""),
            "{} must self-heal execute bit on menghua_core",
            sh_name
        );
    }

    // app_charge_rules list 遭遇非 NotFound 读错时必须返回 read_failed 而非伪造 RULE_COUNT=0
    let (base, env) = make_temp_env("chief_stitch_ops_err");
    fs::create_dir_all(env.mod_dir.join("app_charge_rules.conf")).unwrap();
    let (rc, out) = crate::webui::dispatch_webui(
        &env,
        &["app_charge_rules".into(), "list".into()],
    );
    assert_eq!(rc, 1, "app_charge_rules list must fail on IO error: {}", out);
    assert!(out.contains("CODE=read_failed"), "unexpected out: {}", out);

    // cmd_touch_apps 多关键词 `|` + 大小写不敏感匹配：中文搜「崩坏」仅匹配本机已装包，不混入未装别名
    assert!(crate::webui::pkg_matches_keyword(
        "com.miHoYo.hkrpg",
        "崩坏|com.miHoYo.hkrpg|com.miHoYo.bh3"
    ));
    assert!(crate::webui::pkg_matches_keyword(
        "com.miHoYo.hkrpg",
        "mihoyo"
    ));
    assert!(!crate::webui::pkg_matches_keyword(
        "com.tencent.mm",
        "崩坏|com.miHoYo.hkrpg|com.miHoYo.bh3"
    ));

    let _ = fs::remove_dir_all(&base);
}

// ============================================================================
// V3.6.0 Wave 1 / W1-A（F02 / F08 / F05 / N06）后端全量回归单测
// ============================================================================

#[test]
fn test_v360_w1a_f02_reason_timeline_ring_sanitize_boot_and_controller_dedup() {
    use crate::webui::timeline::{
        append_event, record_boot_if_changed, signed_pack_mw, TimelineEntry, TimelineEventKind,
        TIMELINE_MAX_LINES,
    };

    let (base, env) = make_temp_env("v360_w1a_f02_tl");

    // 1) 文件不存在时返 TL_COUNT=0
    let (rc0, out0) = dispatch_webui(&env, &["reason_timeline".into()]);
    assert_eq!(rc0, 0);
    assert_eq!(out0, "RESULT=ok\nTL_COUNT=0\n");

    // 2) power_mw 符号口径：2S 乘 2，充电为正、净放电为负
    let batt_chg = BatteryLog {
        vbat_mv: 4200,
        ibat_raw: -5000,
        ibat_ma: 5000,
        discharging: false,
        ..Default::default()
    };
    let batt_dis = BatteryLog {
        vbat_mv: 4100,
        ibat_raw: 1200,
        ibat_ma: 1200,
        discharging: true,
        ..Default::default()
    };
    assert_eq!(signed_pack_mw(CellSeries::S2, &batt_chg), 42_000);
    assert_eq!(signed_pack_mw(CellSeries::S2, &batt_dis), -9_840);
    assert_eq!(signed_pack_mw(CellSeries::S1, &batt_chg), 21_000);

    // 3) boot_id 断点：首次仅记录不发 boot，换 boot_id 后补写 1 条 boot 断点，同 boot_id 不重复写
    fs::write(&env.boot_id_file, "boot-uuid-1111\n").unwrap();
    assert!(!record_boot_if_changed(&env));
    assert!(!env.reason_timeline_file().exists());
    assert_eq!(
        fs::read_to_string(env.timeline_boot_id_file()).unwrap().trim(),
        "boot-uuid-1111"
    );
    fs::write(&env.boot_id_file, "boot-uuid-2222\n").unwrap();
    assert!(record_boot_if_changed(&env));
    assert!(!record_boot_if_changed(&env));
    let (rc_b, out_b) = dispatch_webui(&env, &["reason_timeline".into()]);
    assert_eq!(rc_b, 0);
    assert!(out_b.contains("TL_COUNT=1\n"), "{}", out_b);
    assert!(out_b.contains("|boot|boot|reboot|0|0|0|0\n"), "{}", out_b);

    // 4) 字段清洗（'|' / '\r' / '\n'）与 64 行环形上限 + 倒序输出 + limit 钳位
    for i in 1..=70u64 {
        let phase = if i == 70 { "engaged|bad\n" } else { "engaged" };
        let reason = if i == 70 { "mod_thermal|hot\r\n" } else { "normal_fast" };
        assert!(append_event(
            &env,
            &TimelineEntry {
                epoch: 1_700_000_000 + i,
                kind: TimelineEventKind::Change,
                phase,
                limit_reason: reason,
                proto: 15,
                power_mw: (i as i64) * 1000,
                temp01: 365,
                soc: 50,
            }
        ));
    }
    let raw_lines: Vec<String> = fs::read_to_string(env.reason_timeline_file())
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(raw_lines.len(), TIMELINE_MAX_LINES);
    assert!(raw_lines.first().unwrap().starts_with("1700000007|"));
    assert!(raw_lines.last().unwrap().starts_with("1700000070|"));

    // limit=10 倒序，最新在前，且 '|' / '\r\n' 已清洗保证严格 8 段
    let (rc10, out10) = dispatch_webui(&env, &["reason_timeline".into(), "10".into()]);
    assert_eq!(rc10, 0);
    assert!(out10.contains("TL_COUNT=10\n"), "{}", out10);
    let tl1 = out10
        .lines()
        .find_map(|l| l.strip_prefix("TL_1="))
        .expect("TL_1");
    assert_eq!(tl1.split('|').count(), 8, "sanitized 8 cols: {}", tl1);
    assert!(tl1.starts_with("1700000070|change|engaged/bad|mod_thermal/hot|15|70000|365|50"));
    let tl10 = out10
        .lines()
        .find_map(|l| l.strip_prefix("TL_10="))
        .expect("TL_10");
    assert!(tl10.starts_with("1700000061|"), "{}", tl10);

    // limit=0 钳位 1，limit=999 钳位 64
    let (_, out_min) = dispatch_webui(&env, &["reason_timeline".into(), "0".into()]);
    assert!(out_min.contains("TL_COUNT=1\n"), "{}", out_min);
    let (_, out_max) = dispatch_webui(&env, &["reason_timeline".into(), "999".into()]);
    assert!(out_max.contains("TL_COUNT=64\n"), "{}", out_max);

    // 5) Controller 事件驱动跳变去重：相同 (phase, limit_reason, proto) 不重复写盘，变更加一条
    let _ = fs::remove_file(env.reason_timeline_file());
    let mut ctl = crate::control::Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.engine.batt = BatteryLog {
        wired_online: 1,
        charge_type: 15,
        vbat_mv: 4200,
        ibat_ma: 4000,
        batt_temp: 350,
        ui_soc: 45,
        ..Default::default()
    };
    ctl.record_timeline_if_changed(true);
    ctl.record_timeline_if_changed(false);
    ctl.record_timeline_if_changed(false);
    let n1 = fs::read_to_string(env.reason_timeline_file())
        .unwrap()
        .lines()
        .count();
    assert_eq!(n1, 1, "unchanged tick must not append duplicate timeline row");
    ctl.engine.batt.charge_type = 8;
    ctl.record_timeline_if_changed(false);
    let content2 = fs::read_to_string(env.reason_timeline_file()).unwrap();
    let lines2: Vec<&str> = content2.lines().collect();
    assert_eq!(lines2.len(), 2);
    assert!(lines2[0].contains("|connect|"));
    assert!(lines2[1].contains("|change|") && lines2[1].contains("|8|"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_w1a_f08_temp_session_status_clear_guards_and_write_err() {
    let (base, env) = make_temp_env("v360_w1a_f08_sess");
    fs::write(&env.usb_online_file, "1\n").unwrap();
    fs::write(&env.mmi_file, "1\n").unwrap();
    // 准备带电池在线与 SOC=88 的 mock battery_log
    fs::write(
        &env.content_file,
        ",350,350,4200,4195,-4000,88,88,1,15,0,3400,10800,88,1,4560,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    // 准备协议禁用投票节点（初始全启用：force_active=0）
    for n in ["UFCS_DISABLE", "VOOC_DISABLE", "PPS_DISABLE"] {
        let d = env.vot_dir.join(n);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
    }

    // 1) 开启 CHARGE_LIMIT_ENABLE=1 (85%)、开启 temp_full + proto_preset=pps
    let (rc_c, _) = dispatch_webui(
        &env,
        &[
            "set_conf".into(),
            "CHARGE_LIMIT_ENABLE=1".into(),
            "CHARGE_LIMIT_SOC=85".into(),
        ],
    );
    assert_eq!(rc_c, 0);
    assert!(crate::charge_limit::set_temp_full(&env, true));
    assert!(crate::proto_preset::proto_preset_set(
        &env,
        crate::proto_preset::ProtoPreset::Pps
    ));

    // status 应报 TEMP_SESSION_ACTIVE=1 & TEMP_SESSION_ITEMS=temp_full,proto_pps
    let (rc_s, st1) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc_s, 0);
    assert!(st1.contains("TEMP_SESSION_ACTIVE=1\n"), "{}", st1);
    assert!(
        st1.contains("TEMP_SESSION_ITEMS=temp_full,proto_pps\n"),
        "{}",
        st1
    );
    assert!(st1.contains("CHARGE_SESSION_ID=\n"), "{}", st1);

    // 2) 调用 temp_session_clear：一次性清 temp_full + proto_pps，
    //    持久配置 CHARGE_LIMIT_ENABLE=1 在 88% SOC 生效 -> 留在 REMAINING_ITEMS=charge_limit_hold 且不改 conf
    let (rc_clr, out_clr) = dispatch_webui(&env, &["temp_session_clear".into()]);
    assert_eq!(rc_clr, 0, "{}", out_clr);
    assert!(
        out_clr.contains("CLEARED_ITEMS=temp_full,proto_pps\n"),
        "{}",
        out_clr
    );
    assert!(
        out_clr.contains("REMAINING_ITEMS=charge_limit_hold\n"),
        "{}",
        out_clr
    );
    assert!(out_clr.contains("SESSION_ID=\n"), "{}", out_clr);
    assert!(!crate::charge_limit::temp_full_active(&env));
    assert_eq!(
        crate::proto_preset::proto_preset_read(&env),
        crate::proto_preset::ProtoPreset::Auto
    );
    // 持久配置未被篡改
    let (cfg_after, _) = load_config_and_policy(&env);
    assert_eq!(cfg_after.charge_limit_enable, 1);
    assert_eq!(cfg_after.charge_limit_soc, 85);

    // 3) CHARGE_ENABLE=0 守卫：清除运行态标记，但绝不触碰任何 *_DISABLE 节点
    let (rc_dis, _) = dispatch_webui(&env, &["set_conf".into(), "CHARGE_ENABLE=0".into()]);
    assert_eq!(rc_dis, 0);
    fs::write(env.vot_dir.join("UFCS_DISABLE/force_active"), "9\n").unwrap();
    assert!(crate::proto_preset::proto_preset_set(
        &env,
        crate::proto_preset::ProtoPreset::Ufcs
    ));
    let (rc_clr2, out_clr2) = dispatch_webui(&env, &["temp_session_clear".into()]);
    assert_eq!(rc_clr2, 0, "{}", out_clr2);
    assert!(out_clr2.contains("CLEARED_ITEMS=proto_ufcs\n"), "{}", out_clr2);
    assert_eq!(
        fs::read_to_string(env.vot_dir.join("UFCS_DISABLE/force_active"))
            .unwrap()
            .trim(),
        "9",
        "CHARGE_ENABLE=0 must never touch *_DISABLE nodes"
    );

    // 4) Controller.write_state_file() 写出 SESSION_ID=<epoch>
    let mut ctl = crate::control::Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    ctl.write_state_file();
    let st_raw = fs::read_to_string(env.state_file()).unwrap();
    let sid_line = st_raw
        .lines()
        .find_map(|l| l.strip_prefix("SESSION_ID="))
        .expect("SESSION_ID in .state");
    assert!(sid_line.parse::<u64>().unwrap_or(0) > 0, "{}", sid_line);

    // 5) 写/删失败不吞错：非 root 下将 log_dir 设为 0555，验证 temp_session_clear 返回 RESULT=err
    assert!(crate::charge_limit::set_temp_full(&env, true));
    let mut perms = fs::metadata(&env.log_dir).unwrap().permissions();
    perms.set_mode(0o555);
    let _ = fs::set_permissions(&env.log_dir, perms);
    let probe_locked = fs::write(env.log_dir.join(".perm_probe"), "x").is_err();
    if probe_locked {
        let (rc_err, out_err) = dispatch_webui(&env, &["temp_session_clear".into()]);
        assert_eq!(rc_err, 1, "must fail on unwritable log_dir: {}", out_err);
        assert!(out_err.contains("RESULT=err\n"), "{}", out_err);
        assert!(out_err.contains("CODE=write_failed\n"), "{}", out_err);
    } else {
        let _ = fs::remove_file(env.log_dir.join(".perm_probe"));
    }
    let mut perms_ok = fs::metadata(&env.log_dir).unwrap().permissions();
    perms_ok.set_mode(0o755);
    let _ = fs::set_permissions(&env.log_dir, perms_ok);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_w1a_f05_session_notes_and_csv_bookmarks() {
    let (base, env) = make_temp_env("v360_w1a_f05_notes");
    let bn = "cvchg-run-1700010000.csv";
    let csv_body = concat!(
        "epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n",
        "1700010000.0,init,,,,,,,start series=2S\n",
        "1700010001.0,20,4100,4500,340,10800,15,5000,adj=0 err=0\n",
        "1700010010.0,30,4150,4200,355,10800,8,4500,adj=0 err=0\n",
        "1700010080.0,55,4250,3500,445,10800,8,3500,HIGH_TEMP_RELEASE|pipe\n",
        "1700010150.0,86,4480,2200,390,10800,8,2200,CV_ONLY\n",
        "1700010200.0,90,4490,100,370,5000,8,0,CHARGE_LIMIT|85\n",
    );
    fs::write(env.log_dir.join(bn), csv_body).unwrap();

    // 1) 非法文件名必须拒绝
    let (rc_bad, out_bad) = dispatch_webui(
        &env,
        &["csv_note_set".into(), "../evil.csv".into(), "hi".into()],
    );
    assert_eq!(rc_bad, 1);
    assert!(out_bad.contains("CODE=invalid_filename"), "{}", out_bad);

    // 2) 合法写入：支持多词、# 号保留、控制字符剔除、80 Unicode 字符截断
    let long_cn: String = "原装100W快充#1测试".repeat(12); // > 80 chars
    let (rc_set, out_set) = dispatch_webui(
        &env,
        &[
            "csv_note_set".into(),
            bn.into(),
            format!("{}\r\n\x07", long_cn),
        ],
    );
    assert_eq!(rc_set, 0, "{}", out_set);
    let saved_note = out_set
        .lines()
        .find_map(|l| l.strip_prefix("NOTE="))
        .expect("NOTE=");
    assert_eq!(saved_note.chars().count(), 80);
    assert!(saved_note.contains("#1"), "must keep #: {}", saved_note);

    // 3) csv_sessions 增量返回 SESSION_1_USER_NOTE 且保留 SESSION_1_NOTE
    let (rc_ss, out_ss) = dispatch_webui(&env, &["csv_sessions".into(), "5".into()]);
    assert_eq!(rc_ss, 0, "{}", out_ss);
    assert!(out_ss.contains("SESSION_1_NOTE=CHARGE_LIMIT|85\n"), "{}", out_ss);
    assert!(
        out_ss.contains(&format!("SESSION_1_USER_NOTE={}\n", saved_note)),
        "{}",
        out_ss
    );

    // 4) csv_read 在 ---BEGIN--- 前返回 USER_NOTE 与 4 类书签，且 detail 中的 '|' 已被清洗为 '/'
    let (rc_rd, out_rd) = dispatch_webui(&env, &["csv_read".into(), bn.into()]);
    assert_eq!(rc_rd, 0, "{}", out_rd);
    let head = out_rd.split("---BEGIN---").next().unwrap_or("");
    assert!(
        head.contains(&format!("USER_NOTE={}\n", saved_note)),
        "{}",
        head
    );
    assert!(head.contains("BOOKMARK_COUNT=4\n"), "{}", head);
    assert!(head.contains("BOOKMARK_1=1700010010|30|proto_switch|15->8\n"), "{}", head);
    assert!(
        head.contains("BOOKMARK_2=1700010080|55|thermal_derate|HIGH_TEMP_RELEASE/pipe\n"),
        "{}",
        head
    );
    assert!(head.contains("BOOKMARK_3=1700010150|86|cv_taper|vbat=4480mV\n"), "{}", head);
    assert!(
        head.contains("BOOKMARK_4=1700010200|90|charge_limit|CHARGE_LIMIT/85\n"),
        "{}",
        head
    );
    for l in head.lines().filter(|l| l.starts_with("BOOKMARK_") && !l.starts_with("BOOKMARK_COUNT")) {
        let val = l.split_once('=').unwrap().1;
        assert_eq!(val.split('|').count(), 4, "bookmark must have 4 cols: {}", l);
    }

    // 5) 空备注删除 & 200 条上限淘汰孤儿条目
    let (rc_del, out_del) = dispatch_webui(&env, &["csv_note_set".into(), bn.into()]);
    assert_eq!(rc_del, 0, "{}", out_del);
    assert!(out_del.contains("NOTE=\n"), "{}", out_del);
    assert!(!env.session_notes_file().exists());

    // 预塞 205 条孤儿备注，再写 1 条真实 CSV 备注 -> 总数钳在 200 条且真实条目留存
    let mut bulk = String::new();
    for i in 1..=205u64 {
        bulk.push_str(&format!("cvchg-run-{}.csv=orphan_{}\n", 1_600_000_000 + i, i));
    }
    fs::write(env.session_notes_file(), bulk).unwrap();
    let (rc_cap, _) = dispatch_webui(&env, &["csv_note_set".into(), bn.into(), "real_ok".into()]);
    assert_eq!(rc_cap, 0);
    let final_notes = fs::read_to_string(env.session_notes_file()).unwrap();
    assert_eq!(final_notes.lines().count(), 200);
    assert!(final_notes.contains(&format!("{}=real_ok\n", bn)));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_w1a_n06_storage_budget_stats_prune_and_foreign_file_guard() {
    let (base, env) = make_temp_env("v360_w1a_n06_stor");

    // 1) 配置校验与清洗：CSV_MAX_FILES (10..=500) / LOG_BUDGET_MB (5..=200)
    let mut cfg = Config::default();
    assert_eq!(cfg.csv_max_files, 60);
    assert_eq!(cfg.log_budget_mb, 20);
    let tpl = render_default_conf_for_policy(&DevicePolicy::op13_baseline());
    assert!(tpl.contains("CSV_MAX_FILES=60\n"));
    assert!(tpl.contains("LOG_BUDGET_MB=20\n"));

    cfg.csv_max_files = 9;
    assert_eq!(cfg.validate().unwrap_err().detail, "CSV_MAX_FILES");
    cfg.sanitize();
    assert_eq!(cfg.csv_max_files, 60);

    cfg.log_budget_mb = 201;
    assert_eq!(cfg.validate().unwrap_err().detail, "LOG_BUDGET_MB");
    cfg.sanitize();
    assert_eq!(cfg.log_budget_mb, 20);

    let (rc_bad_c, out_bad_c) = dispatch_webui(&env, &["set_conf".into(), "CSV_MAX_FILES=5".into()]);
    assert_eq!(rc_bad_c, 1);
    assert!(out_bad_c.contains("CODE=invalid_value"), "{}", out_bad_c);

    // 2) 硬铁闸：export_dir 放入 30 MiB 无关用户文件，不得计入 EXPORT_BYTES / TOTAL_BYTES，OVER_BUDGET 必须为 0
    let foreign_user_file = env.export_dir.join("user_movie_backup.mp4");
    {
        let f = fs::File::create(&foreign_user_file).unwrap();
        f.set_len(30 * 1024 * 1024).unwrap();
    }
    // 放 3 个小 CSV 与全部硬豁免保护文件
    for i in 1..=3u64 {
        fs::write(
            env.log_dir.join(format!("cvchg-run-{}.csv", 1_700_020_000 + i)),
            "epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n",
        )
        .unwrap();
    }
    let protected_files = [
        "devicepolicy.orig.xml",
        ".ui_prefs.json",
        "conflict_decisions.conf",
        "session_notes.conf",
        ".timeline_boot_id",
        ".reason_timeline",
        "custom.conf",
        ".service.pid",
    ];
    for pf in protected_files {
        fs::write(env.log_dir.join(pf), "keep_me\n").unwrap();
    }

    let (rc_st, out_st) = dispatch_webui(&env, &["storage_stats".into()]);
    assert_eq!(rc_st, 0, "{}", out_st);
    assert!(out_st.contains("CSV_COUNT=3\n"), "{}", out_st);
    assert!(out_st.contains("EXPORT_COUNT=0\n"), "{}", out_st);
    assert!(out_st.contains("EXPORT_BYTES=0\n"), "{}", out_st);
    assert!(out_st.contains("CFG_CSV_MAX_FILES=60\n"), "{}", out_st);
    assert!(out_st.contains("CFG_LOG_BUDGET_MB=20\n"), "{}", out_st);
    assert!(out_st.contains("OVER_BUDGET=0\n"), "30 MiB foreign file must NOT trigger OVER_BUDGET: {}", out_st);

    let (rc_pr0, out_pr0) = dispatch_webui(&env, &["storage_prune".into()]);
    assert_eq!(rc_pr0, 0, "{}", out_pr0);
    assert!(out_pr0.contains("PRUNED_CSV=0\n"), "{}", out_pr0);
    assert!(out_pr0.contains("PRUNED_EXPORT=0\n"), "{}", out_pr0);
    assert!(foreign_user_file.is_file(), "foreign user file must never be deleted");

    // 3) 数量预算：设 CSV_MAX_FILES=10，创建 13 份 CSV（确保共 13 份），清理最旧 3 份，留最新 10 份
    let (rc_set, _) = dispatch_webui(
        &env,
        &["set_conf".into(), "CSV_MAX_FILES=10".into(), "LOG_BUDGET_MB=5".into()],
    );
    assert_eq!(rc_set, 0);
    for i in 4..=13u64 {
        fs::write(
            env.log_dir.join(format!("cvchg-run-{}.csv", 1_700_020_000 + i)),
            "epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n",
        )
        .unwrap();
    }
    let (_, out_st2) = dispatch_webui(&env, &["storage_stats".into()]);
    assert!(out_st2.contains("CSV_COUNT=13\n"), "{}", out_st2);
    assert!(out_st2.contains("OVER_BUDGET=1\n"), "{}", out_st2);

    // 同步测试活动 CSV 豁免（直接调 prune_storage_to_budget 锁定最旧文件为 active）
    let (cfg_now, _) = load_config_and_policy(&env);
    let rep_active = crate::webui::storage::prune_storage_to_budget(
        &env,
        &cfg_now,
        Some("cvchg-run-1700020001.csv"),
    );
    assert_eq!(rep_active.pruned_csv, 3);
    assert!(
        env.log_dir.join("cvchg-run-1700020001.csv").is_file(),
        "active CSV must be immune to pruning"
    );

    // 4) 体积预算：放 2 个受管导出包（各 3 MiB，总计 > 5 MiB 预算），仅清理受管导出包至 <= 5 MiB
    let exp1 = env.export_dir.join("menghua-tempo-diag-20261201-000001.tar.gz");
    let exp2 = env.export_dir.join("menghua-tempo-diag-20261202-000002.tar.gz");
    fs::File::create(&exp1).unwrap().set_len(3 * 1024 * 1024).unwrap();
    fs::File::create(&exp2).unwrap().set_len(3 * 1024 * 1024).unwrap();
    let (_, out_st3) = dispatch_webui(&env, &["storage_stats".into()]);
    assert!(out_st3.contains("EXPORT_COUNT=2\n"), "{}", out_st3);
    assert!(out_st3.contains("OVER_BUDGET=1\n"), "{}", out_st3);

    let (rc_pr2, out_pr2) = dispatch_webui(&env, &["storage_prune".into()]);
    assert_eq!(rc_pr2, 0, "{}", out_pr2);
    assert!(out_pr2.contains("PRUNED_EXPORT=1\n"), "{}", out_pr2);
    assert!(!exp1.exists() || !exp2.exists());
    assert!(foreign_user_file.is_file(), "foreign user file must remain untouched");
    for pf in protected_files {
        assert!(
            env.log_dir.join(pf).is_file(),
            "protected file {} must remain untouched",
            pf
        );
    }

    let _ = fs::remove_dir_all(&base);
}

// ============================================================================
// V3.6.0 Wave 2 / W2-A（F01 / F04 / F06 / F12）后端治理全量回归单测
// ============================================================================

#[test]
fn test_v360_w2a_f01_conf_txn_undo_conflict_and_reset_undo() {
    let (base, env) = make_temp_env("v360_w2a_f01_txn");

    // 0) .last_conf_txn 受 N06 硬豁免保护
    assert!(crate::webui::storage::is_protected_log_entry(
        ".last_conf_txn",
        ""
    ));

    // 1) 无事务时 conf_txn_info 返 HAS_TXN=0，conf_undo 返 CODE=no_txn
    let (rc0, info0) = dispatch_webui(&env, &["conf_txn_info".into()]);
    assert_eq!(rc0, 0);
    assert_eq!(info0, "RESULT=ok\nHAS_TXN=0\n");
    let (rc_u0, undo0) = dispatch_webui(&env, &["conf_undo".into()]);
    assert_eq!(rc_u0, 1);
    assert!(undo0.contains("CODE=no_txn\n"), "{}", undo0);

    // 2) set_conf 改 2 键 -> 落盘事务；重复传同值不覆盖旧事务
    let (rc_s1, out_s1) = dispatch_webui(
        &env,
        &[
            "set_conf".into(),
            "THERMAL_TARGET=420".into(),
            "UFCS_CAP_MAX=6000".into(),
        ],
    );
    assert_eq!(rc_s1, 0, "{}", out_s1);
    let (rc_noop, _) = dispatch_webui(&env, &["set_conf".into(), "THERMAL_TARGET=420".into()]);
    assert_eq!(rc_noop, 0);

    let (rc_i1, info1) = dispatch_webui(&env, &["conf_txn_info".into()]);
    assert_eq!(rc_i1, 0);
    assert!(info1.contains("HAS_TXN=1\n"), "{}", info1);
    assert!(info1.contains("TXN_COUNT=2\n"), "{}", info1);
    assert!(info1.contains("TXN_CONFLICT=0\n"), "{}", info1);
    assert!(info1.contains("TXN_1=THERMAL_TARGET|495|420\n"), "{}", info1);
    assert!(info1.contains("TXN_2=UFCS_CAP_MAX|9100|6000\n"), "{}", info1);

    // 3) 外部修改 THERMAL_TARGET=430 -> 冲突检测报 TXN_CONFLICT=1，conf_undo 拒绝盲覆
    assert!(crate::config::conf_update_keys(
        &env,
        &["THERMAL_TARGET=430".to_string()],
        false
    ));
    let (_, info_c) = dispatch_webui(&env, &["conf_txn_info".into()]);
    assert!(info_c.contains("TXN_CONFLICT=1\n"), "{}", info_c);
    assert!(
        info_c.contains("CONFLICT_KEYS=THERMAL_TARGET\n"),
        "{}",
        info_c
    );
    let (rc_uc, undo_c) = dispatch_webui(&env, &["conf_undo".into()]);
    assert_eq!(rc_uc, 1);
    assert!(undo_c.contains("CODE=undo_conflict\n"), "{}", undo_c);
    assert!(
        undo_c.contains("CONFLICT_KEYS=THERMAL_TARGET\n"),
        "{}",
        undo_c
    );
    let (cfg_still, _) = load_config_and_policy(&env);
    assert_eq!(cfg_still.thermal_target, 430);

    // 4) 再次通过 set_conf 修改 -> conf_undo 无冲突安全回滚且删除事务（不递归新事务）
    let (rc_s2, _) = dispatch_webui(
        &env,
        &[
            "set_conf".into(),
            "THERMAL_TARGET=410".into(),
            "PPS_CAP_MAX=4000".into(),
        ],
    );
    assert_eq!(rc_s2, 0);
    let (rc_u1, undo1) = dispatch_webui(&env, &["conf_undo".into()]);
    assert_eq!(rc_u1, 0, "{}", undo1);
    assert!(undo1.contains("RESULT=ok\n"), "{}", undo1);
    assert!(undo1.contains("UNDONE_COUNT=2\n"), "{}", undo1);
    assert!(
        undo1.contains("UNDONE_KEYS=THERMAL_TARGET,PPS_CAP_MAX\n"),
        "{}",
        undo1
    );
    assert!(!env.last_conf_txn_file().exists());
    let (cfg_undone, _) = load_config_and_policy(&env);
    assert_eq!(cfg_undone.thermal_target, 430);
    assert_eq!(cfg_undone.pps_cap_max, 5000);

    // 5) reset_conf 记录差异事务，允许误重置后单步撤销还原
    let (rc_rst, out_rst) = dispatch_webui(&env, &["reset_conf".into()]);
    assert_eq!(rc_rst, 0, "{}", out_rst);
    let (cfg_def, _) = load_config_and_policy(&env);
    assert_eq!(cfg_def.thermal_target, 495);
    assert!(env.last_conf_txn_file().is_file());
    let (rc_ur, undo_rst) = dispatch_webui(&env, &["conf_undo".into()]);
    assert_eq!(rc_ur, 0, "{}", undo_rst);
    let (cfg_restored, _) = load_config_and_policy(&env);
    assert_eq!(cfg_restored.thermal_target, 430);
    assert_eq!(cfg_restored.ufcs_cap_max, 6000);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_w2a_f04_ownership_eight_subsystems_and_9col_pps() {
    let (base, env) = make_temp_env("v360_w2a_f04_own");

    // 1) 写入 9 列 pps_unlock_stat（第 9 列 restore_unconfirmed=1）
    fs::write(
        env.cvchg_param_dir.join("pps_unlock_stat"),
        "1 1 0 3000 3000 5500 1 1 1\n",
    )
    .unwrap();
    // 2) 模拟已应用防省电但缺原始备份 -> low_batt restore_unconfirmed=1
    fs::write(env.log_dir.join(".devicepolicy.applied"), "1\n").unwrap();
    // 3) 模拟同级目录下存在外部充电冲突模块
    let ext_mod = env.mod_dir.parent().unwrap().join("third_party_chg");
    fs::create_dir_all(&ext_mod).unwrap();
    fs::write(
        ext_mod.join("module.prop"),
        "id=third_party_chg\nname=ThirdChg\nversion=1.0\n",
    )
    .unwrap();
    fs::write(
        ext_mod.join("service.sh"),
        "#!/system/bin/sh\necho 1 > /proc/oplus-votable/UFCS_CURR/force_active\n",
    )
    .unwrap();

    let (rc, out) = dispatch_webui(&env, &["ownership".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert!(out.contains("RESULT=ok\n"), "{}", out);
    assert!(out.contains("OWN_COUNT=8\n"), "{}", out);

    let mut rows: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
    for i in 1..=8 {
        let prefix = format!("OWN_{}=", i);
        let val = out
            .lines()
            .find_map(|l| l.strip_prefix(&prefix))
            .unwrap_or_else(|| panic!("missing {} in:\n{}", prefix, out));
        let cols: Vec<String> = val.split('|').map(str::to_string).collect();
        assert_eq!(cols.len(), 8, "row {} must have 8 cols: {}", i, val);
        rows.insert(cols[0].clone(), cols);
    }
    for id in [
        "charging",
        "pps55w",
        "zram",
        "touch",
        "jierong",
        "low_batt",
        "volume",
        "display_oc",
    ] {
        assert!(rows.contains_key(id), "missing subsystem {}", id);
    }

    // 验证 9 列 pps_unlock_stat 第 9 列直出 restore_unconfirmed=1 且 degraded
    let pps_row = &rows["pps55w"];
    assert_eq!(pps_row[3], "degraded", "{:?}", pps_row);
    assert_eq!(pps_row[5], "1", "pps55w restore_unconfirmed must be 1: {:?}", pps_row);

    // 验证 low_batt 缺备份报 restore_unconfirmed=1 且 degraded
    let lb_row = &rows["low_batt"];
    assert_eq!(lb_row[3], "degraded", "{:?}", lb_row);
    assert_eq!(lb_row[5], "1", "{:?}", lb_row);

    // 验证 charging 识别外部冲突模块
    let chg_row = &rows["charging"];
    assert_eq!(chg_row[3], "conflict", "{:?}", chg_row);
    assert_eq!(chg_row[6], "external:third_party_chg", "{:?}", chg_row);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_w2a_f06_preflight_audit_ready_and_warn_cases() {
    let (base, env) = make_temp_env("v360_w2a_f06_pf");

    // 1) 正常完备状态（无 preinit/ 目录不误报 warn）-> PF_READY=1, PF_WARN_COUNT=0
    assert!(crate::config::conf_write_default(&env, false));
    fs::write(env.log_dir.join("devicepolicy.orig.xml"), "<policy/>\n").unwrap();
    let (rc1, out1) = dispatch_webui(&env, &["preflight_audit".into()]);
    assert_eq!(rc1, 0, "{}", out1);
    assert!(out1.contains("PF_ITEM_COUNT=7\n"), "{}", out1);
    assert!(out1.contains("PF_WARN_COUNT=0\n"), "{}", out1);
    assert!(out1.contains("PF_READY=1\n"), "{}", out1);
    assert!(out1.contains("preinit|info|"), "{}", out1);

    // 2) 构造 3 处异常：缺防省电原备份、残缺 preinit/、CSV 超数量预算 -> PF_READY=0 & PF_WARN_COUNT>=3
    fs::remove_file(env.log_dir.join("devicepolicy.orig.xml")).unwrap();
    fs::write(env.log_dir.join(".devicepolicy.applied"), "1\n").unwrap();
    fs::create_dir_all(env.mod_dir.join("preinit")).unwrap();
    let (rc_c, _) = dispatch_webui(&env, &["set_conf".into(), "CSV_MAX_FILES=10".into()]);
    assert_eq!(rc_c, 0);
    for i in 1..=12u64 {
        fs::write(
            env.log_dir.join(format!("cvchg-run-{}.csv", 1_700_030_000 + i)),
            "epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n",
        )
        .unwrap();
    }

    let (rc2, out2) = dispatch_webui(&env, &["preflight_audit".into()]);
    assert_eq!(rc2, 0, "{}", out2);
    assert!(out2.contains("PF_READY=0\n"), "{}", out2);
    let warn_cnt: usize = out2
        .lines()
        .find_map(|l| l.strip_prefix("PF_WARN_COUNT="))
        .unwrap()
        .parse()
        .unwrap();
    assert!(warn_cnt >= 3, "expected >=3 warns, got {}:\n{}", warn_cnt, out2);
    assert!(out2.contains("|warn|") && out2.contains("low_batt_bak|warn|"), "{}", out2);
    assert!(out2.contains("preinit|warn|"), "{}", out2);
    assert!(out2.contains("sessions|warn|"), "{}", out2);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_w2a_f12_diag_bundle_preview_no_csv_and_repro_b64() {
    let (base, env) = make_temp_env("v360_w2a_f12_bndl");
    // 准备 1 份有效多行 CSV 与第三方规则包名（验证 00_repro_note.txt 双重脱敏）
    let mut csv_txt = String::from(
        "epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n\
         1700040000.0,init,,,,,,,start series=2S\n",
    );
    for i in 1..=5u64 {
        csv_txt.push_str(&format!(
            "{}.0,{},4200,4000,350,10800,15,5000,adj=0 err=0\n",
            1_700_040_000 + i,
            20 + i
        ));
    }
    fs::write(env.log_dir.join("cvchg-run-1700040000.csv"), csv_txt).unwrap();
    fs::write(
        env.mod_dir.join("app_charge_rules.conf"),
        "com.secret.game=bypass\n",
    )
    .unwrap();

    // 1) diag_bundle_preview 含 CSV vs --no-csv
    let (rc_p1, out_p1) = dispatch_webui(&env, &["diag_bundle_preview".into()]);
    assert_eq!(rc_p1, 0, "{}", out_p1);
    assert!(out_p1.contains("PREVIEW_CSV_COUNT=1\n"), "{}", out_p1);
    assert!(
        out_p1.contains(
            "PREVIEW_REDACT_RULES=serialno,battery_sn,imei,mac,ipv4,third_party_pkgs\n"
        ),
        "{}",
        out_p1
    );
    assert!(out_p1.contains("PREVIEW_ITEM_1="), "{}", out_p1);

    let (rc_p2, out_p2) =
        dispatch_webui(&env, &["diag_bundle_preview".into(), "--no-csv".into()]);
    assert_eq!(rc_p2, 0, "{}", out_p2);
    assert!(out_p2.contains("PREVIEW_CSV_COUNT=0\n"), "{}", out_p2);

    // 2) 非法 Base64 / 缺参数 / 超 2048 B 均返 RESULT=err + CODE=invalid_repro_note
    for bad_args in [
        vec!["diag_bundle".into(), "--repro-b64".into()],
        vec![
            "diag_bundle".into(),
            "--repro-b64".into(),
            "not!valid!b64".into(),
        ],
        vec!["diag_bundle".into(), "--repro-b64=abc".into()],
        vec![
            "diag_bundle".into(),
            "--repro-b64".into(),
            crate::wallpaper::encode_base64(&vec![b'A'; 2049]),
        ],
    ] {
        let (rc_e, out_e) = dispatch_webui(&env, &bad_args);
        assert_eq!(rc_e, 1, "expected err for {:?}: {}", bad_args, out_e);
        assert!(out_e.contains("RESULT=err\n"), "{}", out_e);
        assert!(out_e.contains("CODE=invalid_repro_note\n"), "{}", out_e);
    }

    // 3) 合法 --no-csv + --repro-b64：跳过 CSV、写入 00_repro_note.txt 且脱敏 SN 与第三方包名
    let repro_raw = "步骤: 玩 com.secret.game 掉5V; serialno=SN9988776655; ip=192.168.1.88";
    let repro_b64 = crate::wallpaper::encode_base64(repro_raw.as_bytes());
    let (rc_ok, out_ok) = dispatch_webui(
        &env,
        &[
            "diag_bundle".into(),
            "dmesg=0".into(),
            "--no-csv".into(),
            "--repro-b64".into(),
            repro_b64,
        ],
    );
    assert_eq!(rc_ok, 0, "{}", out_ok);
    assert!(out_ok.contains("CSV_COUNT=0\n"), "{}", out_ok);
    assert!(out_ok.contains("HAS_REPRO_NOTE=1\n"), "{}", out_ok);

    let bundle_path = out_ok
        .lines()
        .find_map(|l| l.strip_prefix("PATH="))
        .expect("PATH=");
    let list_out = std::process::Command::new("tar")
        .args(["-tzf", bundle_path])
        .output()
        .expect("tar -tzf");
    assert!(list_out.status.success());
    let tar_list = String::from_utf8_lossy(&list_out.stdout);
    assert!(tar_list.contains("00_repro_note.txt"), "{}", tar_list);
    assert!(!tar_list.contains("cvchg-run-1700040000.csv"), "{}", tar_list);

    let note_out = std::process::Command::new("tar")
        .args(["-xOf", bundle_path, "./00_repro_note.txt"])
        .output()
        .expect("tar -xOf");
    assert!(note_out.status.success());
    let note_txt = String::from_utf8_lossy(&note_out.stdout);
    assert!(!note_txt.contains("SN9988776655"), "SN leaked: {}", note_txt);
    assert!(!note_txt.contains("192.168.1.88"), "IP leaked: {}", note_txt);
    assert!(
        !note_txt.contains("com.secret.game"),
        "pkg leaked: {}",
        note_txt
    );
    assert!(note_txt.contains("app_001"), "expected anonymized pkg: {}", note_txt);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_w3a_perf01_backlight_aod_boundary_and_steady_keepalive() {
    use crate::display_oc::{
        DisplayOcEdgeState, DisplayOcPollMode, DisplayOcSteadyTracker, EdgeAction, Trigger,
        POLL_SCREEN_OFF_MS, POLL_SCREEN_ON_MS, POLL_STEADY_ON_MS,
    };
    use crate::sys::{classify_screen_on_with_backlight, read_backlight_brightness_in};
    use std::sync::atomic::{AtomicUsize, Ordering};

    // 1. read_backlight_brightness_in: 优先 panel0-backlight，缺失回退其他背光目录
    let (base, _env) = make_temp_env("w3a_perf01_backlight");
    let bl_root = base.join("backlight");
    fs::create_dir_all(bl_root.join("other-bl")).unwrap();
    fs::write(bl_root.join("other-bl/brightness"), "180\n").unwrap();
    assert_eq!(read_backlight_brightness_in(&bl_root), Some(180));
    fs::create_dir_all(bl_root.join("panel0-backlight")).unwrap();
    fs::write(bl_root.join("panel0-backlight/brightness"), "0\n").unwrap();
    assert_eq!(read_backlight_brightness_in(&bl_root), Some(0));

    // 2. OLED AOD 边界铁律：brightness==0 严格 0 fork 返回 false；brightness>0 仍核验 screen_state
    let calls = AtomicUsize::new(0);
    assert!(!classify_screen_on_with_backlight(Some(0), || {
        calls.fetch_add(1, Ordering::SeqCst);
        Some("2".to_string())
    }));
    assert_eq!(calls.load(Ordering::SeqCst), 0, "brightness=0 must 0-fork");

    // AOD Doze (screen_state=3/4) 下 OLED brightness>0 绝不误判亮屏
    for aod_state in ["3", "4"] {
        let on = classify_screen_on_with_backlight(Some(12), || {
            calls.fetch_add(1, Ordering::SeqCst);
            Some(aod_state.to_string())
        });
        assert!(!on, "AOD state {} with brightness>0 must be false", aod_state);
    }
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(classify_screen_on_with_backlight(Some(120), || Some("2".to_string())));
    assert!(classify_screen_on_with_backlight(Some(120), || None));
    assert!(classify_screen_on_with_backlight(None, || None));

    // 3. DisplayOcSteadyTracker: 过渡/锁屏 150ms -> 真亮屏已解锁稳态 1000ms (4拍0-fork + 第5拍复核) -> 骤降复核进AOD -> 背光0归位
    let mut edge = DisplayOcEdgeState::new();
    let mut tracker = DisplayOcSteadyTracker::new();

    // 首帧锁屏亮屏 -> 非稳态，150ms
    assert_eq!(
        tracker.plan_poll(&edge, Trigger::Unlock, Some(200)),
        DisplayOcPollMode::ProbeWithProp { steady: false }
    );
    assert_eq!(
        edge.on_sample(true, true, 100, Trigger::Unlock, 800),
        EdgeAction::None
    );
    assert!(!edge.is_steady_unlocked(Trigger::Unlock));
    assert_eq!(
        DisplayOcSteadyTracker::next_sleep_ms(&edge, Trigger::Unlock, true),
        POLL_SCREEN_ON_MS
    );

    // 解锁边沿 -> Schedule (存在 pending，不可切稳态)
    assert_eq!(
        edge.on_sample(true, false, 250, Trigger::Unlock, 800),
        EdgeAction::Schedule(1050)
    );
    assert!(edge.has_pending());
    assert!(!edge.is_steady_unlocked(Trigger::Unlock));
    assert_eq!(
        tracker.plan_poll(&edge, Trigger::Unlock, Some(200)),
        DisplayOcPollMode::ProbeWithProp { steady: false }
    );

    // 延迟到期触发 Fire -> 清 pending -> 进入真亮屏已解锁稳态，切 1000ms
    assert_eq!(
        edge.on_sample(true, false, 1050, Trigger::Unlock, 800),
        EdgeAction::Fire
    );
    assert!(!edge.has_pending());
    assert!(edge.is_steady_unlocked(Trigger::Unlock));
    assert_eq!(
        DisplayOcSteadyTracker::next_sleep_ms(&edge, Trigger::Unlock, true),
        POLL_STEADY_ON_MS
    );

    // 稳态连续 4 拍 0-fork 保活，第 5 拍走稳态复核
    for _ in 0..4 {
        assert_eq!(
            tracker.plan_poll(&edge, Trigger::Unlock, Some(200)),
            DisplayOcPollMode::SteadyZeroFork
        );
    }
    assert_eq!(
        tracker.plan_poll(&edge, Trigger::Unlock, Some(200)),
        DisplayOcPollMode::ProbeWithProp { steady: true }
    );

    // 背光从 200 骤降到 20（降幅 90% >= 75% 且 <= 30）立即触发稳态复核，防漏抓直入 AOD (2 -> 3/4)
    assert_eq!(
        tracker.plan_poll(&edge, Trigger::Unlock, Some(20)),
        DisplayOcPollMode::ProbeWithProp { steady: true }
    );
    // 复核发现退入 AOD (screen_on=false) -> 归位息屏，sleep 切 600ms
    assert_eq!(
        edge.on_sample(false, true, 6500, Trigger::Unlock, 800),
        EdgeAction::None
    );
    assert_eq!(
        DisplayOcSteadyTracker::next_sleep_ms(&edge, Trigger::Unlock, false),
        POLL_SCREEN_OFF_MS
    );
    // 息屏 AOD 直接按屏下指纹解锁仍能触发 Schedule
    assert_eq!(
        edge.on_sample(true, false, 9200, Trigger::Unlock, 800),
        EdgeAction::Schedule(10000)
    );

    // 背光归 0 -> 直接 OffZeroFork (0 fork)
    assert_eq!(
        tracker.plan_poll(&edge, Trigger::Unlock, Some(0)),
        DisplayOcPollMode::OffZeroFork
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_w3a_opt02_three_zone_shell_hot_trigger_and_extreme_gt_yield() {
    use crate::control::{
        SHELL_DELTA_RELEASE_BATT_01C, SHELL_HOT_HOLD_MS, SHELL_HOT_TRIGGER_01C,
    };
    use crate::sys::{
        find_shell_tzs, shell_temp_inject_active, shell_temp_inject_clear,
        shell_temp_inject_is_escort, shell_temp_inject_sync, ShellInjectSync,
    };

    let (base, env) = make_temp_env("w3a_opt02_shell3z");
    let tz_back = env.thermal_root.join("thermal_zone42");
    let tz_front = env.thermal_root.join("thermal_zone43");
    let tz_frame = env.thermal_root.join("thermal_zone44");
    for (tz, kind) in [
        (&tz_back, "shell_back"),
        (&tz_front, "shell_front"),
        (&tz_frame, "shell_frame"),
    ] {
        fs::create_dir_all(tz).unwrap();
        fs::write(tz.join("type"), format!("{}\n", kind)).unwrap();
        fs::write(tz.join("emul_temp"), "0\n").unwrap();
        fs::write(tz.join("temp"), "29500\n").unwrap();
        fs::write(tz.join(".mock_emul_mirror"), "29500\n").unwrap();
    }
    let _ = fs::remove_file(env.shell_back_cache_file());

    // 1. 三路温区发现，shell_back 排首
    let tzs = find_shell_tzs(&env);
    assert_eq!(tzs.len(), 3, "{:?}", tzs);
    assert_eq!(tzs[0], tz_back);

    // 2. 无 .shell_inject 归属标记时，clear 绝不盲写 emul_temp=0
    fs::write(tz_back.join("emul_temp"), "29500\n").unwrap();
    shell_temp_inject_clear(&env);
    assert_eq!(
        fs::read_to_string(tz_back.join("emul_temp")).unwrap().trim(),
        "29500",
        "clear without marker must not touch emul_temp"
    );

    // 3. Extreme GT AB 外部低温 29.5°C：电芯 38.0°C (<43.5°C 且温差 8.5°C <13.5°C) 自动静默让渡
    assert_eq!(
        shell_temp_inject_sync(&env, 360, 380),
        ShellInjectSync::YieldedExternalLow
    );
    assert!(!env.shell_inject_file().exists());
    assert_eq!(fs::read_to_string(tz_back.join("temp")).unwrap().trim(), "29500");

    // status 上报 ext_low_yield 与 SHELL_INJECT_TZ_COUNT=3
    fs::write(
        &env.content_file,
        ",380,295,4200,4198,-5000,60,60,1,15,0,4000,9500,60,1,4500,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    let (_, st_yield) = dispatch_webui(&env, &["status".into()]);
    assert!(
        st_yield.contains("SHELL_INJECT_STATE=ext_low_yield\n"),
        "{}",
        st_yield
    );
    assert!(
        st_yield.contains("SHELL_INJECT_TZ_COUNT=3\n"),
        "{}",
        st_yield
    );

    // 4. 电芯升至 44.0°C (>=43.5°C 逼近 14.9°C 温差墙) -> 三路同步注入 36.0°C 并标记 escort
    assert_eq!(
        shell_temp_inject_sync(&env, 360, 440),
        ShellInjectSync::Applied(3)
    );
    assert!(shell_temp_inject_active(&env));
    assert!(shell_temp_inject_is_escort(&env));
    for tz in [&tz_back, &tz_front, &tz_frame] {
        assert_eq!(fs::read_to_string(tz.join("emul_temp")).unwrap().trim(), "36000");
        assert_eq!(fs::read_to_string(tz.join("temp")).unwrap().trim(), "36000");
    }

    // 电芯回落至 42.0°C -> ReleasedEscort 写 0 还原三路回 29.5°C 并清除标记
    assert_eq!(
        shell_temp_inject_sync(&env, 360, SHELL_DELTA_RELEASE_BATT_01C),
        ShellInjectSync::ReleasedEscort
    );
    assert!(!env.shell_inject_file().exists());
    for tz in [&tz_back, &tz_front, &tz_frame] {
        assert_eq!(
            crate::sys::read_trimmed(&tz.join("emul_temp")).as_deref(),
            Some("0")
        );
        assert_eq!(
            crate::sys::read_trimmed(&tz.join("temp")).as_deref(),
            Some("29500")
        );
    }

    // 5. 热壳温双门控 + 180s 防震荡锁存：电芯 33.4°C + 壳温 44.5°C 触发注入，且 180s 内不 1Hz 震荡
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let mk_pps = |now_ms: u64, batt_temp: i64, shell_temp: i64| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 55_000,
        cpa_power: 55_000,
        cvchg_loaded: true,
        batt: Some(BatteryLog {
            charge_type: 8,
            wired_online: 1,
            wired_vbus_mv: 9000,
            ui_soc: 45,
            vbat_mv: 4100,
            ibat_ma: 4500,
            batt_temp,
            shell_temp,
            ..Default::default()
        }),
        ..TickObs::default()
    };
    assert_eq!(SHELL_HOT_TRIGGER_01C, 400);
    let o1 = ctl.engine.step_tick(&mk_pps(1_000, 334, 445));
    assert_eq!(o1.hw.hooks.shell_inject_val, Some(360));
    // 下一拍壳温已被注入成 36.0°C、电芯仍 33.4°C <= 35.0°C：180s 内保持锁存绝不震荡
    let o2 = ctl.engine.step_tick(&mk_pps(2_000, 334, 360));
    assert_eq!(o2.hw.hooks.shell_inject_val, Some(360));
    let o3 = ctl.engine.step_tick(&mk_pps(1_000 + SHELL_HOT_HOLD_MS - 1_000, 334, 360));
    assert_eq!(o3.hw.hooks.shell_inject_val, Some(360));
    // 超过 180s 且电芯仍 <= 35.0°C -> 安全释放
    let o4 = ctl.engine.step_tick(&mk_pps(1_000 + SHELL_HOT_HOLD_MS + 1_000, 334, 360));
    assert_eq!(o4.hw.hooks.shell_inject_val, None);

    // 温差护盾：用户设 SHELL_TEMP_INJECT_VAL=350 且电芯 49.0°C -> 抬至 490 - 135 = 355 守住 14.9°C 红线
    ctl.engine.cfg.shell_temp_inject_val = 350;
    let o5 = ctl.engine.step_tick(&mk_pps(1_000 + SHELL_HOT_HOLD_MS + 2_000, 490, 410));
    assert_eq!(o5.hw.hooks.shell_inject_val, Some(355));

    // 6. UX-V360-03：conflicts.rs shell_temp 提示已清零「工具箱」旧自称并保留 /proc/shell-temp
    let mroot = base.join("mods_conflict");
    let ext = mroot.join("extreme_gt_ab");
    fs::create_dir_all(&ext).unwrap();
    fs::write(ext.join("module.prop"), "id=extreme_gt_ab\nname=Extreme GT\nversion=1.5\n").unwrap();
    fs::write(ext.join("service.sh"), "echo 29500 > /proc/shell-temp\n").unwrap();
    let rep = crate::conflicts::scan_conflicts_at(&mroot, "menghua_tempo");
    let hit = rep
        .conflicts
        .iter()
        .find(|c| c.id == "extreme_gt_ab")
        .expect("extreme_gt_ab conflict");
    assert!(hit.reason.contains("/proc/shell-temp"), "{}", hit.reason);
    assert!(!hit.reason.contains("工具箱"), "old brand leaked: {}", hit.reason);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_w3a_opt02_mmi_bind_mount_detect_and_safe_fallback() {
    use crate::sys::{is_mmi_bind_mounted, parse_mmi_bind_mounted};

    // 1. 纯函数解析 /proc/mounts
    let mounts_hit = "tmpfs /dev tmpfs rw 0 0\n\
        /data/adb/tmp/ro_1 /sys/devices/virtual/oplus_chg/battery/mmi_charging_enable ext4 ro 0 0\n";
    let mounts_miss = "tmpfs /dev tmpfs rw 0 0\n\
        sysfs /sys sysfs rw 0 0\n";
    assert!(parse_mmi_bind_mounted(mounts_hit));
    assert!(!parse_mmi_bind_mounted(mounts_miss));

    // 2. .mock_mounts 注入 + status / ownership / 引擎降级联动
    let (base, env) = make_temp_env("w3a_opt02_mmi_mount");
    assert!(!is_mmi_bind_mounted(&env));
    fs::create_dir_all(env.mod_dir.join("logs")).unwrap();
    fs::write(env.mod_dir.join("logs/.mock_mounts"), mounts_hit).unwrap();
    assert!(is_mmi_bind_mounted(&env));

    assert!(conf_update_keys(
        &env,
        &["CHARGE_LIMIT_ENABLE=1".to_string(), "CHARGE_LIMIT_SOC=85".to_string()],
        false
    ));
    let (_, st) = dispatch_webui(&env, &["status".into()]);
    assert!(st.contains("MMI_BIND_MOUNTED=1\n"), "{}", st);

    let (rc_own, own) = dispatch_webui(&env, &["ownership".into()]);
    assert_eq!(rc_own, 0, "{}", own);
    let chg_line = own
        .lines()
        .find(|l| l.starts_with("OWN_1=charging|"))
        .expect("OWN_1=charging");
    assert!(
        chg_line.contains("mmi_charging_enable 被外部只读挂载遮蔽"),
        "{}",
        chg_line
    );

    // 3. 引擎安全回退：mmi_supported=false 且无 PLC -> Unavailable（不进入 Hold、不写 mmi=0）
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let mk_obs = |now_ms: u64, plc_on: bool| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        plc_on,
        mmi_supported: env.mmi_file.exists() && !is_mmi_bind_mounted(&env),
        batt: Some(BatteryLog {
            charge_type: 15,
            wired_online: 1,
            wired_vbus_mv: 9000,
            ui_soc: 86,
            vbat_mv: 4200,
            ibat_ma: 4000,
            batt_temp: 340,
            ..Default::default()
        }),
        ..TickObs::default()
    };
    let o_no_plc = ctl.engine.step_tick(&mk_obs(1000, false));
    assert!(!o_no_plc.hw.mmi_suspend);
    assert_ne!(ctl.engine.phase_name(), "charge_limit");

    // 有 PLC 时仍正常走 PlcPassthrough 进 HoldState::ChargeLimit
    let o_plc = ctl.engine.step_tick(&mk_obs(2000, true));
    assert!(!o_plc.hw.mmi_suspend);
    assert_eq!(ctl.engine.phase_name(), "charge_limit");

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v360_w3a_f13_night_hold_soc_and_offline_morning_wakeup() {
    use crate::charge_limit::resolve_effective_charge_limit;

    let (base, env) = make_temp_env("w3a_f13_night_hold");

    // 1. 配置校验边界：0 / 70..=95 合法；69 / 96 / (70 - hyst < 60) 返回 out_of_range
    let mut cfg = Config {
        night_hold_soc: 0,
        ..Default::default()
    };
    assert!(cfg.validate().is_ok());
    cfg.night_hold_soc = 80;
    assert!(cfg.validate().is_ok());
    cfg.night_hold_soc = 69;
    assert_eq!(cfg.validate().unwrap_err().code, "out_of_range");
    cfg.night_hold_soc = 96;
    assert_eq!(cfg.validate().unwrap_err().code, "out_of_range");
    cfg.night_hold_soc = 70;
    cfg.charge_limit_hyst = 10;
    assert!(cfg.validate().is_ok());

    // sanitize 边界清洗
    let mut dirty = Config {
        night_hold_soc: 55,
        ..Default::default()
    };
    dirty.sanitize();
    assert_eq!(dirty.night_hold_soc, 0);
    dirty.night_hold_soc = 99;
    dirty.sanitize();
    assert_eq!(dirty.night_hold_soc, 95);

    // 2. resolve_effective_charge_limit 合并规则（单开 / 双开取 min）
    let mut c = Config {
        night_mode_enable: 1,
        night_hold_soc: 80,
        ..Default::default()
    };
    assert_eq!(resolve_effective_charge_limit(&c, false), None);
    assert_eq!(
        resolve_effective_charge_limit(&c, true),
        Some((80, "night_hold"))
    );
    c.charge_limit_enable = 1;
    c.charge_limit_soc = 90;
    assert_eq!(
        resolve_effective_charge_limit(&c, true),
        Some((80, "night_hold"))
    );
    assert_eq!(
        resolve_effective_charge_limit(&c, false),
        Some((90, "charge_limit"))
    );
    c.charge_limit_soc = 75;
    assert_eq!(
        resolve_effective_charge_limit(&c, true),
        Some((75, "charge_limit"))
    );

    // 3. 引擎端到端：仅夜间暂缓 80%，02:00 进 Hold(mmi=0) -> wired_online=0 离线态 06:59 保持 -> 07:00 自动退出 Hold 恢复充满
    assert!(conf_update_keys(
        &env,
        &[
            "CHARGE_LIMIT_ENABLE=0".to_string(),
            "NIGHT_MODE_ENABLE=1".to_string(),
            "NIGHT_START_HM=23:00".to_string(),
            "NIGHT_END_HM=07:00".to_string(),
            "NIGHT_HOLD_SOC=80".to_string(),
        ],
        false
    ));
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();

    let mk_night_obs = |now_ms: u64, wired_online: i64, ui_soc: i64, hhmm: u16, temp_full: bool| TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        mmi_supported: true,
        temp_full_once: temp_full,
        local_hhmm: Some(hhmm),
        batt: Some(BatteryLog {
            charge_type: if wired_online == 1 { 15 } else { 0 },
            wired_online,
            wired_vbus_mv: if wired_online == 1 { 9000 } else { 5000 },
            ui_soc,
            vbat_mv: 4200,
            ibat_ma: if wired_online == 1 { 3000 } else { 0 },
            batt_temp: 320,
            ..Default::default()
        }),
        ..TickObs::default()
    };

    // 02:00 充至 80% -> 进夜间暂缓停充 Hold，mmi_suspend=true，带非故障防呆归因
    let o_hold = ctl.engine.step_tick(&mk_night_obs(1_000, 1, 80, 200, false));
    assert!(o_hold.hw.mmi_suspend);
    assert_eq!(ctl.engine.phase_name(), "charge_limit");
    let lim = ctl.engine.limit_attribution();
    assert!(
        lim.text.contains("夜间暂缓停充（已达 80%，07:00 自动放开充满 · 非故障）"),
        "{}",
        lim.text
    );

    // 写 mmi=0 后内核置 wired_online=0, usb_online=1：06:59 仍在窗内，继续保持 Hold 且不误报未接入电源
    let o_pre = ctl.engine.step_tick(&mk_night_obs(3_000, 0, 80, 659, false));
    assert!(o_pre.hw.mmi_suspend);
    assert_eq!(ctl.engine.phase_name(), "charge_limit");
    let lim_off = ctl.engine.limit_attribution();
    assert!(
        lim_off.text.contains("夜间暂缓停充（已达 80%，07:00 自动放开充满 · 非故障）"),
        "{}",
        lim_off.text
    );

    // 到达 07:00（即使 wired_online=0 走 step_offline）-> 立即退出 Hold，mmi_suspend=false 恢复充电
    let o_wake = ctl.engine.step_tick(&mk_night_obs(5_000, 0, 80, 700, false));
    assert!(!o_wake.hw.mmi_suspend);
    assert_eq!(ctl.engine.phase_name(), "idle");

    // 02:30 再次进入夜间暂缓，但开启「本次临时充满 100%」-> 跳过暂缓继续充电
    let o_skip = ctl.engine.step_tick(&mk_night_obs(7_000, 1, 82, 230, true));
    assert!(!o_skip.hw.mmi_suspend);
    assert_ne!(ctl.engine.phase_name(), "charge_limit");

    // 4. status 尾部冻结契约：夜间暂缓停充生效时输出 NIGHT_HOLD_ACTIVE=1 / EFF_CHARGE_LIMIT_* / TEMP_SESSION_ITEMS=night_hold
    fs::write(
        &env.content_file,
        ",320,310,4200,4198,0,80,80,1,15,0,0,5000,80,1,4500,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    // 使用覆盖全天的时段（与本地时钟无关）测试离线 status 推导：配置 00:00..23:59 并配合非夜间锁定时通过活跃 .state 校验
    fs::create_dir_all(env.mod_dir.join("logs")).unwrap();
    fs::write(
        env.state_file(),
        "PHASE=charge_limit\nCHARGE_LIMIT_MODE=suspend_mmi\nNIGHT_ACTIVE=1\n",
    )
    .unwrap();
    // 构造一个已持 ctl_pid 的状态不依赖真进程，直接验证非 ctl_pid 时把时段设为覆盖全天或在 ctl_pid 缺失态验证：
    // 由于单元测试环境本地时钟已锁定，改用涵盖当前时间的夜间窗口验证 status 全链路
    let cur_hm = crate::sys::local_hhmm_if_locked().unwrap_or(200);
    let start_h = (cur_hm / 100 + 23) % 24;
    let end_h = (cur_hm / 100 + 2) % 24;
    assert!(conf_update_keys(
        &env,
        &[
            format!("NIGHT_START_HM={:02}:00", start_h),
            format!("NIGHT_END_HM={:02}:00", end_h),
        ],
        false
    ));
    let (_, st_night) = dispatch_webui(&env, &["status".into()]);
    assert!(st_night.contains("NIGHT_HOLD_ACTIVE=1\n"), "{}", st_night);
    assert!(st_night.contains("EFF_CHARGE_LIMIT_SOC=80\n"), "{}", st_night);
    assert!(
        st_night.contains("EFF_CHARGE_LIMIT_SOURCE=night_hold\n"),
        "{}",
        st_night
    );
    assert!(
        st_night.contains("TEMP_SESSION_ITEMS=night_hold\n"),
        "{}",
        st_night
    );

    // 5. 欧加内核写 mmi=0 致 battery_log.wired_online=0、物理 usb/online=1 时，status 仍保持 WIRED_ONLINE=1 与 NIGHT_HOLD_ACTIVE=1；物理拔线 usb/online=0 立即归 0
    fs::write(
        &env.content_file,
        ",320,310,4200,4198,0,80,80,0,15,0,0,5000,80,1,4500,6000,3000,0,98,3800,5900\n",
    )
    .unwrap();
    fs::write(&env.mmi_file, "0\n").unwrap();
    fs::write(&env.usb_online_file, "1\n").unwrap();
    let (_, st_mmi_pause) = dispatch_webui(&env, &["status".into()]);
    assert!(st_mmi_pause.contains("WIRED_ONLINE=1\n"), "{}", st_mmi_pause);
    assert!(
        st_mmi_pause.contains("NIGHT_HOLD_ACTIVE=1\n"),
        "{}",
        st_mmi_pause
    );
    fs::write(&env.usb_online_file, "0\n").unwrap();
    let (_, st_phys_unplug) = dispatch_webui(&env, &["status".into()]);
    assert!(
        st_phys_unplug.contains("WIRED_ONLINE=0\n"),
        "{}",
        st_phys_unplug
    );
    assert!(
        st_phys_unplug.contains("NIGHT_HOLD_ACTIVE=0\n"),
        "{}",
        st_phys_unplug
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v353_w4a_f07_runtime_stats_five_subsystems_boot_id_and_zero_idle_writes() {
    let (base, env) = make_temp_env("w4a_f07_runtime_stats");
    fs::create_dir_all(&env.log_dir).unwrap();
    fs::write(&env.boot_id_file, "boot-w4a-100\n").unwrap();

    // 1. 冷态纯只读查询：零文件写入（不创建任何统计隐藏文件）且固定 5 行 7 段契约
    let (rc0, out0) = dispatch_webui(&env, &["runtime_stats".into()]);
    assert_eq!(rc0, 0, "{}", out0);
    assert!(out0.contains("RESULT=ok\n"), "{}", out0);
    assert!(out0.contains("BOOT_ID=boot-w4a-100\n"), "{}", out0);
    assert!(out0.contains("UPTIME_SEC="), "{}", out0);
    assert!(out0.contains("RT_COUNT=5\n"), "{}", out0);
    assert!(!env.svc_stats_file().exists());
    assert!(!env.ctl_last_stats_file().exists());
    assert!(!env.display_oc_stats_file().exists());
    assert!(!env.low_batt_stats_file().exists());

    let expected_ids = ["service", "charging", "touch", "display_oc", "low_batt"];
    for (i, id) in expected_ids.iter().enumerate() {
        let line = out0
            .lines()
            .find(|l| l.starts_with(&format!("RT_{}=", i + 1)))
            .expect("missing RT line");
        let body = line.split_once('=').unwrap().1;
        let cols: Vec<&str> = body.split('|').collect();
        assert_eq!(cols.len(), 7, "bad 7-col contract: {}", line);
        assert_eq!(cols[0], *id);
    }

    // 2. 写入同 boot_id 的 5 守护计数器并启用 native 防省电策略，验证聚合回读与白话备注
    assert!(crate::webui::runtime_stats::write_boot_kv_stats(
        &env.svc_stats_file(),
        "boot-w4a-100",
        &[
            ("epoll_wakes", 7),
            ("skips", 2),
            ("ctl_spawns", 3),
            ("conf_reloads", 4),
        ],
        &[],
    ));
    assert!(crate::webui::runtime_stats::write_boot_kv_stats(
        &env.ctl_last_stats_file(),
        "boot-w4a-100",
        &[("ticks", 420), ("skips", 315), ("writes", 18)],
        &[("last_session_id", "1798860000")],
    ));
    assert!(crate::touch::write_state_with_stats(
        &env,
        1,
        1,
        360,
        1,
        "applied",
        Some((120, 118, 2)),
    ));
    assert!(crate::webui::runtime_stats::write_boot_kv_stats(
        &env.display_oc_stats_file(),
        "boot-w4a-100",
        &[("polls", 900), ("zero_fork_polls", 892), ("kicks", 5)],
        &[],
    ));
    assert!(crate::webui::runtime_stats::write_boot_kv_stats(
        &env.low_batt_stats_file(),
        "boot-w4a-100",
        &[("checks", 60), ("skips", 59), ("ops", 1)],
        &[],
    ));
    assert!(conf_update_keys(
        &env,
        &[
            "LOW_BATT_HOLD_ENABLE=1".to_string(),
            "LOW_BATT_HOLD_MODE=native".to_string(),
        ],
        false
    ));
    fs::write(crate::low_batt::applied_file(&env), "").unwrap();

    let (rc1, out1) = dispatch_webui(&env, &["runtime_stats".into()]);
    assert_eq!(rc1, 0, "{}", out1);
    assert!(out1.contains("RT_1=service|0|0|7|2|7|"), "{}", out1);
    assert!(
        out1.contains("RT_2=charging|0|0|420|315|18|当前未插电 0.00% 休眠 · 上次会话累计跳过 315 次 / 写节点 18 次"),
        "{}",
        out1
    );
    assert!(out1.contains("RT_3=touch|0|0|120|118|2|"), "{}", out1);
    assert!(out1.contains("RT_4=display_oc|0|0|900|892|5|"), "{}", out1);
    assert!(
        out1.contains("RT_5=low_batt|0|0|60|59|1|native 静态策略已生效（零常驻进程）"),
        "{}",
        out1
    );

    // 3. 模拟设备重启（boot_id 切换）：全部陈旧计数必须按本轮开机 0 计数展示，绝不跨重启串数
    fs::write(&env.boot_id_file, "boot-w4a-200\n").unwrap();
    let (rc2, out2) = dispatch_webui(&env, &["runtime_stats".into()]);
    assert_eq!(rc2, 0, "{}", out2);
    assert!(out2.contains("BOOT_ID=boot-w4a-200\n"), "{}", out2);
    assert!(out2.contains("RT_1=service|0|0|0|0|0|"), "{}", out2);
    assert!(out2.contains("RT_2=charging|0|0|0|0|0|"), "{}", out2);
    assert!(out2.contains("RT_3=touch|0|0|0|0|0|"), "{}", out2);
    assert!(out2.contains("RT_4=display_oc|0|0|0|0|0|"), "{}", out2);
    assert!(out2.contains("RT_5=low_batt|0|0|0|0|0|"), "{}", out2);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v353_w4a_f10_compat_diff_ota_rotation_regressed_dtbo_and_ota_ack() {
    let (base, env) = make_temp_env("w4a_f10_compat_diff");
    fs::create_dir_all(&env.log_dir).unwrap();
    fs::create_dir_all(&env.cvchg_param_dir).unwrap();
    let _ = fs::remove_dir_all(&env.thermal_root);
    fs::create_dir_all(&env.thermal_root).unwrap();

    // 1. 构造健康开机态（OTA 前：5A/7A/144Hz 修改版 DTBO + 9 选票全齐 + 3 壳温区 + ko_abi=10）
    fs::write(
        env.log_dir.join(".mock_compat_env"),
        "ROM_BUILD=PKR110_16.0.3.200\nKERNEL_RELEASE=6.6.118-android15-8-g1111\n",
    )
    .unwrap();
    fs::write(&env.proc_modules, "cvchg 16384 0 - Live 0x0\n").unwrap();
    fs::write(env.cvchg_param_dir.join("ko_abi"), "10\n").unwrap();
    for &node in crate::sys::VOT_NODES {
        let d = env.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
    }
    fs::write(&env.mmi_file, "1\n").unwrap();
    fs::write(&env.plc_file, "status=2\n").unwrap();
    for (i, tz_name) in ["shell_back", "shell_front", "shell_frame"].iter().enumerate() {
        let tz = env.thermal_root.join(format!("thermal_zone{}", 60 + i));
        fs::create_dir_all(&tz).unwrap();
        fs::write(tz.join("type"), format!("{}\n", tz_name)).unwrap();
        fs::write(tz.join("emul_temp"), "0\n").unwrap();
        fs::write(tz.join("temp"), "31000\n").unwrap();
    }
    let dtbo_pre = crate::dtbo::DtboCaps {
        pps_5a: Some(true),
        pps_ma: 5000,
        ufcs_7a: Some(true),
        oc_hz: Some(144),
        tool_installed: true,
    };
    assert!(crate::dtbo::write_dtbo_caps(&env, &dtbo_pre));

    let cur_pre = crate::webui::compat_diff::collect_compat_snapshot(&env);
    assert_eq!(cur_pre.rom_build, "PKR110_16.0.3.200");
    assert_eq!(cur_pre.cvchg_ko, "ok:abi10");
    assert_eq!(cur_pre.pps_55w, "dtbo_5a_native");
    assert_eq!(cur_pre.votables_core, "9/9:ok");
    assert_eq!(cur_pre.dtbo_caps, "pps5a=1,ufcs7a=1,oc=144");
    assert!(crate::webui::compat_diff::sync_boot_compat(&env, &cur_pre));
    assert!(env.last_good_compat_file().is_file());
    assert!(!env.prev_good_compat_file().is_file());

    let (rc0, d0) = dispatch_webui(&env, &["compat_diff".into()]);
    assert_eq!(rc0, 0, "{}", d0);
    assert!(d0.contains("HAS_BASELINE=1\n"), "{}", d0);
    assert!(d0.contains("HAS_DIFF=0\n"), "{}", d0);
    assert!(d0.contains("DIFF_COUNT=12\n"), "{}", d0);
    assert!(d0.contains("UNCHANGED_COUNT=12\n"), "{}", d0);

    // 2. 模拟 ColorOS 月度 OTA：系统升版 + DTBO 被覆盖回原厂 3A/120Hz（但 Hook G scan_ok=1 未插 PPS captured=0 应识别为 hook_g_ready） + 缺失 1 路壳温温区 + 写 .ota_alert
    fs::write(
        env.cvchg_param_dir.join("pps_unlock_stat"),
        "1 0 0 0 0 0 0 0 0\n",
    )
    .unwrap();
    fs::write(
        env.log_dir.join(".mock_compat_env"),
        "ROM_BUILD=PKR110_16.0.10.500\nKERNEL_RELEASE=6.6.118-android15-8-g2222\n",
    )
    .unwrap();
    let dtbo_post = crate::dtbo::DtboCaps {
        pps_5a: Some(false),
        pps_ma: 3000,
        ufcs_7a: Some(false),
        oc_hz: Some(120),
        tool_installed: true,
    };
    assert!(crate::dtbo::write_dtbo_caps(&env, &dtbo_post));
    let _ = fs::remove_dir_all(env.thermal_root.join("thermal_zone62"));
    fs::write(env.log_dir.join(".ota_alert"), "OTA_ALERT=1\n").unwrap();

    // 连续模拟 OTA 后 2 次重启：.prev_good_compat 必须锁留 OTA 前快照，.last_good_compat 暂不覆写
    let cur_post = crate::webui::compat_diff::collect_compat_snapshot(&env);
    assert!(crate::webui::compat_diff::sync_boot_compat(&env, &cur_post));
    assert!(crate::webui::compat_diff::sync_boot_compat(&env, &cur_post));
    let prev_arch = crate::webui::compat_diff::read_compat_snapshot(&env.prev_good_compat_file())
        .expect("prev_good_compat archived");
    let last_held = crate::webui::compat_diff::read_compat_snapshot(&env.last_good_compat_file())
        .expect("last_good_compat kept before ack");
    assert_eq!(prev_arch.rom_build, "PKR110_16.0.3.200");
    assert_eq!(last_held.rom_build, "PKR110_16.0.3.200");

    let (rc1, d1) = dispatch_webui(&env, &["compat_diff".into()]);
    assert_eq!(rc1, 0, "{}", d1);
    assert!(d1.contains("HAS_BASELINE=1\n"), "{}", d1);
    assert!(d1.contains("HAS_DIFF=1\n"), "{}", d1);
    assert!(d1.contains("OTA_PENDING_ACK=1\n"), "{}", d1);
    assert!(d1.contains("PREV_BUILD=PKR110_16.0.3.200\n"), "{}", d1);
    assert!(d1.contains("CUR_BUILD=PKR110_16.0.10.500\n"), "{}", d1);
    assert!(
        d1.contains("DIFF_1=rom_build|changed|PKR110_16.0.3.200|PKR110_16.0.10.500|"),
        "{}",
        d1
    );
    assert!(
        d1.contains("DIFF_4=pps_55w|regressed|dtbo_5a_native|hook_g_ready|"),
        "{}",
        d1
    );
    assert!(
        d1.contains("DIFF_7=shell_tzs|regressed|3:shell_back,shell_front,shell_frame|2:shell_back,shell_front|"),
        "{}",
        d1
    );
    assert!(
        d1.contains("DIFF_8=dtbo_caps|regressed|pps5a=1,ufcs7a=1,oc=144|pps5a=0,ufcs7a=0,oc=120|OTA 覆盖了修改版 DTBO，可打开萤律 DTBO 重新提取修补"),
        "{}",
        d1
    );

    // 3. 调用 ota_ack：清除 .ota_alert、提升 .last_good_compat 至新版、仍保留 .prev_good_compat 供事后复查
    let (rc_ack, ack_out) = dispatch_webui(&env, &["ota_ack".into()]);
    assert_eq!(rc_ack, 0, "{}", ack_out);
    assert!(!env.log_dir.join(".ota_alert").exists());
    let last_new = crate::webui::compat_diff::read_compat_snapshot(&env.last_good_compat_file())
        .expect("last_good_compat promoted");
    assert_eq!(last_new.rom_build, "PKR110_16.0.10.500");

    let (rc2, d2) = dispatch_webui(&env, &["compat_diff".into()]);
    assert_eq!(rc2, 0, "{}", d2);
    assert!(d2.contains("OTA_PENDING_ACK=0\n"), "{}", d2);
    assert!(d2.contains("HAS_DIFF=1\n"), "{}", d2);
    assert!(d2.contains("PREV_BUILD=PKR110_16.0.3.200\n"), "{}", d2);
    assert!(d2.contains("CUR_BUILD=PKR110_16.0.10.500\n"), "{}", d2);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v353_w4a_f05p_csvmeta_cache_hit_no_regzip_and_live_note_merge() {
    use std::os::unix::fs::MetadataExt;

    let (base, env) = make_temp_env("w4a_f05p_csvmeta");
    fs::create_dir_all(&env.log_dir).unwrap();

    // 1. 纯函数校验：init 行声明 series=2S 时峰值功率按 2S 整机计算（4.4V * 9.0A * 2 = 79.2W，不腰斩）；
    //    声明 series=1S 时按 1S 计算（39.6W）；缺失 init series 时回退 default_series。
    let csv_2s = "\
epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n\
1798860000.000,init,,,,,,,start series=2S\n\
1798860001.000,25,4100,8000,340,11000,15,8000,\n\
1798860005.000,55,4400,9000,395,11000,15,9000,\n\
1798860010.000,85,4480,3000,380,11000,8,3000,\n";
    let m_2s = crate::webui::extract_csv_meta(csv_2s, crate::units::CellSeries::S1);
    assert_eq!(m_2s.proto_code, 15);
    assert_eq!(m_2s.soc0, 25);
    assert_eq!(m_2s.soc1, 85);
    assert_eq!(m_2s.peak_w_x10, 792); // 79.2 W（2S 覆盖 default_series=S1）

    let csv_1s = csv_2s.replace("series=2S", "series=1S");
    let m_1s = crate::webui::extract_csv_meta(&csv_1s, crate::units::CellSeries::S2);
    assert_eq!(m_1s.peak_w_x10, 396); // 39.6 W（1S 覆盖 default_series=S2）

    // 2. 冷启动 cmd_diag：验证 #v3 / 5 列 CSV= 零破坏 + 产出 #m1 缓存与 CSVMETA= 行
    let bn = "cvchg-run-1798860000.csv";
    let csv_path = env.log_dir.join(bn);
    fs::write(&csv_path, csv_2s).unwrap();

    let (rc0, diag0) = dispatch_webui(&env, &["diag".into()]);
    assert_eq!(rc0, 0, "{}", diag0);
    let v3_cache = fs::read_to_string(env.csv_cache_file()).unwrap();
    assert!(v3_cache.starts_with("#v3\n"), "{}", v3_cache);
    let csv_line = diag0
        .lines()
        .find(|l| l.starts_with(&format!("CSV={}|", bn)))
        .expect("missing CSV= line");
    assert_eq!(csv_line.split('|').count(), 5, "{}", csv_line);

    let m1_cache = fs::read_to_string(env.csv_meta_cache_file()).unwrap();
    assert!(m1_cache.starts_with("#m1\n"), "{}", m1_cache);
    assert!(
        diag0.contains(&format!("CSVMETA={}|15|25|85|79.2|\n", bn)),
        "{}",
        diag0
    );

    // 3. 修改用户备注（含 `|` 需清洗为 `/`）：实时合并到 CSVMETA=，且绝不重建 .csv_meta.cache
    let meta_before = fs::metadata(env.csv_meta_cache_file()).unwrap();
    let (rc_note, note_out) = dispatch_webui(
        &env,
        &["csv_note_set".into(), bn.into(), "卧室|原装100W".into()],
    );
    assert_eq!(rc_note, 0, "{}", note_out);

    let (rc1, diag1) = dispatch_webui(&env, &["diag".into()]);
    assert_eq!(rc1, 0, "{}", diag1);
    assert!(
        diag1.contains(&format!("CSVMETA={}|15|25|85|79.2|卧室/原装100W\n", bn)),
        "{}",
        diag1
    );
    let meta_after = fs::metadata(env.csv_meta_cache_file()).unwrap();
    assert_eq!(meta_before.ino(), meta_after.ino());

    // 4. 命中 .csv_rows.cache(#v3) + .csv_meta.cache(#m1) 免重跑 gzip -dc 铁证：
    //    放一份无法被 gzip 解压的伪 .csv.gz 文件，并将精确 (size, mtime) 预写入双缓存；
    //    若 cmd_diag 误调 gzip -dc 则必失败归 0；命中缓存直接输出 88.8W + 实时备注！
    let gz_bn = "cvchg-run-1798869999.csv.gz";
    let gz_path = env.log_dir.join(gz_bn);
    fs::write(&gz_path, b"NOT_A_VALID_GZIP_STREAM_PROOF").unwrap();
    let gz_meta = fs::metadata(&gz_path).unwrap();
    let (gz_sz, gz_mt) = (gz_meta.len(), gz_meta.mtime());
    fs::write(
        env.csv_cache_file(),
        format!("#v3\n{}|{}|{}|42|0|412|4460|2\n", gz_bn, gz_sz, gz_mt),
    )
    .unwrap();
    fs::write(
        env.csv_meta_cache_file(),
        format!("#m1\n{}|{}|{}|14|18|92|888\n", gz_bn, gz_sz, gz_mt),
    )
    .unwrap();
    let _ = fs::remove_file(&csv_path);
    let (rc_n2, _) = dispatch_webui(
        &env,
        &["csv_note_set".into(), gz_bn.into(), "SVOOC满血实测".into()],
    );
    assert_eq!(rc_n2, 0);

    let (rc2, diag2) = dispatch_webui(&env, &["diag".into()]);
    assert_eq!(rc2, 0, "{}", diag2);
    assert!(
        diag2.contains(&format!("CSV={}|42|0|41.2|4.46\n", gz_bn)),
        "{}",
        diag2
    );
    assert!(
        diag2.contains(&format!("CSVMETA={}|14|18|92|88.8|SVOOC满血实测\n", gz_bn)),
        "{}",
        diag2
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v353_w5a_temp_session_clear_night_hold_offline_and_active() {
    let (base, env) = make_temp_env("v353_w5a_night_clr");
    // 构造围绕当前本地时间的动态 70 分钟夜间窗，防止任何时刻（含 23:59）抖动
    let now_hhmm = crate::sys::local_hhmm_if_locked().expect("locked local tz in WSL test");
    let now_min = (now_hhmm / 100) * 60 + (now_hhmm % 100);
    let start_min = (now_min + 1440 - 10) % 1440;
    let end_min = (now_min + 60) % 1440;
    let start_hm = format!("{:02}:{:02}", start_min / 60, start_min % 60);
    let end_hm = format!("{:02}:{:02}", end_min / 60, end_min % 60);

    fs::write(&env.usb_online_file, "1\n").unwrap();
    fs::write(&env.mmi_file, "1\n").unwrap();
    let (rc_c, out_c) = dispatch_webui(
        &env,
        &[
            "set_conf".into(),
            "CHARGE_ENABLE=1".into(),
            "CHARGE_LIMIT_ENABLE=0".into(),
            "CHARGE_LIMIT_HYST=5".into(),
            "NIGHT_MODE_ENABLE=1".into(),
            format!("NIGHT_START_HM={}", start_hm),
            format!("NIGHT_END_HM={}", end_hm),
            "NIGHT_HOLD_SOC=80".into(),
        ],
    );
    assert_eq!(rc_c, 0, "{}", out_c);

    // 1) 单开 NIGHT_HOLD_SOC=80，离线达线 SOC=82 + temp_full：清除 temp_full 后保留 night_hold
    fs::write(
        &env.content_file,
        ",320,320,4200,4195,-1200,82,82,1,14,0,2200,10800,82,1,4560,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    assert!(crate::charge_limit::set_temp_full(&env, true));
    let (rc1, out1) = dispatch_webui(&env, &["temp_session_clear".into()]);
    assert_eq!(rc1, 0, "{}", out1);
    assert!(out1.contains("CLEARED_ITEMS=temp_full\n"), "{}", out1);
    assert!(out1.contains("REMAINING_ITEMS=night_hold\n"), "{}", out1);

    // 2) 回差区间保持态：SOC=78 在 [80-5, 80) 内且 mmi=0（was_active=true）-> 仍报 night_hold
    fs::write(&env.mmi_file, "0\n").unwrap();
    fs::write(
        &env.content_file,
        ",310,310,4160,4155,0,78,78,1,14,0,0,5000,78,1,4560,6000,3000,1,98,3800,5900\n",
    )
    .unwrap();
    let (rc2, out2) = dispatch_webui(&env, &["temp_session_clear".into()]);
    assert_eq!(rc2, 0, "{}", out2);
    assert!(out2.contains("REMAINING_ITEMS=night_hold\n"), "{}", out2);

    // 3) status 与 temp_session_clear 同口径对齐
    let (rc_s, st) = dispatch_webui(&env, &["status".into()]);
    assert_eq!(rc_s, 0, "{}", st);
    assert!(st.contains("EFF_CHARGE_LIMIT_SOURCE=night_hold\n"), "{}", st);
    assert!(st.contains("EFF_CHARGE_LIMIT_SOC=80\n"), "{}", st);

    // 4) usb_online=0 三态权威判离线（即便 battery_log 残留 wired_online=1 也不误报保持态）
    fs::write(&env.usb_online_file, "0\n").unwrap();
    let (rc3, out3) = dispatch_webui(&env, &["temp_session_clear".into()]);
    assert_eq!(rc3, 0, "{}", out3);
    assert!(out3.contains("REMAINING_ITEMS=\n"), "{}", out3);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v353_w5a_ownership_anonymous_ext_oc_and_haptics_module_no_false_conflict() {
    let (base, env) = make_temp_env("v353_w5a_own_hap");
    // 1) 外部屏幕超频守护活跃：即便 requested=0 未试踢，OWN_8 也必须实时匿名让渡为 external:oc_daemon
    fs::write(env.log_dir.join(".mock_ext_oc"), "1\n").unwrap();
    let (rc_o, out_o) = dispatch_webui(&env, &["ownership".into()]);
    assert_eq!(rc_o, 0, "{}", out_o);
    assert!(
        out_o.contains(
            "OWN_8=display_oc|0|0|deferred|0|0|external:oc_daemon|检测到外部屏幕超频守护活跃，本模块自动让渡\n"
        ),
        "{}",
        out_o
    );

    // 2) 模拟第三方马达震动增强模块（写 /sys/class/qcom-haptics/vmax + liboplusvibratoreffect.so）：100% 零误报
    let mod_parent = env.mod_dir.parent().unwrap();
    let hap_dir = mod_parent.join("haptics_enhancer_demo");
    fs::create_dir_all(hap_dir.join("system/vendor/lib64")).unwrap();
    fs::write(
        hap_dir.join("module.prop"),
        "id=haptics_enhancer_demo\nname=OPlusHapticsEnhancer\nversion=v1.0\ndescription=Tune qcom haptics motor\n",
    )
    .unwrap();
    fs::write(
        hap_dir.join("service.sh"),
        "#!/system/bin/sh\necho 2500 > /sys/class/qcom-haptics/vmax\n",
    )
    .unwrap();
    fs::write(
        hap_dir.join("system/vendor/lib64/liboplusvibratoreffect.so"),
        b"\x7fELFdummy_haptics_payload",
    )
    .unwrap();

    let rep = crate::conflicts::scan_conflicts(&env);
    assert!(
        rep.conflicts.is_empty(),
        "haptics module must not trigger false conflict: {:?}",
        rep.conflicts
    );
    let (rc_cf, out_cf) = dispatch_webui(&env, &["conflicts".into()]);
    assert_eq!(rc_cf, 0, "{}", out_cf);
    assert!(out_cf.contains("CONFLICT_COUNT=0\n"), "{}", out_cf);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v353_w5a_bundle_includes_w1_w4_views_anonymizes_csvmeta_notes_and_tp_tree() {
    use crate::bundle::{
        build_compat_probe_report_at, export_diag_bundle_with_opts, preview_diag_bundle,
        BundleExportOpts, CompatProbePaths,
    };

    let (base, env) = make_temp_env("v353_w5a_bndl_w5");
    // 准备有效 CSV + 含第三方包名的会话备注 + Wave 1-4 持久化状态文件
    let csv_bn = "cvchg-run-1700050000.csv";
    let mut csv_txt = String::from(
        "epoch,soc,vbat_mv,ibat_ma,temp01,vbus_mv,chgtype,target_ma,note\n\
         1700050000.0,init,,,,,,,start series=2S\n",
    );
    for i in 1..=4u64 {
        csv_txt.push_str(&format!(
            "{}.0,{},4200,4000,350,10800,15,5000,adj=0 err=0\n",
            1_700_050_000 + i,
            30 + i
        ));
    }
    fs::write(env.log_dir.join(csv_bn), csv_txt).unwrap();
    let (rc_n, out_n) = dispatch_webui(
        &env,
        &[
            "csv_note_set".into(),
            csv_bn.into(),
            "玩 com.demo.thirdparty.game 掉到5V".into(),
        ],
    );
    assert_eq!(rc_n, 0, "{}", out_n);
    fs::write(
        env.log_dir.join(".reason_timeline"),
        "1700050000|connect|cv|ok|15|45000|350|30\n",
    )
    .unwrap();
    fs::write(env.log_dir.join(".last_good_compat"), "rom_build=16.0.1\n").unwrap();
    fs::write(env.log_dir.join(".prev_good_compat"), "rom_build=16.0.0\n").unwrap();
    fs::write(env.log_dir.join(".last_conf_txn"), "TS=1700050000\n").unwrap();

    // 1) 预览与真实打包在 include_dmesg=false & repro_note=None 下计数 1:1 严格一致
    let preview = preview_diag_bundle(&env, true);
    let report = export_diag_bundle_with_opts(
        &env,
        &BundleExportOpts {
            selected_csv: None,
            include_dmesg: false,
            include_csv: true,
            repro_note: None,
        },
    )
    .expect("export_diag_bundle_with_opts");
    assert_eq!(
        preview.total_files, report.files,
        "preview.total_files={} != report.files={}",
        preview.total_files, report.files
    );

    let bundle_path = report.path.to_str().unwrap();
    let list_out = std::process::Command::new("tar")
        .args(["-tzf", bundle_path])
        .output()
        .expect("tar -tzf");
    assert!(list_out.status.success());
    let tar_list = String::from_utf8_lossy(&list_out.stdout);
    for expected in [
        "02_state/ownership.txt",
        "02_state/runtime_stats.txt",
        "02_state/compat_diff.txt",
        "02_state/preflight_audit.txt",
        "02_state/reason_timeline",
        "02_state/last_good_compat",
        "02_state/prev_good_compat",
        "02_state/last_conf_txn",
        "04_config/session_notes.conf",
    ] {
        assert!(
            preview.items.iter().any(|it| it.rel_path == expected),
            "missing in preview: {}",
            expected
        );
        assert!(
            tar_list.contains(expected),
            "missing in tarball: {}\n{}",
            expected,
            tar_list
        );
    }

    // 2) CSVMETA 与 session_notes.conf 中第三方包名均被匿名化为 app_NNN
    for rel in ["./02_state/diag.txt", "./04_config/session_notes.conf"] {
        let ex = std::process::Command::new("tar")
            .args(["-xOf", bundle_path, rel])
            .output()
            .expect("tar -xOf");
        assert!(ex.status.success(), "extract failed for {}", rel);
        let txt = String::from_utf8_lossy(&ex.stdout);
        assert!(
            !txt.contains("com.demo.thirdparty.game"),
            "third-party pkg leaked in {}: {}",
            rel,
            txt
        );
        assert!(
            txt.contains("app_001"),
            "expected anonymized alias app_001 in {}: {}",
            rel,
            txt
        );
    }

    // 3) IDEA-39：odm_firmware_tp_tree 只读列出排序截断的子目录与文件，且不跟随 symlink
    let tp_dir = base.join("odm_tp_mock");
    fs::create_dir_all(tp_dir.join("24811")).unwrap();
    fs::create_dir_all(tp_dir.join("24821")).unwrap();
    fs::write(tp_dir.join("24811/tp_limit.xml"), b"<secret/>").unwrap();
    fs::write(tp_dir.join("24811/a.bin"), b"bin").unwrap();
    fs::write(tp_dir.join("24821/b.xml"), b"<x/>").unwrap();
    #[cfg(unix)]
    {
        let _ = std::os::unix::fs::symlink(tp_dir.join("24811"), tp_dir.join("99999_link"));
        let _ = std::os::unix::fs::symlink(
            tp_dir.join("24811/a.bin"),
            tp_dir.join("24811/link.xml"),
        );
    }
    let empty_dirs: [&Path; 0] = [];
    let cp_txt = build_compat_probe_report_at(
        &env,
        &CompatProbePaths {
            bin_dirs: &empty_dirs,
            tp_fw_dir: &tp_dir,
            proc_tp_dir: &base.join("no_proc_tp"),
            policy_xml: &base.join("no_policy.xml"),
            media_vol_ro: Some("25"),
            media_vol_persist: Some("25"),
            service_list_raw: Some(""),
            dumpsys_display_raw: Some(""),
            fg_window_raw: Some(""),
        },
    );
    let tree_line = cp_txt
        .lines()
        .find(|l| l.starts_with("odm_firmware_tp_tree="))
        .expect("odm_firmware_tp_tree line");
    assert_eq!(
        tree_line,
        "odm_firmware_tp_tree=24811:[a.bin,tp_limit.xml];24821:[b.xml]",
        "{}",
        cp_txt
    );
    assert!(
        !tree_line.contains("99999_link"),
        "symlink dir leaked into tp_tree: {}",
        tree_line
    );
    assert!(
        !tree_line.contains("link.xml"),
        "symlink file leaked into tp_tree: {}",
        tree_line
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_v353_w5a_customize_migrates_wave1_to_4_log_assets() {
    let script_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("customize.sh");
    let raw = fs::read_to_string(&script_path).expect("read customize.sh");
    let mig_anchor = raw
        .find("for _sf in .ota_baseline")
        .expect("cross-ID _sf loop in customize.sh");
    let mig_slice = &raw[mig_anchor..(mig_anchor + 600).min(raw.len())];
    for asset in [
        "session_notes.conf",
        ".last_good_compat",
        ".prev_good_compat",
        ".reason_timeline",
        ".last_conf_txn",
        ".csv_meta.cache",
    ] {
        assert!(
            mig_slice.contains(asset),
            "customize.sh cross-ID migration missing {}: {}",
            asset,
            mig_slice
        );
    }
    let sh_bin = if std::process::Command::new("mksh")
        .arg("-c")
        .arg("true")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        "mksh"
    } else {
        "sh"
    };
    let st = std::process::Command::new(sh_bin)
        .arg("-n")
        .arg(&script_path)
        .status()
        .expect("syntax check customize.sh");
    assert!(st.success(), "{} -n customize.sh failed", sh_bin);
}

#[test]
fn test_v353_w5b4_oplus_hw_model_anti_spoof_and_cache_upgrade() {
    use crate::device::is_pkr110_model;
    use crate::sys::{get_device_model_with_sources, resolve_hw_device_model_with};

    let (base, env) = make_temp_env("v353_w5b4_hw_model");
    let mm_prop = base.join("my_manifest.build.prop");
    let odm_prop = base.join("odm.build.prop");
    let prj_file = base.join("prjName");

    // 1) ColorOS 17 /my_manifest/build.prop 直读抗伪装：getprop 被伪装为 "OnePlus 16"，
    //    my_manifest/build.prop 含 ro.product.odm.model=PJZ110 且 prjName=23821 -> 精准还原 "PJZ110"
    fs::write(
        &mm_prop,
        "# hardware manifest\nro.product.model=PJZ110\nro.product.odm.model=PJZ110\n",
    )
    .unwrap();
    fs::write(&prj_file, "23821\n").unwrap();
    let mut fallback_called = false;
    let m1 = resolve_hw_device_model_with(&[&mm_prop, &odm_prop], &prj_file, || {
        fallback_called = true;
        Some("OnePlus 16".to_string())
    });
    assert_eq!(m1.as_deref(), Some("PJZ110"));
    assert!(
        !fallback_called,
        "build.prop hit must be 0-fork without calling getprop fallback"
    );
    assert!(!is_pkr110_model(m1.as_deref().unwrap()));

    // 2) Ace 5 Pro (prjName=24811) 极端双层伪装恢复：即使 build.prop 与 getprop 全被改写为 "PLK110"，
    //    只要 prjName=24811 -> 恒还原 "PKR110"
    fs::write(&mm_prop, "ro.product.odm.model=PLK110\n").unwrap();
    fs::write(&prj_file, "24811\n").unwrap();
    let m2 = resolve_hw_device_model_with(&[&mm_prop], &prj_file, || Some("PLK110".to_string()));
    assert_eq!(m2.as_deref(), Some("PKR110"));
    assert!(is_pkr110_model(m2.as_deref().unwrap()));

    // 3) 外机 (prjName=23895) 恶意伪装 PKR110 Fail-Closed 拦截：
    //    build.prop 甚至写成 ro.product.model=PKR110，但 prjName=23895 != 24811 -> "OPLUS_23895"
    fs::write(&mm_prop, "ro.product.model=PKR110\n").unwrap();
    fs::write(&prj_file, "23895\n").unwrap();
    let m3 = resolve_hw_device_model_with(&[&mm_prop], &prj_file, || Some("PKR110".to_string()));
    assert_eq!(m3.as_deref(), Some("OPLUS_23895"));
    assert!(!is_pkr110_model(m3.as_deref().unwrap()));

    // 4) 旧版被污染无头 .device_model 自动作废升级；合法 hw1: 缓存 0-fork 直接命中
    fs::write(&mm_prop, "ro.product.odm.model=PJZ110\n").unwrap();
    fs::write(&prj_file, "23821\n").unwrap();
    fs::write(env.device_model_cache_file(), "OnePlus 16\n").unwrap();
    let m4 = get_device_model_with_sources(&env, &[&mm_prop], &prj_file, || {
        Some("OnePlus 16".to_string())
    });
    assert_eq!(m4, "PJZ110");
    let upgraded_cache = fs::read_to_string(env.device_model_cache_file()).unwrap();
    assert_eq!(upgraded_cache, "hw1:PJZ110\n");

    let mut hit_probe = false;
    let m4_hit = get_device_model_with_sources(
        &env,
        &[&base.join("nonexistent.prop")],
        &base.join("nonexistent.prj"),
        || {
            hit_probe = true;
            Some("SHOULD_NOT_BE_CALLED".to_string())
        },
    );
    assert_eq!(m4_hit, "PJZ110");
    assert!(!hit_probe, "valid hw1: cache must return 0-fork immediately");

    // 5) customize.sh 语法与防伪装锚点校验
    let script_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("customize.sh");
    let raw = fs::read_to_string(&script_path).expect("read customize.sh");
    for needle in [
        "/my_manifest/build.prop",
        "/proc/oplusVersion/prjName",
        "\"24811\"",
        "logs/.device_model",
    ] {
        assert!(raw.contains(needle), "customize.sh missing {}", needle);
    }
    let sh_bin = if std::process::Command::new("mksh")
        .arg("-c")
        .arg("true")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        "mksh"
    } else {
        "sh"
    };
    let st = std::process::Command::new(sh_bin)
        .arg("-n")
        .arg(&script_path)
        .status()
        .expect("syntax check customize.sh");
    assert!(st.success(), "{} -n customize.sh failed", sh_bin);

    let _ = fs::remove_dir_all(&base);
}
