// SPDX-License-Identifier: GPL-2.0-only
// 自定义停充阈值（回差滞环）、运行态「本次临时充满 100%」与拔线防抖。
//
// 安全红线：
//   - 日常停充只通过 `mmi_charging_enable=0` 执行，绝不触碰 `CHG_DISABLE`（FAILSAFE 专用）；
//   - 停充评估位于 FAILSAFE / HighTemp / LowTemp 保护之后；
//   - 任何退出条件都恢复 `mmi_charging_enable=1`（由 Reconciler 与 cleanup 双重保证）。

use std::fs;

use crate::sys::{write_atomic, SysEnv};

pub const DEFAULT_UNPLUG_DEBOUNCE_MS: u64 = 4000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChargeLimitMode {
    PlcOrSuspend,
    Suspend,
}

impl ChargeLimitMode {
    pub fn from_conf(s: &str) -> Self {
        match s.trim() {
            "suspend" => Self::Suspend,
            _ => Self::PlcOrSuspend,
        }
    }

}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChargeLimitInput {
    pub enable: bool,
    pub limit_soc: i64,
    pub hyst: i64,
    pub mode: ChargeLimitMode,
    pub ui_soc: i64,
    pub was_active: bool,
    pub temp_full_once: bool,
    pub plc_on: bool,
    pub mmi_supported: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChargeLimitDecision {
    /// 配置关闭。
    Off,
    /// 启用但未达阈值（或已跌破回差恢复阈值）。
    Inactive,
    /// 「本次临时充满 100%」生效，释放停充。
    TempFullBypass,
    /// 达阈值且系统 PLC 旁路已激活：让渡系统旁路，不写 mmi=0。
    PlcPassthrough,
    /// 达阈值且 mmi_charging_enable 可用：写 mmi=0 安全停充。
    SuspendMmi,
    /// 达阈值但 mmi_charging_enable 缺失：Fail-Safe 不强控。
    Unavailable,
}

impl ChargeLimitDecision {
    pub fn mode_tag(self) -> &'static str {
        match self {
            Self::Off | Self::Inactive => "off",
            Self::TempFullBypass => "temp_full_bypass",
            Self::PlcPassthrough => "plc_passthrough",
            Self::SuspendMmi => "suspend_mmi",
            Self::Unavailable => "unavailable",
        }
    }

    /// 是否进入 `HoldState::ChargeLimit`（Unavailable 不再进入，避免阻断正常充电）。
    pub fn is_hold(self) -> bool {
        matches!(self, Self::PlcPassthrough | Self::SuspendMmi)
    }
}

/// 纯函数回差滞环决策器。
pub fn evaluate_charge_limit(input: ChargeLimitInput) -> ChargeLimitDecision {
    if !input.enable {
        return ChargeLimitDecision::Off;
    }
    if input.temp_full_once {
        return ChargeLimitDecision::TempFullBypass;
    }
    let release_soc = input.limit_soc - input.hyst;
    let in_limit = if input.was_active {
        // 已停充：持续保持直到跌破/达到恢复阈值才退出（杜绝 84↔85 抖动）
        input.ui_soc > release_soc
    } else {
        input.ui_soc >= input.limit_soc
    };
    if !in_limit {
        return ChargeLimitDecision::Inactive;
    }
    if input.mode == ChargeLimitMode::PlcOrSuspend && input.plc_on {
        return ChargeLimitDecision::PlcPassthrough;
    }
    if input.mmi_supported {
        ChargeLimitDecision::SuspendMmi
    } else {
        ChargeLimitDecision::Unavailable
    }
}

/// 运行态「本次临时充满 100%」：开启写 `1\n`（原子写 0644），关闭删除文件。绝不触碰 conf。
pub fn temp_full_set(env: &SysEnv, enable: bool) -> bool {
    let path = env.temp_full_file();
    if enable {
        write_atomic(&path, "1\n", 0o644, false).is_ok()
    } else {
        match fs::remove_file(&path) {
            Ok(()) => true,
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        }
    }
}

pub fn temp_full_active(env: &SysEnv) -> bool {
    env.temp_full_file().is_file()
}

/// 拔线防抖器：连续离线 >= debounce_ms 才返回 true（一次性触发），短暂闪断不误清。
#[derive(Clone, Debug)]
pub struct UnplugDebounceTracker {
    offline_since_ms: Option<u64>,
    debounce_ms: u64,
}

impl Default for UnplugDebounceTracker {
    fn default() -> Self {
        Self::new(DEFAULT_UNPLUG_DEBOUNCE_MS)
    }
}

impl UnplugDebounceTracker {
    pub fn new(debounce_ms: u64) -> Self {
        Self {
            offline_since_ms: None,
            debounce_ms,
        }
    }

    pub fn observe(&mut self, online: bool, now_ms: u64) -> bool {
        if online {
            self.offline_since_ms = None;
            return false;
        }
        match self.offline_since_ms {
            None => {
                self.offline_since_ms = Some(now_ms);
                false
            }
            Some(since) => {
                if now_ms.saturating_sub(since) >= self.debounce_ms {
                    self.offline_since_ms = None;
                    true
                } else {
                    false
                }
            }
        }
    }
}
