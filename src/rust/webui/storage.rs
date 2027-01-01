// SPDX-License-Identifier: GPL-2.0-only
// V3.6.0 N06：本地空间留存预算统计与按 mtime 静默/手动清理（双白名单防误删）。

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

use crate::config::{load_config_and_policy, Config};
use crate::sys::SysEnv;

use super::csv::{prune_csv_cache_entry, resolve_active_csv_name, validate_csv_name};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct StorageStats {
    pub csv_count: usize,
    pub csv_bytes: u64,
    pub log_bytes: u64,
    pub export_count: usize,
    pub export_bytes: u64,
    pub total_bytes: u64,
    pub over_budget: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PruneReport {
    pub pruned_csv: usize,
    pub pruned_export: usize,
    pub freed_bytes: u64,
    pub total_bytes: u64,
}

/// 严格识别本模块导出到 `env.export_dir` 的诊断包/快照压缩包，
/// 绝不把用户存放在 `/sdcard/Download` 下的无关文件计入统计或纳入修剪。
pub(crate) fn is_managed_export_file(name: &str) -> bool {
    if name.starts_with('.') || name.contains('/') || name.contains("..") {
        return false;
    }
    let has_ext = name.ends_with(".tar.gz") || name.ends_with(".zip");
    if !has_ext {
        return false;
    }
    name.starts_with("menghua-tempo-diag-")
        || name.starts_with("menghua_ace5pro-diag-")
        || name.starts_with("cvchg-diag-")
        || name.starts_with("menghua-snapshot-")
        || name.starts_with("cvchg-snapshot-")
}

/// 硬豁免清单：`env.log_dir` 下以下文件永久受保护，任何预算清理都不得删除。
pub(crate) fn is_protected_log_entry(name: &str, active_csv: &str) -> bool {
    if !active_csv.is_empty() && name == active_csv {
        return true;
    }
    if name.starts_with('.')
        || name.starts_with("devicepolicy.")
        || name == ".ui_prefs.json"
        || name == ".timeline_boot_id"
        || name == ".reason_timeline"
        || name == ".last_conf_txn"
        || name == "conflict_decisions.conf"
        || name == "session_notes.conf"
        || name.ends_with(".conf")
        || name.ends_with(".pid")
    {
        return true;
    }
    false
}

fn budget_bytes_for(cfg: &Config) -> u64 {
    (cfg.log_budget_mb.max(1) as u64).saturating_mul(1024 * 1024)
}

#[derive(Clone, Debug)]
struct PruneCandidate {
    is_csv: bool,
    name: String,
    path: PathBuf,
    size: u64,
    mtime: i64,
}

fn scan_storage(
    env: &SysEnv,
    cfg: &Config,
    active_csv: &str,
) -> (StorageStats, Vec<PruneCandidate>, Vec<PruneCandidate>) {
    let mut stats = StorageStats::default();
    let mut csv_cands: Vec<PruneCandidate> = Vec::new();
    let mut exp_cands: Vec<PruneCandidate> = Vec::new();

    if let Ok(entries) = fs::read_dir(&env.log_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let Ok(meta) = fs::metadata(&p) else {
                continue;
            };
            let sz = meta.len();
            if validate_csv_name(name) {
                stats.csv_count += 1;
                stats.csv_bytes = stats.csv_bytes.saturating_add(sz);
                if !is_protected_log_entry(name, active_csv) {
                    csv_cands.push(PruneCandidate {
                        is_csv: true,
                        name: name.to_string(),
                        path: p,
                        size: sz,
                        mtime: meta.mtime(),
                    });
                }
            } else {
                stats.log_bytes = stats.log_bytes.saturating_add(sz);
            }
        }
    }

    if let Ok(entries) = fs::read_dir(&env.export_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            // 硬铁闸：仅统计并管理本模块导出包，绝不把用户无关文件计入统计或预算。
            if !is_managed_export_file(name) {
                continue;
            }
            let Ok(meta) = fs::metadata(&p) else {
                continue;
            };
            let sz = meta.len();
            stats.export_count += 1;
            stats.export_bytes = stats.export_bytes.saturating_add(sz);
            exp_cands.push(PruneCandidate {
                is_csv: false,
                name: name.to_string(),
                path: p,
                size: sz,
                mtime: meta.mtime(),
            });
        }
    }

    stats.total_bytes = stats
        .csv_bytes
        .saturating_add(stats.log_bytes)
        .saturating_add(stats.export_bytes);
    stats.over_budget =
        stats.csv_count > cfg.csv_max_files.max(0) as usize || stats.total_bytes > budget_bytes_for(cfg);
    (stats, csv_cands, exp_cands)
}

