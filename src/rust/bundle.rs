// SPDX-License-Identifier: GPL-2.0-only
// Sanitized `.tar.gz` diagnostic bundle exporter (unified `diag_bundle` / `export bundle`).
// Packages redacted status/nodes/diag/snapshot, votable/config/state/logs, recent valid CSVs,
// and whitelist-filtered charging kernel dmesg lines for issue reporting.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::device::run_recon;
use crate::sys::{
    find_cmd, format_compact_ts, format_ymd_hms, read_full, read_trimmed, SysEnv,
};
use crate::webui::{
    cmd_diag, cmd_nodes, cmd_probe, cmd_status, count_csv_rows, getprop_value,
    list_csv_files_sorted, load_csv_row_cache, read_csv_text, read_tail_text, uname_r,
    validate_csv_name,
};

const MAX_RECENT_CSVS: usize = 3;
const MAX_DMESG_LINES: usize = 400;
const MAX_DMESG_BOOT_LINES: usize = 200;
const MAX_TOUCH_DIR_ENTRIES: usize = 64;
const MAX_TP_SUBDIRS: usize = 8;
const MAX_TP_SUBDIR_FILES: usize = 12;
const MAX_SERVICE_LIST_LINES: usize = 30;
const MAX_DISPLAY_SUMMARY_LINES: usize = 40;
pub const MAX_REPRO_NOTE_BYTES: usize = 2048;
pub const PREVIEW_REDACT_RULES: &str = "serialno,battery_sn,imei,mac,ipv4,third_party_pkgs";

const STATE_BUNDLE_FILES: &[&str] = &[
    ".state",
    ".thermal",
    ".dtbo_caps",
    ".ota_baseline",
    ".ota_alert",
    ".kmi_gate",
    ".watchdog",
    ".touch_state",
    ".first_run_done",
    ".session_adv",
    ".ui_prefs.json",
    ".touch_overlay",
    ".zram_managed",
    ".lz4kds_refresh_pending",
    ".ko_last_err",
    "install_yields.conf",
    "conflict_decisions.conf",
    ".reason_timeline",
    ".last_good_compat",
    ".prev_good_compat",
    ".last_conf_txn",
];

/// 纯 std 严格 Base64 解码器（供 F12 `--repro-b64` 复现说明使用；限 2048 B 且必须合法 UTF-8）。
pub fn decode_repro_note_b64(input: &str) -> Result<String, &'static str> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if cleaned.is_empty() || cleaned.len() % 4 != 0 {
        return Err("invalid_repro_note");
    }
    let val_of = |b: u8| -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    let total_chunks = cleaned.len() / 4;
    for (ci, chunk) in cleaned.chunks_exact(4).enumerate() {
        let is_last = ci + 1 == total_chunks;
        let pad = chunk.iter().filter(|&&b| b == b'=').count();
        if pad > 0 && !is_last {
            return Err("invalid_repro_note");
        }
        if pad > 2 || (pad == 1 && chunk[3] != b'=') || (pad == 2 && (chunk[2] != b'=' || chunk[3] != b'=')) {
            return Err("invalid_repro_note");
        }
        let a = val_of(chunk[0]).ok_or("invalid_repro_note")?;
        let b = val_of(chunk[1]).ok_or("invalid_repro_note")?;
        out.push((a << 2) | (b >> 4));
        if pad < 2 {
            let c = val_of(chunk[2]).ok_or("invalid_repro_note")?;
            out.push((b << 4) | (c >> 2));
            if pad == 0 {
                let d = val_of(chunk[3]).ok_or("invalid_repro_note")?;
                out.push((c << 6) | d);
            }
        }
        if out.len() > MAX_REPRO_NOTE_BYTES {
            return Err("invalid_repro_note");
        }
    }
    String::from_utf8(out).map_err(|_| "invalid_repro_note")
}

/// Standard IEEE 802.3 CRC-32 (`0xEDB88320` reflected polynomial).
#[cfg(test)]
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320u32 & mask);
        }
    }
    !crc
}

/// Strict charging-driver whitelist filter for kernel `dmesg` output.
/// Only keeps lines belonging to Oplus/cvchg charging subsystems and excludes boot command-line lines.
pub fn filter_dmesg_charging_lines(raw: &str, max_lines: usize) -> (String, usize) {
    const KEYWORDS: &[&str] = &[
        "oplus_chg",
        "oplus_ufcs",
        "oplus_pps",
        "oplus_vooc",
        "oplus_cpa",
        "oplus_gauge",
        "cpa_power",
        "cvchg",
        "battery_charger",
        "wired_online",
        "chg_type",
        "pmic_glink",
        "oplus-votable",
        "votable",
    ];
    let mut matched: Vec<&str> = Vec::new();
    for line in raw.lines() {
        let low = line.to_ascii_lowercase();
        if low.contains("command line:") || low.contains("serialno=") || low.contains("androidboot.")
        {
            continue;
        }
        if KEYWORDS.iter().any(|kw| low.contains(kw)) {
            matched.push(line);
        }
    }
    let start = matched.len().saturating_sub(max_lines);
    let kept = &matched[start..];
    if kept.is_empty() {
        return (String::new(), 0);
    }
    let mut out = String::with_capacity(kept.len() * 96);
    for l in kept {
        out.push_str(l);
        out.push('\n');
    }
    (out, kept.len())
}

/// V3.5.0（5C.6）：开机早启与跨机型模块侧载兼容白名单过滤（取匹配行**头部前 `max_lines` 行**，防止被尾部充电日志顶掉）。
/// 严格剔除 `command line:` / `serialno=` / `androidboot.`，且仅保留与本模块相关的 `avc: denied` 拒载行。
pub fn filter_dmesg_boot_compat_lines(raw: &str, max_lines: usize) -> (String, usize) {
    const BOOT_KEYWORDS: &[&str] = &[
        "ksu_preinit",
        "hybridswap",
        "zram",
        "zsmalloc",
        "lz4kd",
        "sddc",
        "disagrees about version",
        "unknown symbol",
        "vermagic",
        "invalid module format",
        "cvchg",
    ];
    const AVC_SCOPE_KEYWORDS: &[&str] = &[
        "cvchg", "zram", "preinit", "touch", "menghua", "ksud",
    ];
    if max_lines == 0 {
        return (String::new(), 0);
    }
    let mut matched: Vec<&str> = Vec::new();
    for line in raw.lines() {
        let low = line.to_ascii_lowercase();
        if low.contains("command line:")
            || low.contains("serialno=")
            || low.contains("androidboot.")
        {
            continue;
        }
        let hit_boot = BOOT_KEYWORDS.iter().any(|kw| low.contains(kw));
        let hit_avc = low.contains("avc: denied")
            && AVC_SCOPE_KEYWORDS.iter().any(|kw| low.contains(kw));
        if hit_boot || hit_avc {
            matched.push(line);
            if matched.len() >= max_lines {
                break;
            }
        }
    }
    if matched.is_empty() {
        return (String::new(), 0);
    }
    let mut out = String::with_capacity(matched.len() * 96);
    for l in &matched {
        out.push_str(l);
        out.push('\n');
    }
    (out, matched.len())
}

