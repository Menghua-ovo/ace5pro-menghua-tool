// SPDX-License-Identifier: GPL-2.0-only
// V3.3.0 阶段 4A：冰川硅碳电池「去虚标真健康度体检」只读采集。
// 100% 只读：不写任何 /proc、sysfs 或电量计校准节点；仅向模块自身 log_dir 写缓存。
// 依赖方向：batt_health -> {sys, config, units}（不依赖 webui，保持无环）。

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::sys::{parse_i64_strict, read_full, read_trimmed, write_atomic, SysEnv};
use crate::units::CellSeries;

pub const TERM_COEFF_CACHE_FILE: &str = ".dt_term_coeff_cache";
pub const CSV_HEALTH_CACHE_FILE: &str = ".csv_health_cache";

const TERM_MAX_GROUPS: usize = 512;
const TERM_MAX_BYTES: usize = 64 * 1024;
const CSV_MAX_EXAMINE: usize = 12;
const CSV_MAX_VALID: usize = 10;
const CSV_MAX_ROWS: usize = 50_000;

/// 一条 `deep_spec,term_coeff` 三元组（大端 `u32` + 两个两补码 `i32`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TermCoeff {
    pub vbat_uv: u32,
    pub fcc_offset: i32,
    pub soh_offset: i32,
}

/// `webui status` 传入的已筛选（非活动）历史 CSV 候选。
pub struct CsvCandidate<'a> {
    pub name: &'a str,
    pub path: &'a Path,
    pub size: u64,
    pub mtime: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CsvSession {
    pub raw_est_fcc_mah: f64,
    pub ir_mohm: Option<f64>,
}

struct CsvEntry {
    name: String,
    size: u64,
    mtime: i64,
    raw_fcc_milli: Option<i64>,
    ir_milli: Option<i64>,
}

impl CsvEntry {
    fn raw_est(&self) -> Option<f64> {
        self.raw_fcc_milli.map(|v| v as f64 / 1000.0)
    }

    fn ir(&self) -> Option<f64> {
        self.ir_milli.map(|v| v as f64 / 1000.0)
    }

    fn serialize(&self) -> String {
        format!(
            "F|{}|{}|{}|{}|{}\n",
            self.name,
            self.size,
            self.mtime,
            self.raw_fcc_milli
                .map_or_else(|| "-".to_string(), |v| v.to_string()),
            self.ir_milli
                .map_or_else(|| "-".to_string(), |v| v.to_string()),
        )
    }
}

#[derive(Default)]
struct CsvHealth {
    samples: usize,
    est_fcc: Option<f64>,
    avg_ir: Option<f64>,
}

// ───────────────────────── 纯函数（无 I/O，可离线单测） ─────────────────────────

/// 每 12 字节一组大端 `u32 (term_voltage) + i32 (fcc_coeff) + i32 (soh_coeff)`。
/// 实机 Oplus sm8750 设备树（`deep_spec,term_coeff`）以 mV（如 3000..=3300）存储，
/// 兼容 µV（2_000_000..=5_000_000）并统一归一化为 µV 供契约与前端展示。
pub(crate) fn parse_term_coeff(bytes: &[u8]) -> Vec<TermCoeff> {
    let groups = (bytes.len() / 12).min(TERM_MAX_GROUPS);
    let mut out = Vec::with_capacity(groups);
    for i in 0..groups {
        let b = &bytes[i * 12..i * 12 + 12];
        let raw_vbat = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        let vbat_uv = if (2_000..=5_000).contains(&raw_vbat) {
            raw_vbat * 1_000
        } else if (2_000_000..=5_000_000).contains(&raw_vbat) {
            raw_vbat
        } else {
            continue;
        };
        let fcc_offset = i32::from_be_bytes([b[4], b[5], b[6], b[7]]);
        let soh_offset = i32::from_be_bytes([b[8], b[9], b[10], b[11]]);
        if i64::from(fcc_offset).abs() > 20_000 || i64::from(soh_offset).abs() > 1_000 {
            continue;
        }
        out.push(TermCoeff {
            vbat_uv,
            fcc_offset,
            soh_offset,
        });
    }
    out
}

/// 对齐内核 `oplus_sili.c::oplus_gauge_term_voltage_vote_callback`：
/// 取不高于 `target_uv` 的最高档；若 `target_uv` 低于表最低档（如解容至 2800 mV < 3000 mV），
/// 内核不叠加补偿系数，返回当前电压的零偏移档（避免冤枉倒扣未虚标的真实健康度）。
/// V3.3.0 4F（B09）：区分“命中真实档位”与“低于起算档回退零系数档”。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TermLevelSource {
    Exact,
    BelowMin,
}

/// V3.3.0 4G（B09）：截止电压来源（供 `BATT_TERM_VBAT_SRC`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TermVbatSrc {
    Votable,
    Sysfs,
    Config,
    Default3100,
}

impl TermVbatSrc {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Votable => "votable",
            Self::Sysfs => "sysfs",
            Self::Config => "config",
            Self::Default3100 => "default_3100",
        }
    }
}

/// V3.3.0 4G（B09）：DT 截止系数表匹配方式（供 `BATT_TERM_TABLE_MATCH`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TermTableMatch {
    ExactModel,
    SingleFallback,
    ConsensusFallback,
    NoMatch,
}

impl TermTableMatch {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::ExactModel => "exact_model",
            Self::SingleFallback => "single_fallback",
            Self::ConsensusFallback => "consensus_fallback",
            Self::NoMatch => "none",
        }
    }
}