pub(crate) fn collect_storage_stats(env: &SysEnv, cfg: &Config) -> StorageStats {
    let active_csv = resolve_active_csv_name(env);
    scan_storage(env, cfg, &active_csv).0
}

pub(crate) fn prune_storage_to_budget(
    env: &SysEnv,
    cfg: &Config,
    exclude_csv: Option<&str>,
) -> PruneReport {
    let active_owned = match exclude_csv {
        Some(s) => s.to_string(),
        None => resolve_active_csv_name(env),
    };
    let (mut stats, mut csv_cands, exp_cands) = scan_storage(env, cfg, &active_owned);
    let max_files = cfg.csv_max_files.max(0) as usize;
    let budget_bytes = budget_bytes_for(cfg);

    let mut report = PruneReport {
        pruned_csv: 0,
        pruned_export: 0,
        freed_bytes: 0,
        total_bytes: stats.total_bytes,
    };

    // 第 1 阶段：按 mtime 从旧到新清理超出 CSV_MAX_FILES 的非活动历史 CSV。
    csv_cands.sort_by(|a, b| a.mtime.cmp(&b.mtime).then_with(|| a.name.cmp(&b.name)));
    let mut kept_csvs: Vec<PruneCandidate> = Vec::new();
    for cand in csv_cands {
        if stats.csv_count > max_files
            && fs::remove_file(&cand.path).is_ok()
            && !cand.path.exists()
        {
            stats.csv_count = stats.csv_count.saturating_sub(1);
            stats.csv_bytes = stats.csv_bytes.saturating_sub(cand.size);
            stats.total_bytes = stats.total_bytes.saturating_sub(cand.size);
            report.pruned_csv += 1;
            report.freed_bytes = report.freed_bytes.saturating_add(cand.size);
            prune_csv_cache_entry(env, &cand.name);
            continue;
        }
        kept_csvs.push(cand);
    }

    // 第 2 阶段：若仍超 LOG_BUDGET_MB，将剩余非活动 CSV 与受管导出包合并按 mtime 从旧到新清理。
    if stats.total_bytes > budget_bytes {
        let mut combined: Vec<PruneCandidate> =
            Vec::with_capacity(kept_csvs.len() + exp_cands.len());
        combined.extend(kept_csvs);
        combined.extend(exp_cands);
        combined.sort_by(|a, b| a.mtime.cmp(&b.mtime).then_with(|| a.name.cmp(&b.name)));
        for cand in combined {
            if stats.total_bytes <= budget_bytes {
                break;
            }
            if fs::remove_file(&cand.path).is_ok() && !cand.path.exists() {
                stats.total_bytes = stats.total_bytes.saturating_sub(cand.size);
                report.freed_bytes = report.freed_bytes.saturating_add(cand.size);
                if cand.is_csv {
                    report.pruned_csv += 1;
                    prune_csv_cache_entry(env, &cand.name);
                } else {
                    report.pruned_export += 1;
                }
            }
        }
    }

    report.total_bytes = stats.total_bytes;
    report
}

pub(crate) fn prune_storage_silent(env: &SysEnv, cfg: &Config, exclude_csv: Option<&str>) {
    let _ = prune_storage_to_budget(env, cfg, exclude_csv);
}

pub(crate) fn cmd_storage_stats(env: &SysEnv) -> (i32, String) {
    let (cfg, _) = load_config_and_policy(env);
    let st = collect_storage_stats(env, &cfg);
    (
        0,
        format!(
            "RESULT=ok\nCSV_COUNT={}\nCSV_BYTES={}\nLOG_BYTES={}\nEXPORT_COUNT={}\nEXPORT_BYTES={}\nTOTAL_BYTES={}\nCFG_CSV_MAX_FILES={}\nCFG_LOG_BUDGET_MB={}\nOVER_BUDGET={}\n",
            st.csv_count,
            st.csv_bytes,
            st.log_bytes,
            st.export_count,
            st.export_bytes,
            st.total_bytes,
            cfg.csv_max_files,
            cfg.log_budget_mb,
            u8::from(st.over_budget),
        ),
    )
}

pub(crate) fn cmd_storage_prune(env: &SysEnv) -> (i32, String) {
    let (cfg, _) = load_config_and_policy(env);
    let rep = prune_storage_to_budget(env, &cfg, None);
    (
        0,
        format!(
            "RESULT=ok\nPRUNED_CSV={}\nPRUNED_EXPORT={}\nFREED_BYTES={}\nTOTAL_BYTES={}\n",
            rep.pruned_csv, rep.pruned_export, rep.freed_bytes, rep.total_bytes,
        ),
    )
}