fn read_raw_dmesg() -> Option<String> {
    let dmesg_cmd = find_cmd("dmesg");
    let out = Command::new(&dmesg_cmd).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn pick_non_empty_csvs(env: &SysEnv, selected_csv: Option<&str>) -> Vec<(String, PathBuf)> {
    let all = list_csv_files_sorted(&env.log_dir, false);
    let (cache, _) = load_csv_row_cache(&env.csv_cache_file());
    let mut picked: Vec<(String, PathBuf)> = Vec::new();

    // Prioritize explicitly selected CSV if valid and present
    if let Some(sel) = selected_csv.filter(|s| validate_csv_name(s)) {
        let p = env.log_dir.join(sel);
        if p.is_file() {
            picked.push((sel.to_string(), p));
        }
    }

    for (bn, path, sz, mt) in all {
        if picked.len() >= MAX_RECENT_CSVS + usize::from(selected_csv.is_some()) {
            break;
        }
        if picked.iter().any(|(n, _)| n == &bn) {
            continue;
        }
        let rows = if bn.ends_with(".csv.gz") {
            cache
                .get(&bn)
                .filter(|&&(c_sz, c_mt, _)| c_sz == sz && c_mt == mt)
                .map(|&(_, _, r)| Some(r))
                .unwrap_or_else(|| count_csv_rows(&path))
        } else {
            count_csv_rows(&path)
        };
        // V3.3.0 4F（A08）：读取失败（None）不纳入诊断包，绝不当作 0 行误判。
        if rows.is_some_and(|r| r > 1) {
            picked.push((bn, path));
        }
        if picked.len() >= MAX_RECENT_CSVS && selected_csv.is_none() {
            break;
        }
    }
    picked
}

#[derive(Clone, Debug)]
pub struct BundleReport {
    pub path: PathBuf,
    pub bytes: usize,
    pub files: usize,
    pub csv_count: usize,
    pub dmesg_lines: usize,
    pub has_repro_note: bool,
}

#[derive(Clone, Debug)]
pub struct BundleExportOpts<'a> {
    pub selected_csv: Option<&'a str>,
    pub include_dmesg: bool,
    pub include_csv: bool,
    pub repro_note: Option<&'a str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundlePreviewItem {
    pub rel_path: String,
    pub est_bytes: u64,
    pub category: &'static str, // config | state | logs | csv | probe
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BundlePreview {
    pub total_files: usize,
    pub est_bytes: u64,
    pub csv_count: usize,
    pub items: Vec<BundlePreviewItem>,
}

/// 纯只读估算即将打包的文件清单与字节数（绝不建临时目录或运行 tar / dmesg）。
pub fn preview_diag_bundle(env: &SysEnv, include_csv: bool) -> BundlePreview {
    let mut items: Vec<BundlePreviewItem> = Vec::with_capacity(32);
    let mut push_item = |rel: String, est: u64, cat: &'static str| {
        items.push(BundlePreviewItem {
            rel_path: rel,
            est_bytes: est,
            category: cat,
        });
    };

    // 固定虚拟摘要 / 状态 / 探针快照（轻量静态估算）
    for (rel, est, cat) in [
        ("01_summary.txt", 1024u64, "probe"),
        ("02_state/status.txt", 6144, "state"),
        ("02_state/nodes.txt", 2048, "state"),
        ("02_state/diag.txt", 8192, "state"),
        ("02_state/recon.txt", 2048, "probe"),
        ("02_state/snapshot.txt", 8192, "state"),
        ("02_state/probe.txt", 1536, "probe"),
        ("02_state/zram_lz4kds.txt", 2048, "probe"),
        ("02_state/adv_info.txt", 1536, "probe"),
        ("02_state/conflicts.txt", 1536, "probe"),
        ("02_state/compat_probe.txt", 2048, "probe"),
        ("02_state/ownership.txt", 1536, "state"),
        ("02_state/runtime_stats.txt", 1024, "state"),
        ("02_state/compat_diff.txt", 2048, "probe"),
        ("02_state/preflight_audit.txt", 1536, "probe"),
        ("03_votable.txt", 4096, "state"),
    ] {
        push_item(rel.to_string(), est, cat);
    }

    // 磁盘实际存在的状态与标记文件
    for &name in STATE_BUNDLE_FILES {
        let meta = fs::metadata(env.log_dir.join(name))
            .ok()
            .filter(|m| m.is_file())
            .or_else(|| fs::metadata(env.mod_dir.join(name)).ok().filter(|m| m.is_file()));
        if let Some(m) = meta {
            push_item(
                format!("02_state/{}", name.trim_start_matches('.')),
                m.len(),
                "state",
            );
        }
    }

    // 配置文件与规则表
    let conf_read = env.conf_read_path();
    if let Ok(m) = fs::metadata(&conf_read) {
        if m.is_file() {
            let actual = conf_read
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(crate::sys::CONF_FILE);
            push_item(format!("04_config/{}", actual), m.len(), "config");
            if actual != crate::sys::CONF_FILE {
                push_item(
                    format!("04_config/{}", crate::sys::CONF_FILE),
                    m.len(),
                    "config",
                );
            }
        }
    }
    for name in ["touch_rules.conf", "app_charge_rules.conf", "app_names.conf"] {
        if let Ok(m) = fs::metadata(env.mod_dir.join(name)) {
            if m.is_file() {
                push_item(format!("04_config/{}", name), m.len(), "config");
            }
        }
    }
    if let Ok(m) = fs::metadata(env.session_notes_file()) {
        if m.is_file() {
            push_item("04_config/session_notes.conf".to_string(), m.len(), "config");
        }
    }

    // 日志文件（主日志仅截取尾 400 行，按 64 KiB 封顶估算）
    let main_log = env.log_file();
    if let Ok(m) = fs::metadata(&main_log) {
        if m.is_file() {
            let name = main_log
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(crate::sys::LOG_FILE);
            push_item(format!("05_logs/{}", name), m.len().min(65536), "logs");
        }
    }
    for name in ["touch.log", "touch-mount.log"] {
        if let Ok(m) = fs::metadata(env.log_dir.join(name)) {
            if m.is_file() {
                push_item(format!("05_logs/{}", name), m.len().min(32768), "logs");
            }
        }
    }

    // 最近有效 CSV（受 --no-csv 控制）
    let mut csv_count = 0usize;
    if include_csv {
        for (bn, path) in pick_non_empty_csvs(env, None).into_iter().take(MAX_RECENT_CSVS) {
            let raw_sz = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let est = if bn.ends_with(".gz") {
                raw_sz.saturating_mul(4).max(raw_sz)
            } else {
                raw_sz
            };
            push_item(format!("06_csv/{}", bn), est, "csv");
            csv_count += 1;
        }
    }

    push_item("manifest.txt".to_string(), 256, "state");

    let est_bytes = items.iter().fold(0u64, |acc, it| acc.saturating_add(it.est_bytes));
    BundlePreview {
        total_files: items.len(),
        est_bytes,
        csv_count,
        items,
    }
}

fn diag_out_candidates(env: &SysEnv) -> Vec<PathBuf> {
    if cfg!(test) {
        if let Some(v) = std::env::var("MHT_DIAG_OUT_DIR")
            .ok()
            .filter(|v| !v.trim().is_empty())
        {
            let primary = PathBuf::from(v);
            if primary != env.export_dir {
                return vec![primary, env.export_dir.clone()];
            }
            return vec![primary];
        }
        return vec![env.export_dir.clone()];
    }
    let mut dirs = Vec::new();
    if let Some(v) = std::env::var("MHT_DIAG_OUT_DIR")
        .ok()
        .filter(|v| !v.trim().is_empty())
    {
        dirs.push(PathBuf::from(v));
    } else {
        let d = PathBuf::from("/sdcard/Download");
        if d.is_dir() {
            dirs.push(d);
        }
    }
    if !dirs.contains(&env.export_dir) {
        dirs.push(env.export_dir.clone());
    }
    dirs
}

fn is_secret_key(k: &str) -> bool {
    let trimmed = k
        .trim()
        .trim_matches(|c: char| matches!(c, '"' | '\'' | '[' | ']' | '{' | '}' | '(' | ')'));
    if trimmed.is_empty() {
        return false;
    }
    let l = trimmed.to_ascii_lowercase();
    if l == "sn" || l.ends_with("_sn") || l.ends_with("-sn") || l.ends_with(".sn") {
        return true;
    }
    [
        "serialno",
        "serial_no",
        "battery_sn",
        "imei",
        "imsi",
        "iccid",
        "meid",
        "android_id",
        "bssid",
        "ssid",
        "psk",
        "password",
        "passwd",
        "token",
        "cookie",
        "secret",
        "auth",
    ]
    .iter()
    .any(|w| l.contains(w))
}

fn is_mac(s: &str) -> bool {
    if s.len() != 17 {
        return false;
    }
    let b = s.as_bytes();
    let sep = b[2];
    if sep != b':' && sep != b'-' {
        return false;
    }
    for (idx, &c) in b.iter().enumerate() {
        let ok = if idx % 3 == 2 {
            c == sep
        } else {
            c.is_ascii_hexdigit()
        };
        if !ok {
            return false;
        }
    }
    true
}

fn redact_digits(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            let len = i - start;
            let seg = &s[start..i];
            // 15–17 位（IMEI/IMSI）或 89 开头的 18–20 位（ICCID）统一脱敏。
            let is_iccid = (18..=20).contains(&len) && seg.starts_with("89");
            if (15..=17).contains(&len) || is_iccid {
                out.push_str("[REDACTED]");
            } else {
                out.push_str(seg);
            }
        } else {
            let start = i;
            while i < b.len() && !b[i].is_ascii_digit() {
                i += 1;
            }
            out.push_str(&s[start..i]);
        }
    }
    out
}

