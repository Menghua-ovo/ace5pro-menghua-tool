// SPDX-License-Identifier: GPL-2.0-only
// WebUI 充电会话 CSV 读写与清理命令：csv_read / csv_delete / csv_prune_empty / csv_sessions。

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::batt_health::{align_est_fcc, probe_ref_cap_mah};
use crate::config::load_config_and_policy;
use crate::sys::{
    find_cmd, find_module_pids_fast, parse_i64_strict, parse_u64_strict, read_full, write_atomic,
    SysEnv,
};
use crate::units::{CellMa, CellMv, CellSeries};

use super::err_out;
use super::timeline::sanitize_tl_field;

const SESSION_NOTE_MAX_CHARS: usize = 80;
const SESSION_NOTES_MAX_ENTRIES: usize = 200;
const CSV_BOOKMARKS_MAX: usize = 12;

/// 清洗用户会话备注：去除 `\r\n` 与控制字符，保留 `#` 等普通文本，限 80 个 Unicode 字符。
pub(crate) fn sanitize_session_note(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|&c| c != '\r' && c != '\n' && !c.is_control())
        .collect();
    cleaned.trim().chars().take(SESSION_NOTE_MAX_CHARS).collect()
}

fn load_session_notes_ordered(env: &SysEnv) -> std::io::Result<Vec<(String, String)>> {
    let path = env.session_notes_file();
    let txt = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut out: Vec<(String, String)> = Vec::new();
    for raw in txt.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let k = k.trim();
            if !validate_csv_name(k) {
                continue;
            }
            let note = sanitize_session_note(v);
            if note.is_empty() {
                continue;
            }
            out.retain(|(ek, _)| ek != k);
            out.push((k.to_string(), note));
        }
    }
    Ok(out)
}

pub(crate) fn load_session_notes_map(env: &SysEnv) -> HashMap<String, String> {
    load_session_notes_ordered(env)
        .unwrap_or_default()
        .into_iter()
        .collect()
}

pub fn cmd_csv_note_set(env: &SysEnv, args: &[String]) -> (i32, String) {
    let bn = args.first().map(|s| s.as_str()).unwrap_or("").trim();
    if !validate_csv_name(bn) {
        return (1, err_out("invalid_filename", None));
    }
    let raw_note = if args.len() > 1 {
        args[1..].join(" ")
    } else {
        String::new()
    };
    let note = sanitize_session_note(&raw_note);
    let mut notes = match load_session_notes_ordered(env) {
        Ok(v) => v,
        Err(_) => return (1, err_out("read_failed", None)),
    };
    notes.retain(|(k, _)| k != bn);
    if !note.is_empty() {
        notes.push((bn.to_string(), note.clone()));
    }
    // 超过 200 条上限时：优先淘汰对应磁盘 CSV 已不存在的孤儿条目，仍超则淘汰最旧条目。
    if notes.len() > SESSION_NOTES_MAX_ENTRIES {
        let mut excess = notes.len() - SESSION_NOTES_MAX_ENTRIES;
        let mut pruned: Vec<(String, String)> = Vec::with_capacity(notes.len());
        for (k, v) in notes {
            if excess > 0 && k != bn && !env.log_dir.join(&k).is_file() {
                excess -= 1;
                continue;
            }
            pruned.push((k, v));
        }
        if pruned.len() > SESSION_NOTES_MAX_ENTRIES {
            let drop_n = pruned.len() - SESSION_NOTES_MAX_ENTRIES;
            pruned.drain(0..drop_n);
        }
        notes = pruned;
    }
    let path = env.session_notes_file();
    if notes.is_empty() {
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return (1, err_out("write_failed", None)),
        }
    } else {
        let mut body = String::with_capacity(notes.len() * 48);
        for (k, v) in &notes {
            body.push_str(k);
            body.push('=');
            body.push_str(v);
            body.push('\n');
        }
        if write_atomic(&path, &body, 0o644, true).is_err() {
            return (1, err_out("write_failed", None));
        }
    }
    (0, format!("RESULT=ok\nFILE={}\nNOTE={}\n", bn, note))
}

fn is_charge_limit_bookmark_note(note: &str) -> bool {
    let up = note.to_ascii_uppercase();
    up.starts_with("CHARGE_LIMIT")
        || up.starts_with("APP_BYPASS")
        || up.starts_with("PLC_BYPASS")
        || up.starts_with("DONE_FULL")
        || up.starts_with("TERMINATE")
}

fn is_thermal_bookmark_note(note: &str) -> bool {
    let up = note.to_ascii_uppercase();
    up.starts_with("HIGH_TEMP")
        || up.starts_with("TFG_PROTECT")
        || up.starts_with("THERMAL_DERATE")
}

pub fn validate_csv_name(bn: &str) -> bool {
    // 新旧前缀三兼容：V2.x 为 `menghua_ace5pro-run-*`，V3.4.0 起可兼容 `menghua_tempo-run-*`，
    // V3.0 起为 `cvchg-run-*`；
    // 刷前留存的历史曲线（195 份）必须继续可列出/读取/删除/打包。
    let rest = if let Some(rest) = bn.strip_prefix("cvchg-run-") {
        rest
    } else if let Some(rest) = bn.strip_prefix("menghua_tempo-run-") {
        rest
    } else if let Some(rest) = bn.strip_prefix("menghua_ace5pro-run-") {
        rest
    } else {
        return false;
    };
    let stem = if let Some(s) = rest.strip_suffix(".csv.gz") {
        s
    } else if let Some(s) = rest.strip_suffix(".csv") {
        s
    } else {
        return false;
    };
    !stem.is_empty() && stem.len() <= 20 && stem.bytes().all(|b| b.is_ascii_digit())
}

pub(crate) fn list_csv_files_sorted(log_dir: &Path, plain_only: bool) -> Vec<(String, PathBuf, u64, i64)> {
    let mut out = Vec::new();
    let entries = match fs::read_dir(log_dir) {
        Ok(e) => e,
        Err(_) => return out,
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let bn = match p.file_name().and_then(|s| s.to_str()) {
            Some(s) => s.to_string(),
            None => continue,
        };
        if !validate_csv_name(&bn) {
            continue;
        }
        if plain_only && bn.ends_with(".gz") {
            continue;
        }
        if let Ok(meta) = fs::metadata(&p) {
            out.push((bn, p, meta.len(), meta.mtime()));
        }
    }
    // Sort by mtime descending, tie-break by filename descending
    out.sort_by(|a, b| b.3.cmp(&a.3).then_with(|| b.0.cmp(&a.0)));
    out
}