pub(crate) fn select_term_level_src(
    table: &[TermCoeff],
    target_uv: u32,
) -> Option<(TermCoeff, TermLevelSource)> {
    if table.is_empty() {
        return None;
    }
    let below = table
        .iter()
        .copied()
        .filter(|t| t.vbat_uv <= target_uv)
        .max_by_key(|t| t.vbat_uv);
    match below {
        Some(t) => Some((t, TermLevelSource::Exact)),
        None => Some((
            TermCoeff {
                vbat_uv: target_uv,
                fcc_offset: 0,
                soh_offset: 0,
            },
            TermLevelSource::BelowMin,
        )),
    }
}

#[cfg(test)]
pub(crate) fn select_term_level(table: &[TermCoeff], target_uv: u32) -> Option<TermCoeff> {
    select_term_level_src(table, target_uv).map(|(t, _)| t)
}

/// 枚举合法整数原值 `r ∈ 1..=100` 使 `(r + r*coeff/100).min(100) == compensated_soh`。
/// 返回 `[r_min, r_max]`（封顶态如 `soh_offset=5` 时为 `[96, 100]`）。
pub(crate) fn raw_soh_range(compensated_soh: i64, soh_offset: i32) -> Option<(i64, i64)> {
    if compensated_soh <= 0 || soh_offset == 0 {
        return None;
    }
    let coeff = i64::from(soh_offset);
    let mut min: Option<i64> = None;
    let mut max: Option<i64> = None;
    for r in 1..=100i64 {
        let comp = (r + (r * coeff) / 100).min(100);
        if comp == compensated_soh {
            if min.is_none() {
                min = Some(r);
            }
            max = Some(r);
        }
    }
    Some((min?, max?))
}

/// 反推未补偿 SOH（对齐内核 `oplus_configfs.c: min(raw + soh_coeff * raw / 100, 100)`）：
/// - `soh_offset == 0` 时直接返回表显值（限幅 100.0）；
/// - 未封顶（`< 100`）且 `soh_offset > 0` 时优先精确求解整数 `r ∈ 1..=100` 使
///   `r + (r * soh_offset) / 100 == compensated_soh`；无唯一整数解或封顶下界时回退浮点反除。
pub(crate) fn compute_raw_soh(compensated_soh: i64, soh_offset: i32) -> Option<f64> {
    if compensated_soh <= 0 {
        return None;
    }
    if soh_offset == 0 {
        return Some((compensated_soh as f64).min(100.0));
    }
    // V3.3.0 4F（纠偏 4）：封顶态用合法最小整数下界，保证与整数模型严格自洽。
    if compensated_soh >= 100 && soh_offset > 0 {
        if let Some((r_min, _)) = raw_soh_range(compensated_soh, soh_offset) {
            return Some(r_min as f64);
        }
    }
    if soh_offset > 0 && compensated_soh < 100 {
        let mut exact: Option<i64> = None;
        let coeff = i64::from(soh_offset);
        for r in 1..=100i64 {
            let comp = (r + (r * coeff) / 100).min(100);
            if comp == compensated_soh {
                if exact.is_some() {
                    exact = None;
                    break;
                }
                exact = Some(r);
            }
        }
        if let Some(r) = exact {
            return Some(r as f64);
        }
    }
    let factor = 1.0 + f64::from(soh_offset) / 100.0;
    if factor <= 0.05 {
        return None;
    }
    let raw = compensated_soh as f64 / factor;
    if !raw.is_finite() || raw <= 0.0 {
        return None;
    }
    Some(raw.min(100.0))
}

/// 表显封顶且存在正偏移时，反推结果只是下界估算。
pub(crate) fn soh_is_capped(compensated_soh: i64, soh_offset: i32) -> bool {
    compensated_soh >= 100 && soh_offset > 0
}

/// 反推未补偿 FCC（对齐内核 `oplus_configfs.c: batt_fcc + fcc_coeff * batt_soh / 100` 整数截断）。
pub(crate) fn compute_raw_fcc(
    compensated_fcc: i64,
    fcc_offset: i32,
    raw_soh: f64,
) -> Option<i64> {
    if compensated_fcc <= 0 || !raw_soh.is_finite() || raw_soh <= 0.0 {
        return None;
    }
    raw_fcc_for_raw_soh(compensated_fcc, fcc_offset, raw_soh.floor() as i64)
}

fn raw_fcc_for_raw_soh(compensated_fcc: i64, fcc_offset: i32, raw_soh_int: i64) -> Option<i64> {
    if compensated_fcc <= 0 {
        return None;
    }
    if fcc_offset == 0 {
        return Some(compensated_fcc);
    }
    let delta = (i64::from(fcc_offset) * raw_soh_int) / 100;
    let r = compensated_fcc - delta;
    if r > 0 {
        Some(r)
    } else {
        None
    }
}

/// `bcc_parms` 必须恰为 19 列；双电芯电压在列 6 / 列 11，合理区间 2500..=4700 mV。
pub(crate) fn parse_bcc_cells(raw: &str) -> (Option<i64>, Option<i64>) {
    let parts: Vec<&str> = raw.trim().split(',').collect();
    if parts.len() != 19 {
        return (None, None);
    }
    let cell = |idx: usize| -> Option<i64> {
        let v = parse_i64_strict(parts[idx].trim())?;
        if (2500..=4700).contains(&v) {
            Some(v)
        } else {
            None
        }
    };
    (cell(6), cell(11))
}