/// 版本号/ROM/内核属性行上下文识别（豁免类似 `16.0.3.200` / `6.6.118.1` 的四段版本号被误判为 IPv4）。
fn is_version_context_line(line: &str) -> bool {
    let low = line.to_ascii_lowercase();
    [
        "ro.build.",
        "ro.vendor.oplus.rom",
        "ro.oplus.version",
        "ro.system.build",
        "ro.product.build",
        "coloros",
        "realmeui",
        "oxygenos",
        "vermagic",
        "ota_",
        "ota ",
        "ota:",
        "_build=",
        "_kernel=",
        "linux version ",
        "mod_version=",
        "shell_version",
        "display.id",
        "incremental",
    ]
    .iter()
    .any(|kw| low.contains(kw))
}

fn parse_ipv4_at(bytes: &[u8], start: usize) -> Option<usize> {
    let mut pos = start;
    for oct in 0..4 {
        let d_start = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
        }
        let d_len = pos - d_start;
        if d_len == 0 || d_len > 3 {
            return None;
        }
        if d_len > 1 && bytes[d_start] == b'0' {
            return None;
        }
        let mut val = 0u32;
        for &b in &bytes[d_start..pos] {
            val = val * 10 + u32::from(b - b'0');
        }
        if val > 255 {
            return None;
        }
        if oct < 3 {
            if pos >= bytes.len() || bytes[pos] != b'.' {
                return None;
            }
            pos += 1;
        }
    }
    Some(pos)
}

fn redact_ipv4_in_line(line: &str) -> String {
    if is_version_context_line(line) {
        return line.to_string();
    }
    let b = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut i = 0usize;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let prev_blocks = i > 0
                && (b[i - 1].is_ascii_alphanumeric()
                    || matches!(b[i - 1], b'.' | b'_' | b'-'));
            if !prev_blocks {
                if let Some(end) = parse_ipv4_at(b, i) {
                    let next_blocks = end < b.len()
                        && (b[end].is_ascii_alphanumeric()
                            || matches!(b[end], b'.' | b'_' | b'('));
                    let prefix_low = line[..i].trim_end().to_ascii_lowercase();
                    let word_ver = [
                        "version", "ver", "build", "rom", "ota", "kernel", "release", "osrel",
                    ]
                    .iter()
                    .any(|w| {
                        prefix_low.ends_with(w)
                            || prefix_low.ends_with(&format!("{}=", w))
                            || prefix_low.ends_with(&format!("{}:", w))
                    });
                    if !next_blocks && !word_ver {
                        out.push_str("[REDACTED]");
                        i = end;
                        continue;
                    }
                }
            }
        }
        if let Some(ch) = line[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

fn is_key_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')
}

/// 逐段扫描单行中所有 `key=val`、`key="val"`、`"key":"val"`、`key: val` 敏感键值并原地脱敏值段。
fn redact_kv_segments(line: &str) -> String {
    // 整行单键值快路径（左侧无空白且命中敏感键名）：整值脱敏。
    if let Some(eq) = line.find('=') {
        let left = line[..eq].trim();
        if !left.is_empty()
            && !left.chars().any(char::is_whitespace)
            && is_secret_key(left)
            && !line[eq + 1..].contains('=')
        {
            return format!("{}=[REDACTED]", &line[..eq]);
        }
    }

    let b = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut copied_until = 0usize;
    let mut i = 0usize;

    while i < b.len() {
        if b[i] == b'=' || b[i] == b':' {
            let sep = b[i];
            // 向左找键名（跳过可选引号与空白）
            let mut k_end = i;
            while k_end > copied_until && b[k_end - 1].is_ascii_whitespace() {
                k_end -= 1;
            }
            let quoted_key = k_end > copied_until && matches!(b[k_end - 1], b'"' | b'\'');
            if quoted_key {
                k_end -= 1;
            }
            let mut k_start = k_end;
            while k_start > copied_until && is_key_char(b[k_start - 1]) {
                k_start -= 1;
            }
            // `:` 仅在 JSON 引号键或明确独立词边界且后接值时作为键值分隔（防时间戳 12:34:56 与 MAC）
            let valid_colon = sep != b':'
                || quoted_key
                || (k_start < k_end
                    && (k_start == 0 || b[k_start - 1].is_ascii_whitespace() || matches!(b[k_start - 1], b',' | b';' | b'{' | b'[')));
            if valid_colon && k_start < k_end && is_secret_key(&line[k_start..k_end]) {
                let mut v_start = i + 1;
                while v_start < b.len() && (b[v_start] == b' ' || b[v_start] == b'\t') {
                    // `=` 后若直接空格说明是空值加下一段，不跨越空格吞下一段
                    if sep == b'=' {
                        break;
                    }
                    v_start += 1;
                }
                let v_end = if v_start < b.len() && (b[v_start] == b'"' || b[v_start] == b'\'') {
                    let q = b[v_start];
                    let mut p = v_start + 1;
                    while p < b.len() {
                        if b[p] == b'\\' && p + 1 < b.len() {
                            p += 2;
                            continue;
                        }
                        if b[p] == q {
                            p += 1;
                            break;
                        }
                        p += 1;
                    }
                    p
                } else {
                    let mut p = v_start;
                    while p < b.len()
                        && !b[p].is_ascii_whitespace()
                        && !matches!(b[p], b',' | b';' | b'&' | b'}' | b']' | b')')
                    {
                        p += 1;
                    }
                    p
                };
                out.push_str(&line[copied_until..v_start]);
                out.push_str("[REDACTED]");
                copied_until = v_end;
                i = v_end;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&line[copied_until..]);
    out
}

fn redact_emails(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            let clean = w.trim_matches(|c: char| matches!(c, '<' | '>' | '"' | '\'' | ',' | ';' | '(' | ')'));
            if let Some((user, dom)) = clean.split_once('@') {
                if !user.is_empty() && dom.contains('.') && !dom.starts_with('.') && !dom.ends_with('.') {
                    return "[REDACTED]";
                }
            }
            w
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// 统一脱敏单行：行首及行中段敏感键值、冒号/连字符 MAC、15–17 位 IMEI/IMSI 与 89 开头 ICCID、IPv4（豁免版本号）、邮箱。
pub fn redact_line(line: &str) -> String {
    let kv_redacted = redact_kv_segments(line);
    let mut s = String::with_capacity(kv_redacted.len());
    let mut i = 0;
    while i < kv_redacted.len() {
        if kv_redacted
            .get(i..i.saturating_add(17))
            .is_some_and(is_mac)
        {
            s.push_str("[REDACTED]");
            i += 17;
            continue;
        }
        if let Some(ch) = kv_redacted[i..].chars().next() {
            s.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    let s = redact_digits(&s);
    let s = redact_ipv4_in_line(&s);
    redact_emails(&s)
}

/// 单次诊断包导出会话内的第三方应用包名与中文名稳定代号匿名器（`app_001` / `[APP_NAME_001]`）。
#[derive(Default)]
pub(crate) struct PkgAnonymizer {
    map: HashMap<String, usize>,
}

impl PkgAnonymizer {
    pub(crate) fn is_exempt_system_pkg(pkg: &str) -> bool {
        let p = pkg.trim();
        if p.is_empty() || p == "-" || p == "none" || p == "unknown" || !p.contains('.') {
            return true;
        }
        p == "android"
            || [
                "com.android.",
                "com.oplus.",
                "com.coloros.",
                "com.oneplus.",
                "com.heytap.",
                "com.nearme.",
                "com.realme.",
                "com.qualcomm.",
                "com.qti.",
                "com.mediatek.",
                "com.google.android.",
                "com.menghua.",
            ]
            .iter()
            .any(|pfx| p.starts_with(pfx))
    }

    pub(crate) fn alias_pkg(&mut self, pkg: &str) -> String {
        let p = pkg.strip_suffix(".apk").unwrap_or(pkg).trim();
        if Self::is_exempt_system_pkg(p) {
            return pkg.trim().to_string();
        }
        let next = self.map.len() + 1;
        let id = *self.map.entry(p.to_string()).or_insert(next);
        format!("app_{:03}", id)
    }

    pub(crate) fn alias_pkg_and_name(&mut self, pkg: &str) -> (String, String) {
        let p = pkg.strip_suffix(".apk").unwrap_or(pkg).trim();
        if Self::is_exempt_system_pkg(p) {
            return (pkg.trim().to_string(), "[SYSTEM_APP]".to_string());
        }
        let next = self.map.len() + 1;
        let id = *self.map.entry(p.to_string()).or_insert(next);
        (format!("app_{:03}", id), format!("[APP_NAME_{:03}]", id))
    }

    /// 脱敏状态与日志文本中的 `APP_CHARGE_FG_PKG=`、`FG_PKG=`、`fg=` 包名字段。
    pub(crate) fn anonymize_status_or_log(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for raw_line in text.lines() {
            if let Some(rest) = raw_line.strip_prefix("APP_CHARGE_FG_PKG=") {
                out.push_str("APP_CHARGE_FG_PKG=");
                out.push_str(&self.alias_pkg(rest.trim()));
                out.push('\n');
                continue;
            }
            if let Some(rest) = raw_line.strip_prefix("FG_PKG=") {
                out.push_str("FG_PKG=");
                out.push_str(&self.alias_pkg(rest.trim()));
                out.push('\n');
                continue;
            }
            if raw_line.contains("fg=") {
                let replaced: Vec<String> = raw_line
                    .split_whitespace()
                    .map(|tok| {
                        if let Some(pkg) = tok.strip_prefix("fg=") {
                            format!("fg={}", self.alias_pkg(pkg))
                        } else {
                            tok.to_string()
                        }
                    })
                    .collect();
                out.push_str(&replaced.join(" "));
                out.push('\n');
                continue;
            }
            out.push_str(raw_line);
            out.push('\n');
        }
        out
    }

    /// 脱敏自由文本（如 `00_repro_note.txt`）：先处理 KV 形式，再将已注册包名与任意非系统
    /// 三段式反向域名包名（如 `com.xxx.yyy`）替换为统一 `app_NNN`，不误伤版本号与系统包名。
    pub(crate) fn anonymize_free_text(&mut self, text: &str) -> String {
        let mut s = self.anonymize_status_or_log(text);
        // 1) 优先按长度降序替换本会话已登记的全部第三方包名（覆盖二段式自定义规则）
        let mut known: Vec<(String, usize)> =
            self.map.iter().map(|(k, &v)| (k.clone(), v)).collect();
        known.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));
        for (pkg, idx) in known {
            if s.contains(&pkg) {
                s = s.replace(&pkg, &format!("app_{:03}", idx));
            }
        }
        // 2) 扫描自由文本中的非系统三段式 Android 包名（字母开头，段间以 '.' 连接）
        let mut out = String::with_capacity(s.len());
        let bytes = s.as_bytes();
        let is_pkg_char = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'.';
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i].is_ascii_alphabetic() {
                let start = i;
                while i < bytes.len() && is_pkg_char(bytes[i]) {
                    i += 1;
                }
                let raw_tok = &s[start..i];
                let trimmed_tok = raw_tok.trim_end_matches('.');
                let trailing_dots = &raw_tok[trimmed_tok.len()..];
                let segs: Vec<&str> = trimmed_tok.split('.').collect();
                let looks_like_pkg = segs.len() >= 3
                    && matches!(
                        segs[0],
                        "com" | "org" | "net" | "cn" | "io" | "tv" | "app" | "me" | "top" | "xyz"
                    )
                    && segs.iter().all(|seg| {
                        !seg.is_empty()
                            && seg.as_bytes()[0].is_ascii_alphabetic()
                            && seg
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    })
                    && !Self::is_exempt_system_pkg(trimmed_tok);
                if looks_like_pkg {
                    out.push_str(&self.alias_pkg(trimmed_tok));
                    out.push_str(trailing_dots);
                } else {
                    out.push_str(raw_tok);
                }
            } else {
                let ch = s[i..].chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
            }
        }
        out
    }

    /// 脱敏 `touch_rules.conf` / `app_charge_rules.conf`（保留右侧档位，左侧第三方包名映射为稳定 `app_NNN`）。
    pub(crate) fn anonymize_rule_conf(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for raw_line in text.lines() {
            let trimmed = raw_line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                out.push_str(raw_line);
                out.push('\n');
                continue;
            }
            let val_part = trimmed.split('#').next().unwrap_or(trimmed).trim();
            if let Some((k, v)) = val_part.split_once('=') {
                out.push_str(&self.alias_pkg(k.trim()));
                out.push('=');
                out.push_str(v.trim());
                out.push('\n');
            } else {
                out.push_str(raw_line);
                out.push('\n');
            }
        }
        out
    }

    /// 脱敏 `app_names.conf`（包名与用户自定义/抓取的中文应用名双匿名化）。
    pub(crate) fn anonymize_app_names_conf(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for raw_line in text.lines() {
            let trimmed = raw_line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                out.push_str(raw_line);
                out.push('\n');
                continue;
            }
            if let Some((k, _)) = trimmed.split_once('=') {
                let (alias_k, alias_v) = self.alias_pkg_and_name(k.trim());
                out.push_str(&alias_k);
                out.push('=');
                out.push_str(&alias_v);
                out.push('\n');
            }
        }
        out
    }
}

