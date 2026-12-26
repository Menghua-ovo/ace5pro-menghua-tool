// SPDX-License-Identifier: GPL-2.0-only
// 梦华 Ace 5 Pro 独占：DTBO 能力缓存（logs/.dtbo_caps）与 OTA 变更自检
// （logs/.ota_baseline / logs/.ota_alert）—— 口径对齐现网 Shell
// `detect_dtbo_caps` / `dtbo_caps_load` / `ota_check_boot`。

use std::fs;
use std::path::{Path, PathBuf};

use crate::device::{find_dt_prop_matching, parse_fdt_u32_be};
use crate::sys::{read_full, write_atomic, SysEnv};

/// 5A PPS 判定阈值（对齐 legacy Shell `detect_dtbo_caps`）。
const DTBO_PPS_5A_MIN_MA: u32 = 5000;
/// UFCS 7A 判定阈值（对齐 legacy Shell `detect_dtbo_caps`）。
const DTBO_UFCS_7A_MIN_MA: u32 = 7000;
/// 未 OC 时的基准刷新率。
const DTBO_OC_BASE_HZ: u32 = 120;

/// DTBO 能力缓存（`logs/.dtbo_caps`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DtboCaps {
    /// `DTBO_PPS_5A`：`None` = unknown，`Some(true)` = 5A，`Some(false)` = 3A。
    pub pps_5a: Option<bool>,
    pub pps_ma: i64,
    /// `DTBO_UFCS_7A`：`None` = unknown。
    pub ufcs_7a: Option<bool>,
    /// `DTBO_OC_HZ`：`None` = unknown。
    pub oc_hz: Option<i64>,
    pub tool_installed: bool,
}

fn parse_bool_tri(v: &str) -> Option<bool> {
    match v.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

pub(crate) fn bool_tri_str(v: Option<bool>) -> &'static str {
    match v {
        Some(true) => "1",
        Some(false) => "0",
        None => "unknown",
    }
}

/// 读取 `logs/.dtbo_caps`（缺失时返回全 unknown 的默认值）。
pub fn read_dtbo_caps(env: &SysEnv) -> DtboCaps {
    let mut caps = DtboCaps {
        tool_installed: env.log_dir.join(".dtbo_tool").exists(),
        ..DtboCaps::default()
    };
    let Ok(txt) = fs::read_to_string(env.log_dir.join(".dtbo_caps")) else {
        return caps;
    };
    for raw in txt.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "DTBO_PPS_5A" => caps.pps_5a = parse_bool_tri(v),
                "DTBO_PPS_MA" => caps.pps_ma = v.trim().parse().unwrap_or(0),
                "DTBO_UFCS_7A" => caps.ufcs_7a = parse_bool_tri(v),
                "DTBO_OC_HZ" => caps.oc_hz = v.trim().parse().ok(),
                _ => {}
            }
        }
    }
    caps
}

/// 原子写回 `logs/.dtbo_caps`（与 Shell 输出字段顺序一致）。
pub fn write_dtbo_caps(env: &SysEnv, caps: &DtboCaps) -> bool {
    let body = format!(
        "DTBO_PPS_5A={}\nDTBO_PPS_MA={}\nDTBO_UFCS_7A={}\nDTBO_OC_HZ={}\n",
        bool_tri_str(caps.pps_5a),
        caps.pps_ma,
        bool_tri_str(caps.ufcs_7a),
        caps.oc_hz.map_or("unknown".to_string(), |v| v.to_string()),
    );
    write_atomic(&env.log_dir.join(".dtbo_caps"), &body, 0o644, true).is_ok()
}

/// 判断路径是否落在 devicetree 的 fixup / symbol 镜像子树里（legacy Shell 同样跳过）。
fn is_dt_fixup_path(path: &Path) -> bool {
    path.to_string_lossy()
        .split('/')
        .any(|seg| seg.contains("__local_fixups__") || seg.contains("__symbols__"))
}

/// 在 `dt_root` 下按「父目录名 + 属性名」查找 4 字节大端 u32 节点。
/// 顺序：`<parent>/<prop>` → `soc/<parent>/<prop>` → 有界递归（跳过 fixup/symbol 镜像）。
fn find_dt_u32_under_parent(dt_root: &Path, parent: &str, prop: &str) -> Option<u32> {
    for rel in [format!("{parent}/{prop}"), format!("soc/{parent}/{prop}")] {
        if let Some(v) = parse_fdt_u32_be(&dt_root.join(rel)) {
            return Some(v);
        }
    }
    if !dt_root.is_dir() {
        return None;
    }
    find_dt_prop_matching(dt_root, prop, 6, &|p: &Path| {
        if is_dt_fixup_path(p) {
            return None;
        }
        let parent_ok = p
            .parent()
            .and_then(|d| d.file_name())
            .and_then(|n| n.to_str())
            == Some(parent);
        if !parent_ok {
            return None;
        }
        parse_fdt_u32_be(p)
    })
}