pub(crate) fn read_csv_text(path: &Path) -> Option<String> {
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    if name.ends_with(".gz") {
        let out = Command::new(find_cmd("gzip"))
            .arg("-dc")
            .arg(path)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        fs::read_to_string(path).ok()
    }
}

/// V3.3.0 4G（A08）：真实数据采样行数——跳过空行、CSV 表头行、`#` 注释行与 `init` 初始化行。
pub(crate) fn csv_data_rows(text: &str) -> usize {
    text.lines()
        .filter(|raw| {
            let l = raw.trim();
            if l.is_empty() || l.starts_with('#') {
                return false;
            }
            let mut cols = l.split(',');
            let c0 = cols.next().unwrap_or("").trim();
            let c1 = cols.next().unwrap_or("").trim();
            if c0.eq_ignore_ascii_case("epoch")
                || c0.eq_ignore_ascii_case("timestamp")
                || c0.eq_ignore_ascii_case("ts")
                || c0.eq_ignore_ascii_case("time")
            {
                return false;
            }
            if c0.eq_ignore_ascii_case("init") || c1.eq_ignore_ascii_case("init") {
                return false;
            }
            true
        })
        .count()
}

/// V3.3.0 4G（A08）：读取或 `gzip -dc` 失败返回 `None`，调用方绝不当作 `0` 行处理。
pub(crate) fn count_csv_rows(path: &Path) -> Option<usize> {
    read_csv_text(path).map(|text| csv_data_rows(&text))
}

/// V3.6.0 MHT-P1-17：5 列 CSV 摘要与 `#v3` 轻量缓存（旧 `#v2`/无版本缓存自动作废重建）。
const CSV_CACHE_HEADER: &str = "#v3";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CsvCachedSummary {
    pub size: u64,
    pub mtime: i64,
    pub rows: usize,
    /// 未翻倍前的库仑积分估算满充容量 × 10（0.1 mAh；不满足 `rows>=20 && ΔSOC>=20 && mah>0` 时为 0）。
    pub raw_est_x10: i64,
    /// 峰值电池温度（0.1 °C，无有效数据时为 0）。
    pub peak_temp_01c: i64,
    /// 单芯峰值电压（mV，与 `cmd_csv_read` `MAX_VBAT_MV` 一致，无有效数据时为 0）。
    pub peak_vbat_mv: i64,
    /// `init` 行记录的串联拓扑（1 或 2；0 = 未记录，回退当前 `policy.cell_series`）。
    pub init_series: u8,
}

pub(crate) fn summarize_csv_text(text: &str) -> CsvCachedSummary {
    let mut rows = 0usize;
    let mut init_series = 0u8;
    let mut prev_ts = -1.0f64;
    let mut prev_i = 0.0f64;
    let mut first_soc = 0.0f64;
    let mut last_soc = 0.0f64;
    let mut mah = 0.0f64;
    let mut max_temp_01c: i64 = 0;
    let mut max_vbat_mv: i64 = 0;

    for (line_no, raw_line) in text.lines().enumerate() {
        let l = raw_line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = l.split(',').map(str::trim).collect();
        let c0 = cols.first().copied().unwrap_or("");
        let c1 = cols.get(1).copied().unwrap_or("");
        if line_no == 0
            && (c0.eq_ignore_ascii_case("epoch")
                || c0.eq_ignore_ascii_case("timestamp")
                || c0.eq_ignore_ascii_case("ts")
                || c0.eq_ignore_ascii_case("time"))
        {
            continue;
        }
        if c0.eq_ignore_ascii_case("epoch")
            || c0.eq_ignore_ascii_case("timestamp")
            || c0.eq_ignore_ascii_case("ts")
            || c0.eq_ignore_ascii_case("time")
        {
            continue;
        }
        if c0.eq_ignore_ascii_case("init") || c1.eq_ignore_ascii_case("init") {
            if rows == 0 && init_series == 0 {
                for cell in cols.iter().skip(2) {
                    if let Some(s) = parse_csv_init_series(cell) {
                        init_series = s;
                        break;
                    }
                }
            }
            continue;
        }
        // 数据行计数与 `csv_data_rows` 保持一致；指标提取仅在列合法且时间戳单调时累计。
        rows += 1;
        if cols.len() < 5 {
            continue;
        }
        let Ok(ts) = c0.parse::<f64>() else {
            continue;
        };
        if !ts.is_finite() || ts < 0.0 {
            continue;
        }
        let Some(soc_u) = parse_u64_strict(c1).filter(|&v| v <= 100) else {
            continue;
        };
        let Some(vbat_u) = parse_u64_strict(cols[2]).filter(|&v| v > 0) else {
            continue;
        };
        if prev_ts >= 0.0 && ts <= prev_ts {
            continue;
        }
        let ibat = cols[3].parse::<f64>().unwrap_or(0.0).abs();
        let temp01 = cols[4]
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| v.round() as i64)
            .unwrap_or(0);
        if prev_ts < 0.0 {
            first_soc = soc_u as f64;
            max_temp_01c = temp01.max(0);
            max_vbat_mv = vbat_u as i64;
        } else {
            if temp01 > max_temp_01c {
                max_temp_01c = temp01;
            }
            if (vbat_u as i64) > max_vbat_mv {
                max_vbat_mv = vbat_u as i64;
            }
            let dt = ts - prev_ts;
            if dt > 0.0 && dt <= 60.0 {
                mah += ((ibat + prev_i) * 0.5) * dt / 3600.0;
            }
        }
        prev_ts = ts;
        prev_i = ibat;
        last_soc = soc_u as f64;
    }

    let dsoc = last_soc - first_soc;
    let raw_est_x10 = if rows >= 20 && dsoc >= 20.0 && mah > 0.0 {
        let raw_est = mah * 100.0 / dsoc;
        if raw_est.is_finite() && raw_est > 0.0 {
            (raw_est * 10.0).round() as i64
        } else {
            0
        }
    } else {
        0
    };

    CsvCachedSummary {
        size: 0,
        mtime: 0,
        rows,
        raw_est_x10,
        peak_temp_01c: max_temp_01c.max(0),
        peak_vbat_mv: max_vbat_mv.max(0),
        init_series,
    }
}

