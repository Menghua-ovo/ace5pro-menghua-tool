// SPDX-License-Identifier: GPL-2.0-only
// 分时段 / 夜间慢充调度纯函数：HH:MM 解析、跨午夜左闭右开区间、夜间温控与电流上限保守钳制。
//
// 安全红线：
//   - 夜间模式只做单向保守钳制（min），绝不抬高目标温度或突破常规/硬件上限；
//   - 时区未锁定（local_hhmm == None）时视为未激活，绝不按 UTC 0 误判进入夜间限流。

use crate::config::Config;

/// 严格解析 `HH:MM`（2 位小时 00..=23 + `:` + 2 位分钟 00..=59），返回 `hh * 100 + mm`。
pub fn parse_hm(s: &str) -> Option<u16> {
    let b = s.as_bytes();
    if b.len() != 5 || b[2] != b':' {
        return None;
    }
    if !b[0].is_ascii_digit()
        || !b[1].is_ascii_digit()
        || !b[3].is_ascii_digit()
        || !b[4].is_ascii_digit()
    {
        return None;
    }
    let hh = u16::from(b[0] - b'0') * 10 + u16::from(b[1] - b'0');
    let mm = u16::from(b[3] - b'0') * 10 + u16::from(b[4] - b'0');
    if hh > 23 || mm > 59 {
        return None;
    }
    Some(hh * 100 + mm)
}

fn valid_hhmm(v: u16) -> bool {
    v / 100 < 24 && v % 100 < 60
}

/// 左闭右开区间判定：`[start, end)`；同日区间 `start < end`，跨午夜区间 `start > end`。
pub fn is_in_night_window(now_hhmm: u16, start_hhmm: u16, end_hhmm: u16) -> bool {
    if !valid_hhmm(now_hhmm)
        || !valid_hhmm(start_hhmm)
        || !valid_hhmm(end_hhmm)
        || start_hhmm == end_hhmm
    {
        return false;
    }
    if start_hhmm < end_hhmm {
        now_hhmm >= start_hhmm && now_hhmm < end_hhmm
    } else {
        now_hhmm >= start_hhmm || now_hhmm < end_hhmm
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NightModeState {
    pub active: bool,
    pub eff_thermal_target: i64,
    pub eff_cap_max: i64,
}

/// 按 `active` 计算有效温控目标与夜间附加封顶（单向保守钳制）。
pub fn effective_night_limits(cfg: &Config, active: bool) -> (i64, i64) {
    if active {
        (
            cfg.thermal_target.min(cfg.night_thermal_target),
            cfg.night_cap_max,
        )
    } else {
        (cfg.thermal_target, 0)
    }
}

pub fn evaluate_night_mode(cfg: &Config, local_hhmm: Option<u16>) -> NightModeState {
    let active = if cfg.night_mode_enable == 1 {
        match (
            local_hhmm,
            parse_hm(&cfg.night_start_hm),
            parse_hm(&cfg.night_end_hm),
        ) {
            (Some(now), Some(start), Some(end)) => is_in_night_window(now, start, end),
            _ => false,
        }
    } else {
        false
    };
    let (eff_thermal_target, eff_cap_max) = effective_night_limits(cfg, active);
    NightModeState {
        active,
        eff_thermal_target,
        eff_cap_max,
    }
}

/// `night_cap_max > 0` 时对基础 cap 取 min，否则原样返回。
pub fn apply_night_cap(base_cap_ma: i64, night_cap_max: i64) -> i64 {
    if night_cap_max > 0 {
        base_cap_ma.min(night_cap_max)
    } else {
        base_cap_ma
    }
}