/// 统一脱敏（逐行）。
pub fn redact_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for line in input.lines() {
        out.push_str(&redact_line(line));
        out.push('\n');
    }
    out
}

fn write_redacted(dir: &Path, name: &str, content: &str) -> bool {
    let p = dir.join(name);
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(&p, redact_text(content)).is_ok()
}

/// 内置 LZ4KDS 诊断采证（mm_stat / sddc_stat / 自检码 / 下游 holders / KO 变体与字节核对 / 上游 zsmalloc CRC / metadata 巡检 / preinit.conf / ksud 状态）。
pub fn build_zram_lz4kds_report_at(
    env: &SysEnv,
    zram_root: &Path,
    mod_sys: &Path,
    vendor_modules_dir: &Path,
    metadata_roots: &[PathBuf],
) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "preinit_ko_match={}\n\n",
        crate::zram_lz4kds::check_preinit_ko_match(env, vendor_modules_dir)
    ));
    out.push_str("=== mm_stat ===\n");
    out.push_str(
        &read_full(&zram_root.join("mm_stat")).unwrap_or_else(|| "(missing)\n".to_string()),
    );
    out.push_str("\n=== sddc_stat ===\n");
    out.push_str(
        &read_full(&zram_root.join("sddc_stat")).unwrap_or_else(|| "(missing)\n".to_string()),
    );
    out.push_str("\n=== module_params ===\n");
    let params = crate::zram_lz4kds::read_module_params(mod_sys);
    out.push_str(&format!(
        "selftest_codec={}\nselftest_io={}\nlz4kds_nodegrade={}\n",
        params.selftest_codec.unwrap_or_default(),
        params.selftest_io.unwrap_or_default(),
        params.lz4kds_nodegrade.unwrap_or_default()
    ));
    out.push_str("\n=== downstream_holders ===\n");
    let holders = crate::zram_lz4kds::read_downstream_holders_with(mod_sys, vendor_modules_dir);
    out.push_str(&format!(
        "downstream_ok={}\nholders={}\n",
        u8::from(holders.downstream_ok),
        holders.holders.join(",")
    ));
    out.push_str("\n=== ko_variant_probe ===\n");
    out.push_str(&crate::zram_lz4kds::describe_ko_variant_probe(
        vendor_modules_dir,
    ));
    out.push_str("\n=== upstream zsmalloc exports ===\n");
    out.push_str(&crate::zram_lz4kds::describe_zsmalloc_exports_at(
        &vendor_modules_dir.join("oplus_bsp_zsmalloc.ko"),
    ));
    out.push_str("\n=== metadata preinit inspection ===\n");
    out.push_str(&crate::zram_lz4kds::inspect_metadata_preinit_roots(
        metadata_roots,
    ));
    out.push_str("\n=== preinit.conf ===\n");
    out.push_str(
        &read_full(
            &env.mod_dir
                .join(crate::zram_lz4kds::PREINIT_DIR)
                .join(crate::zram_lz4kds::PREINIT_CONF),
        )
        .unwrap_or_else(|| "(missing)\n".to_string()),
    );
    out.push_str("\n=== ksud module preinit status ===\n");
    if cfg!(test) {
        out.push_str("(skipped in test)\n");
    } else {
        match Command::new(find_cmd("ksud"))
            .args(["module", "preinit", "status"])
            .output()
        {
            Ok(o) if o.status.success() => {
                out.push_str(&String::from_utf8_lossy(&o.stdout));
            }
            Ok(_) => out.push_str("(command failed)\n"),
            Err(_) => out.push_str("(unavailable)\n"),
        }
    }
    out
}

