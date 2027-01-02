// SPDX-License-Identifier: GPL-2.0-only
// V3.5.3 W4 F10：ColorOS 月度 OTA 前后 12 维兼容差异快照与基线轮转（纯只读极速采集 < 5ms）。

use std::collections::HashMap;
use std::path::Path;

use crate::config::load_config_and_policy;
use crate::control::parse_pps_unlock_stat;
use crate::sys::{
    cvchg_loaded, find_shell_tzs, is_mmi_bind_mounted, loaded_ko_abi, read_full, read_trimmed,
    write_atomic, SysEnv, VOT_NODES,
};

use super::getprop_value;
use super::timeline::sanitize_tl_field;

pub(crate) const COMPAT_IDS: [&str; 12] = [
    "rom_build",
    "kernel_kmi",
    "cvchg_ko",
    "pps_55w",
    "votables_core",
    "mmi_plc",
    "shell_tzs",
    "dtbo_caps",
    "batt_health_dt",
    "zram_lz4kds",
    "touch_chan",
    "super_ps_xml",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CompatSnapshot {
    pub rom_build: String,
    pub kernel_kmi: String,
    pub cvchg_ko: String,
    pub pps_55w: String,
    pub votables_core: String,
    pub mmi_plc: String,
    pub shell_tzs: String,
    pub dtbo_caps: String,
    pub batt_health_dt: String,
    pub zram_lz4kds: String,
    pub touch_chan: String,
    pub super_ps_xml: String,
}

impl CompatSnapshot {
    pub(crate) fn field(&self, id: &str) -> &str {
        match id {
            "rom_build" => &self.rom_build,
            "kernel_kmi" => &self.kernel_kmi,
            "cvchg_ko" => &self.cvchg_ko,
            "pps_55w" => &self.pps_55w,
            "votables_core" => &self.votables_core,
            "mmi_plc" => &self.mmi_plc,
            "shell_tzs" => &self.shell_tzs,
            "dtbo_caps" => &self.dtbo_caps,
            "batt_health_dt" => &self.batt_health_dt,
            "zram_lz4kds" => &self.zram_lz4kds,
            "touch_chan" => &self.touch_chan,
            "super_ps_xml" => &self.super_ps_xml,
            _ => "",
        }
    }

    pub(crate) fn set_field(&mut self, id: &str, val: String) {
        let v = sanitize_tl_field(&val);
        match id {
            "rom_build" => self.rom_build = v,
            "kernel_kmi" => self.kernel_kmi = v,
            "cvchg_ko" => self.cvchg_ko = v,
            "pps_55w" => self.pps_55w = v,
            "votables_core" => self.votables_core = v,
            "mmi_plc" => self.mmi_plc = v,
            "shell_tzs" => self.shell_tzs = v,
            "dtbo_caps" => self.dtbo_caps = v,
            "batt_health_dt" => self.batt_health_dt = v,
            "zram_lz4kds" => self.zram_lz4kds = v,
            "touch_chan" => self.touch_chan = v,
            "super_ps_xml" => self.super_ps_xml = v,
            _ => {}
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CompatDiffItem {
    pub id: &'static str,
    pub status: &'static str,
    pub prev_val: String,
    pub cur_val: String,
    pub note: String,
}

fn read_mock_compat_env(env: &SysEnv) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Some(txt) = read_full(&env.log_dir.join(".mock_compat_env")) {
        for raw in txt.lines() {
            if let Some((k, v)) = raw.trim().split_once('=') {
                map.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    map
}

fn read_kmi_gate_reason(env: &SysEnv) -> String {
    read_full(&env.kmi_gate_file())
        .and_then(|txt| {
            txt.lines().find_map(|l| {
                l.trim()
                    .strip_prefix("HOOK_FAIL_REASON=")
                    .map(|s| s.trim().to_string())
            })
        })
        .unwrap_or_default()
}

/// 采集当前本机 12 维兼容状态（纯只读、无 `dumpsys`/`dmesg`，`< 5ms`）。
/// 测试环境下未提供 `logs/.mock_compat_env` 时回退轻量默认值免跑宿主机外部 `getprop`。
pub(crate) fn collect_compat_snapshot(env: &SysEnv) -> CompatSnapshot {
    let mock = read_mock_compat_env(env);
    let (cfg, _) = load_config_and_policy(env);

    // 1. rom_build
    let rom_build = mock
        .get("ROM_BUILD")
        .cloned()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if cfg!(test) {
                "TEST_BUILD".to_string()
            } else {
                let v = getprop_value("ro.build.display.id");
                if v.is_empty() {
                    "unknown".to_string()
                } else {
                    v
                }
            }
        });

    // 2. kernel_kmi
    let osrel = mock
        .get("KERNEL_RELEASE")
        .cloned()
        .filter(|s| !s.is_empty())
        .or_else(|| read_trimmed(&env.osrelease_file).filter(|s| !s.is_empty()))
        .unwrap_or_else(|| "unknown".to_string());
    let kmi = crate::device::parse_kmi_key(&osrel).unwrap_or_else(|| "unknown".to_string());
    let kernel_kmi = format!("{} ({})", osrel, kmi);

    // 3. cvchg_ko
    let cvchg_ko = if cfg.charge_enable != 1 {
        "charge_off".to_string()
    } else if cvchg_loaded(env) {
        let abi = loaded_ko_abi(env).unwrap_or(0);
        format!("ok:abi{}", abi)
    } else {
        let reason = read_kmi_gate_reason(env);
        if reason.contains("kmi") || reason.contains("mismatch") || reason.contains("spoof") {
            "kmi_mismatch".to_string()
        } else {
            "unloaded".to_string()
        }
    };

    // 4. pps_55w
    let dtbo = crate::dtbo::read_dtbo_caps(env);
    let pps_55w = if dtbo.pps_5a == Some(true) {
        "dtbo_5a_native".to_string()
    } else if let Some(raw) = read_trimmed(&env.cvchg_param_dir.join("pps_unlock_stat")) {
        let restore_unconf = super::ownership::parse_pps_restore_unconfirmed(&raw) != 0;
        if let Some(st) = parse_pps_unlock_stat(&raw) {
            if st.canary || restore_unconf {
                "canary".to_string()
            } else if st.scan_ok {
                "hook_g_ready".to_string()
            } else {
                "unsupported".to_string()
            }
        } else {
            "unsupported".to_string()
        }
    } else {
        "unsupported".to_string()
    };

    // 5. votables_core
    let mut ready_vots = 0usize;
    let mut missing_vots: Vec<&str> = Vec::new();
    for &node in VOT_NODES {
        let d = env.vot_dir.join(node);
        if d.join("force_active").exists() && d.join("force_val").exists() {
            ready_vots += 1;
        } else {
            missing_vots.push(node);
        }
    }
    let votables_core = if missing_vots.is_empty() {
        format!("{}/{}:ok", ready_vots, VOT_NODES.len())
    } else {
        format!(
            "{}/{}:missing={}",
            ready_vots,
            VOT_NODES.len(),
            missing_vots.join(",")
        )
    };

    // 6. mmi_plc
    let mmi_s = if is_mmi_bind_mounted(env) {
        "bind"
    } else if env.mmi_file.exists() {
        "1"
    } else {
        "0"
    };
    let plc_ok = u8::from(env.plc_file.exists());
    let buck_ok = u8::from(env.vot_dir.join("PLC_FORCE_BUCK/force_active").exists());
    let mmi_plc = format!("mmi={},plc={},buck={}", mmi_s, plc_ok, buck_ok);

    // 7. shell_tzs
    let tzs = find_shell_tzs(env);
    let shell_tzs = if tzs.is_empty() {
        "0:none".to_string()
    } else {
        let names: Vec<String> = tzs
            .iter()
            .filter_map(|p| read_trimmed(&p.join("type")))
            .collect();
        format!("{}:{}", tzs.len(), names.join(","))
    };

    // 8. dtbo_caps
    let dtbo_caps = format!(
        "pps5a={},ufcs7a={},oc={}",
        crate::dtbo::bool_tri_str(dtbo.pps_5a),
        crate::dtbo::bool_tri_str(dtbo.ufcs_7a),
        dtbo.oc_hz
            .map_or_else(|| "unknown".to_string(), |v| v.to_string()),
    );

    // 9. batt_health_dt
    let (_, match_kind) = crate::batt_health::probe_term_coeff_path_kind(env);
    let batt_health_dt = match_kind.as_str().to_string();

    // 10. zram_lz4kds
    let lz = crate::zram::detect_lz4kds(env);
    let zram_lz4kds = if lz.module_active {
        "ext_module".to_string()
    } else if lz.algo_present || lz.sddc_present {
        "lz4kds_active".to_string()
    } else if lz.builtin_preinit_enabled || env.mod_dir.join("preinit/preinit.conf").is_file() {
        "preinit_ready".to_string()
    } else {
        "stock_zram".to_string()
    };

    // 11. touch_chan
    let hidl_ok = u8::from(crate::touch::find_touch_bin().is_some());
    let xml_ok = u8::from(
        crate::touch::read_overlay_state(env) == "ok"
            || env.mod_dir.join("touch/odm/firmware/tp/24811").is_dir(),
    );
    let touch_chan = format!("hidl={},xml24811={}", hidl_ok, xml_ok);

    // 12. super_ps_xml
    let xml_exists = u8::from(crate::low_batt::policy_xml().is_file());
    let bak_exists = u8::from(crate::low_batt::backup_file(env).is_file());
    let super_ps_xml = format!("policy_xml={},backup={}", xml_exists, bak_exists);

    let mut snap = CompatSnapshot::default();
    snap.set_field("rom_build", rom_build);
    snap.set_field("kernel_kmi", kernel_kmi);
    snap.set_field("cvchg_ko", cvchg_ko);
    snap.set_field("pps_55w", pps_55w);
    snap.set_field("votables_core", votables_core);
    snap.set_field("mmi_plc", mmi_plc);
    snap.set_field("shell_tzs", shell_tzs);
    snap.set_field("dtbo_caps", dtbo_caps);
    snap.set_field("batt_health_dt", batt_health_dt);
    snap.set_field("zram_lz4kds", zram_lz4kds);
    snap.set_field("touch_chan", touch_chan);
    snap.set_field("super_ps_xml", super_ps_xml);
    snap
}

pub(crate) fn write_compat_snapshot(path: &Path, snap: &CompatSnapshot) -> bool {
    let mut body = String::with_capacity(384);
    for &id in &COMPAT_IDS {
        body.push_str(id);
        body.push('=');
        body.push_str(&sanitize_tl_field(snap.field(id)));
        body.push('\n');
    }
    write_atomic(path, &body, 0o644, true).is_ok()
}

pub(crate) fn read_compat_snapshot(path: &Path) -> Option<CompatSnapshot> {
    let txt = read_full(path)?;
    let mut snap = CompatSnapshot::default();
    let mut seen = 0usize;
    for raw in txt.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            if COMPAT_IDS.contains(&key) {
                snap.set_field(key, v.trim().to_string());
                seen += 1;
            }
        }
    }
    if seen == 0 || snap.rom_build.is_empty() {
        None
    } else {
        Some(snap)
    }
}

/// 开机双阶段基线同步（紧接 `dtbo::check_ota_boot` 之后调用）：
/// - 首次启动：直接写入 `.last_good_compat`；
/// - 未跨 OTA 且核心 KO 未新出现 `kmi_mismatch`：静默刷新 `.last_good_compat`（保留已有 `.prev_good_compat`）；
/// - 跨 OTA / 刷内核：将旧 `base` 原子归档至 `.prev_good_compat`（已归档同版本则不覆写防多次重启冲毁），
///   暂不覆盖 `.last_good_compat`，直至用户调用 `ota_ack` 确认提升。
pub(crate) fn sync_boot_compat(env: &SysEnv, cur: &CompatSnapshot) -> bool {
    let last_path = env.last_good_compat_file();
    let prev_path = env.prev_good_compat_file();
    let Some(base) = read_compat_snapshot(&last_path) else {
        return write_compat_snapshot(&last_path, cur);
    };
    if base.rom_build == cur.rom_build && base.kernel_kmi == cur.kernel_kmi {
        if cur.cvchg_ko != "kmi_mismatch" {
            return write_compat_snapshot(&last_path, cur);
        }
        return true;
    }
    let need_archive = match read_compat_snapshot(&prev_path) {
        Some(existing_prev) => {
            existing_prev.rom_build != base.rom_build
                || existing_prev.kernel_kmi != base.kernel_kmi
        }
        None => true,
    };
    if need_archive {
        return write_compat_snapshot(&prev_path, &base);
    }
    true
}

/// 用户点击 `ota_ack` 时将当前实时状态提升写入 `.last_good_compat`（保留 `.prev_good_compat` 供事后复查）。
pub(crate) fn ack_compat_baseline(env: &SysEnv) -> bool {
    let cur = collect_compat_snapshot(env);
    let last_path = env.last_good_compat_file();
    let prev_path = env.prev_good_compat_file();
    if let Some(base) = read_compat_snapshot(&last_path) {
        if base.rom_build != cur.rom_build || base.kernel_kmi != cur.kernel_kmi {
            let need_archive = match read_compat_snapshot(&prev_path) {
                Some(ep) => ep.rom_build != base.rom_build || ep.kernel_kmi != base.kernel_kmi,
                None => true,
            };
            if need_archive {
                let _ = write_compat_snapshot(&prev_path, &base);
            }
        }
    }
    write_compat_snapshot(&last_path, &cur)
}

fn leading_usize(s: &str) -> Option<usize> {
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn kv_field<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    for part in s.split(',') {
        if let Some((k, v)) = part.split_once('=') {
            if k.trim() == key {
                return Some(v.trim());
            }
        }
    }
    None
}

fn rank_cvchg(v: &str) -> i32 {
    if v.starts_with("ok:") {
        3
    } else if v == "charge_off" {
        2
    } else if v == "unloaded" {
        1
    } else {
        0
    }
}

fn rank_pps55w(v: &str) -> i32 {
    match v {
        "dtbo_5a_native" => 3,
        "hook_g_ready" => 2,
        "unsupported" => 1,
        "canary" => 0,
        _ => 1,
    }
}

fn rank_batt_dt(v: &str) -> i32 {
    match v {
        "exact_model" => 3,
        "single_fallback" => 2,
        "consensus_fallback" => 1,
        _ => 0,
    }
}

fn rank_zram(v: &str) -> i32 {
    match v {
        "lz4kds_active" | "ext_module" => 2,
        "preinit_ready" => 1,
        _ => 0,
    }
}

fn score_mmi_plc(v: &str) -> i32 {
    let m = match kv_field(v, "mmi") {
        Some("1") => 2,
        Some("bind") => 1,
        _ => 0,
    };
    let p = i32::from(kv_field(v, "plc") == Some("1"));
    let b = i32::from(kv_field(v, "buck") == Some("1"));
    m + p + b
}

fn score_pair_flags(v: &str, k1: &str, k2: &str) -> i32 {
    i32::from(kv_field(v, k1) == Some("1")) + i32::from(kv_field(v, k2) == Some("1"))
}

/// 纯函数：比对单个兼容维度的 `prev_val -> cur_val`，返回 `(status, 中文说明)`。
pub(crate) fn classify_compat_item(id: &str, prev_val: &str, cur_val: &str) -> (&'static str, String) {
    if prev_val == cur_val {
        return ("unchanged", "无变化".to_string());
    }
    match id {
        "rom_build" => ("changed", "系统版本已更新".to_string()),
        "kernel_kmi" => ("changed", "内核或 KMI 版本已变更".to_string()),
        "cvchg_ko" => {
            let (pr, cr) = (rank_cvchg(prev_val), rank_cvchg(cur_val));
            if cr < pr {
                (
                    "regressed",
                    "内核钩子加载退化，请确认 KMI 匹配或检查内核版本伪装".to_string(),
                )
            } else if cr > pr {
                ("improved", "内核钩子已恢复或升级就绪".to_string())
            } else {
                ("changed", "内核模块状态变化".to_string())
            }
        }
        "pps_55w" => {
            let (pr, cr) = (rank_pps55w(prev_val), rank_pps55w(cur_val));
            if cr < pr {
                let note = if prev_val == "dtbo_5a_native" {
                    "原修改版 5A DTBO 可能被 OTA 还原，可打开萤律 DTBO 重新修补"
                } else {
                    "55W PPS 解锁能力下降，已自动 Fail-Closed 保护"
                };
                ("regressed", note.to_string())
            } else if cr > pr {
                ("improved", "55W PPS 能力增强".to_string())
            } else {
                ("changed", "55W PPS 路线切换".to_string())
            }
        }
        "votables_core" => {
            let (pn, cn) = (leading_usize(prev_val).unwrap_or(0), leading_usize(cur_val).unwrap_or(0));
            if cn < pn {
                (
                    "regressed",
                    "部分核心充电选票节点缺失，充电控流可能受限".to_string(),
                )
            } else if cn > pn {
                ("improved", "核心充电选票节点恢复完整".to_string())
            } else {
                ("changed", "选票节点明细变化".to_string())
            }
        }
        "mmi_plc" => {
            let (ps, cs) = (score_mmi_plc(prev_val), score_mmi_plc(cur_val));
            if cs < ps {
                (
                    "regressed",
                    "停充或旁路节点可用性降低（检查只读挂载或系统变更）".to_string(),
                )
            } else if cs > ps {
                ("improved", "停充或旁路节点恢复可用".to_string())
            } else {
                ("changed", "停充与旁路节点状态变化".to_string())
            }
        }
        "shell_tzs" => {
            let (pn, cn) = (leading_usize(prev_val).unwrap_or(0), leading_usize(cur_val).unwrap_or(0));
            if cn < pn {
                ("regressed", "可用壳温 emul_temp 温区数量减少".to_string())
            } else if cn > pn {
                ("improved", "可用壳温 emul_temp 温区增加".to_string())
            } else {
                ("changed", "壳温温区清单变化".to_string())
            }
        }
        "dtbo_caps" => {
            let p5a = kv_field(prev_val, "pps5a") == Some("1");
            let c5a = kv_field(cur_val, "pps5a") == Some("1");
            let p7a = kv_field(prev_val, "ufcs7a") == Some("1");
            let c7a = kv_field(cur_val, "ufcs7a") == Some("1");
            let poc = kv_field(prev_val, "oc").and_then(|s| s.parse::<i64>().ok()).unwrap_or(120);
            let coc = kv_field(cur_val, "oc").and_then(|s| s.parse::<i64>().ok()).unwrap_or(120);
            let lost = (p5a && !c5a) || (p7a && !c7a) || (poc > 120 && coc < poc);
            let gained = (!p5a && c5a) || (!p7a && c7a) || (coc > poc && coc > 120);
            if lost {
                (
                    "regressed",
                    "OTA 覆盖了修改版 DTBO，可打开萤律 DTBO 重新提取修补".to_string(),
                )
            } else if gained {
                ("improved", "DTBO 硬件能力已解锁或提升".to_string())
            } else {
                ("changed", "DTBO 探测状态变化".to_string())
            }
        }
        "batt_health_dt" => {
            let (pr, cr) = (rank_batt_dt(prev_val), rank_batt_dt(cur_val));
            if cr < pr {
                ("regressed", "设备树硅碳补偿表匹配降级".to_string())
            } else if cr > pr {
                ("improved", "设备树硅碳补偿表匹配提升".to_string())
            } else {
                ("changed", "电池补偿表匹配变化".to_string())
            }
        }
        "zram_lz4kds" => {
            let (pr, cr) = (rank_zram(prev_val), rank_zram(cur_val));
            if cr < pr {
                (
                    "regressed",
                    "LZ4KDS 驱动退回原厂 ZRAM，可重启触发跨版本自愈或重开 ZRAM".to_string(),
                )
            } else if cr > pr {
                ("improved", "LZ4KDS ZRAM 驱动已激活或就绪".to_string())
            } else {
                ("changed", "ZRAM 驱动来源变化".to_string())
            }
        }
        "touch_chan" => {
            let (ps, cs) = (
                score_pair_flags(prev_val, "hidl", "xml24811"),
                score_pair_flags(cur_val, "hidl", "xml24811"),
            );
            if cs < ps {
                ("regressed", "触控通道或 24811 XML 挂载退化".to_string())
            } else if cs > ps {
                ("improved", "触控通道能力恢复".to_string())
            } else {
                ("changed", "触控通道状态变化".to_string())
            }
        }
        "super_ps_xml" => {
            let (ps, cs) = (
                score_pair_flags(prev_val, "policy_xml", "backup"),
                score_pair_flags(cur_val, "policy_xml", "backup"),
            );
            if cs < ps {
                ("regressed", "防超级省电策略 XML 或备份缺失".to_string())
            } else if cs > ps {
                ("improved", "防超级省电策略 XML 与备份就绪".to_string())
            } else {
                ("changed", "防超级省电策略文件状态变化".to_string())
            }
        }
        _ => ("changed", "配置或运行态变化".to_string()),
    }
}

pub(crate) fn diff_snapshots(prev: &CompatSnapshot, cur: &CompatSnapshot) -> Vec<CompatDiffItem> {
    let mut items = Vec::with_capacity(COMPAT_IDS.len());
    for &id in &COMPAT_IDS {
        let pv = sanitize_tl_field(prev.field(id));
        let cv = sanitize_tl_field(cur.field(id));
        let (status, note) = classify_compat_item(id, &pv, &cv);
        items.push(CompatDiffItem {
            id,
            status,
            prev_val: pv,
            cur_val: cv,
            note: sanitize_tl_field(&note),
        });
    }
    items
}

pub fn cmd_compat_diff(env: &SysEnv) -> (i32, String) {
    let cur = collect_compat_snapshot(env);
    let ota_pending = env.log_dir.join(".ota_alert").is_file();
    let last_base = read_compat_snapshot(&env.last_good_compat_file());
    let prev_base = read_compat_snapshot(&env.prev_good_compat_file());

    let chosen_prev: Option<CompatSnapshot> = if ota_pending {
        last_base.clone().or(prev_base.clone())
    } else if let Some(pb) = prev_base
        .as_ref()
        .filter(|p| p.rom_build != cur.rom_build || p.kernel_kmi != cur.kernel_kmi)
    {
        Some(pb.clone())
    } else {
        last_base.clone()
    };

    let has_baseline = chosen_prev.is_some();
    let prev = chosen_prev.unwrap_or_else(|| cur.clone());
    let items = diff_snapshots(&prev, &cur);

    let (mut regressed, mut improved, mut changed, mut unchanged) = (0usize, 0usize, 0usize, 0usize);
    for it in &items {
        match it.status {
            "regressed" => regressed += 1,
            "improved" => improved += 1,
            "changed" => changed += 1,
            _ => unchanged += 1,
        }
    }
    let has_diff = has_baseline && (regressed + improved + changed > 0);

    let mut out = String::with_capacity(1024);
    out.push_str("RESULT=ok\n");
    out.push_str(&format!("HAS_BASELINE={}\n", u8::from(has_baseline)));
    out.push_str(&format!("HAS_DIFF={}\n", u8::from(has_diff)));
    out.push_str(&format!("OTA_PENDING_ACK={}\n", u8::from(ota_pending)));
    out.push_str(&format!("PREV_BUILD={}\n", sanitize_tl_field(&prev.rom_build)));
    out.push_str(&format!("CUR_BUILD={}\n", sanitize_tl_field(&cur.rom_build)));
    out.push_str(&format!("PREV_KERNEL={}\n", sanitize_tl_field(&prev.kernel_kmi)));
    out.push_str(&format!("CUR_KERNEL={}\n", sanitize_tl_field(&cur.kernel_kmi)));
    out.push_str(&format!("REGRESSED_COUNT={}\n", regressed));
    out.push_str(&format!("IMPROVED_COUNT={}\n", improved));
    out.push_str(&format!("CHANGED_COUNT={}\n", changed));
    out.push_str(&format!("UNCHANGED_COUNT={}\n", unchanged));
    out.push_str(&format!("DIFF_COUNT={}\n", items.len()));
    for (idx, it) in items.iter().enumerate() {
        out.push_str(&format!(
            "DIFF_{}={}|{}|{}|{}|{}\n",
            idx + 1,
            it.id,
            it.status,
            it.prev_val,
            it.cur_val,
            it.note,
        ));
    }
    (0, out)
}
