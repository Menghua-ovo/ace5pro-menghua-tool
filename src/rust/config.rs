// SPDX-License-Identifier: GPL-2.0-only
// Configuration parsing, policy-driven validation/sanitization, atomic comment-preserving updates
// & unified multi-device template generation.
// Architecture inspired by mingzun09/op13-cvchg (GPL-2.0-only).

use std::collections::HashMap;
use std::fs;
#[cfg(test)]
use std::path::Path;

use crate::device::{DevicePolicy, MAX_SAFE_TEMP_01C};
use crate::sys::{
    parse_u64_strict, write_atomic, DirLock, SysEnv, PPS_CAP_MAX_LIMIT, SVOOC_CAP_MAX_LIMIT,
    UFCS_CAP_MAX_LIMIT,
};

/// `THERMAL_TARGET`（0.1°C）允许上限：与 V2.4.2 口径一致（`300..=500`）。
/// 注意：这是 PID 目标温度，不等同于高温交还门限 `ENGAGE_MAX_TEMP`
/// （后者仍由 `MAX_SAFE_TEMP_01C = 495` 钳制，见 `device.rs` / `control/thresholds.rs`）。
pub const THERMAL_TARGET_MAX_01C: i64 = 500;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfError {
    pub code: &'static str,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// 充电接管总开关（1=接管充电控流与 cvchg.ko；0=仅停用充电控流，独立功能不受影响）。
    pub charge_enable: u8,
    pub thermal_target: i64,
    pub derate_floor_ma: i64,
    pub shell_temp_inject: u8,
    pub shell_temp_inject_val: i64,
    pub bypass_force_buck: u8,
    pub engage_max_temp: i64,
    pub engage_resume_temp: i64,
    pub ufcs_enable: u8,
    pub vooc_enable: u8,
    pub pps_enable: u8,
    /// SVOOC(14) acceleration switch (default 1 = integrated; hidden conf override 0 = stock bypass):
    /// - AP VOOCPHY devices: un-stepping + 100mA CC/CV + 49.5°C WARM + thermal PI + shell inject.
    /// - Qualcomm ADSP devices: AP-side `VOOC_CURR` thermal PI (anti-windup, non-increasing at SOC>=76%)
    ///   + `T_FG` guard + `COOL_DOWN=0` + `svooc_warm_hook` 49.5°C + shell inject (preserves ADSP native voltage curve).
    pub svooc_cv_enable: u8,
    pub ufcs_cap_max: i64,
    pub pps_cap_max: i64,
    pub svooc_cap_max: i64,
    pub soc_cv_only: i64,
    pub vbat_cv_only: i64,
    pub setpoint: i64,
    pub pps_setpoint: i64,
    pub volt_max: i64,
    pub warn_zone: i64,
    pub stop_zone: i64,
    pub hard_red: i64,
    pub failsafe: i64,
    pub full_hook_enable: u8,
    pub full_hook_max_temp: i64,
    pub ladder_hook_enable: u8,
    pub ladder_mv_margin: i64,
    pub failsafe_hold_ticks: i64,
    pub failsafe_recover_mv: i64,
    pub fv_target: i64,
    pub timer_reset_enable: u8,
    pub timer_reset_interval: i64,
    pub timer_reset_soc: i64,
    pub timer_reset_max: i64,
    pub timer_reset_pulse_ms: i64,
    pub timer_reset_vbat_margin: i64,
    pub max_reengage: i64,
    pub kp: i64,
    pub ki: i64,
    pub kd: i64,
    pub term_curr: i64,
    pub ramp_coarse_ma: i64,
    pub ramp_coarse_below_pct: i64,
    pub term_soc: i64,
    pub term_count: i64,
    pub gauge_rate: i64,
    pub votable_div: i64,
    /// Optional battery series override: 0 = auto (profile/sysfs), 1 = 1S, 2 = 2S.
    pub cell_series: u8,
    // ---- 梦华独占配置键（C8，默认值对齐现网 lib/menghua_ace5pro_common.sh）----
    pub pps_5a_enable: u8,
    /// 内核免 DTBO 55W PPS（上游 Hook G）开关，默认 0（关闭）。
    pub pps_55w_ko_enable: u8,
    pub bright_screen_cap_enable: u8,
    pub bright_screen_cap_max: i64,
    pub screen_off_cap_max: i64,
    pub shutdown_enable: u8,
    pub shutdown_term_enable: u8,
    /// 旧键 `SHUTDOWN_VOLTAGE`（仅迁移读取，0 = 未设置）。
    pub shutdown_voltage: i64,
    pub gauge_shutdown_voltage: i64,
    pub gauge_term_voltage: i64,
    pub low_batt_hold_enable: u8,
    pub low_batt_hold_mode: String,
    pub touch_enable: u8,
    pub touch_rate: i64,
    pub touch_auto_switch: u8,
    /// 0 = 未设置（回落 TOUCH_RATE）。
    pub touch_rate_global: i64,
    pub media_volume_steps: i64,
    pub zram_enable: u8,
    pub zram_algo: String,
    pub zram_size_mb: i64,
    /// V3.3.0 4G（N21）：磁盘配置中旧版遗留的越界 `ZRAM_SIZE_MB` 原值（正常为 0）。
    /// 存在越界值时 `zram_enable` 被钳为 0（暂停开机自动重建，待用户确认新容量后保存清零）。
    pub zram_size_out_of_range_mb: i64,
    // ---- 亮屏/解锁自动跳板恢复超频刷新率（V3.0.1 1C，默认全部保守关闭）----
    pub display_oc_restore_enable: u8,
    pub display_oc_target_hz: i64,
    pub display_oc_step_hz: i64,
    pub display_oc_trigger: String,
    pub display_oc_delay_ms: i64,
    pub display_oc_step_gap_ms: i64,
    // ---- V3.1.0 2B：自定义停充阈值（默认关闭）----
    pub charge_limit_enable: u8,
    pub charge_limit_soc: i64,
    pub charge_limit_hyst: i64,
    pub charge_limit_mode: String,
    // ---- V3.1.0 2C：分时段 / 夜间慢充调度（默认关闭）----
    pub night_mode_enable: u8,
    pub night_start_hm: String,
    pub night_end_hm: String,
    pub night_thermal_target: i64,
    pub night_cap_max: i64,
    /// V3.6.0 F13：夜间暂缓停充电量（0=关闭，70..=95=夜间时段内充至该电量暂停，到结束时间自动放开充满）。
    pub night_hold_soc: i64,
    // ---- V3.1.0 2D：前台应用联动充电策略（默认关闭）----
    pub app_charge_enable: u8,
    pub app_charge_gentle_thermal: i64,
    pub app_charge_cap_ma: i64,
    pub app_charge_bypass_min_soc: i64,
    // ---- V3.3.0 4B：普通有线 / 固定档 PD(6) 9V 提速（默认关闭）----
    pub pd_wired_boost_enable: u8,
    pub pd_wired_icl_ma: i64,
    pub pd_wired_fcc_ma: i64,
    // ---- V3.6.0 N06：本地空间留存预算与自动/手动清理 ----
    pub csv_max_files: i64,
    pub log_budget_mb: i64,
}

#[derive(Default)]
struct RawConfFlags {
    saw_pps_cap_max: bool,
    saw_pps_55w_ko_enable: bool,
    alias_pps_55w_unlock: Option<u8>,
}

impl Default for Config {
    fn default() -> Self {
        Self::default_for(&DevicePolicy::op13_baseline())
    }
}

impl Config {
    /// Single source of truth for per-device default configuration derived from `DevicePolicy`.
    pub fn default_for(policy: &DevicePolicy) -> Self {
        let default_div = std::env::var("VOTABLE_DIV")
            .ok()
            .and_then(|s| parse_u64_strict(&s))
            .map(|v| v as i64)
            .filter(|&v| (1..=10).contains(&v))
            .unwrap_or(1);
        let engage_max = policy.default_engage_max_temp_01c().0;
        let engage_resume = policy.default_engage_resume_temp_01c().0;
        // V3.6.0 MHT-P1-14：
        // 1) 默认开启 PPS_55W_KO_ENABLE=1 且机型支持免 DTBO 55W 解锁时，默认 PPS_CAP_MAX 直接抬至 >=5000，
        //    根治 render_default_conf_for_policy（恢复默认/首启生成）写出 PPS_CAP_MAX=3000 自锁 33W；
        // 2) 非 PKR110 外机默认关闭解容（SHUTDOWN_ENABLE=0）与触控（TOUCH_ENABLE=0），探测支持时可手动开启。
        let pps_55w_ko_enable = 1u8;
        let default_pps_cap = if pps_55w_ko_enable == 1 && policy.pps_55w_unlockable {
            policy.pps_cap_max.0.max(5000)
        } else {
            policy.pps_cap_max.0
        };
        let is_pkr110 = crate::device::is_pkr110_model(&policy.model);
        let pkr110_only_default = u8::from(is_pkr110);
        Self {
            charge_enable: 1,
            thermal_target: engage_max.min(THERMAL_TARGET_MAX_01C),
            derate_floor_ma: 910,
            shell_temp_inject: 1,
            shell_temp_inject_val: 360,
            bypass_force_buck: 0,
            engage_max_temp: engage_max,
            engage_resume_temp: engage_resume,
            ufcs_enable: 1,
            vooc_enable: 1,
            pps_enable: 1,
            svooc_cv_enable: 1,
            ufcs_cap_max: policy.ufcs_cap_max.0,
            pps_cap_max: default_pps_cap,
            svooc_cap_max: policy.svooc_cap_max().0,
            soc_cv_only: 85,
            vbat_cv_only: policy.setpoint.0,
            setpoint: policy.setpoint.0,
            pps_setpoint: policy.pps_setpoint.0,
            volt_max: policy.volt_max.0,
            warn_zone: policy.warn_zone.0,
            stop_zone: policy.stop_zone.0,
            hard_red: policy.hard_red.0,
            failsafe: policy.failsafe.0,
            full_hook_enable: 1,
            full_hook_max_temp: engage_max,
            ladder_hook_enable: 1,
            ladder_mv_margin: 15,
            failsafe_hold_ticks: 3,
            failsafe_recover_mv: policy.failsafe_recover.0,
            fv_target: policy.fv_default.0.max(policy.setpoint.0),
            timer_reset_enable: 1,
            timer_reset_interval: 180,
            timer_reset_soc: 80,
            timer_reset_max: 8,
            timer_reset_pulse_ms: 2000,
            timer_reset_vbat_margin: 25,
            max_reengage: 3,
            kp: 2,
            ki: 1,
            kd: 6,
            term_curr: 1100,
            ramp_coarse_ma: 500,
            ramp_coarse_below_pct: 85,
            term_soc: 100,
            term_count: 3,
            gauge_rate: 1000,
            votable_div: default_div,
            cell_series: 0,
            pps_5a_enable: 1,
            pps_55w_ko_enable,
            bright_screen_cap_enable: 1,
            bright_screen_cap_max: 8000,
            screen_off_cap_max: 13700,
            shutdown_enable: pkr110_only_default,
            shutdown_term_enable: 0,
            shutdown_voltage: 0,
            gauge_shutdown_voltage: 2800,
            gauge_term_voltage: 2800,
            low_batt_hold_enable: 0,
            low_batt_hold_mode: "native".to_string(),
            touch_enable: pkr110_only_default,
            touch_rate: 360,
            touch_auto_switch: 0,
            touch_rate_global: 0,
            media_volume_steps: 30,
            zram_enable: 0,
            zram_algo: "zstd".to_string(),
            zram_size_mb: 16384,
            zram_size_out_of_range_mb: 0,
            display_oc_restore_enable: 0,
            display_oc_target_hz: 0,
            display_oc_step_hz: 130,
            display_oc_trigger: "unlock".to_string(),
            display_oc_delay_ms: 800,
            display_oc_step_gap_ms: 200,
            charge_limit_enable: 0,
            charge_limit_soc: 85,
            charge_limit_hyst: 3,
            charge_limit_mode: "plc_or_suspend".to_string(),
            night_mode_enable: 0,
            night_start_hm: "23:00".to_string(),
            night_end_hm: "07:00".to_string(),
            night_thermal_target: 380,
            night_cap_max: 0,
            night_hold_soc: 0,
            app_charge_enable: 0,
            app_charge_gentle_thermal: 390,
            app_charge_cap_ma: 3000,
            app_charge_bypass_min_soc: 20,
            pd_wired_boost_enable: 0,
            pd_wired_icl_ma: 2200,
            pd_wired_fcc_ma: 2200,
            csv_max_files: 60,
            log_budget_mb: 20,
        }
    }

