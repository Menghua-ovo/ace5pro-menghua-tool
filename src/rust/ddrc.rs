// SPDX-License-Identifier: GPL-2.0-only
// Read-only OPlus `ddrc_strategy` Device Tree probe (factory shutdown/termination voltages),
// plus independent-module conflict detection (`uvctl` / `uv2800`) and the 50 mV low-vbat guard.

use std::fs;
use std::path::{Path, PathBuf};

use crate::sys::{parse_i64_strict, read_trimmed, SysEnv};
use crate::units::CellSeries;

/// Fallback factory shutdown voltage when no `ddrc_strategy` table is available (mV).
pub const DD_DEFAULT_ORIG_MV: i64 = 3000;
/// Minimum headroom above target/vendor shutdown threshold required before raising it (mV).
pub const UV_LOW_VBAT_GUARD_MARGIN_MV: i64 = 50;

/// Compact read-only summary of the DT `ddrc_strategy` fresh baseline.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DtDdrcSummary {
    pub has_ddrc: bool,
    pub orig_v0_mv: Option<i64>,
    pub orig_v1_mv: Option<i64>,
    pub ddrc_rel: String,
}

fn dt_node_enabled(dir: &Path) -> bool {
    match fs::read(dir.join("status")) {
        Ok(b) => {
            let s = String::from_utf8_lossy(&b);
            let s = s.trim_matches(|c: char| c == '\0' || c.is_whitespace());
            !(s == "disabled" || s == "fail")
        }
        Err(_) => true,
    }
}

/// Parse a 16-byte-per-row DDRC strategy table (cycle_thr, vbat0, vbat1, reserved) big-endian.
/// Returns `(cycle_thr, vbat0_mv, vbat1_mv)` rows; rejects non-aligned or out-of-range tables.
fn parse_ddrc_table(bytes: &[u8]) -> Option<Vec<(u32, i64, i64)>> {
    if bytes.is_empty() || bytes.len() % 16 != 0 || bytes.len() > 8192 {
        return None;
    }
    let mut rows = Vec::new();
    let mut prev_f0: Option<u32> = None;
    for (i, c) in bytes.chunks_exact(16).enumerate() {
        let f0 = u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        let v0 = u32::from_be_bytes([c[4], c[5], c[6], c[7]]);
        let v1 = u32::from_be_bytes([c[8], c[9], c[10], c[11]]);
        if !(2000..=5000).contains(&v0) || !(2000..=5000).contains(&v1) {
            return None;
        }
        if i == 0 && f0 != 0 {
            return None;
        }
        if prev_f0.is_some_and(|p| f0 < p) {
            return None;
        }
        prev_f0 = Some(f0);
        rows.push((f0, v0 as i64, v1 as i64));
    }
    Some(rows)
}

/// 在一个 `mms_gauge` 节点下找一个启用的 `ddrc_strategy[_0]`。
fn ddrc_child_of(node: &Path) -> Option<PathBuf> {
    for sub in ["ddrc_strategy", "ddrc_strategy_0"] {
        let cand = node.join(sub);
        if cand.is_dir() && dt_node_enabled(&cand) {
            return Some(cand);
        }
    }
    None
}

/// `mms_gauge` 节点本身或其直接子节点下是否存在启用的 `ddrc_strategy[_0]`。
fn gauge_has_ddrc(dir: &Path) -> bool {
    if ddrc_child_of(dir).is_some() {
        return true;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|e| {
        e.file_type().is_ok_and(|t| t.is_dir())
            && dt_node_enabled(&e.path())
            && ddrc_child_of(&e.path()).is_some()
    })
}

fn find_gauge_dir(dir: &Path, depth: usize) -> Option<PathBuf> {
    if depth > 4 || !dt_node_enabled(dir) {
        return None;
    }
    if let Some(name) = dir.file_name().and_then(|n| n.to_str()) {
        if name.contains("mms_gauge") && gauge_has_ddrc(dir) {
            return Some(dir.to_path_buf());
        }
    }
    let entries = fs::read_dir(dir).ok()?;
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    dirs.sort();
    for d in dirs {
        if let Some(found) = find_gauge_dir(&d, depth + 1) {
            return Some(found);
        }
    }
    None
}