/// 部分机型 `batt_qmax` 以 ×10 上报；`ref` 取设计容量（不足 1000 回退 5000）。
pub(crate) fn normalize_qmax(raw: i64, design_cap: Option<i64>) -> Option<i64> {
    if raw <= 0 {
        return None;
    }
    let ref_cap = design_cap.filter(|&v| v >= 1000).unwrap_or(5000);
    let mut q = raw;
    let mut n = 0;
    while q >= ref_cap.saturating_mul(2) && n < 4 {
        q /= 10;
        n += 1;
    }
    if (500..=20_000).contains(&q) {
        Some(q)
    } else {
        None
    }
}

/// 从 `battery_log_head` / `battery_log_content` 提取 `batt_qmax`（含双芯均值）并归一化。
pub(crate) fn parse_qmax_logs(head: &str, content: &str, design_cap: Option<i64>) -> Option<i64> {
    let heads: Vec<&str> = head.trim().split(',').map(|s| s.trim()).collect();
    let vals: Vec<&str> = content.trim().split(',').map(|s| s.trim()).collect();
    let get = |name: &str| -> Option<i64> {
        let idx = heads.iter().position(|h| !h.is_empty() && *h == name)?;
        parse_i64_strict(vals.get(idx).copied().unwrap_or(""))
    };
    if let Some(v) = get("batt_qmax").or_else(|| get("qmax")) {
        return normalize_qmax(v, design_cap);
    }
    let a = get("batt_qmax0").or_else(|| get("qmax0"));
    let b = get("batt_qmax1").or_else(|| get("qmax1"));
    match (a, b) {
        (Some(x), Some(y)) => {
            let nx = normalize_qmax(x, design_cap)?;
            let ny = normalize_qmax(y, design_cap)?;
            let mean = (nx + ny + 1) / 2;
            if (500..=20_000).contains(&mean) {
                Some(mean)
            } else {
                None
            }
        }
        (Some(x), None) => normalize_qmax(x, design_cap),
        (None, Some(y)) => normalize_qmax(y, design_cap),
        (None, None) => None,
    }
}

/// 设计容量（µAh 自动 `/1000` 归一为 mAh）。
pub(crate) fn parse_design_cap(raw: &str) -> Option<i64> {
    let v = parse_i64_strict(raw.trim())?;
    if v <= 0 {
        return None;
    }
    let m = if v >= 100_000 { (v + 500) / 1000 } else { v };
    if (500..=20_000).contains(&m) {
        Some(m)
    } else {
        None
    }
}

fn first_int_after(s: &str) -> Option<i64> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            let mut k = start;
            while k > 0 && (bytes[k - 1] == b' ' || bytes[k - 1] == b'\t') {
                k -= 1;
            }
            if k > 0 && bytes[k - 1] == b'-' {
                return None;
            }
            return s[start..j].parse::<i64>().ok();
        }
        i += 1;
    }
    None
}

/// `/proc/charger/dec_cv_cc` 只读解析（mV，允许 0）。
/// 多键值行优先匹配 `fv_dec` / `dec_cv` / `cv`，避免误取 `dec_cc`。
pub(crate) fn parse_dec_cv_cc(raw: &str) -> Option<i64> {
    let line = raw.lines().map(str::trim).find(|l| !l.is_empty())?;
    let lower = line.to_ascii_lowercase();
    for key in ["fv_dec", "dec_cv", "cv"] {
        if let Some(pos) = lower.find(key) {
            if let Some(v) = first_int_after(&line[pos + key.len()..]) {
                return if (0..=500).contains(&v) { Some(v) } else { None };
            }
        }
    }
    let after = if let Some(pos) = line.find('=') {
        &line[pos + 1..]
    } else if let Some(pos) = line.find(':') {
        &line[pos + 1..]
    } else {
        line
    };
    let v = first_int_after(after)?;
    if (0..=500).contains(&v) {
        Some(v)
    } else {
        None
    }
}

pub(crate) fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = values.len();
    if n % 2 == 1 {
        Some(values[n / 2])
    } else {
        Some((values[n / 2 - 1] + values[n / 2]) / 2.0)
    }
}