fn build_zram_lz4kds_report(env: &SysEnv) -> String {
    let roots: Vec<PathBuf> = crate::zram_lz4kds::METADATA_PREINIT_ROOTS
        .iter()
        .chain(crate::zram_lz4kds::LEGACY_METADATA_PREINIT_ROOTS.iter())
        .map(PathBuf::from)
        .collect();
    build_zram_lz4kds_report_at(
        env,
        Path::new(crate::zram::ZRAM_ROOT),
        Path::new(crate::zram_lz4kds::MOD_SYS_DIR),
        Path::new(crate::zram_lz4kds::VENDOR_MODULES_DIR),
        &roots,
    )
}

fn non_empty_or(val: String, fallback: &str) -> String {
    let t = val.trim();
    if t.is_empty() {
        fallback.to_string()
    } else {
        t.to_string()
    }
}

fn run_readonly_cmd_first_line(candidates: &[&str], args: &[&str]) -> Option<String> {
    if cfg!(test) {
        return None;
    }
    for &cand in candidates {
        let bin = if cand.starts_with('/') {
            let p = PathBuf::from(cand);
            if !p.is_file() {
                continue;
            }
            p
        } else {
            find_cmd(cand)
        };
        if let Ok(o) = Command::new(&bin).args(args).output() {
            if o.status.success() {
                let s = String::from_utf8_lossy(&o.stdout);
                if let Some(first) = s.lines().map(str::trim).find(|l| !l.is_empty()) {
                    return Some(first.to_string());
                }
            }
        }
    }
    None
}

fn run_readonly_cmd_full(bin_name: &str, args: &[&str]) -> Option<String> {
    if cfg!(test) {
        return None;
    }
    let out = Command::new(find_cmd(bin_name)).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn read_prjname() -> String {
    if let Some(p) = read_trimmed(Path::new("/proc/oplusVersion/prjName")).filter(|s| !s.is_empty())
    {
        return p;
    }
    let sep = getprop_value("ro.separate.soft");
    if !sep.trim().is_empty() {
        return sep.trim().to_string();
    }
    non_empty_or(getprop_value("ro.boot.prjname"), "unknown")
}

fn read_root_version(root_solution: &str) -> String {
    if cfg!(test) {
        return "(skipped in test)".to_string();
    }
    let got = match root_solution {
        "KernelSU" => run_readonly_cmd_first_line(&["/data/adb/ksu/bin/ksud", "ksud"], &["-V"]),
        "APatch" => run_readonly_cmd_first_line(&["/data/adb/ap/bin/apd", "apd"], &["-V"]),
        "Magisk" => run_readonly_cmd_first_line(&["/data/adb/magisk/magisk", "magisk"], &["-v"]),
        _ => return "none".to_string(),
    };
    got.unwrap_or_else(|| "(unavailable)".to_string())
}

fn read_selinux_mode() -> String {
    if cfg!(test) {
        return "(skipped in test)".to_string();
    }
    if let Some(s) = run_readonly_cmd_first_line(&["getenforce"], &[]) {
        return s;
    }
    match read_trimmed(Path::new("/sys/fs/selinux/enforce")).as_deref() {
        Some("1") => "Enforcing".to_string(),
        Some("0") => "Permissive".to_string(),
        _ => "(unavailable)".to_string(),
    }
}

fn read_uptime_secs(uptime_path: &Path) -> String {
    read_trimmed(uptime_path)
        .and_then(|s| s.split_whitespace().next().map(str::to_string))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

/// 纯只读探测 `shell_back` thermal_zone（不写 `.shell_back_tz` 缓存，零副作用）。
fn probe_shell_back_readonly(thermal_root: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(thermal_root).ok()?;
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    dirs.sort();
    for path in dirs {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.starts_with("thermal_zone") || !path.is_dir() {
            continue;
        }
        if read_trimmed(&path.join("type")).as_deref() == Some("shell_back")
            && path.join("emul_temp").exists()
        {
            return Some(path);
        }
    }
    None
}

/// 过滤 `service list` 中与 `touch|tp` 相关的服务行（上限 `max_lines` 行）。
pub fn filter_service_list_touch(raw: &str, max_lines: usize) -> String {
    let mut out = String::new();
    let mut count = 0usize;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let low = trimmed.to_ascii_lowercase();
        if low.contains("touch") || crate::conflicts::has_word_token(&low, "tp") {
            out.push_str(trimmed);
            out.push('\n');
            count += 1;
            if count >= max_lines {
                break;
            }
        }
    }
    if out.is_empty() {
        "(none)\n".to_string()
    } else {
        out
    }
}

/// 精简 `dumpsys display` 显示模式表（仅保留 `mBaseDisplayInfo` / `activeModeId` / `supportedModes` 相关行，上限 `max_lines` 行）。
pub fn summarize_dumpsys_display_modes(raw: &str, max_lines: usize) -> String {
    let mut out = String::new();
    let mut count = 0usize;
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if t.contains("mBaseDisplayInfo")
            || t.contains("activeModeId")
            || t.contains("supportedModes")
            || t.starts_with("DisplayMode{")
            || t.starts_with("Mode{id=")
        {
            out.push_str(t);
            out.push('\n');
            count += 1;
            if count >= max_lines {
                break;
            }
        }
    }
    if out.is_empty() {
        "(no matching mode lines)\n".to_string()
    } else {
        out
    }
}

fn is_valid_pkg_token(pkg: &str) -> bool {
    pkg.len() >= 3
        && pkg.contains('.')
        && pkg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
}

/// 单次前台窗口解析可用性判定：仅返回 `"ok" | "empty" | "unavailable"`，严禁输出任何具体用户 App 包名。
pub fn classify_fg_probe_output(raw: Option<&str>) -> &'static str {
    let Some(text) = raw else {
        return "unavailable";
    };
    for line in text.lines() {
        if !(line.contains("ResumedActivity")
            || line.contains("topResumedActivity")
            || line.contains("mCurrentFocus"))
        {
            continue;
        }
        for tok in line.split_whitespace() {
            let cleaned = tok.trim_matches(|c: char| matches!(c, '{' | '}' | '(' | ')' | ',' | ';'));
            if let Some((pkg, act)) = cleaned.split_once('/') {
                if !act.is_empty() && is_valid_pkg_token(pkg) {
                    return "ok";
                }
            }
        }
    }
    "empty"
}

pub struct CompatProbePaths<'a> {
    pub bin_dirs: &'a [&'a Path],
    pub tp_fw_dir: &'a Path,
    pub proc_tp_dir: &'a Path,
    pub policy_xml: &'a Path,
    pub media_vol_ro: Option<&'a str>,
    pub media_vol_persist: Option<&'a str>,
    pub service_list_raw: Option<&'a str>,
    pub dumpsys_display_raw: Option<&'a str>,
    pub fg_window_raw: Option<&'a str>,
}