fn load_csv_summary_cache(cache_path: &Path) -> (HashMap<String, CsvCachedSummary>, usize) {
    let mut cache = HashMap::new();
    let mut lines = 0usize;
    if let Some(c_text) = read_full(cache_path) {
        let mut it = c_text.lines();
        if it.next().map(str::trim) != Some(CSV_CACHE_HEADER) {
            let _ = fs::remove_file(cache_path);
            return (cache, 0);
        }
        for line in it {
            if line.trim().is_empty() {
                continue;
            }
            lines += 1;
            let p: Vec<&str> = line.split('|').collect();
            if p.len() >= 8 {
                if let (
                    Ok(sz),
                    Ok(mt),
                    Ok(rows),
                    Ok(raw_est_x10),
                    Ok(peak_t),
                    Ok(peak_v),
                    Ok(ser),
                ) = (
                    p[1].parse::<u64>(),
                    p[2].parse::<i64>(),
                    p[3].parse::<usize>(),
                    p[4].parse::<i64>(),
                    p[5].parse::<i64>(),
                    p[6].parse::<i64>(),
                    p[7].parse::<u8>(),
                ) {
                    cache.insert(
                        p[0].to_string(),
                        CsvCachedSummary {
                            size: sz,
                            mtime: mt,
                            rows,
                            raw_est_x10,
                            peak_temp_01c: peak_t,
                            peak_vbat_mv: peak_v,
                            init_series: ser,
                        },
                    );
                }
            }
        }
    }
    (cache, lines)
}

fn format_cache_entry(bn: &str, s: &CsvCachedSummary) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}|{}|{}\n",
        bn,
        s.size,
        s.mtime,
        s.rows,
        s.raw_est_x10,
        s.peak_temp_01c,
        s.peak_vbat_mv,
        s.init_series
    )
}

pub(crate) fn load_csv_row_cache(cache_path: &Path) -> (HashMap<String, (u64, i64, usize)>, usize) {
    let (full, lines) = load_csv_summary_cache(cache_path);
    let rows_map = full
        .into_iter()
        .map(|(k, v)| (k, (v.size, v.mtime, v.rows)))
        .collect();
    (rows_map, lines)
}

fn save_csv_row_cache(cache_path: &Path, body: &str) {
    if body.is_empty() {
        let _ = fs::remove_file(cache_path);
    } else {
        let _ = write_atomic(
            cache_path,
            &format!("{}\n{}", CSV_CACHE_HEADER, body),
            0o644,
            false,
        );
    }
}

/// V3.5.3 W4 F05+：历史充电会话轻量元数据缓存（`#m1`，与 `#v3` `.csv_rows.cache` 物理隔离，绝不改 `#v3` 与 5 列 `CSV=`）。
const CSV_META_CACHE_HEADER: &str = "#m1";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CsvMetaSummary {
    pub size: u64,
    pub mtime: i64,
    /// 出现次数最多的非 0 快充协议号（无则 0）。
    pub proto_code: i64,
    /// 首条有效数据行电量（无则 0）。
    pub soc0: i64,
    /// 末条有效数据行电量（无则 0）。
    pub soc1: i64,
    /// 整包峰值功率 × 10（0.1 W；优先复用 `init` 行 `series=1S/2S`，缺失回退 `default_series`）。
    pub peak_w_x10: i64,
}

pub(crate) fn extract_csv_meta(text: &str, default_series: CellSeries) -> CsvMetaSummary {
    let mut init_series: Option<CellSeries> = None;
    let mut saw_data = false;
    let mut soc0: i64 = 0;
    let mut soc1: i64 = 0;
    let mut max_mw: i64 = 0;
    let mut proto_counts: HashMap<i64, usize> = HashMap::new();

    for raw_line in text.lines() {
        let l = raw_line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = l.split(',').map(str::trim).collect();
        let c0 = cols.first().copied().unwrap_or("");
        let c1 = cols.get(1).copied().unwrap_or("");
        if c0.eq_ignore_ascii_case("epoch")
            || c0.eq_ignore_ascii_case("timestamp")
            || c0.eq_ignore_ascii_case("ts")
            || c0.eq_ignore_ascii_case("time")
        {
            continue;
        }
        if c0.eq_ignore_ascii_case("init") || c1.eq_ignore_ascii_case("init") {
            if !saw_data && init_series.is_none() {
                for cell in cols.iter().skip(2) {
                    if let Some(s) = parse_csv_init_series(cell) {
                        init_series = Some(if s == 1 { CellSeries::S1 } else { CellSeries::S2 });
                        break;
                    }
                }
            }
            continue;
        }
        if cols.len() < 4 {
            continue;
        }
        let Ok(ts) = c0.parse::<f64>() else {
            continue;
        };
        if !ts.is_finite() || ts < 0.0 {
            continue;
        }
        let Some(soc_u) = parse_u64_strict(c1).filter(|&v| v <= 100) else {
            continue;
        };
        let Some(vbat_u) = parse_u64_strict(cols[2]).filter(|&v| v > 0 && v < 10_000) else {
            continue;
        };
        let ibat_ma = cols[3]
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| v.abs().round() as i64)
            .unwrap_or(0);
        if !saw_data {
            saw_data = true;
            soc0 = soc_u as i64;
        }
        soc1 = soc_u as i64;

        let eff_series = init_series.unwrap_or(default_series);
        if (0..100_000).contains(&ibat_ma) {
            let mw = eff_series.pack_mw(CellMv(vbat_u as i64), CellMa(ibat_ma));
            if mw > max_mw {
                max_mw = mw;
            }
        }
        if let Some(ct) = cols
            .get(6)
            .and_then(|s| parse_i64_strict(s))
            .filter(|&v| v > 0)
        {
            *proto_counts.entry(ct).or_insert(0) += 1;
        }
    }

    let proto_code = proto_counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)))
        .map_or(0, |(ct, _)| ct);

    CsvMetaSummary {
        size: 0,
        mtime: 0,
        proto_code,
        soc0,
        soc1,
        peak_w_x10: if max_mw > 0 { (max_mw + 50) / 100 } else { 0 },
    }
}