/// 定位 `mms_gauge` 节点（快路径优先，失败再做深度 ≤4 的有界递归）。
fn locate_gauge_dir(dt_root: &Path) -> Option<PathBuf> {
    for rel in [
        "soc/oplus,mms_gauge",
        "oplus,mms_gauge",
        "soc/oplus_chg/oplus,mms_gauge",
    ] {
        let cand = dt_root.join(rel);
        if cand.is_dir() && dt_node_enabled(&cand) && gauge_has_ddrc(&cand) {
            return Some(cand);
        }
    }
    if dt_root.is_dir() {
        return find_gauge_dir(dt_root, 0);
    }
    None
}

/// 定位权威 `ddrc_strategy` 目录。
///
/// 优先级（镜像 OEM `oplus_get_node_by_type` = `of_get_child_by_name` + 父节点回退）：
/// 1. `<mms_gauge>/<battery_type>/ddrc_strategy[_0]`（`battery_type` 匹配时）；
/// 2. `battery_type` 已知但无匹配子节点 → 回退 `<mms_gauge>/ddrc_strategy[_0]`
///    （兼容 `RMX5200` 等「父节点 v2 + 子节点 v1」混合 DTBO）；
/// 3. 仅有子节点候选且 `battery_type` 未知/多候选 → fail-closed（不猜）；
/// 4. 找不到 `mms_gauge` 时保留既有 `walk` 兜底（仍需 `mms_gauge` 祖先，诱饵目录仍被过滤）。
fn find_ddrc_dir(dt_root: &Path, batt_type: Option<&str>) -> Option<PathBuf> {
    if let Some(gauge) = locate_gauge_dir(dt_root) {
        if let Some(bt) = batt_type.filter(|s| !s.is_empty()) {
            let bdir = gauge.join(bt);
            if bdir.is_dir() && dt_node_enabled(&bdir) {
                if let Some(hit) = ddrc_child_of(&bdir) {
                    return Some(hit);
                }
            }
            if let Some(top) = ddrc_child_of(&gauge) {
                return Some(top);
            }
        } else if let Some(top) = ddrc_child_of(&gauge) {
            return Some(top);
        }
        // 子节点候选：battery_type 未知时多候选 fail-closed；已知时只接受同名子节点。
        let mut child_hits: Vec<(String, PathBuf)> = Vec::new();
        if let Ok(entries) = fs::read_dir(&gauge) {
            for ent in entries.flatten() {
                if !ent.file_type().is_ok_and(|t| t.is_dir()) {
                    continue;
                }
                let name = ent.file_name().to_string_lossy().into_owned();
                if name.starts_with("ddrc_strategy") || !dt_node_enabled(&ent.path()) {
                    continue;
                }
                if let Some(hit) = ddrc_child_of(&ent.path()) {
                    child_hits.push((name, hit));
                }
            }
        }
        child_hits.sort_by(|a, b| a.0.cmp(&b.0));
        if child_hits.len() == 1 && batt_type.is_none() {
            return Some(child_hits.remove(0).1);
        }
        // 已定位到 mms_gauge 却无可信 ddrc_strategy：fail-closed，绝不猜其它电芯子表。
        return None;
    }
    fn walk(dir: &Path, depth: usize, in_gauge: bool) -> Option<PathBuf> {
        if depth > 6 || !dt_node_enabled(dir) {
            return None;
        }
        let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let gauge = in_gauge || name.contains("mms_gauge");
        if gauge && (name == "ddrc_strategy" || name == "ddrc_strategy_0") {
            return Some(dir.to_path_buf());
        }
        let entries = fs::read_dir(dir).ok()?;
        let mut dirs: Vec<PathBuf> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.path())
            .collect();
        dirs.sort();
        for d in dirs {
            if let Some(found) = walk(&d, depth + 1, gauge) {
                return Some(found);
            }
        }
        None
    }
    walk(dt_root, 0, false)
}