    /// Manual validation tolerance upper bound for `PPS_SETPOINT` when `LADDER_HOOK_ENABLE != 1`.
    /// Permits up to +10 mV fine-tuning above `pps_no_ladder_clamp` (still >=10 mV below DTBO last level),
    /// capped by the device's calibrated `pps_setpoint`. Auto-sanitization strictly clamps to
    /// `policy.pps_no_ladder_clamp` without the +10 mV tolerance.
    pub const fn pps_no_ladder_validate_max(policy: &DevicePolicy) -> i64 {
        let tol = policy.pps_no_ladder_clamp.0 + 10;
        if tol < policy.pps_setpoint.0 {
            tol
        } else {
            policy.pps_setpoint.0
        }
    }
    pub fn set_var(&mut self, key: &str, val: &str) -> Result<(), ConfError> {
        let parse_bool = |v: &str| -> Result<u8, ConfError> {
            match v {
                "0" => Ok(0),
                "1" => Ok(1),
                _ => Err(ConfError {
                    code: "invalid_value",
                    detail: key.to_string(),
                }),
            }
        };
        let parse_num = |v: &str| -> Result<i64, ConfError> {
            if v.len() > 9 {
                return Err(ConfError {
                    code: "invalid_value",
                    detail: key.to_string(),
                });
            }
            parse_u64_strict(v)
                .map(|n| n as i64)
                .ok_or_else(|| ConfError {
                    code: "invalid_value",
                    detail: key.to_string(),
                })
        };

        match key {
            "UFCS_ENABLE" => self.ufcs_enable = parse_bool(val)?,
            "VOOC_ENABLE" => self.vooc_enable = parse_bool(val)?,
            "PPS_ENABLE" => self.pps_enable = parse_bool(val)?,
            "SVOOC_CV_ENABLE" => self.svooc_cv_enable = parse_bool(val)?,
            "TIMER_RESET_ENABLE" => self.timer_reset_enable = parse_bool(val)?,
            "FULL_HOOK_ENABLE" => self.full_hook_enable = parse_bool(val)?,
            "LADDER_HOOK_ENABLE" => self.ladder_hook_enable = parse_bool(val)?,
            "SHELL_TEMP_INJECT" => self.shell_temp_inject = parse_bool(val)?,
            "BYPASS_FORCE_BUCK" => self.bypass_force_buck = parse_bool(val)?,
            "THERMAL_TARGET" => self.thermal_target = parse_num(val)?,
            "DERATE_FLOOR_MA" => self.derate_floor_ma = parse_num(val)?,
            "SHELL_TEMP_INJECT_VAL" => self.shell_temp_inject_val = parse_num(val)?,
            "ENGAGE_MAX_TEMP" => self.engage_max_temp = parse_num(val)?,
            "ENGAGE_RESUME_TEMP" => self.engage_resume_temp = parse_num(val)?,
            "UFCS_CAP_MAX" | "CAP_MAX" => self.ufcs_cap_max = parse_num(val)?,
            "PPS_CAP_MAX" => self.pps_cap_max = parse_num(val)?,
            "SVOOC_CAP_MAX" => self.svooc_cap_max = parse_num(val)?,
            "SOC_CV_ONLY" => self.soc_cv_only = parse_num(val)?,
            "VBAT_CV_ONLY" => self.vbat_cv_only = parse_num(val)?,
            "SETPOINT" => self.setpoint = parse_num(val)?,
            "PPS_SETPOINT" => self.pps_setpoint = parse_num(val)?,
            "VOLT_MAX" => self.volt_max = parse_num(val)?,
            "WARN_ZONE" => self.warn_zone = parse_num(val)?,
            "STOP_ZONE" => self.stop_zone = parse_num(val)?,
            "HARD_RED" => self.hard_red = parse_num(val)?,
            "FAILSAFE" => self.failsafe = parse_num(val)?,
            "FAILSAFE_HOLD_TICKS" => self.failsafe_hold_ticks = parse_num(val)?,
            "FAILSAFE_RECOVER_MV" => self.failsafe_recover_mv = parse_num(val)?,
            "FV_TARGET" => self.fv_target = parse_num(val)?,
            "FULL_HOOK_MAX_TEMP" => self.full_hook_max_temp = parse_num(val)?,
            "LADDER_MV_MARGIN" => self.ladder_mv_margin = parse_num(val)?,
            "TIMER_RESET_INTERVAL" => self.timer_reset_interval = parse_num(val)?,
            "TIMER_RESET_SOC" => self.timer_reset_soc = parse_num(val)?,
            "TIMER_RESET_MAX" => self.timer_reset_max = parse_num(val)?,
            "TIMER_RESET_PULSE_MS" => self.timer_reset_pulse_ms = parse_num(val)?,
            "TIMER_RESET_VBAT_MARGIN" => self.timer_reset_vbat_margin = parse_num(val)?,
            "MAX_REENGAGE" => self.max_reengage = parse_num(val)?,
            "KP" => self.kp = parse_num(val)?,
            "KI" => self.ki = parse_num(val)?,
            "KD" => self.kd = parse_num(val)?,
            "TERM_CURR" => self.term_curr = parse_num(val)?,
            "TERM_SOC" => self.term_soc = parse_num(val)?,
            "RAMP_COARSE_MA" => self.ramp_coarse_ma = parse_num(val)?,
            "RAMP_COARSE_BELOW_PCT" => self.ramp_coarse_below_pct = parse_num(val)?,
            "TERM_COUNT" => self.term_count = parse_num(val)?,
            "GAUGE_RATE" => self.gauge_rate = parse_num(val)?,
            "VOTABLE_DIV" => self.votable_div = parse_num(val)?,
            "CELL_SERIES" => {
                let n = parse_num(val)?;
                if !(0..=2).contains(&n) {
                    return Err(ConfError {
                        code: "invalid_value",
                        detail: key.to_string(),
                    });
                }
                self.cell_series = n as u8;
            }
            "PPS_5A_ENABLE" => self.pps_5a_enable = parse_bool(val)?,
            "PPS_55W_KO_ENABLE" => self.pps_55w_ko_enable = parse_bool(val)?,
            // 上游别名：仅当未显式设置 PPS_55W_KO_ENABLE 时由 apply_raw_str 继承（直接 set_conf 也可用）
            "PPS_55W_UNLOCK" => self.pps_55w_ko_enable = parse_bool(val)?,
            "BRIGHT_SCREEN_CAP_ENABLE" => self.bright_screen_cap_enable = parse_bool(val)?,
            "CHARGE_ENABLE" => self.charge_enable = parse_bool(val)?,
            "SHUTDOWN_ENABLE" => self.shutdown_enable = parse_bool(val)?,
            "SHUTDOWN_TERM_ENABLE" => self.shutdown_term_enable = parse_bool(val)?,
            "LOW_BATT_HOLD_ENABLE" => self.low_batt_hold_enable = parse_bool(val)?,
            "TOUCH_ENABLE" => self.touch_enable = parse_bool(val)?,
            "TOUCH_AUTO_SWITCH" => self.touch_auto_switch = parse_bool(val)?,
            "ZRAM_ENABLE" => self.zram_enable = parse_bool(val)?,
            "BRIGHT_SCREEN_CAP_MAX" => self.bright_screen_cap_max = parse_num(val)?,
            "SCREEN_OFF_CAP_MAX" => self.screen_off_cap_max = parse_num(val)?,
            "SHUTDOWN_VOLTAGE" => self.shutdown_voltage = parse_num(val)?,
            "GAUGE_SHUTDOWN_VOLTAGE" => self.gauge_shutdown_voltage = parse_num(val)?,
            "GAUGE_TERM_VOLTAGE" => self.gauge_term_voltage = parse_num(val)?,
            "TOUCH_RATE" => self.touch_rate = parse_num(val)?,
            "TOUCH_RATE_GLOBAL" => {
                if val.trim().is_empty() {
                    self.touch_rate_global = 0;
                } else {
                    self.touch_rate_global = parse_num(val)?;
                }
            }
            "MEDIA_VOLUME_STEPS" => self.media_volume_steps = parse_num(val)?,
            "ZRAM_SIZE_MB" => self.zram_size_mb = parse_num(val)?,
            "LOW_BATT_HOLD_MODE" => {
                if val != "native" && val != "dumpsys" {
                    return Err(ConfError {
                        code: "invalid_value",
                        detail: key.to_string(),
                    });
                }
                self.low_batt_hold_mode = val.to_string();
            }
            "ZRAM_ALGO" => {
                if val.is_empty()
                    || val.len() > 24
                    || !val
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                {
                    return Err(ConfError {
                        code: "invalid_value",
                        detail: key.to_string(),
                    });
                }
                self.zram_algo = val.to_string();
            }
            "DISPLAY_OC_RESTORE_ENABLE" => {
                self.display_oc_restore_enable = parse_bool(val)?;
            }
            "DISPLAY_OC_TARGET_HZ" => self.display_oc_target_hz = parse_num(val)?,
            "DISPLAY_OC_STEP_HZ" => self.display_oc_step_hz = parse_num(val)?,
            "DISPLAY_OC_TRIGGER" => {
                if val != "unlock" && val != "wake" {
                    return Err(ConfError {
                        code: "invalid_value",
                        detail: key.to_string(),
                    });
                }
                self.display_oc_trigger = val.to_string();
            }
            "DISPLAY_OC_DELAY_MS" => self.display_oc_delay_ms = parse_num(val)?,
            "DISPLAY_OC_STEP_GAP_MS" => self.display_oc_step_gap_ms = parse_num(val)?,
            "CHARGE_LIMIT_ENABLE" => self.charge_limit_enable = parse_bool(val)?,
            "CHARGE_LIMIT_SOC" => self.charge_limit_soc = parse_num(val)?,
            "CHARGE_LIMIT_HYST" => self.charge_limit_hyst = parse_num(val)?,
            "CHARGE_LIMIT_MODE" => {
                if val != "plc_or_suspend" && val != "suspend" {
                    return Err(ConfError {
                        code: "invalid_value",
                        detail: key.to_string(),
                    });
                }
                self.charge_limit_mode = val.to_string();
            }
            "NIGHT_MODE_ENABLE" => self.night_mode_enable = parse_bool(val)?,
            "NIGHT_START_HM" => {
                if crate::night_mode::parse_hm(val).is_none() {
                    return Err(ConfError {
                        code: "invalid_value",
                        detail: key.to_string(),
                    });
                }
                self.night_start_hm = val.to_string();
            }
            "NIGHT_END_HM" => {
                if crate::night_mode::parse_hm(val).is_none() {
                    return Err(ConfError {
                        code: "invalid_value",
                        detail: key.to_string(),
                    });
                }
                self.night_end_hm = val.to_string();
            }
            "NIGHT_THERMAL_TARGET" => self.night_thermal_target = parse_num(val)?,
            "NIGHT_CAP_MAX" => self.night_cap_max = parse_num(val)?,
            "NIGHT_HOLD_SOC" => self.night_hold_soc = parse_num(val)?,
            "APP_CHARGE_ENABLE" => self.app_charge_enable = parse_bool(val)?,
            "APP_CHARGE_GENTLE_THERMAL" => self.app_charge_gentle_thermal = parse_num(val)?,
            "APP_CHARGE_CAP_MA" => self.app_charge_cap_ma = parse_num(val)?,
            "APP_CHARGE_BYPASS_MIN_SOC" => self.app_charge_bypass_min_soc = parse_num(val)?,
            "PD_WIRED_BOOST_ENABLE" => self.pd_wired_boost_enable = parse_bool(val)?,
            "PD_WIRED_ICL_MA" => {
                let n = parse_num(val)?;
                if !(1000..=3000).contains(&n) {
                    return Err(ConfError {
                        code: "invalid_value",
                        detail: key.to_string(),
                    });
                }
                self.pd_wired_icl_ma = n;
            }
            "PD_WIRED_FCC_MA" => {
                let n = parse_num(val)?;
                if !(1000..=4500).contains(&n) {
                    return Err(ConfError {
                        code: "invalid_value",
                        detail: key.to_string(),
                    });
                }
                self.pd_wired_fcc_ma = n;
            }
            "CSV_MAX_FILES" => self.csv_max_files = parse_num(val)?,
            "LOG_BUDGET_MB" => self.log_budget_mb = parse_num(val)?,
            _ => {
                return Err(ConfError {
                    code: "unknown_key",
                    detail: key.to_string(),
                });
            }
        }
        Ok(())
    }