fn panel_name_after<'a>(tok: &'a str, marker: &str) -> Option<&'a str> {
    let pos = tok.find(marker)?;
    let val = &tok[pos + marker.len()..];
    let name = val.split(':').next().unwrap_or("").trim();
    if name.starts_with("qcom,mdss_dsi_") || name.starts_with("mdss_dsi_") {
        Some(name)
    } else {
        None
    }
}

/// 从内核 cmdline 提取激活面板节点名（`msm_drm.dsi_display0=` 优先，`dsi_display0=` 兜底）。
fn parse_active_panel(cmdline: &str) -> Option<String> {
    let mut fallback: Option<&str> = None;
    for tok in cmdline.split_whitespace() {
        if let Some(name) = panel_name_after(tok, "msm_drm.dsi_display0=") {
            return Some(name.to_string());
        }
        if fallback.is_none() {
            fallback = panel_name_after(tok, "dsi_display0=");
        }
    }
    fallback.map(|s| s.to_string())
}

fn find_dt_dir_named(dir: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        if !ft.is_dir() {
            continue;
        }
        let fname = entry.file_name();
        let s = fname.to_string_lossy();
        if s.contains("__local_fixups__") || s.contains("__symbols__") {
            continue;
        }
        if s.as_ref() == name {
            return Some(entry.path());
        }
        if depth == 0 {
            continue;
        }
        if let Some(v) = find_dt_dir_named(&entry.path(), name, depth - 1) {
            return Some(v);
        }
    }
    None
}

/// 在 `dt_root` 下定位面板目录：优先 `soc/qcom,mdss_mdp@*/<panel>`，回退有界递归。
fn find_panel_dir(dt_root: &Path, panel: &str) -> Option<PathBuf> {
    let names: Vec<String> = if panel.starts_with("qcom,") {
        vec![panel.to_string()]
    } else {
        vec![panel.to_string(), format!("qcom,{panel}")]
    };
    if let Ok(entries) = fs::read_dir(dt_root.join("soc")) {
        for entry in entries.flatten() {
            let is_mdp = entry
                .file_name()
                .to_str()
                .is_some_and(|n| n.starts_with("qcom,mdss_mdp@"));
            if !is_mdp {
                continue;
            }
            for name in &names {
                let cand = entry.path().join(name);
                if cand.is_dir() {
                    return Some(cand);
                }
            }
        }
    }
    for name in &names {
        if let Some(dir) = find_dt_dir_named(dt_root, name, 6) {
            return Some(dir);
        }
    }
    None
}

/// 读取面板目录下所有 timing 的 `qcom,mdss-dsi-panel-framerate`（BE u32），按 legacy 口径返回 OC 刷新率。
fn panel_oc_hz(panel_dir: &Path) -> Option<i64> {
    let timings = panel_dir.join("qcom,mdss-dsi-display-timings");
    let entries = fs::read_dir(&timings).ok()?;
    let mut found = false;
    let mut max_hz = 0u32;
    for entry in entries.flatten() {
        let is_timing = entry
            .file_name()
            .to_str()
            .is_some_and(|n| n.starts_with("timing@"));
        if !is_timing {
            continue;
        }
        let prop = entry.path().join("qcom,mdss-dsi-panel-framerate");
        if let Some(v) = parse_fdt_u32_be(&prop) {
            found = true;
            if v > max_hz {
                max_hz = v;
            }
        }
    }
    if !found {
        return None;
    }
    Some(i64::from(if max_hz > DTBO_OC_BASE_HZ {
        max_hz
    } else {
        DTBO_OC_BASE_HZ
    }))
}

/// 开机检测修改版 DTBO 能力（对齐 legacy Shell `detect_dtbo_caps`）。
/// 线上读 `/proc/cmdline` 解析激活面板；节点缺失一律记 `None`（unknown），不误写 0。
pub fn detect_dtbo_caps(env: &SysEnv) -> DtboCaps {
    let cmdline = read_full(Path::new("/proc/cmdline")).unwrap_or_default();
    let mut caps = detect_dtbo_caps_with_cmdline(&env.dt_root, &cmdline);
    caps.tool_installed = env.log_dir.join(".dtbo_tool").exists();
    caps
}

