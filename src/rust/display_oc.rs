// SPDX-License-Identifier: GPL-2.0-only
// 梦华萤律（Menghua Tempo）：亮屏/解锁自动跳板恢复超频刷新率（纯 std、零外部 crate）。
// 设计契约见 _handoff/REPORT_01_T0-3 与 _handoff/_PLAN_V301_1C.md。

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use crate::config::Config;
use crate::sys::{
    find_cmd, format_ymd_hms, pid_alive, read_backlight_brightness, read_proc_argv, send_signal,
    write_atomic, SysEnv,
};

pub const DEBOUNCE_MS: u64 = 2500;
pub const VERIFY_SETTLE_MS: u64 = 150;
pub const LHBM_POLL_MS: u64 = 150;
pub const LHBM_MAX_WAITS: usize = 5;
pub const POLL_SCREEN_OFF_MS: u64 = 600;
pub const POLL_SCREEN_ON_MS: u64 = 150;
pub const POLL_STEADY_ON_MS: u64 = 1000;
pub const STEADY_VERIFY_TICKS: u8 = 5;
pub const STEADY_DROP_LOW_MAX: i64 = 30;
const CFG_RELOAD_MS: u64 = 1000;
const HZ_TOLERANCE: f64 = 1.5;
const MAX_SF_INDEX: u32 = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct ModeEntry {
    pub sf_index: u32,
    pub hz: u32,
    pub raw_fps: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DisplayModeTable {
    pub width: u32,
    pub height: u32,
    pub active_index: Option<u32>,
    pub active_hz: u32,
    pub max_hz: u32,
    pub modes: Vec<ModeEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KickPlan {
    Jump {
        step_idx: u32,
        step_hz: u32,
        target_idx: u32,
        target_hz: u32,
    },
    Single {
        target_idx: u32,
        target_hz: u32,
    },
    Skip(&'static str),
}

impl KickPlan {
    pub fn mode(&self) -> &'static str {
        match self {
            KickPlan::Jump { .. } => "jump",
            KickPlan::Single { .. } => "single",
            KickPlan::Skip(_) => "skip",
        }
    }

    pub fn target_hz(&self) -> u32 {
        match self {
            KickPlan::Jump { target_hz, .. } | KickPlan::Single { target_hz, .. } => *target_hz,
            KickPlan::Skip(_) => 0,
        }
    }

    pub fn step_hz(&self) -> u32 {
        match self {
            KickPlan::Jump { step_hz, .. } => *step_hz,
            KickPlan::Single { .. } | KickPlan::Skip(_) => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Unlock,
    Wake,
}

impl Trigger {
    pub fn from_cfg(s: &str) -> Self {
        if s == "wake" {
            Trigger::Wake
        } else {
            Trigger::Unlock
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeAction {
    None,
    Schedule(u64),
    Cancel,
    Fire,
}

/// 纯函数边缘触发状态机（离线可单测）。
#[derive(Clone, Debug, Default)]
pub struct DisplayOcEdgeState {
    prev_screen_on: Option<bool>,
    prev_keyguard: Option<bool>,
    pending_at: Option<u64>,
    last_fire_ms: Option<u64>,
}

impl DisplayOcEdgeState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn has_pending(&self) -> bool {
        self.pending_at.is_some()
    }

    /// 是否已进入「已确认真亮屏(2) + 已解锁 + 无待踢任务」稳态。
    pub fn is_steady_unlocked(&self, trigger: Trigger) -> bool {
        self.prev_screen_on == Some(true)
            && !self.has_pending()
            && (trigger == Trigger::Wake || self.prev_keyguard == Some(false))
    }

    /// 输入一次采样，返回状态机动作。
    /// - `screen_on` 必须已按「`screen_state == 2` 才是 ON」归一化（3/4/空/其他统一 false）。
    /// - `keyguard_showing` 已按 prop 解析（空值回退由调用方处理）。
    pub fn on_sample(
        &mut self,
        screen_on: bool,
        keyguard_showing: bool,
        now_ms: u64,
        trigger: Trigger,
        delay_ms: u64,
    ) -> EdgeAction {
        let prev_on = self.prev_screen_on;
        let prev_kg = self.prev_keyguard;
        self.prev_screen_on = Some(screen_on);

        // 息屏（含 3/4 抖动）立即取消尚未发出的延迟重踢，并将 prev_keyguard 归位为 true，
        // 确保息屏直接按屏下指纹秒解锁（跳过亮屏锁屏帧直达桌面）时不会漏触发。
        if !screen_on {
            self.prev_keyguard = Some(true);
            let had_pending = self.pending_at.take().is_some();
            return if had_pending {
                EdgeAction::Cancel
            } else {
                EdgeAction::None
            };
        }
        self.prev_keyguard = Some(keyguard_showing);

        // 延迟到期：防抖窗口内丢弃，否则 Fire。
        if let Some(at) = self.pending_at {
            if now_ms >= at {
                self.pending_at = None;
                let debounced = self
                    .last_fire_ms
                    .is_some_and(|t| now_ms.saturating_sub(t) < DEBOUNCE_MS);
                if debounced {
                    return EdgeAction::Cancel;
                }
                self.last_fire_ms = Some(now_ms);
                return EdgeAction::Fire;
            }
        }

        // 首帧只记录，不触发（避免开机误踢）。
        if prev_on.is_none() {
            return EdgeAction::None;
        }

        let edge = match trigger {
            Trigger::Unlock => screen_on && prev_kg == Some(true) && !keyguard_showing,
            Trigger::Wake => prev_on == Some(false) && screen_on,
        };
        if edge && self.pending_at.is_none() {
            let at = now_ms.saturating_add(delay_ms);
            self.pending_at = Some(at);
            return EdgeAction::Schedule(at);
        }
        EdgeAction::None
    }
}

/// 稳态背光零 fork 保活决策（离线可单测）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayOcPollMode {
    /// 背光 `<= 0`：0 fork 直接归位息屏（`screen_on=false, keyguard=true`）。
    OffZeroFork,
    /// 已确认真亮屏 + 已解锁 + 无待踢任务，连续 4 拍无骤降：0 fork 保持亮屏解锁态。
    SteadyZeroFork,
    /// 需要执行 `getprop` 精确核验：`steady=true` 时仅每 5 拍或背光骤降复核 1 次 `read_screen_on()`
    /// （仍为 `"2"` 则跳过 `read_keyguard()`）；`steady=false` 时处于过渡/锁屏/pending 窗全量抓边沿。
    ProbeWithProp { steady: bool },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DisplayOcSteadyTracker {
    pub steady_ticks: u8,
    pub last_brightness: Option<i64>,
}

impl DisplayOcSteadyTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn plan_poll(
        &mut self,
        state: &DisplayOcEdgeState,
        trigger: Trigger,
        brightness: Option<i64>,
    ) -> DisplayOcPollMode {
        if let Some(b) = brightness {
            if b <= 0 {
                self.steady_ticks = 0;
                self.last_brightness = Some(0);
                return DisplayOcPollMode::OffZeroFork;
            }
        }
        if state.is_steady_unlocked(trigger) {
            if let Some(b) = brightness {
                let sharp_drop = self
                    .last_brightness
                    .is_some_and(|prev| prev > 0 && b <= STEADY_DROP_LOW_MAX && b * 4 <= prev);
                self.steady_ticks = self.steady_ticks.saturating_add(1);
                self.last_brightness = Some(b);
                if sharp_drop || self.steady_ticks >= STEADY_VERIFY_TICKS {
                    self.steady_ticks = 0;
                    return DisplayOcPollMode::ProbeWithProp { steady: true };
                }
                return DisplayOcPollMode::SteadyZeroFork;
            }
            self.steady_ticks = 0;
            return DisplayOcPollMode::ProbeWithProp { steady: true };
        }
        self.steady_ticks = 0;
        self.last_brightness = brightness;
        DisplayOcPollMode::ProbeWithProp { steady: false }
    }

    pub fn next_sleep_ms(state: &DisplayOcEdgeState, trigger: Trigger, screen_on: bool) -> u64 {
        if !screen_on {
            POLL_SCREEN_OFF_MS
        } else if state.is_steady_unlocked(trigger) {
            POLL_STEADY_ON_MS
        } else {
            POLL_SCREEN_ON_MS
        }
    }
}

// ---------------------------------------------------------------------------
// 纯解析：dumpsys SurfaceFlinger / dumpsys display
// ---------------------------------------------------------------------------

fn field_token<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let pos = s.find(key)?;
    let rest = &s[pos + key.len()..];
    let end = rest
        .find(|c: char| {
            c == ',' || c == ' ' || c == '}' || c == ']' || c == '\n' || c == '\r'
        })
        .unwrap_or(rest.len());
    let tok = rest[..end].trim();
    if tok.is_empty() {
        None
    } else {
        Some(tok)
    }
}

fn field_u32(s: &str, key: &str) -> Option<u32> {
    field_token(s, key)?.parse::<u32>().ok()
}

fn field_f64(s: &str, key: &str) -> Option<f64> {
    let v = field_token(s, key)?
        .trim_end_matches("Hz")
        .trim()
        .parse::<f64>()
        .ok()?;
    if v.is_finite() && v > 0.0 {
        Some(v)
    } else {
        None
    }
}

fn parse_wxh(tok: &str) -> Option<(u32, u32)> {
    let (w, h) = tok.split_once('x')?;
    let w = w.trim().parse::<u32>().ok()?;
    let h = h.trim().parse::<u32>().ok()?;
    if w == 0 || h == 0 {
        None
    } else {
        Some((w, h))
    }
}

fn hz_from_fps(fps: f64) -> u32 {
    fps.round() as u32
}

fn normalize_modes(mut modes: Vec<ModeEntry>) -> Vec<ModeEntry> {
    modes.sort_by(|a, b| a.hz.cmp(&b.hz).then(a.sf_index.cmp(&b.sf_index)));
    modes.dedup_by(|a, b| a.hz == b.hz);
    modes
}

/// 解析 `dumpsys SurfaceFlinger` 中的模式表（仅当前分辨率）。
/// 主路径：`refresh info: HwcConfigIndex:<N> ... fps:<Y> ... WxH=<W>x<H>`；
/// 回退：`displayModes=` 块内 `{id=<N>, resolution=<W>x<H>, vsyncRate=<Y> Hz}`（跳过 activeMode 行）。
pub fn parse_sf_modes(text: &str, width: u32, height: u32) -> Vec<ModeEntry> {
    let mut modes: Vec<ModeEntry> = Vec::new();
    for line in text.lines() {
        if !line.contains("refresh info:") {
            continue;
        }
        let Some(idx) = field_u32(line, "HwcConfigIndex:") else {
            continue;
        };
        let Some(fps) = field_f64(line, "fps:") else {
            continue;
        };
        let Some(wxh) = field_token(line, "WxH=").and_then(parse_wxh) else {
            continue;
        };
        if wxh != (width, height) {
            continue;
        }
        modes.push(ModeEntry {
            sf_index: idx,
            hz: hz_from_fps(fps),
            raw_fps: fps,
        });
    }
    if modes.is_empty() {
        for line in text.lines() {
            if line.contains("activeMode")
                || !line.contains("resolution=")
                || !line.contains("vsyncRate=")
            {
                continue;
            }
            let Some(idx) = field_u32(line, "id=") else {
                continue;
            };
            let Some(wxh) = field_token(line, "resolution=").and_then(parse_wxh) else {
                continue;
            };
            let Some(fps) = field_f64(line, "vsyncRate=") else {
                continue;
            };
            if wxh != (width, height) {
                continue;
            }
            modes.push(ModeEntry {
                sf_index: idx,
                hz: hz_from_fps(fps),
                raw_fps: fps,
            });
        }
    }
    normalize_modes(modes)
}

/// 解析 SF `activeMode={id=<N>, ..., resolution=<W>x<H>, vsyncRate=<Y> Hz}` → (id, hz)。
pub fn parse_sf_active(text: &str) -> Option<(u32, u32)> {
    for line in text.lines() {
        if !line.contains("activeMode={") {
            continue;
        }
        let idx = field_u32(line, "id=")?;
        let hz = hz_from_fps(field_f64(line, "vsyncRate=")?);
        return Some((idx, hz));
    }
    None
}

fn parse_sf_active_resolution(text: &str) -> Option<(u32, u32)> {
    text.lines()
        .find(|l| l.contains("activeMode={"))
        .and_then(|l| field_token(l, "resolution="))
        .and_then(parse_wxh)
}

fn scan_resolution_line(line: &str) -> Option<(u32, u32)> {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i + 2 < bytes.len() {
        if bytes[i] == b' ' && bytes[i + 1] == b'x' && bytes[i + 2] == b' ' {
            let mut l = i;
            while l > 0 && bytes[l - 1].is_ascii_digit() {
                l -= 1;
            }
            let mut r = i + 3;
            while r < bytes.len() && bytes[r].is_ascii_digit() {
                r += 1;
            }
            if l < i && r > i + 3 {
                if let (Ok(w), Ok(h)) = (
                    line[l..i].parse::<u32>(),
                    line[i + 3..r].parse::<u32>(),
                ) {
                    if (100..=10000).contains(&w) && (100..=10000).contains(&h) {
                        return Some((w, h));
                    }
                }
            }
        }
        i += 1;
    }
    None
}

/// 解析 `dumpsys display` 的当前分辨率：`DisplayDeviceInfo{... 1264 x 2780 ...}` / `mBaseDisplayInfo`。
pub fn parse_display_resolution(text: &str) -> Option<(u32, u32)> {
    for line in text.lines() {
        if !(line.contains("DisplayDeviceInfo") || line.contains("mBaseDisplayInfo")) {
            continue;
        }
        if let Some(wxh) = scan_resolution_line(line) {
            return Some(wxh);
        }
    }
    None
}

struct DisplayRow {
    display_id: u32,
    entry: ModeEntry,
}

/// 解析 `supportedModes [{id=.., sfModeId=<N>, width=.., height=.., fps=..}]`（可跨行）。
/// 直读 `sfModeId`，绝不计算 `id-1`。
fn parse_supported_blocks(text: &str, width: u32, height: u32) -> Vec<DisplayRow> {
    let Some(start) = text.find("supportedModes") else {
        return Vec::new();
    };
    let mut body = String::new();
    for line in text[start..].lines() {
        body.push_str(line);
        body.push('\n');
        if line.contains(']') || line.contains("mActiveModeId") {
            break;
        }
    }
    let mut rows = Vec::new();
    let mut rest = body.as_str();
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        let block = &rest[open + 1..open + close];
        rest = &rest[open + close + 1..];
        let Some(display_id) = field_u32(block, "id=") else {
            continue;
        };
        let Some(sf_index) = field_u32(block, "sfModeId=") else {
            continue;
        };
        let Some(w) = field_u32(block, "width=") else {
            continue;
        };
        let Some(h) = field_u32(block, "height=") else {
            continue;
        };
        let Some(fps) = field_f64(block, "fps=") else {
            continue;
        };
        if w != width || h != height {
            continue;
        }
        rows.push(DisplayRow {
            display_id,
            entry: ModeEntry {
                sf_index,
                hz: hz_from_fps(fps),
                raw_fps: fps,
            },
        });
    }
    rows
}

fn parse_display_active_id(text: &str) -> Option<u32> {
    for line in text.lines() {
        let t = line.trim();
        if let Some(v) = t.strip_prefix("mActiveModeId=") {
            if let Ok(n) = v.trim().parse::<u32>() {
                return Some(n);
            }
        }
    }
    None
}

/// 仅从 `dumpsys display` 解析模式表（兜底路径，供离线单测）。
pub fn parse_display_table(text: &str) -> Option<DisplayModeTable> {
    let (w, h) = parse_display_resolution(text)?;
    let rows = parse_supported_blocks(text, w, h);
    if rows.is_empty() {
        return None;
    }
    let active_id = parse_display_active_id(text);
    let active_row = active_id.and_then(|id| rows.iter().find(|r| r.display_id == id));
    let active_index = active_row.map(|r| r.entry.sf_index);
    let active_hz = active_row.map_or(0, |r| r.entry.hz);
    let modes = normalize_modes(rows.into_iter().map(|r| r.entry).collect());
    let max_hz = modes.iter().map(|m| m.hz).max().unwrap_or(0);
    Some(DisplayModeTable {
        width: w,
        height: h,
        active_index,
        active_hz,
        max_hz,
        modes,
    })
}

/// 合并双数据源：SF 为主、display 为交叉校验/兜底；仅保留当前分辨率档位。
pub fn parse_mode_table(sf_text: &str, display_text: &str) -> Option<DisplayModeTable> {
    if sf_text.trim().is_empty() {
        return parse_display_table(display_text);
    }
    let (w, h) = parse_display_resolution(display_text)
        .or_else(|| parse_sf_active_resolution(sf_text))?;
    let mut display_rows: Vec<DisplayRow> = Vec::new();
    let mut modes = parse_sf_modes(sf_text, w, h);
    if modes.is_empty() {
        display_rows = parse_supported_blocks(display_text, w, h);
        modes = normalize_modes(display_rows.iter().map(|r| r.entry.clone()).collect());
    }
    if modes.is_empty() {
        return None;
    }
    let max_hz = modes.iter().map(|m| m.hz).max().unwrap_or(0);

    let sf_active = if parse_sf_active_resolution(sf_text) == Some((w, h)) {
        parse_sf_active(sf_text)
    } else {
        None
    };
    let (active_index, active_hz) = if let Some((idx, hz)) = sf_active {
        if modes.iter().any(|m| m.sf_index == idx) {
            (Some(idx), hz)
        } else {
            (None, hz)
        }
    } else {
        if display_rows.is_empty() {
            display_rows = parse_supported_blocks(display_text, w, h);
        }
        let active_id = parse_display_active_id(display_text);
        let row = active_id.and_then(|id| display_rows.iter().find(|r| r.display_id == id));
        match row {
            Some(r) => (Some(r.entry.sf_index), r.entry.hz),
            None => (None, 0),
        }
    };
    Some(DisplayModeTable {
        width: w,
        height: h,
        active_index,
        active_hz,
        max_hz,
        modes,
    })
}

/// 解析 `dumpsys SurfaceFlinger --latency` 首行纳秒周期 → Hz（过滤非法/0/超范围）。
pub fn parse_sf_latency_hz(raw: &str) -> Option<u32> {
    let first = raw.lines().map(str::trim).find(|l| !l.is_empty())?;
    let ns = first.parse::<f64>().ok()?;
    if !ns.is_finite() || ns <= 0.0 {
        return None;
    }
    let hz = (1_000_000_000.0 / ns).round();
    if !hz.is_finite() || !(30.0..=300.0).contains(&hz) {
        return None;
    }
    Some(hz as u32)
}

fn nearest_mode(modes: &[ModeEntry], target: f64) -> Option<&ModeEntry> {
    modes
        .iter()
        .filter(|m| (m.raw_fps - target).abs() <= HZ_TOLERANCE)
        .min_by(|a, b| {
            let da = (a.raw_fps - target).abs();
            let db = (b.raw_fps - target).abs();
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
}

/// 纯函数跳板计划：target=0 自动取 `max_hz`；step=0 单发；step 缺失回退 120，再缺失/同档退化单发。
pub fn resolve_kick_plan(table: &DisplayModeTable, target_hz_cfg: i64, step_hz_cfg: i64) -> KickPlan {
    if target_hz_cfg == 0 && table.max_hz <= 120 {
        return KickPlan::Skip("no_oc_mode");
    }
    let want_target = if target_hz_cfg == 0 {
        table.max_hz as f64
    } else {
        target_hz_cfg as f64
    };
    let Some(target) = nearest_mode(&table.modes, want_target) else {
        return KickPlan::Skip("target_not_found");
    };
    if step_hz_cfg == 0 {
        return KickPlan::Single {
            target_idx: target.sf_index,
            target_hz: target.hz,
        };
    }
    let step = nearest_mode(&table.modes, step_hz_cfg as f64)
        .or_else(|| nearest_mode(&table.modes, 120.0));
    match step {
        Some(s) if s.sf_index != target.sf_index => KickPlan::Jump {
            step_idx: s.sf_index,
            step_hz: s.hz,
            target_idx: target.sf_index,
            target_hz: target.hz,
        },
        _ => KickPlan::Single {
            target_idx: target.sf_index,
            target_hz: target.hz,
        },
    }
}

/// 将 `KickPlan` 展开为有序 `(sf_index, hz)` 执行序列。
/// 跳板模式下若 `step_hz < target_hz`，自动把支持表中介于 `(step_hz, target_hz)` 的中间超频档纳入逐级爬升
/// （如 `130 -> 141 -> 144`），避免单次大跨度切频在部分面板体质下回退停留在低档。
pub fn resolve_kick_sequence(table: &DisplayModeTable, plan: &KickPlan) -> Vec<(u32, u32)> {
    match *plan {
        KickPlan::Skip(_) => Vec::new(),
        KickPlan::Single {
            target_idx,
            target_hz,
        } => vec![(target_idx, target_hz)],
        KickPlan::Jump {
            step_idx,
            step_hz,
            target_idx,
            target_hz,
        } => {
            let mut seq = vec![(step_idx, step_hz)];
            if step_hz < target_hz {
                for m in &table.modes {
                    if m.hz > step_hz
                        && m.hz < target_hz
                        && m.sf_index != step_idx
                        && m.sf_index != target_idx
                    {
                        seq.push((m.sf_index, m.hz));
                    }
                }
            }
            seq.push((target_idx, target_hz));
            seq
        }
    }
}

/// 回读分类纯函数：匹配 → ok；偏差 > 1.5（或回读失败 0）→ warn:verify_mismatch（RESULT 仍为 ok）。
pub fn classify_kick_verify(target_hz: u32, readback_hz: u32) -> &'static str {
    if readback_hz > 0
        && ((target_hz as i64) - (readback_hz as i64)).abs() as f64 <= HZ_TOLERANCE
    {
        "ok"
    } else {
        "warn:verify_mismatch"
    }
}

// ---------------------------------------------------------------------------
// 状态文件与持久化
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DisplayOcState {
    pub max_hz: u32,
    pub active_hz: u32,
    pub supported_hz: Vec<u32>,
    pub target_hz: u32,
    pub last_result: String,
    pub last_ts: String,
    pub kick_count: u64,
    pub pid: u32,
}

pub fn state_path(env: &SysEnv) -> PathBuf {
    env.log_dir.join(".display_oc_state")
}

pub fn pid_file(env: &SysEnv) -> PathBuf {
    env.log_dir.join(".display_oc.pid")
}

pub fn join_hz(v: &[u32]) -> String {
    v.iter()
        .map(|h| h.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

pub fn read_state(env: &SysEnv) -> DisplayOcState {
    let mut st = DisplayOcState::default();
    let Ok(text) = fs::read_to_string(state_path(env)) else {
        return st;
    };
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        match k {
            "max_hz" => st.max_hz = v.parse().unwrap_or(0),
            "active_hz" => st.active_hz = v.parse().unwrap_or(0),
            "target_hz" => st.target_hz = v.parse().unwrap_or(0),
            "supported_hz" => {
                st.supported_hz = v
                    .split(',')
                    .filter_map(|t| t.trim().parse::<u32>().ok())
                    .collect();
            }
            "last_result" => st.last_result = v.to_string(),
            "last_ts" => st.last_ts = v.to_string(),
            "kick_count" => st.kick_count = v.parse().unwrap_or(0),
            "pid" => st.pid = v.parse().unwrap_or(0),
            _ => {}
        }
    }
    st
}

pub fn write_state(env: &SysEnv, st: &DisplayOcState) -> bool {
    let text = format!(
        "max_hz={}\nactive_hz={}\nsupported_hz={}\ntarget_hz={}\nlast_result={}\nlast_ts={}\nkick_count={}\npid={}\n",
        st.max_hz,
        st.active_hz,
        join_hz(&st.supported_hz),
        st.target_hz,
        st.last_result,
        st.last_ts,
        st.kick_count,
        st.pid
    );
    write_atomic(&state_path(env), &text, 0o644, false).is_ok()
}

/// 将模式表合并进状态（保留 last_result/last_ts/kick_count/pid 等历史字段）。
pub fn merge_table_into_state(st: &mut DisplayOcState, table: &DisplayModeTable) {
    st.max_hz = table.max_hz;
    st.active_hz = table.active_hz;
    st.supported_hz = table.modes.iter().map(|m| m.hz).collect();
}

fn clean_detail(s: &str) -> String {
    let one: String = s
        .chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .collect();
    one.chars().take(200).collect()
}

// ---------------------------------------------------------------------------
// 执行：dumpsys 解析 + service call SurfaceFlinger 1035 + 回读
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KickOutcome {
    pub result: &'static str,
    pub code: String,
    pub mode: &'static str,
    pub target_hz: u32,
    pub step_hz: u32,
    pub active_hz: u32,
    pub detail: String,
}

impl KickOutcome {
    pub fn exit_code(&self) -> i32 {
        if self.result == "error" {
            1
        } else {
            0
        }
    }

    pub fn to_kv(&self) -> String {
        format!(
            "RESULT={}\nCODE={}\nMODE={}\nTARGET_HZ={}\nSTEP_HZ={}\nACTIVE_HZ={}\nDETAIL={}\n",
            self.result,
            self.code,
            self.mode,
            self.target_hz,
            self.step_hz,
            self.active_hz,
            clean_detail(&self.detail)
        )
    }
}

fn run_dumpsys(args: &[&str]) -> Option<String> {
    let out = Command::new(find_cmd("dumpsys"))
        .args(args)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

/// 只读探测当前模式表（运行 `dumpsys SurfaceFlinger` + `dumpsys display` 各一次）。
pub fn probe_table() -> Option<DisplayModeTable> {
    let sf = run_dumpsys(&["SurfaceFlinger"]).unwrap_or_default();
    let display = run_dumpsys(&["display"]).unwrap_or_default();
    parse_mode_table(&sf, &display)
}

/// 开机一次性只读探测并缓存到 `.display_oc_state`（保留历史 last_result/last_ts/kick_count/pid）。
pub fn probe_and_cache(env: &SysEnv) -> Option<DisplayModeTable> {
    if cfg!(test) || env.dry_run {
        return None;
    }
    let table = probe_table()?;
    let mut st = read_state(env);
    merge_table_into_state(&mut st, &table);
    let _ = write_state(env, &st);
    Some(table)
}

fn read_active_hz() -> u32 {
    if let Some(raw) = run_dumpsys(&["SurfaceFlinger", "--latency"]) {
        if let Some(hz) = parse_sf_latency_hz(&raw) {
            return hz;
        }
    }
    if let Some(sf) = run_dumpsys(&["SurfaceFlinger"]) {
        if let Some((_, hz)) = parse_sf_active(&sf) {
            return hz;
        }
    }
    0
}

fn sf_set_mode(idx: u32) -> Result<(), &'static str> {
    let out = Command::new(find_cmd("service"))
        .args(["call", "SurfaceFlinger", "1035", "i32", &idx.to_string()])
        .output()
        .map_err(|_| "exec_failed")?;
    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    let lower = text.to_ascii_lowercase();
    if lower.contains("invalid argument") {
        return Err("sf_invalid_arg");
    }
    if !out.status.success() || lower.contains("error") {
        return Err("sf_call_failed");
    }
    Ok(())
}

fn valid_index(table: &DisplayModeTable, idx: u32) -> bool {
    idx < MAX_SF_INDEX && table.modes.iter().any(|m| m.sf_index == idx)
}

/// 判定模块名或进程名是否属于外部独立显示超频模块 / LTPS 刷新率守护（排除本模块自身）。
pub fn is_external_display_oc_name(raw: &str) -> bool {
    let base = raw
        .trim()
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim_matches('\0')
        .to_ascii_lowercase();
    if base.is_empty()
        || base.contains("menghua_core")
        || base.contains("menghua_tempo")
        || base.contains("menghua_ace5pro")
    {
        return false;
    }
    base.contains("display_oc")
        || base == "ltps_daemon"
        || base.ends_with("_ltps")
        || base.contains("_ltps_")
}

/// 在给定 `/sys/module` 与 `/proc` 目录下探测是否存在活跃的外部显示超频模块或守护（离线可单测）。
pub fn detect_external_oc_daemon_at(
    sys_module_dir: &Path,
    proc_dir: &Path,
    self_pid: u32,
) -> Option<String> {
    if let Ok(rd) = fs::read_dir(sys_module_dir) {
        for ent in rd.flatten() {
            let name = ent.file_name().to_string_lossy().to_string();
            if is_external_display_oc_name(&name) {
                return Some(format!("ko:{}", name));
            }
        }
    }
    if let Ok(rd) = fs::read_dir(proc_dir) {
        for ent in rd.flatten() {
            let fname = ent.file_name().to_string_lossy().to_string();
            let Ok(pid) = fname.parse::<u32>() else {
                continue;
            };
            if pid == 0 || pid == self_pid {
                continue;
            }
            let pdir = ent.path();
            if let Ok(cmdline) = fs::read(pdir.join("cmdline")) {
                let all = String::from_utf8_lossy(&cmdline).to_ascii_lowercase();
                if all.contains("menghua_core")
                    || all.contains("menghua_tempo")
                    || all.contains("menghua_ace5pro")
                {
                    continue;
                }
                if let Some(arg0) = cmdline.split(|&b| b == 0).next() {
                    let s0 = String::from_utf8_lossy(arg0);
                    if is_external_display_oc_name(&s0) {
                        return Some(format!("proc:{}", s0.rsplit('/').next().unwrap_or(&s0)));
                    }
                }
            }
            if let Ok(comm) = fs::read_to_string(pdir.join("comm")) {
                let c = comm.trim();
                if is_external_display_oc_name(c) {
                    return Some(format!("proc:{}", c));
                }
            }
        }
    }
    None
}

pub(crate) fn detect_external_oc_daemon() -> Option<String> {
    detect_external_oc_daemon_at(
        Path::new("/sys/module"),
        Path::new("/proc"),
        std::process::id(),
    )
}

/// 解析 `/sys/kernel/oplus_display/hbm`（或 `oplus_notify_hbm`）是否处于非零激发态。
pub fn parse_hbm_active(raw: &str) -> bool {
    let t = raw.trim();
    if t.is_empty() || t == "0" {
        return false;
    }
    if let Ok(n) = t.parse::<i64>() {
        return n != 0;
    }
    t.split_whitespace()
        .next()
        .and_then(|tok| tok.parse::<i64>().ok())
        .is_some_and(|n| n != 0)
}

/// 只读检查显示 HBM / 屏下光学指纹局部高亮（LHBM）是否处于激发窗口。
pub fn is_display_hbm_active_at(oplus_display_dir: &Path) -> bool {
    for rel in ["hbm", "oplus_notify_hbm"] {
        if let Ok(raw) = fs::read_to_string(oplus_display_dir.join(rel)) {
            if parse_hbm_active(&raw) {
                return true;
            }
        }
    }
    false
}

/// 有界等待屏下指纹 LHBM 激发窗口结束（最多 5×150ms = 750ms，防止户外常驻阳光屏 HBM 死等）。
fn wait_for_lhbm_clear() -> usize {
    let dir = Path::new("/sys/kernel/oplus_display");
    let mut waited = 0usize;
    while waited < LHBM_MAX_WAITS && is_display_hbm_active_at(dir) {
        thread::sleep(Duration::from_millis(LHBM_POLL_MS));
        waited += 1;
    }
    waited
}

fn finish_skip(
    env: &SysEnv,
    st: &mut DisplayOcState,
    code: String,
    active_hz: u32,
    detail: &str,
) -> KickOutcome {
    st.last_result = code.clone();
    st.last_ts = format_ymd_hms();
    st.pid = std::process::id();
    let _ = write_state(env, st);
    KickOutcome {
        result: "skip",
        code,
        mode: "skip",
        target_hz: 0,
        step_hz: 0,
        active_hz,
        detail: detail.to_string(),
    }
}

/// 执行一次跳板/单发重踢，回读真实 Hz 并原子写 `.display_oc_state`。
pub fn kick_once(env: &SysEnv, cfg: &Config) -> KickOutcome {
    let mut st = read_state(env);
    if cfg!(test) || env.dry_run {
        let active = st.active_hz;
        return finish_skip(env, &mut st, "skip:dry_run".to_string(), active, "dry_run");
    }
    if let Some(ext) = detect_external_oc_daemon() {
        let active = st.active_hz;
        return finish_skip(
            env,
            &mut st,
            "skip:external_oc_daemon".to_string(),
            active,
            &ext,
        );
    }
    let Some(table) = probe_table() else {
        return finish_skip(env, &mut st, "skip:parse_failed".to_string(), 0, "probe failed");
    };
    let plan = resolve_kick_plan(&table, cfg.display_oc_target_hz, cfg.display_oc_step_hz);
    merge_table_into_state(&mut st, &table);
    st.target_hz = plan.target_hz();
    let final_target_idx = match plan {
        KickPlan::Single { target_idx, .. } | KickPlan::Jump { target_idx, .. } => Some(target_idx),
        KickPlan::Skip(_) => None,
    };
    match plan {
        KickPlan::Skip(reason) => {
            return finish_skip(
                env,
                &mut st,
                format!("skip:{}", reason),
                table.active_hz,
                "",
            );
        }
        KickPlan::Single { target_idx, .. } => {
            if !valid_index(&table, target_idx) {
                return finish_skip(
                    env,
                    &mut st,
                    "skip:invalid_index".to_string(),
                    table.active_hz,
                    "",
                );
            }
            let _ = wait_for_lhbm_clear();
            st.kick_count += 1;
            if let Err(err) = sf_set_mode(target_idx) {
                let code = format!("err:{}", err);
                st.last_result = code.clone();
                st.last_ts = format_ymd_hms();
                st.pid = std::process::id();
                let _ = write_state(env, &st);
                return KickOutcome {
                    result: "error",
                    code,
                    mode: "single",
                    target_hz: plan.target_hz(),
                    step_hz: 0,
                    active_hz: table.active_hz,
                    detail: err.to_string(),
                };
            }
        }
        KickPlan::Jump { .. } => {
            let seq = resolve_kick_sequence(&table, &plan);
            if seq.is_empty() || seq.iter().any(|(idx, _)| !valid_index(&table, *idx)) {
                return finish_skip(
                    env,
                    &mut st,
                    "skip:invalid_index".to_string(),
                    table.active_hz,
                    "",
                );
            }
            let _ = wait_for_lhbm_clear();
            st.kick_count += 1;
            let gap = cfg.display_oc_step_gap_ms.clamp(0, 5000) as u64;
            let mut exec_err: Option<&'static str> = None;
            for (i, (idx, _)) in seq.iter().enumerate() {
                if i > 0 && gap > 0 {
                    thread::sleep(Duration::from_millis(gap));
                }
                if let Err(e) = sf_set_mode(*idx) {
                    exec_err = Some(e);
                    break;
                }
            }
            if let Some(err) = exec_err {
                let code = format!("err:{}", err);
                st.last_result = code.clone();
                st.last_ts = format_ymd_hms();
                st.pid = std::process::id();
                let _ = write_state(env, &st);
                return KickOutcome {
                    result: "error",
                    code,
                    mode: "jump",
                    target_hz: plan.target_hz(),
                    step_hz: plan.step_hz(),
                    active_hz: table.active_hz,
                    detail: err.to_string(),
                };
            }
        }
    }
    thread::sleep(Duration::from_millis(VERIFY_SETTLE_MS));
    let mut readback = read_active_hz();
    let mut code = classify_kick_verify(plan.target_hz(), readback).to_string();
    // 若首次下发恰逢屏下指纹 LHBM 边缘被 SurfaceFlinger 吞指令，复查 LHBM 后对最终目标档补踢一次。
    if code != "ok" {
        if let Some(t_idx) = final_target_idx {
            if wait_for_lhbm_clear() == 0 {
                thread::sleep(Duration::from_millis(LHBM_POLL_MS));
            }
            if sf_set_mode(t_idx).is_ok() {
                thread::sleep(Duration::from_millis(VERIFY_SETTLE_MS));
                readback = read_active_hz();
                code = classify_kick_verify(plan.target_hz(), readback).to_string();
            }
        }
    }
    let detail = if code == "ok" {
        String::new()
    } else {
        format!("active={} target={}", readback, plan.target_hz())
    };
    st.active_hz = readback;
    st.last_result = code.clone();
    st.last_ts = format_ymd_hms();
    st.pid = std::process::id();
    let _ = write_state(env, &st);
    KickOutcome {
        result: "ok",
        code,
        mode: plan.mode(),
        target_hz: plan.target_hz(),
        step_hz: plan.step_hz(),
        active_hz: readback,
        detail,
    }
}

// ---------------------------------------------------------------------------
// 轻量守护：getprop 边缘触发 + ensure/stop
// ---------------------------------------------------------------------------

fn getprop(name: &str) -> String {
    Command::new(find_cmd("getprop"))
        .arg(name)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// `debug.tracing.screen_state == "2"` 才是亮屏；3/4/空/其他统一判息屏。
pub fn parse_screen_state(raw: &str) -> bool {
    raw.trim() == "2"
}

/// 锁屏 prop 解析：`false`/`0` 视为解锁，其余（含空）保守视为锁屏。
pub fn parse_keyguard(raw: &str) -> bool {
    !matches!(raw.trim(), "false" | "0")
}

fn read_screen_on() -> bool {
    parse_screen_state(&getprop("debug.tracing.screen_state"))
}

fn read_keyguard() -> bool {
    let a = getprop("persist.sys.oplus.keyguard.showing");
    if !a.trim().is_empty() {
        parse_keyguard(&a)
    } else {
        parse_keyguard(&getprop("persist.sys.securekeyguard.isShowing"))
    }
}

fn log_line(env: &SysEnv, msg: &str) {
    let path = env.log_dir.join("display_oc.log");
    let _ = fs::create_dir_all(&env.log_dir);
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{}] {}", format_ymd_hms(), msg);
    }
}

pub fn read_pid(env: &SysEnv) -> Option<u32> {
    fs::read_to_string(pid_file(env))
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
}

pub fn pid_is_ours(pid: u32, env: &SysEnv) -> bool {
    if pid == 0 || !pid_alive(pid) {
        return false;
    }
    let md = env.mod_dir.to_string_lossy().to_string();
    match read_proc_argv(pid) {
        Some(argv) => {
            argv.iter().any(|a| a.contains("display-oc"))
                && argv.iter().any(|a| a.contains(md.as_str()))
        }
        None => false,
    }
}

pub fn running(env: &SysEnv) -> bool {
    read_pid(env).is_some_and(|p| pid_is_ours(p, env))
}

pub fn running_pid(env: &SysEnv) -> u32 {
    match read_pid(env) {
        Some(p) if pid_is_ours(p, env) => p,
        _ => 0,
    }
}

/// 停止守护：仅向确认属于本模块的 pid 发信号，并清理 pid 文件。
pub fn stop(env: &SysEnv) {
    if let Some(pid) = read_pid(env) {
        if pid_is_ours(pid, env) {
            send_signal(pid, 15);
            thread::sleep(Duration::from_millis(500));
            if pid_alive(pid) {
                send_signal(pid, 9);
            }
        }
    }
    let _ = fs::remove_file(pid_file(env));
}

/// 以常驻 service PID 为父进程确保守护运行（service 未运行返回 1，不 spawn 孤儿）。
pub fn ensure(env: &SysEnv) -> i32 {
    let svc = crate::sys::find_module_pids_fast(env).svc_pid;
    ensure_inner(env, svc)
}

pub fn ensure_from_service(env: &SysEnv, self_pid: u32) -> i32 {
    ensure_inner(env, self_pid)
}

fn ensure_inner(env: &SysEnv, parent_pid: u32) -> i32 {
    let (cfg, _) = crate::config::load_config_and_policy(env);
    if cfg.display_oc_restore_enable != 1 {
        stop(env);
        return 0;
    }
    if read_pid(env).is_some_and(|p| pid_is_ours(p, env)) {
        return 0;
    }
    stop(env);
    if cfg!(test) {
        return 0;
    }
    if parent_pid <= 1 {
        return 1;
    }
    let _ = fs::create_dir_all(&env.log_dir);
    let exe = std::env::current_exe().unwrap_or_else(|_| env.mod_dir.join("bin/menghua_core"));
    let log_path = env.log_dir.join("display_oc.log");
    let err_out = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map(std::process::Stdio::from)
        .unwrap_or_else(|_| std::process::Stdio::null());
    let child = Command::new(exe)
        .arg("display-oc")
        .arg("--parent")
        .arg(parent_pid.to_string())
        .env("MODDIR", &env.mod_dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(err_out)
        .spawn();
    match child {
        Ok(c) => {
            let _ = fs::write(pid_file(env), format!("{}\n", c.id()));
            0
        }
        Err(_) => 1,
    }
}

/// 轻量守护主循环：息屏背光 0 与已解锁稳态走进程内 sysfs 零 fork 保活，仅过渡窗/低频复核调 getprop。
pub fn run_loop(env: &SysEnv, parent_pid: u32) -> i32 {
    let _ = fs::create_dir_all(&env.log_dir);
    let _ = fs::write(pid_file(env), format!("{}\n", std::process::id()));
    log_line(env, &format!("display_oc loop start (parent={})", parent_pid));
    let start = Instant::now();
    let mut state = DisplayOcEdgeState::new();
    let mut steady = DisplayOcSteadyTracker::new();
    let (mut cfg, _) = crate::config::load_config_and_policy(env);
    let mut last_reload = Instant::now();
    // V3.5.3 W4 F07：高刷守护纯内存计数（启动、切频、真亮屏 >=60s 落盘；息屏 0 写盘）。
    let boot_id = crate::zram::boot_id(env);
    let mut stat_polls: u64 = 0;
    let mut stat_zero_fork: u64 = 0;
    let mut stat_kicks: u64 = 0;
    let mut last_stats_flush = Instant::now();
    let mut last_flushed: (u64, u64, u64) = (0, 0, 0);
    let flush_stats = |polls: u64, zf: u64, kicks: u64| {
        let _ = crate::webui::runtime_stats::write_boot_kv_stats(
            &env.display_oc_stats_file(),
            &boot_id,
            &[("polls", polls), ("zero_fork_polls", zf), ("kicks", kicks)],
            &[],
        );
    };
    flush_stats(0, 0, 0);
    loop {
        if parent_pid > 1 && !pid_alive(parent_pid) {
            log_line(env, &format!("display_oc loop exit (parent {} gone)", parent_pid));
            break;
        }
        if last_reload.elapsed() >= Duration::from_millis(CFG_RELOAD_MS) {
            let (c, _) = crate::config::load_config_and_policy(env);
            cfg = c;
            last_reload = Instant::now();
            if cfg.display_oc_restore_enable != 1 {
                log_line(env, "display_oc loop exit (disabled)");
                break;
            }
        }
        stat_polls = stat_polls.saturating_add(1);
        let trigger = Trigger::from_cfg(&cfg.display_oc_trigger);
        let brightness = read_backlight_brightness();
        let (screen_on, keyguard) = match steady.plan_poll(&state, trigger, brightness) {
            DisplayOcPollMode::OffZeroFork => {
                stat_zero_fork = stat_zero_fork.saturating_add(1);
                (false, true)
            }
            DisplayOcPollMode::SteadyZeroFork => {
                stat_zero_fork = stat_zero_fork.saturating_add(1);
                (true, false)
            }
            DisplayOcPollMode::ProbeWithProp { steady: true } => {
                // 稳态第 5 拍/背光骤降复核：仍为真亮屏("2")时跳过 read_keyguard()，压至 0.2 fork/s。
                let on = read_screen_on();
                (on, !on)
            }
            DisplayOcPollMode::ProbeWithProp { steady: false } => {
                let on = read_screen_on();
                let kg = if !on {
                    true
                } else if trigger == Trigger::Unlock {
                    read_keyguard()
                } else {
                    false
                };
                (on, kg)
            }
        };
        let now_ms = start.elapsed().as_millis() as u64;
        let delay_ms = cfg.display_oc_delay_ms.clamp(0, 60_000) as u64;
        let action = state.on_sample(screen_on, keyguard, now_ms, trigger, delay_ms);
        if action == EdgeAction::Fire {
            stat_kicks = stat_kicks.saturating_add(1);
            let out = kick_once(env, &cfg);
            log_line(
                env,
                &format!(
                    "kick result={} code={} mode={} target={} step={} active={} detail={}",
                    out.result,
                    out.code,
                    out.mode,
                    out.target_hz,
                    out.step_hz,
                    out.active_hz,
                    clean_detail(&out.detail)
                ),
            );
            flush_stats(stat_polls, stat_zero_fork, stat_kicks);
            last_stats_flush = Instant::now();
            last_flushed = (stat_polls, stat_zero_fork, stat_kicks);
        } else {
            let cur = (stat_polls, stat_zero_fork, stat_kicks);
            if screen_on && cur != last_flushed && last_stats_flush.elapsed() >= Duration::from_secs(60)
            {
                flush_stats(stat_polls, stat_zero_fork, stat_kicks);
                last_stats_flush = Instant::now();
                last_flushed = cur;
            }
        }
        let sleep_ms = DisplayOcSteadyTracker::next_sleep_ms(&state, trigger, screen_on);
        thread::sleep(Duration::from_millis(sleep_ms));
    }
    let _ = fs::remove_file(pid_file(env));
    log_line(env, "display_oc loop stopped");
    0
}
