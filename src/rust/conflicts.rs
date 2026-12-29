// SPDX-License-Identifier: GPL-2.0-only
// 全链路冲突模块只读扫描器（供 `menghua_core webui conflicts` 与脱敏诊断包 `02_state/conflicts.txt` 共用）。
// 仅做只读检测，绝不修改、禁用或删除任何第三方模块。

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::sys::SysEnv;

pub const DEFAULT_MODULES_ROOT: &str = "/data/adb/modules";
const MAX_INSPECT_BYTES: usize = 65536;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledModuleInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub level: &'static str, // "high" | "warn"
    pub category: &'static str,
    pub reason: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConflictReport {
    pub scanned_total: usize,
    pub active_total: usize,
    pub modules: Vec<InstalledModuleInfo>,
    pub conflicts: Vec<ConflictEntry>,
}

fn read_limited(path: &Path, limit: usize) -> Option<String> {
    let mut f = fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    let _ = f.by_ref().take(limit as u64).read_to_end(&mut buf);
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn parse_module_prop(dir: &Path, fallback_id: &str) -> (String, String, String, String) {
    let mut id = fallback_id.to_string();
    let mut name = fallback_id.to_string();
    let mut version = String::new();
    let mut desc = String::new();
    if let Some(txt) = read_limited(&dir.join("module.prop"), 8192) {
        for raw in txt.lines() {
            let line = raw.trim();
            if let Some((k, v)) = line.split_once('=') {
                let val = v.trim();
                match k.trim() {
                    "id" if !val.is_empty() => id = val.to_string(),
                    "name" if !val.is_empty() => name = val.to_string(),
                    "version" => version = val.to_string(),
                    "description" => desc = val.to_string(),
                    _ => {}
                }
            }
        }
    }
    (id, name, version, desc)
}

fn sanitize_kv_val(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\n' | '\r' | '\t' => ' ',
            _ => c,
        })
        .collect::<String>()
        .trim()
        .to_string()
}