/// IDEA-39：纯只读扫描 `/odm/firmware/tp/*/` 一级子目录与文件名（不跟随 symlink，绝不读取文件内容）。
fn probe_tp_fw_tree(dir: &Path) -> String {
    let Ok(rd) = fs::read_dir(dir) else {
        return "(none)".to_string();
    };
    let mut subdirs: Vec<(String, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let ft = e.file_type().ok()?;
            if !ft.is_dir() {
                return None;
            }
            let name = e.file_name().to_str()?.to_string();
            Some((name, e.path()))
        })
        .collect();
    if subdirs.is_empty() {
        return "(none)".to_string();
    }
    subdirs.sort_by(|a, b| a.0.cmp(&b.0));
    subdirs.truncate(MAX_TP_SUBDIRS);
    let mut parts: Vec<String> = Vec::with_capacity(subdirs.len());
    for (sub_name, sub_path) in subdirs {
        let mut files: Vec<String> = fs::read_dir(&sub_path)
            .ok()
            .map(|sub_rd| {
                sub_rd
                    .flatten()
                    .filter_map(|e| {
                        let ft = e.file_type().ok()?;
                        if !ft.is_file() {
                            return None;
                        }
                        e.file_name().to_str().map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        files.truncate(MAX_TP_SUBDIR_FILES);
        parts.push(format!("{}:[{}]", sub_name, files.join(",")));
    }
    parts.join(";")
}

fn list_dir_names_capped(dir: &Path, cap: usize) -> String {
    if !dir.is_dir() {
        return "(missing)".to_string();
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return "(unreadable)".to_string();
    };
    let mut names: Vec<String> = rd
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .collect();
    names.sort();
    let total = names.len();
    names.truncate(cap);
    if names.is_empty() {
        "(empty)".to_string()
    } else if total > cap {
        format!("{} (+{} more)", names.join(","), total - cap)
    } else {
        names.join(",")
    }
}

/// V3.5.0（5C.6）：构建 `02_state/compat_probe.txt` 多机型全子系统只读兼容快照（路径与外部命令输出全部可注入）。
pub fn build_compat_probe_report_at(env: &SysEnv, paths: &CompatProbePaths<'_>) -> String {
    let mut out = String::with_capacity(2048);

    // 1. [CHARGING_AND_BATTERY_NODES]
    out.push_str("[CHARGING_AND_BATTERY_NODES]\n");
    let (tc_path, tc_match) = if let Some(ref p) = env.dt_term_coeff_file {
        if p.is_file() {
            (Some(p.clone()), "injected")
        } else {
            (None, "none")
        }
    } else {
        let (p, m) = crate::batt_health::probe_term_coeff_path_kind(env);
        (p, m.as_str())
    };
    out.push_str(&format!(
        "deep_spec,term_coeff: present={} match={} path={}\n",
        u8::from(tc_path.is_some()),
        tc_match,
        tc_path
            .as_ref()
            .map_or_else(|| "(none)".to_string(), |p| p.display().to_string())
    ));
    out.push_str(&format!(
        "dec_cv_cc: present={} path={}\n",
        u8::from(env.dec_cv_cc_file.is_file()),
        env.dec_cv_cc_file.display()
    ));
    out.push_str(&format!(
        "bcc_parms: present={} path={}\n",
        u8::from(env.bcc_parms_file.is_file()),
        env.bcc_parms_file.display()
    ));
    let qmax_node = env.batt_dir.join("batt_qmax");
    let qmax_sysfs = qmax_node.is_file();
    let qmax_col = read_full(&env.head_file)
        .map(|h| h.to_ascii_lowercase().contains("qmax"))
        .unwrap_or(false);
    out.push_str(&format!(
        "batt_qmax: present={} sysfs_node={} battery_log_col={} path={}\n",
        u8::from(qmax_sysfs || qmax_col),
        u8::from(qmax_sysfs),
        u8::from(qmax_col),
        qmax_node.display()
    ));
    let ddrc = crate::ddrc::probe_ddrc_summary(env);
    out.push_str(&format!(
        "ddrc_strategy: present={} rel={} orig_v0_mv={} orig_v1_mv={}\n",
        u8::from(ddrc.has_ddrc),
        if ddrc.ddrc_rel.is_empty() {
            "(none)"
        } else {
            &ddrc.ddrc_rel
        },
        ddrc.orig_v0_mv
            .map_or_else(|| "NA".to_string(), |v| v.to_string()),
        ddrc.orig_v1_mv
            .map_or_else(|| "NA".to_string(), |v| v.to_string())
    ));
    for vot in ["PLC_FORCE_BUCK", "WIRED_ICL", "WIRED_FCC"] {
        let vdir = env.vot_dir.join(vot);
        let present = vdir.join("status").is_file() || vdir.join("force_active").is_file();
        out.push_str(&format!(
            "{}: present={} path={}\n",
            vot,
            u8::from(present),
            vdir.display()
        ));
    }
    let sb = probe_shell_back_readonly(&env.thermal_root);
    out.push_str(&format!(
        "shell_back: present={} path={}\n",
        u8::from(sb.is_some()),
        sb.as_ref()
            .map_or_else(|| "(none)".to_string(), |p| p.display().to_string())
    ));

    // 2. [TOUCH_COMPAT]
    out.push_str("\n[TOUCH_COMPAT]\n");
    let mut touch_bins: Vec<String> = Vec::new();
    for dir in paths.bin_dirs {
        let Ok(rd) = fs::read_dir(dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let low = name.to_ascii_lowercase();
            if low.contains("touch")
                && (low.contains("test") || low.contains("hidl") || low.contains("aidl"))
            {
                #[cfg(unix)]
                let exec = {
                    use std::os::unix::fs::PermissionsExt;
                    fs::metadata(&p)
                        .map(|m| (m.permissions().mode() & 0o111) != 0)
                        .unwrap_or(false)
                };
                #[cfg(not(unix))]
                let exec = true;
                touch_bins.push(format!(
                    "{}({})",
                    p.display(),
                    if exec { "exec" } else { "noexec" }
                ));
            }
        }
    }
    touch_bins.sort();
    touch_bins.dedup();
    out.push_str(&format!(
        "touch_executables={}\n",
        if touch_bins.is_empty() {
            "(none)".to_string()
        } else {
            touch_bins.join(",")
        }
    ));
    out.push_str(&format!(
        "odm_firmware_tp={}\n",
        list_dir_names_capped(paths.tp_fw_dir, MAX_TOUCH_DIR_ENTRIES)
    ));
    out.push_str(&format!(
        "odm_firmware_tp_tree={}\n",
        probe_tp_fw_tree(paths.tp_fw_dir)
    ));
    out.push_str(&format!(
        "proc_touchpanel={}\n",
        list_dir_names_capped(paths.proc_tp_dir, MAX_TOUCH_DIR_ENTRIES)
    ));
    out.push_str("service_list_touch:\n");
    match paths.service_list_raw {
        Some(raw) => out.push_str(&filter_service_list_touch(raw, MAX_SERVICE_LIST_LINES)),
        None if cfg!(test) => out.push_str("(skipped in test)\n"),
        None => out.push_str("(unavailable)\n"),
    }

    // 3. [DISPLAY_COMPAT]
    out.push_str("\n[DISPLAY_COMPAT]\n");
    let doc_state = crate::display_oc::read_state(env);
    out.push_str(&format!(
        "cached_display_oc_state: max_hz={} active_hz={} supported_hz={}\n",
        doc_state.max_hz,
        doc_state.active_hz,
        crate::display_oc::join_hz(&doc_state.supported_hz)
    ));
    out.push_str("dumpsys_display_modes:\n");
    match paths.dumpsys_display_raw {
        Some(raw) => out.push_str(&summarize_dumpsys_display_modes(
            raw,
            MAX_DISPLAY_SUMMARY_LINES,
        )),
        None if cfg!(test) => out.push_str("(skipped in test)\n"),
        None => out.push_str("(unavailable)\n"),
    }

    // 4. [SYSTEM_ENHANCE_COMPAT]
    out.push_str("\n[SYSTEM_ENHANCE_COMPAT]\n");
    let ro_vol = paths
        .media_vol_ro
        .map(str::to_string)
        .unwrap_or_else(|| getprop_value("ro.config.media_vol_steps"));
    let persist_vol = paths
        .media_vol_persist
        .map(str::to_string)
        .unwrap_or_else(|| getprop_value("persist.sys.oplus.media_vol_steps"));
    out.push_str(&format!(
        "ro.config.media_vol_steps={}\npersist.sys.oplus.media_vol_steps={}\nmod_system_prop_present={}\n",
        non_empty_or(ro_vol, "(unset)"),
        non_empty_or(persist_vol, "(unset)"),
        u8::from(crate::volume::system_prop_path(env).is_file())
    ));
    let xml_meta = fs::metadata(paths.policy_xml).ok().filter(|m| m.is_file());
    let bak_path = crate::low_batt::backup_file(env);
    let bak_meta = fs::metadata(&bak_path).ok().filter(|m| m.is_file());
    out.push_str(&format!(
        "super_ps_target_xml: present={} size={} path={}\n",
        u8::from(xml_meta.is_some()),
        xml_meta.as_ref().map_or(0, |m| m.len()),
        paths.policy_xml.display()
    ));
    out.push_str(&format!(
        "super_ps_backup_xml: present={} size={} applied_marker={}\n",
        u8::from(bak_meta.is_some()),
        bak_meta.as_ref().map_or(0, |m| m.len()),
        u8::from(crate::low_batt::applied(env))
    ));
    let fg_status = if paths.fg_window_raw.is_some() {
        classify_fg_probe_output(paths.fg_window_raw)
    } else if cfg!(test) {
        "unavailable"
    } else {
        let raw = run_readonly_cmd_full("dumpsys", &["activity", "activities"]);
        classify_fg_probe_output(raw.as_deref())
    };
    out.push_str(&format!("fg_probe={}\n", fg_status));

    out
}

fn build_compat_probe_report(env: &SysEnv) -> String {
    let bin_dirs: [&Path; 6] = [
        Path::new("/odm/bin"),
        Path::new("/vendor/bin"),
        Path::new("/system/bin"),
        Path::new("/system_ext/bin"),
        Path::new("/odm/bin/hidl"),
        Path::new("/vendor/bin/hidl"),
    ];
    let policy_xml = crate::low_batt::policy_xml();
    let svc_raw = run_readonly_cmd_full("service", &["list"]);
    let disp_raw = run_readonly_cmd_full("dumpsys", &["display"]);
    let fg_raw = run_readonly_cmd_full("dumpsys", &["activity", "activities"]);
    let paths = CompatProbePaths {
        bin_dirs: &bin_dirs,
        tp_fw_dir: Path::new("/odm/firmware/tp"),
        proc_tp_dir: Path::new("/proc/touchpanel"),
        policy_xml: &policy_xml,
        media_vol_ro: None,
        media_vol_persist: None,
        service_list_raw: svc_raw.as_deref(),
        dumpsys_display_raw: disp_raw.as_deref(),
        fg_window_raw: fg_raw.as_deref(),
    };
    build_compat_probe_report_at(env, &paths)
}

/// Build and write a sanitized `.tar.gz` diagnostic bundle (`menghua-tempo-diag-*.tar.gz`).
pub fn export_diag_bundle(
    env: &SysEnv,
    selected_csv: Option<&str>,
    include_dmesg: bool,
) -> Result<BundleReport, &'static str> {
    export_diag_bundle_with_opts(
        env,
        &BundleExportOpts {
            selected_csv,
            include_dmesg,
            include_csv: true,
            repro_note: None,
        },
    )
}

/// V3.6.0 F12 扩展版诊断包导出：支持 `--no-csv` 跳过充电曲线与 `--repro-b64` 脱敏复现说明。
pub fn export_diag_bundle_with_opts(
    env: &SysEnv,
    opts: &BundleExportOpts<'_>,
) -> Result<BundleReport, &'static str> {
    let selected_csv = opts.selected_csv;
    let include_dmesg = opts.include_dmesg;
    let include_csv = opts.include_csv;
    let out_candidates = diag_out_candidates(env);
    let tmp = env.log_dir.join(format!(".diag_tmp_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    for sub in ["02_state", "04_config", "05_logs", "06_csv"] {
        fs::create_dir_all(tmp.join(sub)).map_err(|_| "tmp_dir_unavailable")?;
    }

    // V3.6.0 MHT-P2-PRIV（D04）：先预注册用户规则中的第三方包名建立包内稳定代号 app_001..，
    // 确保 02_state/status.txt、.state、日志与 04_config/*_rules.conf 保持关联且不泄露真实包名/中文名。
    let mut pkg_anon = PkgAnonymizer::default();
    let raw_touch_rules = read_full(&env.mod_dir.join("touch_rules.conf"));
    let raw_app_charge_rules = read_full(&env.mod_dir.join("app_charge_rules.conf"));
    let raw_app_names = read_full(&env.mod_dir.join("app_names.conf"));
    let anon_touch_rules = raw_touch_rules
        .as_deref()
        .map(|t| pkg_anon.anonymize_rule_conf(t));
    let anon_app_charge_rules = raw_app_charge_rules
        .as_deref()
        .map(|t| pkg_anon.anonymize_rule_conf(t));
    let anon_app_names = raw_app_names
        .as_deref()
        .map(|t| pkg_anon.anonymize_app_names_conf(t));

    let status_txt = pkg_anon.anonymize_status_or_log(&cmd_status(env));
    let recon_txt = run_recon(env);
    let nodes_txt = cmd_nodes(env);
    let diag_txt = cmd_diag(env);
    let kernel = uname_r();
    let kmi = crate::device::parse_kmi_key(&kernel).unwrap_or_default();
    let build = getprop_value("ro.build.display.id");
    let mut mod_ver = String::from("unknown");
    if let Some(prop) = read_full(&env.prop_file()) {
        for line in prop.lines() {
            if let Some(v) = line.strip_prefix("version=") {
                mod_ver = v.trim().to_string();
            }
        }
    }
    let apk_ver = read_trimmed(&env.mod_dir.join("apk/version"))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string());
    let root = if Path::new("/data/adb/ksu").is_dir() {
        "KernelSU"
    } else if Path::new("/data/adb/ap").is_dir() {
        "APatch"
    } else if Path::new("/data/adb/magisk").is_dir() {
        "Magisk"
    } else {
        "none"
    };

    let mut files = 0usize;
    let mut has_repro_note = false;
    // V3.6.0 F12（补强 #2）：复现说明同步走 PkgAnonymizer 自由文本脱敏 + write_redacted 双重脱敏写入根目录。
    if let Some(note) = opts.repro_note.filter(|s| !s.trim().is_empty()) {
        let note_anon = pkg_anon.anonymize_free_text(note);
        if write_redacted(&tmp, "00_repro_note.txt", &note_anon) {
            files += 1;
            has_repro_note = true;
        }
    }
    let proc_ver_line = read_trimmed(&env.proc_version_file)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string());
    let summary = format!(
        "=== 梦华萤律 (Menghua Tempo) 脱敏诊断包摘要 ===\nCOLLECTED_AT={}\nMODEL={}\nDEVICE={}\nPRJNAME={}\nSOC_PLATFORM={}\nANDROID_RELEASE={}\nBUILD_DISPLAY_ID={}\nKERNEL_RELEASE={}\nPROC_VERSION={}\nKMI={}\nMODULE_VERSION={}\nAPK_SHELL_VERSION={}\nROOT_SOLUTION={}\nROOT_VERSION={}\nSELINUX={}\nUPTIME_S={}\nNOTE=已排除设备序列号等唯一标识字段；全部文本经统一脱敏过滤\n",
        format_ymd_hms(),
        getprop_value("ro.product.model"),
        getprop_value("ro.product.device"),
        read_prjname(),
        non_empty_or(getprop_value("ro.board.platform"), "unknown"),
        non_empty_or(getprop_value("ro.build.version.release"), "unknown"),
        build,
        kernel,
        proc_ver_line,
        if kmi.is_empty() { "unknown".to_string() } else { kmi },
        mod_ver,
        apk_ver,
        root,
        read_root_version(root),
        read_selinux_mode(),
        read_uptime_secs(Path::new("/proc/uptime")),
    );
    if write_redacted(&tmp, "01_summary.txt", &summary) {
        files += 1;
    }
    if write_redacted(&tmp, "02_state/status.txt", &status_txt) {
        files += 1;
    }
    if write_redacted(&tmp, "02_state/nodes.txt", &nodes_txt) {
        files += 1;
    }
    let diag_anon = pkg_anon.anonymize_free_text(&diag_txt);
    if write_redacted(&tmp, "02_state/diag.txt", &diag_anon) {
        files += 1;
    }
    if write_redacted(&tmp, "02_state/recon.txt", &recon_txt) {
        files += 1;
    }
    let snap = format!(
        "=== module.prop ===\n{}\n=== build props ===\nro.build.display.id={}\nro.product.model={}\n=== uname ===\n{}\n=== status ===\n{}\n=== nodes ===\n{}\n",
        read_full(&env.prop_file()).unwrap_or_default(),
        getprop_value("ro.build.display.id"),
        getprop_value("ro.product.model"),
        kernel,
        status_txt,
        nodes_txt
    );
    if write_redacted(&tmp, "02_state/snapshot.txt", &snap) {
        files += 1;
    }
    let (_, probe_txt) = cmd_probe(env);
    if write_redacted(&tmp, "02_state/probe.txt", &probe_txt) {
        files += 1;
    }
    let zram_txt = build_zram_lz4kds_report(env);
    if write_redacted(&tmp, "02_state/zram_lz4kds.txt", &zram_txt) {
        files += 1;
    }
    // 在调用可能惰性回写缓存（如 cmd_adv_info -> .session_adv）的子命令前先采集磁盘既有状态文件，
    // 确保 preview_diag_bundle 与 export_diag_bundle_with_opts 文件计数 1:1 严格一致。
    for &name in STATE_BUNDLE_FILES {
        let content = read_full(&env.log_dir.join(name))
            .or_else(|| read_full(&env.mod_dir.join(name)));
        if let Some(txt) = content {
            let body = if name == ".state" {
                pkg_anon.anonymize_status_or_log(&txt)
            } else {
                txt
            };
            let dst = format!("02_state/{}", name.trim_start_matches('.'));
            if write_redacted(&tmp, &dst, &body) {
                files += 1;
            }
        }
    }

    let adv_txt = crate::adv_info::cmd_adv_info(env, false);
    if write_redacted(&tmp, "02_state/adv_info.txt", &adv_txt) {
        files += 1;
    }
    let conflict_rep = crate::conflicts::scan_conflicts(env);
    let conflict_txt = crate::conflicts::format_text_report(&conflict_rep);
    if write_redacted(&tmp, "02_state/conflicts.txt", &conflict_txt) {
        files += 1;
    }
    let compat_txt = build_compat_probe_report(env);
    if write_redacted(&tmp, "02_state/compat_probe.txt", &compat_txt) {
        files += 1;
    }
    let (_, own_txt) = crate::webui::ownership::cmd_ownership(env);
    if write_redacted(&tmp, "02_state/ownership.txt", &own_txt) {
        files += 1;
    }
    let (_, rs_txt) = crate::webui::runtime_stats::cmd_runtime_stats(env);
    if write_redacted(&tmp, "02_state/runtime_stats.txt", &rs_txt) {
        files += 1;
    }
    let (_, cd_txt) = crate::webui::compat_diff::cmd_compat_diff(env);
    if write_redacted(&tmp, "02_state/compat_diff.txt", &cd_txt) {
        files += 1;
    }
    let (_, pf_txt) = crate::webui::preflight::cmd_preflight_audit(env);
    if write_redacted(&tmp, "02_state/preflight_audit.txt", &pf_txt) {
        files += 1;
    }

    let mut vot = String::new();
    let vot_nodes: Vec<&str> = crate::sys::VOT_NODES
        .iter()
        .copied()
        .chain([
            "VOOC_CURR",
            "WIRED_FCC",
            "WIRED_ICL",
            "VOOC_NOT_ALLOW",
            "PPS_NOT_ALLOW",
            "UFCS_NOT_ALLOW",
        ])
        .collect();
    for node in vot_nodes {
        for f in ["force_active", "force_val"] {
            if let Some(v) = read_trimmed(&env.vot_dir.join(node).join(f)) {
                vot.push_str(&format!("{}/{}={}\n", node, f, v));
            }
        }
        // V3.3.0 4F：`status` 为多行选票面，必须 `read_full` 完整输出（禁止只读首行）。
        if let Some(v) = read_full(&env.vot_dir.join(node).join("status")) {
            vot.push_str(&format!("{}/status={}\n", node, v.trim_end_matches('\n')));
        }
    }
    if write_redacted(&tmp, "03_votable.txt", &vot) {
        files += 1;
    }

    // V3.4.0：配置读取走 conf_read_path()（新名优先，旧名回退）；包内统一以新名归档，
    // 若实际读到的是旧名文件则额外保留一份旧名副本便于人工比对。
    let conf_read = env.conf_read_path();
    if let Some(conf) = read_full(&conf_read) {
        let actual = conf_read
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(crate::sys::CONF_FILE);
        if write_redacted(&tmp, &format!("04_config/{}", actual), &conf) {
            files += 1;
        }
        if actual != crate::sys::CONF_FILE
            && write_redacted(&tmp, &format!("04_config/{}", crate::sys::CONF_FILE), &conf)
        {
            files += 1;
        }
    }
    for (anon_txt, name) in [
        (anon_touch_rules.as_deref(), "04_config/touch_rules.conf"),
        (
            anon_app_charge_rules.as_deref(),
            "04_config/app_charge_rules.conf",
        ),
        (anon_app_names.as_deref(), "04_config/app_names.conf"),
    ] {
        if anon_txt.is_some_and(|txt| write_redacted(&tmp, name, txt)) {
            files += 1;
        }
    }
    if let Some(raw_notes) = read_full(&env.session_notes_file()) {
        let anon_notes = pkg_anon.anonymize_free_text(&raw_notes);
        if write_redacted(&tmp, "04_config/session_notes.conf", &anon_notes) {
            files += 1;
        }
    }

    if let Some(log) = read_tail_text(&env.log_file(), 400) {
        let log_anon = pkg_anon.anonymize_status_or_log(&log);
        let name = env
            .log_file()
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(crate::sys::LOG_FILE)
            .to_string();
        if write_redacted(&tmp, &format!("05_logs/{}", name), &log_anon) {
            files += 1;
        }
    }
    for name in ["touch.log", "touch-mount.log"] {
        if read_tail_text(&env.log_dir.join(name), 200)
            .is_some_and(|txt| write_redacted(&tmp, &format!("05_logs/{}", name), &txt))
        {
            files += 1;
        }
    }

    let mut csv_count = 0usize;
    if include_csv {
        for (bn, path) in pick_non_empty_csvs(env, selected_csv)
            .into_iter()
            .take(MAX_RECENT_CSVS + usize::from(selected_csv.is_some()))
        {
            if read_csv_text(&path)
                .is_some_and(|txt| write_redacted(&tmp, &format!("06_csv/{}", bn), &txt))
            {
                files += 1;
                csv_count += 1;
            }
        }
    }

    let mut dmesg_lines = 0usize;
    let mut dmesg_boot_lines = 0usize;
    if include_dmesg {
        if let Some(raw_dm) = read_raw_dmesg() {
            let (dm_txt, n) = filter_dmesg_charging_lines(&raw_dm, MAX_DMESG_LINES);
            if n > 0 && write_redacted(&tmp, "dmesg_chg.txt", &dm_txt) {
                dmesg_lines = n;
                files += 1;
            }
            let (boot_txt, bn) = filter_dmesg_boot_compat_lines(&raw_dm, MAX_DMESG_BOOT_LINES);
            if bn > 0 && write_redacted(&tmp, "dmesg_boot_compat.txt", &boot_txt) {
                dmesg_boot_lines = bn;
                files += 1;
            }
        }
    }

    let manifest = format!(
        "# menghua_tempo diagnostic bundle (sanitized)\n[FILES]\nfiles={}\ncsv_count={}\ndmesg_lines={}\ndmesg_boot_lines={}\n",
        files + 1, csv_count, dmesg_lines, dmesg_boot_lines
    );
    if write_redacted(&tmp, "manifest.txt", &manifest) {
        files += 1;
    }

    let ts = format_compact_ts();
    let out_name = format!("menghua-tempo-diag-{}.tar.gz", ts);
    let mut last_err: &'static str = "mkdir_failed";
    let mut final_out_path: Option<PathBuf> = None;

    for out_dir in &out_candidates {
        if fs::create_dir_all(out_dir).is_err() {
            last_err = "mkdir_failed";
            continue;
        }
        let out_path = out_dir.join(&out_name);
        let tmp_out = out_dir.join(format!(".{}.tmp.{}", out_name, std::process::id()));
        // 先行写探测确保目标目录在当前挂载命名空间/FUSE 下真实可写；不可写立即回退 env.export_dir。
        if fs::write(&tmp_out, b"").is_err() {
            last_err = "archive_failed";
            continue;
        }
        let _ = fs::remove_file(&tmp_out);
        let status = Command::new(find_cmd("tar"))
            .arg("-czf")
            .arg(&tmp_out)
            .arg("-C")
            .arg(&tmp)
            .arg(".")
            .status();
        if !matches!(status, Ok(s) if s.success()) {
            let _ = fs::remove_file(&tmp_out);
            last_err = "archive_failed";
            continue;
        }
        if fs::rename(&tmp_out, &out_path).is_err() {
            let _ = fs::remove_file(&tmp_out);
            last_err = "rename_failed";
            continue;
        }
        final_out_path = Some(out_path);
        break;
    }

    let _ = fs::remove_dir_all(&tmp);
    let Some(out_path) = final_out_path else {
        return Err(last_err);
    };
    let bytes = fs::metadata(&out_path)
        .map(|m| m.len() as usize)
        .unwrap_or(0);
    Ok(BundleReport {
        path: out_path,
        bytes,
        files,
        csv_count,
        dmesg_lines,
        has_repro_note,
    })
}