    fn apply_raw_str_tracked(
        &mut self,
        content: &str,
        mut errors: Option<&mut Vec<String>>,
    ) -> RawConfFlags {
        let mut flags = RawConfFlags::default();
        let mut saw_ufcs_cap_max = false;
        let mut saw_gauge_shutdown = false;
        let mut saw_gauge_term = false;
        for (idx, raw) in content.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            if let Some(eq) = line.find('=') {
                let k = line[..eq].trim();
                let v = line[eq + 1..].trim();
                if !k.is_empty() {
                    if k == "CAP_MAX" && saw_ufcs_cap_max {
                        continue;
                    }
                    if k == "PPS_55W_UNLOCK" {
                        // 兼容别名：只记录，最终仅在未显式设置 PPS_55W_KO_ENABLE 时采用
                        match v {
                            "0" => flags.alias_pps_55w_unlock = Some(0),
                            "1" => flags.alias_pps_55w_unlock = Some(1),
                            _ => {
                                if let Some(ref mut errs) = errors {
                                    errs.push(format!(
                                        "line {} ({}={}): invalid_value",
                                        idx + 1,
                                        k,
                                        v
                                    ));
                                }
                            }
                        }
                        continue;
                    }
                    if let Err(e) = self.set_var(k, v) {
                        if let Some(ref mut errs) = errors {
                            errs.push(format!("line {} ({}={}): {}", idx + 1, k, v, e.code));
                        }
                    } else {
                        if k == "UFCS_CAP_MAX" {
                            saw_ufcs_cap_max = true;
                        }
                        if k == "PPS_CAP_MAX" {
                            flags.saw_pps_cap_max = true;
                        }
                        if k == "PPS_55W_KO_ENABLE" {
                            flags.saw_pps_55w_ko_enable = true;
                        }
                        if k == "GAUGE_SHUTDOWN_VOLTAGE" {
                            saw_gauge_shutdown = true;
                        }
                        if k == "GAUGE_TERM_VOLTAGE" {
                            saw_gauge_term = true;
                        }
                    }
                }
            }
        }
        // 旧键 SHUTDOWN_VOLTAGE 迁移：仅当新键未显式设置时继承（对齐 Shell）。
        if self.shutdown_voltage > 0 {
            if !saw_gauge_shutdown {
                self.gauge_shutdown_voltage = self.shutdown_voltage;
            }
            if !saw_gauge_term {
                self.gauge_term_voltage = self.shutdown_voltage;
            }
        }
        flags
    }

    /// 加载收尾的隐式默认值：
    /// 1. 旧别名 `PPS_55W_UNLOCK` 仅当 `PPS_55W_KO_ENABLE` 未显式出现时继承；
    /// 2. 原厂 3A DTBO 机型省略 `PPS_CAP_MAX` 时：开启 55W 默认抬至 5000 防自锁，
    ///    显式关闭 55W（`PPS_55W_KO_ENABLE=0`）时回落 `policy.pps_cap_max`（3000）；用户显式 `PPS_CAP_MAX` 一律尊重。
    fn apply_implicit_defaults(&mut self, policy: &DevicePolicy, flags: &RawConfFlags) {
        if !flags.saw_pps_55w_ko_enable {
            if let Some(v) = flags.alias_pps_55w_unlock {
                self.pps_55w_ko_enable = v;
            }
        }
        if !flags.saw_pps_cap_max && policy.pps_55w_unlockable {
            if self.pps_55w_ko_enable == 1 {
                if self.pps_cap_max < 5000 {
                    self.pps_cap_max = 5000;
                }
            } else {
                self.pps_cap_max = policy.pps_cap_max.0;
            }
        }
    }

    pub fn parse_str_for(content: &str, policy: &DevicePolicy) -> Self {
        let mut cfg = Self::default_for(policy);
        let flags = cfg.apply_raw_str_tracked(content, None);
        cfg.apply_implicit_defaults(policy, &flags);
        cfg.sanitize_for(policy);
        cfg
    }

    #[cfg(test)]
    pub fn parse_file_for(path: &Path, policy: &DevicePolicy) -> Self {
        let content = fs::read_to_string(path).unwrap_or_default();
        Self::parse_str_for(&content, policy)
    }

    #[cfg(test)]
    pub fn parse_file(path: &Path) -> Self {
        Self::parse_file_for(path, &DevicePolicy::op13_baseline())
    }

    /// Policy-driven fallback clamping for hand-edited or migrated `cvchg.conf`.
    /// Clamps missing/out-of-range values to `policy` (never hardcodes OP13 4560 mV / 4480 mV / 500).
    pub fn sanitize_for(&mut self, policy: &DevicePolicy) {
        let max_engage_t = MAX_SAFE_TEMP_01C;
        let max_cap = policy.ufcs_cap_max.0;
        let max_pps_cap = policy.pps_cap_max.0;

        if !(300..=THERMAL_TARGET_MAX_01C).contains(&self.thermal_target) {
            self.thermal_target = self.thermal_target.clamp(300, THERMAL_TARGET_MAX_01C);
        }
        if !(300..=2000).contains(&self.derate_floor_ma) {
            self.derate_floor_ma = 910;
        }
        if self.shell_temp_inject > 1 {
            self.shell_temp_inject = 1;
        }
        if !(350..=450).contains(&self.shell_temp_inject_val) {
            self.shell_temp_inject_val = 360;
        }
        if self.bypass_force_buck > 1 {
            self.bypass_force_buck = 0;
        }
        if self.engage_max_temp > max_engage_t || self.engage_max_temp < 350 {
            self.engage_max_temp = max_engage_t;
        }
        if self.engage_resume_temp < 300 || self.engage_resume_temp >= self.engage_max_temp {
            self.engage_resume_temp = (self.engage_max_temp - 20).max(300);
        }
        if !(500..=UFCS_CAP_MAX_LIMIT).contains(&self.ufcs_cap_max) {
            self.ufcs_cap_max = max_cap.clamp(500, UFCS_CAP_MAX_LIMIT);
        }
        if !(500..=PPS_CAP_MAX_LIMIT).contains(&self.pps_cap_max) {
            self.pps_cap_max = max_pps_cap.clamp(500, PPS_CAP_MAX_LIMIT);
        }
        if self.svooc_cv_enable > 1 {
            self.svooc_cv_enable = 1;
        }
        if !(500..=SVOOC_CAP_MAX_LIMIT).contains(&self.svooc_cap_max) {
            self.svooc_cap_max = policy.svooc_cap_max().0;
        }
        if self.soc_cv_only > 100 {
            self.soc_cv_only = 85;
        }
        if !(4000..=4600).contains(&self.vbat_cv_only) {
            self.vbat_cv_only = policy.setpoint.0;
        }
        if !(4300..=4585).contains(&self.setpoint) {
            self.setpoint = policy.setpoint.0;
        }
        if !(4200..=4590).contains(&self.pps_setpoint) {
            self.pps_setpoint = policy.pps_setpoint.0;
        }
        if self.volt_max < self.setpoint || self.volt_max > 4600 {
            self.volt_max = (self.setpoint + 5).min(4600);
        }
        if self.stop_zone < 4201 || self.stop_zone >= self.setpoint {
            self.stop_zone = self.setpoint - 30;
        }
        if self.warn_zone < 4200 || self.warn_zone >= self.stop_zone {
            self.warn_zone = (self.stop_zone - 30).max(4200);
        }
        if self.failsafe_recover_mv < 3800 || self.failsafe_recover_mv > self.warn_zone {
            self.failsafe_recover_mv = policy.failsafe_recover.0.min(self.warn_zone);
        }
        if self.hard_red <= self.setpoint || self.hard_red > 4595 {
            self.hard_red = (self.setpoint + 10).min(4595);
        }
        if self.failsafe <= self.hard_red || self.failsafe > 4600 {
            self.failsafe = (self.hard_red + 5).min(4600);
        }
        if !(1..=10).contains(&self.failsafe_hold_ticks) {
            self.failsafe_hold_ticks = 3;
        }
        if !(4000..=4600).contains(&self.fv_target) {
            self.fv_target = self.setpoint;
        }
        if !(0..=40).contains(&self.ladder_mv_margin) {
            self.ladder_mv_margin = 15;
        }
        if !(300..=max_engage_t).contains(&self.full_hook_max_temp) {
            self.full_hook_max_temp = max_engage_t;
        }
        if !(0..=2000).contains(&self.ramp_coarse_ma) {
            self.ramp_coarse_ma = 500;
        }
        if !(0..=100).contains(&self.ramp_coarse_below_pct) {
            self.ramp_coarse_below_pct = 85;
        }
        if self.fv_target < self.setpoint {
            self.fv_target = self.setpoint;
        }
        // Without ladder_hook, strictly clamp out-of-range PPS_SETPOINT to exact device pps_no_ladder_clamp (no +10mV).
        let pps_val_max = Self::pps_no_ladder_validate_max(policy);
        if self.ladder_hook_enable != 1 && self.pps_setpoint > pps_val_max {
            self.pps_setpoint = policy.pps_no_ladder_clamp.0;
        }
        if !(30..=3600).contains(&self.timer_reset_interval) {
            self.timer_reset_interval = 180;
        }
        if !(1..=100).contains(&self.timer_reset_soc) {
            self.timer_reset_soc = 80;
        }
        if !(0..=20).contains(&self.timer_reset_max) {
            self.timer_reset_max = 8;
        }
        if !(1000..=5000).contains(&self.timer_reset_pulse_ms) {
            self.timer_reset_pulse_ms = 2000;
        }
        if !(0..=200).contains(&self.timer_reset_vbat_margin) {
            self.timer_reset_vbat_margin = 25;
        }
        if self.max_reengage > 10 {
            self.max_reengage = 3;
        }
        if self.kp > 100 {
            self.kp = 2;
        }
        if self.ki > 100 {
            self.ki = 1;
        }
        if self.kd > 100 {
            self.kd = 6;
        }
        if !(100..=3000).contains(&self.term_curr) {
            self.term_curr = 1100;
        }
        if !(90..=100).contains(&self.term_soc) {
            self.term_soc = 100;
        }
        if !(1..=10).contains(&self.term_count) {
            self.term_count = 3;
        }
        if !(100..=1000).contains(&self.gauge_rate) {
            self.gauge_rate = 1000;
        }
        if !(1..=10).contains(&self.votable_div) {
            self.votable_div = 1;
        }
        if self.cell_series > 2 {
            self.cell_series = 0;
        }
        // ---- 梦华独占键清洗（对齐现网 lib 默认值）----
        if self.pps_5a_enable > 1 {
            self.pps_5a_enable = 1;
        }
        if self.pps_55w_ko_enable > 1 {
            self.pps_55w_ko_enable = 0;
        }
        if self.bright_screen_cap_enable > 1 {
            self.bright_screen_cap_enable = 0;
        }
        if self.charge_enable > 1 {
            self.charge_enable = 1;
        }
        if !(500..=UFCS_CAP_MAX_LIMIT).contains(&self.bright_screen_cap_max) {
            self.bright_screen_cap_max = 8000;
        }
        if !(500..=UFCS_CAP_MAX_LIMIT).contains(&self.screen_off_cap_max) {
            self.screen_off_cap_max = 13700;
        }
        if self.shutdown_enable > 1 {
            self.shutdown_enable = 1;
        }
        if self.shutdown_term_enable > 1 {
            self.shutdown_term_enable = 0;
        }
        if !(2600..=3500).contains(&self.gauge_shutdown_voltage) {
            self.gauge_shutdown_voltage = 2800;
        }
        if !(2600..=3500).contains(&self.gauge_term_voltage) {
            self.gauge_term_voltage = 2800;
        }
        if self.low_batt_hold_enable > 1 {
            self.low_batt_hold_enable = 0;
        }
        if self.low_batt_hold_mode != "native" && self.low_batt_hold_mode != "dumpsys" {
            self.low_batt_hold_mode = "native".to_string();
        }
        if self.touch_enable > 1 {
            self.touch_enable = 1;
        }
        if !(60..=1000).contains(&self.touch_rate) {
            self.touch_rate = 360;
        }
        if self.touch_auto_switch > 1 {
            self.touch_auto_switch = 0;
        }
        if self.touch_rate_global != 0 && !(60..=1000).contains(&self.touch_rate_global) {
            self.touch_rate_global = 0;
        }
        if self.media_volume_steps != 0 && !(5..=100).contains(&self.media_volume_steps) {
            self.media_volume_steps = 30;
        }
        if self.zram_enable > 1 {
            self.zram_enable = 0;
        }
        if self.zram_algo.is_empty()
            || self.zram_algo.len() > 24
            || !self
                .zram_algo
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            self.zram_algo = "zstd".to_string();
        }
        // V3.3.0 4G（N21）：旧版遗留越界容量不得静默替换成 16384 触发开机重建；
        // 记录原值并钳掉 zram_enable，等待用户在 WebUI 确认新容量后保存清零越界态。
        if !(self.zram_size_mb == 0 || (512..=32768).contains(&self.zram_size_mb)) {
            self.zram_size_out_of_range_mb = self.zram_size_mb;
            self.zram_size_mb = 16384;
            self.zram_enable = 0;
        }
        if self.display_oc_restore_enable > 1 {
            self.display_oc_restore_enable = 0;
        }
        if self.display_oc_target_hz != 0 && !(60..=240).contains(&self.display_oc_target_hz) {
            self.display_oc_target_hz = 0;
        }
        if self.display_oc_step_hz != 0 && !(60..=240).contains(&self.display_oc_step_hz) {
            self.display_oc_step_hz = 130;
        }
        if self.display_oc_trigger != "unlock" && self.display_oc_trigger != "wake" {
            self.display_oc_trigger = "unlock".to_string();
        }
        if !(200..=3000).contains(&self.display_oc_delay_ms) {
            self.display_oc_delay_ms = 800;
        }
        if !(50..=1000).contains(&self.display_oc_step_gap_ms) {
            self.display_oc_step_gap_ms = 200;
        }
        if self.charge_limit_enable > 1 {
            self.charge_limit_enable = 0;
        }
        if !(70..=95).contains(&self.charge_limit_soc) {
            self.charge_limit_soc = 85;
        }
        if !(1..=10).contains(&self.charge_limit_hyst) {
            self.charge_limit_hyst = 3;
        }
        if self.charge_limit_mode != "plc_or_suspend" && self.charge_limit_mode != "suspend" {
            self.charge_limit_mode = "plc_or_suspend".to_string();
        }
        if self.night_mode_enable > 1 {
            self.night_mode_enable = 0;
        }
        if crate::night_mode::parse_hm(&self.night_start_hm).is_none() {
            self.night_start_hm = "23:00".to_string();
        }
        if crate::night_mode::parse_hm(&self.night_end_hm).is_none() {
            self.night_end_hm = "07:00".to_string();
        }
        if self.night_mode_enable == 1 && self.night_start_hm == self.night_end_hm {
            self.night_mode_enable = 0;
            self.night_start_hm = "23:00".to_string();
            self.night_end_hm = "07:00".to_string();
        }
        if !(300..=500).contains(&self.night_thermal_target) {
            self.night_thermal_target = 380;
        }
        if self.night_cap_max != 0 && !(1000..=9100).contains(&self.night_cap_max) {
            self.night_cap_max = 0;
        }
        if self.night_hold_soc != 0 {
            if self.night_hold_soc < 70 {
                self.night_hold_soc = 0;
            } else if self.night_hold_soc > 95 {
                self.night_hold_soc = 95;
            }
            if self.night_hold_soc != 0 && self.night_hold_soc - self.charge_limit_hyst < 60 {
                self.charge_limit_hyst = (self.night_hold_soc - 60).clamp(1, 10);
            }
        }
        if self.app_charge_enable > 1 {
            self.app_charge_enable = 0;
        }
        if !(300..=500).contains(&self.app_charge_gentle_thermal) {
            self.app_charge_gentle_thermal = 390;
        }
        if !(1000..=9100).contains(&self.app_charge_cap_ma) {
            self.app_charge_cap_ma = 3000;
        }
        if !(10..=90).contains(&self.app_charge_bypass_min_soc) {
            self.app_charge_bypass_min_soc = 20;
        }
        if self.pd_wired_boost_enable > 1 {
            self.pd_wired_boost_enable = 0;
        }
        if !(1000..=3000).contains(&self.pd_wired_icl_ma) {
            self.pd_wired_icl_ma = 2200;
        }
        if !(1000..=4500).contains(&self.pd_wired_fcc_ma) {
            self.pd_wired_fcc_ma = 2200;
        }
        if !(10..=500).contains(&self.csv_max_files) {
            self.csv_max_files = 60;
        }
        if !(5..=200).contains(&self.log_budget_mb) {
            self.log_budget_mb = 20;
        }
    }

    #[cfg(test)]
    pub fn sanitize(&mut self) {
        self.sanitize_for(&DevicePolicy::op13_baseline());
    }

    /// Fail-closed guard: prevents disabling all 3 fast-charge protocols simultaneously.
    /// Returns true if safe as-is, false if forced PPS_ENABLE=1.
    pub fn enforce_protocol_safety(&mut self) -> bool {
        if self.ufcs_enable == 0 && self.vooc_enable == 0 && self.pps_enable == 0 {
            self.pps_enable = 1;
            return false;
        }
        true
    }

    /// Warn if configured `SETPOINT` or `FV_TARGET` exceeds the device's FV baseline by >20 mV
    /// (e.g., an OP13 4560 mV config copied onto a 4470 mV phone).
    pub fn above_device_fv_warning(&self, policy: &DevicePolicy) -> Option<String> {
        let limit = policy.fv_default.0 + 20;
        if self.setpoint > limit || self.fv_target > limit {
            Some(format!(
                "CONF_ABOVE_DEVICE_FV model={} setpoint={} fv_target={} device_fv={} limit={}",
                policy.model, self.setpoint, self.fv_target, policy.fv_default.0, limit
            ))
        } else {
            None
        }
    }

    /// Strict policy-driven validation without mutating (used by WebUI `set_conf` and `check-conf`).
    pub fn validate_for(&self, policy: &DevicePolicy) -> Result<(), ConfError> {
        let err = |code: &'static str, detail: &str| {
            Err(ConfError {
                code,
                detail: detail.to_string(),
            })
        };
        let max_engage_t = MAX_SAFE_TEMP_01C;
        let pps_val_max = Self::pps_no_ladder_validate_max(policy);

        if self.ufcs_enable > 1 {
            return err("invalid_value", "UFCS_ENABLE");
        }
        if self.vooc_enable > 1 {
            return err("invalid_value", "VOOC_ENABLE");
        }
        if self.pps_enable > 1 {
            return err("invalid_value", "PPS_ENABLE");
        }
        if self.svooc_cv_enable > 1 {
            return err("invalid_value", "SVOOC_CV_ENABLE");
        }
        if self.ufcs_enable == 0 && self.vooc_enable == 0 && self.pps_enable == 0 {
            return err(
                "all_protocols_disabled",
                "UFCS_ENABLE,VOOC_ENABLE,PPS_ENABLE",
            );
        }
        if self.timer_reset_enable > 1 {
            return err("invalid_value", "TIMER_RESET_ENABLE");
        }
        if self.full_hook_enable > 1 {
            return err("invalid_value", "FULL_HOOK_ENABLE");
        }
        if self.ladder_hook_enable > 1 {
            return err("invalid_value", "LADDER_HOOK_ENABLE");
        }
        if self.shell_temp_inject > 1 {
            return err("invalid_value", "SHELL_TEMP_INJECT");
        }
        if self.bypass_force_buck > 1 {
            return err("invalid_value", "BYPASS_FORCE_BUCK");
        }
        if !(300..=THERMAL_TARGET_MAX_01C).contains(&self.thermal_target) {
            return err("invalid_value", "THERMAL_TARGET");
        }
        if !(300..=2000).contains(&self.derate_floor_ma) {
            return err("invalid_value", "DERATE_FLOOR_MA");
        }
        if !(350..=450).contains(&self.shell_temp_inject_val) {
            return err("invalid_value", "SHELL_TEMP_INJECT_VAL");
        }
        if !(350..=max_engage_t).contains(&self.engage_max_temp)
            || self.engage_resume_temp < 300
            || self.engage_resume_temp >= self.engage_max_temp
        {
            return err("invalid_temp_bounds", "ENGAGE_TEMP");
        }
        if !(300..=max_engage_t).contains(&self.full_hook_max_temp) {
            return err("invalid_value", "FULL_HOOK_MAX_TEMP");
        }
        if !(500..=UFCS_CAP_MAX_LIMIT).contains(&self.ufcs_cap_max) {
            return err("invalid_value", "UFCS_CAP_MAX");
        }
        if !(500..=PPS_CAP_MAX_LIMIT).contains(&self.pps_cap_max) {
            return err("invalid_value", "PPS_CAP_MAX");
        }
        if !(500..=SVOOC_CAP_MAX_LIMIT).contains(&self.svooc_cap_max) {
            return err("invalid_value", "SVOOC_CAP_MAX");
        }
        if self.soc_cv_only > 100 || !(4000..=4600).contains(&self.vbat_cv_only) {
            return err("invalid_value", "CV_ONLY");
        }
        if !(4300..=4585).contains(&self.setpoint) {
            return err("invalid_value", "SETPOINT");
        }
        if !(4200..=4590).contains(&self.pps_setpoint) {
            return err("invalid_value", "PPS_SETPOINT");
        }
        if self.ladder_hook_enable != 1 && self.pps_setpoint > pps_val_max {
            return err("pps_sp_needs_ladder", "PPS_SETPOINT");
        }
        if self.volt_max < self.setpoint || self.volt_max > 4600 {
            return err("invalid_value", "VOLT_MAX");
        }
        if self.stop_zone < 4201 || self.stop_zone >= self.setpoint {
            return err("invalid_value", "STOP_ZONE");
        }
        if self.warn_zone < 4200 || self.warn_zone >= self.stop_zone {
            return err("invalid_value", "WARN_ZONE");
        }
        if self.hard_red <= self.setpoint || self.hard_red > 4595 {
            return err("invalid_value", "HARD_RED");
        }
        if self.failsafe <= self.hard_red || self.failsafe > 4600 {
            return err("invalid_value", "FAILSAFE");
        }
        if !(1..=10).contains(&self.failsafe_hold_ticks) {
            return err("invalid_value", "FAILSAFE_HOLD_TICKS");
        }
        if self.failsafe_recover_mv < 3800 || self.failsafe_recover_mv > self.warn_zone {
            return err("invalid_value", "FAILSAFE_RECOVER_MV");
        }
        if !(0..=40).contains(&self.ladder_mv_margin) {
            return err("invalid_value", "LADDER_MV_MARGIN");
        }
        if !(4000..=4600).contains(&self.fv_target) {
            return err("invalid_value", "FV_TARGET");
        }
        if self.fv_target < self.setpoint {
            return err("fv_lt_setpoint", "FV_TARGET");
        }
        if !(30..=3600).contains(&self.timer_reset_interval)
            || !(1..=100).contains(&self.timer_reset_soc)
            || !(0..=20).contains(&self.timer_reset_max)
            || !(1000..=5000).contains(&self.timer_reset_pulse_ms)
            || !(0..=200).contains(&self.timer_reset_vbat_margin)
        {
            return err("invalid_value", "TIMER_RESET");
        }
        if self.max_reengage > 10 {
            return err("invalid_value", "MAX_REENGAGE");
        }
        if self.kp > 100 || self.ki > 100 || self.kd > 100 {
            return err("invalid_value", "PID");
        }
        if !(100..=3000).contains(&self.term_curr)
            || !(90..=100).contains(&self.term_soc)
            || !(1..=10).contains(&self.term_count)
        {
            return err("invalid_value", "TERM");
        }
        if !(0..=2000).contains(&self.ramp_coarse_ma) {
            return err("invalid_value", "RAMP_COARSE_MA");
        }
        if !(0..=100).contains(&self.ramp_coarse_below_pct) {
            return err("invalid_value", "RAMP_COARSE_BELOW_PCT");
        }
        if !(100..=1000).contains(&self.gauge_rate) || !(1..=10).contains(&self.votable_div) {
            return err("invalid_value", "LOWLEVEL");
        }
        if self.cell_series > 2 {
            return err("invalid_value", "CELL_SERIES");
        }
        // ---- 梦华独占键校验 ----
        if self.pps_5a_enable > 1 {
            return err("invalid_value", "PPS_5A_ENABLE");
        }
        if self.pps_55w_ko_enable > 1 {
            return err("invalid_value", "PPS_55W_KO_ENABLE");
        }
        if self.bright_screen_cap_enable > 1 {
            return err("invalid_value", "BRIGHT_SCREEN_CAP_ENABLE");
        }
        if self.charge_enable > 1 {
            return err("invalid_value", "CHARGE_ENABLE");
        }
        if !(500..=UFCS_CAP_MAX_LIMIT).contains(&self.bright_screen_cap_max) {
            return err("invalid_value", "BRIGHT_SCREEN_CAP_MAX");
        }
        if !(500..=UFCS_CAP_MAX_LIMIT).contains(&self.screen_off_cap_max) {
            return err("invalid_value", "SCREEN_OFF_CAP_MAX");
        }
        if self.shutdown_enable > 1 {
            return err("invalid_value", "SHUTDOWN_ENABLE");
        }
        if self.shutdown_term_enable > 1 {
            return err("invalid_value", "SHUTDOWN_TERM_ENABLE");
        }
        if self.shutdown_voltage != 0 && !(2600..=3500).contains(&self.shutdown_voltage) {
            return err("invalid_value", "SHUTDOWN_VOLTAGE");
        }
        if !(2600..=3500).contains(&self.gauge_shutdown_voltage) {
            return err("invalid_value", "GAUGE_SHUTDOWN_VOLTAGE");
        }
        if !(2600..=3500).contains(&self.gauge_term_voltage) {
            return err("invalid_value", "GAUGE_TERM_VOLTAGE");
        }
        if self.low_batt_hold_enable > 1 {
            return err("invalid_value", "LOW_BATT_HOLD_ENABLE");
        }
        if self.low_batt_hold_mode != "native" && self.low_batt_hold_mode != "dumpsys" {
            return err("invalid_value", "LOW_BATT_HOLD_MODE");
        }
        if self.touch_enable > 1 {
            return err("invalid_value", "TOUCH_ENABLE");
        }
        if !(60..=1000).contains(&self.touch_rate) {
            return err("invalid_value", "TOUCH_RATE");
        }
        if self.touch_auto_switch > 1 {
            return err("invalid_value", "TOUCH_AUTO_SWITCH");
        }
        if self.touch_rate_global != 0 && !(60..=1000).contains(&self.touch_rate_global) {
            return err("invalid_value", "TOUCH_RATE_GLOBAL");
        }
        if self.media_volume_steps != 0 && !(5..=100).contains(&self.media_volume_steps) {
            return err("invalid_value", "MEDIA_VOLUME_STEPS");
        }
        if self.zram_enable > 1 {
            return err("invalid_value", "ZRAM_ENABLE");
        }
        if self.zram_algo.is_empty()
            || self.zram_algo.len() > 24
            || !self
                .zram_algo
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return err("invalid_value", "ZRAM_ALGO");
        }
        if !(self.zram_size_mb == 0 || (512..=32768).contains(&self.zram_size_mb)) {
            return err("invalid_value", "ZRAM_SIZE_MB");
        }
        if self.display_oc_restore_enable > 1 {
            return err("invalid_value", "DISPLAY_OC_RESTORE_ENABLE");
        }
        if self.display_oc_target_hz != 0 && !(60..=240).contains(&self.display_oc_target_hz) {
            return err("invalid_value", "DISPLAY_OC_TARGET_HZ");
        }
        if self.display_oc_step_hz != 0 && !(60..=240).contains(&self.display_oc_step_hz) {
            return err("invalid_value", "DISPLAY_OC_STEP_HZ");
        }
        if self.display_oc_trigger != "unlock" && self.display_oc_trigger != "wake" {
            return err("invalid_value", "DISPLAY_OC_TRIGGER");
        }
        if !(200..=3000).contains(&self.display_oc_delay_ms) {
            return err("invalid_value", "DISPLAY_OC_DELAY_MS");
        }
        if !(50..=1000).contains(&self.display_oc_step_gap_ms) {
            return err("invalid_value", "DISPLAY_OC_STEP_GAP_MS");
        }
        if self.charge_limit_enable > 1 {
            return err("invalid_value", "CHARGE_LIMIT_ENABLE");
        }
        if !(70..=95).contains(&self.charge_limit_soc) {
            return err("invalid_value", "CHARGE_LIMIT_SOC");
        }
        if !(1..=10).contains(&self.charge_limit_hyst) {
            return err("invalid_value", "CHARGE_LIMIT_HYST");
        }
        if self.charge_limit_soc - self.charge_limit_hyst < 60 {
            return err("invalid_value", "CHARGE_LIMIT_HYST");
        }
        if self.charge_limit_mode != "plc_or_suspend" && self.charge_limit_mode != "suspend" {
            return err("invalid_value", "CHARGE_LIMIT_MODE");
        }
        if self.night_mode_enable > 1 {
            return err("invalid_value", "NIGHT_MODE_ENABLE");
        }
        if crate::night_mode::parse_hm(&self.night_start_hm).is_none() {
            return err("invalid_value", "NIGHT_START_HM");
        }
        if crate::night_mode::parse_hm(&self.night_end_hm).is_none() {
            return err("invalid_value", "NIGHT_END_HM");
        }
        if self.night_mode_enable == 1 && self.night_start_hm == self.night_end_hm {
            return err("invalid_value", "NIGHT_MODE_WINDOW");
        }
        if !(300..=500).contains(&self.night_thermal_target) {
            return err("invalid_value", "NIGHT_THERMAL_TARGET");
        }
        if self.night_cap_max != 0 && !(1000..=9100).contains(&self.night_cap_max) {
            return err("invalid_value", "NIGHT_CAP_MAX");
        }
        if self.night_hold_soc != 0
            && (!(70..=95).contains(&self.night_hold_soc)
                || self.night_hold_soc - self.charge_limit_hyst < 60)
        {
            return err("out_of_range", "NIGHT_HOLD_SOC");
        }
        if self.app_charge_enable > 1 {
            return err("invalid_value", "APP_CHARGE_ENABLE");
        }
        if !(300..=500).contains(&self.app_charge_gentle_thermal) {
            return err("invalid_value", "APP_CHARGE_GENTLE_THERMAL");
        }
        if !(1000..=9100).contains(&self.app_charge_cap_ma) {
            return err("invalid_value", "APP_CHARGE_CAP_MA");
        }
        if !(10..=90).contains(&self.app_charge_bypass_min_soc) {
            return err("invalid_value", "APP_CHARGE_BYPASS_MIN_SOC");
        }
        if self.pd_wired_boost_enable > 1 {
            return err("invalid_value", "PD_WIRED_BOOST_ENABLE");
        }
        if !(1000..=3000).contains(&self.pd_wired_icl_ma) {
            return err("invalid_value", "PD_WIRED_ICL_MA");
        }
        if !(1000..=4500).contains(&self.pd_wired_fcc_ma) {
            return err("invalid_value", "PD_WIRED_FCC_MA");
        }
        if !(10..=500).contains(&self.csv_max_files) {
            return err("invalid_value", "CSV_MAX_FILES");
        }
        if !(5..=200).contains(&self.log_budget_mb) {
            return err("invalid_value", "LOG_BUDGET_MB");
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn validate(&self) -> Result<(), ConfError> {
        self.validate_for(&DevicePolicy::op13_baseline())
    }

    pub fn emit_cfg_kv(&self) -> String {
        let mut s = String::with_capacity(1200);
        let pairs: [(&str, i64); 88] = [
            ("CFG_THERMAL_TARGET", self.thermal_target),
            ("CFG_DERATE_FLOOR_MA", self.derate_floor_ma),
            ("CFG_SHELL_TEMP_INJECT", self.shell_temp_inject as i64),
            ("CFG_SHELL_TEMP_INJECT_VAL", self.shell_temp_inject_val),
            ("CFG_BYPASS_FORCE_BUCK", self.bypass_force_buck as i64),
            ("CFG_ENGAGE_MAX_TEMP", self.engage_max_temp),
            ("CFG_ENGAGE_RESUME_TEMP", self.engage_resume_temp),
            ("CFG_UFCS_ENABLE", self.ufcs_enable as i64),
            ("CFG_VOOC_ENABLE", self.vooc_enable as i64),
            ("CFG_PPS_ENABLE", self.pps_enable as i64),
            ("CFG_SVOOC_CV_ENABLE", self.svooc_cv_enable as i64),
            ("CFG_FULL_HOOK_ENABLE", self.full_hook_enable as i64),
            ("CFG_LADDER_HOOK_ENABLE", self.ladder_hook_enable as i64),
            ("CFG_UFCS_CAP_MAX", self.ufcs_cap_max),
            ("CFG_PPS_CAP_MAX", self.pps_cap_max),
            ("CFG_SVOOC_CAP_MAX", self.svooc_cap_max),
            ("CFG_SOC_CV_ONLY", self.soc_cv_only),
            ("CFG_VBAT_CV_ONLY", self.vbat_cv_only),
            ("CFG_SETPOINT", self.setpoint),
            ("CFG_PPS_SETPOINT", self.pps_setpoint),
            ("CFG_VOLT_MAX", self.volt_max),
            ("CFG_WARN_ZONE", self.warn_zone),
            ("CFG_STOP_ZONE", self.stop_zone),
            ("CFG_HARD_RED", self.hard_red),
            ("CFG_FAILSAFE", self.failsafe),
            ("CFG_FAILSAFE_HOLD_TICKS", self.failsafe_hold_ticks),
            ("CFG_FAILSAFE_RECOVER_MV", self.failsafe_recover_mv),
            ("CFG_FV_TARGET", self.fv_target),
            ("CFG_TIMER_RESET_ENABLE", self.timer_reset_enable as i64),
            ("CFG_TIMER_RESET_INTERVAL", self.timer_reset_interval),
            ("CFG_TIMER_RESET_SOC", self.timer_reset_soc),
            ("CFG_TIMER_RESET_MAX", self.timer_reset_max),
            ("CFG_TIMER_RESET_PULSE_MS", self.timer_reset_pulse_ms),
            ("CFG_TIMER_RESET_VBAT_MARGIN", self.timer_reset_vbat_margin),
            ("CFG_MAX_REENGAGE", self.max_reengage),
            ("CFG_KP", self.kp),
            ("CFG_KI", self.ki),
            ("CFG_KD", self.kd),
            ("CFG_TERM_CURR", self.term_curr),
            ("CFG_TERM_SOC", self.term_soc),
            ("CFG_TERM_COUNT", self.term_count),
            ("CFG_FULL_HOOK_MAX_TEMP", self.full_hook_max_temp),
            ("CFG_LADDER_MV_MARGIN", self.ladder_mv_margin),
            ("CFG_RAMP_COARSE_MA", self.ramp_coarse_ma),
            ("CFG_RAMP_COARSE_BELOW_PCT", self.ramp_coarse_below_pct),
            ("CFG_GAUGE_RATE", self.gauge_rate),
            ("CFG_VOTABLE_DIV", self.votable_div),
            ("CFG_CELL_SERIES", self.cell_series as i64),
            ("CFG_PPS_5A_ENABLE", self.pps_5a_enable as i64),
            ("CFG_PPS_55W_KO_ENABLE", self.pps_55w_ko_enable as i64),
            ("CFG_BRIGHT_SCREEN_CAP_ENABLE", self.bright_screen_cap_enable as i64),
            ("CFG_BRIGHT_SCREEN_CAP_MAX", self.bright_screen_cap_max),
            ("CFG_SCREEN_OFF_CAP_MAX", self.screen_off_cap_max),
            ("CFG_SHUTDOWN_ENABLE", self.shutdown_enable as i64),
            ("CFG_SHUTDOWN_TERM_ENABLE", self.shutdown_term_enable as i64),
            ("CFG_SHUTDOWN_VOLTAGE", self.shutdown_voltage),
            ("CFG_GAUGE_SHUTDOWN_VOLTAGE", self.gauge_shutdown_voltage),
            ("CFG_GAUGE_TERM_VOLTAGE", self.gauge_term_voltage),
            ("CFG_LOW_BATT_HOLD_ENABLE", self.low_batt_hold_enable as i64),
            ("CFG_TOUCH_ENABLE", self.touch_enable as i64),
            ("CFG_TOUCH_RATE", self.touch_rate),
            ("CFG_TOUCH_AUTO_SWITCH", self.touch_auto_switch as i64),
            ("CFG_TOUCH_RATE_GLOBAL", self.touch_rate_global),
            ("CFG_MEDIA_VOLUME_STEPS", self.media_volume_steps),
            ("CFG_ZRAM_ENABLE", self.zram_enable as i64),
            ("CFG_ZRAM_SIZE_MB", self.zram_size_mb),
            ("CFG_DISPLAY_OC_RESTORE_ENABLE", self.display_oc_restore_enable as i64),
            ("CFG_DISPLAY_OC_TARGET_HZ", self.display_oc_target_hz),
            ("CFG_DISPLAY_OC_STEP_HZ", self.display_oc_step_hz),
            ("CFG_DISPLAY_OC_DELAY_MS", self.display_oc_delay_ms),
            ("CFG_DISPLAY_OC_STEP_GAP_MS", self.display_oc_step_gap_ms),
            ("CFG_CHARGE_LIMIT_ENABLE", self.charge_limit_enable as i64),
            ("CFG_CHARGE_LIMIT_SOC", self.charge_limit_soc),
            ("CFG_CHARGE_LIMIT_HYST", self.charge_limit_hyst),
            ("CFG_NIGHT_MODE_ENABLE", self.night_mode_enable as i64),
            ("CFG_NIGHT_THERMAL_TARGET", self.night_thermal_target),
            ("CFG_NIGHT_CAP_MAX", self.night_cap_max),
            ("CFG_NIGHT_HOLD_SOC", self.night_hold_soc),
            ("CFG_APP_CHARGE_ENABLE", self.app_charge_enable as i64),
            (
                "CFG_APP_CHARGE_GENTLE_THERMAL",
                self.app_charge_gentle_thermal,
            ),
            ("CFG_APP_CHARGE_CAP_MA", self.app_charge_cap_ma),
            (
                "CFG_APP_CHARGE_BYPASS_MIN_SOC",
                self.app_charge_bypass_min_soc,
            ),
            ("CFG_CHARGE_ENABLE", self.charge_enable as i64),
            (
                "CFG_PD_WIRED_BOOST_ENABLE",
                self.pd_wired_boost_enable as i64,
            ),
            ("CFG_PD_WIRED_ICL_MA", self.pd_wired_icl_ma),
            ("CFG_PD_WIRED_FCC_MA", self.pd_wired_fcc_ma),
            ("CFG_CSV_MAX_FILES", self.csv_max_files),
            ("CFG_LOG_BUDGET_MB", self.log_budget_mb),
        ];
        for (k, v) in pairs {
            s.push_str(k);
            s.push('=');
            s.push_str(&v.to_string());
            s.push('\n');
        }
        s.push_str("CFG_LOW_BATT_HOLD_MODE=");
        s.push_str(&self.low_batt_hold_mode);
        s.push('\n');
        s.push_str("CFG_ZRAM_ALGO=");
        s.push_str(&self.zram_algo);
        s.push('\n');
        s.push_str("CFG_DISPLAY_OC_TRIGGER=");
        s.push_str(&self.display_oc_trigger);
        s.push('\n');
        s.push_str("CFG_CHARGE_LIMIT_MODE=");
        s.push_str(&self.charge_limit_mode);
        s.push('\n');
        s.push_str("CFG_NIGHT_START_HM=");
        s.push_str(&self.night_start_hm);
        s.push('\n');
        s.push_str("CFG_NIGHT_END_HM=");
        s.push_str(&self.night_end_hm);
        s.push('\n');
        s
    }
}

