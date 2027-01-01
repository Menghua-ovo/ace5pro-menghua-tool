// SPDX-License-Identifier: GPL-2.0-only
// Pure, deterministic charging state machine (`ControlEngine::step_tick`).
// Models all operating modes as a mutually exclusive algebraic state machine (`ChargePhase`)
// and outputs a declarative `DesiredHw` snapshot reconciled idempotently by the thin I/O shell.

use crate::config::Config;
use crate::app_charge::{evaluate_app_charge, AppChargeDecision, AppChargeInput, AppChargeProfile};
use crate::charge_limit::{
    evaluate_charge_limit, resolve_effective_charge_limit, ChargeLimitDecision, ChargeLimitInput,
    ChargeLimitMode,
};
use crate::night_mode::{apply_night_cap, evaluate_night_mode};
use crate::control::arbiter::{
    CandidateKind, StageACandidate, StageBVotes, TwoStageArbiter, VoteSource,
};
use crate::control::pid::{
    cp_vbus_headroom_bounds, is_cp_vbus_in_11v_band, GaugeTracker, HwTripObs, PidState, RegInput,
    COOL_TEMP_MAX_01C, CP_VBUS_CUT_MIN_INTERVAL_MS, CP_VBUS_CUT_PCT, CP_VBUS_FAST_POLL_MARGIN_MV,
    HW_TRIP_DERATE_PCT, LOW_TEMP_HOLD_01C, LOW_TEMP_RESUME_01C,
};
use crate::control::proto::{compute_pps_envelope, FastProto, PpsEnvContext, PpsEnvInput, TimerResetStrategy};
use crate::control::thermal::{TfgGuardState, ThermalInput, ThermalState, TFG_STALE_MS};
use crate::control::thresholds::{
    compute_eff_thresholds_full, effective_temp_bounds_with_svooc,
    need_ladder_hook, pps_55w_unlock_active as eval_pps_55w_unlock_active,
    should_conservative_engage, timer_reset_floor, EffThresholds,
    FullTermOutcome, FullTermSample, FullTermTracker, KernelSafetyParseResult,
    KernelSafetyShadowTracker, PpsUnlockStat, SustainedPeakTracker, SvoocStat, SvoocTrVerify,
    SvoocTrVerifyOutcome, TempBounds, TfgStat, TrThrottleObs, TrThrottleTracker, WarmStat,
    WiredBoostOemGate,
};
use crate::device::{DevicePolicy, PlatformCaps};
use crate::power::{cap_for_proto_req, ProtoCapReq};
use crate::sys::{is_valid_cell_vbat_mv, BatteryLog, MODULE_VERSION};
use crate::units::{BusMa, CellMa, CellMv, CellSeries, Temp01C};

pub const FAILSAFE_MAX_TRIPS: u8 = 2;
pub const FAILSAFE_RECOVER_DERATE_PCT: i64 = 80;
/// Adaptive session CV voltage backoff (mV) applied after a 1st FAILSAFE recovery
/// to widen headroom below `failsafe` on marginal/aging cells without affecting healthy sessions.
pub const FAILSAFE_RECOVER_SETPOINT_BACKOFF_MV: i64 = 20;
/// Quiescent high-SOC FAILSAFE_HOLD recovery:
/// 1) When `CHG_DISABLE=1` holds zero-current rest (`ibat <= 50mA`) below `warn_zone - 60mV`
///    (`setpoint - 120mV`, e.g. 4440mV OP13 / 4350mV PJD110) for >= 5s, allow derated re-engage;
/// 2) If resting OCV at very high SOC (e.g. >=92%) stays above `calm_vbat_max` but remains safely
///    below `stop_zone - 30mV` at zero current for >= 30s, hand over cleanly to stock (`FailsafeBreaker`)
///    so `CHG_DISABLE=1` can never permanently deadlock late-CV charging.
pub const FAILSAFE_CALM_RECOVER_MARGIN_MV: i64 = 60;
pub const FAILSAFE_CALM_RECOVER_MS: u64 = 5000;
pub const FAILSAFE_HIGH_SOC_HANDOVER_MS: u64 = 30_000;
pub const FAILSAFE_CALM_MAX_IBAT_MA: i64 = 50;
/// SOC threshold at which `oplus_vooc_fastchg_work` enables its monotonic `pre_ret_info` ratchet.
pub const ADSP_VOOC_RATCHET_SOC: i64 = 76;

pub fn compute_failsafe_derate_cap(
    trip_ibus: i64,
    target_current: i64,
    derate_floor_ma: i64,
    cap_current: i64,
    prev_ovp_cap: Option<BusMa>,
) -> BusMa {
    let base = if trip_ibus > 0 { trip_ibus } else { target_current };
    let mut next = (base * FAILSAFE_RECOVER_DERATE_PCT / 100).max(derate_floor_ma.max(500));
    if cap_current > 0 {
        next = next.min(cap_current);
    }
    if let Some(prev) = prev_ovp_cap {
        next = next.min(prev.0);
    }
    BusMa(next.max(300))
}

pub fn post_timer_reset_target(
    prev_target: BusMa,
    post_ibus: BusMa,
    discharging: bool,
    ramp_coarse_ma: i64,
    cap_current: BusMa,
    ceiling: BusMa,
) -> BusMa {
    let reclamp = if !discharging && post_ibus.0 > 0 {
        (post_ibus.0 + ramp_coarse_ma.max(500)).max(2000)
    } else {
        2000
    };
    let mut t = prev_target.0.min(reclamp);
    if cap_current.0 > 0 {
        t = t.min(cap_current.0);
    }
    if ceiling.0 > 0 {
        t = t.min(ceiling.0);
    }
    let floor = if cap_current.0 > 0 { 500.min(cap_current.0) } else { 500 };
    BusMa(t.max(floor).max(0))
}

pub const fn is_ht_hold_active(
    ht_hold_exists: bool,
    temp: Option<i64>,
    max_t: i64,
    res_t: i64,
) -> bool {
    match temp {
        Some(tv) => tv >= max_t || (ht_hold_exists && tv > res_t),
        None => ht_hold_exists,
    }
}

// ============================================================================
// Pure Observation Inputs & Declarative Desired-Hardware Outputs
// ============================================================================

#[derive(Clone, Debug, Default)]
pub struct StartupObs {
    pub now_ms: u64,
    pub dry_run: bool,
    pub cvchg_loaded: bool,
    pub init_temp: Option<i64>,
    pub ht_hold_exists: bool,
    pub plc_on: bool,
    pub plc_status: String,
    pub warm_stat: Option<WarmStat>,
    pub svooc_stat: Option<SvoocStat>,
}

#[derive(Clone, Debug, Default)]
pub struct HealthSample {
    pub puc_stat: Option<String>,
    pub warm_stat_raw: Option<String>,
    pub pdo_stat: Option<String>,
    pub svooc_stat_raw: Option<String>,
    pub ladder_hook_on: bool,
    pub full_hook_on: bool,
    pub warm_hook_on: bool,
    pub pdo_hook_on: bool,
    pub svooc_full_on: bool,
    pub svooc_warm_on: bool,
    pub svooc_init_cap_ma: i64,
    pub shell_inject_on: bool,
}

#[derive(Clone, Debug)]
pub struct TickObs {
    pub now_ms: u64,
    pub usb_online: Option<bool>,
    pub batt: Option<BatteryLog>,
    pub adapter_power: i64,
    pub cpa_power: i64,
    pub adapter_imax: i64,
    pub ufcs_base_max: i64,
    pub warm_stat: Option<WarmStat>,
    pub svooc_stat: Option<SvoocStat>,
    pub tfg_stat: Option<TfgStat>,
    pub pps_unlock_stat: Option<PpsUnlockStat>,
    pub cvchg_loaded: bool,
    pub plc_on: bool,
    pub plc_status: String,
    pub ht_hold_exists: bool,
    pub kernel_safety: KernelSafetyParseResult,
    pub health: Option<HealthSample>,
    /// 运行态「本次临时充满 100%」标记（logs/.temp_full_once）。
    pub temp_full_once: bool,
    /// `mmi_charging_enable` 节点可用。
    pub mmi_supported: bool,
    /// 本地墙钟 `HH:MM`（仅时区已锁定或合法覆盖时由 shell 注入，否则 None Fail-Safe）。
    pub local_hhmm: Option<u16>,
    /// 前台应用包名（只读 `logs/.touch_fg` 缓存，由 shell 注入；None = 未知/关闭）。
    pub app_charge_fg_pkg: Option<String>,
    /// 命中的前台联动档位（由 shell 按 mtime 缓存规则文件后注入）。
    pub app_charge_rule: Option<AppChargeProfile>,
    /// 梦华独占：屏幕是否点亮（未知时按亮屏处理，与 Shell `screen_is_on` 兜底一致）。
    pub screen_on: bool,
    /// V3.3.0 4F：`WIRED_ICL/status` 与 `WIRED_FCC/status` 原厂安全选票门控（仅 `charge_type==6` 采集）。
    pub wired_boost_oem_gate: WiredBoostOemGate,
}