/// 可测试入口：显式传入 devicetree 根目录与 cmdline 文本。
pub fn detect_dtbo_caps_with_cmdline(dt_root: &Path, cmdline: &str) -> DtboCaps {
    let pps = find_dt_u32_under_parent(dt_root, "oplus,pps_charge", "oplus,curr_max_ma");
    let ufcs = find_dt_u32_under_parent(dt_root, "oplus,ufcs_charge", "oplus,ufcs_ibat_over_third");
    let oc_hz = parse_active_panel(cmdline)
        .and_then(|p| find_panel_dir(dt_root, &p))
        .and_then(|d| panel_oc_hz(&d));
    DtboCaps {
        pps_5a: pps.map(|ma| ma >= DTBO_PPS_5A_MIN_MA),
        pps_ma: pps.map_or(0, i64::from),
        ufcs_7a: ufcs.map(|ma| ma >= DTBO_UFCS_7A_MIN_MA),
        oc_hz,
        tool_installed: false,
    }
}

/// OTA 基线（`logs/.ota_baseline`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OtaBaseline {
    pub build_id: String,
    pub kernel: String,
    pub kmi: String,
    pub dtbo_pps_5a: String,
    pub dtbo_ufcs_7a: String,
    pub dtbo_oc_hz: String,
}

/// OTA 告警（`logs/.ota_alert` 与 `OTA_*` 状态）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OtaAlert {
    pub prev_build: String,
    pub cur_build: String,
    pub prev_kernel: String,
    pub cur_kernel: String,
    pub ko_status: String,
    pub dtbo_reverted: bool,
    pub super_ps_warn: bool,
}

/// 读取 `logs/.ota_baseline`；缺 BUILD_ID/KERNEL 时视为无基线。
pub fn read_ota_baseline(env: &SysEnv) -> Option<OtaBaseline> {
    let txt = fs::read_to_string(env.log_dir.join(".ota_baseline")).ok()?;
    let mut b = OtaBaseline::default();
    for raw in txt.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim().to_string();
            match k.trim() {
                "BUILD_ID" => b.build_id = v,
                "KERNEL" => b.kernel = v,
                "KMI" => b.kmi = v,
                "DTBO_PPS_5A" => b.dtbo_pps_5a = v,
                "DTBO_UFCS_7A" => b.dtbo_ufcs_7a = v,
                "DTBO_OC_HZ" => b.dtbo_oc_hz = v,
                _ => {}
            }
        }
    }
    if b.build_id.is_empty() || b.kernel.is_empty() {
        None
    } else {
        Some(b)
    }
}

/// 原子写回 `logs/.ota_baseline`。
pub fn write_ota_baseline(env: &SysEnv, b: &OtaBaseline) -> bool {
    let body = format!(
        "BUILD_ID={}\nKERNEL={}\nKMI={}\nDTBO_PPS_5A={}\nDTBO_UFCS_7A={}\nDTBO_OC_HZ={}\n",
        b.build_id, b.kernel, b.kmi, b.dtbo_pps_5a, b.dtbo_ufcs_7a, b.dtbo_oc_hz
    );
    write_atomic(&env.log_dir.join(".ota_baseline"), &body, 0o644, true).is_ok()
}

/// 读取 `logs/.ota_alert`。
pub fn read_ota_alert(env: &SysEnv) -> Option<OtaAlert> {
    let txt = fs::read_to_string(env.log_dir.join(".ota_alert")).ok()?;
    let mut a = OtaAlert::default();
    for raw in txt.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim();
            match k.trim() {
                "OTA_PREV_BUILD" => a.prev_build = v.to_string(),
                "OTA_CUR_BUILD" => a.cur_build = v.to_string(),
                "OTA_PREV_KERNEL" => a.prev_kernel = v.to_string(),
                "OTA_CUR_KERNEL" => a.cur_kernel = v.to_string(),
                "OTA_KO_STATUS" => a.ko_status = v.to_string(),
                "OTA_DTBO_REVERTED" => a.dtbo_reverted = v == "1",
                "OTA_SUPER_PS_WARN" => a.super_ps_warn = v == "1",
                _ => {}
            }
        }
    }
    if a.cur_build.is_empty() && a.prev_build.is_empty() {
        None
    } else {
        Some(a)
    }
}