fn is_upper_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_uppercase() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// Atomic synced comment-preserving in-place updater for cvchg.conf.
/// Caller holds or acquires conf_lock; if `already_locked` is false, acquires lock internally.
pub fn conf_update_keys(env: &SysEnv, pairs: &[String], already_locked: bool) -> bool {
    if pairs.is_empty() {
        return true;
    }
    let _lock = if already_locked {
        None
    } else {
        match DirLock::acquire(env.conf_lock_dir(), 40) {
            Some(l) => Some(l),
            None => return false,
        }
    };

    let mut order: Vec<String> = Vec::new();
    let mut upd: HashMap<String, String> = HashMap::new();
    let mut cmt: HashMap<String, String> = HashMap::new();

    for arg in pairs {
        if let Some(spec) = arg.strip_prefix('!') {
            if let Some(eq) = spec.find('=') {
                let raw_k = &spec[..eq];
                let k = if raw_k == "CAP_MAX" {
                    "UFCS_CAP_MAX".to_string()
                } else {
                    raw_k.to_string()
                };
                let v = spec[eq + 1..].to_string();
                upd.remove(&k);
                cmt.insert(k, v);
            }
        } else if let Some(eq) = arg.find('=') {
            let raw_k = &arg[..eq];
            let k = if raw_k == "CAP_MAX" {
                "UFCS_CAP_MAX".to_string()
            } else {
                raw_k.to_string()
            };
            let v = arg[eq + 1..].to_string();
            if !upd.contains_key(&k) {
                order.push(k.clone());
            }
            cmt.remove(&k);
            upd.insert(k, v);
        }
    }

    // V3.6.0 MHT-P1-13：仅 ErrorKind::NotFound 允许按空文件新建，其余任何读取 I/O 错误（权限拒绝、目录顶替等）
    // 一律中止返回 false，严禁用单键覆写清空已有 80+ 项用户配置。
    let existing = match fs::read_to_string(env.conf_read_path()) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(_) => return false,
    };
    let lines: Vec<String> = existing
        .lines()
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
        .collect();

    let mut line_key: Vec<Option<String>> = vec![None; lines.len()];
    let mut line_act: Vec<bool> = vec![false; lines.len()];
    let mut act_idx: HashMap<String, usize> = HashMap::new();
    let mut cmt_idx: HashMap<String, usize> = HashMap::new();
    let norm_key = |k: &str| -> String {
        if k == "CAP_MAX" && (upd.contains_key("UFCS_CAP_MAX") || cmt.contains_key("UFCS_CAP_MAX"))
        {
            "UFCS_CAP_MAX".to_string()
        } else {
            k.to_string()
        }
    };

    for (i, raw) in lines.iter().enumerate() {
        let s = raw.trim_start();
        if let Some(after_hash) = s.strip_prefix('#') {
            let rest = after_hash.trim_start();
            if let Some(eq) = rest.find('=') {
                let k = rest[..eq].trim();
                if is_upper_ident(k) {
                    let nk = norm_key(k);
                    line_key[i] = Some(nk.clone());
                    line_act[i] = false;
                    cmt_idx.entry(nk).or_insert(i);
                }
            }
        } else if let Some(eq) = s.find('=') {
            let k = s[..eq].trim();
            if is_upper_ident(k) {
                let nk = norm_key(k);
                line_key[i] = Some(nk.clone());
                line_act[i] = true;
                if k == "UFCS_CAP_MAX" || !act_idx.contains_key(&nk) {
                    act_idx.insert(nk, i);
                }
            }
        }
    }

    let mut target: HashMap<String, usize> = HashMap::new();
    for k in upd.keys().chain(cmt.keys()) {
        if let Some(&idx) = act_idx.get(k) {
            target.insert(k.clone(), idx);
        } else if let Some(&idx) = cmt_idx.get(k) {
            target.insert(k.clone(), idx);
        }
    }

    let mut out = String::with_capacity(existing.len() + 256);
    let mut emitted: HashMap<String, bool> = HashMap::new();
    for (i, raw) in lines.iter().enumerate() {
        if let Some(ref k) = line_key[i] {
            if let Some(val) = upd.get(k) {
                if target.get(k).copied() == Some(i) {
                    out.push_str(k);
                    out.push('=');
                    out.push_str(val);
                    out.push('\n');
                    emitted.insert(k.clone(), true);
                } else if line_act[i] {
                    out.push_str("# ");
                    out.push_str(raw);
                    out.push('\n');
                } else {
                    out.push_str(raw);
                    out.push('\n');
                }
                continue;
            }
            if let Some(val) = cmt.get(k) {
                if target.get(k).copied() == Some(i) || line_act[i] {
                    out.push_str("# ");
                    out.push_str(k);
                    out.push('=');
                    out.push_str(val);
                    out.push('\n');
                } else {
                    out.push_str(raw);
                    out.push('\n');
                }
                continue;
            }
        }
        out.push_str(raw);
        out.push('\n');
    }

    for k in &order {
        if let Some(val) = upd.get(k) {
            if !emitted.contains_key(k) {
                out.push_str(k);
                out.push('=');
                out.push_str(val);
                out.push('\n');
            }
        }
    }

    if out.is_empty() {
        return false;
    }
    write_atomic(&env.conf_path, &out, 0o644, true).is_ok()
}

