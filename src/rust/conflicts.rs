// SPDX-License-Identifier: GPL-2.0-only
// 全链路冲突模块只读扫描器（供 `menghua_core webui conflicts`、`webui conflict_resolve` 与
// 脱敏诊断包 `02_state/conflicts.txt` 共用）。
// 仅做只读检测，绝不修改、禁用或删除任何第三方模块；用户二选一裁决由 `conflict_resolve` 显式执行。

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::sys::SysEnv;

pub const DEFAULT_MODULES_ROOT: &str = "/data/adb/modules";
pub const MODULES_UPDATE_ROOT: &str = "/data/adb/modules_update";
const MAX_INSPECT_BYTES: usize = 65536;
const MAX_ELF_PROBE_BYTES: usize = 2 * 1024 * 1024;

/// 本模块可控的功能域集合（与 WebUI 二选一裁决 `domains_csv` 严格一致）。
pub const DOMAINS: [&str; 6] = ["charging", "shell_temp", "zram", "touch", "jierong", "volume"];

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
    /// 涉及的功能域（`charging` / `shell_temp` / `zram` / `touch` / `jierong` / `volume`）。
    pub domains: Vec<&'static str>,
    /// 我方对应域当前配置是否已全部关闭（自动避让）。
    pub our_yielded: bool,
    /// 用户是否已在 `logs/conflict_decisions.conf` 拍板保留对方。
    pub acked: bool,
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

