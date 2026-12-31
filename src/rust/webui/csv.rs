// SPDX-License-Identifier: GPL-2.0-only
// WebUI 充电会话 CSV 读写与清理命令：csv_read / csv_delete / csv_prune_empty / csv_sessions。

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::load_config_and_policy;
use crate::sys::{
    find_cmd, find_module_pids_fast, parse_i64_strict, parse_u64_strict, read_full, write_atomic,
    SysEnv,
};

use super::err_out;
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

/// V3.3.0 4G（A08）：行数缓存版本头（旧无版本 `.csv_rows.cache` 一律作废并清理）。
const CSV_CACHE_HEADER: &str = "#v2";

pub(crate) fn load_csv_row_cache(cache_path: &Path) -> (HashMap<String, (u64, i64, usize)>, usize) {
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
            if p.len() >= 4 {
                if let (Ok(sz), Ok(mt), Ok(rows)) = (
                    p[1].parse::<u64>(),
                    p[2].parse::<i64>(),
                    p[3].parse::<usize>(),
                ) {
                    cache.insert(p[0].to_string(), (sz, mt, rows));
                }
            }
        }
    }
    (cache, lines)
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

pub(super) fn emit_csv_list_body(env: &SysEnv) -> String {
    let files = list_csv_files_sorted(&env.log_dir, false);
    let cache_path = env.csv_cache_file();
    if files.is_empty() {
        let _ = fs::remove_file(&cache_path);
        return String::new();
    }

    let (cache, cache_lines) = load_csv_row_cache(&cache_path);

    let mut out = String::new();
    let mut new_cache = String::new();
    let mut hit_gz = 0usize;
    let mut dirty = false;

    for (bn, path, sz, mt) in &files {
        let rows = if bn.ends_with(".csv.gz") {
            if let Some(&(c_sz, c_mt, c_rows)) = cache.get(bn) {
                if c_sz == *sz && c_mt == *mt {
                    hit_gz += 1;
                    new_cache.push_str(&format!("{}|{}|{}|{}\n", bn, sz, mt, c_rows));
                    Some(c_rows)
                } else {
                    let r = count_csv_rows(path);
                    if let Some(n) = r {
                        dirty = true;
                        new_cache.push_str(&format!("{}|{}|{}|{}\n", bn, sz, mt, n));
                    }
                    r
                }
            } else {
                let r = count_csv_rows(path);
                if let Some(n) = r {
                    dirty = true;
                    new_cache.push_str(&format!("{}|{}|{}|{}\n", bn, sz, mt, n));
                }
                r
            }
        } else {
            count_csv_rows(path)
        };
        out.push_str(&format!("CSV={}|{}\n", bn, rows.unwrap_or(0)));
    }

    if cache_lines != hit_gz {
        dirty = true;
    }
    if dirty {
        save_csv_row_cache(&cache_path, &new_cache);
    }
    out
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
        if !chgtype_s.is_empty() && chgtype_s != "0" {
            proto = chgtype_s.to_string();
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
    out.push_str(&format!(
        "TIMER_DONE={}\nPROTO={}\nBAD_ROWS={}\n---BEGIN---\n",
        tr, proto, bad
    ));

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

fn prune_csv_cache_entry(env: &SysEnv, bn: &str) {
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
    if bn.ends_with(".gz") {
        prune_csv_cache_entry(env, bn);
    }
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

    let (cache, cache_lines) = load_csv_row_cache(&cache_path);
    let mut new_cache = String::new();
    let mut hit_gz = 0usize;
    let mut cache_dirty = false;
    let mut deleted = 0usize;
    let mut skipped = 0usize;

    for (bn, path, sz, mt) in &files {
        let is_gz = bn.ends_with(".csv.gz");
        // V3.3.0 4G（A08/纠偏 2）：`#v2` 缓存命中且已知含真实采样行（>=1）→ 免解压直接保留。
        if is_gz {
            if let Some(&(c_sz, c_mt, c_rows)) = cache.get(bn) {
                if c_sz == *sz && c_mt == *mt && c_rows >= 1 {
                    hit_gz += 1;
                    new_cache.push_str(&format!("{}|{}|{}|{}\n", bn, sz, mt, c_rows));
                    skipped += 1;
                    continue;
                }
            }
        }
        // 凡拟删除候选（缓存 0 行 / 未命中 / 非 gz）必须绕过缓存实时重读全文并确认 0 条真实数据行。
        let Some(text) = read_csv_text(path) else {
            skipped += 1;
            continue;
        };
        let rows = csv_data_rows(&text);
        if rows == 0 {
            if !active_csv.is_empty() && active_csv == *bn {
                skipped += 1;
                if is_gz {
                    new_cache.push_str(&format!("{}|{}|{}|{}\n", bn, sz, mt, rows));
                }
                continue;
            }
            if fs::remove_file(path).is_ok() && !path.exists() {
                deleted += 1;
                if is_gz {
                    cache_dirty = true;
                }
                continue;
            }
            skipped += 1;
            continue;
        }

        if is_gz {
            cache_dirty = true;
            new_cache.push_str(&format!("{}|{}|{}|{}\n", bn, sz, mt, rows));
        }
        skipped += 1;
    }

    if cache_lines != hit_gz {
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
        if n == 0 {
            out.push_str(&format!(
                "SESSION_{}_FILE={}\nSESSION_{}_EMPTY=1\n",
                idx, bn, idx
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
        let spark: Vec<String> = sample_spark(&points, 24)
            .into_iter()
            .map(|v| v.to_string())
            .collect();
        out.push_str(&format!("SESSION_{}_SPARK={}\n", idx, spark.join(" ")));
    }
    out.push_str(&format!("SESSION_COUNT={}\n", idx));
    (0, out)
}