fn parse_cell_series_from_str(content: &str) -> u8 {
    let mut series = 0u8;
    for raw in content.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == "CELL_SERIES" {
                if let Some(n) = parse_u64_strict(v.trim()) {
                    if n <= 2 {
                        series = n as u8;
                    }
                }
            }
        }
    }
    series
}

/// Load `cvchg.conf` and resolve `DevicePolicy` in one coherent pass (respecting `CELL_SERIES` override).
pub fn load_config_and_policy(env: &SysEnv) -> (Config, DevicePolicy) {
    let raw = fs::read_to_string(env.conf_read_path()).unwrap_or_default();
    let series_ov = parse_cell_series_from_str(&raw);
    let policy = DevicePolicy::resolve(env, series_ov);
    let cfg = Config::parse_str_for(&raw, &policy);
    (cfg, policy)
}

/// Read-only safety validation for `cvchg check-conf` (never modifies `cvchg.conf`).
/// Returns `(0, ok_line)` when clean, `(1, warnings)` when validation/FV safety issues are found,
/// or `(2, error)` if the config file is missing/unreadable.
pub fn check_conf_file(env: &SysEnv) -> (i32, String) {
    let conf_read = env.conf_read_path();
    if !conf_read.is_file() {
        return (
            2,
            format!("check-conf error: missing {}\n", conf_read.display()),
        );
    }
    let raw = match fs::read_to_string(&conf_read) {
        Ok(s) => s,
        Err(e) => {
            return (
                2,
                format!(
                    "check-conf error: cannot read {} ({})\n",
                    conf_read.display(),
                    e
                ),
            );
        }
    };

    let series_ov = parse_cell_series_from_str(&raw);
    let policy = DevicePolicy::resolve(env, series_ov);
    let mut cfg = Config::default_for(&policy);
    let mut parse_errors: Vec<String> = Vec::new();
    let flags = cfg.apply_raw_str_tracked(&raw, Some(&mut parse_errors));
    cfg.apply_implicit_defaults(&policy, &flags);

    let val_err = cfg.validate_for(&policy).err();
    let fv_warn = cfg.above_device_fv_warning(&policy);

    if parse_errors.is_empty() && val_err.is_none() && fv_warn.is_none() {
        return (
            0,
            format!(
                "check-conf ok: model={} series={} profile={} setpoint={}mV pps_setpoint={}mV device_fv={}mV max_temp={}\n",
                policy.model,
                policy.cell_series.as_str(),
                policy.profile_label,
                cfg.setpoint,
                cfg.pps_setpoint,
                policy.fv_default.0,
                cfg.engage_max_temp
            ),
        );
    }

    let mut out = String::new();
    for pe in &parse_errors {
        out.push_str(&format!("WARN parse: {}\n", pe));
    }
    if let Some(e) = val_err {
        out.push_str(&format!(
            "WARN validate: code={} detail={} (model={} device_fv={}mV pps_clamp={}mV pps_cap_max={}mA max_temp={})\n",
            e.code,
            e.detail,
            policy.model,
            policy.fv_default.0,
            policy.pps_no_ladder_clamp.0,
            policy.pps_cap_max.0,
            policy.default_engage_max_temp_01c().0
        ));
    }
    if let Some(w) = fv_warn {
        out.push_str(&format!("WARN {}\n", w));
    }
    (1, out)
}