/// 短缩写严格词边界匹配：左右非 ASCII 字母数字即边界（`GApps` / `apps` / `access` / `hw_accel`
/// / `account` 绝不命中 `pps` / `acc`；`my_pps_mod` / `acc` 正常命中）。
pub fn has_word_token(haystack_low: &str, token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    let bytes = haystack_low.as_bytes();
    let tok = token.as_bytes();
    let is_alnum = |b: u8| b.is_ascii_alphanumeric();
    let mut i = 0usize;
    while i + tok.len() <= bytes.len() {
        if &bytes[i..i + tok.len()] == tok {
            let left_ok = i == 0 || !is_alnum(bytes[i - 1]);
            let right_ok = i + tok.len() == bytes.len() || !is_alnum(bytes[i + tok.len()]);
            if left_ok && right_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// 框架 / 挂载元模块 / 高刷搭档：一律豁免，绝不误报。
fn is_framework_exempt(id_low: &str) -> bool {
    const PREFIXES: [&str; 6] = [
        "magic_mount",
        "zygisk",
        "lsposed",
        "shamiko",
        "tricky_store",
        "playintegrity",
    ];
    if PREFIXES.iter().any(|p| id_low.starts_with(p)) {
        return true;
    }
    matches!(
        id_low,
        "oh_my_keymint"
            | "device_faker"
            | "universal_display_oc"
            | "coloros_game_refresh"
            | "cosa_injector"
    )
}

/// 模块是否含可执行 / 硬件配置载荷；纯静态 UI 美化 overlay（仅图标/主题资源）为 false。
fn has_payload(dir: &Path) -> bool {
    for rel in [
        "service.sh",
        "post-fs-data.sh",
        "boot-completed.sh",
        "action.sh",
        "system.prop",
        "sepolicy.rule",
    ] {
        if dir.join(rel).is_file() {
            return true;
        }
    }
    if dir.join("preinit").is_dir() || dir.join("bin").is_dir() {
        return true;
    }
    if dir.join("system/odm/firmware/tp").is_dir() || dir.join("odm/firmware/tp").is_dir() {
        return true;
    }
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.ends_with(".ko") {
                return true;
            }
        }
    }
    false
}

fn bytes_contains(hay: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || hay.len() < needle.len() {
        return false;
    }
    hay.windows(needle.len()).any(|w| w == needle)
}

const ELF_CHARGING: [&[u8]; 11] = [
    b"/proc/oplus-votable",
    b"/sys/class/oplus_chg",
    b"/sys/module/cvchg",
    b"UFCS_IBUS",
    b"UFCS_CURR",
    b"PPS_CURR",
    b"VOOC_CURR",
    b"WIRED_FCC",
    b"WIRED_ICL",
    b"mmi_charging_enable",
    b"bcc_current",
];
const ELF_SHELL_TEMP: [&[u8]; 2] = [b"/proc/shell-temp", b"dumpsys horae"];
const ELF_ZRAM: [&[u8]; 2] = [b"/sys/block/zram0", b"oplus_bsp_hybridswap_zram"];
const ELF_TOUCH: [&[u8]; 2] = [b"touchHidlTest", b"tp_fw_update"];
const ELF_JIERONG: [&[u8]; 3] = [
    b"GAUGE_SHUTDOWN_VOLTAGE",
    b"TARGET_SHUTDOWN_VOLTAGE",
    b"TARGET_TERM_VOLTAGE",
];
const ELF_VOLUME: [&[u8]; 1] = [b"ro.config.media_vol_steps"];

/// 有界 ELF 二进制探测：扫描 `dir/bin/*` 与 `dir` 根目录直接文件，仅读前 2 MiB，
/// 命中 ASCII 特征即归入对应功能域（覆盖闭源二进制野生模块）。
fn elf_domains(dir: &Path) -> Vec<&'static str> {
    let mut files: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.path().is_file() {
                files.push(e.path());
            }
        }
    }
    if let Ok(rd) = fs::read_dir(dir.join("bin")) {
        for e in rd.flatten() {
            if e.path().is_file() {
                files.push(e.path());
            }
        }
    }
    let mut out: Vec<&'static str> = Vec::new();
    for path in files {
        let Ok(mut f) = fs::File::open(&path) else {
            continue;
        };
        let mut buf = Vec::new();
        if f.by_ref().take(MAX_ELF_PROBE_BYTES as u64).read_to_end(&mut buf).is_err() {
            continue;
        }
        if buf.len() < 4 || &buf[..4] != b"\x7fELF" {
            continue;
        }
        if ELF_CHARGING.iter().any(|n| bytes_contains(&buf, n)) && !out.contains(&"charging") {
            out.push("charging");
        }
        if ELF_SHELL_TEMP.iter().any(|n| bytes_contains(&buf, n)) && !out.contains(&"shell_temp") {
            out.push("shell_temp");
        }
        if ELF_ZRAM.iter().any(|n| bytes_contains(&buf, n)) && !out.contains(&"zram") {
            out.push("zram");
        }
        if ELF_TOUCH.iter().any(|n| bytes_contains(&buf, n)) && !out.contains(&"touch") {
            out.push("touch");
        }
        if ELF_JIERONG.iter().any(|n| bytes_contains(&buf, n)) && !out.contains(&"jierong") {
            out.push("jierong");
        }
        if ELF_VOLUME.iter().any(|n| bytes_contains(&buf, n)) && !out.contains(&"volume") {
            out.push("volume");
        }
    }
    out
}

fn persistent_script_blob(dir: &Path) -> String {
    let mut blob = String::new();
    for rel in [
        "service.sh",
        "post-fs-data.sh",
        "boot-completed.sh",
        "system.prop",
    ] {
        if let Some(txt) = read_limited(&dir.join(rel), MAX_INSPECT_BYTES) {
            blob.push_str(&txt);
            blob.push('\n');
        }
    }
    blob
}

const HIGH_RISK_IDS: [&str; 14] = [
    "cvchg",
    "op13-cvchg",
    "op13_cvchg",
    "acc",
    "acca",
    "batterychargelimit",
    "charge_controller",
    "oplus_chg_unlock",
    "byby",
    "lz4kds",
    "lz4kds_sidecar",
    "op13_zram_extend",
    "ace5pro_lz4kds",
    "easy_zram",
];