fn load_csv_meta_cache(cache_path: &Path) -> (HashMap<String, CsvMetaSummary>, usize) {
    let mut cache = HashMap::new();
    let mut lines = 0usize;
    if let Some(c_text) = read_full(cache_path) {
        let mut it = c_text.lines();
        if it.next().map(str::trim) != Some(CSV_META_CACHE_HEADER) {
            let _ = fs::remove_file(cache_path);
            return (cache, 0);
        }
        for line in it {
            if line.trim().is_empty() {
                continue;
            }
            lines += 1;
            let p: Vec<&str> = line.split('|').collect();
            if p.len() >= 7 {
                if let (Ok(sz), Ok(mt), Ok(proto), Ok(soc0), Ok(soc1), Ok(pw)) = (
                    p[1].parse::<u64>(),
                    p[2].parse::<i64>(),
                    p[3].parse::<i64>(),
                    p[4].parse::<i64>(),
                    p[5].parse::<i64>(),
                    p[6].parse::<i64>(),
                ) {
                    cache.insert(
                        p[0].to_string(),
                        CsvMetaSummary {
                            size: sz,
                            mtime: mt,
                            proto_code: proto,
                            soc0,
                            soc1,
                            peak_w_x10: pw,
                        },
                    );
                }
            }
        }
    }
    (cache, lines)
}

fn format_meta_cache_entry(bn: &str, m: &CsvMetaSummary) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}|{}\n",
        bn, m.size, m.mtime, m.proto_code, m.soc0, m.soc1, m.peak_w_x10
    )
}

fn save_csv_meta_cache(cache_path: &Path, body: &str) {
    if body.is_empty() {
        let _ = fs::remove_file(cache_path);
    } else {
        let _ = write_atomic(
            cache_path,
            &format!("{}\n{}", CSV_META_CACHE_HEADER, body),
            0o644,
            false,
        );
    }
}

pub(super) fn emit_csv_diag_body(env: &SysEnv) -> String {
    let files = list_csv_files_sorted(&env.log_dir, false);
    let cache_path = env.csv_cache_file();
    let meta_cache_path = env.csv_meta_cache_file();
    if files.is_empty() {
        let _ = fs::remove_file(&cache_path);
        let _ = fs::remove_file(&meta_cache_path);
        return String::new();
    }

    let (_cfg, policy) = load_config_and_policy(env);
    let default_series = policy.cell_series;
    let ref_cap = probe_ref_cap_mah(env);
    let (cache, cache_lines) = load_csv_summary_cache(&cache_path);
    let (meta_cache, meta_cache_lines) = load_csv_meta_cache(&meta_cache_path);
    let notes_map = load_session_notes_map(env);

    let mut csv_out = String::new();
    let mut meta_out = String::new();
    let mut new_cache = String::new();
    let mut new_meta_cache = String::new();
    let mut hit_count = 0usize;
    let mut meta_hit_count = 0usize;
    let mut dirty = false;
    let mut meta_dirty = false;

    for (bn, path, sz, mt) in &files {
        let cached_sum = cache
            .get(bn)
            .copied()
            .filter(|c| c.size == *sz && c.mtime == *mt);
        let cached_meta = meta_cache
            .get(bn)
            .copied()
            .filter(|m| m.size == *sz && m.mtime == *mt);

        // 两缓存均命中时 0 次读盘 / 0 次 gzip -dc；任一未命中最多解压一次同时填满两缓存。
        let raw_text = if cached_sum.is_none() || cached_meta.is_none() {
            read_csv_text(path)
        } else {
            None
        };

        let sum = if let Some(c) = cached_sum {
            hit_count += 1;
            new_cache.push_str(&format_cache_entry(bn, &c));
            Some(c)
        } else if let Some(ref text) = raw_text {
            let mut s = summarize_csv_text(text);
            s.size = *sz;
            s.mtime = *mt;
            dirty = true;
            new_cache.push_str(&format_cache_entry(bn, &s));
            Some(s)
        } else {
            None
        };

        let meta = if let Some(m) = cached_meta {
            meta_hit_count += 1;
            new_meta_cache.push_str(&format_meta_cache_entry(bn, &m));
            Some(m)
        } else if let Some(ref text) = raw_text {
            let mut m = extract_csv_meta(text, default_series);
            m.size = *sz;
            m.mtime = *mt;
            meta_dirty = true;
            new_meta_cache.push_str(&format_meta_cache_entry(bn, &m));
            Some(m)
        } else {
            None
        };

        let (rows, est_cap_mah, peak_temp_s, peak_vbat_s) = match sum {
            Some(s) => {
                let eff_series = match s.init_series {
                    1 => CellSeries::S1,
                    2 => CellSeries::S2,
                    _ => default_series,
                };
                // 严格复用 batt_health::align_est_fcc 对齐 2S 双电芯串联整机容量（如 4671 mAh）。
                let est_mah = if s.raw_est_x10 > 0 {
                    align_est_fcc(s.raw_est_x10 as f64 / 10.0, eff_series, ref_cap)
                        .map_or(0, |v| v.round() as i64)
                } else {
                    0
                };
                let temp_s = if s.peak_temp_01c > 0 {
                    format!("{:.1}", s.peak_temp_01c as f64 / 10.0)
                } else {
                    "0".to_string()
                };
                // peakVbatV 统一输出单芯峰值电压（V，2 位小数，如 4.48），绝不乘 series。
                let vbat_s = if s.peak_vbat_mv > 0 {
                    format!("{:.2}", s.peak_vbat_mv as f64 / 1000.0)
                } else {
                    "0".to_string()
                };
                (s.rows, est_mah, temp_s, vbat_s)
            }
            None => (0, 0, "0".to_string(), "0".to_string()),
        };

        csv_out.push_str(&format!(
            "CSV={}|{}|{}|{}|{}\n",
            bn, rows, est_cap_mah, peak_temp_s, peak_vbat_s
        ));

        let m = meta.unwrap_or_default();
        let peak_w_s = if m.peak_w_x10 > 0 {
            format!("{:.1}", m.peak_w_x10 as f64 / 10.0)
        } else {
            "0.0".to_string()
        };
        let note_s = notes_map
            .get(bn)
            .map(|n| sanitize_tl_field(n))
            .unwrap_or_default();
        meta_out.push_str(&format!(
            "CSVMETA={}|{}|{}|{}|{}|{}\n",
            bn, m.proto_code, m.soc0, m.soc1, peak_w_s, note_s
        ));
    }

    if cache_lines != hit_count {
        dirty = true;
    }
    if dirty {
        save_csv_row_cache(&cache_path, &new_cache);
    }
    if meta_cache_lines != meta_hit_count {
        meta_dirty = true;
    }
    if meta_dirty {
        save_csv_meta_cache(&meta_cache_path, &new_meta_cache);
    }
    csv_out.push_str(&meta_out);
    csv_out
}