fn write_ota_alert(env: &SysEnv, a: &OtaAlert) -> bool {
    let body = format!(
        "OTA_PREV_BUILD={}\nOTA_CUR_BUILD={}\nOTA_PREV_KERNEL={}\nOTA_CUR_KERNEL={}\nOTA_KO_STATUS={}\nOTA_DTBO_REVERTED={}\nOTA_SUPER_PS_WARN={}\n",
        a.prev_build,
        a.cur_build,
        a.prev_kernel,
        a.cur_kernel,
        a.ko_status,
        u8::from(a.dtbo_reverted),
        u8::from(a.super_ps_warn),
    );
    write_atomic(&env.log_dir.join(".ota_alert"), &body, 0o644, true).is_ok()
}

fn dtbo_reverted(base: &OtaBaseline, caps: &DtboCaps) -> bool {
    let pps_reverted = base.dtbo_pps_5a == "1" && caps.pps_5a == Some(false);
    let ufcs_reverted = base.dtbo_ufcs_7a == "1" && caps.ufcs_7a == Some(false);
    let prev_oc = base.dtbo_oc_hz.trim().parse::<i64>().unwrap_or(0);
    let cur_oc = caps.oc_hz.unwrap_or(0);
    let oc_reverted = prev_oc > 120 && cur_oc > 0 && cur_oc <= 120;
    pps_reverted || ufcs_reverted || oc_reverted
}

fn baseline_from(cur_build: &str, cur_kernel: &str, cur_kmi: &str, caps: &DtboCaps) -> OtaBaseline {
    OtaBaseline {
        build_id: cur_build.to_string(),
        kernel: cur_kernel.to_string(),
        kmi: cur_kmi.to_string(),
        dtbo_pps_5a: bool_tri_str(caps.pps_5a).to_string(),
        dtbo_ufcs_7a: bool_tri_str(caps.ufcs_7a).to_string(),
        dtbo_oc_hz: caps.oc_hz.map_or("unknown".to_string(), |v| v.to_string()),
    }
}

/// 开机 OTA 自检（对齐 Shell `ota_check_boot`）：
/// - 无基线：只建基线，不告警；
/// - 同系统版本/内核：若 DTBO 能力变化则刷新基线，不告警；
/// - 版本或内核变化：写 `.ota_alert` 并返回告警结构。
///
/// `OTA_SUPER_PS_WARN`：启用 native 防超级省电且备份版本为空/与当前系统版本不同则告警。
pub fn check_ota_boot(
    env: &SysEnv,
    ko_status: &str,
    cur_build: &str,
    cur_kernel: &str,
    cur_kmi: &str,
    caps: &DtboCaps,
) -> Option<OtaAlert> {
    let alert_path = env.log_dir.join(".ota_alert");
    let Some(base) = read_ota_baseline(env) else {
        let _ = write_ota_baseline(env, &baseline_from(cur_build, cur_kernel, cur_kmi, caps));
        let _ = fs::remove_file(&alert_path);
        return None;
    };
    if base.build_id == cur_build && base.kernel == cur_kernel {
        let cur = baseline_from(cur_build, cur_kernel, cur_kmi, caps);
        if cur.dtbo_pps_5a != base.dtbo_pps_5a
            || cur.dtbo_ufcs_7a != base.dtbo_ufcs_7a
            || cur.dtbo_oc_hz != base.dtbo_oc_hz
        {
            let _ = write_ota_baseline(env, &cur);
        }
        let _ = fs::remove_file(&alert_path);
        return None;
    }
    let (cfg, _) = crate::config::load_config_and_policy(env);
    let super_ps_warn = crate::low_batt::backup_old(
        env,
        cur_build,
        cfg.low_batt_hold_enable,
        &cfg.low_batt_hold_mode,
    );
    let alert = OtaAlert {
        prev_build: base.build_id.clone(),
        cur_build: cur_build.to_string(),
        prev_kernel: base.kernel.clone(),
        cur_kernel: cur_kernel.to_string(),
        ko_status: ko_status.to_string(),
        dtbo_reverted: dtbo_reverted(&base, caps),
        super_ps_warn,
    };
    let _ = write_ota_alert(env, &alert);
    Some(alert)
}

/// 以当前 build/kernel/kmi 与 `.dtbo_caps` 重写 OTA 基线并清除告警（`ota_ack`）。
pub fn ack_ota_baseline(env: &SysEnv, build: &str, kernel: &str, kmi: &str) -> bool {
    let caps = read_dtbo_caps(env);
    if !write_ota_baseline(env, &baseline_from(build, kernel, kmi, &caps)) {
        return false;
    }
    let _ = fs::remove_file(env.log_dir.join(".ota_alert"));
    true
}