const HIGH_RISK_CHARGING_IDS: [&str; 8] = [
    "cvchg",
    "op13-cvchg",
    "op13_cvchg",
    "acc",
    "acca",
    "batterychargelimit",
    "charge_controller",
    "oplus_chg_unlock",
];
const CHARGING_KEYWORDS: [&str; 7] = [
    "charging",
    "charge",
    "battery",
    "fastchg",
    "supervooc",
    "svooc",
    "ufcs",
];
const CHARGING_ZH: [&str; 5] = [
    "快充",
    "充电",
    "控充",
    "停充",
    "旁路",
];
const SHORT_TOKENS: [&str; 7] = ["pps", "vooc", "acc", "acca", "chg", "batt", "byby"];
const CHARGING_SCRIPT_FEATURES: [&str; 11] = [
    "/sys/module/cvchg",
    "UFCS_IBUS",
    "UFCS_CURR",
    "PPS_CURR",
    "VOOC_CURR",
    "WIRED_FCC",
    "WIRED_ICL",
    "mmi_charging_enable",
    "bcc_current",
    "/proc/oplus-votable",
    "/sys/class/oplus_chg",
];

fn domain_yielded(cfg: &Config, domain: &str) -> bool {
    match domain {
        "charging" => cfg.charge_enable == 0,
        "shell_temp" => cfg.shell_temp_inject == 0,
        "zram" => cfg.zram_enable == 0,
        "touch" => cfg.touch_enable == 0,
        "jierong" => cfg.shutdown_enable == 0,
        "volume" => cfg.media_volume_steps == 0,
        _ => false,
    }
}

