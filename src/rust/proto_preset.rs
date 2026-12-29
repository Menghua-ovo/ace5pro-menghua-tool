// SPDX-License-Identifier: GPL-2.0-only
// 用户态协议互斥单选预设（仅运行态 logs/.proto_preset_once，绝不触碰 menghua_ace5pro.conf）。

use std::fs;

use crate::config::Config;
use crate::sys::{write_atomic, SysEnv};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProtoPreset {
    #[default]
    Auto,
    Ufcs,
    Pps,
    Svooc,
}

impl ProtoPreset {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Ufcs => "ufcs",
            Self::Pps => "pps",
            Self::Svooc => "svooc",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "auto" => Some(Self::Auto),
            "ufcs" => Some(Self::Ufcs),
            "pps" => Some(Self::Pps),
            "svooc" => Some(Self::Svooc),
            _ => None,
        }
    }
}

/// 读运行态预设；文件缺失、非法内容或读取失败一律安全回退 `Auto`。
pub fn proto_preset_read(env: &SysEnv) -> ProtoPreset {
    fs::read_to_string(env.proto_preset_file())
        .ok()
        .and_then(|t| ProtoPreset::parse(&t))
        .unwrap_or(ProtoPreset::Auto)
}

pub fn proto_preset_active(env: &SysEnv) -> bool {
    proto_preset_read(env) != ProtoPreset::Auto
}

/// `Auto` 删除运行态文件（NotFound 视为成功）；其余值原子写 0644。
pub fn proto_preset_set(env: &SysEnv, preset: ProtoPreset) -> bool {
    let path = env.proto_preset_file();
    match preset {
        ProtoPreset::Auto => match fs::remove_file(&path) {
            Ok(()) => true,
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        },
        _ => write_atomic(&path, &format!("{}\n", preset.as_str()), 0o644, false).is_ok(),
    }
}

/// 按运行态预设覆写有效协议开关；任何输入都保证三者不全为 0（fail-closed）。
pub fn resolve_effective_proto_switches(cfg: &Config, preset: ProtoPreset) -> (u8, u8, u8) {
    let (u, v, p) = match preset {
        ProtoPreset::Auto => (cfg.ufcs_enable, cfg.vooc_enable, cfg.pps_enable),
        ProtoPreset::Ufcs => (1, 0, 0),
        ProtoPreset::Pps => (0, 0, 1),
        ProtoPreset::Svooc => (0, 1, 0),
    };
    if u == 0 && v == 0 && p == 0 {
        (0, 0, 1)
    } else {
        (u, v, p)
    }
}

/// 开机/启动已在线时的「不掐断当前协议」守卫：
/// 当设备已插电在线（`online == true`）、运行态预设为 `Auto`，且当前已握手快充协议
/// （`15=UFCS` / `14=SVOOC` / `8=PPS`）正好被配置要求禁用时，本轮会话暂缓对该协议写 `*_DISABLE=1`，
/// 避免把正在运行的高压快充直接打回 5V 涓流死锁；其余非当前协议照常按配置禁用。
/// 物理拔线后（`online == false`）下一次同步会立即补写完整禁用态。
pub fn defer_online_conflict_proto(
    online: bool,
    preset: ProtoPreset,
    cur_chgtype: Option<i64>,
    switches: (u8, u8, u8),
) -> ((u8, u8, u8), Option<&'static str>) {
    if !online || preset != ProtoPreset::Auto {
        return (switches, None);
    }
    let (u, v, p) = switches;
    match cur_chgtype {
        Some(15) if u == 0 => ((1, v, p), Some("UFCS_DISABLE")),
        Some(14) if v == 0 => ((u, 1, p), Some("VOOC_DISABLE")),
        Some(8) if p == 0 => ((u, v, 1), Some("PPS_DISABLE")),
        _ => (switches, None),
    }
}