fn room_temp_table(ddrc_dir: &Path, batt_type: Option<&str>) -> Option<PathBuf> {
    const RATIO_DIRS: [&str; 6] = [
        "strategy_ratio_range_min",
        "strategy_ratio_range_low",
        "strategy_ratio_range_mid_low",
        "strategy_ratio_range_mid",
        "strategy_ratio_range_mid_high",
        "strategy_ratio_range_high",
    ];
    const TEMPS: [&str; 9] = [
        "strategy_temp_4",
        "strategy_temp_normal",
        "strategy_temp_3",
        "strategy_temp_2",
        "strategy_temp_1",
        "strategy_temp_0",
        "strategy_temp_cold",
        "strategy_temp_cool",
        "strategy_temp_warm",
    ];
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(bt) = batt_type.filter(|s| !s.is_empty()) {
        roots.push(ddrc_dir.join(bt));
    }
    roots.push(ddrc_dir.to_path_buf());
    for root in roots {
        for r in RATIO_DIRS {
            for t in TEMPS {
                let p = root.join(r).join(t);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn read_battery_type(env: &SysEnv) -> Option<String> {
    let raw = read_trimmed(&env.batt_dir.join("battery_type"))?;
    let t = raw.trim();
    if t.is_empty()
        || t.contains('/')
        || t.contains('\\')
        || t.contains("..")
        || !t
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return None;
    }
    Some(t.to_string())
}

fn read_cycle_count(env: &SysEnv) -> Option<i64> {
    read_trimmed(&env.batt_dir.join("battery_cc"))
        .and_then(|s| parse_i64_strict(&s))
        .filter(|&v| v >= 0)
        .or_else(|| {
            read_trimmed(&env.ps_batt_dir.join("cycle_count"))
                .and_then(|s| parse_i64_strict(&s))
                .filter(|&v| v >= 0)
        })
}

/// Read-only probe of the DT `ddrc_strategy` live factory baseline.
/// - cycle count available: last row with `cycle_thr <= cycle` (or first row if all larger);
/// - cycle count unavailable: conservative `max(v0)` / `max(v1)` over all rows (never underestimate).
pub fn probe_ddrc_summary(env: &SysEnv) -> DtDdrcSummary {
    let batt_type = read_battery_type(env);
    let Some(ddrc_dir) = find_ddrc_dir(&env.dt_root, batt_type.as_deref()) else {
        return DtDdrcSummary::default();
    };
    let ddrc_rel = ddrc_dir
        .strip_prefix(&env.dt_root)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut summary = DtDdrcSummary {
        has_ddrc: true,
        orig_v0_mv: None,
        orig_v1_mv: None,
        ddrc_rel,
    };
    let Some(tbl) = room_temp_table(&ddrc_dir, batt_type.as_deref()) else {
        return summary;
    };
    let Ok(bytes) = fs::read(&tbl) else {
        return summary;
    };
    let Some(rows) = parse_ddrc_table(&bytes) else {
        return summary;
    };
    let (v0, v1) = match read_cycle_count(env) {
        Some(cycle) => {
            let mut chosen: Option<(i64, i64)> = None;
            for (thr, a, b) in &rows {
                if *thr <= cycle as u32 {
                    chosen = Some((*a, *b));
                }
            }
            chosen.unwrap_or((rows[0].1, rows[0].2))
        }
        None => {
            let mut max0 = rows[0].1;
            let mut max1 = rows[0].2;
            for (_, a, b) in &rows {
                max0 = max0.max(*a);
                max1 = max1.max(*b);
            }
            (max0, max1)
        }
    };
    summary.orig_v0_mv = Some(v0);
    summary.orig_v1_mv = Some(v1);
    summary
}

/// `max(orig_v0, orig_v1)` fallback 3000 mV — the factory shutdown threshold used when
/// disabling the unlock (restore direction).
pub fn factory_restore_target_mv(summary: &DtDdrcSummary) -> i64 {
    summary
        .orig_v0_mv
        .into_iter()
        .chain(summary.orig_v1_mv)
        .max()
        .unwrap_or(DD_DEFAULT_ORIG_MV)
}

/// Maximum enabled non-`DEBUG_FORCE_CLIENT` voter value in a shutdown-voltage `status` file.
fn status_voter_max(status_path: &Path) -> Option<i64> {
    let content = fs::read_to_string(status_path).ok()?;
    let mut max_v: Option<i64> = None;
    for line in content.lines() {
        if line.contains("effective=") || line.contains("DEBUG_FORCE_CLIENT") {
            continue;
        }
        let mut enabled = false;
        let mut val: Option<i64> = None;
        for tok in line.split(|c: char| c.is_whitespace() || c == ',' || c == '\t') {
            if tok == "en=1" {
                enabled = true;
            } else if let Some(rest) = tok.strip_prefix("v=") {
                val = rest.trim().parse::<i64>().ok();
            }
        }
        let v = if enabled { val } else { None };
        if let Some(v) = v.filter(|&v| v > 0) {
            max_v = Some(max_v.map_or(v, |m| m.max(v)));
        }
    }
    max_v
}

/// Final restore target: `max(factory_restore_target_mv, enabled vendor voters from
/// GAUGE_SHUTDOWN_VOLTAGE/status and TARGET_SHUTDOWN_VOLTAGE/status)` (double safety net).
pub fn effective_restore_target_mv(env: &SysEnv, summary: &DtDdrcSummary) -> i64 {
    let mut target = factory_restore_target_mv(summary);
    for node in ["GAUGE_SHUTDOWN_VOLTAGE", "TARGET_SHUTDOWN_VOLTAGE"] {
        if let Some(v) = status_voter_max(&env.vot_dir.join(node).join("status")) {
            target = target.max(v);
        }
    }
    target
}

/// Independent shutdown-voltage module conflict detection: `uvctl` / `uv2800`.
pub fn uv_conflict(env: &SysEnv) -> &'static str {
    let root = env
        .mod_dir
        .parent()
        .unwrap_or_else(|| Path::new("/data/adb/modules"));
    for (name, tag) in [("uvctl", "uvctl"), ("uv2800", "uv2800")] {
        let d = root.join(name);
        if d.is_dir() && !d.join("disable").exists() && !d.join("remove").exists() {
            return tag;
        }
    }
    "none"
}

/// 50 mV low-voltage guard: allow writing `target_eff_mv` only when live single-cell `vbat_mv`
/// has at least 50 mV headroom (or is unavailable -> fail-closed for raising/restore directions).
pub fn low_vbat_guard_allow(vbat_mv: i64, target_eff_mv: i64) -> bool {
    vbat_mv > 0 && vbat_mv >= target_eff_mv + UV_LOW_VBAT_GUARD_MARGIN_MV
}

/// Read live single-cell battery voltage (mV).
/// Priority: `power_supply/battery/voltage_now` (2S pack disambiguation: `4701..=9400 mV`
/// halved for `S2`), fallback `battery_log.vbat_mv`. Result clamped to `2000..=4700 mV`.
pub fn read_live_vbat_cell_mv(env: &SysEnv, cell_series: CellSeries) -> Option<i64> {
    if let Some(raw) = read_trimmed(&env.ps_batt_dir.join("voltage_now"))
        .and_then(|s| parse_i64_strict(&s))
        .filter(|&v| v > 0)
    {
        let mv = if raw > 20_000 { raw / 1000 } else { raw };
        let cell_mv = if mv <= 4700 {
            Some(mv)
        } else if cell_series == CellSeries::S2 && mv <= 9400 {
            Some(mv / 2)
        } else {
            None
        };
        if let Some(v) = cell_mv.filter(|&v| (2000..=4700).contains(&v)) {
            return Some(v);
        }
    }
    crate::sys::read_battery_log(env)
        .map(|b| b.vbat_mv)
        .filter(|&v| (2000..=4700).contains(&v))
}