/// 解析单个充电会话 CSV：梯形库仑积分 → 原始估算容量 + 链路阻抗中位数。
pub(crate) fn parse_csv_session(text: &str) -> Option<CsvSession> {
    let header = text.lines().next()?;
    let hdr: Vec<&str> = header.split(',').map(|s| s.trim()).collect();
    let has_header = hdr.contains(&"soc");
    let (c_ts, c_soc, c_vbat, c_ibat) = if has_header {
        (
            hdr.iter().position(|c| *c == "epoch").unwrap_or(0),
            hdr.iter().position(|c| *c == "soc").unwrap_or(1),
            hdr.iter().position(|c| *c == "vbat_mv").unwrap_or(2),
            hdr.iter().position(|c| *c == "ibat_ma").unwrap_or(3),
        )
    } else {
        (0, 1, 2, 3)
    };

    let mut rows = 0usize;
    let mut first_soc = 0i64;
    let mut last_soc = 0i64;
    let mut first_ts = 0.0f64;
    let mut last_ts = 0.0f64;
    let mut prev_ts = 0.0f64;
    let mut prev_v = 0.0f64;
    let mut prev_i = 0.0f64;
    let mut mah = 0.0f64;
    let mut ir: Vec<f64> = Vec::new();

    for (idx, raw) in text.lines().enumerate() {
        if idx == 0 && has_header {
            continue;
        }
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
        let get = |i: usize| -> &str { cols.get(i).copied().unwrap_or("") };
        if get(c_ts) == "init" || get(c_soc) == "init" {
            continue;
        }
        let Some(ts) = get(c_ts)
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0)
        else {
            continue;
        };
        let Some(soc) = parse_i64_strict(get(c_soc)).filter(|v| (0..=100).contains(v)) else {
            continue;
        };
        let Some(vbat) = get(c_vbat)
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0)
        else {
            continue;
        };
        let Some(ibat) = get(c_ibat).parse::<f64>().ok().filter(|v| v.is_finite()) else {
            continue;
        };

        if rows == 0 {
            first_ts = ts;
            first_soc = soc;
        } else {
            let dt = ts - prev_ts;
            if dt <= 0.0 || dt > 60.0 {
                return None;
            }
            mah += ((ibat.abs() + prev_i.abs()) * 0.5) * dt / 3600.0;
            let di = (ibat - prev_i).abs();
            if di >= 300.0 {
                let r = (vbat - prev_v).abs() / di * 1000.0;
                if (1.0..=500.0).contains(&r) {
                    ir.push(r);
                }
            }
        }
        rows += 1;
        if rows > CSV_MAX_ROWS {
            return None;
        }
        prev_ts = ts;
        prev_v = vbat;
        prev_i = ibat;
        last_soc = soc;
        last_ts = ts;
    }

    if rows < 20 {
        return None;
    }
    let dsoc = last_soc - first_soc;
    if dsoc < 30 || last_ts - first_ts < 300.0 {
        return None;
    }
    let raw_est = mah * 100.0 / dsoc as f64;
    if !(750.0..=8000.0).contains(&raw_est) {
        return None;
    }
    let ir_mohm = if ir.len() >= 5 {
        median(&mut ir)
    } else {
        None
    };
    Some(CsvSession {
        raw_est_fcc_mah: raw_est,
        ir_mohm,
    })
}

/// 2S 双电芯串联 CSV 同量纲对齐（放行令微调 1）。
pub(crate) fn align_est_fcc(raw: f64, series: CellSeries, ref_cap: Option<i64>) -> Option<f64> {
    let mut est = raw;
    let mut aligned = false;
    if series == CellSeries::S2 {
        // 2S 老化电池的整机 battery_fcc 可能跌破 4500 mAh（如 4386 mAh）；
        // 下限取 3600 仍高于常规单芯上报，且结合下方距离比较可避免单芯口径误翻倍。
        if let Some(rc) = ref_cap.filter(|&v| v >= 3600) {
            let dbl = raw * 2.0;
            if (dbl - rc as f64).abs() < (raw - rc as f64).abs() {
                est = dbl;
                aligned = true;
            }
        }
    }
    let ok = if aligned {
        (2500.0..=8000.0).contains(&est)
    } else {
        (1500.0..=8000.0).contains(&est)
    };
    if ok {
        Some(est)
    } else {
        None
    }
}