fn inspect_module_dir(
    dir: &Path,
    folder_id: &str,
    force_inactive: bool,
    cfg: &Config,
    decisions: &HashMap<String, String>,
) -> (InstalledModuleInfo, Option<ConflictEntry>) {
    let active = !force_inactive && !dir.join("disable").exists() && !dir.join("remove").exists();
    let (id, name, version, _desc) = parse_module_prop(dir, folder_id);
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
    let folder_low = folder_id.to_ascii_lowercase();
    if is_framework_exempt(&id_low) || is_framework_exempt(&folder_low) {
        return (info, None);
    }
    // 仅匹配 id 与 name（对齐 customize.sh，避免 description 提及 battery/touch 等泛词误报）
    let meta_low = format!("{} {}", id_low, name.to_ascii_lowercase());
    let exact_high = HIGH_RISK_IDS.contains(&id_low.as_str())
        || HIGH_RISK_IDS.contains(&folder_low.as_str());
    // 纯静态 UI 美化 overlay（无任何可执行/硬件载荷）直接豁免；确凿高危 ID 不受此豁免。
    if !exact_high && !has_payload(dir) {
        return (info, None);
    }

    let blob = persistent_script_blob(dir);
    let action_blob = read_limited(&dir.join("action.sh"), MAX_INSPECT_BYTES).unwrap_or_default();
    let sys_prop = read_limited(&dir.join("system.prop"), MAX_INSPECT_BYTES).unwrap_or_default();
    let elf = elf_domains(dir);

    let mut domains: Vec<&'static str> = Vec::new();
    let mut reasons: Vec<String> = Vec::new();
    let mut high = false;

    // 1. 充电域
    let persistent_charging = CHARGING_SCRIPT_FEATURES
        .iter()
        .any(|f| blob.contains(f))
        || elf.contains(&"charging");
    let exact_charging = HIGH_RISK_CHARGING_IDS.contains(&id_low.as_str())
        || HIGH_RISK_CHARGING_IDS.contains(&folder_low.as_str());
    let name_charging = CHARGING_KEYWORDS.iter().any(|k| meta_low.contains(k))
        || CHARGING_ZH.iter().any(|k| meta_low.contains(k))
        || SHORT_TOKENS.iter().any(|t| has_word_token(&meta_low, t));
    if exact_charging || persistent_charging || name_charging {
        domains.push("charging");
        reasons.push("涉及充电强控/cvchg 节点，可能与本模块抢占控充或温控环".to_string());
        if exact_charging || persistent_charging {
            high = true;
        }
    }

    // 2. 壳温伪造域（含 action.sh 按需遮蔽 mmi_charging_enable / cool_down：仅 warn，不误判 high）
    let shell_temp_script = blob.contains("/proc/shell-temp")
        || blob.contains("dumpsys horae")
        || action_blob.contains("/proc/shell-temp")
        || action_blob.contains("dumpsys horae");
    let action_bind = (action_blob.contains("mount --bind")
        || action_blob.contains("mount -o bind"))
        && (action_blob.contains("mmi_charging_enable") || action_blob.contains("cool_down"));
    if shell_temp_script || action_bind || elf.contains(&"shell_temp") {
        domains.push("shell_temp");
        reasons.push(
            "常驻伪造 /proc/shell-temp 壳温（梦华萤律『门控壳温注入』已支持外部低温自动让渡与高温差托底协同，无需关闭）；若手动开启其管理器锁频开关会只读遮蔽 mmi_charging_enable 影响自定义停充"
                .to_string(),
        );
    }

    // 3. ZRAM / LZ4KDS 域
    let zram_preinit = dir.join("preinit/oplus_bsp_hybridswap_zram.ko").is_file()
        || dir.join("preinit/preinit.conf").is_file()
            && read_limited(&dir.join("preinit/preinit.conf"), 8192)
                .unwrap_or_default()
                .contains("zram");
    let zram_name = ["zram", "lz4k", "hybridswap", "内存压缩"]
        .iter()
        .any(|k| meta_low.contains(k));
    let zram_script = blob.contains("/sys/block/zram0")
        || blob.contains("oplus_bsp_hybridswap_zram")
        || elf.contains(&"zram");
    if zram_preinit || zram_name || zram_script {
        domains.push("zram");
        reasons.push("接管 ZRAM 或 LZ4KDS preinit，双开会导致重复重建或冲突".to_string());
        high = true;
    }

    // 4. 电池解容域
    let jierong_name = meta_low.contains("uvctl")
        || meta_low.contains("uv2800")
        || meta_low.contains("dtbo_desc_module")
        || meta_low.contains("解容");
    let jierong_script = blob.contains("GAUGE_SHUTDOWN_VOLTAGE")
        || blob.contains("TARGET_SHUTDOWN_VOLTAGE")
        || blob.contains("TARGET_TERM_VOLTAGE")
        || elf.contains(&"jierong");
    if jierong_name || jierong_script {
        domains.push("jierong");
        reasons.push("修改电池关机/截止电压节点，与解容功能重叠".to_string());
    }

    // 5. 触控域
    let touch_name = meta_low.contains("touch")
        || meta_low.contains("触控")
        || meta_low.contains("采样率");
    let touch_script = blob.contains("touchHidlTest")
        || blob.contains("tp_fw_update")
        || elf.contains(&"touch")
        || dir.join("system/odm/firmware/tp").is_dir()
        || dir.join("odm/firmware/tp").is_dir();
    if touch_name || touch_script {
        domains.push("touch");
        reasons.push("写入触控采样率或触控参数，与本模块触控优化重叠".to_string());
    }

    // 6. 媒体音量域
    let volume_hit = id_low == "acdh"
        || sys_prop.contains("ro.config.media_vol_steps")
        || elf.contains(&"volume");
    if volume_hit {
        domains.push("volume");
        reasons.push("修改 ro.config.media_vol_steps，与本模块媒体音量阶数重叠".to_string());
    }

    if domains.is_empty() {
        return (info, None);
    }

    let level: &'static str = if high { "high" } else { "warn" };
    let our_yielded = domains.iter().all(|d| domain_yielded(cfg, d));
    let acked = decisions.contains_key(&id);
    let entry = ConflictEntry {
        id,
        name,
        version,
        level,
        category: domains[0],
        reason: reasons.join("；"),
        domains,
        our_yielded,
        acked,
    };
    (info, Some(entry))
}