fn is_plain_pid_note(note: &str) -> bool {
    if note.is_empty() {
        return true;
    }
    if let Some(rest) = note.strip_prefix("err=") {
        return parse_i64_strict(rest).is_some();
    }
    if let Some(rest) = note.strip_prefix("adj=") {
        let mut parts = rest.split_whitespace();
        let Some(a) = parts.next() else { return false };
        if parse_i64_strict(a).is_none() {
            return false;
        }
        for p in parts {
            if let Some(v) = p.strip_prefix("err=").or_else(|| p.strip_prefix("int=")) {
                if parse_i64_strict(v).is_none() {
                    return false;
                }
            } else {
                return false;
            }
        }
        return true;
    }
    false
}

fn parse_csv_init_series(note: &str) -> Option<u8> {
    for tok in note.split_whitespace() {
        if let Some(v) = tok.strip_prefix("series=") {
            if v.eq_ignore_ascii_case("1S") || v == "1" {
                return Some(1);
            }
            if v.eq_ignore_ascii_case("2S") || v == "2" {
                return Some(2);
            }
        }
    }
    None
}

pub fn cmd_csv_read(env: &SysEnv, bn: &str) -> (i32, String) {
    if !validate_csv_name(bn) {
        return (1, err_out("invalid_filename", None));
    }
    let path = env.log_dir.join(bn);
    if !path.is_file() {
        return (1, err_out("not_found", None));
    }
    let text = match read_csv_text(&path) {
        Some(t) => t,
        None => return (1, err_out("not_found", None)),
    };
    let (_cfg, policy) = load_config_and_policy(env);
    let mut series_u8 = policy.cell_series.as_u8();
    let mut series_f = f64::from(series_u8);

    let mut rows: Vec<String> = Vec::new();
    let mut bad: usize = 0;
    let mut started = false;
    let mut prev_raw: f64 = 0.0;

    let mut start_ts_s = "0".to_string();
    let mut end_ts_s = "0".to_string();
    let mut start_ts: f64 = 0.0;
    let mut end_ts: f64 = 0.0;
    let mut start_soc: f64 = 0.0;
    let mut end_soc: f64 = 0.0;

    let mut maxp = 0.0f64;
    let mut minp = 0.0f64;
    let mut maxi = 0.0f64;
    let mut mini = 0.0f64;
    let mut maxt = 0.0f64;
    let mut mint = 0.0f64;
    let mut minv = 0.0f64;
    let mut maxv = 0.0f64;
    let mut maxvbus = 0.0f64;

    let mut idx_maxp = 0usize;
    let mut idx_minp = 0usize;
    let mut idx_maxi = 0usize;
    let mut idx_mini = 0usize;
    let mut idx_maxv = 0usize;
    let mut idx_minv = 0usize;
    let mut idx_maxt = 0usize;
    let mut idx_mint = 0usize;

    let mut ah = 0.0f64;
    let mut wh = 0.0f64;
    let mut prev_ts = 0.0f64;
    let mut prev_i = 0.0f64;
    let mut prev_pw = 0.0f64;

    let mut evt_idx: Vec<usize> = Vec::new();
    let mut prev_evt_note = String::new();
    let mut tr = 0usize;
    let mut prot = 0usize;
    let mut cv_soc: i64 = -1;
    let mut proto = String::new();
    // V3.6.0 F05：单遍自动提取 4 类事件书签（proto_switch / thermal_derate / cv_taper / charge_limit，上限 12 条）。
    let mut bookmarks: Vec<String> = Vec::new();
    let mut prev_bm_proto = String::new();
    let mut in_cv_bm = false;
    let mut peak_tgt_ma: i64 = 0;
    let mut last_thermal_bm_ts: f64 = -1.0;
    let mut prev_thermal_note = String::new();
    let mut prev_limit_note = String::new();
    let mut push_bm = |ep: i64, soc_i: i64, kind: &str, detail: &str| {
        if bookmarks.len() < CSV_BOOKMARKS_MAX {
            bookmarks.push(format!(
                "{}|{}|{}|{}",
                ep,
                soc_i,
                kind,
                sanitize_tl_field(detail)
            ));
        }
    };

    for (line_no, raw_line) in text.lines().enumerate() {
        if line_no == 0 {
            continue;
        }
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let cols: Vec<&str> = line.split(',').collect();
        let c0 = cols.first().map(|s| s.trim()).unwrap_or("");
        let c1 = cols.get(1).map(|s| s.trim()).unwrap_or("");
        if c0 == "init" || c1 == "init" || c0.is_empty() || c1.is_empty() {
            if !started && (c0 == "init" || c1 == "init") {
                for cell in cols.iter().skip(2) {
                    if let Some(s) = parse_csv_init_series(cell.trim()) {
                        series_u8 = s;
                        series_f = f64::from(s);
                        break;
                    }
                }
            }
            continue;
        }
        if cols.len() < 9 {
            bad += 1;
            continue;
        }
        let ts = match c0.parse::<f64>() {
            Ok(v) if v.is_finite() && v >= 0.0 => v,
            _ => {
                bad += 1;
                continue;
            }
        };
        let soc = match parse_u64_strict(c1) {
            Some(v) => v as f64,
            None => {
                bad += 1;
                continue;
            }
        };
        let v = match parse_u64_strict(cols[2].trim()) {
            Some(v) if v > 0 => v as f64,
            _ => {
                bad += 1;
                continue;
            }
        };
        if started && ts <= prev_raw {
            bad += 1;
            continue;
        }
        prev_raw = ts;
        started = true;

        let i = cols[3].trim().parse::<f64>().unwrap_or(0.0).abs();
        let tp = cols[4].trim().parse::<f64>().unwrap_or(0.0);
        let vbus = cols[5].trim().parse::<f64>().unwrap_or(0.0);
        let chgtype_s = cols[6].trim();
        let note = cols[8].trim();
        let pw = (series_f * v * i) / 1_000_000.0;

        let idx = rows.len();
        rows.push(line.to_string());

        if idx == 0 {
            start_ts_s = c0.to_string();
            start_ts = ts;
            start_soc = soc;
            maxp = pw;
            minp = pw;
            idx_maxp = 0;
            idx_minp = 0;
            maxi = i;
            mini = i;
            idx_maxi = 0;
            idx_mini = 0;
            maxt = tp;
            mint = tp;
            idx_maxt = 0;
            idx_mint = 0;
            minv = v;
            maxv = v;
            idx_minv = 0;
            idx_maxv = 0;
            maxvbus = vbus;
        } else {
            if pw > maxp {
                maxp = pw;
                idx_maxp = idx;
            }
            if pw < minp {
                minp = pw;
                idx_minp = idx;
            }
            if i > maxi {
                maxi = i;
                idx_maxi = idx;
            }
            if i < mini {
                mini = i;
                idx_mini = idx;
            }
            if tp > maxt {
                maxt = tp;
                idx_maxt = idx;
            }
            if tp < mint {
                mint = tp;
                idx_mint = idx;
            }
            if v < minv {
                minv = v;
                idx_minv = idx;
            }
            if v > maxv {
                maxv = v;
                idx_maxv = idx;
            }
            if vbus > maxvbus {
                maxvbus = vbus;
            }
            if prev_ts > 0.0 && ts > 0.0 {
                let dt = ts - prev_ts;
                if dt > 0.0 && dt <= 60.0 {
                    ah += ((i + prev_i) * 0.5) * dt / 3_600_000.0;
                    wh += ((pw + prev_pw) * 0.5) * dt / 3600.0;
                }
            }
        }
        end_ts_s = c0.to_string();
        end_ts = ts;
        end_soc = soc;
        prev_ts = ts;
        prev_i = i;
        prev_pw = pw;

        if !is_plain_pid_note(note) {
            if note != prev_evt_note {
                if evt_idx.len() < 40 {
                    evt_idx.push(idx);
                }
                prev_evt_note = note.to_string();
            }
        } else {
            prev_evt_note.clear();
        }
        if note == "TIMER_DONE" {
            tr += 1;
        }
        if matches!(
            note,
            "FAILSAFE"
                | "FAILSAFE_BREAKER"
                | "HARD_RED"
                | "EMERG"
                | "HW_TRIP"
                | "HIGH_TEMP_RELEASE"
                | "BUS_DROP"
        ) {
            prot += 1;
        }
        if cv_soc < 0 && note == "CV_ONLY" {
            cv_soc = (soc + 0.5) as i64;
        }
        let ep_i = ts.floor() as i64;
        let soc_i = (soc + 0.5) as i64;
        let tgt_ma = cols[7].trim().parse::<i64>().unwrap_or(0);
        if tgt_ma > peak_tgt_ma {
            peak_tgt_ma = tgt_ma;
        }
        if !chgtype_s.is_empty() && chgtype_s != "0" {
            if !prev_bm_proto.is_empty() && prev_bm_proto != chgtype_s {
                let d = format!("{}->{}", prev_bm_proto, chgtype_s);
                push_bm(ep_i, soc_i, "proto_switch", &d);
            }
            prev_bm_proto = chgtype_s.to_string();
            proto = chgtype_s.to_string();
        }
        if note == "CV_ONLY" {
            if !in_cv_bm {
                let d = format!("vbat={}mV", (v + 0.5) as i64);
                push_bm(ep_i, soc_i, "cv_taper", &d);
                in_cv_bm = true;
            }
        } else if !note.is_empty() && note.eq_ignore_ascii_case("CV_UNLATCH") {
            in_cv_bm = false;
        }
        if is_thermal_bookmark_note(note) {
            if prev_thermal_note != note {
                push_bm(ep_i, soc_i, "thermal_derate", note);
                prev_thermal_note = note.to_string();
                last_thermal_bm_ts = ts;
            }
        } else {
            prev_thermal_note.clear();
            if tp >= 430.0
                && peak_tgt_ma >= 2000
                && tgt_ma > 0
                && tgt_ma * 100 <= peak_tgt_ma * 80
                && (last_thermal_bm_ts < 0.0 || ts - last_thermal_bm_ts >= 60.0)
            {
                let d = format!("temp={:.1}C target={}mA", tp / 10.0, tgt_ma);
                push_bm(ep_i, soc_i, "thermal_derate", &d);
                last_thermal_bm_ts = ts;
            }
        }
        if is_charge_limit_bookmark_note(note) {
            if prev_limit_note != note {
                push_bm(ep_i, soc_i, "charge_limit", note);
                prev_limit_note = note.to_string();
            }
        } else {
            prev_limit_note.clear();
        }
    }

    let n = rows.len();
    let dur = if n > 0 && end_ts > start_ts {
        (end_ts - start_ts + 0.5) as i64
    } else {
        0
    };
    let dsoc = end_soc - start_soc;
    let fcc = if n >= 20 && dsoc >= 20.0 && ah > 0.0 {
        format!("{:.2}", ah * 100.0 / dsoc)
    } else {
        "NA".to_string()
    };
    let cv_s = if cv_soc >= 0 {
        cv_soc.to_string()
    } else {
        "NA".to_string()
    };

    let mut out = String::with_capacity(8192);
    out.push_str("RESULT=ok\n");
    out.push_str(&format!("FILE={}\nCELL_SERIES={}\n", bn, series_u8));
    out.push_str(&format!(
        "ROWS={}\nSTART_TS={}\nEND_TS={}\nDURATION_S={}\nSTART_SOC={}\nEND_SOC={}\n",
        n,
        start_ts_s,
        end_ts_s,
        dur,
        (start_soc + 0.5) as i64,
        (end_soc + 0.5) as i64
    ));
    out.push_str(&format!(
        "PEAK_W={:.1}\nMIN_W={:.1}\nPEAK_MA={}\nMIN_MA={}\nPEAK_T={:.1}\nMIN_T={:.1}\n",
        maxp,
        minp,
        (maxi + 0.5) as i64,
        (mini + 0.5) as i64,
        maxt / 10.0,
        mint / 10.0
    ));
    out.push_str(&format!(
        "MIN_VBAT_MV={}\nMAX_VBAT_MV={}\nPEAK_VBUS_MV={}\n",
        (minv + 0.5) as i64,
        (maxv + 0.5) as i64,
        (maxvbus + 0.5) as i64
    ));
    out.push_str(&format!(
        "CHARGE_AH={:.3}\nCHARGE_WH={:.2}\nEST_FCC_AH={}\nPROTECT_HITS={}\nCV_ONLY_SOC={}\n",
        ah, wh, fcc, prot, cv_s
    ));
    let user_note = load_session_notes_map(env)
        .remove(bn)
        .unwrap_or_default();
    out.push_str(&format!(
        "TIMER_DONE={}\nPROTO={}\nBAD_ROWS={}\nUSER_NOTE={}\nBOOKMARK_COUNT={}\n",
        tr,
        proto,
        bad,
        user_note,
        bookmarks.len()
    ));
    for (bi, bm) in bookmarks.iter().enumerate() {
        out.push_str(&format!("BOOKMARK_{}={}\n", bi + 1, bm));
    }
    out.push_str("---BEGIN---\n");

    if n <= 160 {
        for r in &rows {
            out.push_str(r);
            out.push('\n');
        }
    } else {
        let mut keep: BTreeSet<usize> = BTreeSet::new();
        keep.insert(0);
        keep.insert(n - 1);
        for idx in [
            idx_maxp, idx_minp, idx_maxi, idx_mini, idx_maxv, idx_minv, idx_maxt, idx_mint,
        ] {
            keep.insert(idx);
        }
        for &e in &evt_idx {
            keep.insert(e);
        }
        let need = 160usize.saturating_sub(keep.len());
        for m in 0..need {
            let idx = if need == 1 {
                n / 2
            } else {
                ((m as f64) * ((n - 1) as f64) / ((need - 1) as f64) + 0.5) as usize
            }
            .min(n - 1);
            if !keep.insert(idx) {
                for d in 1..=n {
                    if idx + d < n && keep.insert(idx + d) {
                        break;
                    }
                    if idx >= d && keep.insert(idx - d) {
                        break;
                    }
                }
            }
        }
        for idx in keep {
            out.push_str(&rows[idx]);
            out.push('\n');
        }
    }

    (0, out)
}

