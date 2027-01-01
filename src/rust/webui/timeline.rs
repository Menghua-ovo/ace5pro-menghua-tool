// SPDX-License-Identifier: GPL-2.0-only
// V3.6.0 F02：功率因果跳变时间线（事件驱动落盘 logs/.reason_timeline，环形 64 行，零新增轮询）。

use crate::sys::{epoch_secs, read_full, read_trimmed, write_atomic, BatteryLog, SysEnv};
use crate::units::{CellMa, CellMv, CellSeries};

pub const TIMELINE_MAX_LINES: usize = 64;
const TIMELINE_DEFAULT_LIMIT: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineEventKind {
    Boot,
    Connect,
    Change,
    Disconnect,
}

impl TimelineEventKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Boot => "boot",
            Self::Connect => "connect",
            Self::Change => "change",
            Self::Disconnect => "disconnect",
        }
    }
}

pub struct TimelineEntry<'a> {
    pub epoch: u64,
    pub kind: TimelineEventKind,
    pub phase: &'a str,
    pub limit_reason: &'a str,
    pub proto: i64,
    pub power_mw: i64,
    pub temp01: i64,
    pub soc: i64,
}

/// 清洗时间线 / 书签文本字段：去掉 `\r\n` 与控制字符，将 `|` 替换为 `/` 防破列。
pub(crate) fn sanitize_tl_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c == '\r' || c == '\n' || c.is_control() {
            continue;
        }
        if c == '|' {
            out.push('/');
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

/// 与 `status.rs` 整包功率同口径（乘串联数），但保留充放电方向：充电为正、净放电为负。
pub(crate) fn signed_pack_mw(series: CellSeries, batt: &BatteryLog) -> i64 {
    if batt.vbat_mv <= 0 || batt.vbat_mv >= 10_000 {
        return 0;
    }
    let abs_ma = if batt.ibat_ma > 0 {
        batt.ibat_ma
    } else {
        batt.ibat_raw.unsigned_abs() as i64
    };
    if abs_ma >= 100_000 {
        return 0;
    }
    let mw = series.pack_mw(CellMv(batt.vbat_mv), CellMa(abs_ma));
    if batt.discharging || (batt.ibat_raw > 0 && batt.ibat_ma == 0) {
        -mw
    } else {
        mw
    }
}

pub(crate) fn format_entry(e: &TimelineEntry<'_>) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}|{}|{}",
        e.epoch,
        e.kind.as_str(),
        sanitize_tl_field(e.phase),
        sanitize_tl_field(e.limit_reason),
        e.proto,
        e.power_mw,
        e.temp01,
        e.soc
    )
}

/// 追加单条事件至 `logs/.reason_timeline`（环形保留最新 64 行，原子写盘）。
pub(crate) fn append_event(env: &SysEnv, e: &TimelineEntry<'_>) -> bool {
    let path = env.reason_timeline_file();
    let mut lines: Vec<String> = read_full(&path)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();
    lines.push(format_entry(e));
    if lines.len() > TIMELINE_MAX_LINES {
        let drop_n = lines.len() - TIMELINE_MAX_LINES;
        lines.drain(0..drop_n);
    }
    let mut body = String::with_capacity(lines.len() * 64);
    for l in &lines {
        body.push_str(l);
        body.push('\n');
    }
    write_atomic(&path, &body, 0o644, false).is_ok()
}

/// 检测系统重启断点：对比 `env.boot_id_file` 与 `logs/.timeline_boot_id`。
/// 若曾记录过非空旧 boot_id 且与当前不同，则先补写 1 条 `boot` 断点并刷新标记文件；
/// 首次记录仅落盘 `.timeline_boot_id` 不误报重启。
pub(crate) fn record_boot_if_changed(env: &SysEnv) -> bool {
    let cur = read_trimmed(&env.boot_id_file).unwrap_or_default();
    if cur.is_empty() {
        return false;
    }
    let marker = env.timeline_boot_id_file();
    let prev = read_trimmed(&marker).unwrap_or_default();
    if prev == cur {
        return false;
    }
    let emitted = if !prev.is_empty() {
        append_event(
            env,
            &TimelineEntry {
                epoch: epoch_secs(),
                kind: TimelineEventKind::Boot,
                phase: "boot",
                limit_reason: "reboot",
                proto: 0,
                power_mw: 0,
                temp01: 0,
                soc: 0,
            },
        )
    } else {
        false
    };
    let _ = write_atomic(&marker, &format!("{}\n", cur), 0o644, false);
    emitted
}

pub(crate) fn cmd_reason_timeline(env: &SysEnv, args: &[String]) -> (i32, String) {
    let limit = args
        .first()
        .and_then(|s| s.trim().parse::<usize>().ok())
        .unwrap_or(TIMELINE_DEFAULT_LIMIT)
        .clamp(1, TIMELINE_MAX_LINES);
    let path = env.reason_timeline_file();
    let Some(content) = read_full(&path) else {
        return (0, "RESULT=ok\nTL_COUNT=0\n".to_string());
    };
    let valid: Vec<&str> = content
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let take_n = valid.len().min(limit);
    let mut out = String::with_capacity(64 + take_n * 72);
    out.push_str("RESULT=ok\n");
    out.push_str(&format!("TL_COUNT={}\n", take_n));
    for (i, line) in valid.iter().rev().take(take_n).enumerate() {
        out.push_str(&format!("TL_{}={}\n", i + 1, line));
    }
    (0, out)
}