fn inspect_module_dir(dir: &Path, folder_id: &str) -> (InstalledModuleInfo, Option<ConflictEntry>) {
    let active = !dir.join("disable").exists() && !dir.join("remove").exists();
    let (id, name, version, desc) = parse_module_prop(dir, folder_id);
    let info = InstalledModuleInfo {
        id: id.clone(),
        name: name.clone(),
        version: version.clone(),
        active,
    };
    if !active {
        return (info, None);
    }

    let id_low = id.to_ascii_lowercase();
    let meta_low = format!("{} {} {}", id_low, name.to_ascii_lowercase(), desc.to_ascii_lowercase());

    let mut script_blob = String::new();
    for rel in ["service.sh", "post-fs-data.sh", "system.prop"] {
        if let Some(txt) = read_limited(&dir.join(rel), MAX_INSPECT_BYTES) {
            script_blob.push_str(&txt);
            script_blob.push('\n');
        }
    }
    let sys_prop = read_limited(&dir.join("system.prop"), MAX_INSPECT_BYTES).unwrap_or_default();

    let mut level: &'static str = "";
    let mut cats: Vec<&'static str> = Vec::new();
    let mut reasons: Vec<&'static str> = Vec::new();

    // 1. 充电内核/强控冲突（高危）
    let has_cvchg_ko = dir.join("bin/ko").is_dir() && script_blob.contains("cvchg");
    let known_chg_id = matches!(
        id_low.as_str(),
        "cvchg"
            | "op13-cvchg"
            | "op13_cvchg"
            | "pkr110_menghuaovo"
            | "acc"
            | "acca"
            | "batterychargelimit"
            | "charge_controller"
            | "oplus_chg_unlock"
    );
    let touches_chg_nodes = script_blob.contains("/sys/module/cvchg")
        || script_blob.contains("UFCS_IBUS")
        || script_blob.contains("WIRED_FCC")
        || script_blob.contains("mmi_charging_enable")
        || script_blob.contains("bcc_current")
        || script_blob.contains("oplus_chg/battery/cool_down");
    if known_chg_id || has_cvchg_ko || touches_chg_nodes {
        level = "high";
        cats.push("charging");
        reasons.push("涉及充电强控/cvchg 节点，可能与本模块抢占控充或温控环");
    }

    // 2. ZRAM / LZ4KDS 冲突（高危）
    let known_zram_id = matches!(
        id_low.as_str(),
        "ace5pro_lz4kds" | "lz4kds" | "lz4kds_sidecar" | "op13_zram_extend" | "easy_zram"
    );
    let has_zram_preinit = dir.join("preinit/oplus_bsp_hybridswap_zram.ko").is_file()
        || dir.join("preinit/preinit.conf").is_file()
            && read_limited(&dir.join("preinit/preinit.conf"), 8192)
                .unwrap_or_default()
                .contains("zram");
    let touches_zram = script_blob.contains("/sys/block/zram0/comp_algorithm")
        || script_blob.contains("/sys/block/zram0/disksize");
    if known_zram_id || has_zram_preinit || touches_zram {
        level = "high";
        cats.push("zram");
        reasons.push("接管 ZRAM 或 LZ4KDS preinit，双开会导致重复重建或冲突");
    }

    // 3. 电池解容冲突
    let known_uv_id = matches!(id_low.as_str(), "uvctl" | "uv2800" | "dtbo_desc_module");
    let touches_uv = script_blob.contains("TARGET_SHUTDOWN_VOLTAGE")
        || script_blob.contains("TARGET_TERM_VOLTAGE");
    if known_uv_id || touches_uv {
        if level != "high" {
            level = "warn";
        }
        cats.push("jierong");
        reasons.push("修改电池关机/截止电压节点，与解容功能重叠");
    }

    // 4. 触控采样率冲突
    let touches_touch = id_low.contains("oplustouchoptimize")
        || script_blob.contains("touchHidlTest")
        || script_blob.contains("tp_fw_update");
    if touches_touch {
        if level != "high" {
            level = "warn";
        }
        cats.push("touch");
        reasons.push("写入触控采样率或触控参数，与本模块触控优化重叠");
    }

    // 5. 媒体音量冲突
    let touches_vol = id_low == "acdh" || sys_prop.contains("ro.config.media_vol_steps");
    if touches_vol {
        if level != "high" {
            level = "warn";
        }
        cats.push("volume");
        reasons.push("修改 ro.config.media_vol_steps，与本模块媒体音量阶数重叠");
    }

    // 6. 温控/高刷类模块重叠提醒
    let touches_thermal_disp = script_blob.contains("SurfaceFlinger 1035")
        || (meta_low.contains("温控") && !cats.contains(&"charging"))
        || (meta_low.contains("快充") && !cats.contains(&"charging"));
    if touches_thermal_disp {
        if level != "high" {
            level = "warn";
        }
        cats.push("thermal_display");
        reasons.push("涉及系统温控/快充或刷新率控制，如出现降流或掉帧请先排查");
    }

    if cats.is_empty() {
        return (info, None);
    }

    let primary_cat = cats[0];
    let entry = ConflictEntry {
        id,
        name,
        version,
        level: if level.is_empty() { "warn" } else { level },
        category: primary_cat,
        reason: reasons.join("；"),
    };
    (info, Some(entry))
}

/// 在指定模块根目录下执行只读冲突扫描（路径可注入，供单测使用）。
pub fn scan_conflicts_at(modules_root: &Path, self_id: &str) -> ConflictReport {
    let mut report = ConflictReport::default();
    let Ok(rd) = fs::read_dir(modules_root) else {
        return report;
    };
    let mut dirs: Vec<(String, PathBuf)> = Vec::new();
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(fname) = entry.file_name().to_str().map(|s| s.to_string()) else {
            continue;
        };
        if fname.starts_with('.') || fname == self_id {
            continue;
        }
        dirs.push((fname, path));
    }
    dirs.sort_by(|a, b| a.0.cmp(&b.0));

    for (fname, path) in dirs {
        report.scanned_total += 1;
        let (info, conflict) = inspect_module_dir(&path, &fname);
        if info.active {
            report.active_total += 1;
        }
        report.modules.push(info);
        if let Some(c) = conflict {
            report.conflicts.push(c);
        }
    }
    // 高危置前，其次按模块 ID 排序
    report.conflicts.sort_by(|a, b| {
        let ra = if a.level == "high" { 0 } else { 1 };
        let rb = if b.level == "high" { 0 } else { 1 };
        ra.cmp(&rb).then_with(|| a.id.cmp(&b.id))
    });
    report
}