/// 非活动 CSV 候选集合的增量签名（FNV-1a 64 + 数量）。
pub(crate) fn csv_signature(files: &[CsvCandidate<'_>]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for f in files {
        for b in format!("{}|{}|{};", f.name, f.size, f.mtime).bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    format!("{:016x}|{}", h, files.len())
}

// ───────────────────────── 薄 I/O ─────────────────────────

fn read_capped(path: &Path, max: usize) -> Option<Vec<u8>> {
    let file = fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    file.take(max as u64).read_to_end(&mut buf).ok()?;
    Some(buf)
}

fn file_sig(path: &Path) -> Option<(i64, u64)> {
    let md = fs::metadata(path).ok()?;
    if !md.is_file() {
        return None;
    }
    let mtime = md
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as i64;
    Some((mtime, md.len()))
}

fn valid_batt_type(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub(crate) fn probe_term_coeff_path_kind(env: &SysEnv) -> (Option<PathBuf>, TermTableMatch) {
    let gauge_dir = env.dt_root.join("soc/oplus,mms_gauge");
    let batt_type = read_trimmed(&env.batt_dir.join("battery_type")).unwrap_or_default();
    if valid_batt_type(&batt_type) {
        let p = gauge_dir.join(&batt_type).join("deep_spec,term_coeff");
        if p.is_file() {
            return (Some(p), TermTableMatch::ExactModel);
        }
    }
    // V3.3.0 4F（B09）：多电池子节点无精确型号命中时，仅当所有候选表内容一致才采用，
    // 多表不一致一律 fail-closed 返回 None（不给出确定性匹配）。
    let mut candidates: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    if let Ok(rd) = fs::read_dir(&gauge_dir) {
        let mut dirs: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        for d in dirs.into_iter().take(64) {
            let p = d.join("deep_spec,term_coeff");
            if p.is_file() {
                if let Some(bytes) = read_capped(&p, TERM_MAX_BYTES) {
                    candidates.push((p, bytes));
                }
            }
        }
    }
    if candidates.len() == 1 {
        return (Some(candidates.remove(0).0), TermTableMatch::SingleFallback);
    }
    if candidates.len() > 1 {
        let first = &candidates[0].1;
        if candidates.iter().all(|(_, b)| b == first) {
            return (Some(candidates.remove(0).0), TermTableMatch::ConsensusFallback);
        }
        return (None, TermTableMatch::NoMatch);
    }
    let fallback = gauge_dir.join("deep_spec,term_coeff");
    if fallback.is_file() {
        (Some(fallback), TermTableMatch::SingleFallback)
    } else {
        (None, TermTableMatch::NoMatch)
    }
}

#[cfg(test)]
pub(crate) fn probe_term_coeff_path(env: &SysEnv) -> Option<PathBuf> {
    probe_term_coeff_path_kind(env).0
}

pub(crate) struct TermCache {
    boot_id: String,
    dt_root: String,
    path: Option<PathBuf>,
    mtime: i64,
    size: u64,
    table: Vec<TermCoeff>,
}

pub(crate) fn read_term_cache(env: &SysEnv) -> Option<TermCache> {
    let text = read_full(&env.log_dir.join(TERM_COEFF_CACHE_FILE))?;
    let mut lines = text.lines();
    let head = lines.next()?;
    let p: Vec<&str> = head.split('|').collect();
    if p.len() != 7 || p[0] != "v1" {
        return None;
    }
    let path = if p[3] == "-" {
        None
    } else {
        Some(PathBuf::from(p[3]))
    };
    let mtime = p[4].parse::<i64>().ok()?;
    let size = p[5].parse::<u64>().ok()?;
    let n = p[6].parse::<usize>().ok()?.min(TERM_MAX_GROUPS);
    let mut table = Vec::new();
    for _ in 0..n {
        let line = lines.next()?;
        let t = line.strip_prefix("T|")?;
        let q: Vec<&str> = t.split('|').collect();
        if q.len() != 3 {
            return None;
        }
        table.push(TermCoeff {
            vbat_uv: q[0].parse::<u32>().ok()?,
            fcc_offset: q[1].parse::<i32>().ok()?,
            soh_offset: q[2].parse::<i32>().ok()?,
        });
    }
    // V3.3.0 4F（B09）：核对声明组数——实际读取数必须等于声明值且不得有多余 `T|` 行。
    if table.len() != n || lines.any(|l| l.starts_with("T|")) {
        return None;
    }
    Some(TermCache {
        boot_id: p[1].to_string(),
        dt_root: p[2].to_string(),
        path,
        mtime,
        size,
        table,
    })
}

fn write_term_cache(
    env: &SysEnv,
    boot_id: &str,
    dt_root: &str,
    path: Option<&Path>,
    mtime: i64,
    size: u64,
    table: &[TermCoeff],
) {
    if env.dry_run {
        return;
    }
    let mut body = format!(
        "v1|{}|{}|{}|{}|{}|{}\n",
        boot_id,
        dt_root,
        path.map_or_else(|| "-".to_string(), |p| p.to_string_lossy().into_owned()),
        mtime,
        size,
        table.len()
    );
    for t in table {
        body.push_str(&format!(
            "T|{}|{}|{}\n",
            t.vbat_uv, t.fcc_offset, t.soh_offset
        ));
    }
    let _ = write_atomic(
        &env.log_dir.join(TERM_COEFF_CACHE_FILE),
        &body,
        0o644,
        false,
    );
}

fn read_term_file(path: &Path) -> Option<Vec<TermCoeff>> {
    let bytes = read_capped(path, TERM_MAX_BYTES)?;
    let table = parse_term_coeff(&bytes);
    if table.is_empty() {
        None
    } else {
        Some(table)
    }
}

fn term_coeff_table(env: &SysEnv) -> (Option<Vec<TermCoeff>>, TermTableMatch) {
    let boot_id = read_trimmed(&env.boot_id_file)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "noboot".to_string());
    let dt_root = env.dt_root.to_string_lossy().into_owned();
    let cached = read_term_cache(env);
    let hit = |path: Option<&Path>, mtime: i64, size: u64| -> Option<Vec<TermCoeff>> {
        let c = cached.as_ref()?;
        if c.boot_id != boot_id || c.dt_root != dt_root {
            return None;
        }
        if c.path.as_deref() != path || c.mtime != mtime || c.size != size {
            return None;
        }
        Some(c.table.clone())
    };
    let non_empty = |v: Vec<TermCoeff>| -> Option<Vec<TermCoeff>> {
        if v.is_empty() {
            None
        } else {
            Some(v)
        }
    };

    if let Some(p) = env.dt_term_coeff_file.clone() {
        let Some((mtime, size)) = file_sig(&p) else {
            return (None, TermTableMatch::NoMatch);
        };
        if let Some(t) = hit(Some(&p), mtime, size) {
            return (non_empty(t), TermTableMatch::ExactModel);
        }
        let table = read_term_file(&p).unwrap_or_default();
        // V3.3.0 4G（B09）：仅有效解析出表才落盘缓存，空表不写永久负缓存。
        if table.is_empty() {
            return (None, TermTableMatch::NoMatch);
        }
        write_term_cache(env, &boot_id, &dt_root, Some(&p), mtime, size, &table);
        return (Some(table), TermTableMatch::ExactModel);
    }

    let (probed_path, kind) = probe_term_coeff_path_kind(env);

    // 正向缓存命中快路径（同 boot_id + dt_root + 新探测路径一致 + mtime/size 且表非空）。
    // V3.6.0 BC06：必须核对当前探测出的 probed_path 与缓存 c.path 完全一致，避免设备型号/节点切换后返回陈旧表。
    if let Some(ref c) = cached {
        if c.boot_id == boot_id
            && c.dt_root == dt_root
            && !c.table.is_empty()
            && probed_path.as_deref() == c.path.as_deref()
            && c.path
                .as_deref()
                .is_some_and(|p| file_sig(p) == Some((c.mtime, c.size)))
        {
            return (Some(c.table.clone()), kind);
        }
    }

    match probed_path {
        Some(p) => {
            let Some((mtime, size)) = file_sig(&p) else {
                return (None, kind);
            };
            if let Some(t) = hit(Some(&p), mtime, size) {
                return (non_empty(t), kind);
            }
            let table = read_term_file(&p).unwrap_or_default();
            if table.is_empty() {
                return (None, kind);
            }
            write_term_cache(env, &boot_id, &dt_root, Some(&p), mtime, size, &table);
            (Some(table), kind)
        }
        // V3.3.0 4G（B09）：无表时不落盘负缓存，后续刷新可重新探测。
        None => (None, TermTableMatch::NoMatch),
    }
}

/// 从 `/proc/oplus-votable/GAUGE_TERM_VOLTAGE/status` 解析真实生效截止电压（mV）。
/// 例：`GAUGE_TERM_VOLTAGE: effective=DEBUG_FORCE_CLIENT type=Max v=2800` → `Some(2800)`。
pub(crate) fn parse_votable_effective_mv(status: &str) -> Option<u32> {
    for line in status.lines().rev() {
        let Some(pos) = line.rfind("effective=") else {
            continue;
        };
        for tok in line[pos..].split_whitespace() {
            if let Some(raw) = tok.strip_prefix("v=") {
                if let Some(v) = parse_i64_strict(raw.trim_end_matches(',')) {
                    if (2400..=3600).contains(&v) {
                        return Some(v as u32);
                    }
                }
            }
        }
    }
    None
}

fn term_target_uv(env: &SysEnv, cfg: &Config) -> (u32, TermVbatSrc) {
    let dir = env.vot_dir.join("GAUGE_TERM_VOLTAGE");
    // 1) 优先直读内核当前生效选票（无论由工具箱解容、原厂 DEEP_COUNT_VOTER 还是第三方设置）。
    if let Some(mv) = read_full(&dir.join("status")).and_then(|s| parse_votable_effective_mv(&s)) {
        return (mv * 1000, TermVbatSrc::Votable);
    }
    // 2) 回退同目录 force_active / force_val。
    if read_trimmed(&dir.join("force_active")).as_deref() == Some("1") {
        if let Some(v) = read_trimmed(&dir.join("force_val")).and_then(|s| parse_i64_strict(&s)) {
            if (2400..=3600).contains(&v) {
                return ((v as u32) * 1000, TermVbatSrc::Votable);
            }
        }
    }
    // 3) 回退工具箱配置。
    if cfg.shutdown_enable == 1
        && cfg.shutdown_term_enable == 1
        && (2400..=3600).contains(&cfg.gauge_term_voltage)
    {
        return ((cfg.gauge_term_voltage as u32) * 1000, TermVbatSrc::Config);
    }
    // 4) 回退 sysfs vbat_uv（真机实测为 mV，同时兼容 µV）。
    if let Some(v) = read_trimmed(&env.batt_dir.join("vbat_uv")).and_then(|s| parse_i64_strict(&s))
    {
        if (2400..=3600).contains(&v) {
            return ((v as u32) * 1000, TermVbatSrc::Sysfs);
        }
        if (2_400_000..=3_600_000).contains(&v) {
            return (v as u32, TermVbatSrc::Sysfs);
        }
    }
    (3_100_000, TermVbatSrc::Default3100)
}

fn design_cap(env: &SysEnv) -> Option<i64> {
    let candidates = [
        env.batt_dir.join("charge_full_design"),
        env.batt_dir.join("design_capacity"),
        env.batt_dir.join("batt_capacity_mah"),
        env.ps_batt_dir.join("charge_full_design"),
        env.ps_batt_dir.join("design_capacity"),
    ];
    for p in candidates {
        if let Some(v) = read_trimmed(&p).and_then(|s| parse_design_cap(&s)) {
            return Some(v);
        }
    }
    None
}

fn read_csv_cache(path: &Path) -> (String, Option<String>, Vec<CsvEntry>) {
    let Some(text) = read_full(path) else {
        return (String::new(), None, Vec::new());
    };
    let mut sig = None;
    let mut entries = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("v1|") {
            sig = Some(rest.trim().to_string());
        } else if let Some(rest) = line.strip_prefix("F|") {
            let p: Vec<&str> = rest.split('|').collect();
            if p.len() == 5 {
                if let (Ok(size), Ok(mtime)) = (p[1].parse::<u64>(), p[2].parse::<i64>()) {
                    entries.push(CsvEntry {
                        name: p[0].to_string(),
                        size,
                        mtime,
                        raw_fcc_milli: p[3].parse::<i64>().ok(),
                        ir_milli: p[4].parse::<i64>().ok(),
                    });
                }
            }
        }
    }
    (text, sig, entries)
}