pub(super) fn prune_csv_cache_entry(env: &SysEnv, bn: &str) {
    let cache_path = env.csv_cache_file();
    let Some(content) = read_full(&cache_path) else {
        return;
    };
    let filtered: String = content
        .lines()
        .filter(|l| l.split('|').next().unwrap_or("") != bn)
        .map(|l| format!("{}\n", l))
        .collect();
    if filtered.is_empty() {
        let _ = fs::remove_file(&cache_path);
    } else {
        let _ = write_atomic(&cache_path, &filtered, 0o644, false);
    }
}

pub(crate) fn resolve_active_csv_name(env: &SysEnv) -> String {
    let pids = find_module_pids_fast(env);
    if pids.ctl_pid == 0 {
        return String::new();
    }
    if let Some(st) = read_full(&env.state_file()) {
        for line in st.lines() {
            if let Some(v) = line.strip_prefix("CSV_FILE=") {
                let cand = Path::new(v.trim())
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                if validate_csv_name(cand) {
                    return cand.to_string();
                }
            }
        }
    }
    list_csv_files_sorted(&env.log_dir, true)
        .first()
        .map(|(latest, _, _, _)| latest.clone())
        .unwrap_or_default()
}

pub fn cmd_csv_delete(env: &SysEnv, bn: &str) -> (i32, String) {
    if !validate_csv_name(bn) {
        return (1, err_out("invalid_filename", None));
    }
    let path = env.log_dir.join(bn);
    if !path.is_file() {
        return (1, err_out("not_found", None));
    }
    let active_csv = resolve_active_csv_name(env);
    if !active_csv.is_empty() && active_csv == bn {
        return (1, err_out("csv_in_use", None));
    }

    if fs::remove_file(&path).is_err() || path.exists() {
        return (1, err_out("delete_failed", None));
    }
    prune_csv_cache_entry(env, bn);
    (0, format!("RESULT=ok\nCODE=ok\nFILE={}\n", bn))
}