/// 在指定模块根目录下执行只读冲突扫描（兼容原单测与单根调用）。
#[allow(dead_code)]
pub fn scan_conflicts_at(modules_root: &Path, self_id: &str) -> ConflictReport {
    let cfg = Config::default();
    let decisions = HashMap::new();
    scan_conflicts_in_roots(&[modules_root], self_id, &cfg, &decisions)
}

/// 双根合并扫描：`roots` 按优先级排列，后者（`modules_update`）活跃版本覆盖前者内容视图；
/// 若任一根目录下存在 `disable` 或 `remove`（如更新后未重启前在管理器禁用/卸载），则继承非活跃状态。
pub fn scan_conflicts_in_roots(
    roots: &[&Path],
    self_id: &str,
    cfg: &Config,
    decisions: &HashMap<String, String>,
) -> ConflictReport {
    let mut report = ConflictReport::default();
    let mut dirs: Vec<(String, PathBuf, bool)> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for root in roots {
        let Ok(rd) = fs::read_dir(root) else {
            continue;
        };
        let mut entries: Vec<(String, PathBuf)> = rd
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| {
                e.file_name()
                    .to_str()
                    .map(|s| (s.to_string(), e.path()))
            })
            .filter(|(fname, _)| {
                !fname.starts_with('.') && fname != self_id && fname != crate::sys::MODULE_ID
            })
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        for (fname, path) in entries {
            let inactive_here = path.join("disable").exists() || path.join("remove").exists();
            if let Some(&i) = index.get(&fname) {
                dirs[i].2 |= inactive_here;
                if !inactive_here {
                    dirs[i].1 = path;
                }
            } else {
                index.insert(fname.clone(), dirs.len());
                dirs.push((fname, path, inactive_here));
            }
        }
    }
    dirs.sort_by(|a, b| a.0.cmp(&b.0));

    for (fname, path, any_inactive) in dirs {
        // V3.4.0：旧前身 menghua_ace5pro 若已带 disable/remove（跨 ID 升级退役待清理态），
        // 视为本家已退役前身，跳过冲突报警（不进入 scanned_total / conflicts）。
        if fname == LEGACY_SELF_ID && any_inactive {
            continue;
        }
        report.scanned_total += 1;
        let (info, conflict) = inspect_module_dir(&path, &fname, any_inactive, cfg, decisions);
        if info.active {
            report.active_total += 1;
        }
        report.modules.push(info);
        if let Some(mut c) = conflict {
            // 极端情况：旧前身未带 disable/remove 仍处于启用态 → 同源旧版并存提示停用旧版。
            if fname == LEGACY_SELF_ID {
                c.reason = format!(
                    "同源旧版并存：旧版「梦华工具箱」模块仍处于启用状态，请停用或卸载旧版 {}",
                    LEGACY_SELF_ID
                );
                if c.level == "high" {
                    c.level = "warn";
                }
                if !c.domains.contains(&"charging") {
                    c.domains.push("charging");
                }
            }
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

/// V3.4.0 前身模块 ID（跨 ID 升级后旧目录保留至重启清理）。
const LEGACY_SELF_ID: &str = crate::sys::LEGACY_MODULE_ID;

fn self_id_of(env: &SysEnv) -> String {
    env.mod_dir
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(crate::sys::MODULE_ID)
        .to_string()
}

/// 读取用户二选一裁决记录（`logs/conflict_decisions.conf`，每行 `<id>=<domains_csv>`）。
pub fn read_decisions(env: &SysEnv) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Ok(txt) = fs::read_to_string(env.log_dir.join("conflict_decisions.conf")) else {
        return out;
    };
    for raw in txt.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            if !k.is_empty() {
                out.insert(k.to_string(), v.trim().to_string());
            }
        }
    }
    out
}