fn compute_csv_entry<F>(f: &CsvCandidate<'_>, read_csv: &F) -> CsvEntry
where
    F: Fn(&Path) -> Option<String>,
{
    let session = read_csv(f.path).as_deref().and_then(parse_csv_session);
    CsvEntry {
        name: f.name.to_string(),
        size: f.size,
        mtime: f.mtime,
        raw_fcc_milli: session
            .as_ref()
            .map(|s| (s.raw_est_fcc_mah * 1000.0).round() as i64),
        ir_milli: session
            .as_ref()
            .and_then(|s| s.ir_mohm)
            .map(|v| (v * 1000.0).round() as i64),
    }
}

fn csv_health<F>(
    env: &SysEnv,
    series: CellSeries,
    files: &[CsvCandidate<'_>],
    ref_cap: Option<i64>,
    read_csv: F,
) -> CsvHealth
where
    F: Fn(&Path) -> Option<String>,
{
    let candidates: Vec<CsvCandidate<'_>> = files
        .iter()
        .take(CSV_MAX_EXAMINE)
        .map(|c| CsvCandidate {
            name: c.name,
            path: c.path,
            size: c.size,
            mtime: c.mtime,
        })
        .collect();
    let sig = csv_signature(&candidates);
    let cache_path = env.log_dir.join(CSV_HEALTH_CACHE_FILE);
    let (cached_raw, cached_sig, cached_entries) = read_csv_cache(&cache_path);

    let find_cached = |c: &CsvCandidate<'_>| -> Option<CsvEntry> {
        cached_entries
            .iter()
            .find(|e| e.name == c.name && e.size == c.size && e.mtime == c.mtime)
            .map(|e| CsvEntry {
                name: e.name.clone(),
                size: e.size,
                mtime: e.mtime,
                raw_fcc_milli: e.raw_fcc_milli,
                ir_milli: e.ir_milli,
            })
    };

    let mut results: Vec<CsvEntry> = Vec::with_capacity(candidates.len());
    let sig_hit = cached_sig.as_deref() == Some(sig.as_str());
    for c in &candidates {
        let entry = match find_cached(c) {
            Some(e) => Some(e),
            None if sig_hit => None,
            None => Some(compute_csv_entry(c, &read_csv)),
        };
        if let Some(e) = entry {
            results.push(e);
        }
    }
    if sig_hit && results.len() != candidates.len() {
        // 缓存残缺（被截断/写坏）时退回逐文件重算，保证结果完整。
        results.clear();
        for c in &candidates {
            results.push(compute_csv_entry(c, &read_csv));
        }
    }

    let mut body = format!("v1|{}\n", sig);
    for e in &results {
        body.push_str(&e.serialize());
    }
    if !env.dry_run && body != cached_raw {
        let _ = write_atomic(&cache_path, &body, 0o644, false);
    }

    let mut ests: Vec<f64> = Vec::new();
    let mut irs: Vec<f64> = Vec::new();
    for e in &results {
        if let Some(raw) = e.raw_est() {
            if let Some(est) = align_est_fcc(raw, series, ref_cap) {
                ests.push(est);
                if let Some(ir) = e.ir() {
                    irs.push(ir);
                }
                if ests.len() >= CSV_MAX_VALID {
                    break;
                }
            }
        }
    }
    let avg_ir = if irs.is_empty() {
        None
    } else {
        Some(irs.iter().sum::<f64>() / irs.len() as f64)
    };
    CsvHealth {
        samples: ests.len(),
        est_fcc: median(&mut ests),
        avg_ir,
    }
}

/// 供 `webui/csv.rs` 复用的整机参考容量（`battery_fcc` 优先，回退 `design_cap` 与 `battery_log.batt_fcc`）。
pub(crate) fn probe_ref_cap_mah(env: &SysEnv) -> Option<i64> {
    read_trimmed(&env.batt_dir.join("battery_fcc"))
        .and_then(|s| parse_i64_strict(&s))
        .filter(|&v| v > 0)
        .or_else(|| design_cap(env))
        .or_else(|| {
            crate::sys::read_battery_log(env)
                .map(|b| b.batt_fcc)
                .filter(|&v| v > 0)
        })
}

/// `webui status` 追加的 16 个 4A KV 行（不可用输出空值，布尔/计数输出 0）。
pub fn status_kv<F>(
    env: &SysEnv,
    cfg: &Config,
    series: CellSeries,
    csv_files: &[CsvCandidate<'_>],
    read_csv: F,
) -> String
where
    F: Fn(&Path) -> Option<String>,
{
    let (table, table_match) = term_coeff_table(env);
    let term_ok = table.is_some();
    let (target_uv, vbat_src) = term_target_uv(env, cfg);
    let (level, below_min) = match table
        .as_deref()
        .and_then(|t| select_term_level_src(t, target_uv))
    {
        Some((lv, src)) => (Some(lv), matches!(src, TermLevelSource::BelowMin)),
        None => (None, false),
    };

    let soh_comp = read_trimmed(&env.batt_dir.join("battery_soh"))
        .and_then(|s| parse_i64_strict(&s));
    let fcc_comp = read_trimmed(&env.batt_dir.join("battery_fcc"))
        .and_then(|s| parse_i64_strict(&s));

    let raw_soh = match (level, soh_comp) {
        (Some(lv), Some(s)) => compute_raw_soh(s, lv.soh_offset),
        _ => None,
    };
    let capped = match (level, soh_comp) {
        (Some(lv), Some(s)) => soh_is_capped(s, lv.soh_offset),
        _ => false,
    };
    // V3.3.0 4G（B08）：封顶态区间两端显式按数值重排（负系数防倒序），并输出差额区间。
    let (raw_fcc, raw_fcc_min, raw_fcc_max, fcc_delta, fcc_delta_min, fcc_delta_max) =
        match (level, fcc_comp, raw_soh) {
        (Some(lv), Some(f), Some(rs)) => {
            let capped_range = if capped {
                soh_comp.and_then(|s| raw_soh_range(s, lv.soh_offset))
            } else {
                None
            };
            match capped_range {
                Some((r_min, r_max)) => {
                    let a = raw_fcc_for_raw_soh(f, lv.fcc_offset, r_min);
                    let b = raw_fcc_for_raw_soh(f, lv.fcc_offset, r_max);
                    match (a, b) {
                        (Some(x), Some(y)) => {
                            let min_v = x.min(y);
                            let max_v = x.max(y);
                            let chosen = min_v;
                            let d1 = f - max_v;
                            let d2 = f - min_v;
                            (
                                Some(chosen),
                                Some(min_v),
                                Some(max_v),
                                Some(f - chosen),
                                Some(d1.min(d2)),
                                Some(d1.max(d2)),
                            )
                        }
                        _ => (None, None, None, None, None, None),
                    }
                }
                None => {
                    let v = compute_raw_fcc(f, lv.fcc_offset, rs);
                    let delta = v.map(|c| f - c);
                    (v, v, v, delta, delta, delta)
                }
            }
        }
        _ => (None, None, None, None, None, None),
    };

    let dcap = design_cap(env);
    let qmax = read_full(&env.head_file)
        .zip(read_full(&env.content_file))
        .and_then(|(head, content)| parse_qmax_logs(&head, &content, dcap));

    let (cell1, cell2) = read_trimmed(&env.bcc_parms_file)
        .map(|s| parse_bcc_cells(&s))
        .unwrap_or((None, None));
    let cell_diff = match (cell1, cell2) {
        (Some(a), Some(b)) => Some((a - b).abs()),
        _ => None,
    };

    let fv_dec = read_capped(&env.dec_cv_cc_file, 4096)
        .and_then(|b| String::from_utf8(b).ok())
        .and_then(|s| parse_dec_cv_cc(&s));

    let ref_cap = fcc_comp.filter(|&v| v > 0).or(dcap);
    let csv = csv_health(env, series, csv_files, ref_cap, read_csv);

    let opt_i = |v: Option<i64>| v.map_or_else(String::new, |n| n.to_string());
    let mut out = String::with_capacity(512);
    out.push_str(&format!("BATT_DESIGN_CAP={}\n", opt_i(dcap)));
    out.push_str(&format!("BATT_TERM_COEFF_OK={}\n", u8::from(term_ok)));
    out.push_str(&format!(
        "BATT_TERM_VBAT_UV={}\n",
        level.map_or_else(String::new, |l| l.vbat_uv.to_string())
    ));
    out.push_str(&format!(
        "BATT_TERM_FCC_OFFSET={}\n",
        level.map_or_else(String::new, |l| l.fcc_offset.to_string())
    ));
    out.push_str(&format!(
        "BATT_TERM_SOH_OFFSET={}\n",
        level.map_or_else(String::new, |l| l.soh_offset.to_string())
    ));
    out.push_str(&format!("BATT_TERM_BELOW_MIN={}\n", u8::from(below_min)));
    out.push_str(&format!(
        "BATT_RAW_SOH={}\n",
        raw_soh.map_or_else(String::new, |v| format!("{:.1}", v))
    ));
    out.push_str(&format!("BATT_RAW_SOH_CAPPED={}\n", u8::from(capped)));
    out.push_str(&format!("BATT_RAW_FCC={}\n", opt_i(raw_fcc)));
    out.push_str(&format!("BATT_RAW_FCC_MIN={}\n", opt_i(raw_fcc_min)));
    out.push_str(&format!("BATT_RAW_FCC_MAX={}\n", opt_i(raw_fcc_max)));
    out.push_str(&format!("BATT_FCC_ACTUAL_DELTA={}\n", opt_i(fcc_delta)));
    out.push_str(&format!("BATT_FCC_DELTA_MIN={}\n", opt_i(fcc_delta_min)));
    out.push_str(&format!("BATT_FCC_DELTA_MAX={}\n", opt_i(fcc_delta_max)));
    out.push_str(&format!("BATT_TERM_VBAT_SRC={}\n", vbat_src.as_str()));
    out.push_str(&format!(
        "BATT_TERM_TABLE_MATCH={}\n",
        table_match.as_str()
    ));
    out.push_str(&format!("BATT_QMAX_MAH={}\n", opt_i(qmax)));
    out.push_str(&format!("CELL1_MV={}\n", opt_i(cell1)));
    out.push_str(&format!("CELL2_MV={}\n", opt_i(cell2)));
    out.push_str(&format!("CELL_DIFF_MV={}\n", opt_i(cell_diff)));
    out.push_str(&format!("BATT_FV_DEC_MV={}\n", opt_i(fv_dec)));
    out.push_str(&format!(
        "CSV_EST_FCC_MAH={}\n",
        csv.est_fcc.map_or_else(String::new, |v| (v.round() as i64).to_string())
    ));
    out.push_str(&format!("CSV_EST_SAMPLES={}\n", csv.samples));
    out.push_str(&format!(
        "CSV_AVG_IR_MOHM={}\n",
        csv.avg_ir.map_or_else(String::new, |v| format!("{:.1}", v))
    ));
    out
}