/// Unified single-template renderer for ALL devices (calibrated or unknown auto-detected).
/// Emits complete commented sections and explicit hook switches strictly derived from `DevicePolicy`.
pub fn render_default_conf_for_policy(policy: &DevicePolicy) -> String {
    let cfg = Config::default_for(policy);
    let pps_val_max = Config::pps_no_ladder_validate_max(policy);
    let series_str = policy.cell_series.as_str();
    let over_high = policy.over_high_temp.0;
    let max_t = policy.default_engage_max_temp_01c().0;

    let mut out = format!(
        "# 梦华萤律 / Menghua Tempo 配置（{} / {} / profile={} / 标定 FV={}mV — Rust 统一多机型恒压充电控制器）\n\
         # 说明：默认统一接管 UFCS(15)、SVOOC(14) 与 PPS(8) 快充加速与闭环温控：\n\
         #       AP VOOCPHY 机型支持 SVOOC 去阶梯 100mA 恒压；高通 ADSP 机型支持 VOOC_CURR 温控+49.5°C 温区+T_FG 保护。\n\
         # 修改后通常 1~2s 热重载生效（通过 WebUI 保存自动同步）；\n\
         # 协议开关（UFCS_ENABLE / VOOC_ENABLE / PPS_ENABLE）切换后需物理重新拔插充电器生效，三者不可全关。\n\
         \n\
         # ---- 充电接管总开关（1=接管充电控流与 cvchg.ko；0=仅停用充电控流，ZRAM/触控/高刷/解容等独立功能不受影响）----\n\
         CHARGE_ENABLE={charge_enable}\n\
         \n\
         # ---- 智能温控（闭环）：将充电中的电池温度稳定在 THERMAL_TARGET ----\n\
         # 按滑动窗口归一化温升速率计算预测温度，温和提前收放电流上限（不交出控制权）。\n\
         # THERMAL_TARGET: 目标温度（0.1°C；450=45.0°C；本机范围 300..{max_t}）\n\
         THERMAL_TARGET={thermal_target}\n\
         # DERATE_FLOOR_MA={derate_floor_ma}  # 温控允许的最低电流上限（mA；范围 300..2000）\n\
         \n\
         # ---- 协议使能开关（1=启用并接入加速，0=禁用协议；三者不可全关，切换后需重新拔插生效）----\n\
         UFCS_ENABLE={ufcs_enable}\n\
         VOOC_ENABLE={vooc_enable}\n\
         PPS_ENABLE={pps_enable}\n\
         # SVOOC_CV_ENABLE={svooc_cv_enable}  # 默认 1 随 VOOC_ENABLE 统一启用；仅排障需旁路交还原厂 SVOOC 时手改为 0\n\
         \n\
         # ---- 壳温注入（默认开启 + 电池温度门控；仅写 shell_back/emul_temp，低温保持原厂、高温/拔线/退出写 0 还原）----\n\
         # UFCS/PPS 电芯 >=37.0°C 自动介入（<=35.0°C 释放），SVOOC >=33.0°C 介入（<=31.5°C 释放），\n\
         # 规避高功率升温期壳温正偏撞破系统温区掉 5V；下限 350 满足内核 |壳温-电芯温|<=14.9°C 校验。\n\
         # SHELL_TEMP_INJECT={shell_temp_inject}\n\
         # SHELL_TEMP_INJECT_VAL={shell_temp_inject_val}  # 注入壳温（0.1°C；360=36.0°C；范围 350..450）\n\
         \n\
         # ---- 系统旁路供电增强（可选，默认关闭；仅影响 ColorOS 旁路充电，不影响正常快充）----\n\
         # 1=向 PLC_FORCE_BUCK 投票强制旁路走 5V Buck 0W 真断充（避免三方 UFCS/PPS 在 <=95% 电量走 CP 策略继续慢充）；\n\
         # 代价：旁路期间输入功率上限约 5V/2A(10W)，高负载游戏可能小幅掉电。\n\
         # BYPASS_FORCE_BUCK={bypass_force_buck}\n\
         \n\
         # ---- 高温退回原厂（滞回窗口；单位 0.1°C；本机原厂 OVER_HIGH={over_high}，安全上限 {max_t}）----\n\
         ENGAGE_MAX_TEMP={engage_max_temp}\n\
         ENGAGE_RESUME_TEMP={engage_resume_temp}\n\
         \n\
         # ---- 协议电流上限 & 重接管（UFCS<=UFCS_CAP_MAX，PPS<=PPS_CAP_MAX，SVOOC<=SVOOC_CAP_MAX，三者独立）----\n\
         # UFCS 依 ADAPTER_IMAX_VOTER 与实测功率动态封顶（11V 总线 IBUS 口径，本机 DTBO 默认 {ufcs_cap_max}）。\n\
         UFCS_CAP_MAX={ufcs_cap_max}\n\
         # 三方 PPS 11V 总线 IBUS 上限（500..6000，与机型表及 UFCS/SVOOC 解耦；本机 DTBO 默认 {pps_cap_max}）\n\
         PPS_CAP_MAX={pps_cap_max}\n\
         # SVOOC_CAP_MAX={svooc_cap_max}  # SVOOC 11V 总线 IBUS 上限（500..12700，100mA 步进）\n\
         # MAX_REENGAGE={max_reengage}\n\
         \n\
         # ---- 恒压目标与过压保护（单芯 mV；本机拓扑 {series_str}，标定 FV={fv_def}mV，无钩子 PPS 安全钳位={pps_clamp}mV）----\n\
         SOC_CV_ONLY={soc_cv_only}\n\
         VBAT_CV_ONLY={vbat_cv_only}\n\
         SETPOINT={setpoint}\n\
         # 三方 PPS 目标（开启 LADDER_HOOK_ENABLE=1 时可达 {pps_setpoint}mV；关闭时校验上限 <={pps_val_max}mV，自动清洗钳位 {pps_clamp}mV）\n\
         PPS_SETPOINT={pps_setpoint}\n\
         VOLT_MAX={volt_max}\n\
         WARN_ZONE={warn_zone}\n\
         STOP_ZONE={stop_zone}\n\
         HARD_RED={hard_red}\n\
         FAILSAFE={failsafe}\n\
         FAILSAFE_HOLD_TICKS={failsafe_hold_ticks}\n\
         FAILSAFE_RECOVER_MV={failsafe_recover_mv}\n\
         # FV_MAX 写入值（必须 >= SETPOINT）\n\
         FV_TARGET={fv_target}\n\
         \n\
         # ---- 内核钩子（需加载 cvchg.ko；仅 ENGAGE 接管期、非高温、非 failsafe 时由控制器热同步置 1）----\n\
         # 1=接管期拦截内核 CHG_FULL_VOTER/CHG_FULL_COOL_VOTER/CHG_FULL_WARM_VOTER 满充票\n\
         FULL_HOOK_ENABLE={full_hook_enable}\n\
         # 钩子温度安全阀（0.1°C；>=此值立即关钩子，范围 300..{max_t}）\n\
         FULL_HOOK_MAX_TEMP={full_hook_max_temp}\n\
         # 1=接管期改写三方 PPS/UFCS 阶梯曲线末档 target_vbat\n\
         LADDER_HOOK_ENABLE={ladder_hook_enable}\n\
         # LADDER_MV_MARGIN={ladder_mv_margin}    # 阶梯末档 = min(eff_setpoint + margin, FAILSAFE-5)（钳在 4400..4590）\n\
         \n\
         # ---- Timer Reset 按需伪插拔（UFCS 走 mmi_chg；AP-SVOOC 走 VOOC_DISABLE 软退栈；禁止 PPS）----\n\
         # 触发前撤当前控流并临时隔离对向协议（UFCS 禁 VOOC，SVOOC 禁 UFCS+PPS），结束后恢复。\n\
         # TIMER_RESET_ENABLE={timer_reset_enable}\n\
         # TIMER_RESET_INTERVAL={timer_reset_interval}\n\
         # TIMER_RESET_SOC={timer_reset_soc}\n\
         # TIMER_RESET_MAX={timer_reset_max}\n\
         # TIMER_RESET_PULSE_MS={timer_reset_pulse_ms}\n\
         # TIMER_RESET_VBAT_MARGIN={timer_reset_vbat_margin}\n\
         \n\
         # ---- 起始粗调爬升 ----\n\
         # 目标电流低于 cap 的 RAMP_COARSE_BELOW_PCT% 且端压低于预警区时走粗调爬升（远低压全速 RAMP_COARSE_MA，接近预警区自动收半步）。\n\
         # RAMP_COARSE_MA={ramp_coarse_ma}\n\
         # RAMP_COARSE_BELOW_PCT={ramp_coarse_below_pct}\n\
         \n\
         # ---- 进阶控制参数（PID / 满充终止 / 底层频率 / 拓扑）----\n\
         # KP={kp}\n\
         # KI={ki}\n\
         # KD={kd}\n\
         # TERM_CURR={term_curr}\n\
         # TERM_SOC={term_soc}\n\
         # TERM_COUNT={term_count}\n\
         # GAUGE_RATE={gauge_rate}\n\
         # VOTABLE_DIV={votable_div}\n\
         # 0=自动探测(推荐), 1=单电芯(1S), 2=双电芯(2S)\n\
         CELL_SERIES={cell_series}\n",
        policy.model,
        series_str,
        policy.profile_label,
        policy.fv_default.0,
        charge_enable = cfg.charge_enable,
        thermal_target = cfg.thermal_target,
        derate_floor_ma = cfg.derate_floor_ma,
        ufcs_enable = cfg.ufcs_enable,
        vooc_enable = cfg.vooc_enable,
        pps_enable = cfg.pps_enable,
        svooc_cv_enable = cfg.svooc_cv_enable,
        shell_temp_inject = cfg.shell_temp_inject,
        shell_temp_inject_val = cfg.shell_temp_inject_val,
        bypass_force_buck = cfg.bypass_force_buck,
        over_high = over_high,
        max_t = max_t,
        engage_max_temp = cfg.engage_max_temp,
        engage_resume_temp = cfg.engage_resume_temp,
        ufcs_cap_max = cfg.ufcs_cap_max,
        pps_cap_max = cfg.pps_cap_max,
        svooc_cap_max = cfg.svooc_cap_max,
        max_reengage = cfg.max_reengage,
        series_str = series_str,
        fv_def = policy.fv_default.0,
        pps_clamp = policy.pps_no_ladder_clamp.0,
        soc_cv_only = cfg.soc_cv_only,
        vbat_cv_only = cfg.vbat_cv_only,
        setpoint = cfg.setpoint,
        pps_setpoint = cfg.pps_setpoint,
        pps_val_max = pps_val_max,
        volt_max = cfg.volt_max,
        warn_zone = cfg.warn_zone,
        stop_zone = cfg.stop_zone,
        hard_red = cfg.hard_red,
        failsafe = cfg.failsafe,
        failsafe_hold_ticks = cfg.failsafe_hold_ticks,
        failsafe_recover_mv = cfg.failsafe_recover_mv,
        fv_target = cfg.fv_target,
        full_hook_enable = cfg.full_hook_enable,
        full_hook_max_temp = cfg.full_hook_max_temp,
        ladder_hook_enable = cfg.ladder_hook_enable,
        ladder_mv_margin = cfg.ladder_mv_margin,
        timer_reset_enable = cfg.timer_reset_enable,
        timer_reset_interval = cfg.timer_reset_interval,
        timer_reset_soc = cfg.timer_reset_soc,
        timer_reset_max = cfg.timer_reset_max,
        timer_reset_pulse_ms = cfg.timer_reset_pulse_ms,
        timer_reset_vbat_margin = cfg.timer_reset_vbat_margin,
        ramp_coarse_ma = cfg.ramp_coarse_ma,
        ramp_coarse_below_pct = cfg.ramp_coarse_below_pct,
        kp = cfg.kp,
        ki = cfg.ki,
        kd = cfg.kd,
        term_curr = cfg.term_curr,
        term_soc = cfg.term_soc,
        term_count = cfg.term_count,
        gauge_rate = cfg.gauge_rate,
        votable_div = cfg.votable_div,
        cell_series = cfg.cell_series,
    );
    out.push_str(&format!(
        "\n# ---- 梦华独占配置（默认值对齐现网 lib 基线）----\n\
         PPS_5A_ENABLE={pps_5a_enable}\n\
         # 内核免 DTBO 55W PPS（上游 Hook G，默认开启；仅原厂 3A DTBO 且内核校验通过时生效；已刷 5A DTBO 自动忽略）\n\
         PPS_55W_KO_ENABLE={pps_55w_ko_enable}\n\
         BRIGHT_SCREEN_CAP_ENABLE={bright_screen_cap_enable}\n\
         BRIGHT_SCREEN_CAP_MAX={bright_screen_cap_max}\n\
         SCREEN_OFF_CAP_MAX={screen_off_cap_max}\n\
         SHUTDOWN_ENABLE={shutdown_enable}\n\
         SHUTDOWN_TERM_ENABLE={shutdown_term_enable}\n\
         GAUGE_SHUTDOWN_VOLTAGE={gauge_shutdown_voltage}\n\
         GAUGE_TERM_VOLTAGE={gauge_term_voltage}\n\
         LOW_BATT_HOLD_ENABLE={low_batt_hold_enable}\n\
         LOW_BATT_HOLD_MODE={low_batt_hold_mode}\n\
         TOUCH_ENABLE={touch_enable}\n\
         TOUCH_RATE={touch_rate}\n\
         TOUCH_AUTO_SWITCH={touch_auto_switch}\n\
         TOUCH_RATE_GLOBAL={touch_rate_global}\n\
         MEDIA_VOLUME_STEPS={media_volume_steps}\n\
         ZRAM_ENABLE={zram_enable}\n\
         ZRAM_ALGO={zram_algo}\n\
         ZRAM_SIZE_MB={zram_size_mb}\n\
         \n\
         # ---- 亮屏/解锁自动跳板恢复超频刷新率（默认关闭；运行期从 dumpsys 动态解析当前分辨率模式表，不依赖 DTBO）----\n\
         # 1 = 启用轻量守护；0 = 关闭（默认，零常驻进程）\n\
         DISPLAY_OC_RESTORE_ENABLE={display_oc_restore_enable}\n\
         # 0 = 自动取运行期 DISPLAY_MAX_HZ；或 60..240 显式目标刷新率\n\
         DISPLAY_OC_TARGET_HZ={display_oc_target_hz}\n\
         # 0 = 单发目标档；或 60..240 跳板中间档（优先匹配该值，缺失回退 120，再缺失退化单发）\n\
         DISPLAY_OC_STEP_HZ={display_oc_step_hz}\n\
         # unlock = 亮屏且锁屏 true→false 解锁边沿；wake = 息屏→亮屏边沿\n\
         DISPLAY_OC_TRIGGER={display_oc_trigger}\n\
         # 触发后延迟毫秒（200..3000，默认 800 避开屏下指纹识别窗）\n\
         DISPLAY_OC_DELAY_MS={display_oc_delay_ms}\n\
         # 跳板档 → 目标档间隔毫秒（50..1000）\n\
         DISPLAY_OC_STEP_GAP_MS={display_oc_step_gap_ms}\n\
         \n\
         # ---- 自定义停充阈值（默认关闭）----\n\
         # 1 = 启用；0 = 关闭（默认）\n\
         CHARGE_LIMIT_ENABLE={charge_limit_enable}\n\
         # 停充目标电量 %（70..95）\n\
         CHARGE_LIMIT_SOC={charge_limit_soc}\n\
         # 回差 %（1..10）；恢复阈值 = SOC - HYST\n\
         CHARGE_LIMIT_HYST={charge_limit_hyst}\n\
         # plc_or_suspend = 优先让渡系统 PLC 旁路，否则 mmi_charging_enable=0 停充；suspend = 直接停充\n\
         CHARGE_LIMIT_MODE={charge_limit_mode}\n\
         \n\
         # ---- 分时段 / 夜间慢充调度（默认关闭）----\n\
         # 1 = 启用；0 = 关闭（默认）\n\
         NIGHT_MODE_ENABLE={night_mode_enable}\n\
         # 夜间开始时间（严格 HH:MM，支持跨午夜）\n\
         NIGHT_START_HM={night_start_hm}\n\
         # 夜间结束时间（严格 HH:MM，左闭右开）\n\
         NIGHT_END_HM={night_end_hm}\n\
         # 夜间温控目标（0.1°C，300..500；与 THERMAL_TARGET 取 min）\n\
         NIGHT_THERMAL_TARGET={night_thermal_target}\n\
         # 夜间附加电流封顶 mA（0 = 不额外限流；1000..9100）\n\
         NIGHT_CAP_MAX={night_cap_max}\n\
         # 夜间暂缓停充电量 %（0 = 关闭；70..95 = 夜间充至该电量暂停，到结束时间自动放开充满）\n\
         NIGHT_HOLD_SOC={night_hold_soc}\n\
         \n\
         # ---- 前台应用联动充电策略（默认关闭）----\n\
         # 1 = 启用；0 = 关闭（默认）\n\
         APP_CHARGE_ENABLE={app_charge_enable}\n\
         # gentle 档温控目标（0.1°C，300..500；单向取 min）\n\
         APP_CHARGE_GENTLE_THERMAL={app_charge_gentle_thermal}\n\
         # cap 档及 bypass 退化时的电流上限（mA，1000..9100；单向取 min）\n\
         APP_CHARGE_CAP_MA={app_charge_cap_ma}\n\
         # bypass 档防低电量关机底线（%，10..90）\n\
         APP_CHARGE_BYPASS_MIN_SOC={app_charge_bypass_min_soc}\n\
         \n\
         # ---- 普通有线 / 固定档 PD (9V) 充电提速（默认关闭）----\n\
         # 1 = 启用；0 = 关闭（默认）。仅当 charge_type == PD(6) 且 VBUS >= 8V 时接管；\n\
         # 绝不触碰 SDP(1)/CDP(2)/DCP(4) 5V 口与 PPS(8)/SVOOC(14)/UFCS(15)。\n\
         PD_WIRED_BOOST_ENABLE={pd_wired_boost_enable}\n\
         # 输入端总线电流上限（mA，1000..3000，默认 2200），对应写入 WIRED_ICL\n\
         PD_WIRED_ICL_MA={pd_wired_icl_ma}\n\
         # 2S 电池端等效充电电流上限（mA，1000..4500，默认 2200），对应写入 WIRED_FCC；\n\
         # 运行期同时受温控闭环、亮屏上限、夜间慢充、前台应用联动与自定义停充/PLC 旁路约束。\n\
         PD_WIRED_FCC_MA={pd_wired_fcc_ma}\n\
         \n\
         # ---- 本地空间留存预算与自动清理（V3.6.0 N06）----\n\
         # 历史充电会话 CSV 最多保留份数（10..500，默认 60）\n\
         CSV_MAX_FILES={csv_max_files}\n\
         # 本地日志 + CSV + 导出诊断包总空间预算（MiB，5..200，默认 20）\n\
         LOG_BUDGET_MB={log_budget_mb}\n",
        pps_5a_enable = cfg.pps_5a_enable,
        pps_55w_ko_enable = cfg.pps_55w_ko_enable,
        bright_screen_cap_enable = cfg.bright_screen_cap_enable,
        bright_screen_cap_max = cfg.bright_screen_cap_max,
        screen_off_cap_max = cfg.screen_off_cap_max,
        shutdown_enable = cfg.shutdown_enable,
        shutdown_term_enable = cfg.shutdown_term_enable,
        gauge_shutdown_voltage = cfg.gauge_shutdown_voltage,
        gauge_term_voltage = cfg.gauge_term_voltage,
        low_batt_hold_enable = cfg.low_batt_hold_enable,
        low_batt_hold_mode = cfg.low_batt_hold_mode,
        touch_enable = cfg.touch_enable,
        touch_rate = cfg.touch_rate,
        touch_auto_switch = cfg.touch_auto_switch,
        touch_rate_global = cfg.touch_rate_global,
        media_volume_steps = cfg.media_volume_steps,
        zram_enable = cfg.zram_enable,
        zram_algo = cfg.zram_algo,
        zram_size_mb = cfg.zram_size_mb,
        display_oc_restore_enable = cfg.display_oc_restore_enable,
        display_oc_target_hz = cfg.display_oc_target_hz,
        display_oc_step_hz = cfg.display_oc_step_hz,
        display_oc_trigger = cfg.display_oc_trigger,
        display_oc_delay_ms = cfg.display_oc_delay_ms,
        display_oc_step_gap_ms = cfg.display_oc_step_gap_ms,
        charge_limit_enable = cfg.charge_limit_enable,
        charge_limit_soc = cfg.charge_limit_soc,
        charge_limit_hyst = cfg.charge_limit_hyst,
        charge_limit_mode = cfg.charge_limit_mode,
        night_mode_enable = cfg.night_mode_enable,
        night_start_hm = cfg.night_start_hm,
        night_end_hm = cfg.night_end_hm,
        night_thermal_target = cfg.night_thermal_target,
        night_cap_max = cfg.night_cap_max,
        night_hold_soc = cfg.night_hold_soc,
        app_charge_enable = cfg.app_charge_enable,
        app_charge_gentle_thermal = cfg.app_charge_gentle_thermal,
        app_charge_cap_ma = cfg.app_charge_cap_ma,
        app_charge_bypass_min_soc = cfg.app_charge_bypass_min_soc,
        pd_wired_boost_enable = cfg.pd_wired_boost_enable,
        pd_wired_icl_ma = cfg.pd_wired_icl_ma,
        pd_wired_fcc_ma = cfg.pd_wired_fcc_ma,
        csv_max_files = cfg.csv_max_files,
        log_budget_mb = cfg.log_budget_mb,
    ));
    out
}

pub fn conf_write_default_for_policy(
    env: &SysEnv,
    policy: &DevicePolicy,
    already_locked: bool,
) -> bool {
    let _lock = if already_locked {
        None
    } else {
        match DirLock::acquire(env.conf_lock_dir(), 40) {
            Some(l) => Some(l),
            None => return false,
        }
    };
    let content = render_default_conf_for_policy(policy);
    write_atomic(&env.conf_path, &content, 0o644, true).is_ok()
}

pub fn conf_write_default(env: &SysEnv, already_locked: bool) -> bool {
    let policy = DevicePolicy::resolve(env, 0);
    conf_write_default_for_policy(env, &policy, already_locked)
}