/// 实机冲突扫描入口（单测下若未注入自定义目录则仅扫描 `$MODDIR/..` 若存在，不碰宿主机根）。
pub fn scan_conflicts(env: &SysEnv) -> ConflictReport {
    let self_id = env
        .mod_dir
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("menghua_ace5pro");
    let root = if cfg!(test) {
        env.mod_dir
            .parent()
            .unwrap_or_else(|| Path::new(DEFAULT_MODULES_ROOT))
    } else if Path::new(DEFAULT_MODULES_ROOT).is_dir() {
        Path::new(DEFAULT_MODULES_ROOT)
    } else {
        env.mod_dir
            .parent()
            .unwrap_or_else(|| Path::new(DEFAULT_MODULES_ROOT))
    };
    scan_conflicts_at(root, self_id)
}

/// 格式化为 WebUI CLI 可解析的 KV 输出。
pub fn format_kv(report: &ConflictReport) -> String {
    let high_cnt = report.conflicts.iter().filter(|c| c.level == "high").count();
    let warn_cnt = report.conflicts.iter().filter(|c| c.level != "high").count();
    let mut out = format!(
        "RESULT=ok\nCODE=ok\nSCANNED_MODULES={}\nACTIVE_MODULES={}\nCONFLICT_COUNT={}\nHIGH_COUNT={}\nWARN_COUNT={}\n",
        report.scanned_total,
        report.active_total,
        report.conflicts.len(),
        high_cnt,
        warn_cnt
    );
    for (idx, c) in report.conflicts.iter().enumerate() {
        let n = idx + 1;
        out.push_str(&format!("CONFLICT_{}_ID={}\n", n, sanitize_kv_val(&c.id)));
        out.push_str(&format!("CONFLICT_{}_NAME={}\n", n, sanitize_kv_val(&c.name)));
        out.push_str(&format!(
            "CONFLICT_{}_VERSION={}\n",
            n,
            sanitize_kv_val(&c.version)
        ));
        out.push_str(&format!("CONFLICT_{}_LEVEL={}\n", n, c.level));
        out.push_str(&format!("CONFLICT_{}_CAT={}\n", n, c.category));
        out.push_str(&format!(
            "CONFLICT_{}_REASON={}\n",
            n,
            sanitize_kv_val(&c.reason)
        ));
    }
    out
}

/// 格式化为脱敏诊断包附件（`02_state/conflicts.txt`）可读文本。
pub fn format_text_report(report: &ConflictReport) -> String {
    let high_cnt = report.conflicts.iter().filter(|c| c.level == "high").count();
    let warn_cnt = report.conflicts.iter().filter(|c| c.level != "high").count();
    let mut out = format!(
        "=== 冲突模块扫描报告 ===\nSCANNED_MODULES={}\nACTIVE_MODULES={}\nCONFLICT_COUNT={}\nHIGH_COUNT={}\nWARN_COUNT={}\n\n",
        report.scanned_total,
        report.active_total,
        report.conflicts.len(),
        high_cnt,
        warn_cnt
    );
    out.push_str("--- 冲突命中明细 ---\n");
    if report.conflicts.is_empty() {
        out.push_str("(未发现明显冲突模块)\n");
    } else {
        for c in &report.conflicts {
            out.push_str(&format!(
                "[{}][{}] {} ({} {}) : {}\n",
                c.level.to_ascii_uppercase(),
                c.category,
                c.id,
                c.name,
                c.version,
                c.reason
            ));
        }
    }
    out.push_str("\n--- 其他已安装模块清单 ---\n");
    if report.modules.is_empty() {
        out.push_str("(无其他模块或目录不可读)\n");
    } else {
        for m in &report.modules {
            out.push_str(&format!(
                "- {} [{}] {} {}\n",
                m.id,
                if m.active { "enabled" } else { "disabled" },
                m.name,
                m.version
            ));
        }
    }
    out
}