/// 读取安装期自动避让记录（`logs/install_yields.conf`，每行 `<domain>\t<id>\t<name>`）。
pub fn read_install_yields(env: &SysEnv) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let Ok(txt) = fs::read_to_string(env.log_dir.join("install_yields.conf")) else {
        return out;
    };
    for raw in txt.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() >= 2 {
            out.push((
                parts[0].trim().to_string(),
                parts[1].trim().to_string(),
                parts
                    .get(2)
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default(),
            ));
        }
    }
    out
}

/// 实机冲突扫描入口（测试下仅扫描 `$MODDIR/..`，不碰宿主机根）。
pub fn scan_conflicts(env: &SysEnv) -> ConflictReport {
    let self_id = self_id_of(env);
    let (cfg, _) = crate::config::load_config_and_policy(env);
    let decisions = read_decisions(env);
    let fallback_parent = env
        .mod_dir
        .parent()
        .unwrap_or_else(|| Path::new(DEFAULT_MODULES_ROOT));
    let mut roots: Vec<PathBuf> = Vec::new();
    if cfg!(test) {
        roots.push(fallback_parent.to_path_buf());
    } else {
        if Path::new(DEFAULT_MODULES_ROOT).is_dir() {
            roots.push(PathBuf::from(DEFAULT_MODULES_ROOT));
        }
        if Path::new(MODULES_UPDATE_ROOT).is_dir() {
            roots.push(PathBuf::from(MODULES_UPDATE_ROOT));
        }
        if roots.is_empty() {
            roots.push(fallback_parent.to_path_buf());
        }
    }
    let refs: Vec<&Path> = roots.iter().map(|p| p.as_path()).collect();
    scan_conflicts_in_roots(&refs, &self_id, &cfg, &decisions)
}

/// 刷新轻量待确认缓存 `logs/.conflict_pending`（记录未确认活跃冲突 ID 与计数），
/// 供 `cmd_status` O(1) 读取，避免 2.5s 轮询全盘扫描 ELF。
pub fn refresh_pending_cache(env: &SysEnv, report: &ConflictReport) -> usize {
    let mut out = String::new();
    let mut n = 0usize;
    for c in &report.conflicts {
        if !c.acked {
            n += 1;
            out.push_str(&format!("id={}\n", c.id));
        }
    }
    let mut body = format!("count={}\n", n);
    body.push_str(&out);
    let _ = fs::write(env.log_dir.join(".conflict_pending"), body);
    n
}

/// 待确认冲突 ID 集合：`.conflict_pending` 缓存 ∪ `install_yields.conf`，扣除已裁决项。
pub fn pending_conflict_ids(env: &SysEnv) -> Vec<String> {
    let decisions = read_decisions(env);
    let mut ids: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    if let Ok(txt) = fs::read_to_string(env.log_dir.join(".conflict_pending")) {
        for raw in txt.lines() {
            if let Some(id) = raw.trim().strip_prefix("id=") {
                let id = id.trim();
                if !id.is_empty() && !decisions.contains_key(id) && seen.insert(id.to_string()) {
                    ids.push(id.to_string());
                }
            }
        }
    }
    for (_domain, id, _name) in read_install_yields(env) {
        if !id.is_empty() && !decisions.contains_key(&id) && seen.insert(id.clone()) {
            ids.push(id);
        }
    }
    ids
}

pub fn pending_conflict_count(env: &SysEnv) -> usize {
    pending_conflict_ids(env).len()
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
        out.push_str(&format!(
            "CONFLICT_{}_DOMAINS={}\n",
            n,
            c.domains.join(",")
        ));
        out.push_str(&format!(
            "CONFLICT_{}_OUR_YIELDED={}\n",
            n,
            u8::from(c.our_yielded)
        ));
        out.push_str(&format!("CONFLICT_{}_ACKED={}\n", n, u8::from(c.acked)));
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
                "[{}][{}] {} ({} {}) : {}\n    domains={} yielded={} acked={}\n",
                c.level.to_ascii_uppercase(),
                c.category,
                c.id,
                c.name,
                c.version,
                c.reason,
                c.domains.join(","),
                u8::from(c.our_yielded),
                u8::from(c.acked)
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