impl Default for TickObs {
    fn default() -> Self {
        Self {
            now_ms: 0,
            usb_online: Some(true),
            batt: None,
            adapter_power: 0,
            cpa_power: 0,
            adapter_imax: 0,
            ufcs_base_max: 0,
            warm_stat: None,
            svooc_stat: None,
            tfg_stat: None,
            pps_unlock_stat: None,
            cvchg_loaded: true,
            plc_on: false,
            plc_status: String::new(),
            ht_hold_exists: false,
            kernel_safety: KernelSafetyParseResult::default(),
            health: None,
            temp_full_once: false,
            mmi_supported: true,
            local_hhmm: None,
            app_charge_fg_pkg: None,
            app_charge_rule: None,
            screen_on: true,
            wired_boost_oem_gate: WiredBoostOemGate::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CsvRowData {
    pub soc: i64,
    pub vbat_mv: i64,
    pub ibat_ma: i64,
    pub temp01: i64,
    pub vbus_mv: i64,
    pub chgtype: i64,
    pub target_ma: i64,
    pub note: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlOut {
    Released { clear_proto_disables: bool },
    Active { proto: FastProto, bus_ma: i64, force_write: bool },
    /// ADSP SVOOC AP-side thermal/warm assist: drives only `VOOC_CURR` + `COOL_DOWN=0` (with
    /// optional `svooc_warm_hook` 49.5°C & `shell_back` injection; never touches `FV_MAX`,
    /// `GAUGE_UPDATE`, or `full`/`ladder`/`pdo`/`svooc_full`).
    AdspAssist { vooc_curr_ma: i64 },
    /// V3.3.0 4B 固定档 PD(6) 9V 提速：仅驱动 `WIRED_ICL` / `WIRED_FCC`（不碰 `FV_MAX` /
    /// `COOL_DOWN` / `GAUGE_UPDATE` / `*_CURR` 与任何 `.ko` 钩子）。
    PdBoost { icl_ma: i64, fcc_ma: i64 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DesiredHooks {
    pub full: bool,
    pub ladder: bool,
    pub ladder_mv: i64,
    pub warm: bool,
    pub pdo: bool,
    pub svooc_full: bool,
    pub svooc_warm: bool,
    /// Pre-armed first-handshake SVOOC unlock cap (`svooc_init_cap_ma`, 0 = off).
    pub svooc_init_cap_ma: i64,
    /// Runtime 55W PPS OCP alignment hook (`pps_unlock_55w`, `pps_ibat_target_ma`).
    pub pps_unlock_55w: bool,
    pub pps_unlock_canary: bool,
    pub pps_ibat_target_ma: i64,
    pub shell_inject_val: Option<i64>,
}

impl DesiredHooks {
    #[cfg(test)]
    pub const fn any_kernel_hook(self) -> bool {
        self.full
            || self.ladder
            || self.warm
            || self.pdo
            || self.svooc_full
            || self.svooc_warm
            || self.svooc_init_cap_ma > 0
            || self.pps_unlock_55w
    }
}

/// Named hook eligibility gates derived once per tick from current phase, protocol & battery state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct HookGates {
    warm: bool,
    svooc_warm: bool,
    shell_eligible: bool,
    is_svooc: bool,
}

/// Shared per-tick immutable context for `step_active` sub-checks.
#[derive(Clone, Copy)]
struct ActiveTickCtx {
    proto: FastProto,
    v_high: bool,
    cv_only: bool,
    eff_cap: i64,
    ibat_ibus: BusMa,
    ceiling: BusMa,
    tfg_protect: Option<BusMa>,
    kernel_safety: Option<BusMa>,
}

/// Unified emergency / protection cut variants handled by `commit_cut_decision()`.
#[derive(Clone, Copy)]
enum CutKind {
    Emerg { exceed_mv: i64, step_pct: i64 },
    HardRed,
    HwTrip,
    CpHeadroom,
}

/// Unified parameters for all emergency/overvolt/CP/HW-trip current cuts.
struct CutRequest {
    kind: CutKind,
    cand: StageACandidate,
    eff_cap: i64,
    ceiling: BusMa,
    tfg_protect: Option<BusMa>,
    kernel_safety: Option<BusMa>,
    cv_only: bool,
    csv_tag: &'static str,
    log_prefix: String,
}

/// Declarative desired hardware actuator state, reconciled idempotently by the I/O shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DesiredHw {
    pub control: ControlOut,
    pub chg_disable: bool,
    pub apply_proto_switches: bool,
    pub ht_hold: bool,
    /// 仅 `HoldState::ChargeLimit { mode_tag: "suspend_mmi" }` 为 true，其余相位恒 false。
    pub mmi_suspend: bool,
    pub fv_target: i64,
    pub gauge_rate: i64,
    pub hooks: DesiredHooks,
}

/// Rare edge-triggered side effects alongside declarative `DesiredHw`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TickEvent {
    Log(String),
    Csv(CsvRowData),
    RearmGauge(i64),
    TimerReset(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TickOutput {
    pub hw: DesiredHw,
    pub events: Vec<TickEvent>,
    pub sleep_ms: u64,
    pub exit_code: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateSnapshot {
    pub phase: &'static str,
    /// ChargeLimit 相位的执行模式 tag（否则空串），供 `CHARGE_LIMIT_ACT_MODE` 透出。
    pub charge_limit_mode: &'static str,
    /// 夜间慢充调度当前是否生效（供 `NIGHT_ACTIVE` 透出）。
    pub night_active: bool,
    /// 前台应用联动当前是否生效。
    pub app_charge_active: bool,
    /// 前台应用联动命中的包名（空串表示无）。
    pub app_charge_fg_pkg: String,
    /// 前台应用联动档位 tag（off/default/gentle/cap/bypass/bypass_low_soc/bypass_unavail）。
    pub app_charge_profile: &'static str,
    pub engaged: bool,
    pub cv_only: bool,
    pub target_ma: i64,
    pub ceiling_ma: i64,
    pub thermal_pred: i64,
    pub timer_count: i64,
    pub drop_count: i64,
    pub proto_replug_mask: u8,
    /// 梦华 UI-1：实时限流归因（口径对齐现网 Shell `diagnose_charge_limit`）。
    pub limit_code: &'static str,
    pub limit_level: &'static str,
    pub limit_text: String,
    pub limit_voter: String,
    pub limit_val_ma: i64,
    /// V3.3.0 4B：固定档 PD 提速运行态（写入 `.state` 供 `webui status` 零 I/O 透传）。
    pub pd_boost_active: bool,
    pub pd_boost_state: &'static str,
    pub pd_eff_icl_ma: i64,
    pub pd_eff_fcc_ma: i64,
    /// V3.3.0 4G（B12）：`T_FG` 样本是否新鲜（`ok && seq>0` 且 15s 内序号推进）与实际降流标志。
    pub tfg_fresh: bool,
    pub tfg_derating: bool,
}

/// 梦华 UI-1：实时限流归因结果（口径对齐现网 Shell `diagnose_charge_limit`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LimitAttribution {
    pub code: &'static str,
    pub level: &'static str,
    pub text: String,
    pub voter: String,
    pub val_ma: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThermalSnapshot {
    pub temp01: i64,
    pub pred: i64,
    pub ith_cur: i64,
    pub ceil: i64,
}

// ============================================================================
// Mutually Exclusive Algebraic State Machine
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CvStage {
    Ramp,
    HighSocGentleRamp,
    CvOnly { unlock_hits: u8 },
}

impl CvStage {
    pub const fn is_cv_only(self) -> bool {
        matches!(self, Self::CvOnly { .. })
    }
    pub const fn is_high_soc_ramp(self) -> bool {
        matches!(self, Self::HighSocGentleRamp)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldState {
    FailsafeLatch {
        calm_since_ms: u64,
        rest_since_ms: u64,
    },
    FailsafeBreaker,
    HighTemp,
    LowTemp,
    PlcBypass { clear_hits: u8, timeout_hits: u8 },
    DoneFull,
    DropLatched,
    ChargeLimit { mode_tag: &'static str },
    AppChargeBypass,
}

/// State that exists ONLY during active fast-charge control (dropped automatically on exit).
#[derive(Clone, Debug)]
pub struct ActiveSession {
    pub proto: FastProto,
    pub target: BusMa,
    pub ceiling: BusMa,
    pub last_written: BusMa,
    pub last_win_voter: Option<VoteSource>,
    pub cv_stage: CvStage,
    pub pid: PidState,
    pub gauge: GaugeTracker,
    pub full_term: FullTermTracker,
    pub peak_tracker: SustainedPeakTracker,
    pub tr_throttle: TrThrottleTracker,
    pub safety_shadow: KernelSafetyShadowTracker,
    pub saw_high_v: bool,
    pub throttle_hits: i64,
    pub renegotiate_until_ms: u64,
    pub drop_lo_since_ms: u64,
    pub gate_log_ms: u64,
    pub last_timer_reset_ms: u64,
    pub failsafe_hits: i64,
    pub failsafe_since_ms: u64,
    pub failsafe_last_hit_ms: u64,
    pub failsafe_trip_ibus: i64,
    pub zero_ibat_hits: i64,
    pub ladder_dead: bool,
}

impl ActiveSession {
    fn new(proto: FastProto, now_ms: u64) -> Self {
        let mut pid = PidState::default();
        pid.reset_for_proto_switch(now_ms);
        let mut gauge = GaugeTracker::default();
        gauge.reset();
        gauge.engage_ms = now_ms;
        Self {
            proto,
            target: BusMa(0),
            ceiling: BusMa(0),
            last_written: BusMa(-1),
            last_win_voter: None,
            cv_stage: CvStage::Ramp,
            pid,
            gauge,
            full_term: FullTermTracker::default(),
            peak_tracker: SustainedPeakTracker::default(),
            tr_throttle: TrThrottleTracker::default(),
            safety_shadow: KernelSafetyShadowTracker::default(),
            saw_high_v: false,
            throttle_hits: 0,
            renegotiate_until_ms: 0,
            drop_lo_since_ms: 0,
            gate_log_ms: 0,
            last_timer_reset_ms: now_ms,
            failsafe_hits: 0,
            failsafe_since_ms: 0,
            failsafe_last_hit_ms: 0,
            failsafe_trip_ibus: 0,
            zero_ibat_hits: 0,
            ladder_dead: false,
        }
    }
}

/// AP-side thermal/T_FG/warm-hook assist state for Qualcomm ADSP SVOOC (no PID, no voltage-curve hooks).
#[derive(Clone, Debug)]
pub struct AdspAssistSession {
    pub vooc_curr_ma: BusMa,
    pub ceiling: BusMa,
    pub safety_shadow: KernelSafetyShadowTracker,
}

// ============================================================================
// V3.3.0 4B：普通有线 / 固定档 PD(6) 9V 充电提速（默认关闭，仅 WIRED_ICL / WIRED_FCC）
// ============================================================================

/// Oplus `charge_type` for fixed-PDO PD (9V / 12V standard PD, no PPS).
pub const PD_BOOST_CHGTYPE: i64 = 6;
/// 施密特进入门槛：必须确认已握手 9V 及以上固定 PD 档。
pub const PD_BOOST_ENTER_VBUS_MV: i64 = 8000;
/// 施密特回差退出门槛：掉回 5V 区间即释放，防 8V 附近反复抖动。
pub const PD_BOOST_EXIT_VBUS_MV: i64 = 7500;
pub const PD_BOOST_ICL_MIN_MA: i64 = 1000;
pub const PD_BOOST_ICL_MAX_MA: i64 = 3000;
pub const PD_BOOST_FCC_MIN_MA: i64 = 1000;
pub const PD_BOOST_FCC_MAX_MA: i64 = 4500;
/// 满充让渡阈值：`ui_soc >= 100` 时立即退出 PdBoost，把满充截止交还原厂。
pub const PD_BOOST_FULL_SOC: i64 = 100;

/// 固定档 PD(6) 9V 提速会话态（仅存在于 `ChargePhase::PdBoost` 期间）。
#[derive(Clone, Debug)]
pub struct PdBoostSession {
    /// 已仲裁的逻辑目标（写值时再除以 `votable_div`）。
    pub icl_ma: i64,
    pub fcc_ma: i64,
    /// 当前生效的温控上限（与 `fcc_ma` 同口径），仅用于日志/状态透出。
    pub thermal_ceil_ma: i64,
}

/// 纯函数入参：固定档 PD 提速对外状态枚举判定（`webui status` 与 `.state` 共用）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PdBoostClassifyInput {
    pub charge_enable: u8,
    pub pd_enable: u8,
    /// `caps.has_wired_icl && caps.has_wired_fcc`
    pub nodes_ok: bool,
    /// V3.3.0 4G（N14）：`WIRED_ICL/status` 与 `WIRED_FCC/status` 原厂选票不可核实（Fail-Closed）。
    pub oem_unverified: bool,
    /// `batt.wired_online == 1`
    pub online: bool,
    pub charge_type: i64,
    pub vbus_mv: i64,
    pub failsafe: bool,
    /// `Hold(HighTemp)` 或 `batt_temp >= engage_max`
    pub high_temp: bool,
    /// `PlcBypass` / `ChargeLimit` / `AppChargeBypass`
    pub bypass: bool,
    pub in_boost: bool,
    pub write_fail: bool,
}

/// 契约第三节枚举：`off / active / standby / low_vbus / high_temp / bypass / failsafe / node_unavail`。
/// 优先级：`off → failsafe → node_unavail → high_temp → bypass → active → low_vbus → standby`。
/// 低温（`LowTemp` hold）契约未定义枚举，归入 `standby`。
pub fn classify_pd_boost_state(i: &PdBoostClassifyInput) -> &'static str {
    if i.charge_enable != 1 || i.pd_enable != 1 {
        return "off";
    }
    if i.failsafe {
        return "failsafe";
    }
    if !i.nodes_ok || i.write_fail {
        return "node_unavail";
    }
    if i.oem_unverified {
        return "oem_unverified";
    }
    if i.high_temp {
        return "high_temp";
    }
    if i.bypass {
        return "bypass";
    }
    if i.in_boost {
        return "active";
    }
    if i.online && i.charge_type == PD_BOOST_CHGTYPE && i.vbus_mv < PD_BOOST_ENTER_VBUS_MV {
        return "low_vbus";
    }
    "standby"
}

/// `CellSeries::cell_to_bus` 的逆换算：仅 1S + 高压电荷泵时 bus = cell/2（2S 恒等）。
const fn pd_bus_to_cell_ma(series: CellSeries, high_v: bool, bus_ma: i64) -> i64 {
    match (series, high_v) {
        (CellSeries::S1, true) => bus_ma * 2,
        _ => bus_ma,
    }
}

#[derive(Clone, Debug)]
pub enum ChargePhase {
    Idle,
    Hold(HoldState),
    Active(Box<ActiveSession>),
    AdspVoocAssist(Box<AdspAssistSession>),
    PdBoost(Box<PdBoostSession>),
}

/// Hysteresis battery-temperature gate for `shell_back/emul_temp` injection (0.1°C).
/// UFCS/PPS: arms at >=37.0°C and releases at <=35.0°C (preserves real skin temp during cold charging).
/// SVOOC (`SVOOC_CV_ENABLE=1`): arms at >=33.0°C (above kernel 32.1°C `oplus_comm_check_shell_temp`
/// cutoff, ahead of OEM 38.0°C SVOOC shell derate) and releases at <=31.5°C.
pub const SHELL_GATE_ON_01C: i64 = 370;
pub const SHELL_GATE_OFF_01C: i64 = 350;
pub const SHELL_GATE_SVOOC_ON_01C: i64 = 330;
pub const SHELL_GATE_SVOOC_OFF_01C: i64 = 315;
/// V3.6.0 OPT-V360-02：热壳温双门控触发线（40.0°C）、防 1Hz 震荡最小护航窗（180s）及温差安全红线（<=13.5°C，严守内核 |ΔT|<=14.9°C）。
pub const SHELL_HOT_TRIGGER_01C: i64 = 400;
pub const SHELL_HOT_HOLD_MS: u64 = 180_000;
pub const SHELL_DELTA_GUARD_BATT_01C: i64 = 435;
pub const SHELL_DELTA_RELEASE_BATT_01C: i64 = 420;
pub const SHELL_MAX_SAFE_DELTA_01C: i64 = 135;

/// Low-frequency CSV tail sampling cadence (ms) after leaving `Active` / `AdspVoocAssist`
/// while an already-engaged charging session remains online (`Idle` or `Hold(*)`).
pub const STOCK_CSV_INTERVAL_MS: u64 = 10_000;
/// Sustained near-zero charging current threshold (mA) for full-charge / bypass tail quiesce.
pub const STOCK_CSV_QUIET_MAX_IBAT_MA: i64 = 50;
/// Hysteresis charging current threshold (mA) to un-quiesce tail CSV logging if charging resumes.
pub const STOCK_CSV_RESUME_IBAT_MA: i64 = 150;
/// Duration (ms) of sustained full-charge (`ui_soc >= 100`) or `bypass` quiescence before
/// stopping periodic `stock_tail` rows (prevents overnight idle bloat & chart compression).
pub const STOCK_CSV_QUIET_STOP_MS: u64 = 60_000;

/// Typed sample passed to `StockCsvTracker` on non-active ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StockCsvSample {
    pub now_ms: u64,
    pub ui_soc: i64,
    pub ibat_ma: i64,
    pub discharging: bool,
    pub phase: &'static str,
}

/// Pure session-scoped tracker that keeps CSV curves continuous at low frequency after
/// leaving `Active` / `AdspVoocAssist`, avoiding duplicate rows, preventing overnight
/// zero-current idle bloat, and never polluting unengaged 5V/PD/DCP sessions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StockCsvTracker {
    pub armed: bool,
    pub has_emitted: bool,
    pub last_csv_ms: u64,
    pub last_soc: Option<i64>,
    pub last_phase: Option<&'static str>,
    pub quiet_since_ms: Option<u64>,
    pub quiesced: bool,
}

impl StockCsvTracker {
    pub fn arm(&mut self) {
        self.armed = true;
        self.quiet_since_ms = None;
        self.quiesced = false;
    }

    pub fn observe_emitted(&mut self, now_ms: u64, ui_soc: i64, phase: &'static str) {
        if self.last_phase != Some(phase) {
            self.quiet_since_ms = None;
            self.quiesced = false;
        }
        self.has_emitted = true;
        self.last_csv_ms = now_ms;
        self.last_soc = Some(ui_soc);
        self.last_phase = Some(phase);
    }

    /// Evaluate whether a non-active `stock_tail` row should be emitted for `s`, updating
    /// full-charge / bypass quiescence state deterministically on virtual `s.now_ms`.
    pub fn step_tail(&mut self, s: StockCsvSample) -> bool {
        if !self.armed {
            return false;
        }
        let phase_changed = self.last_phase != Some(s.phase);
        let soc_changed = self.last_soc != Some(s.ui_soc);
        let is_bypass = s.phase == "bypass";
        let is_charge_limit = s.phase == "charge_limit";
        let quiet_zone = s.ui_soc >= 100 || is_bypass || is_charge_limit;
        let quiet_curr = s.discharging || s.ibat_ma <= STOCK_CSV_QUIET_MAX_IBAT_MA;
        let active_resume = !s.discharging && s.ibat_ma >= STOCK_CSV_RESUME_IBAT_MA;

        if self.quiesced {
            let wake = phase_changed
                || active_resume
                || (!is_bypass && !is_charge_limit && s.ui_soc < 100)
                || ((is_bypass || is_charge_limit) && soc_changed);
            if !wake {
                return false;
            }
            self.quiesced = false;
            self.quiet_since_ms = None;
        }

        if phase_changed {
            self.quiet_since_ms = None;
        }

        if quiet_zone && quiet_curr {
            match self.quiet_since_ms {
                None => self.quiet_since_ms = Some(s.now_ms),
                Some(since) => {
                    if s.now_ms.saturating_sub(since) >= STOCK_CSV_QUIET_STOP_MS {
                        self.quiesced = true;
                        if phase_changed || soc_changed {
                            self.observe_emitted(s.now_ms, s.ui_soc, s.phase);
                            return true;
                        }
                        return false;
                    }
                }
            }
        } else {
            self.quiet_since_ms = None;
        }

        let due = !self.has_emitted
            || s.now_ms.saturating_sub(self.last_csv_ms) >= STOCK_CSV_INTERVAL_MS
            || soc_changed
            || phase_changed;
        if due {
            self.observe_emitted(s.now_ms, s.ui_soc, s.phase);
        }
        due
    }
}

/// Plug-in session memory surviving across `Active -> Hold/Idle -> Active`.
#[derive(Clone, Debug, Default)]
pub struct SessionMemory {
    pub thermal: ThermalState,
    pub tfg_guard: TfgGuardState,
    pub csv_tail: StockCsvTracker,
    pub shell_gate_active: bool,
    /// 热壳温触发后的最小护航锁存截止时间（ms），防止注入 36°C 后电芯仍低导致 1Hz 震荡。
    pub shell_hot_hold_until_ms: u64,
    pub dropped_to_5v: bool,
    pub drop_count: i64,
    pub last_drop_ms: u64,
    pub drop_soc_ref: i64,
    pub drop_temp_ref: i64,
    pub timer_reset_count: i64,
    /// Per-protocol bitmask (`FastProto::tr_latch_bit()`) disabling on-demand Timer Reset
    /// after a failed reset or relapse without cross-contaminating other protocols.
    pub tr_latched_mask: u8,
    /// Active post-`VOOC_DISABLE` recovery/hold verifier (Stage 4).
    pub svooc_tr_verify: Option<SvoocTrVerify>,
    pub proto_lost_hits: i64,
    pub failsafe_trip_count: u8,
    /// V3.3.0 4G（N12）：本次插电会话进入过 `FailsafeBreaker` 的锁存位（仅拔线重置）。
    pub failsafe_session_locked: bool,
    pub ovp_cap_ma: Option<BusMa>,
    pub ovp_backoff_mv: i64,
    pub conservative_cell: bool,
    /// `unavailable` 降级日志去重标记（每会话只提示一次）。
    pub charge_limit_unavail_logged: bool,
    /// 夜间慢充调度当前是否生效（由每拍 `local_hhmm` 推导，不残留脏状态）。
    pub night_active: bool,
    /// 前台应用联动决策（每拍由 `evaluate_app_charge` 推导）。
    pub app_charge: AppChargeDecision,
    /// 前台应用联动命中的包名（用于状态透出）。
    pub app_charge_fg_pkg: String,
}

impl SessionMemory {
    pub const fn is_tr_latched(&self, proto: FastProto) -> bool {
        (self.tr_latched_mask & proto.tr_latch_bit()) != 0
    }

    pub fn latch_tr(&mut self, proto: FastProto) {
        self.tr_latched_mask |= proto.tr_latch_bit();
    }
}

pub struct ControlEngine {
    pub(crate) cfg: Config,
    pub(crate) policy: DevicePolicy,
    pub(crate) caps: PlatformCaps,
    pub(crate) eff: EffThresholds,
    pub(crate) phase: ChargePhase,
    pub(crate) session: SessionMemory,
    pub(crate) batt: BatteryLog,
    boot_proto: (u8, u8, u8),
    cell_series_cfg_last: u8,
    proto_safety_logged: bool,
    tick: u64,
    pub(crate) cap_current: i64,
    cap_valid: bool,
    cap_logged: i64,
    fetch_fail: i64,
    pub(crate) last_chgtype: i64,
    ladder_health_ms: u64,
    init_temp: Option<i64>,
    pub(crate) write_fail: bool,
    pub(crate) preserve_chg_disable: bool,
    pub(crate) clean_unplug_exit: bool,
    /// 梦华独占：DTBO 5A PPS 能力（由 service 从 `.dtbo_caps` 注入；未知按 true，不误报 3A）。
    pub(crate) dtbo_pps_5a: bool,
    pub(crate) screen_on: bool,
    pub(crate) last_adapter_power: i64,
    pub(crate) last_pps_55w_unlock_active: bool,
    pub(crate) last_ks_voter: String,
    pub(crate) last_ks_val: i64,
    pub(crate) last_cvchg_loaded: bool,
    /// 亮屏/息屏软上限当前是否生效（用于 `bright_fcc_release` 与 UI-1 归因）。
    pub(crate) bright_fcc_active: bool,
    /// V3.3.0 4G（B12）：`T_FG` 序号与推进时间戳（单调 ms），用于 `TFG_FRESH` 判定。
    tfg_seq: u32,
    tfg_seq_ms: u64,
    tfg_fresh: bool,
    tfg_derating: bool,
    /// V3.3.0 4G（N14）：本拍原厂 `WIRED_ICL/WIRED_FCC` 选票是否可核实。
    last_oem_gate_verified: bool,
    /// V3.3.0 4G（N13/N14）：最近一次 PdBoost 让渡原因（`""` 表示无），供限流归因透出。
    pub(crate) last_pd_yield_reason: &'static str,
    /// V3.6.0 MHT-P1-09（BC07）：`wired_online=0` 期间 `usb/online` 连续不可读计数（区分 `None` 与 `Some(false)`）。
    usb_online_none_hits: u8,
}

impl ControlEngine {
    pub fn new(
        mut cfg: Config,
        policy: DevicePolicy,
        caps: PlatformCaps,
        cvchg_loaded: bool,
    ) -> (Self, Vec<String>) {
        let mut logs = Vec::new();
        if let Some(w) = cfg.above_device_fv_warning(&policy) {
            logs.push(w);
        }
        let proto_safety_logged = if !cfg.enforce_protocol_safety() {
            logs.push("ALL_PROTOCOLS_DISABLED fail-closed -> PPS_ENABLE=1".to_string());
            true
        } else {
            false
        };
        let eff = compute_eff_thresholds_full(
            &cfg,
            15,
            cvchg_loaded && cfg.ladder_hook_enable == 1,
            policy.pps_no_ladder_clamp.0,
        );
        let boot_proto = (cfg.ufcs_enable, cfg.vooc_enable, cfg.pps_enable);
        let cell_series_cfg_last = cfg.cell_series;
        let engine = Self {
            cfg,
            policy,
            caps,
            eff,
            phase: ChargePhase::Idle,
            session: SessionMemory::default(),
            batt: BatteryLog::default(),
            boot_proto,
            cell_series_cfg_last,
            proto_safety_logged,
            tick: 0,
            cap_current: 0,
            cap_valid: false,
            cap_logged: 0,
            fetch_fail: 0,
            last_chgtype: 0,
            ladder_health_ms: 0,
            init_temp: None,
            write_fail: false,
            preserve_chg_disable: false,
            clean_unplug_exit: false,
            dtbo_pps_5a: true,
            screen_on: true,
            last_adapter_power: 0,
            last_pps_55w_unlock_active: false,
            last_ks_voter: String::new(),
            last_ks_val: 0,
            last_cvchg_loaded: cvchg_loaded,
            bright_fcc_active: false,
            tfg_seq: 0,
            tfg_seq_ms: 0,
            tfg_fresh: false,
            tfg_derating: false,
            last_oem_gate_verified: false,
            last_pd_yield_reason: "",
            usb_online_none_hits: 0,
        };
        (engine, logs)
    }

    // ---- Queries & Snapshots ----

    pub fn active(&self) -> Option<&ActiveSession> {
        match &self.phase {
            ChargePhase::Active(a) => Some(a),
            _ => None,
        }
    }

    pub fn active_mut(&mut self) -> Option<&mut ActiveSession> {
        match &mut self.phase {
            ChargePhase::Active(a) => Some(a),
            _ => None,
        }
    }

    pub fn is_engaged(&self) -> bool {
        matches!(self.phase, ChargePhase::Active(_))
    }

    pub fn is_adsp_assist(&self) -> bool {
        matches!(self.phase, ChargePhase::AdspVoocAssist(_))
    }

    pub fn is_pd_boost(&self) -> bool {
        matches!(self.phase, ChargePhase::PdBoost(_))
    }

    pub fn is_failsafe_latched(&self) -> bool {
        matches!(self.phase, ChargePhase::Hold(HoldState::FailsafeLatch { .. }))
    }

    /// V3.3.0 4G（N11/N12/N14）：统一过压熔断/会话锁存/熔断相位判定，所有受控相位准入前必查。
    pub fn is_failsafe_blocked(&self) -> bool {
        self.is_failsafe_latched()
            || matches!(self.phase, ChargePhase::Hold(HoldState::FailsafeBreaker))
            || self.session.failsafe_trip_count >= FAILSAFE_MAX_TRIPS
            || self.session.failsafe_session_locked
    }

    /// V3.3.0 4G（N12）：物理拔线后的会话级过压状态复位（仅拔线/新会话调用）。
    pub fn reset_session_on_unplug(&mut self) {
        self.session.failsafe_session_locked = false;
        self.session.failsafe_trip_count = 0;
        self.session.ovp_cap_ma = None;
        self.session.ovp_backoff_mv = 0;
        self.session.conservative_cell = false;
        // 拔线即结束本次插电会话：熔断 Hold 相位一并退出（下次插电重新准入）。
        if matches!(self.phase, ChargePhase::Hold(HoldState::FailsafeBreaker)) {
            self.phase = ChargePhase::Idle;
        }
    }

    pub fn is_high_temp_hold(&self) -> bool {
        matches!(self.phase, ChargePhase::Hold(HoldState::HighTemp))
    }

    pub fn target_ma(&self) -> i64 {
        match &self.phase {
            ChargePhase::Active(a) => a.target.0,
            ChargePhase::AdspVoocAssist(adsp) => adsp.vooc_curr_ma.0,
            ChargePhase::PdBoost(pd) => pd.fcc_ma,
            _ => 0,
        }
    }

    pub fn phase_name(&self) -> &'static str {
        match &self.phase {
            ChargePhase::Hold(HoldState::FailsafeLatch { .. }) => "failsafe",
            ChargePhase::Hold(HoldState::FailsafeBreaker) => "failsafe_latched",
            ChargePhase::Hold(HoldState::HighTemp) => "high_temp",
            ChargePhase::Hold(HoldState::LowTemp) => "low_temp",
            ChargePhase::Hold(HoldState::PlcBypass { .. }) => "bypass",
            ChargePhase::Hold(HoldState::DoneFull) => "done_full",
            ChargePhase::Hold(HoldState::DropLatched) => "drop_latched",
            ChargePhase::Hold(HoldState::ChargeLimit { .. }) => "charge_limit",
            ChargePhase::Hold(HoldState::AppChargeBypass) => "app_bypass",
            ChargePhase::Active(a) if a.cv_stage.is_cv_only() => "cv_only",
            ChargePhase::Active(_) => "engaged",
            ChargePhase::AdspVoocAssist(_) => "adsp_assist",
            ChargePhase::PdBoost(_) => "pd_boost",
            ChargePhase::Idle if self.session.failsafe_trip_count >= FAILSAFE_MAX_TRIPS => {
                "failsafe_latched"
            }
            ChargePhase::Idle if self.session.failsafe_session_locked => "failsafe_latched",
            ChargePhase::Idle
                if self.session.drop_count > 0
                    && self.session.drop_count >= self.cfg.max_reengage =>
            {
                "drop_latched"
            }
            ChargePhase::Idle => "idle",
        }
    }

    pub fn state_snapshot(&self) -> StateSnapshot {
        let (engaged, cv_only, target_ma, ceiling_ma, thermal_pred) = match &self.phase {
            ChargePhase::Active(a) => (
                true,
                a.cv_stage.is_cv_only(),
                a.target.0,
                if a.ceiling.0 > 0 { a.ceiling.0 } else { self.session.thermal.ceil },
                if self.session.thermal.init { self.session.thermal.pred } else { self.batt.batt_temp },
            ),
            ChargePhase::AdspVoocAssist(adsp) => (
                false,
                false,
                adsp.vooc_curr_ma.0,
                if adsp.ceiling.0 > 0 {
                    adsp.ceiling.0
                } else {
                    adsp.vooc_curr_ma.0
                },
                if self.session.thermal.init { self.session.thermal.pred } else { self.batt.batt_temp },
            ),
            ChargePhase::PdBoost(pd) => (
                false,
                false,
                pd.fcc_ma,
                if pd.thermal_ceil_ma > 0 {
                    pd.thermal_ceil_ma
                } else {
                    pd.fcc_ma
                },
                if self.session.thermal.init { self.session.thermal.pred } else { self.batt.batt_temp },
            ),
            _ => (false, false, 0, 0, 0),
        };
        let mask = u8::from(self.cfg.ufcs_enable != self.boot_proto.0)
            | (u8::from(self.cfg.vooc_enable != self.boot_proto.1) << 1)
            | (u8::from(self.cfg.pps_enable != self.boot_proto.2) << 2);
        let lim = self.limit_attribution();
        let (pd_active, pd_state, pd_eff_icl, pd_eff_fcc) = self.pd_boost_status();
        StateSnapshot {
            phase: self.phase_name(),
            charge_limit_mode: match self.phase {
                ChargePhase::Hold(HoldState::ChargeLimit { mode_tag }) => mode_tag,
                _ => "",
            },
            night_active: self.session.night_active,
            app_charge_active: self.session.app_charge.active,
            app_charge_fg_pkg: self.session.app_charge_fg_pkg.clone(),
            app_charge_profile: self.session.app_charge.tag,
            engaged,
            cv_only,
            target_ma,
            ceiling_ma,
            thermal_pred,
            timer_count: self.session.timer_reset_count,
            drop_count: self.session.drop_count,
            proto_replug_mask: mask,
            limit_code: lim.code,
            limit_level: lim.level,
            limit_text: lim.text,
            limit_voter: lim.voter,
            limit_val_ma: lim.val_ma,
            pd_boost_active: pd_active,
            pd_boost_state: pd_state,
            pd_eff_icl_ma: pd_eff_icl,
            pd_eff_fcc_ma: pd_eff_fcc,
            tfg_fresh: self.tfg_fresh,
            tfg_derating: self.tfg_derating,
        }
    }

    /// V3.3.0 4B：固定档 PD 提速运行态快照（ACTIVE / STATE / EFF_ICL / EFF_FCC）。
    pub fn pd_boost_status(&self) -> (bool, &'static str, i64, i64) {
        let (icl, fcc) = match &self.phase {
            ChargePhase::PdBoost(pd) => (pd.icl_ma, pd.fcc_ma),
            _ => (0, 0),
        };
        let engage_max = self.temp_bounds(None, None).engage_max.0;
        let state = classify_pd_boost_state(&PdBoostClassifyInput {
            charge_enable: self.cfg.charge_enable,
            pd_enable: self.cfg.pd_wired_boost_enable,
            nodes_ok: self.caps.has_wired_icl && self.caps.has_wired_fcc,
            oem_unverified: self.batt.charge_type == PD_BOOST_CHGTYPE
                && !self.last_oem_gate_verified,
            online: self.batt.wired_online == 1,
            charge_type: self.batt.charge_type,
            vbus_mv: self.batt.wired_vbus_mv,
            failsafe: self.is_failsafe_latched()
                || matches!(self.phase, ChargePhase::Hold(HoldState::FailsafeBreaker))
                || self.session.failsafe_trip_count >= FAILSAFE_MAX_TRIPS
                || self.session.failsafe_session_locked,
            high_temp: self.is_high_temp_hold()
                || (self.batt.batt_temp > 0 && self.batt.batt_temp >= engage_max),
            bypass: matches!(
                self.phase,
                ChargePhase::Hold(HoldState::PlcBypass { .. })
                    | ChargePhase::Hold(HoldState::ChargeLimit { .. })
                    | ChargePhase::Hold(HoldState::AppChargeBypass)
            ),
            in_boost: self.is_pd_boost(),
            write_fail: self.write_fail,
        });
        if self.is_pd_boost() && !self.write_fail && state == "active" {
            (true, state, icl, fcc)
        } else {
            (false, state, 0, 0)
        }
    }

    /// 梦华 UI-1：实时限流归因（供 C2 `status` 直接输出 `LIMIT_CODE/LEVEL/TEXT/VOTER/VAL_MA`）。
    pub fn limit_attribution(&self) -> LimitAttribution {
        let mk = |code: &'static str,
                  level: &'static str,
                  text: &str,
                  voter: &str,
                  val_ma: i64| LimitAttribution {
            code,
            level,
            text: text.to_string(),
            voter: voter.to_string(),
            val_ma,
        };
        let online = self.batt.wired_online == 1;
        let proto = self.batt.charge_type;
        let engaged = self.is_engaged();
        let cv_only = matches!(&self.phase, ChargePhase::Active(a) if a.cv_stage.is_cv_only());
        let ceiling = match &self.phase {
            ChargePhase::Active(a) => a.ceiling.0,
            _ => 0,
        };
        let target = self.target_ma();
        let cap = self.effective_cap_ma();

        let mmi_held = matches!(
            self.phase,
            ChargePhase::Hold(HoldState::ChargeLimit { .. })
                | ChargePhase::Hold(HoldState::AppChargeBypass)
        );
        if !online && !mmi_held {
            return mk("unplugged", "info", "未接入电源", "", 0);
        }
        match &self.phase {
            ChargePhase::Hold(HoldState::FailsafeLatch { .. }) => {
                return mk(
                    "failsafe",
                    "danger",
                    "过压锁存保护（FAILSAFE），需拔线或电压回落解锁",
                    "",
                    0,
                );
            }
            // V3.3.0 4G（B11）：熔断已交还原厂，不再与锁存混用“强制停充”。
            ChargePhase::Hold(HoldState::FailsafeBreaker) => {
                return mk(
                    "failsafe_breaker",
                    "danger",
                    "过压保护熔断，已交还原厂控制（拔线重置）",
                    "",
                    0,
                );
            }
            ChargePhase::Hold(HoldState::HighTemp) => {
                return mk(
                    "high_temp",
                    "warn",
                    "电池高温（≥退回阈值），已交还原厂温控保护",
                    "",
                    0,
                );
            }
            ChargePhase::Hold(HoldState::LowTemp) => {
                return mk(
                    "low_temp",
                    "warn",
                    "电池低温，已交还原厂低温充电保护",
                    "",
                    0,
                );
            }
            ChargePhase::Hold(HoldState::PlcBypass { .. }) => {
                return mk(
                    "plc_bypass",
                    "info",
                    "系统旁路供电（PLC）生效中，直供主板不给电池充电",
                    "",
                    0,
                );
            }
            ChargePhase::Hold(HoldState::ChargeLimit { mode_tag }) => {
                let (soc, source) = resolve_effective_charge_limit(&self.cfg, self.session.night_active)
                    .unwrap_or((self.cfg.charge_limit_soc, "charge_limit"));
                let text = if source == "night_hold" {
                    if *mode_tag == "plc_passthrough" {
                        format!(
                            "夜间暂缓停充（已达 {}%，{} 自动放开充满 · 非故障），已让渡系统 PLC 旁路",
                            soc, self.cfg.night_end_hm
                        )
                    } else {
                        format!(
                            "夜间暂缓停充（已达 {}%，{} 自动放开充满 · 非故障）",
                            soc, self.cfg.night_end_hm
                        )
                    }
                } else if *mode_tag == "plc_passthrough" {
                    format!(
                        "已达您设定的 {}% 停充保护线（非故障），已让渡系统 PLC 旁路供电",
                        soc
                    )
                } else {
                    format!("已达您设定的 {}% 停充保护线（非故障）", soc)
                };
                return mk("charge_limit", "info", &text, "", 0);
            }
            ChargePhase::Hold(HoldState::AppChargeBypass) => {
                return mk(
                    "app_bypass",
                    "info",
                    &format!(
                        "前台应用联动旁路停充中（{}）",
                        self.session.app_charge_fg_pkg
                    ),
                    "",
                    0,
                );
            }
            ChargePhase::Hold(HoldState::DropLatched) => {
                return mk(
                    "drop_latched",
                    "warn",
                    "多次掉 5V 已触发重接管保护，待降温或 5 分钟后自动恢复",
                    "",
                    0,
                );
            }
            ChargePhase::Hold(HoldState::DoneFull) => {
                return mk("done_full", "ok", "已充满，进入涓流待拔线状态", "", 0);
            }
            _ => {}
        }
        if let ChargePhase::PdBoost(pd) = &self.phase {
            let cfg_fcc = self.cfg.pd_wired_fcc_ma;
            if pd.fcc_ma < cfg_fcc {
                return mk(
                    "pd_boost_cap",
                    "info",
                    &format!("固定档 PD 提速受策略/温控封顶（WIRED_FCC {}mA）", pd.fcc_ma),
                    "WIRED_FCC",
                    pd.fcc_ma,
                );
            }
            return mk(
                "pd_boost_active",
                "ok",
                &format!(
                    "固定档 PD 9V 提速生效中（ICL {}mA · FCC {}mA）",
                    pd.icl_ma, pd.fcc_ma
                ),
                "WIRED_FCC",
                pd.fcc_ma,
            );
        }
        if self.cfg.charge_enable == 1
            && self.cfg.pd_wired_boost_enable == 1
            && self.caps.has_wired_icl
            && self.caps.has_wired_fcc
            && self.batt.wired_online == 1
            && self.batt.charge_type == PD_BOOST_CHGTYPE
            && self.batt.wired_vbus_mv < PD_BOOST_ENTER_VBUS_MV
        {
            return mk(
                "pd_boost_low_vbus",
                "warn",
                "固定档 PD 仍停在 5V（等待 9V 升压），未写入 WIRED_ICL / WIRED_FCC",
                "",
                0,
            );
        }
        // V3.3.0 4G（N13/N14）：固定档 PD 让渡原因（用户策略低于下限 / 原厂上限过低 / 选票不可核实）。
        if self.cfg.charge_enable == 1
            && self.cfg.pd_wired_boost_enable == 1
            && self.caps.has_wired_icl
            && self.caps.has_wired_fcc
            && self.batt.wired_online == 1
            && self.batt.charge_type == PD_BOOST_CHGTYPE
            && !self.is_pd_boost()
        {
            match self.last_pd_yield_reason {
                "user_target_below_pd_min" => {
                    return mk(
                        "pd_boost_user_target_low",
                        "info",
                        "用户策略目标低于固定档 PD 提速下限（1000mA），已让渡原厂控制",
                        "",
                        0,
                    );
                }
                "oem_cap_low" => {
                    return mk(
                        "pd_boost_oem_cap_low",
                        "warn",
                        "原厂线材/认证选票上限低于 PD 提速下限，已让渡原厂控制",
                        "",
                        0,
                    );
                }
                "oem_unverified" => {
                    return mk(
                        "pd_boost_oem_unverified",
                        "warn",
                        "固定档 PD 原厂安全选票不可核实，已保持原厂控制（Fail-Closed）",
                        "",
                        0,
                    );
                }
                _ => {}
            }
        }
        if proto == 14 {
            if self.is_adsp_assist() {
                return mk(
                    "adsp_assist",
                    "ok",
                    "SuperVOOC 辅助控温生效中（温区扩展与壳温门控）",
                    "",
                    0,
                );
            }
            if !engaged {
                return mk(
                    "stock_auto",
                    "info",
                    "SuperVOOC 原厂控充中（当前未接管）",
                    "",
                    0,
                );
            }
        }
        let ks_temp = {
            let v = self.last_ks_voter.as_str();
            v.contains("TEMP")
                || v.contains("THERM")
                || v.contains("COOL_DOWN")
                || v.contains("SHELL")
        };
        if ks_temp {
            return mk(
                "stock_thermal",
                "warn",
                &format!(
                    "受限于原厂温控（{} · {}mA）",
                    self.last_ks_voter, self.last_ks_val
                ),
                &self.last_ks_voter,
                self.last_ks_val,
            );
        }
        if engaged && ceiling > 0 && cap > 0 && ceiling < cap && target <= ceiling + 100 {
            return mk(
                "mod_thermal",
                "warn",
                &format!("受限于模块闭环温控（当前温限 {}mA）", ceiling),
                "",
                0,
            );
        }
        if cv_only || self.batt.ui_soc >= self.cfg.soc_cv_only {
            return mk(
                "cv_stage",
                "info",
                "进入恒压末段（CV），电流随电芯饱和自然收窄",
                "",
                0,
            );
        }
        if self.session.app_charge.active {
            return mk(
                "app_charge",
                "info",
                &format!(
                    "前台应用联动（{} · {}）生效中",
                    self.session.app_charge.tag, self.session.app_charge_fg_pkg
                ),
                "",
                0,
            );
        }
        if self.session.night_active {
            return mk(
                "night_mode",
                "info",
                "夜间慢充调度生效中（温控目标与电流上限已下调）",
                "",
                0,
            );
        }
        let adapter_below_5a = self.last_adapter_power > 0 && self.last_adapter_power <= 33000;
        if proto == 8
            && !self.dtbo_pps_5a
            && !self.last_pps_55w_unlock_active
            && self.cfg.pps_5a_enable == 1
            && self.cap_current <= 3000
            && !adapter_below_5a
            && !(self.session.night_active
                && self.cfg.night_cap_max > 0
                && self.cfg.night_cap_max <= 3000)
            && !(self.session.app_charge.active
                && self.session.app_charge.curr_cap.is_some_and(|c| c <= 3000))
        {
            return mk(
                "dtbo_3a",
                "warn",
                "受限于原厂 3A 档位，可开启免 DTBO 55W 补丁或刷入修改版 DTBO 解锁 5A PPS",
                "",
                0,
            );
        }
        if proto == 8 && self.cfg.pps_5a_enable == 0 {
            return mk(
                "cfg_pps_3a",
                "info",
                "已关闭 5A PPS 开关，当前封顶 3A（约 33W）",
                "",
                0,
            );
        }
        if self.last_adapter_power > 0 && self.last_adapter_power <= 33000 {
            let w = (self.last_adapter_power + 500) / 1000;
            return mk(
                "adapter_cap",
                "info",
                &format!("受限于充电头/线材协商能力（约 {}W）", w),
                "",
                0,
            );
        }
        if !self.last_cvchg_loaded {
            return mk(
                "ko_fallback",
                "warn",
                "KO 钩子不可用，当前处于纯用户态安全降级包络",
                "",
                0,
            );
        }
        if self.cfg.bright_screen_cap_enable == 1 && self.bright_fcc_active {
            let v = if self.screen_on {
                self.cfg.bright_screen_cap_max
            } else {
                self.cfg.screen_off_cap_max
            };
            let text = if self.screen_on {
                format!("亮屏快充接管中（FCC 上限 {}mA）", v)
            } else {
                format!("息屏快充上限生效中（FCC 上限 {}mA）", v)
            };
            return mk("bright_fcc", "ok", &text, "", v);
        }
        if engaged {
            return mk("normal_fast", "ok", "模块全速控充中，无明显外部限流", "", 0);
        }
        mk(
            "stock_auto",
            "info",
            "原厂协议自主控充中（模块未干预）",
            "",
            0,
        )
    }

    pub fn thermal_snapshot(&self) -> ThermalSnapshot {
        ThermalSnapshot {
            temp01: self.batt.batt_temp,
            pred: if self.session.thermal.init { self.session.thermal.pred } else { self.batt.batt_temp },
            ith_cur: self.session.thermal.ith_cur,
            ceil: self.session.thermal.ceil,
        }
    }

    pub fn needs_health_check(&self, now_ms: u64) -> bool {
        now_ms.saturating_sub(self.ladder_health_ms) >= 60_000
    }

    pub fn mark_write_fail(&mut self) {
        self.write_fail = true;
        // V3.6.0 MHT-P1-05（BC03）：所有非 FailsafeLatch 相位遇到已确认写失败立即退相，
        // 保证下一拍即使遭遇 FETCH_FAIL 缺样早退，也绝不再次生成 Active/Adsp/PdBoost 强控意图。
        if !self.is_failsafe_latched() {
            self.enter_phase(ChargePhase::Idle, false);
            self.write_fail = true; // enter_phase 会清 write_fail，必须重设
        }
    }

    pub fn latch_svooc_tr_unavailable(&mut self) {
        self.session.latch_tr(FastProto::Svooc);
        self.session.svooc_tr_verify = None;
    }

    pub fn on_clear_chg_disable_failed(&mut self) {
        self.enter_phase(
            ChargePhase::Hold(HoldState::FailsafeLatch {
                calm_since_ms: 0,
                rest_since_ms: 0,
            }),
            false,
        );
        self.write_fail = true;
    }

    pub fn v_high_ok(&self) -> bool {
        let th = FastProto::from_chgtype(self.batt.charge_type)
            .map_or(5000, FastProto::high_v_mv);
        self.batt.wired_vbus_mv > th
    }

    pub fn ibat_ibus(&self) -> BusMa {
        self.policy
            .cell_series
            .cell_to_bus(CellMa(self.batt.ibat_ma), self.v_high_ok())
    }

    pub fn effective_cap_ma(&self) -> i64 {
        match self.session.ovp_cap_ma {
            Some(ovp) if self.cap_current > 0 => self.cap_current.min(ovp.0),
            Some(ovp) => ovp.0,
            None => self.cap_current,
        }
    }

    /// 当前有效温控目标：夜间生效时单向取 `min(thermal_target, night_thermal_target)`，绝不抬高。
    pub(crate) fn effective_thermal_target(&self) -> i64 {
        let mut t = self.cfg.thermal_target;
        if self.session.night_active {
            t = t.min(self.cfg.night_thermal_target);
        }
        if let Some(c) = self.session.app_charge.thermal_cap {
            t = t.min(c);
        }
        t
    }

    /// 梦华独占：亮屏/息屏软上限（独立软约束，优先级低于 KernelSafety/TfgProtect/Thermal）。
    pub fn bright_cap_for_screen(&self, screen_on: bool) -> Option<BusMa> {
        if self.cfg.bright_screen_cap_enable != 1 {
            return None;
        }
        let target = if screen_on {
            self.cfg.bright_screen_cap_max
        } else {
            self.cfg.screen_off_cap_max
        };
        if target >= 13700 {
            None
        } else {
            Some(BusMa(target.clamp(500, 13700)))
        }
    }

    /// 梦华独占：释放亮屏快充软上限（等价 Shell `bright_fcc_release`）。
    /// Rust 侧不写 `WIRED_FCC` force 节点，仅清除内部软上限状态，避免遗留限流。
    pub fn bright_fcc_release(&mut self) -> bool {
        let was = self.bright_fcc_active;
        self.bright_fcc_active = false;
        was
    }

    pub fn temp_bounds(
        &self,
        warm_stat: Option<&WarmStat>,
        svooc_stat: Option<&SvoocStat>,
    ) -> TempBounds {
        let proto = FastProto::from_chgtype(self.batt.charge_type).map(FastProto::chgtype);
        effective_temp_bounds_with_svooc(&self.cfg, &self.policy, warm_stat, svooc_stat, proto)
    }

    /// Authoritative protocol eligibility gate: UFCS/PPS require votable support;
    /// SVOOC(14) additionally requires `VOOC_ENABLE=1`, `SVOOC_CV_ENABLE=1` (enabled by default;
    /// `0` acts as a manual conf-only bypass escape hatch), AP VOOCPHY hardware (DT 2/3, or runtime
    /// `ap_seen > 0` when DT is absent — never when DT=1 ADSP), loaded `cvchg.ko`, and verified
    /// kernel `svooc_stat` hooks.
    pub fn proto_eligible(
        &self,
        proto: FastProto,
        cvchg_loaded: bool,
        svooc_stat: Option<&SvoocStat>,
    ) -> bool {
        match proto {
            FastProto::Ufcs => self.caps.has_ufcs_curr,
            FastProto::Pps => self.caps.has_pps_curr,
            FastProto::Svooc => {
                let ap_ok = self.caps.has_ap_voocphy
                    || (!self.caps.ap_voocphy_known_adsp
                        && svooc_stat.is_some_and(|s| s.hooks_ready() && s.ap_seen > 0));
                self.cfg.vooc_enable == 1
                    && self.cfg.svooc_cv_enable == 1
                    && ap_ok
                    && cvchg_loaded
                    && svooc_stat.is_some_and(SvoocStat::hooks_ready)
            }
        }
    }

    /// Unified OEM safety ceiling combining `*_CURR/status` safety voters and SVOOC slave-CP fault latch.
    fn effective_kernel_safety(proto: FastProto, obs: &TickObs) -> Option<BusMa> {
        let vot_ks = obs
            .kernel_safety
            .vote
            .as_ref()
            .map(|v| BusMa(v.limit.0.max(0)));
        let cp_ks = if proto == FastProto::Svooc {
            obs.svooc_stat.as_ref().and_then(SvoocStat::cp_fault_cap_ma)
        } else {
            None
        };
        match (vot_ks, cp_ks) {
            (Some(v), Some(c)) => Some(BusMa(v.0.min(c.0))),
            (Some(v), None) => Some(v),
            (None, Some(c)) => Some(c),
            (None, None) => None,
        }
    }

    pub fn refresh_eff(&mut self, cvchg_loaded: bool) {
        let ct = FastProto::from_chgtype(self.batt.charge_type).map_or(15, FastProto::chgtype);
        let ladder_avail = cvchg_loaded
            && self.cfg.ladder_hook_enable == 1
            && !self.active().is_some_and(|a| a.ladder_dead);
        let base = compute_eff_thresholds_full(
            &self.cfg,
            ct,
            ladder_avail,
            self.policy.pps_no_ladder_clamp.0,
        );
        self.eff = base.with_backoff(self.session.ovp_backoff_mv);
    }

    fn hook_gates(
        &self,
        tb: TempBounds,
        cvchg_loaded: bool,
        svooc_stat: Option<&SvoocStat>,
        svooc_hard_stopped: bool,
    ) -> HookGates {
        let cur_proto = FastProto::from_chgtype(self.batt.charge_type);
        let is_svooc = cur_proto == Some(FastProto::Svooc);
        let is_ufcs_or_pps = matches!(cur_proto, Some(FastProto::Ufcs | FastProto::Pps));
        let is_preneg = self.batt.wired_online == 1 && self.batt.charge_type == 0;
        // Hot cold-plug (>= 41.0°C, < 100% SOC): stock 44°C WARM blocks fast-charge handshake while
        // the charger briefly stays on BC1.2 DCP(4) 5V; pre-arm WARM hooks so handshake can proceed,
        // while keeping normal-temp 5V DCP / 18W PD(6) / post-100% 5V trickle strictly untouched.
        let is_hv_fast = cur_proto.is_some() && self.v_high_ok();
        let hot_shell_preneg = (!self.session.shell_gate_active
            && self.batt.shell_temp >= SHELL_HOT_TRIGGER_01C)
            || self.session.shell_hot_hold_until_ms > 0;
        let is_hot_dcp_preneg = self.batt.wired_online == 1
            && matches!(self.batt.charge_type, 2 | 4)
            && (self.batt.batt_temp >= 410 || hot_shell_preneg)
            && self.batt.wired_vbus_mv < 6000
            && self.batt.ui_soc < 100;
        let post_full_5v_trickle = self.batt.ui_soc >= 100 && !is_hv_fast;
        let adsp_svooc_ready = self.cfg.vooc_enable == 1
            && self.cfg.svooc_cv_enable == 1
            && self.caps.supports_adsp_vooc_assist();
        let online_not_held = self.batt.wired_online == 1
            && !matches!(self.phase, ChargePhase::Hold(_))
            && !post_full_5v_trickle;
        let temp_ok_warm = self.batt.batt_temp >= LOW_TEMP_HOLD_01C
            && self.batt.batt_temp < tb.engage_max.0
            && self.batt.batt_temp < tb.full_hook_max.0;

        let warm =
            online_not_held && (is_ufcs_or_pps || is_preneg || is_hot_dcp_preneg) && temp_ok_warm;
        let svooc_warm = online_not_held
            && !svooc_hard_stopped
            && (is_svooc || is_preneg || is_hot_dcp_preneg)
            && (self.proto_eligible(FastProto::Svooc, cvchg_loaded, svooc_stat)
                || (adsp_svooc_ready && cvchg_loaded))
            && temp_ok_warm;
        let adsp_shell = adsp_svooc_ready
            && (is_svooc || is_hot_dcp_preneg)
            && online_not_held
            && self.batt.batt_temp >= LOW_TEMP_HOLD_01C
            && self.batt.batt_temp < tb.engage_max.0;
        let shell_eligible = self.cfg.shell_temp_inject == 1
            && self.caps.has_shell_back_tz
            && (warm || svooc_warm || adsp_shell);
        HookGates {
            warm,
            svooc_warm,
            shell_eligible,
            is_svooc,
        }
    }

    fn update_shell_gate(&mut self, obs: &TickObs) {
        let tb = self.temp_bounds(obs.warm_stat.as_ref(), obs.svooc_stat.as_ref());
        let svooc_hard_stopped = self.active().is_some_and(|a| {
            a.proto == FastProto::Svooc && a.target.0 < a.proto.min_active_bus_ma()
        });
        let gates = self.hook_gates(
            tb,
            obs.cvchg_loaded,
            obs.svooc_stat.as_ref(),
            svooc_hard_stopped,
        );
        if !gates.shell_eligible {
            self.session.shell_gate_active = false;
            self.session.shell_hot_hold_until_ms = 0;
            return;
        }
        let (on_t, off_t) = if gates.is_svooc {
            (SHELL_GATE_SVOOC_ON_01C, SHELL_GATE_SVOOC_OFF_01C)
        } else {
            (SHELL_GATE_ON_01C, SHELL_GATE_OFF_01C)
        };
        if self.batt.batt_temp >= on_t {
            self.session.shell_gate_active = true;
        } else if !self.session.shell_gate_active && self.batt.shell_temp >= SHELL_HOT_TRIGGER_01C {
            self.session.shell_gate_active = true;
            self.session.shell_hot_hold_until_ms = obs.now_ms.saturating_add(SHELL_HOT_HOLD_MS);
        } else if self.batt.batt_temp <= off_t && obs.now_ms >= self.session.shell_hot_hold_until_ms
        {
            self.session.shell_gate_active = false;
            self.session.shell_hot_hold_until_ms = 0;
        }
    }

    /// Derive the complete declarative desired hardware state directly from `self.phase` (pure `&self`).
    pub fn desired_hw(
        &self,
        warm_stat: Option<&WarmStat>,
        svooc_stat: Option<&SvoocStat>,
        pps_unlock_stat: Option<&PpsUnlockStat>,
        cvchg_loaded: bool,
        force_write: bool,
    ) -> DesiredHw {
        let fs = self.is_failsafe_latched();
        if self.cfg.charge_enable != 1 {
            return DesiredHw {
                control: ControlOut::Released {
                    clear_proto_disables: true,
                },
                chg_disable: fs,
                apply_proto_switches: false,
                ht_hold: false,
                mmi_suspend: false,
                fv_target: self.cfg.fv_target,
                gauge_rate: self.cfg.gauge_rate,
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
                    pps_unlock_canary: pps_unlock_stat.is_some_and(|st| st.canary),
                    pps_ibat_target_ma: 0,
                    shell_inject_val: None,
                },
            };
        }
        let tb = self.temp_bounds(warm_stat, svooc_stat);
        let ht = self.is_high_temp_hold();
        let eff_cap = self.effective_cap_ma();

        let (control, svooc_hard_stopped) = match &self.phase {
            ChargePhase::Active(a) => {
                let q_cap = if a.last_win_voter == Some(VoteSource::KernelSafety) {
                    if eff_cap > 0 {
                        eff_cap.min(a.target.0.max(0))
                    } else {
                        a.target.0.max(0)
                    }
                } else {
                    eff_cap
                };
                let bus_ma =
                    a.proto
                        .quantize_current(a.target.0, a.cv_stage.is_cv_only(), q_cap);
                // Fail-closed semantic guard for SVOOC: `svooc_ibus_ma=0` means passthrough release
                // and `1..299` returns `-EINVAL`. When safety arbitration drives SVOOC below its
                // representable minimum (e.g. OEM hard-stop `v == 0` or `v < 300`), release to stock
                // so OEM `VOOC_CURR` / `VOOC_DISABLE` protection executes unimpeded.
                if a.target.0 < a.proto.min_active_bus_ma() || bus_ma < a.proto.min_active_bus_ma()
                {
                    (
                        ControlOut::Released {
                            clear_proto_disables: ht,
                        },
                        true,
                    )
                } else {
                    (
                        ControlOut::Active {
                            proto: a.proto,
                            bus_ma,
                            force_write,
                        },
                        false,
                    )
                }
            }
            ChargePhase::AdspVoocAssist(adsp) => (
                ControlOut::AdspAssist {
                    vooc_curr_ma: adsp.vooc_curr_ma.0,
                },
                false,
            ),
            ChargePhase::PdBoost(pd) => (
                ControlOut::PdBoost {
                    icl_ma: pd.icl_ma,
                    fcc_ma: pd.fcc_ma,
                },
                false,
            ),
            _ => (
                ControlOut::Released {
                    clear_proto_disables: ht,
                },
                false,
            ),
        };

        let active_proto = self.active().map(|a| a.proto);
        let temp_ok_for_hooks =
            self.batt.batt_temp >= LOW_TEMP_HOLD_01C && self.batt.batt_temp < tb.full_hook_max.0;
        let allow_ufcs_pps = matches!(active_proto, Some(FastProto::Ufcs | FastProto::Pps))
            && temp_ok_for_hooks
            && self.caps.supports_proto(self.batt.charge_type);
        let allow_svooc = active_proto == Some(FastProto::Svooc)
            && !svooc_hard_stopped
            && temp_ok_for_hooks
            && self.proto_eligible(FastProto::Svooc, cvchg_loaded, svooc_stat);

        let gates = self.hook_gates(tb, cvchg_loaded, svooc_stat, svooc_hard_stopped);
        let ladder_dead = self.active().is_some_and(|a| a.ladder_dead);
        let want_ladder = allow_ufcs_pps
            && cvchg_loaded
            && self.cfg.ladder_hook_enable == 1
            && !ladder_dead
            && need_ladder_hook(self.eff.setpoint_mv(), &self.policy, self.batt.charge_type);

        let shell_inject_val = (gates.shell_eligible && self.session.shell_gate_active).then_some(
            self.cfg
                .shell_temp_inject_val
                .max(self.batt.batt_temp - SHELL_MAX_SAFE_DELTA_01C)
                .clamp(350, 450),
        );

        let temp_for_init = if self.batt.vbat_mv == 0 {
            self.init_temp
        } else {
            Some(self.batt.batt_temp)
        };
        let exiting = self.clean_unplug_exit || self.write_fail || self.fetch_fail >= 3;
        let svooc_init_temp_ok = !exiting
            && match temp_for_init {
                None => true,
                Some(t) => {
                    t >= LOW_TEMP_HOLD_01C && t < tb.engage_max.0 && t < tb.full_hook_max.0
                }
            };
        let svooc_init_cap_ma = if cvchg_loaded
            && !matches!(self.phase, ChargePhase::Hold(_))
            && !svooc_hard_stopped
            && svooc_init_temp_ok
            // V3.3.0 4B：pd_boost 期间严禁开启任何快充 .ko 钩子/参数（含 svooc_init_cap_ma）。
            && !self.is_pd_boost()
        {
            crate::power::desired_svooc_init_cap_ma(
                self.cfg.svooc_cv_enable,
                self.cfg.vooc_enable,
                self.caps.has_ap_voocphy,
                self.cfg.svooc_cap_max,
                self.policy.svooc_cap_max().0,
            )
        } else {
            0
        };

        let pps_unlock_canary = pps_unlock_stat.is_some_and(|st| st.canary);
        let pps_unlock_55w = cvchg_loaded
            && !pps_unlock_canary
            && self.batt.charge_type == FastProto::Pps.chgtype()
            && self.caps.has_pps_curr
            && !self.dtbo_pps_5a
            && self.policy.pps_55w_unlockable
            && self.cfg.pps_enable == 1
            && self.cfg.pps_5a_enable == 1
            && self.cfg.pps_55w_ko_enable == 1
            && (allow_ufcs_pps || (gates.warm && !exiting));
        let pps_ibat_target_ma = if pps_unlock_55w {
            self.policy.pps_ibat_over_target_ma()
        } else {
            0
        };

        let mmi_suspend = matches!(
            self.phase,
            ChargePhase::Hold(HoldState::ChargeLimit { mode_tag }) if mode_tag == "suspend_mmi"
        ) || matches!(self.phase, ChargePhase::Hold(HoldState::AppChargeBypass));
        DesiredHw {
            control,
            chg_disable: fs,
            apply_proto_switches: !ht,
            ht_hold: ht,
            mmi_suspend,
            fv_target: self.cfg.fv_target,
            gauge_rate: self.cfg.gauge_rate,
            hooks: DesiredHooks {
                full: allow_ufcs_pps && self.cfg.full_hook_enable == 1,
                ladder: want_ladder,
                ladder_mv: self.eff.ladder_mv,
                warm: gates.warm,
                pdo: allow_ufcs_pps && self.batt.charge_type == 15,
                svooc_full: allow_svooc && self.cfg.full_hook_enable == 1,
                svooc_warm: gates.svooc_warm,
                svooc_init_cap_ma,
                pps_unlock_55w,
                pps_unlock_canary,
                pps_ibat_target_ma,
                shell_inject_val,
            },
        }
    }

    // ---- Internal Helpers ----

    fn log(ev: &mut Vec<TickEvent>, msg: String) {
        ev.push(TickEvent::Log(msg));
    }

    fn csv(&self, ev: &mut Vec<TickEvent>, note: &str) {
        ev.push(TickEvent::Csv(CsvRowData {
            soc: self.batt.ui_soc,
            vbat_mv: self.batt.vbat_mv,
            ibat_ma: self.batt.ibat_ma,
            temp01: self.batt.batt_temp,
            vbus_mv: self.batt.wired_vbus_mv,
            chgtype: self.batt.charge_type,
            target_ma: self.target_ma(),
            note: note.to_string(),
        }));
    }

    fn maybe_emit_stock_tail_csv(&mut self, obs: &TickObs, ev: &mut Vec<TickEvent>) {
        if self.fetch_fail > 0 || obs.batt.is_none() {
            return;
        }
        let phase = self.phase_name();
        let ui_soc = self.batt.ui_soc;
        let is_controlling = matches!(
            self.phase,
            ChargePhase::Active(_) | ChargePhase::AdspVoocAssist(_) | ChargePhase::PdBoost(_)
        );
        if is_controlling {
            self.session.csv_tail.quiet_since_ms = None;
            self.session.csv_tail.quiesced = false;
        }
        if ev.iter().any(|e| matches!(e, TickEvent::Csv(_))) {
            self.session
                .csv_tail
                .observe_emitted(obs.now_ms, ui_soc, phase);
            return;
        }
        if is_controlling {
            return;
        }
        let online = self.batt.wired_online == 1 || obs.usb_online == Some(true);
        if !online {
            return;
        }
        if self.session.csv_tail.step_tail(StockCsvSample {
            now_ms: obs.now_ms,
            ui_soc,
            ibat_ma: self.batt.ibat_ma,
            discharging: self.batt.discharging,
            phase,
        }) {
            self.csv(ev, "stock_tail");
        }
    }

    fn finish_tick(
        &mut self,
        obs: &TickObs,
        mut events: Vec<TickEvent>,
        sleep_ms: u64,
        force_write: bool,
    ) -> TickOutput {
        self.maybe_emit_stock_tail_csv(obs, &mut events);
        self.update_shell_gate(obs);
        let hw = self.desired_hw(
            obs.warm_stat.as_ref(),
            obs.svooc_stat.as_ref(),
            obs.pps_unlock_stat.as_ref(),
            obs.cvchg_loaded,
            force_write,
        );
        let has_timer_reset = events
            .iter()
            .any(|e| matches!(e, TickEvent::TimerReset(_)));
        if !has_timer_reset {
            if let (ChargePhase::Active(a), ControlOut::Active { bus_ma, .. }) =
                (&mut self.phase, &hw.control)
            {
                if force_write || a.last_written.0 < 0 || *bus_ma != a.last_written.0 {
                    a.last_written = BusMa(*bus_ma);
                }
            }
        }
        TickOutput {
            hw,
            events,
            sleep_ms,
            exit_code: None,
        }
    }

    fn enter_phase(&mut self, next: ChargePhase, keep_thermal: bool) {
        self.phase = next;
        self.write_fail = false;
        self.last_chgtype = 0;
        self.bright_fcc_active = false;
        self.session.svooc_tr_verify = None;
        self.session.thermal.hist.clear();
        self.session.thermal.hist_last_ms = 0;
        self.session.thermal.pred = 0;
        if keep_thermal {
            self.session.dropped_to_5v = true;
        } else {
            self.session.thermal.clear_all();
            self.session.tfg_guard.reset();
            self.session.dropped_to_5v = false;
        }
    }

    fn note_win_voter(&mut self, ev: &mut Vec<TickEvent>, voter: VoteSource, tgt: BusMa, wrote: bool) {
        let changed = self.active_mut().is_some_and(|a| {
            let c = a.last_win_voter != Some(voter);
            a.last_win_voter = Some(voter);
            c
        });
        if changed && wrote {
            let ceil = self.active().map_or(0, |a| a.ceiling.0);
            Self::log(
                ev,
                format!("ARBITER win={} target={}mA cap={} ceiling={}", voter.as_str(), tgt.0, self.cap_current, ceil),
            );
        }
    }

    fn run_thermal(&mut self, now_ms: u64) -> BusMa {
        let v_high = self.v_high_ok();
        let ibus = self.ibat_ibus();
        let (cv_only, bypass) = self.active().map_or((false, false), |a| {
            let shunt_active = self.batt.led_on
                || self.batt.discharging
                || (v_high && self.batt.vbat_mv < self.eff.warn - 80 && ibus.0 < a.target.0 / 2);
            (
                a.cv_stage.is_cv_only(),
                shunt_active && a.last_win_voter == Some(VoteSource::Thermal),
            )
        });
        self.session.thermal.step(ThermalInput {
            temp: Temp01C(self.batt.batt_temp),
            cap: BusMa(self.effective_cap_ma()),
            floor: BusMa(self.cfg.derate_floor_ma),
            target: Temp01C(self.effective_thermal_target()),
            now_ms,
            cv_only,
            discharging: self.batt.discharging,
            v_high_ok: v_high,
            ibat_ibus: ibus,
            bypass_anti_windup: bypass,
        })
    }

    fn step_tfg_guard(
        &mut self,
        obs: &TickObs,
        ev: &mut Vec<TickEvent>,
        cap_ma: i64,
        floor_ma: i64,
    ) -> Option<BusMa> {
        let was_tfg = self.session.tfg_guard.active;
        let tfg_protect = self.session.tfg_guard.step(
            obs.tfg_stat,
            BusMa(cap_ma),
            BusMa(floor_ma),
            obs.now_ms,
        );
        // V3.6.0 BC05：仅当 T_FG 软保护天花板实际低于当前协议上限（真实产生降额）时才置 TFG_DERATING=1。
        self.tfg_derating = tfg_protect.is_some_and(|c| cap_ma > 0 && c.0 < cap_ma);
        if !was_tfg && self.session.tfg_guard.active {
            Self::log(
                ev,
                format!(
                    "TFG_PROTECT on tfg={} pred={} ceil={}mA (OEM TFG_VOTER 80.0C intact)",
                    self.session.tfg_guard.last_temp,
                    self.session.tfg_guard.pred_temp,
                    tfg_protect.map_or(cap_ma, |c| c.0)
                ),
            );
            self.csv(ev, "TFG_PROTECT");
        } else if was_tfg && !self.session.tfg_guard.active {
            Self::log(
                ev,
                format!(
                    "TFG_PROTECT cleared tfg={}",
                    self.session.tfg_guard.last_temp
                ),
            );
        }
        tfg_protect
    }

    fn update_cap(&mut self, ev: &mut Vec<TickEvent>, obs: &TickObs) {
        let (adapter_imax, ufcs_base_max) = if self.batt.charge_type == 15 {
            (obs.adapter_imax, obs.ufcs_base_max)
        } else {
            (0, 0)
        };
        let pps_55w_unlock_active = eval_pps_55w_unlock_active(
            self.batt.charge_type,
            &self.cfg,
            &self.policy,
            obs.cvchg_loaded,
            obs.pps_unlock_stat,
        );
        self.last_pps_55w_unlock_active = pps_55w_unlock_active;
        match cap_for_proto_req(ProtoCapReq {
            chgtype: self.batt.charge_type,
            adp_mw: obs.adapter_power,
            cpa_mw: obs.cpa_power,
            ufcs_cap_max: self.cfg.ufcs_cap_max,
            pps_cap_max: self.cfg.pps_cap_max,
            svooc_cap_max: self.cfg.svooc_cap_max,
            adapter_imax,
            ufcs_base_max,
            pps_55w_unlock_active,
        }) {
            Some(pc) => {
                // 梦华 U4：PPS_5A_ENABLE=0 时在协议上限层硬封顶 3000mA。
                let cap_ma = if self.batt.charge_type == 8 && self.cfg.pps_5a_enable == 0 {
                    pc.cap_ma.min(3000)
                } else {
                    pc.cap_ma
                };
                let cap_ma = if self.session.night_active {
                    apply_night_cap(cap_ma, self.cfg.night_cap_max)
                } else {
                    cap_ma
                };
                let cap_ma = if let Some(app_cap) = self.session.app_charge.curr_cap {
                    cap_ma.min(app_cap)
                } else {
                    cap_ma
                };
                let prev_cap = self.cap_current;
                self.cap_current = cap_ma;
                // When protocol cap rises mid-session (e.g. runtime 55W PPS unlock activating on tick 2
                // while thermal PI was un-derated at the previous cap ceiling), lift `thermal.ith_cur`
                // with the new cap so warming `slope60 > 0` cannot pin charging at 3A.
                if prev_cap > 0
                    && self.cap_current > prev_cap
                    && self.session.thermal.init
                    && self.session.thermal.ith_cur >= prev_cap
                    && self.batt.batt_temp < self.effective_thermal_target() - 5
                {
                    self.session.thermal.ith_cur = self.cap_current;
                    self.session.thermal.ceil = self.cap_current;
                }
                if self.cap_current != self.cap_logged {
                    Self::log(
                        ev,
                        format!(
                            "CAP proto={} power={} mW -> {} mA (ufcs_cap={} pps_cap={} svooc_cap={}{})",
                            self.batt.charge_type,
                            pc.power_mw,
                            self.cap_current,
                            self.cfg.ufcs_cap_max,
                            self.cfg.pps_cap_max,
                            self.cfg.svooc_cap_max,
                            if pps_55w_unlock_active { " pps55w=1" } else { "" }
                        ),
                    );
                    self.cap_logged = self.cap_current;
                }
                self.cap_valid = true;
            }
            None => {
                self.cap_current = 0;
                self.cap_valid = false;
            }
        }
    }

    fn update_cv_stage(&mut self, ev: &mut Vec<TickEvent>, initial_engage: bool) {
        let Some(stage) = self.active().map(|a| a.cv_stage) else { return };
        let (vbat, soc) = (self.batt.vbat_mv, self.batt.ui_soc);

        match stage {
            CvStage::CvOnly { mut unlock_hits } => {
                if soc < self.cfg.soc_cv_only && vbat < self.eff.setpoint - 30 {
                    unlock_hits = unlock_hits.saturating_add(1);
                    if unlock_hits >= 10 {
                        if let Some(a) = self.active_mut() {
                            a.cv_stage = CvStage::Ramp;
                        }
                        Self::log(
                            ev,
                            format!(
                                "CV_UNLATCH soc={} < {} vbat={} < {} -> resume raise",
                                soc, self.cfg.soc_cv_only, vbat, self.eff.setpoint - 30
                            ),
                        );
                        return;
                    }
                } else {
                    unlock_hits = 0;
                }
                if let Some(a) = self.active_mut() {
                    a.cv_stage = CvStage::CvOnly { unlock_hits };
                }
            }
            CvStage::Ramp | CvStage::HighSocGentleRamp => {
                let enter_cv = if vbat >= self.eff.vbat_cv_only {
                    true
                } else if soc >= self.cfg.soc_cv_only {
                    if initial_engage && vbat < self.eff.stop {
                        if let Some(a) = self.active_mut() {
                            a.cv_stage = CvStage::HighSocGentleRamp;
                        }
                        Self::log(
                            ev,
                            format!(
                                "HIGH_SOC_GENTLE_RAMP soc={} vbat={} < stop={} -> defer CV_ONLY until stop zone",
                                soc, vbat, self.eff.stop
                            ),
                        );
                        return;
                    }
                    !(stage.is_high_soc_ramp() && vbat < self.eff.stop)
                } else {
                    if let Some(a) = self.active_mut() {
                        a.cv_stage = CvStage::Ramp;
                    }
                    false
                };
                if !enter_cv {
                    return;
                }

                let ibat_ibus = self.ibat_ibus().0;
                let eff_cap = self.effective_cap_ma();
                let new_tgt = {
                    let ChargePhase::Active(a) = &mut self.phase else { unreachable!() };
                    a.cv_stage = CvStage::CvOnly { unlock_hits: 0 };
                    if soc >= self.cfg.soc_cv_only {
                        a.pid.ratchet.clear_unlocked();
                    }
                    if !initial_engage {
                        // Pure voltage-margin rule (decoupled from `led_on`): only clamp target down
                        // to `ibat_ibus` when cell voltage has genuinely entered `eff.warn`; below
                        // `eff.warn`, freezing raises prevents overshoot without slashing under load.
                        if vbat >= self.eff.warn
                            && !self.batt.discharging
                            && ibat_ibus > 0
                            && a.target.0 > ibat_ibus
                        {
                            a.target = BusMa(ibat_ibus);
                        }
                        if eff_cap > 0 && a.target.0 > eff_cap {
                            a.target = BusMa(eff_cap);
                        }
                        if a.target.0 < 300 && vbat < self.eff.setpoint {
                            a.target = BusMa(300);
                        }
                    }
                    a.target.0
                };
                Self::log(
                    ev,
                    if initial_engage {
                        format!("CV_ONLY soc={} vbat={} (no raise; initial target follows)", soc, vbat)
                    } else {
                        format!("CV_ONLY soc={} vbat={} target={} (no raise)", soc, vbat, new_tgt)
                    },
                );
                self.csv(ev, "CV_ONLY");
            }
        }
    }

    fn compute_initial_target(
        &mut self,
        proto: FastProto,
        cv_stage: CvStage,
        now_ms: u64,
        ks_limit: Option<BusMa>,
    ) -> (BusMa, BusMa) {
        let ceil = self.run_thermal(now_ms);
        let ibus = self.ibat_ibus();
        let mut tgt = if self.v_high_ok() && !self.batt.discharging && ibus.0 > 0 { ibus.0 } else { 0 };
        match cv_stage {
            CvStage::HighSocGentleRamp => tgt = tgt.max(1200),
            CvStage::Ramp => {
                tgt = tgt.max(proto.initial_ramp_floor(
                    &self.eff,
                    CellMv(self.batt.vbat_mv),
                    ibus,
                    self.batt.ui_soc,
                ));
            }
            CvStage::CvOnly { .. } if tgt < 300 && self.batt.vbat_mv < self.eff.setpoint => tgt = 300,
            CvStage::CvOnly { .. } => {}
        }
        if let Some(ks) = ks_limit {
            tgt = tgt.min(ks.0.max(0));
        }
        (BusMa(tgt.min(self.effective_cap_ma()).min(ceil.0).max(0)), ceil)
    }

    // ---- Public Lifecycle Entry Points ----

    pub fn apply_ladder_health(&mut self, puc_stat: &str, ladder_hook_on: bool) -> Vec<TickEvent> {
        let mut ev = Vec::new();
        let parts: Vec<&str> = puc_stat.split_whitespace().collect();
        if parts.len() < 4 {
            return ev;
        }
        if parts[2] == "1" && parts[3] == "0" {
            if let Some(a) = self.active_mut() {
                a.ladder_dead = false;
            }
            return ev;
        }
        if !ladder_hook_on {
            return ev;
        }
        let (reason, tag) = if parts[2] == "0" {
            ("kprobe_ok=0", "LADDER_NOHOOK")
        } else if parts[3] == "1" {
            ("poisoned=1", "LADDER_DEAD")
        } else {
            return ev;
        };
        Self::log(&mut ev, format!("LADDER_HOOK_DEAD {} puc_stat=[{}] -> off", reason, puc_stat));
        self.csv(&mut ev, tag);
        if let Some(a) = self.active_mut() {
            a.ladder_dead = true;
        }
        ev
    }

    pub fn apply_config_update(
        &mut self,
        cfg: Config,
        new_policy: DevicePolicy,
        now_ms: u64,
        cvchg_loaded: bool,
    ) -> Vec<TickEvent> {
        let mut ev = Vec::new();
        let series_changed = cfg.cell_series != self.cell_series_cfg_last
            || new_policy.cell_series != self.policy.cell_series;
        self.cfg = cfg;
        if series_changed {
            self.cell_series_cfg_last = self.cfg.cell_series;
            self.policy = new_policy;
            let (vbat, ibat, series, v_high) = (
                self.batt.vbat_mv,
                self.batt.ibat_ma,
                self.policy.cell_series,
                self.v_high_ok(),
            );
            if let Some(a) = self.active_mut() {
                a.peak_tracker.reset();
                if vbat > 0 {
                    a.gauge.resync_baseline_sample(CellMv(vbat), CellMa(ibat), series, v_high, now_ms);
                }
            }
            Self::log(
                &mut ev,
                format!(
                    "CELL_SERIES hot-reloaded cfg={} -> {} (source={})",
                    self.cfg.cell_series,
                    self.policy.cell_series.as_str(),
                    self.policy.cell_series_source
                ),
            );
        }
        if let Some(w) = self.cfg.above_device_fv_warning(&self.policy) {
            Self::log(&mut ev, w);
        }
        if !self.cfg.enforce_protocol_safety() {
            if !self.proto_safety_logged {
                Self::log(&mut ev, "ALL_PROTOCOLS_DISABLED fail-closed -> PPS_ENABLE=1".to_string());
                self.proto_safety_logged = true;
            }
        } else {
            self.proto_safety_logged = false;
        }
        // V3.6.0 MHT-P1-04（BC02）：运行期关闭 CHARGE_ENABLE=0 时全相位（FailsafeLatch 在线过压锁存除外）立即退相；
        // 仅关闭 PD 提速开关时退 PdBoost。
        if self.cfg.charge_enable != 1 {
            self.bright_fcc_active = false;
            self.session.shell_gate_active = false;
            self.session.shell_hot_hold_until_ms = 0;
            if !matches!(self.phase, ChargePhase::Idle) && !self.is_failsafe_latched() {
                Self::log(
                    &mut ev,
                    format!(
                        "CHARGE_DISABLED_HOT_EXIT phase={} -> release all & exit",
                        self.phase_name()
                    ),
                );
                self.enter_phase(ChargePhase::Idle, false);
            }
        } else if self.is_pd_boost() && self.cfg.pd_wired_boost_enable != 1 {
            Self::log(&mut ev, "PD_BOOST_EXIT reason=cfg_disabled".to_string());
            self.enter_phase(ChargePhase::Idle, false);
        }
        self.refresh_eff(cvchg_loaded);
        ev
    }

    pub fn init_session(&mut self, obs: &StartupObs) -> (DesiredHw, Vec<TickEvent>) {
        let mut ev = Vec::new();
        let tb = self.temp_bounds(obs.warm_stat.as_ref(), obs.svooc_stat.as_ref());
        Self::log(
            &mut ev,
            format!(
                "cvchg {} (Rust / {} {} soc={} kmi={} profile={}) start DRY_RUN={} thermal_tgt={} floor={} setpoint={} pps_sp={} pps_clamp={} fv={} red={} failsafe={} hold={} max_temp={} resume_temp={} cv_soc={} cv_vbat={} ufcs={} vooc={} pps={} svooc_cv={}(ap={}) bypass_buck={} ladder={}/+{}mv full_hook={} ufcs_cap={} pps_cap={} svooc_cap={} div={}",
                MODULE_VERSION, self.policy.model, self.policy.cell_series.as_str(),
                self.policy.soc_vendor.as_str(), self.policy.kmi_key, self.policy.profile_label,
                u8::from(obs.dry_run), self.cfg.thermal_target, self.cfg.derate_floor_ma,
                self.cfg.setpoint, self.cfg.pps_setpoint, self.policy.pps_no_ladder_clamp.0,
                self.cfg.fv_target, self.cfg.hard_red, self.cfg.failsafe,
                self.cfg.failsafe_hold_ticks, tb.engage_max.0, tb.engage_resume.0,
                self.cfg.soc_cv_only, self.cfg.vbat_cv_only, self.cfg.ufcs_enable,
                self.cfg.vooc_enable, self.cfg.pps_enable, self.cfg.svooc_cv_enable,
                u8::from(self.caps.has_ap_voocphy), self.cfg.bypass_force_buck,
                self.cfg.ladder_hook_enable, self.cfg.ladder_mv_margin, self.cfg.full_hook_enable,
                self.cfg.ufcs_cap_max, self.cfg.pps_cap_max, self.cfg.svooc_cap_max, self.cfg.votable_div
            ),
        );
        Self::log(&mut ev, "STARTUP_CLEANUP stale forces".to_string());

        let ht_active =
            is_ht_hold_active(obs.ht_hold_exists, obs.init_temp, tb.engage_max.0, tb.engage_resume.0);
        if ht_active {
            self.enter_phase(ChargePhase::Hold(HoldState::HighTemp), false);
            Self::log(
                &mut ev,
                format!(
                    "STARTUP_HIGH_TEMP_HOLD temp={} max={} resume={} -> stock (protocol switches deferred)",
                    obs.init_temp.map_or_else(|| "NA".into(), |v| v.to_string()),
                    tb.engage_max.0, tb.engage_resume.0
                ),
            );
        } else {
            let next = if obs.plc_on {
                Self::log(
                    &mut ev,
                    format!(
                        "STARTUP_PLC_BYPASS_HOLD status={} -> defer engage to stock",
                        if obs.plc_status.is_empty() { "NA" } else { &obs.plc_status }
                    ),
                );
                ChargePhase::Hold(HoldState::PlcBypass { clear_hits: 0, timeout_hits: 0 })
            } else {
                ChargePhase::Idle
            };
            self.enter_phase(next, false);
            Self::log(
                &mut ev,
                if obs.ht_hold_exists {
                    format!(
                        "HIGH_TEMP_RESUME_STARTUP temp={} <= {} ufcs={} vooc={} pps={}",
                        obs.init_temp.map_or_else(|| "NA".into(), |v| v.to_string()),
                        tb.engage_resume.0, self.cfg.ufcs_enable, self.cfg.vooc_enable, self.cfg.pps_enable
                    )
                } else {
                    format!(
                        "PROTO_SWITCHES ufcs={} vooc={} pps={} bypass_buck={} (replug required after proto change)",
                        self.cfg.ufcs_enable, self.cfg.vooc_enable, self.cfg.pps_enable, self.cfg.bypass_force_buck
                    )
                },
            );
        }
        self.init_temp = obs.init_temp;
        self.ladder_health_ms = obs.now_ms;
        self.session.last_drop_ms = obs.now_ms;
        self.session.shell_gate_active = false;
        self.session.shell_hot_hold_until_ms = 0;
        let hw =
            self.desired_hw(
                obs.warm_stat.as_ref(),
                obs.svooc_stat.as_ref(),
                None,
                obs.cvchg_loaded,
                false,
            );
        (hw, ev)
    }

    pub fn finish_timer_reset(
        &mut self,
        post_batt: Option<BatteryLog>,
        post_now_ms: u64,
        renego_ok: bool,
        pulse_ms: u64,
        poll: u32,
        cvchg_loaded: bool,
    ) -> Vec<TickEvent> {
        let mut ev = Vec::new();
        if let Some(b) = post_batt {
            self.batt = b;
            self.refresh_eff(cvchg_loaded);
        }
        self.session.timer_reset_count += 1;
        self.session.thermal.reset_window(self.batt.batt_temp, post_now_ms);
        let (v_high, post_ibus, eff_cap) = (self.v_high_ok(), self.ibat_ibus(), BusMa(self.effective_cap_ma()));
        let (series, ramp, eff) = (self.policy.cell_series, self.cfg.ramp_coarse_ma, self.eff);
        let (vbat, ibat, dis, onl, ct) = (
            CellMv(self.batt.vbat_mv),
            CellMa(self.batt.ibat_ma),
            self.batt.discharging,
            self.batt.wired_online,
            self.batt.charge_type,
        );
        let mut svooc_failed_release = false;
        let mut svooc_failed_stay_active = false;
        let mut svooc_armed_req = None;
        if let Some(a) = self.active_mut() {
            let proto = a.proto;
            let pre_peak = a.peak_tracker.peak_ibus;
            let hit_competing = proto.is_tr_crosstalk(ct);
            let still_hv_svooc = proto.timer_reset_strategy() == TimerResetStrategy::VoocDisableCycle
                && !renego_ok
                && onl == 1
                && ct == proto.chgtype()
                && v_high;
            a.saw_high_v = renego_ok || still_hv_svooc;
            a.renegotiate_until_ms = if !renego_ok
                && onl == 1
                && !hit_competing
                && proto.timer_reset_strategy() == TimerResetStrategy::MmiPulse
            {
                post_now_ms.saturating_add(8000)
            } else {
                0
            };
            a.last_timer_reset_ms = post_now_ms;
            a.last_written = BusMa(-1);
            a.peak_tracker.reset();
            a.tr_throttle.reset();
            a.throttle_hits = 0;
            a.gauge.resync_baseline_sample(vbat, ibat, series, v_high, post_now_ms);
            a.pid.reset_after_timer_reset(&eff, vbat, post_now_ms);
            a.target = post_timer_reset_target(a.target, post_ibus, dis, ramp, eff_cap, a.ceiling);

            if proto.timer_reset_strategy() == TimerResetStrategy::VoocDisableCycle {
                if renego_ok {
                    if pre_peak.0 >= timer_reset_floor(eff_cap).0 {
                        let v = SvoocTrVerify::new(pre_peak, post_now_ms);
                        svooc_armed_req = Some((pre_peak.0, v.req_ibus_ma()));
                        self.session.svooc_tr_verify = Some(v);
                    } else {
                        self.session.svooc_tr_verify = None;
                    }
                } else if still_hv_svooc {
                    svooc_failed_stay_active = true;
                } else {
                    svooc_failed_release = true;
                }
            }
        }
        let ramp_tag = if renego_ok && self.batt.wired_vbus_mv < 8000 { " (ramping)" } else { "" };
        Self::log(
            &mut ev,
            format!(
                "TIMER_RESET done pulse={:.3}s poll={}s renego={} count={} vbus={} ibat={} post_tgt={} type={}{}",
                pulse_ms as f64 / 1000.0, poll, u8::from(renego_ok), self.session.timer_reset_count,
                self.batt.wired_vbus_mv, self.batt.ibat_ma, self.target_ma(), ct, ramp_tag
            ),
        );
        self.csv(&mut ev, "TIMER_DONE");
        if let Some((peak, req)) = svooc_armed_req {
            Self::log(
                &mut ev,
                format!("SVOOC_TR_VERIFY armed pre_peak={} req>={}mA (40s rec / 60s hold)", peak, req),
            );
        }
        if svooc_failed_stay_active {
            // Stage 2 timed out while still in high-voltage SVOOC: latch TR off without clearing `thermal.ith_cur`.
            self.session.latch_tr(FastProto::Svooc);
            self.session.svooc_tr_verify = None;
            Self::log(
                &mut ev,
                "SVOOC_TR_LATCH reason=exit_timeout_stay_active -> keep Active & thermal".to_string(),
            );
        } else if svooc_failed_release {
            self.session.latch_tr(FastProto::Svooc);
            Self::log(
                &mut ev,
                "SVOOC_TR_LATCH reason=renego_failed -> release to stock".to_string(),
            );
            self.enter_phase(ChargePhase::Idle, false);
        }
        self.session
            .csv_tail
            .observe_emitted(post_now_ms, self.batt.ui_soc, self.phase_name());
        ev
    }

    // ========================================================================
    // Core Deterministic Tick Pipeline
    // ========================================================================

    pub fn step_tick(&mut self, obs: &TickObs) -> TickOutput {
        let mut ev = Vec::new();
        self.tick += 1;
        self.screen_on = obs.screen_on;
        self.last_adapter_power = obs.adapter_power;
        self.last_cvchg_loaded = obs.cvchg_loaded;
        // V3.3.0 4G（B12）：T_FG 样本新鲜度（ok && seq>0 且 15s 内序号推进）与实际降流标志。
        self.tfg_fresh = match obs.tfg_stat.filter(|s| s.ok && s.seq > 0) {
            Some(st) => {
                if st.seq != self.tfg_seq {
                    self.tfg_seq = st.seq;
                    self.tfg_seq_ms = obs.now_ms;
                }
                self.tfg_seq_ms != 0
                    && obs.now_ms.saturating_sub(self.tfg_seq_ms) <= TFG_STALE_MS
            }
            None => false,
        };
        self.tfg_derating = false;
        // V3.3.0 4G（N14）：本拍原厂 WIRED 选票是否可核实（仅 PD(6) 采集，其余协议视为不可核实）。
        let obs_ct = obs.batt.as_ref().map_or(0, |b| b.charge_type);
        self.last_oem_gate_verified =
            obs_ct == PD_BOOST_CHGTYPE && obs.wired_boost_oem_gate.verified;
        if let Some(v) = obs.kernel_safety.vote.as_ref() {
            self.last_ks_voter = v.voter.clone();
            self.last_ks_val = v.limit.0;
        } else {
            self.last_ks_voter.clear();
            self.last_ks_val = 0;
        }
        let tlog = self.tick <= 5 || self.tick % 10 == 0;
        let usb_str = match obs.usb_online {
            Some(true) => {
                self.usb_online_none_hits = 0;
                "1"
            }
            Some(false) => {
                self.usb_online_none_hits = 0;
                "0"
            }
            None => "NA",
        };
        if tlog {
            Self::log(&mut ev, format!("TICK {} phase=loop_enter online={}", self.tick, usb_str));
        }

        // V3.6.0 MHT-P1-04（BC02）：最高优总开关门控（先于 step_ingest 缺样早退，覆盖全部 5 相位热停退出）。
        if self.cfg.charge_enable != 1 {
            self.bright_fcc_active = false;
            self.session.shell_gate_active = false;
            self.session.shell_hot_hold_until_ms = 0;
            if self.is_failsafe_latched() && obs.usb_online == Some(true) {
                self.preserve_chg_disable = true;
                Self::log(
                    &mut ev,
                    "CHARGE_ENABLE=0 (failsafe_latched=1 online=1) -> release all keep_chg_disable & exit"
                        .to_string(),
                );
            } else {
                if !matches!(self.phase, ChargePhase::Idle) {
                    self.enter_phase(ChargePhase::Idle, false);
                }
                Self::log(
                    &mut ev,
                    "CHARGE_ENABLE=0 hot-stop -> release all & exit".to_string(),
                );
            }
            let hw = self.desired_hw(
                obs.warm_stat.as_ref(),
                obs.svooc_stat.as_ref(),
                obs.pps_unlock_stat.as_ref(),
                obs.cvchg_loaded,
                false,
            );
            return TickOutput {
                hw,
                events: ev,
                sleep_ms: 0,
                exit_code: Some(0),
            };
        }

        if let Some(early) = self.step_ingest(obs, tlog, &mut ev) {
            return early;
        }
        if self.batt.wired_online != 1 {
            return self.step_offline(obs, usb_str, ev);
        }
        if let Some(early) = self.step_failsafe(obs, &mut ev) {
            return early;
        }
        let tb = self.temp_bounds(obs.warm_stat.as_ref(), obs.svooc_stat.as_ref());
        if let Some(early) = self.step_holds(obs, tb, &mut ev) {
            return early;
        }
        if let Some(early) = self.step_engage_gates(obs, &mut ev) {
            return early;
        }
        self.step_active(obs, tb, ev)
    }

    fn step_ingest(&mut self, obs: &TickObs, tlog: bool, ev: &mut Vec<TickEvent>) -> Option<TickOutput> {
        // V3.6.0 MHT-P1-05（BC03）：已确认硬件写失败置于缺样早退之前，杜绝后续缺样拍重发旧相位强控。
        if self.write_fail {
            return Some(self.exit_fatal(obs, ev, "WRITE_FAIL"));
        }
        let valid = obs.batt.as_ref().filter(|b| {
            is_valid_cell_vbat_mv(b.vbat_mv)
                && (-200..=800).contains(&b.batt_temp)
                && (0..=100).contains(&b.ui_soc)
                && (b.wired_online == 0 || b.wired_online == 1)
        });
        let Some(b) = valid else {
            self.fetch_fail += 1;
            Self::log(ev, format!("FETCH_FAIL x{}", self.fetch_fail));
            if self.fetch_fail >= 3 {
                return Some(self.exit_fatal(obs, ev, "FETCH_FAIL x3"));
            }
            return Some(self.finish_tick(obs, std::mem::take(ev), 2000, false));
        };
        self.fetch_fail = 0;
        self.batt = *b;
        if tlog {
            Self::log(
                ev,
                format!(
                    "TICK {} phase=fetched type={} temp={} soc={} ibat={} vbat={}",
                    self.tick, b.charge_type, b.batt_temp, b.ui_soc, b.ibat_ma, b.vbat_mv
                ),
            );
        }

        // 记录夜间/前台切换前的有效目标与封顶状态，用于 update_cap 之后的统一恢复
        let prev_eff_thermal = self.effective_thermal_target();
        let prev_night = self.session.night_active;
        let prev_app_active = self.session.app_charge.active;
        let prev_app_tag = self.session.app_charge.tag;
        let prev_cap_capped = (self.session.night_active && self.cfg.night_cap_max > 0)
            || self.session.app_charge.curr_cap.is_some();

        // 夜间慢充调度：先更新状态与边沿日志，再刷新协议 cap（使用更新后的 night_active）
        let night = evaluate_night_mode(&self.cfg, obs.local_hhmm);
        self.session.night_active = night.active;
        if night.active != prev_night {
            Self::log(
                ev,
                format!(
                    "{} active={} eff_tgt={} eff_cap={} hhmm={}",
                    if night.active {
                        "NIGHT_MODE_ENTER"
                    } else {
                        "NIGHT_MODE_EXIT"
                    },
                    u8::from(night.active),
                    night.eff_thermal_target,
                    night.eff_cap_max,
                    obs.local_hhmm
                        .map_or_else(|| "none".to_string(), |v| format!("{:04}", v)),
                ),
            );
        }

        // 前台应用联动：评估决策并写边沿日志
        let app = evaluate_app_charge(AppChargeInput {
            enable: self.cfg.app_charge_enable == 1,
            screen_on: obs.screen_on,
            fg_pkg: obs.app_charge_fg_pkg.as_deref(),
            rule: obs.app_charge_rule,
            gentle_thermal: self.cfg.app_charge_gentle_thermal,
            cap_ma: self.cfg.app_charge_cap_ma,
            bypass_min_soc: self.cfg.app_charge_bypass_min_soc,
            plc_on: obs.plc_on,
            ui_soc: self.batt.ui_soc,
            mmi_supported: obs.mmi_supported,
            was_low_soc: prev_app_tag == "bypass_low_soc",
        });
        self.session.app_charge = app;
        self.session.app_charge_fg_pkg = obs.app_charge_fg_pkg.clone().unwrap_or_default();
        if app.active != prev_app_active || app.tag != prev_app_tag {
            let kind = if app.active && !prev_app_active {
                "APP_CHARGE_ENTER"
            } else if !app.active && prev_app_active {
                "APP_CHARGE_EXIT"
            } else {
                "APP_CHARGE_SWITCH"
            };
            Self::log(
                ev,
                format!(
                    "{} active={} profile={} fg={}",
                    kind,
                    u8::from(app.active),
                    app.tag,
                    if self.session.app_charge_fg_pkg.is_empty() {
                        "-"
                    } else {
                        self.session.app_charge_fg_pkg.as_str()
                    },
                ),
            );
        }

        self.update_cap(ev, obs);
        // 夜间/前台退出或热切档恢复必须在 update_cap 之后：此时 cap_current 已刷新
        let cur_cap_capped = (self.session.night_active && self.cfg.night_cap_max > 0)
            || self.session.app_charge.curr_cap.is_some();
        let need_recover = (prev_night && !self.session.night_active)
            || (prev_app_active && !self.session.app_charge.active)
            || self.effective_thermal_target() > prev_eff_thermal
            || (prev_cap_capped && !cur_cap_capped);
        if need_recover
            && self.cap_current > 0
            && self.session.thermal.init
            && self.batt.batt_temp < self.effective_thermal_target() - 5
        {
            self.session.thermal.ith_cur = self.cap_current;
            self.session.thermal.ceil = self.cap_current;
        }
        self.refresh_eff(obs.cvchg_loaded);
        if self.write_fail {
            return Some(self.exit_fatal(obs, ev, "WRITE_FAIL"));
        }

        let now = obs.now_ms;
        let v_high = self.v_high_ok();
        let (series, vbat, ibat) = (self.policy.cell_series, CellMv(b.vbat_mv), CellMa(b.ibat_ma));
        let (has_gu, sup, rate, onl) = (
            self.caps.has_gauge_update,
            self.caps.supports_proto(b.charge_type),
            self.cfg.gauge_rate,
            b.wired_online == 1,
        );
        if let Some(a) = self.active_mut() {
            a.gauge.update_sample(vbat, ibat, series, v_high, now);
            if has_gu
                && onl
                && sup
                && a.gauge.slow_mode
                && (a.gauge.engage_ms == 0 || now.saturating_sub(a.gauge.engage_ms) >= 6000)
                && (a.gauge.rearm_ms == 0 || now.saturating_sub(a.gauge.rearm_ms) >= 15_000)
            {
                ev.push(TickEvent::RearmGauge(rate));
                a.gauge.rearm_ms = now;
                Self::log(
                    ev,
                    format!(
                        "GAUGE_REARM age={}ms dt={}ms slow=1 -> GAUGE_UPDATE={}",
                        now.saturating_sub(a.gauge.change_ms), a.gauge.dt_ms, rate
                    ),
                );
            }
        }

        if now.saturating_sub(self.ladder_health_ms) >= 60_000 {
            self.ladder_health_ms = now;
            if let Some(ref hs) = obs.health {
                Self::log(
                    ev,
                    format!(
                        "HEALTH tick hook_on={} full_on={} warm_on={} pdo_on={} sv_full={} sv_warm={} sv_init={} sh_inj={} plc={} type={} temp={} soc={} puc_stat=[{}] warm_stat=[{}] pdo_stat=[{}] svooc_stat=[{}]",
                        u8::from(hs.ladder_hook_on), u8::from(hs.full_hook_on), u8::from(hs.warm_hook_on),
                        u8::from(hs.pdo_hook_on), u8::from(hs.svooc_full_on), u8::from(hs.svooc_warm_on),
                        hs.svooc_init_cap_ma, u8::from(hs.shell_inject_on),
                        u8::from(matches!(self.phase, ChargePhase::Hold(HoldState::PlcBypass { .. }))),
                        b.charge_type, b.batt_temp, b.ui_soc,
                        hs.puc_stat.as_deref().unwrap_or(""),
                        hs.warm_stat_raw.as_deref().unwrap_or(""),
                        hs.pdo_stat.as_deref().unwrap_or(""),
                        hs.svooc_stat_raw.as_deref().unwrap_or("")
                    ),
                );
                if let Some(ref ps) = hs.puc_stat {
                    ev.extend(self.apply_ladder_health(ps, hs.ladder_hook_on));
                }
            }
        }
        None
    }

    fn exit_fatal(&mut self, obs: &TickObs, ev: &mut Vec<TickEvent>, reason: &str) -> TickOutput {
        self.session.shell_gate_active = false;
        self.session.shell_hot_hold_until_ms = 0;
        if self.is_failsafe_latched() && obs.usb_online == Some(true) {
            Self::log(ev, format!("{} (failsafe_latched=1 online=1) -> release keep_chg_disable & exit", reason));
            self.preserve_chg_disable = true;
            self.enter_phase(
                ChargePhase::Hold(HoldState::FailsafeLatch {
                    calm_since_ms: 0,
                    rest_since_ms: 0,
                }),
                false,
            );
        } else {
            Self::log(ev, format!("{} -> release all & exit", reason));
            self.enter_phase(ChargePhase::Idle, false);
        }
        let hw =
            self.desired_hw(
                obs.warm_stat.as_ref(),
                obs.svooc_stat.as_ref(),
                obs.pps_unlock_stat.as_ref(),
                obs.cvchg_loaded,
                false,
            );
        TickOutput {
            hw,
            events: std::mem::take(ev),
            sleep_ms: 0,
            exit_code: Some(1),
        }
    }

    fn step_offline(&mut self, obs: &TickObs, usb_str: &str, mut ev: Vec<TickEvent>) -> TickOutput {
        match obs.usb_online {
            Some(false) => {
                self.clean_unplug_exit = true;
                // V3.3.0 4G（N12）：仅确认物理拔线（Some(false)）才解除本次插电会话的过压熔断锁存。
                self.reset_session_on_unplug();
                self.session.shell_gate_active = false;
                self.session.shell_hot_hold_until_ms = 0;
                if matches!(
                    self.phase,
                    ChargePhase::Hold(HoldState::AppChargeBypass)
                        | ChargePhase::Hold(HoldState::ChargeLimit { .. })
                ) {
                    self.enter_phase(ChargePhase::Idle, false);
                }
                self.session.app_charge = AppChargeDecision::default();
                self.session.app_charge_fg_pkg.clear();
                if self.is_engaged() || self.is_adsp_assist() || self.is_pd_boost() {
                    self.enter_phase(ChargePhase::Idle, false);
                }
                Self::log(&mut ev, format!("unplugged (usb_online={}), exit", usb_str));
                return TickOutput {
                    hw: self.desired_hw(
                        obs.warm_stat.as_ref(),
                        obs.svooc_stat.as_ref(),
                        obs.pps_unlock_stat.as_ref(),
                        obs.cvchg_loaded,
                        false,
                    ),
                    events: ev,
                    sleep_ms: 0,
                    exit_code: Some(0),
                };
            }
            None => {
                // V3.6.0 MHT-P1-09（BC07）：瞬时 usb_online=None 读错绝不当作物理拔线清空过压熔断记忆。
                self.usb_online_none_hits = self.usb_online_none_hits.saturating_add(1);
                self.session.shell_gate_active = false;
                self.session.shell_hot_hold_until_ms = 0;
                if self.is_engaged() || self.is_adsp_assist() || self.is_pd_boost() {
                    self.enter_phase(ChargePhase::Idle, false);
                }
                if self.usb_online_none_hits >= 3 {
                    if self.is_failsafe_latched() {
                        self.preserve_chg_disable = true;
                    } else if matches!(
                        self.phase,
                        ChargePhase::Hold(HoldState::AppChargeBypass)
                            | ChargePhase::Hold(HoldState::ChargeLimit { .. })
                    ) {
                        self.enter_phase(ChargePhase::Idle, false);
                    }
                    Self::log(
                        &mut ev,
                        format!(
                            "usb_online unreadable x{} while wired_online=0 -> safe exit preserving session latch",
                            self.usb_online_none_hits
                        ),
                    );
                    return TickOutput {
                        hw: self.desired_hw(
                            obs.warm_stat.as_ref(),
                            obs.svooc_stat.as_ref(),
                            obs.pps_unlock_stat.as_ref(),
                            obs.cvchg_loaded,
                            false,
                        ),
                        events: ev,
                        sleep_ms: 0,
                        exit_code: Some(1),
                    };
                }
                Self::log(
                    &mut ev,
                    format!(
                        "usb_online=NA while wired_online=0 (hit={}/3) -> hold & retry without clearing session latch",
                        self.usb_online_none_hits
                    ),
                );
                return self.finish_tick(obs, ev, 1000, false);
            }
            Some(true) => {}
        }
        if self.is_failsafe_latched() {
            self.csv(&mut ev, "FAILSAFE_HOLD");
            return self.finish_tick(obs, ev, 1000, false);
        }
        // V3.6.0 MHT-P1-07：写 mmi_charging_enable=0 致 wired_online=0 && usb_online=1 时，
        // 在确认本拍 obs.batt 读数有效的前提下先重评停充/应用旁路退出条件，消除离线死锁。
        if matches!(
            self.phase,
            ChargePhase::Hold(HoldState::ChargeLimit { .. })
                | ChargePhase::Hold(HoldState::AppChargeBypass)
        ) {
            if obs.batt.is_some() && self.fetch_fail == 0 {
                if matches!(self.phase, ChargePhase::Hold(HoldState::ChargeLimit { .. })) {
                    if let Some(early) = self.step_charge_limit(obs, &mut ev) {
                        return early;
                    }
                    return self.finish_tick(obs, ev, 1000, false);
                }
                if matches!(self.phase, ChargePhase::Hold(HoldState::AppChargeBypass)) {
                    if let Some(early) = self.step_app_charge(obs, &mut ev) {
                        return early;
                    }
                    return self.finish_tick(obs, ev, 1000, false);
                }
            } else {
                return self.finish_tick(obs, ev, 2000, false);
            }
        }
        if obs.plc_on {
            if !matches!(self.phase, ChargePhase::Hold(HoldState::PlcBypass { .. })) {
                Self::log(
                    &mut ev,
                    format!(
                        "PLC_BYPASS_HOLD status={} online=0 type={} -> release to stock",
                        if obs.plc_status.is_empty() { "NA" } else { &obs.plc_status },
                        self.batt.charge_type
                    ),
                );
                self.csv(&mut ev, "PLC_BYPASS");
                self.enter_phase(ChargePhase::Hold(HoldState::PlcBypass { clear_hits: 0, timeout_hits: 0 }), false);
            }
            return self.finish_tick(obs, ev, 2000, false);
        }
        if self.is_engaged() || self.is_adsp_assist() || self.is_pd_boost() {
            self.enter_phase(ChargePhase::Idle, false);
            self.session.proto_lost_hits += 1;
            Self::log(
                &mut ev,
                format!(
                    "PROTO_LOST type={} vbat={} ibat={} usb_online=1 hits={} -> wait re-negotiate (not exit)",
                    self.batt.charge_type, self.batt.vbat_mv, self.batt.ibat_ma, self.session.proto_lost_hits
                ),
            );
            self.csv(&mut ev, "PROTO_LOST");
        }
        self.finish_tick(obs, ev, 2000, false)
    }

    fn step_failsafe(&mut self, obs: &TickObs, ev: &mut Vec<TickEvent>) -> Option<TickOutput> {
        let now = obs.now_ms;
        if let ChargePhase::Hold(HoldState::FailsafeLatch {
            mut calm_since_ms,
            mut rest_since_ms,
        }) = self.phase
        {
            let quiescent = self.batt.discharging || self.batt.ibat_ma <= FAILSAFE_CALM_MAX_IBAT_MA;
            let calm_vbat_max = (self.cfg.warn_zone - FAILSAFE_CALM_RECOVER_MARGIN_MV)
                .max(self.cfg.failsafe_recover_mv);
            let rest_vbat_max = (self.cfg.stop_zone - 30).max(calm_vbat_max);
            let calm_ready = if quiescent && self.batt.vbat_mv <= calm_vbat_max {
                if calm_since_ms == 0 {
                    calm_since_ms = now;
                    false
                } else {
                    now.saturating_sub(calm_since_ms) >= FAILSAFE_CALM_RECOVER_MS
                }
            } else {
                calm_since_ms = 0;
                false
            };
            let rest_handover = if quiescent && self.batt.vbat_mv <= rest_vbat_max {
                if rest_since_ms == 0 {
                    rest_since_ms = now;
                    false
                } else {
                    now.saturating_sub(rest_since_ms) >= FAILSAFE_HIGH_SOC_HANDOVER_MS
                }
            } else {
                rest_since_ms = 0;
                false
            };
            self.phase = ChargePhase::Hold(HoldState::FailsafeLatch {
                calm_since_ms,
                rest_since_ms,
            });

            if self.batt.vbat_mv < self.cfg.failsafe_recover_mv || calm_ready || rest_handover {
                let breaker = rest_handover || self.session.failsafe_trip_count >= FAILSAFE_MAX_TRIPS;
                let recover_tag = if self.batt.vbat_mv < self.cfg.failsafe_recover_mv {
                    "low_vbat"
                } else if calm_ready {
                    "calm_ocv"
                } else {
                    "high_soc_rest"
                };
                Self::log(
                    ev,
                    format!(
                        "FAILSAFE recover ({}) vbat={} ibat={} trip={}/{} next_cap={}mA -> {}",
                        recover_tag,
                        self.batt.vbat_mv,
                        self.batt.ibat_ma,
                        self.session.failsafe_trip_count,
                        FAILSAFE_MAX_TRIPS,
                        self.session.ovp_cap_ma.map_or(0, |c| c.0),
                        if breaker { "handover to stock (breaker)" } else { "release & re-engage with derated cap" }
                    ),
                );
                self.csv(ev, "FAILSAFE_RECOVER");
                if breaker {
                    Self::log(
                        ev,
                        format!(
                            "FAILSAFE_BREAKER trips={} (reason={}) -> stock handover until unplug",
                            self.session.failsafe_trip_count, recover_tag
                        ),
                    );
                    self.csv(ev, "FAILSAFE_BREAKER");
                    // V3.3.0 4G（N12）：会话级熔断锁存，仅拔线重置。
                    self.session.failsafe_session_locked = true;
                    self.enter_phase(ChargePhase::Hold(HoldState::FailsafeBreaker), false);
                } else {
                    self.enter_phase(ChargePhase::Idle, false);
                }
                return Some(self.finish_tick(obs, std::mem::take(ev), 2000, false));
            }
            self.csv(ev, "FAILSAFE_HOLD");
            return Some(self.finish_tick(obs, std::mem::take(ev), 1000, false));
        }

        if self.batt.vbat_mv < self.cfg.failsafe {
            if let Some(a) = self.active_mut() {
                a.failsafe_hits = 0;
                a.failsafe_since_ms = 0;
                a.failsafe_last_hit_ms = 0;
                a.failsafe_trip_ibus = 0;
            }
            return None;
        }

        let (ibus, eff_cap) = (self.ibat_ibus().0, self.effective_cap_ma());
        let (fs_mv, hold_ticks, floor, soc_cv, g_rate) = (
            self.cfg.failsafe,
            self.cfg.failsafe_hold_ticks,
            self.cfg.derate_floor_ma,
            self.cfg.soc_cv_only,
            self.cfg.gauge_rate,
        );
        let (dis, vbat, soc) = (self.batt.discharging, self.batt.vbat_mv, self.batt.ui_soc);

        // V3.3.0 4F：非 Active 受控相位（PdBoost / AdspVoocAssist）过压同样必须立即熔断，
        // 不得因 `active_mut()?` 短路而穿透强控。退相即释放强控节点并输出 CHG_DISABLE=1。
        if !self.is_engaged() {
            if self.is_pd_boost() || self.is_adsp_assist() {
                let ibus_now = self.ibat_ibus().0;
                let trip_ibus = if !dis && ibus_now > 0 {
                    ibus_now
                } else {
                    self.target_ma()
                };
                let target_now = self.target_ma();
                self.session.failsafe_trip_count =
                    self.session.failsafe_trip_count.saturating_add(1);
                let next_cap = compute_failsafe_derate_cap(
                    trip_ibus,
                    target_now,
                    floor,
                    self.cap_current,
                    self.session.ovp_cap_ma,
                );
                self.session.ovp_cap_ma = Some(next_cap);
                self.session.ovp_backoff_mv = FAILSAFE_RECOVER_SETPOINT_BACKOFF_MV;
                self.session.conservative_cell = true;
                self.enter_phase(
                    ChargePhase::Hold(HoldState::FailsafeLatch {
                        calm_since_ms: 0,
                        rest_since_ms: 0,
                    }),
                    false,
                );
                Self::log(
                    ev,
                    format!(
                        "FAILSAFE latch (non-active phase) vbat={} failsafe={} trip={}/{} next_cap={}mA -> CHG_DISABLE",
                        vbat,
                        self.cfg.failsafe,
                        self.session.failsafe_trip_count,
                        FAILSAFE_MAX_TRIPS,
                        next_cap.0
                    ),
                );
                self.csv(ev, "FAILSAFE");
                return Some(self.finish_tick(obs, std::mem::take(ev), 500, false));
            }
            return None;
        }

        let a = self.active_mut()?;
        if a.failsafe_hits == 0 {
            a.failsafe_trip_ibus = if !dis && ibus > 0 { ibus } else { a.target.0 };
        }
        let mut new_tgt = a.proto.failsafe_cut_target(
            a.target.0,
            ibus,
            dis,
            floor,
            a.failsafe_hits == 0 || a.gauge.fresh,
        );
        if eff_cap > 0 {
            new_tgt = new_tgt.min(eff_cap);
        }
        a.target = BusMa(new_tgt);
        let perm_cv = a.cv_stage.is_cv_only() && soc >= soc_cv;
        a.cv_stage = CvStage::CvOnly { unlock_hits: 0 };
        let locked_now = a.pid.latch_hard_red_soft_cap(a.target, perm_cv, now);
        let (soft_cap, episodes) = (a.pid.ratchet.cap.map_or(new_tgt, |c| c.0), a.pid.ratchet.episodes);

        let fs_instant = (fs_mv + 25).min(4610);
        let mut counted = false;
        if vbat >= fs_instant {
            a.failsafe_hits = hold_ticks;
            if a.failsafe_since_ms == 0 {
                a.failsafe_since_ms = now;
            }
            a.failsafe_last_hit_ms = now;
            counted = true;
        } else if a.failsafe_hits == 0 {
            a.failsafe_hits = 1;
            a.failsafe_since_ms = now;
            a.failsafe_last_hit_ms = now;
            counted = true;
        } else {
            let step_ms = now.saturating_sub(a.failsafe_last_hit_ms);
            let elapsed = now.saturating_sub(a.failsafe_since_ms);
            if (a.gauge.fresh && step_ms >= 500) || (step_ms >= (g_rate as u64).max(800) && elapsed >= 1500) {
                a.failsafe_hits += 1;
                a.failsafe_last_hit_ms = now;
                counted = true;
            }
        }
        let (hits, fresh, trip_ibus) = (a.failsafe_hits, a.gauge.fresh, a.failsafe_trip_ibus);

        if locked_now {
            Self::log(ev, format!("SOFT_CAP_LOCKED cap={}mA episodes={} (via FAILSAFE) -> hold platform", soft_cap, episodes));
            self.csv(ev, "SOFT_CAP_LOCK");
        }
        if counted {
            Self::log(ev, format!("FAILSAFE vbat={} hits={}/{} fresh={} target={}", vbat, hits, hold_ticks, u8::from(fresh), new_tgt));
            self.csv(ev, "FAILSAFE");
        }
        if hits >= hold_ticks {
            self.session.failsafe_trip_count = self.session.failsafe_trip_count.saturating_add(1);
            let next_cap = compute_failsafe_derate_cap(trip_ibus, new_tgt, floor, self.cap_current, self.session.ovp_cap_ma);
            self.session.ovp_cap_ma = Some(next_cap);
            self.session.ovp_backoff_mv = FAILSAFE_RECOVER_SETPOINT_BACKOFF_MV;
            self.session.conservative_cell = true;
            self.enter_phase(
                ChargePhase::Hold(HoldState::FailsafeLatch {
                    calm_since_ms: 0,
                    rest_since_ms: 0,
                }),
                false,
            );
            Self::log(
                ev,
                format!(
                    "FAILSAFE latch {} >= {} (trip={}/{} next_cap={}mA backoff=-{}mV) -> CHG_DISABLE (control forces released, CHG_DISABLE kept)",
                    hits, hold_ticks, self.session.failsafe_trip_count, FAILSAFE_MAX_TRIPS, next_cap.0, self.session.ovp_backoff_mv
                ),
            );
            return Some(self.finish_tick(obs, std::mem::take(ev), 500, false));
        }
        Some(self.finish_tick(obs, std::mem::take(ev), 500, true))
    }

    fn step_holds(&mut self, obs: &TickObs, tb: TempBounds, ev: &mut Vec<TickEvent>) -> Option<TickOutput> {
        let temp = self.batt.batt_temp;

        // 1. High-temp hold (>= engage_max -> resume <= engage_resume)
        if temp >= tb.engage_max.0 {
            let in_ht = self.is_high_temp_hold();
            if let Some(a) = self.active() {
                Self::log(ev, format!("HIGH_TEMP_RELEASE temp={} >= {} (proto={}) -> stock", temp, tb.engage_max.0, a.proto.chgtype()));
                self.csv(ev, "HIGH_TEMP_RELEASE");
            } else if self.is_adsp_assist() {
                Self::log(ev, format!("HIGH_TEMP_RELEASE temp={} >= {} (adsp_vooc_assist) -> stock", temp, tb.engage_max.0));
                self.csv(ev, "HIGH_TEMP_RELEASE");
            } else if self.is_pd_boost() {
                Self::log(ev, format!("HIGH_TEMP_RELEASE temp={} >= {} (pd_boost) -> stock", temp, tb.engage_max.0));
                self.csv(ev, "HIGH_TEMP_RELEASE");
            }
            if !in_ht || !obs.ht_hold_exists {
                if !self.is_engaged() {
                    let tag = if in_ht { " (re-hold)" } else { "" };
                    Self::log(ev, format!("HIGH_TEMP_HOLD temp={} >= {} -> wait <= {}{}", temp, tb.engage_max.0, tb.engage_resume.0, tag));
                    self.csv(ev, "HIGH_TEMP_HOLD");
                }
                self.enter_phase(ChargePhase::Hold(HoldState::HighTemp), false);
            }
            return Some(self.finish_tick(obs, std::mem::take(ev), 5000, false));
        } else if self.is_high_temp_hold() {
            if temp <= tb.engage_resume.0 {
                self.phase = ChargePhase::Idle;
                Self::log(
                    ev,
                    format!(
                        "HIGH_TEMP_RESUME temp={} <= {} ufcs={} vooc={} pps={}",
                        temp, tb.engage_resume.0, self.cfg.ufcs_enable, self.cfg.vooc_enable, self.cfg.pps_enable
                    ),
                );
            } else {
                return Some(self.finish_tick(obs, std::mem::take(ev), 5000, false));
            }
        }

        // 2. Low-temp hold (< 15.0C -> resume >= 17.0C)
        if temp < LOW_TEMP_HOLD_01C {
            let in_lt = matches!(self.phase, ChargePhase::Hold(HoldState::LowTemp));
            if let Some(a) = self.active() {
                Self::log(ev, format!("LOW_TEMP_RELEASE temp={} < {} (proto={}) -> stock", temp, LOW_TEMP_HOLD_01C, a.proto.chgtype()));
                self.csv(ev, "LOW_TEMP_RELEASE");
            }
            if !in_lt {
                if !self.is_engaged() {
                    Self::log(ev, format!("LOW_TEMP_HOLD temp={} < {} -> wait >= {}", temp, LOW_TEMP_HOLD_01C, LOW_TEMP_RESUME_01C));
                    self.csv(ev, "LOW_TEMP_HOLD");
                }
                self.enter_phase(ChargePhase::Hold(HoldState::LowTemp), false);
            }
            return Some(self.finish_tick(obs, std::mem::take(ev), 5000, false));
        } else if matches!(self.phase, ChargePhase::Hold(HoldState::LowTemp)) {
            if temp >= LOW_TEMP_RESUME_01C {
                self.phase = ChargePhase::Idle;
                Self::log(ev, format!("LOW_TEMP_RESUME temp={} >= {} -> re-allow engage", temp, LOW_TEMP_RESUME_01C));
                self.csv(ev, "LOW_TEMP_RESUME");
            } else {
                return Some(self.finish_tick(obs, std::mem::take(ev), 5000, false));
            }
        }

        // 2.5 自定义停充阈值（位于 FAILSAFE / HighTemp / LowTemp 之后、PLC 旁路之前）
        if let Some(early) = self.step_charge_limit(obs, ev) {
            return Some(early);
        }

        // 3. ColorOS PLC bypass hold & debounced resume
        if obs.plc_on {
            if !matches!(self.phase, ChargePhase::Hold(HoldState::PlcBypass { .. })) {
                Self::log(
                    ev,
                    format!(
                        "PLC_BYPASS_HOLD status={} type={} soc={} temp={} vbat={} -> release to stock",
                        if obs.plc_status.is_empty() { "NA" } else { &obs.plc_status },
                        self.batt.charge_type, self.batt.ui_soc, temp, self.batt.vbat_mv
                    ),
                );
                self.csv(ev, "PLC_BYPASS");
                self.enter_phase(ChargePhase::Hold(HoldState::PlcBypass { clear_hits: 0, timeout_hits: 0 }), false);
            } else if let ChargePhase::Hold(HoldState::PlcBypass { clear_hits, timeout_hits }) = &mut self.phase {
                *clear_hits = 0;
                *timeout_hits = 0;
            }
            return Some(self.finish_tick(obs, std::mem::take(ev), 2000, false));
        } else if let ChargePhase::Hold(HoldState::PlcBypass { clear_hits, timeout_hits }) = &mut self.phase {
            let (ready, msg) = if obs.plc_status == "5" {
                *clear_hits = 0;
                *timeout_hits = timeout_hits.saturating_add(1);
                (*timeout_hits >= 4, "PLC_BYPASS_RESUME status=5(timeout_expired) -> re-allow engage".to_string())
            } else {
                *timeout_hits = 0;
                *clear_hits = clear_hits.saturating_add(1);
                (
                    *clear_hits >= 2,
                    format!("PLC_BYPASS_RESUME status={} -> re-allow engage", if obs.plc_status.is_empty() { "NA" } else { &obs.plc_status }),
                )
            };
            if !ready {
                return Some(self.finish_tick(obs, std::mem::take(ev), 2000, false));
            }
            self.phase = ChargePhase::Idle;
            Self::log(ev, msg);
            self.csv(ev, "PLC_RESUME");
        }
        if let Some(early) = self.step_app_charge(obs, ev) {
            return Some(early);
        }
        None
    }

    fn step_app_charge(&mut self, obs: &TickObs, ev: &mut Vec<TickEvent>) -> Option<TickOutput> {
        let in_bypass = matches!(self.phase, ChargePhase::Hold(HoldState::AppChargeBypass));
        if self.session.app_charge.mmi_suspend {
            if !in_bypass {
                self.enter_phase(ChargePhase::Hold(HoldState::AppChargeBypass), false);
                Self::log(
                    ev,
                    format!(
                        "APP_CHARGE_HOLD profile={} fg={}",
                        self.session.app_charge.tag, self.session.app_charge_fg_pkg
                    ),
                );
                self.csv(ev, "APP_CHARGE_HOLD");
            }
            return Some(self.finish_tick(obs, std::mem::take(ev), 2000, false));
        }
        if in_bypass {
            self.enter_phase(ChargePhase::Idle, false);
            Self::log(ev, "APP_CHARGE_HOLD_RELEASE -> resume charging".to_string());
        }
        None
    }

    fn step_charge_limit(&mut self, obs: &TickObs, ev: &mut Vec<TickEvent>) -> Option<TickOutput> {
        let was_active = matches!(self.phase, ChargePhase::Hold(HoldState::ChargeLimit { .. }));
        // V3.6.0 F13：mmi=0 停充后 wired_online=0 走 step_offline -> step_charge_limit，
        // 必须在此实时重评 obs.local_hhmm，保证到达 NIGHT_END_HM（如 07:00）立即释放恢复充满。
        let night_now = evaluate_night_mode(&self.cfg, obs.local_hhmm).active;
        self.session.night_active = night_now;
        let eff_limit = resolve_effective_charge_limit(&self.cfg, night_now);
        let (eff_enable, eff_soc, eff_source) = match eff_limit {
            Some((soc, src)) => (true, soc, src),
            None => (false, self.cfg.charge_limit_soc, "none"),
        };
        let decision = evaluate_charge_limit(ChargeLimitInput {
            enable: eff_enable,
            limit_soc: eff_soc,
            hyst: self.cfg.charge_limit_hyst,
            mode: ChargeLimitMode::from_conf(&self.cfg.charge_limit_mode),
            ui_soc: self.batt.ui_soc,
            was_active,
            temp_full_once: obs.temp_full_once,
            plc_on: obs.plc_on,
            mmi_supported: obs.mmi_supported,
        });
        if decision.is_hold() {
            let tag = decision.mode_tag();
            let same = matches!(
                self.phase,
                ChargePhase::Hold(HoldState::ChargeLimit { mode_tag }) if mode_tag == tag
            );
            if !same {
                self.enter_phase(
                    ChargePhase::Hold(HoldState::ChargeLimit { mode_tag: tag }),
                    false,
                );
                Self::log(
                    ev,
                    format!(
                        "CHARGE_LIMIT_HOLD soc={} limit={} source={} hyst={} mode={} temp_full={} plc={}",
                        self.batt.ui_soc,
                        eff_soc,
                        eff_source,
                        self.cfg.charge_limit_hyst,
                        tag,
                        u8::from(obs.temp_full_once),
                        u8::from(obs.plc_on),
                    ),
                );
                self.csv(ev, "CHARGE_LIMIT_HOLD");
            }
            // 低频 2000ms 睡眠，避免停充期间 200ms 高频空转
            return Some(self.finish_tick(obs, std::mem::take(ev), 2000, false));
        }
        if was_active {
            self.enter_phase(ChargePhase::Idle, false);
            Self::log(
                ev,
                format!(
                    "CHARGE_LIMIT_RELEASE soc={} reason={}",
                    self.batt.ui_soc,
                    decision.mode_tag()
                ),
            );
            self.csv(ev, "CHARGE_LIMIT_RELEASE");
        }
        if matches!(decision, ChargeLimitDecision::Unavailable) {
            if !self.session.charge_limit_unavail_logged {
                self.session.charge_limit_unavail_logged = true;
                Self::log(
                    ev,
                    "CHARGE_LIMIT_UNAVAILABLE mmi_charging_enable missing -> fail-safe pass-through"
                        .to_string(),
                );
            }
        } else {
            self.session.charge_limit_unavail_logged = false;
        }
        None
    }

    fn step_engage_gates(
        &mut self,
        obs: &TickObs,
        ev: &mut Vec<TickEvent>,
    ) -> Option<TickOutput> {
        let now = obs.now_ms;

        // V3.3.0 4G（N12）：会话级过压熔断锁存必须前置拦截所有受控相位与准入
        //（含 PdBoost / AdspVoocAssist / Active 直切），拔线才解除。
        if self.session.failsafe_session_locked
            || self.session.failsafe_trip_count >= FAILSAFE_MAX_TRIPS
        {
            let in_phase = self.is_engaged() || self.is_adsp_assist() || self.is_pd_boost();
            if in_phase {
                Self::log(
                    ev,
                    format!(
                        "FAILSAFE_BREAKER trips={} locked={} -> release phase & stock handover until unplug",
                        self.session.failsafe_trip_count,
                        u8::from(self.session.failsafe_session_locked)
                    ),
                );
                self.csv(ev, "FAILSAFE_BREAKER");
                self.session.failsafe_session_locked = true;
                self.enter_phase(ChargePhase::Hold(HoldState::FailsafeBreaker), false);
            } else if !matches!(self.phase, ChargePhase::Hold(HoldState::FailsafeBreaker)) {
                Self::log(
                    ev,
                    format!(
                        "FAILSAFE_BREAKER trips={} locked={} -> stock handover until unplug",
                        self.session.failsafe_trip_count,
                        u8::from(self.session.failsafe_session_locked)
                    ),
                );
                self.csv(ev, "FAILSAFE_BREAKER");
                self.session.failsafe_session_locked = true;
                self.phase = ChargePhase::Hold(HoldState::FailsafeBreaker);
            }
            return Some(self.finish_tick(obs, std::mem::take(ev), 5000, false));
        }

        // DoneFull auto-resume
        if matches!(self.phase, ChargePhase::Hold(HoldState::DoneFull)) {
            let res_soc = self.cfg.term_soc - 5;
            if self.batt.ui_soc < res_soc {
                self.phase = ChargePhase::Idle;
                Self::log(ev, format!("DONE_FULL_RESUME soc={} < {} (TERM_SOC={}) -> re-allow engage", self.batt.ui_soc, res_soc, self.cfg.term_soc));
            } else {
                return Some(self.finish_tick(obs, std::mem::take(ev), 5000, false));
            }
        }

        // Post-TIMER_RESET renegotiation grace window
        let renego_ready = FastProto::from_chgtype(self.batt.charge_type).is_some_and(|p| {
            self.proto_eligible(p, obs.cvchg_loaded, obs.svooc_stat.as_ref()) && self.cap_valid
        });
        let mut pd_switch_release = false;
        let grace_expired_release = {
            let mut expired_release = false;
            if let ChargePhase::Active(a) = &mut self.phase {
                if a.renegotiate_until_ms != 0 {
                    let hit_competing = a.proto.is_tr_crosstalk(self.batt.charge_type);
                    if hit_competing {
                        a.renegotiate_until_ms = 0;
                    } else if now >= a.renegotiate_until_ms {
                        a.renegotiate_until_ms = 0;
                        // Exit `Active` cleanly if still stuck at 5V / ineligible when grace expires,
                        // preventing an indefinite `saw_high_v=false` deadlock (both UFCS & SVOOC).
                        let v_ok = FastProto::from_chgtype(self.batt.charge_type)
                            .is_some_and(|p| self.batt.wired_vbus_mv > p.high_v_mv());
                        if !renego_ready || !v_ok {
                            expired_release = true;
                        }
                    } else if !renego_ready {
                        // V3.3.0 4G（A01）：宽限窗口内已确认握手固定 PD(6) 时立即退出旧协议相位，
                        // 绝不维持旧 UFCS/PPS 输出；未握手/协议仍为 0 时保留 8s 宽限等待。
                        if self.batt.charge_type == PD_BOOST_CHGTYPE {
                            a.renegotiate_until_ms = 0;
                            pd_switch_release = true;
                        } else {
                            return Some(self.finish_tick(obs, std::mem::take(ev), 1000, false));
                        }
                    }
                }
            }
            expired_release
        };
        if grace_expired_release {
            Self::log(
                ev,
                format!(
                    "TIMER_RESET_GRACE_EXPIRED type={} vbus={} ibat={} -> release to stock",
                    self.batt.charge_type, self.batt.wired_vbus_mv, self.batt.ibat_ma
                ),
            );
            self.csv(ev, "TR_GRACE_EXIT");
            self.enter_phase(ChargePhase::Idle, false);
            return Some(self.finish_tick(obs, std::mem::take(ev), 2000, false));
        }
        if pd_switch_release {
            Self::log(
                ev,
                format!(
                    "TIMER_RESET_GRACE_EXIT type=6 vbus={} ibat={} -> release old proto for PD boost",
                    self.batt.wired_vbus_mv, self.batt.ibat_ma
                ),
            );
            self.csv(ev, "TR_GRACE_EXIT");
            self.enter_phase(ChargePhase::Idle, false);
            // 不提前返回：继续本拍后续流程，交由 PD(6) 分支同拍衔接 PdBoost 或 Released。
        }

        // V3.6.0 MHT-P1-09：协议切换统一退回 Idle 走下方标准 ENGAGE 门禁（过 v_high_ok / update_cv_stage），
        // 且绝不在协议跳变/掉 5V 时误清 ovp_cap_ma / ovp_backoff_mv / conservative_cell 电芯过压记忆。
        if self.last_chgtype == 0 {
            self.last_chgtype = self.batt.charge_type;
        } else if self.batt.charge_type != self.last_chgtype {
            let (prev, next) = (self.last_chgtype, self.batt.charge_type);
            self.session.svooc_tr_verify = None;
            if self.is_engaged() || self.is_adsp_assist() || self.is_pd_boost() {
                Self::log(
                    ev,
                    format!(
                        "PROTO_SWITCH {} -> {}; old CURR cleared & re-evaluating engage gates",
                        prev, next
                    ),
                );
                self.enter_phase(ChargePhase::Idle, false);
            } else {
                Self::log(
                    ev,
                    format!("PROTO_SWITCH {} -> {}; protocol state updated", prev, next),
                );
            }
            self.last_chgtype = next;
        }

        // drop_count recovery / 5-min decay
        if self.session.drop_count > 0 {
            if self.session.drop_temp_ref - self.batt.batt_temp >= 30 || self.batt.ui_soc - self.session.drop_soc_ref >= 10 {
                Self::log(
                    ev,
                    format!(
                        "DROP_RECOVERY reset drop_count={}->0 (temp {}->{}, soc {}->{})",
                        self.session.drop_count, self.session.drop_temp_ref, self.batt.batt_temp, self.session.drop_soc_ref, self.batt.ui_soc
                    ),
                );
                self.session.drop_count = 0;
                self.session.drop_soc_ref = self.batt.ui_soc;
                self.session.drop_temp_ref = self.batt.batt_temp;
                self.session.last_drop_ms = now;
                if matches!(self.phase, ChargePhase::Hold(HoldState::DropLatched)) {
                    self.phase = ChargePhase::Idle;
                }
            } else if now.saturating_sub(self.session.last_drop_ms) >= 300_000 {
                self.session.drop_count -= 1;
                self.session.last_drop_ms = now;
                if matches!(self.phase, ChargePhase::Hold(HoldState::DropLatched))
                    && self.session.drop_count < self.cfg.max_reengage
                {
                    self.phase = ChargePhase::Idle;
                }
                Self::log(ev, format!("DROP_DECAY drop_count={} (no drop for 5min)", self.session.drop_count));
            }
        } else {
            self.session.drop_soc_ref = self.batt.ui_soc;
            self.session.drop_temp_ref = self.batt.batt_temp;
        }

        // Supported protocol & cap validity filters
        let proto = FastProto::from_chgtype(self.batt.charge_type)
            .filter(|&p| self.proto_eligible(p, obs.cvchg_loaded, obs.svooc_stat.as_ref()));
        let Some(proto) = proto else {
            // V3.3.0 4B：固定档 PD(6) 走独立轻型控流相位（不进入 UFCS/PPS/SVOOC 协议表）。
            if self.batt.charge_type == PD_BOOST_CHGTYPE {
                // V3.3.0 4F（A01）：不断线直切 PD(6) 时先显式退相释放旧协议硬件意图，
                // 即使 PD_WIRED_BOOST_ENABLE=0 或低 VBUS 也能首帧干净释放。
                if self.is_engaged() || self.is_adsp_assist() {
                    Self::log(
                        ev,
                        format!(
                            "PD_BOOST_ENTER from_phase={} type=6 -> release old proto",
                            self.phase_name()
                        ),
                    );
                    self.csv(ev, "PD_BOOST_ENTER");
                    self.enter_phase(ChargePhase::Idle, false);
                }
                return Some(self.step_pd_wired_boost(obs, std::mem::take(ev)));
            }
            if self.batt.charge_type == FastProto::Svooc.chgtype()
                && self.cfg.vooc_enable == 1
                && self.cfg.svooc_cv_enable == 1
                && self.caps.supports_adsp_vooc_assist()
            {
                return Some(self.step_adsp_vooc_assist(obs, std::mem::take(ev)));
            }
            if self.is_engaged() || self.is_adsp_assist() || self.is_pd_boost() {
                Self::log(ev, format!("unsupported protocol type={} -> release", self.batt.charge_type));
                self.enter_phase(ChargePhase::Idle, false);
            }
            return Some(self.finish_tick(obs, std::mem::take(ev), 5000, false));
        };
        if self.is_adsp_assist() {
            self.enter_phase(ChargePhase::Idle, false);
        }
        if self.is_pd_boost() {
            Self::log(ev, format!("PD_BOOST_EXIT reason=proto_switch type={}", self.batt.charge_type));
            self.enter_phase(ChargePhase::Idle, false);
        }
        if !self.cap_valid {
            if self.is_engaged() {
                Self::log(ev, "cap invalid -> release".to_string());
                self.enter_phase(ChargePhase::Idle, false);
            }
            return Some(self.finish_tick(obs, std::mem::take(ev), 1000, false));
        }

        if self.is_engaged() {
            return None;
        }

        // Pre-engage high-VBUS / drop-limit gates (session circuit-breaker already handled above)
        if !self.v_high_ok() {
            return Some(self.finish_tick(obs, std::mem::take(ev), 2000, false));
        }
        if self.session.drop_count > 0 && self.session.drop_count >= self.cfg.max_reengage {
            if !matches!(self.phase, ChargePhase::Hold(HoldState::DropLatched)) {
                Self::log(ev, format!("drop limit reached {} >= {}, no engage", self.session.drop_count, self.cfg.max_reengage));
                self.phase = ChargePhase::Hold(HoldState::DropLatched);
            }
            return Some(self.finish_tick(obs, std::mem::take(ev), 5000, false));
        }

        // V3.3.0 4G（N11）：首拍/回落已达 FAILSAFE 过压线或会话熔断锁存时禁止进入受控相位。
        if self.batt.vbat_mv >= self.cfg.failsafe || self.is_failsafe_blocked() {
            return Some(self.finish_tick(obs, std::mem::take(ev), 1000, false));
        }

        // ENGAGE transition
        let mut active = ActiveSession::new(proto, now);
        if self.session.conservative_cell {
            active.pid.dcir.high_r_mode = true;
        }
        active.gauge.resync_baseline_sample(
            CellMv(self.batt.vbat_mv), CellMa(self.batt.ibat_ma), self.policy.cell_series, self.v_high_ok(), now,
        );
        active.gauge.seen_fresh = !should_conservative_engage(
            &self.eff, self.batt.vbat_mv, self.batt.ibat_ma, self.batt.ui_soc, self.batt.discharging,
        );
        self.phase = ChargePhase::Active(Box::new(active));
        self.session.csv_tail.arm();

        self.update_cv_stage(ev, true);
        let cv_stage = self.active().map_or(CvStage::Ramp, |a| a.cv_stage);
        let ks_limit = Self::effective_kernel_safety(proto, obs);
        let (init_tgt, init_ceil) = self.compute_initial_target(proto, cv_stage, now, ks_limit);
        let eff_cap = self.effective_cap_ma();
        if let Some(a) = self.active_mut() {
            a.target = init_tgt;
            a.ceiling = init_ceil;
        }

        if self.session.dropped_to_5v {
            self.session.dropped_to_5v = false;
            self.session.thermal.reset_window(self.batt.batt_temp, now);
            Self::log(
                ev,
                format!(
                    "RE-ENGAGE drop={} max={} type={} soc={} vbat={} ith={} target={}",
                    self.session.drop_count, self.cfg.max_reengage, proto.chgtype(),
                    self.batt.ui_soc, self.batt.vbat_mv, self.session.thermal.ith_cur, init_tgt.0
                ),
            );
            self.csv(ev, "REENGAGE");
        } else {
            Self::log(
                ev,
                format!(
                    "ENGAGE type={} soc={} vbat={} ibat={} cap={} sp={} cv={} target={}{}",
                    proto.chgtype(), self.batt.ui_soc, self.batt.vbat_mv, self.batt.ibat_ma,
                    eff_cap, self.eff.setpoint, u8::from(cv_stage.is_cv_only()), init_tgt.0,
                    if self.session.ovp_cap_ma.is_some() { " (ovp_derated)" } else { "" }
                ),
            );
        }
        None
    }

    fn step_active(&mut self, obs: &TickObs, tb: TempBounds, mut ev: Vec<TickEvent>) -> TickOutput {
        let now = obs.now_ms;
        let v_high = self.v_high_ok();
        let ibat_ibus = self.ibat_ibus();
        let eff_cap = self.effective_cap_ma();
        let bright_cap = self.bright_cap_for_screen(obs.screen_on);
        self.bright_fcc_active = bright_cap.is_some();

        let kernel_safety = {
            let a = self.active_mut().expect("active");
            for line in a.safety_shadow.observe(a.proto.chgtype(), &obs.kernel_safety, a.target) {
                Self::log(&mut ev, line);
            }
            Self::effective_kernel_safety(a.proto, obs)
        };

        self.update_cv_stage(&mut ev, false);

        // Active housekeeping & UFCS/SVOOC Timer Reset check
        let (proto, cv_only, target_now, tr_reason) = {
            let ChargePhase::Active(a) = &mut self.phase else { unreachable!() };
            if self.batt.vbat_mv >= self.eff.warn {
                a.pid.seen_warn_vbat = true;
            }
            if a.cv_stage.is_cv_only() && self.batt.ibat_ma <= 10 {
                a.zero_ibat_hits += 1;
                if a.zero_ibat_hits >= 10 {
                    Self::log(&mut ev, format!("CV_ZERO ibat={} vbat={} target={}", self.batt.ibat_ma, self.batt.vbat_mv, a.target.0));
                    a.zero_ibat_hits = 0;
                }
            } else {
                a.zero_ibat_hits = 0;
            }
            let supports_tr = a.proto.supports_timer_reset();
            if supports_tr && !self.batt.discharging && v_high {
                a.peak_tracker.observe(ibat_ibus, now);
            }
            let hw_fault_active = (a.proto == FastProto::Svooc
                && obs.svooc_stat.as_ref().is_some_and(|s| s.cp_fault > 0))
                || obs
                    .kernel_safety
                    .vote
                    .as_ref()
                    .is_some_and(|v| v.voter != "CABLE_MAX_VOTER");
            let vphy_gate_ok = a.proto != FastProto::Svooc
                || obs.svooc_stat.is_some_and(|s| s.vphy_warm_act)
                || self.batt.batt_temp < 430;
            let tr_latched = self.session.is_tr_latched(a.proto);
            let mut tr = None;
            let tr_ok = self.cfg.timer_reset_enable == 1
                && supports_tr
                && !tr_latched
                && !hw_fault_active
                && vphy_gate_ok
                && !a.cv_stage.is_cv_only()
                && !self.batt.discharging
                && v_high
                && self.batt.vbat_mv <= self.eff.setpoint - self.cfg.timer_reset_vbat_margin
                && self.batt.ui_soc < self.cfg.timer_reset_soc
                && self.session.timer_reset_count < self.cfg.timer_reset_max
                && self.batt.batt_temp < tb.engage_max.0 - 20
                && (self.session.thermal.drop_ms == 0 || now.saturating_sub(self.session.thermal.drop_ms) >= 30_000);
            let elapsed = now.saturating_sub(a.last_timer_reset_ms);
            let min_ms = ((self.cfg.timer_reset_interval as u64) * 850).max(30_000);
            if tr_ok && elapsed >= 10_800_000 {
                tr = Some("timeout180m");
            } else if a.tr_throttle.step(TrThrottleObs {
                now_ms: now,
                eligible: tr_ok && elapsed >= min_ms,
                v_high,
                discharging: self.batt.discharging,
                cap: BusMa(eff_cap),
                target: a.target,
                ceiling: a.ceiling,
                peak_ibus: a.peak_tracker.peak_ibus,
                cur_ibus: ibat_ibus,
            }) {
                tr = Some("adapter_throttle");
            }
            if v_high {
                a.saw_high_v = true;
            }
            (a.proto, a.cv_stage.is_cv_only(), a.target, tr)
        };
        if let Some(reason) = tr_reason {
            ev.push(TickEvent::TimerReset(reason));
            return self.finish_tick(obs, ev, 0, false);
        }

        // Thermal ceiling, read-only T_FG soft-derate guard & HARD_RED check
        let ceiling = self.run_thermal(now);
        let tfg_protect = self.step_tfg_guard(obs, &mut ev, eff_cap, self.cfg.derate_floor_ma);
        let eff_thermal_ceil = match tfg_protect {
            Some(tc) => BusMa(ceiling.0.min(tc.0)),
            None => ceiling,
        };
        if let Some(a) = self.active_mut() {
            a.ceiling = eff_thermal_ceil;
        }
        if self.batt.vbat_mv >= self.eff.hard_red {
            return self.step_overvolt(obs, ev, ibat_ibus, kernel_safety, tfg_protect, true);
        }
        if let ChargePhase::Active(a) = &mut self.phase {
            if a.pid.freeze_raise && self.batt.vbat_mv < self.eff.warn {
                a.pid.freeze_raise = false;
                Self::log(&mut ev, format!("unfreeze raise, vbat={}", self.batt.vbat_mv));
            }
        }

        // Debounced BUS_DROP (>= 3500ms at 5V)
        if let Some(out) = self.try_bus_drop(obs, proto, cv_only, target_now, &mut ev) {
            return out;
        }

        // Full-charge termination
        let term = {
            let ChargePhase::Active(a) = &mut self.phase else { unreachable!() };
            a.full_term.step(
                &self.cfg,
                &self.eff,
                FullTermSample {
                    cv_only,
                    ui_soc: self.batt.ui_soc,
                    discharging: self.batt.discharging,
                    vbat: CellMv(self.batt.vbat_mv),
                    ibat_ibus,
                    now_ms: now,
                },
            )
        };
        match term {
            FullTermOutcome::Primary => {
                Self::log(&mut ev, format!("TERMINATE soc={} ibat={} ibat_ibus={} term_curr={} -> release to stock", self.batt.ui_soc, self.batt.ibat_ma, ibat_ibus.0, self.cfg.term_curr));
                self.enter_phase(ChargePhase::Hold(HoldState::DoneFull), false);
                return self.finish_tick(obs, ev, 0, false);
            }
            FullTermOutcome::TailFallback { duration_ms } => {
                Self::log(&mut ev, format!("TERMINATE_TAIL soc={} vbat={} ibat_ibus={} dur={}ms -> gentle handover to stock buck", self.batt.ui_soc, self.batt.vbat_mv, ibat_ibus.0, duration_ms));
                self.enter_phase(ChargePhase::Hold(HoldState::DoneFull), false);
                return self.finish_tick(obs, ev, 0, false);
            }
            FullTermOutcome::None => {}
        }

        // Pre-clamp `a.target` against Stage B upper bounds before `EMERG` / Stage A so overvolt
        // cutback and PID step start from the active safety/thermal ceiling rather than a stale peak.
        let mut bound = ceiling;
        let mut bound_voter = VoteSource::Thermal;
        if let Some(bc) = bright_cap.filter(|bc| bc.0 <= bound.0) {
            bound = bc;
            bound_voter = VoteSource::BrightCap;
        }
        if let Some(tc) = tfg_protect.filter(|tc| tc.0 <= bound.0) {
            bound = tc;
            bound_voter = VoteSource::TfgProtect;
        }
        if let Some(ks) = kernel_safety.filter(|ks| ks.0 <= bound.0) {
            bound = ks;
            bound_voter = VoteSource::KernelSafety;
        }
        if self.active().expect("active").target.0 > bound.0 {
            if let Some(a) = self.active_mut() {
                a.target = bound;
            }
            self.note_win_voter(&mut ev, bound_voter, bound, true);
            if bound_voter == VoteSource::Thermal {
                Self::log(
                    &mut ev,
                    format!(
                        "THERMAL t={} pred={} tgt={} ith={} ceiling={} target={}",
                        self.batt.batt_temp, self.session.thermal.pred, self.effective_thermal_target(),
                        self.session.thermal.ith_cur, ceiling.0, bound.0
                    ),
                );
            }
        }

        // EMERG over-volt_max step-down
        let dt_ms = {
            let a = self.active_mut().expect("active");
            let dt = now.saturating_sub(a.pid.last_ms).max(1) as i64;
            a.pid.last_ms = now;
            dt
        };
        if self.batt.vbat_mv > self.eff.volt_max {
            return self.step_overvolt(obs, ev, ibat_ibus, kernel_safety, tfg_protect, false);
        }

        // Universal 11V open-circuit spike collapse & CP VBUS headroom protection
        let ctx = ActiveTickCtx {
            proto,
            v_high,
            cv_only,
            eff_cap,
            ibat_ibus,
            ceiling,
            tfg_protect,
            kernel_safety,
        };
        if let Some(out) = self.try_cp_protection(obs, &ctx, &mut ev) {
            return out;
        }
        let (vbus_warn, _) = cp_vbus_headroom_bounds();

        // Stage A PID / PPS envelope + Stage B Min-Vote arbitration
        let (error, cool_mode, series, vbat) = (
            self.eff.setpoint - self.batt.vbat_mv,
            self.batt.batt_temp < COOL_TEMP_MAX_01C,
            self.policy.cell_series,
            CellMv(self.batt.vbat_mv),
        );
        let (out, pre_target, new_ir, new_hr, r_mohm, dv, di, di_ibus, integral, trip_armed) = {
            let ChargePhase::Active(a) = &mut self.phase else { unreachable!() };
            let (was_ir, was_hr, pre_target) =
                (a.pid.ir_drop_hold, a.pid.dcir.high_r_mode, a.target.0);
            a.pid.observe_dynamics(&self.eff, &a.gauge, series, vbat, v_high, self.batt.led_on);
            let pps_env = compute_pps_envelope(PpsEnvInput {
                eff: &self.eff,
                gauge: &a.gauge,
                proto,
                series,
                vbat,
                ibat_ibus,
                soc: self.batt.ui_soc,
                discharging: self.batt.discharging,
                v_high_ok: v_high,
                ctx: PpsEnvContext {
                    led_on: self.batt.led_on,
                    cool_mode,
                    high_r_mode: a.pid.dcir.high_r_mode,
                    ir_drop_hold: a.pid.ir_drop_hold,
                    target_current: a.target.0,
                    pre_warn_margin_mv: a.pid.dcir.pps_pre_warn_margin_mv(cool_mode),
                },
            });
            let out = a.pid.step(&RegInput {
                cfg: &self.cfg,
                eff: &self.eff,
                gauge: &a.gauge,
                proto,
                series,
                vbat,
                vbus_mv: self.batt.wired_vbus_mv,
                ibat_ibus,
                soc: self.batt.ui_soc,
                discharging: self.batt.discharging,
                v_high_ok: v_high,
                cv_only,
                cap: BusMa(eff_cap),
                tfg_protect,
                thermal_ceil: ceiling,
                bright_cap,
                pps_env,
                kernel_safety,
                dt_ms,
                target: a.target,
                last_written: a.last_written,
                cool_mode,
            });
            a.target = out.target_current;
            (
                out,
                pre_target,
                !was_ir && a.pid.ir_drop_hold,
                !was_hr && a.pid.dcir.high_r_mode,
                a.pid.dcir.last_r_mohm,
                a.gauge.dv_mv,
                a.gauge.di_ma,
                a.gauge.effective_di_ibus(series, v_high),
                a.pid.integral,
                a.pid.hw_trip.is_armed(),
            )
        };

        if new_ir {
            Self::log(&mut ev, format!("IR_DROP_HOLD vbat={} dv={} ibat={} di_ibus={} vbus={} -> coarse paused until >= {}", self.batt.vbat_mv, dv, self.batt.ibat_ma, di_ibus, self.batt.wired_vbus_mv, self.eff.warn));
        }
        if new_hr {
            Self::log(&mut ev, format!("HIGH_R_MODE r_mohm={} vbat={} dv={} di_cell={} temp={} -> conservative ramp & early PPS buffer", r_mohm, self.batt.vbat_mv, dv, di, self.batt.batt_temp));
            self.csv(&mut ev, "HIGH_R_MODE");
        }
        if out.pps_floor_relief {
            Self::log(
                &mut ev,
                format!(
                    "PPS_FLOOR_RELIEF vbat={} vbus={} ibat_ibus={} target={} -> {}mA (deadband align)",
                    self.batt.vbat_mv,
                    self.batt.wired_vbus_mv,
                    ibat_ibus.0,
                    pre_target,
                    out.target_current.0
                ),
            );
        }
        self.note_win_voter(&mut ev, out.win_voter, out.target_current, out.should_write);
        self.csv(&mut ev, &format!("adj={} err={} int={}", out.adjust, error, integral));

        self.step_svooc_tr_verify(now, &ctx, &mut ev);

        let mut sleep_ms = proto.cv_poll_ms(self.batt.vbat_mv, &self.eff);
        if trip_armed
            || (v_high
                && !self.batt.discharging
                && ibat_ibus.0 >= 500
                && is_cp_vbus_in_11v_band(self.batt.wired_vbus_mv)
                && self.batt.wired_vbus_mv >= vbus_warn - CP_VBUS_FAST_POLL_MARGIN_MV)
        {
            sleep_ms = sleep_ms.min(500);
        }
        self.finish_tick(obs, ev, sleep_ms, out.force_write)
    }

    /// Stage 4 post-`VOOC_DISABLE` verification: runs AFTER all protection cuts & `pid.step()`
    /// so same-tick `CP_HEADROOM`/`HW_TRIP`/`EMERG`/`HARD_RED` and PID raise limiters cannot falsely latch.
    fn step_svooc_tr_verify(&mut self, now: u64, ctx: &ActiveTickCtx, ev: &mut Vec<TickEvent>) {
        if ctx.proto != FastProto::Svooc {
            return;
        }
        let Some(mut v) = self.session.svooc_tr_verify.take() else {
            return;
        };
        let req = v.req_ibus_ma();
        let eff_thermal_ceil = match ctx.tfg_protect {
            Some(tc) => BusMa(ctx.ceiling.0.min(tc.0)),
            None => ctx.ceiling,
        };
        let (vbus_warn, _) = cp_vbus_headroom_bounds();
        let (cur_tgt, ratchet_cap_ma, freeze_raise, ir_drop_hold, trip_armed) = self
            .active()
            .map(|a| {
                (
                    a.target.0,
                    a.pid.ratchet.cap.map(|c| c.0),
                    a.pid.freeze_raise,
                    a.pid.ir_drop_hold,
                    a.pid.hw_trip.is_armed(),
                )
            })
            .unwrap_or((0, None, false, false, false));
        let vbus_hold_raise = trip_armed
            || (ctx.v_high
                && !self.batt.discharging
                && ctx.ibat_ibus.0 >= 500
                && is_cp_vbus_in_11v_band(self.batt.wired_vbus_mv)
                && self.batt.wired_vbus_mv >= vbus_warn);
        let raise_limited_below_req = cur_tgt < req
            && (freeze_raise
                || ir_drop_hold
                || vbus_hold_raise
                || self.batt.vbat_mv >= self.eff.warn);
        let own_limited = !ctx.v_high
            || self.batt.discharging
            || ctx.cv_only
            || self.batt.vbat_mv >= self.eff.stop
            || ctx.eff_cap < req
            || eff_thermal_ceil.0 < req
            || ratchet_cap_ma.is_some_and(|c| c < req)
            || ctx.kernel_safety.is_some_and(|k| k.0 < req)
            || ctx.tfg_protect.is_some_and(|t| t.0 < req)
            || raise_limited_below_req;
        match v.step(now, ctx.ibat_ibus, own_limited) {
            SvoocTrVerifyOutcome::Pending => self.session.svooc_tr_verify = Some(v),
            SvoocTrVerifyOutcome::Passed => {
                Self::log(
                    ev,
                    format!(
                        "SVOOC_TR_VERIFY ok ibus={} req>={}mA (60s sustained)",
                        ctx.ibat_ibus.0, req
                    ),
                );
            }
            SvoocTrVerifyOutcome::Cancelled => {
                Self::log(
                    ev,
                    format!(
                        "SVOOC_TR_VERIFY cancelled (own_limit) ibus={} tgt={} ceil={} cap={} ratchet={} vbat={} warn={} stop={} fr={} ir={} vh={} cv={}",
                        ctx.ibat_ibus.0,
                        cur_tgt,
                        eff_thermal_ceil.0,
                        ctx.eff_cap,
                        ratchet_cap_ma.unwrap_or(-1),
                        self.batt.vbat_mv,
                        self.eff.warn,
                        self.eff.stop,
                        u8::from(freeze_raise),
                        u8::from(ir_drop_hold),
                        u8::from(vbus_hold_raise),
                        u8::from(ctx.cv_only)
                    ),
                );
            }
            SvoocTrVerifyOutcome::LatchFailed(why) => {
                self.session.latch_tr(FastProto::Svooc);
                Self::log(
                    ev,
                    format!(
                        "SVOOC_TR_LATCH reason={} ibus={} req>={}mA",
                        why, ctx.ibat_ibus.0, req
                    ),
                );
                self.csv(ev, "SVOOC_TR_LATCH");
            }
        }
    }

    fn try_bus_drop(
        &mut self,
        obs: &TickObs,
        proto: FastProto,
        cv_only: bool,
        target_now: BusMa,
        ev: &mut Vec<TickEvent>,
    ) -> Option<TickOutput> {
        let now = obs.now_ms;
        let drop_now = {
            let ChargePhase::Active(a) = &mut self.phase else { unreachable!() };
            if a.renegotiate_until_ms == 0 || now >= a.renegotiate_until_ms {
                a.renegotiate_until_ms = 0;
                let check = (!cv_only && target_now.0 > 1200) || (cv_only && target_now.0 > 2000);
                if check && proto.is_bus_drop_vbus(self.batt.wired_vbus_mv, a.saw_high_v) {
                    if a.drop_lo_since_ms == 0 {
                        a.drop_lo_since_ms = now;
                        false
                    } else {
                        now.saturating_sub(a.drop_lo_since_ms) >= 3500
                    }
                } else {
                    a.drop_lo_since_ms = 0;
                    false
                }
            } else {
                a.drop_lo_since_ms = 0;
                if a.gate_log_ms == 0 || now.saturating_sub(a.gate_log_ms) >= 60_000 {
                    a.gate_log_ms = now;
                    Self::log(
                        ev,
                        format!(
                            "DROP_GATE closed now={} until={} vbus={}",
                            now, a.renegotiate_until_ms, self.batt.wired_vbus_mv
                        ),
                    );
                }
                false
            }
        };
        if !drop_now || self.session.dropped_to_5v {
            return None;
        }
        if let Some(a) = self.active() {
            if a.pid.ratchet.episodes > 0 {
                if let Some(sc) = a.pid.ratchet.cap {
                    self.session.ovp_cap_ma = Some(
                        self.session
                            .ovp_cap_ma
                            .map_or(sc, |prev| BusMa(prev.0.min(sc.0))),
                    );
                }
            }
        }
        self.session.drop_count += 1;
        self.session.last_drop_ms = now;
        self.session.drop_soc_ref = self.batt.ui_soc;
        self.session.drop_temp_ref = self.batt.batt_temp;
        Self::log(
            ev,
            format!(
                "BUS_DROP high->5V at type={} soc={} temp={} vbus={} count={} -> RELEASE_ALL(keep_thermal)",
                proto.chgtype(),
                self.batt.ui_soc,
                self.batt.batt_temp,
                self.batt.wired_vbus_mv,
                self.session.drop_count
            ),
        );
        self.csv(ev, "BUS_DROP");
        self.enter_phase(ChargePhase::Idle, true);
        Some(self.finish_tick(obs, std::mem::take(ev), 2000, false))
    }

    fn try_cp_protection(
        &mut self,
        obs: &TickObs,
        ctx: &ActiveTickCtx,
        ev: &mut Vec<TickEvent>,
    ) -> Option<TickOutput> {
        let now = obs.now_ms;
        let hw_trip_ev = {
            let ChargePhase::Active(a) = &mut self.phase else { unreachable!() };
            if a.renegotiate_until_ms == 0 {
                a.pid.hw_trip.observe(HwTripObs {
                    vbus_mv: self.batt.wired_vbus_mv,
                    vbat_mv: self.batt.vbat_mv,
                    ibat_ibus: ctx.ibat_ibus,
                    discharging: self.batt.discharging,
                    v_high_ok: ctx.v_high,
                    saw_high_v: a.saw_high_v,
                    now_ms: now,
                })
            } else {
                None
            }
        };
        if let Some(trip) = hw_trip_ev {
            let target_cur = self.active().expect("active").target;
            let base = if target_cur.0 > 0 {
                trip.pre_ibus.0.min(target_cur.0)
            } else {
                trip.pre_ibus.0
            };
            let min_keep = self
                .cfg
                .derate_floor_ma
                .clamp(300, ctx.eff_cap.max(300))
                .max(500)
                .min(ctx.eff_cap.max(300));
            let raw_cut = (base * HW_TRIP_DERATE_PCT / 100).max(min_keep);
            return Some(self.commit_cut_decision(
                obs,
                std::mem::take(ev),
                CutRequest {
                    kind: CutKind::HwTrip,
                    cand: StageACandidate {
                        kind: CandidateKind::OverVoltCut,
                        target: BusMa(raw_cut.max(300)),
                        adjust: -1,
                        wants_write: true,
                        force_write: true,
                    },
                    eff_cap: ctx.eff_cap,
                    ceiling: ctx.ceiling,
                    tfg_protect: ctx.tfg_protect,
                    kernel_safety: ctx.kernel_safety,
                    cv_only: ctx.cv_only,
                    csv_tag: "HW_TRIP",
                    log_prefix: format!(
                        "HW_TRIP_DERATE pre_ibus={}mA pre_vbus={}mV spike_vbus={}mV",
                        trip.pre_ibus.0, trip.pre_vbus_mv, trip.spike_vbus_mv
                    ),
                },
            ));
        }

        let (_, vbus_soft_max) = cp_vbus_headroom_bounds();
        if ctx.v_high
            && !self.batt.discharging
            && ctx.ibat_ibus.0 >= 500
            && is_cp_vbus_in_11v_band(self.batt.wired_vbus_mv)
            && self.batt.wired_vbus_mv >= vbus_soft_max
        {
            let (cooldown_ok, target_cur) = {
                let a = self.active().expect("active");
                (
                    now.saturating_sub(a.pid.last_vbus_cut_ms) >= CP_VBUS_CUT_MIN_INTERVAL_MS,
                    a.target,
                )
            };
            if cooldown_ok {
                let base = ctx.ibat_ibus.0.min(target_cur.0).max(300);
                let min_step = match ctx.proto {
                    FastProto::Ufcs => 50,
                    FastProto::Svooc | FastProto::Pps => 100,
                };
                let min_keep = self
                    .cfg
                    .derate_floor_ma
                    .clamp(300, ctx.eff_cap.max(300))
                    .max(500)
                    .min(ctx.eff_cap.max(300));
                let raw_cut = (base * (100 - CP_VBUS_CUT_PCT) / 100)
                    .min(base - min_step)
                    .max(min_keep);
                return Some(self.commit_cut_decision(
                    obs,
                    std::mem::take(ev),
                    CutRequest {
                        kind: CutKind::CpHeadroom,
                        cand: StageACandidate {
                            kind: CandidateKind::OverVoltCut,
                            target: BusMa(raw_cut.max(300)),
                            adjust: -1,
                            wants_write: true,
                            force_write: true,
                        },
                        eff_cap: ctx.eff_cap,
                        ceiling: ctx.ceiling,
                        tfg_protect: ctx.tfg_protect,
                        kernel_safety: ctx.kernel_safety,
                        cv_only: ctx.cv_only,
                        csv_tag: "CP_HEADROOM",
                        log_prefix: format!(
                            "CP_HEADROOM vbus={} >= {} vbat={} ibat={}",
                            self.batt.wired_vbus_mv,
                            vbus_soft_max,
                            self.batt.vbat_mv,
                            self.batt.ibat_ma
                        ),
                    },
                ));
            }
        }
        None
    }

    /// Unified Stage-B arbitration, `SoftRatchet` latch & logging pipeline for all emergency/protection cuts
    /// (`EMERG`, `HARD_RED`, `HW_TRIP_DERATE`, `CP_HEADROOM`).
    fn commit_cut_decision(
        &mut self,
        obs: &TickObs,
        mut ev: Vec<TickEvent>,
        req: CutRequest,
    ) -> TickOutput {
        let now = obs.now_ms;
        let last_wr = self.active().expect("active").last_written;
        let dec = TwoStageArbiter::arbitrate(
            req.cand,
            StageBVotes {
                cap: Some(BusMa(req.eff_cap.max(300))),
                tfg_protect: req.tfg_protect,
                thermal: Some(BusMa(req.ceiling.0.max(300))),
                bright_cap: self.bright_cap_for_screen(obs.screen_on),
                pps_env: None,
                kernel_safety: req.kernel_safety,
            },
            last_wr,
        );
        let new_tgt = if dec.win_voter == VoteSource::KernelSafety {
            BusMa(dec.target.0.max(0))
        } else if matches!(req.kind, CutKind::Emerg { .. }) {
            BusMa(dec.target.0.max(300))
        } else {
            BusMa(dec.target.0.max(300).min(req.eff_cap.max(300)))
        };
        let perm_cv = req.cv_only && self.batt.ui_soc >= self.cfg.soc_cv_only;
        let (locked_now, episodes, locked, soft_cap) = {
            let a = self.active_mut().expect("active");
            a.target = new_tgt;
            let l = match req.kind {
                CutKind::Emerg { .. } => {
                    a.pid.latch_overvolt_soft_cap(new_tgt, perm_cv);
                    false
                }
                CutKind::HardRed => a.pid.latch_hard_red_soft_cap(new_tgt, perm_cv, now),
                CutKind::HwTrip => {
                    a.pid.ir_drop_hold = true;
                    a.pid.seen_warn_vbat = true;
                    a.pid.latch_hard_red_soft_cap(new_tgt, perm_cv, now)
                }
                CutKind::CpHeadroom => {
                    a.pid.last_vbus_cut_ms = now;
                    a.pid.integral = 0;
                    a.pid.pps_floor.clear();
                    a.pid.ratchet.latch_emerg(new_tgt, perm_cv);
                    false
                }
            };
            (
                l,
                a.pid.ratchet.episodes,
                a.pid.ratchet.locked,
                a.pid.ratchet.cap.map_or(new_tgt.0, |c| c.0),
            )
        };
        if locked_now && matches!(req.kind, CutKind::HwTrip) {
            let cap_lock = BusMa(soft_cap);
            self.session.ovp_cap_ma = Some(
                self.session
                    .ovp_cap_ma
                    .map_or(cap_lock, |p| BusMa(p.0.min(cap_lock.0))),
            );
            self.session.conservative_cell = true;
        }
        // Cancel Stage 4 SVOOC TR verifier immediately on any own emergency/protection cut.
        if self.active().is_some_and(|a| a.proto == FastProto::Svooc) {
            if let Some(v) = self.session.svooc_tr_verify.take() {
                Self::log(
                    &mut ev,
                    format!(
                        "SVOOC_TR_VERIFY cancelled (cut={} tgt={} req>={}mA)",
                        req.csv_tag,
                        new_tgt.0,
                        v.req_ibus_ma()
                    ),
                );
            }
        }
        self.note_win_voter(&mut ev, dec.win_voter, new_tgt, true);
        let log_line = match req.kind {
            CutKind::Emerg { exceed_mv, step_pct } => format!(
                "{} exceed={} mV step={} percent -> {} win={}",
                req.log_prefix, exceed_mv, step_pct, new_tgt.0, dec.win_voter.as_str()
            ),
            CutKind::HardRed => format!(
                "{} -> target={} win={} ep={} lock={} (raise frozen)",
                req.log_prefix, new_tgt.0, dec.win_voter.as_str(), episodes, u8::from(locked)
            ),
            CutKind::HwTrip => format!(
                "{} -> target={}mA win={} ep={} lock={}",
                req.log_prefix, new_tgt.0, dec.win_voter.as_str(), episodes, u8::from(locked)
            ),
            CutKind::CpHeadroom => format!(
                "{} -> target={}mA win={}",
                req.log_prefix, new_tgt.0, dec.win_voter.as_str()
            ),
        };
        Self::log(&mut ev, log_line);
        self.csv(&mut ev, req.csv_tag);
        if locked_now {
            let via = if matches!(req.kind, CutKind::HwTrip) {
                format!(" (via {})", req.csv_tag)
            } else {
                String::new()
            };
            Self::log(
                &mut ev,
                format!(
                    "SOFT_CAP_LOCKED cap={}mA episodes={}{} -> hold platform until unplug/proto_switch",
                    soft_cap, episodes, via
                ),
            );
            self.csv(&mut ev, "SOFT_CAP_LOCK");
        }
        self.finish_tick(obs, ev, 500, true)
    }

    /// AP-side thermal-ceiling, T_FG soft-derate & 49.5°C warm assist for Qualcomm ADSP SVOOC flagships.
    /// Leaves ADSP firmware's internal battery voltage curve & full-charge termination untouched;
    /// drives `VOOC_CURR` via `ThermalState` + `TfgGuardState` (with anti-windup anchored near live
    /// `ibat_ibus` and non-increasing ratchet protection at `SOC >= 76%`), sets `COOL_DOWN=0`, enables
    /// `svooc_warm_hook` (49.5°C) + gated `shell_back` injection, and releases cleanly to stock at
    /// `>= 49.5°C`, 5V drop, or `KernelSafety` hard-stop.
    fn step_adsp_vooc_assist(
        &mut self,
        obs: &TickObs,
        mut ev: Vec<TickEvent>,
    ) -> TickOutput {
        let now = obs.now_ms;
        let temp = self.batt.batt_temp;

        // V3.3.0 4G（N11）：首拍已达 FAILSAFE 过压线或会话熔断锁存时禁止进入辅助相位。
        if self.batt.vbat_mv >= self.cfg.failsafe || self.is_failsafe_blocked() {
            if self.is_adsp_assist() {
                Self::log(
                    &mut ev,
                    format!(
                        "ADSP_VOOC_ASSIST release (failsafe vbat={} failsafe={})",
                        self.batt.vbat_mv, self.cfg.failsafe
                    ),
                );
                self.enter_phase(ChargePhase::Idle, false);
            }
            return self.finish_tick(obs, ev, 1000, false);
        }

        if !self.v_high_ok() || !self.cap_valid || self.cap_current < 500 {
            if self.is_adsp_assist() {
                Self::log(
                    &mut ev,
                    format!(
                        "ADSP_VOOC_ASSIST release (vbus={} cap_valid={} cap={})",
                        self.batt.wired_vbus_mv, self.cap_valid, self.cap_current
                    ),
                );
                self.enter_phase(ChargePhase::Idle, false);
            }
            return self.finish_tick(obs, ev, 2000, false);
        }

        let ks_limit = Self::effective_kernel_safety(FastProto::Svooc, obs);
        if ks_limit.is_some_and(|v| v.0 < 500) {
            if self.is_adsp_assist() {
                Self::log(
                    &mut ev,
                    format!(
                        "ADSP_VOOC_ASSIST safety release (VOOC_CURR safety={:?})",
                        ks_limit
                    ),
                );
                self.enter_phase(ChargePhase::Idle, false);
            }
            return self.finish_tick(obs, ev, 2000, false);
        }

        let entering = !self.is_adsp_assist();
        if entering {
            self.enter_phase(
                ChargePhase::AdspVoocAssist(Box::new(AdspAssistSession {
                    vooc_curr_ma: BusMa(0),
                    ceiling: BusMa(0),
                    safety_shadow: KernelSafetyShadowTracker::default(),
                })),
                false,
            );
            self.session.csv_tail.arm();
        }

        let cap = self.effective_cap_ma();
        let ibat_ibus = self.ibat_ibus();
        let floor = self.cfg.derate_floor_ma.clamp(500, cap);
        if !self.batt.discharging {
            self.session.thermal.anchor_headroom(
                Temp01C(temp),
                Temp01C(self.effective_thermal_target()),
                ibat_ibus,
                BusMa(floor),
                BusMa(cap),
            );
        }
        // At SOC >= 76%, stock `oplus_vooc_fastchg_work` enforces a monotonic `pre_ret_info` ratchet
        // (lower-only), so set `cv_only = true` to suppress useless upward ceiling creep.
        let thermal_ceil = self.session.thermal.step(ThermalInput {
            temp: Temp01C(temp),
            cap: BusMa(cap),
            floor: BusMa(floor),
            target: Temp01C(self.effective_thermal_target()),
            now_ms: now,
            cv_only: self.batt.ui_soc >= ADSP_VOOC_RATCHET_SOC,
            discharging: self.batt.discharging,
            v_high_ok: true,
            ibat_ibus,
            bypass_anti_windup: false,
        });
        let tfg_protect = self.step_tfg_guard(obs, &mut ev, cap, floor);
        let eff_ceil = tfg_protect.map_or(thermal_ceil, |tc| BusMa(thermal_ceil.0.min(tc.0)));
        let bright_cap = self.bright_cap_for_screen(obs.screen_on);
        self.bright_fcc_active = bright_cap.is_some();
        let mut vooc_ma = eff_ceil.0.min(cap);
        if let Some(bc) = bright_cap {
            vooc_ma = vooc_ma.min(bc.0);
        }
        if let Some(ks) = ks_limit {
            vooc_ma = vooc_ma.min(ks.0);
        }
        vooc_ma = ((vooc_ma / 100) * 100).max(500).min(cap);

        if let ChargePhase::AdspVoocAssist(adsp) = &mut self.phase {
            if !entering {
                for line in adsp.safety_shadow.observe(14, &obs.kernel_safety, BusMa(vooc_ma)) {
                    Self::log(&mut ev, line);
                }
            }
            adsp.vooc_curr_ma = BusMa(vooc_ma);
            adsp.ceiling = eff_ceil;
        }
        if entering {
            Self::log(
                &mut ev,
                format!(
                    "ADSP_VOOC_ASSIST on temp={} tgt={} soc={} cap={} vooc_curr={}mA",
                    temp, self.effective_thermal_target(), self.batt.ui_soc, cap, vooc_ma
                ),
            );
        }
        self.csv(&mut ev, &format!("adsp_assist ceil={}", eff_ceil.0));
        self.finish_tick(obs, ev, 1000, false)
    }

    /// 固定档 PD 提速：仅在相位内退相时打日志（避免空闲拍刷屏）。
    fn pd_boost_exit(&mut self, ev: &mut Vec<TickEvent>, reason: &str) {
        self.pd_boost_exit_opts(ev, reason, false);
    }

    fn pd_boost_exit_opts(
        &mut self,
        ev: &mut Vec<TickEvent>,
        reason: &str,
        preserve_thermal: bool,
    ) {
        if self.is_pd_boost() {
            Self::log(ev, format!("PD_BOOST_EXIT reason={}", reason));
            if preserve_thermal {
                self.phase = ChargePhase::Idle;
                self.write_fail = false;
                self.last_chgtype = 0;
                self.bright_fcc_active = false;
                self.session.svooc_tr_verify = None;
            } else {
                self.enter_phase(ChargePhase::Idle, false);
            }
        }
    }

    /// V3.3.0 4G（N13/N14）：固定档 PD 让渡（边沿日志，避免空闲拍刷屏）。
    /// 在相内时立即退相；不在相内时仅当让渡原因变化才打一条 `PD_BOOST_YIELD`。
    fn pd_boost_yield(&mut self, ev: &mut Vec<TickEvent>, reason: &'static str, detail: &str) {
        let changed = self.last_pd_yield_reason != reason;
        let preserve_thermal = reason == "user_target_below_pd_min";
        if self.is_pd_boost() {
            Self::log(ev, format!("PD_BOOST_YIELD reason={} {}", reason, detail));
            self.pd_boost_exit_opts(ev, reason, preserve_thermal);
        } else if changed {
            Self::log(ev, format!("PD_BOOST_YIELD reason={} {}", reason, detail));
        }
        self.last_pd_yield_reason = reason;
    }

    /// 用户策略目标（温控/亮屏/夜间/前台）+ 配置值，不含原厂 B 类安全票钳制。
    /// 返回 `(fcc, icl, thermal_ceil_cell)`，均为电池端 / 逻辑目标 mA。
    /// `fcc = min(cfg, 温控PI, 亮屏/息屏, 夜间, 前台)`；温控项已由 `ThermalState` 钳在
    /// `[max(DERATE_FLOOR_MA, PD_BOOST_FCC_MIN_MA), cfg]` 对应总线域，其余策略上限是硬上限（允许低于 floor）。
    fn compute_pd_boost_user_targets(
        &mut self,
        screen_on: bool,
        now_ms: u64,
    ) -> (i64, i64, i64) {
        let series = self.policy.cell_series;
        let v_high = self.v_high_ok();
        let cfg_fcc = self
            .cfg
            .pd_wired_fcc_ma
            .clamp(PD_BOOST_FCC_MIN_MA, PD_BOOST_FCC_MAX_MA);
        let cfg_icl = self
            .cfg
            .pd_wired_icl_ma
            .clamp(PD_BOOST_ICL_MIN_MA, PD_BOOST_ICL_MAX_MA);

        // 1) 速度型 PI 温控闭环（与 Active 共用 ThermalState / THERMAL_TARGET / ENGAGE_MAX_TEMP）
        // V3.6.0 MHT-P1-06：统一按拓扑将 floor_bus 钳在 PD_BOOST_FCC_MIN_MA 对应总线值以上，
        // 根治 2S 默认 floor=910<1000 退相清 PI 锯齿震荡与 1S 未折算 floor>=1100 锁死。
        let fcc_cap_bus = series.cell_to_bus(CellMa(cfg_fcc), v_high);
        let cfg_floor_bus = series
            .cell_to_bus(CellMa(self.cfg.derate_floor_ma), v_high)
            .0;
        let pd_min_bus = match (series, v_high) {
            (CellSeries::S1, true) => (PD_BOOST_FCC_MIN_MA + 1) / 2,
            _ => PD_BOOST_FCC_MIN_MA,
        };
        let floor_bus = BusMa(cfg_floor_bus.max(pd_min_bus).min(fcc_cap_bus.0));
        let ceil_bus = self.session.thermal.step(ThermalInput {
            temp: Temp01C(self.batt.batt_temp),
            cap: fcc_cap_bus,
            floor: floor_bus,
            target: Temp01C(self.effective_thermal_target()),
            now_ms,
            cv_only: false,
            discharging: self.batt.discharging,
            v_high_ok: v_high,
            ibat_ibus: self.ibat_ibus(),
            bypass_anti_windup: false,
        });
        let thermal_ceil_cell = pd_bus_to_cell_ma(series, v_high, ceil_bus.0);

        // 2) 亮屏/息屏软上限；3) 夜间附加封顶；4) 前台应用联动封顶
        let bright_cell = self
            .bright_cap_for_screen(screen_on)
            .map(|c| pd_bus_to_cell_ma(series, v_high, c.0));
        let night_cell = if self.session.night_active && self.cfg.night_cap_max > 0 {
            Some(pd_bus_to_cell_ma(series, v_high, self.cfg.night_cap_max))
        } else {
            None
        };
        let app_cell = self
            .session
            .app_charge
            .curr_cap
            .map(|c| pd_bus_to_cell_ma(series, v_high, c));

        let mut fcc = cfg_fcc.min(thermal_ceil_cell);
        if let Some(c) = bright_cell {
            fcc = fcc.min(c);
        }
        if let Some(c) = night_cell {
            fcc = fcc.min(c);
        }
        if let Some(c) = app_cell {
            fcc = fcc.min(c);
        }
        let fcc = fcc.min(cfg_fcc);

        // 5) ICL：默认取配置值；仅当 FCC 被压到配置值以下（严重降流）时按功率等效协同下调。
        let mut icl = cfg_icl;
        if fcc < cfg_fcc {
            let pack_mv = series.as_u8() as i64 * self.batt.vbat_mv;
            let icl_equiv = if self.batt.wired_vbus_mv > 0 {
                fcc * pack_mv * 10 / (self.batt.wired_vbus_mv * 9)
            } else {
                cfg_icl
            };
            icl = icl.min(icl_equiv.max(PD_BOOST_ICL_MIN_MA));
        }
        let icl = icl.clamp(PD_BOOST_ICL_MIN_MA.min(cfg_icl), cfg_icl);
        (fcc, icl, thermal_ceil_cell)
    }

    /// 固定档 PD(6) 9V 提速：仅写 `WIRED_ICL` / `WIRED_FCC`，绝不触碰其他节点与 `.ko` 钩子。
    fn step_pd_wired_boost(&mut self, obs: &TickObs, mut ev: Vec<TickEvent>) -> TickOutput {
        let now = obs.now_ms;
        let in_phase = self.is_pd_boost();

        // 0) 节点能力（fail-closed）
        if !(self.caps.has_wired_icl && self.caps.has_wired_fcc) {
            self.pd_boost_exit(&mut ev, "node_unavail");
            return self.finish_tick(obs, ev, 2000, false);
        }
        // 1) 配置总闸（热重载后首拍即退）
        if self.cfg.charge_enable != 1 || self.cfg.pd_wired_boost_enable != 1 {
            self.pd_boost_exit(&mut ev, "cfg_disabled");
            return self.finish_tick(obs, ev, 5000, false);
        }
        // 2) 协议严格限定 PD(6)
        if self.batt.charge_type != PD_BOOST_CHGTYPE {
            self.pd_boost_exit(&mut ev, "proto_switch");
            return self.finish_tick(obs, ev, 2000, false);
        }
        // 2b) V3.3.0 4G（N11/N12）：过压线/熔断锁存一律禁止进入 PdBoost。
        if self.batt.vbat_mv >= self.cfg.failsafe || self.is_failsafe_blocked() {
            self.pd_boost_exit(&mut ev, "failsafe_guard");
            return self.finish_tick(obs, ev, 1000, false);
        }
        // 3) VBUS 施密特：进入 >= 8000mV，保持 >= 7500mV
        let vbus = self.batt.wired_vbus_mv;
        let vbus_ok = if in_phase {
            vbus >= PD_BOOST_EXIT_VBUS_MV
        } else {
            vbus >= PD_BOOST_ENTER_VBUS_MV
        };
        if !vbus_ok {
            self.pd_boost_exit(&mut ev, "low_vbus");
            return self.finish_tick(obs, ev, 2000, false);
        }
        // 4) 温度兜底（step_holds 已先拦截，此处防御性复核）
        let tb = self.temp_bounds(obs.warm_stat.as_ref(), obs.svooc_stat.as_ref());
        if self.batt.batt_temp >= tb.engage_max.0 || self.batt.batt_temp < LOW_TEMP_HOLD_01C {
            self.pd_boost_exit(&mut ev, "temp_gate");
            return self.finish_tick(obs, ev, 5000, false);
        }
        // 4b) 满充让渡（fail-closed）：进入满充截止/低流尾段即释放强控，交还原厂截止。
        if self.batt.ui_soc >= PD_BOOST_FULL_SOC {
            self.pd_boost_exit(&mut ev, "full_soc");
            return self.finish_tick(obs, ev, 5000, false);
        }
        // 4c) 原厂 A 类硬阻断票（硬件故障/过温/过流/满充）立即让渡原厂。
        if let Some(voter) = obs.wired_boost_oem_gate.blocker.as_deref() {
            Self::log(
                &mut ev,
                format!("PD_BOOST_YIELD reason=oem_safety voter={}", voter),
            );
            self.pd_boost_exit(&mut ev, "oem_safety");
            return self.finish_tick(obs, ev, 2000, false);
        }
        // 4d) V3.3.0 4G（N14）：原厂 WIRED 选票不可核实 → Fail-Closed 保持原厂控制。
        if !obs.wired_boost_oem_gate.verified {
            self.pd_boost_yield(&mut ev, "oem_unverified", "oem_gate_unverified");
            return self.finish_tick(obs, ev, 2000, false);
        }
        // 5) V3.3.0 4G（N13）：原厂 B 类安全票硬件上限低于 PD 最低可控下限 → 先于 enter_phase 拒绝。
        let gate = &obs.wired_boost_oem_gate;
        if gate.icl_oem_cap_ma.is_some_and(|c| c < PD_BOOST_ICL_MIN_MA)
            || gate.fcc_oem_cap_ma.is_some_and(|c| c < PD_BOOST_FCC_MIN_MA)
        {
            self.pd_boost_yield(
                &mut ev,
                "oem_cap_low",
                &format!(
                    "icl_cap={:?} fcc_cap={:?}",
                    gate.icl_oem_cap_ma, gate.fcc_oem_cap_ma
                ),
            );
            return self.finish_tick(obs, ev, 2000, false);
        }
        // 5b) 用户策略目标（温控/亮屏/夜间/前台）低于 1000mA → 平滑让渡，不进相、不刷重复事件。
        let (fcc_u, icl_u, thermal_ceil) =
            self.compute_pd_boost_user_targets(obs.screen_on, now);
        if fcc_u < PD_BOOST_FCC_MIN_MA || icl_u < PD_BOOST_ICL_MIN_MA {
            self.pd_boost_yield(
                &mut ev,
                "user_target_below_pd_min",
                &format!("fcc_user={} icl_user={}", fcc_u, icl_u),
            );
            return self.finish_tick(obs, ev, 2000, false);
        }
        // 5c) 合并原厂上限后仍须满足下限（防御性）。
        let fcc = gate.fcc_oem_cap_ma.map_or(fcc_u, |c| fcc_u.min(c));
        let icl = gate.icl_oem_cap_ma.map_or(icl_u, |c| icl_u.min(c));
        if fcc < PD_BOOST_FCC_MIN_MA || icl < PD_BOOST_ICL_MIN_MA {
            self.pd_boost_yield(
                &mut ev,
                "oem_cap_low",
                &format!("icl={} fcc={}", icl, fcc),
            );
            return self.finish_tick(obs, ev, 2000, false);
        }
        // 6) 进入相位并回填目标（目标已在进相前算完；进相不得清空刚算出的 ThermalState）。
        if !in_phase {
            self.phase = ChargePhase::PdBoost(Box::new(PdBoostSession {
                icl_ma: 0,
                fcc_ma: 0,
                thermal_ceil_ma: 0,
            }));
            self.write_fail = false;
            self.last_chgtype = 0;
            self.session.svooc_tr_verify = None;
            self.session.dropped_to_5v = false;
            self.session.csv_tail.arm();
        }
        self.last_pd_yield_reason = "";
        if let ChargePhase::PdBoost(pd) = &mut self.phase {
            pd.icl_ma = icl;
            pd.fcc_ma = fcc;
            pd.thermal_ceil_ma = thermal_ceil;
        }
        if !in_phase {
            Self::log(
                &mut ev,
                format!(
                    "PD_BOOST on type=6 vbus={} temp={} soc={} icl={} fcc={} thermal_ceil={}",
                    vbus, self.batt.batt_temp, self.batt.ui_soc, icl, fcc, thermal_ceil
                ),
            );
        }
        self.csv(&mut ev, &format!("pd_boost icl={} fcc={}", icl, fcc));
        self.finish_tick(obs, ev, 1000, false)
    }

    fn step_overvolt(
        &mut self,
        obs: &TickObs,
        ev: Vec<TickEvent>,
        ibat_ibus: BusMa,
        kernel_safety: Option<BusMa>,
        tfg_protect: Option<BusMa>,
        is_hard_red: bool,
    ) -> TickOutput {
        let eff_cap = self.effective_cap_ma();
        let (proto, ceiling, target, last_wr, cv_only) = {
            let a = self.active().expect("active");
            (a.proto, a.ceiling, a.target, a.last_written, a.cv_stage.is_cv_only())
        };
        let exceed = self.batt.vbat_mv - self.eff.volt_max;
        let (kind, cand, csv_tag, log_prefix) = if is_hard_red {
            (
                CutKind::HardRed,
                TwoStageArbiter::build_hard_red_cut(
                    proto,
                    self.batt.discharging,
                    ibat_ibus,
                    target,
                    last_wr,
                ),
                "HARD_RED",
                format!(
                    "HARD_RED vbat={} red={} ibat={}",
                    self.batt.vbat_mv, self.eff.hard_red, self.batt.ibat_ma
                ),
            )
        } else {
            let (step_pct, cand) = TwoStageArbiter::build_emerg_cut(
                proto,
                self.batt.discharging,
                exceed,
                ibat_ibus,
                target,
                last_wr,
            );
            (
                CutKind::Emerg {
                    exceed_mv: exceed,
                    step_pct,
                },
                cand,
                "EMERG",
                format!("EMERG vbat={} vmax={}", self.batt.vbat_mv, self.eff.volt_max),
            )
        };
        self.commit_cut_decision(
            obs,
            ev,
            CutRequest {
                kind,
                cand,
                eff_cap,
                ceiling,
                tfg_protect,
                kernel_safety,
                cv_only,
                csv_tag,
                log_prefix,
            },
        )
    }
}
