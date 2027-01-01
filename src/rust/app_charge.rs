// SPDX-License-Identifier: GPL-2.0-only
// 前台应用联动充电策略纯函数：档位枚举、`$MODDIR/app_charge_rules.conf` 解析/校验/匹配、策略评估。
//
// 安全红线：
//   - 所有限制只做单向保守叠加（min），绝不抬高温度目标或突破常规/硬件上限；
//   - 息屏 / 关闭 / 未命中规则一律返回 Off，零干预；
//   - bypass 仅在系统 PLC 让渡或 `mmi_charging_enable` 可用且电量达标时安全暂停，绝不触碰 `CHG_DISABLE`。

use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppChargeProfile {
    #[default]
    Default,
    Gentle,
    Cap,
    Bypass,
}

impl AppChargeProfile {
    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim() {
            "default" => Some(Self::Default),
            "gentle" => Some(Self::Gentle),
            "cap" => Some(Self::Cap),
            "bypass" => Some(Self::Bypass),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Gentle => "gentle",
            Self::Cap => "cap",
            Self::Bypass => "bypass",
        }
    }
}

/// 严格包名白名单：非空、len <= 128、仅 `[A-Za-z0-9_.]`。
pub fn valid_pkg(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg.len() <= 128
        && pkg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
}

/// 解析规则文本：每行 `pkg=profile`，忽略 `#` 注释与空行，剥离 `.apk` 后缀；
/// 非法包名/非法档位跳过；同包名后行覆盖前行。
pub fn parse_rules(text: &str) -> Vec<(String, AppChargeProfile)> {
    let mut out: Vec<(String, AppChargeProfile)> = Vec::new();
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let mut pkg = k.trim();
        if let Some(stripped) = pkg.strip_suffix(".apk") {
            pkg = stripped;
        }
        let Some(profile) = AppChargeProfile::from_str(v) else {
            continue;
        };
        if !valid_pkg(pkg) {
            continue;
        }
        if let Some(slot) = out.iter_mut().find(|(p, _)| p == pkg) {
            slot.1 = profile;
        } else {
            out.push((pkg.to_string(), profile));
        }
    }
    out
}

pub fn lookup_rule(rules: &[(String, AppChargeProfile)], pkg: &str) -> Option<AppChargeProfile> {
    let p = pkg.strip_suffix(".apk").unwrap_or(pkg);
    rules.iter().find(|(k, _)| k == p).map(|(_, v)| *v)
}

/// 读取规则文件（严格区分 `NotFound` 与 I/O 读错，供 WebUI 列表/编辑入口避免吞错清空）。
pub fn try_read_rules_file(path: &Path) -> Result<Vec<(String, AppChargeProfile)>, std::io::Error> {
    match fs::read_to_string(path) {
        Ok(t) => Ok(parse_rules(&t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

/// 读取规则文件；文件缺失/不可读返回空表，绝不报错（供 200ms 实时控流环无阻断使用）。
pub fn read_rules_file(path: &Path) -> Vec<(String, AppChargeProfile)> {
    try_read_rules_file(path).unwrap_or_default()
}

/// 按 `(mtime_nanos, len)` 签名缓存的规则表，避免 200ms 控流环每拍解析磁盘文件。
#[derive(Clone, Debug, Default)]
pub struct AppChargeRulesCache {
    sig: Option<(u128, i64)>,
    rules: Vec<(String, AppChargeProfile)>,
}

impl AppChargeRulesCache {
    pub fn refresh_from_file(&mut self, path: &Path) {
        let sig = fs::metadata(path).ok().and_then(|m| {
            let mtime = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
            Some((mtime, m.len() as i64))
        });
        if sig == self.sig && sig.is_some() {
            return;
        }
        self.sig = sig;
        self.rules = read_rules_file(path);
    }

    pub fn lookup(&self, pkg: &str) -> Option<AppChargeProfile> {
        lookup_rule(&self.rules, pkg)
    }

}

/// 前台应用旁路低电量保护恢复回差（+2% 滞环，防阈值边界 19%↔20% 高频抖动）。
pub const BYPASS_MIN_SOC_HYST: i64 = 2;

#[derive(Clone, Copy, Debug)]
pub struct AppChargeInput<'a> {
    pub enable: bool,
    pub screen_on: bool,
    pub fg_pkg: Option<&'a str>,
    pub rule: Option<AppChargeProfile>,
    pub gentle_thermal: i64,
    pub cap_ma: i64,
    pub bypass_min_soc: i64,
    pub plc_on: bool,
    pub ui_soc: i64,
    pub mmi_supported: bool,
    /// 上一拍是否处于 `bypass_low_soc` 回充保护态（启用 +2% 恢复滞环）。
    pub was_low_soc: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppChargeDecision {
    pub active: bool,
    pub thermal_cap: Option<i64>,
    pub curr_cap: Option<i64>,
    pub want_bypass: bool,
    pub mmi_suspend: bool,
    pub hold_plc: bool,
    pub tag: &'static str,
}

impl Default for AppChargeDecision {
    fn default() -> Self {
        Self {
            active: false,
            thermal_cap: None,
            curr_cap: None,
            want_bypass: false,
            mmi_suspend: false,
            hold_plc: false,
            tag: "off",
        }
    }
}

/// 纯函数前台策略决策器。
pub fn evaluate_app_charge(input: AppChargeInput<'_>) -> AppChargeDecision {
    if !input.enable
        || !input.screen_on
        || input.fg_pkg.map_or(true, |p| p.is_empty())
    {
        return AppChargeDecision::default();
    }
    let Some(rule) = input.rule else {
        return AppChargeDecision::default();
    };
    match rule {
        AppChargeProfile::Default => AppChargeDecision {
            tag: "default",
            ..AppChargeDecision::default()
        },
        AppChargeProfile::Gentle => AppChargeDecision {
            active: true,
            thermal_cap: Some(input.gentle_thermal),
            tag: "gentle",
            ..AppChargeDecision::default()
        },
        AppChargeProfile::Cap => AppChargeDecision {
            active: true,
            curr_cap: Some(input.cap_ma),
            tag: "cap",
            ..AppChargeDecision::default()
        },
        AppChargeProfile::Bypass => {
            let resume_soc = if input.was_low_soc {
                (input.bypass_min_soc + BYPASS_MIN_SOC_HYST).min(100)
            } else {
                input.bypass_min_soc
            };
            if input.plc_on {
                AppChargeDecision {
                    active: true,
                    want_bypass: true,
                    hold_plc: true,
                    tag: "bypass",
                    ..AppChargeDecision::default()
                }
            } else if input.ui_soc < resume_soc {
                AppChargeDecision {
                    active: true,
                    curr_cap: Some(input.cap_ma),
                    want_bypass: true,
                    tag: "bypass_low_soc",
                    ..AppChargeDecision::default()
                }
            } else if !input.mmi_supported {
                AppChargeDecision {
                    active: true,
                    curr_cap: Some(input.cap_ma),
                    want_bypass: true,
                    tag: "bypass_unavail",
                    ..AppChargeDecision::default()
                }
            } else {
                AppChargeDecision {
                    active: true,
                    want_bypass: true,
                    mmi_suspend: true,
                    tag: "bypass",
                    ..AppChargeDecision::default()
                }
            }
        }
    }
}