/// Remove inactive CSV / CSV.GZ files containing at most 1 data row (unengaged sessions).
/// Reuses `.csv_rows.cache` for `.csv.gz` files so cleanup never forks `gzip -dc` redundantly.
pub fn cmd_csv_prune_empty(env: &SysEnv) -> (i32, String) {
    let active_csv = resolve_active_csv_name(env);
    let files = list_csv_files_sorted(&env.log_dir, false);
    let cache_path = env.csv_cache_file();
    if files.is_empty() {
        let _ = fs::remove_file(&cache_path);
        return (0, "RESULT=ok\nCODE=ok\nDELETED=0\nSKIPPED=0\n".to_string());
    }

    let (cache, cache_lines) = load_csv_summary_cache(&cache_path);
    let mut new_cache = String::new();
    let mut hit_count = 0usize;
    let mut cache_dirty = false;
    let mut deleted = 0usize;
    let mut skipped = 0usize;

    for (bn, path, sz, mt) in &files {
        // V3.3.0 4G（A08/纠偏 2）：缓存命中且已知含真实采样行（>=1）→ 免重读/免解压直接保留。
        if let Some(&c) = cache.get(bn) {
            if c.size == *sz && c.mtime == *mt && c.rows >= 1 {
                hit_count += 1;
                new_cache.push_str(&format_cache_entry(bn, &c));
                skipped += 1;
                continue;
            }
        }
        // 凡拟删除候选（缓存 0 行 / 未命中）必须绕过缓存实时重读全文并确认 0 条真实数据行。
        let Some(text) = read_csv_text(path) else {
            skipped += 1;
            continue;
        };
        let mut s = summarize_csv_text(&text);
        s.size = *sz;
        s.mtime = *mt;
        if s.rows == 0 {
            if !active_csv.is_empty() && active_csv == *bn {
                skipped += 1;
                new_cache.push_str(&format_cache_entry(bn, &s));
                continue;
            }
            if fs::remove_file(path).is_ok() && !path.exists() {
                deleted += 1;
                cache_dirty = true;
                continue;
            }
            skipped += 1;
            continue;
        }

        cache_dirty = true;
        new_cache.push_str(&format_cache_entry(bn, &s));
        skipped += 1;
    }

    if cache_lines != hit_count {
        cache_dirty = true;
    }
    if cache_dirty {
        save_csv_row_cache(&cache_path, &new_cache);
    }

    (
        0,
        format!(
            "RESULT=ok\nCODE=ok\nDELETED={}\nSKIPPED={}\n",
            deleted, skipped
        ),
    )
}


