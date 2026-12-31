// SPDX-License-Identifier: GPL-2.0-only
// Sanitized `.tar.gz` diagnostic bundle exporter (unified `diag_bundle` / `export bundle`).
// Packages redacted status/nodes/diag/snapshot, votable/config/state/logs, recent valid CSVs,
// and whitelist-filtered charging kernel dmesg lines for issue reporting.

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

fn read_dmesg_charging(max_lines: usize) -> (String, usize) {
    let dmesg_cmd = find_cmd("dmesg");
    let Ok(out) = Command::new(&dmesg_cmd).output() else {
        return (String::new(), 0);
    };
    if !out.status.success() {
        return (String::new(), 0);
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    filter_dmesg_charging_lines(&raw, max_lines)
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
}

fn diag_out_dir(env: &SysEnv) -> PathBuf {
    if cfg!(test) {
        return env.export_dir.clone();
    }
    if let Some(v) = std::env::var("MHT_DIAG_OUT_DIR")
        .ok()
        .filter(|v| !v.trim().is_empty())
    {
        return PathBuf::from(v);
    }
    let d = PathBuf::from("/sdcard/Download");
    if d.is_dir() {
        d
    } else {
        env.export_dir.clone()
    }
}

fn is_secret_key(k: &str) -> bool {
    let l = k.to_ascii_lowercase();
    [
        "serialno", "ssid", "psk", "password", "passwd", "token", "cookie", "secret", "auth",
    ]
    .iter()
    .any(|w| l.contains(w))
}

fn is_mac(s: &str) -> bool {
    if s.len() != 17 {
        return false;
    }
    let b = s.as_bytes();
    for (idx, &c) in b.iter().enumerate() {
        let ok = if idx % 3 == 2 {
            c == b':'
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
            if (15..=17).contains(&(i - start)) {
                out.push_str("[REDACTED]");
            } else {
                out.push_str(&s[start..i]);
            }
        } else {
            // 原样复制到下一个 ASCII 数字或字符串结尾；起点与终点都在 char 边界
            let start = i;
            while i < b.len() && !b[i].is_ascii_digit() {
                i += 1;
            }
            out.push_str(&s[start..i]);
        }
    }
    out
}

fn redact_emails(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            if w.contains('@') && w.contains('.') {
                "[REDACTED]"
            } else {
                w
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// 统一脱敏单行：serialno/SSID/PSK/密码/token/cookie/secret/auth、15–17 位数字、MAC、邮箱。
pub fn redact_line(line: &str) -> String {
    if let Some(eq) = line.find('=').filter(|&eq| is_secret_key(&line[..eq])) {
        return format!("{}=[REDACTED]", &line[..eq]);
    }
    let mut s = String::with_capacity(line.len());
    let mut i = 0;
    while i < line.len() {
        if line
            .get(i..i.saturating_add(17))
            .is_some_and(is_mac)
        {
            s.push_str("[REDACTED]");
            i += 17;
            continue;
        }
        // 按 UTF-8 字符边界前进，原样复制
        if let Some(ch) = line[i..].chars().next() {
            s.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    let s = redact_digits(&s);
    redact_emails(&s)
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

/// 内置 LZ4KDS 诊断采证（mm_stat / sddc_stat / 自检码 / 下游 holders / preinit.conf / ksud 状态）。
fn build_zram_lz4kds_report(env: &SysEnv) -> String {
    let zram_root = Path::new(crate::zram::ZRAM_ROOT);
    let mod_sys = Path::new(crate::zram_lz4kds::MOD_SYS_DIR);
    let mut out = String::new();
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
    let holders = crate::zram_lz4kds::read_downstream_holders(mod_sys);
    out.push_str(&format!(
        "downstream_ok={}\nholders={}\n",
        u8::from(holders.downstream_ok),
        holders.holders.join(",")
    ));
    out.push_str("\n=== ko_variant_probe ===\n");
    out.push_str(&crate::zram_lz4kds::describe_ko_variant_probe(Path::new(
        crate::zram_lz4kds::VENDOR_MODULES_DIR,
    )));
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

/// Build and write a sanitized `.tar.gz` diagnostic bundle (`menghua-tempo-diag-*.tar.gz`).
pub fn export_diag_bundle(
    env: &SysEnv,
    selected_csv: Option<&str>,
    include_dmesg: bool,
) -> Result<BundleReport, &'static str> {
    let out_dir = diag_out_dir(env);
    fs::create_dir_all(&out_dir).map_err(|_| "mkdir_failed")?;
    let tmp = env.log_dir.join(format!(".diag_tmp_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    for sub in ["02_state", "04_config", "05_logs", "06_csv"] {
        fs::create_dir_all(tmp.join(sub)).map_err(|_| "tmp_dir_unavailable")?;
    }

    let status_txt = cmd_status(env);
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
    let summary = format!(
        "=== 梦华 Ace 5 Pro 脱敏诊断包摘要 ===\nCOLLECTED_AT={}\nMODEL={}\nDEVICE={}\nBUILD_DISPLAY_ID={}\nKERNEL_RELEASE={}\nKMI={}\nMODULE_VERSION={}\nAPK_SHELL_VERSION={}\nROOT_SOLUTION={}\nNOTE=已排除设备序列号等唯一标识字段；全部文本经统一脱敏过滤\n",
        format_ymd_hms(),
        getprop_value("ro.product.model"),
        getprop_value("ro.product.device"),
        build,
        kernel,
        if kmi.is_empty() { "unknown".to_string() } else { kmi },
        mod_ver,
        apk_ver,
        root,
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
    if write_redacted(&tmp, "02_state/diag.txt", &diag_txt) {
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
    let adv_txt = crate::adv_info::cmd_adv_info(env, false);
    if write_redacted(&tmp, "02_state/adv_info.txt", &adv_txt) {
        files += 1;
    }
    let conflict_rep = crate::conflicts::scan_conflicts(env);
    let conflict_txt = crate::conflicts::format_text_report(&conflict_rep);
    if write_redacted(&tmp, "02_state/conflicts.txt", &conflict_txt) {
        files += 1;
    }

    for name in [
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
    ] {
        if let Some(txt) = read_full(&env.log_dir.join(name)) {
            let dst = format!("02_state/{}", name.trim_start_matches('.'));
            if write_redacted(&tmp, &dst, &txt) {
                files += 1;
            }
        }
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
    for (src, name) in [
        (
            env.mod_dir.join("touch_rules.conf"),
            "04_config/touch_rules.conf",
        ),
        (
            env.mod_dir.join("app_charge_rules.conf"),
            "04_config/app_charge_rules.conf",
        ),
        (
            env.mod_dir.join("app_names.conf"),
            "04_config/app_names.conf",
        ),
    ] {
        if read_full(&src).is_some_and(|txt| write_redacted(&tmp, name, &txt)) {
            files += 1;
        }
    }

    if let Some(log) = read_tail_text(&env.log_file(), 400) {
        let name = env
            .log_file()
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(crate::sys::LOG_FILE)
            .to_string();
        if write_redacted(&tmp, &format!("05_logs/{}", name), &log) {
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
    for (bn, path) in pick_non_empty_csvs(env, selected_csv)
        .into_iter()
        .take(2)
    {
        if read_csv_text(&path)
            .is_some_and(|txt| write_redacted(&tmp, &format!("06_csv/{}", bn), &txt))
        {
            files += 1;
            csv_count += 1;
        }
    }

    let mut dmesg_lines = 0usize;
    if include_dmesg {
        let (dm_txt, n) = read_dmesg_charging(MAX_DMESG_LINES);
        if n > 0 && write_redacted(&tmp, "dmesg_chg.txt", &dm_txt) {
            dmesg_lines = n;
            files += 1;
        }
    }

    let manifest = format!(
        "# menghua_tempo diagnostic bundle (sanitized)\n[FILES]\nfiles={}\ncsv_count={}\ndmesg_lines={}\n",
        files + 1, csv_count, dmesg_lines
    );
    if write_redacted(&tmp, "manifest.txt", &manifest) {
        files += 1;
    }

    let ts = format_compact_ts();
    let out_name = format!("menghua-tempo-diag-{}.tar.gz", ts);
    let out_path = out_dir.join(&out_name);
    let tmp_out = out_dir.join(format!(".{}.tmp.{}", out_name, std::process::id()));
    let status = Command::new(find_cmd("tar"))
        .arg("-czf")
        .arg(&tmp_out)
        .arg("-C")
        .arg(&tmp)
        .arg(".")
        .status();
    let ok = matches!(status, Ok(s) if s.success());
    let _ = fs::remove_dir_all(&tmp);
    if !ok {
        let _ = fs::remove_file(&tmp_out);
        return Err("archive_failed");
    }
    if fs::rename(&tmp_out, &out_path).is_err() {
        let _ = fs::remove_file(&tmp_out);
        return Err("rename_failed");
    }
    let bytes = fs::metadata(&out_path)
        .map(|m| m.len() as usize)
        .unwrap_or(0);
    Ok(BundleReport {
        path: out_path,
        bytes,
        files,
        csv_count,
        dmesg_lines,
    })
}