/// V3.3.0 4F（B10）：全程均匀抽样且强制保留首尾点。
fn sample_spark(points: &[i64], max: usize) -> Vec<i64> {
    let n = points.len();
    if max == 0 {
        return Vec::new();
    }
    if n <= max {
        return points.to_vec();
    }
    if max == 1 {
        return vec![points[0]];
    }
    let mut out = Vec::with_capacity(max);
    for i in 0..max {
        let idx = i * (n - 1) / (max - 1);
        out.push(points[idx]);
    }
    out[0] = points[0];
    out[max - 1] = points[n - 1];
    out
}

pub fn cmd_csv_sessions(env: &SysEnv, args: &[String]) -> (i32, String) {
    let limit = args
        .first()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(10)
        .clamp(1, 50);
    let files = list_csv_files_sorted(&env.log_dir, false);
    let notes_map = load_session_notes_map(env);
    let (_, policy) = load_config_and_policy(env);
    let policy_series_f = f64::from(policy.cell_series.as_u8());
    let mut out = String::from("RESULT=ok\n");
    let mut idx = 0usize;
    for (bn, path, _, _) in files.iter().take(limit) {
        let Some(text) = read_csv_text(path) else {
            continue;
        };
        // V3.3.0 4F（B10）：会话摘要优先读 `#init` 行里的 `series=`，缺失才回退当前策略。
        let mut series_f = policy_series_f;
        for line in text.lines().take(3) {
            let cols: Vec<&str> = line.split(',').collect();
            if cols.len() >= 2 && cols[1].trim() == "init" {
                if let Some(s) = cols.get(8).and_then(|n| parse_csv_init_series(n)) {
                    series_f = f64::from(s);
                    break;
                }
            }
        }
        idx += 1;
        let mut soc0: i64 = 0;
        let mut soc1: i64 = 0;
        let mut ep0: f64 = 0.0;
        let mut ep1: f64 = 0.0;
        let mut n = 0usize;
        let mut pwmax = 0.0f64;
        let mut tpmax: i64 = 0;
        let mut note = String::new();
        let mut points: Vec<i64> = Vec::new();
        for line in text.lines().skip(1) {
            let f: Vec<&str> = line.split(',').collect();
            if f.len() < 2 || f[1] == "init" || f[1].is_empty() {
                continue;
            }
            let soc = f[1].parse::<i64>().unwrap_or(0);
            let ep = f[0].parse::<f64>().unwrap_or(0.0);
            let vb = f.get(2).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
            let ib = f.get(3).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
            let tp = f.get(4).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
            if n == 0 {
                soc0 = soc;
                ep0 = ep;
            }
            soc1 = soc;
            ep1 = ep;
            n += 1;
            let pw = (series_f * (vb / 1000.0) * (ib / 1000.0)).abs();
            if pw > pwmax {
                pwmax = pw;
            }
            if tp > tpmax {
                tpmax = tp;
            }
            if let Some(s) = f.get(8).filter(|s| !s.trim().is_empty()) {
                note = s.trim().to_string();
            }
            points.push(soc);
        }
        let user_note = notes_map.get(bn).map(String::as_str).unwrap_or("");
        if n == 0 {
            out.push_str(&format!(
                "SESSION_{}_FILE={}\nSESSION_{}_EMPTY=1\nSESSION_{}_USER_NOTE={}\n",
                idx, bn, idx, idx, user_note
            ));
            continue;
        }
        out.push_str(&format!("SESSION_{}_FILE={}\n", idx, bn));
        out.push_str(&format!("SESSION_{}_START={}\n", idx, soc0));
        out.push_str(&format!("SESSION_{}_END={}\n", idx, soc1));
        out.push_str(&format!("SESSION_{}_DELTA={}\n", idx, soc1 - soc0));
        out.push_str(&format!(
            "SESSION_{}_DUR={}\n",
            idx,
            (ep1 - ep0).max(0.0) as i64
        ));
        out.push_str(&format!("SESSION_{}_EPOCH={}\n", idx, ep1 as i64));
        out.push_str(&format!("SESSION_{}_PEAK_W={:.1}\n", idx, pwmax));
        out.push_str(&format!(
            "SESSION_{}_PEAK_T={:.1}\n",
            idx,
            tpmax as f64 / 10.0
        ));
        out.push_str(&format!("SESSION_{}_POINTS={}\n", idx, n));
        out.push_str(&format!("SESSION_{}_NOTE={}\n", idx, note));
        out.push_str(&format!("SESSION_{}_USER_NOTE={}\n", idx, user_note));
        let spark: Vec<String> = sample_spark(&points, 24)
            .into_iter()
            .map(|v| v.to_string())
            .collect();
        out.push_str(&format!("SESSION_{}_SPARK={}\n", idx, spark.join(" ")));
    }
    out.push_str(&format!("SESSION_COUNT={}\n", idx));
    (0, out)
}
