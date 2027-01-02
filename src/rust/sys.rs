// SPDX-License-Identifier: GPL-2.0-only
// System, procfs, sysfs, votable, battery_log, PLC, shell_back, local timezone & process helpers.
// Architecture inspired by mingzun09/op13-cvchg (GPL-2.0-only).

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::device::{parse_kmi_key, PlatformCaps, ProtoDisableMode};

pub const MODULE_VERSION: &str = "v3.5.3";
/// V3.4.0 模块新名片（`module.prop` 的 `id=`）。
pub const MODULE_ID: &str = "menghua_tempo";
/// V3.4.0 前身模块 ID（跨 ID 升级后旧目录保留至重启清理）。
pub const LEGACY_MODULE_ID: &str = "menghua_ace5pro";
pub const CONF_FILE: &str = "menghua_tempo.conf";
pub const LEGACY_CONF_FILE: &str = "menghua_ace5pro.conf";
pub const LOG_FILE: &str = "menghua_tempo.log";
pub const LEGACY_LOG_FILE: &str = "menghua_ace5pro.log";
/// 新模块默认目录与旧目录（用于缺省回退）。
pub const DEFAULT_MODULE_DIR: &str = "/data/adb/modules/menghua_tempo";
pub const LEGACY_MODULE_DIR: &str = "/data/adb/modules/menghua_ace5pro";
/// Monotonic kernel module ABI version; must match `CVCHG_KO_ABI` in `src/cvchg.c`.
/// Bumped whenever hooks/params change so soft-reboot/in-place upgrades hot-replace stale `cvchg.ko`.
pub const EXPECTED_KO_ABI: i64 = 10;
/// Hard 11V-bus current upper bound for UFCS(15) (`13700 mA`).
pub const UFCS_CAP_MAX_LIMIT: i64 = 13700;
/// Hard 11V-bus current upper bound for PPS(8) (`6000 mA`, decoupled from per-device profile defaults).
pub const PPS_CAP_MAX_LIMIT: i64 = 6000;
/// 7-bit AP VOOCPHY SVOOC wire protocol ceiling (`127 * 100 mA = 12700 mA` IBUS).
pub const SVOOC_CAP_MAX_LIMIT: i64 = 12700;

/// 从 `/proc/version` 文本中提取内核 release（`Linux version <release> ...`）。
pub fn proc_version_release(proc_version: &str) -> Option<&str> {
    let s = proc_version.trim();
    if s.is_empty() {
        return None;
    }
    let rest = s.strip_prefix("Linux version ").unwrap_or(s);
    let rel = rest.split_whitespace().next()?;
    if rel.is_empty() {
        None
    } else {
        Some(rel)
    }
}

/// IDEA-05：对照 `uname -r` 与 `/proc/version` 判定 KMI 状态（纯只读、无 I/O）。
///
/// 返回：
/// - `ok`：两者都解析出标准 GKI KMI 且一致；
/// - `uname_spoof_suspect`：`uname -r` 缺标准 KMI 而 `/proc/version` 有（疑似 SuSFS/`uname`
///   伪装），或两者都解析出标准 KMI 但不一致（`uname` 被改写）；
/// - `nonstandard_kmi`：`/proc/version` 本身即非标准 KMI（内核被改），或两者均非标准；
/// - `unknown`：输入为空/无法解析。
pub fn detect_kmi_status(uname_r: &str, proc_version: &str) -> &'static str {
    let uname_rel = uname_r.trim();
    let proc_rel = proc_version_release(proc_version);
    let u = parse_kmi_key(uname_rel);
    let p = proc_rel.and_then(parse_kmi_key);

    match (u, p) {
        (Some(a), Some(b)) if a == b => "ok",
        (Some(_), Some(_)) => "uname_spoof_suspect",
        (None, Some(_)) => "uname_spoof_suspect",
        (Some(_), None) => "nonstandard_kmi",
        (None, None) => {
            if uname_rel.is_empty() && proc_rel.is_none() {
                "unknown"
            } else {
                "nonstandard_kmi"
            }
        }
    }
}

/// 进程内直读物理背光亮度（优先 `panel0-backlight/brightness`，缺失时扫描 `backlight_root/*/brightness`）。
pub fn read_backlight_brightness_in(backlight_root: &Path) -> Option<i64> {
    let primary = backlight_root.join("panel0-backlight/brightness");
    if let Some(n) = read_trimmed(&primary).and_then(|v| v.parse::<i64>().ok()) {
        return Some(n);
    }
    let mut dirs: Vec<PathBuf> = fs::read_dir(backlight_root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p.file_name().and_then(|n| n.to_str()) != Some("panel0-backlight"))
        .collect();
    dirs.sort();
    for dir in dirs {
        if let Some(n) = read_trimmed(&dir.join("brightness")).and_then(|v| v.parse::<i64>().ok()) {
            return Some(n);
        }
    }
    None
}

/// 进程内直读本机背光亮度（0 fork）。
pub fn read_backlight_brightness() -> Option<i64> {
    read_backlight_brightness_in(Path::new("/sys/class/backlight"))
}

/// 纯函数屏幕亮灭判别（严守 OLED AOD 边界）：
/// - `brightness <= 0`：100% 安全短路返回 `false`（0 fork）；
/// - `brightness > 0` 或无背光节点：仍通过 `prop_getter` 核验 `debug.tracing.screen_state`
///   （`"2"` -> `true`，`"1"|"3"|"4"|"5"|"6"` -> `false`，防止把 AOD Doze `3/4` 误判亮屏）；
/// - prop 缺失/未知时回退 `brightness.map_or(true, |b| b > 0)`。
pub fn classify_screen_on_with_backlight<F: FnOnce() -> Option<String>>(
    brightness: Option<i64>,
    prop_getter: F,
) -> bool {
    if let Some(b) = brightness {
        if b <= 0 {
            return false;
        }
    }
    if let Some(raw) = prop_getter() {
        match raw.trim() {
            "2" => return true,
            "1" | "3" | "4" | "5" | "6" => return false,
            _ => {}
        }
    }
    brightness.map_or(true, |b| b > 0)
}

/// 梦华独占：屏幕是否点亮（对齐 Shell `screen_is_on`，息屏背光 0 时零 fork 短路）。
pub fn screen_is_on(_env: &SysEnv) -> bool {
    classify_screen_on_with_backlight(read_backlight_brightness(), || {
        Command::new(find_cmd("getprop"))
            .arg("debug.tracing.screen_state")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    })
}

/// Control-plane votables cleared during routine releases (`PROTO_LOST`, `BUS_DROP`,
/// `PLC_BYPASS`, `DONE_FULL`, pre-start/pre-wait cleanup). Never touches `PROTO_DISABLE_NODES`.
pub const CONTROL_VOT_NODES: &[&str] = &[
    "UFCS_CURR",
    "PPS_CURR",
    "COOL_DOWN",
    "FV_MAX",
    "GAUGE_UPDATE",
    "CHG_DISABLE",
];

/// Protocol-disable votables: only cleared on high-temp handover, `stop_and_clear`,
/// `clear_forces`, `post-fs-data`, and `uninstall`; routine releases use idempotent sync
/// to eliminate `1 -> 0 -> 1` callback glitches.
pub const PROTO_DISABLE_NODES: &[&str] = &["UFCS_DISABLE", "VOOC_DISABLE", "PPS_DISABLE"];

/// Core module votable list (9 nodes partitioned into `CONTROL_VOT_NODES` + `PROTO_DISABLE_NODES`;
/// `VOOC_CURR` is additionally probed in `webui nodes` and `recon` without altering release cleanup).
pub const VOT_NODES: &[&str] = &[
    "UFCS_CURR",
    "PPS_CURR",
    "COOL_DOWN",
    "FV_MAX",
    "GAUGE_UPDATE",
    "UFCS_DISABLE",
    "VOOC_DISABLE",
    "PPS_DISABLE",
    "CHG_DISABLE",
];

/// Legacy/stock SVOOC & wired votables: cleared defensively only on release/handover.
pub const STOCK_HANDOVER_NODES: &[&str] = &["VOOC_CURR", "WIRED_FCC", "WIRED_ICL"];

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);
const TZ_UNSET: i64 = i64::MIN;
const TZ_REPROBE_INTERVAL_MS: u64 = 600_000;
static LOCAL_TZ_OFFSET: AtomicI64 = AtomicI64::new(TZ_UNSET);
static LOCAL_TZ_LOCKED: AtomicBool = AtomicBool::new(false);
static LOCAL_TZ_LAST_PROBE_MS: AtomicU64 = AtomicU64::new(0);

const BATT_DIR_CANDIDATES: &[&str] = &[
    "/sys/devices/virtual/oplus_chg/battery",
    "/sys/class/oplus_chg/battery",
    "/sys/devices/platform/oplus_chg/battery",
];
const ADP_FILE_CANDIDATES: &[&str] = &[
    "/sys/devices/virtual/oplus_chg/common/adapter_power",
    "/sys/class/oplus_chg/common/adapter_power",
];
const CPA_FILE_CANDIDATES: &[&str] = &[
    "/sys/class/oplus_chg/common/cpa_power",
    "/sys/devices/virtual/oplus_chg/common/cpa_power",
];
const USB_ONLINE_CANDIDATES: &[&str] = &[
    "/sys/class/power_supply/usb/online",
    "/sys/class/oplus_chg/usb/online",
];
const PLC_FILE_CANDIDATES: &[&str] = &[
    "/sys/class/oplus_chg/common/plc",
    "/sys/devices/virtual/oplus_chg/common/plc",
];
const DT_ROOT_CANDIDATES: &[&str] = &["/sys/firmware/devicetree/base", "/proc/device-tree"];

/// Tracks which candidate-probed paths were explicitly overridden via environment variables,
/// so `SysEnv::reprobe_candidates()` only re-scans non-overridden fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SysEnvOverrides {
    pub batt_dir: bool,
    pub adp_file: bool,
    pub cpa_file: bool,
    pub mmi_file: bool,
    pub head_file: bool,
    pub content_file: bool,
    pub usb_online_file: bool,
    pub plc_file: bool,
    pub dt_root: bool,
    pub bcc_parms_file: bool,
}

impl SysEnvOverrides {
    #[cfg(test)]
    pub const fn all() -> Self {
        Self {
            batt_dir: true,
            adp_file: true,
            cpa_file: true,
            mmi_file: true,
            head_file: true,
            content_file: true,
            usb_online_file: true,
            plc_file: true,
            dt_root: true,
            bcc_parms_file: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SysEnv {
    pub mod_dir: PathBuf,
    pub conf_path: PathBuf,
    pub log_dir: PathBuf,
    pub vot_dir: PathBuf,
    pub batt_dir: PathBuf,
    pub adp_file: PathBuf,
    pub cpa_file: PathBuf,
    pub mmi_file: PathBuf,
    pub head_file: PathBuf,
    pub content_file: PathBuf,
    pub cvchg_param_dir: PathBuf,
    pub usb_online_file: PathBuf,
    pub plc_file: PathBuf,
    pub thermal_root: PathBuf,
    pub proc_modules: PathBuf,
    pub export_dir: PathBuf,
    pub ps_batt_dir: PathBuf,
    pub oplus_mms_gauge_dir: PathBuf,
    pub dt_root: PathBuf,
    /// 阶段 4A：`bcc_parms` 双电芯电压节点（默认 `<batt_dir>/bcc_parms`）。
    pub bcc_parms_file: PathBuf,
    /// 阶段 4A：`/proc/charger/dec_cv_cc` 循环老化浮充扣压（纯只读）。
    pub dec_cv_cc_file: PathBuf,
    /// 阶段 4A：`deep_spec,term_coeff` 直通路径（测试注入；None 走设备树探测）。
    pub dt_term_coeff_file: Option<PathBuf>,
    /// 阶段 4A：设备树缓存失效键（boot_id）。
    pub boot_id_file: PathBuf,
    pub osrelease_file: PathBuf,
    pub proc_version_file: PathBuf,
    pub dry_run: bool,
    pub env_overrides: SysEnvOverrides,
}

pub fn normalize_dir(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    let trimmed = s.trim_end_matches('/');
    if trimmed.is_empty() {
        if s.starts_with('/') {
            PathBuf::from("/")
        } else {
            p
        }
    } else if trimmed.len() != s.len() {
        PathBuf::from(trimmed)
    } else {
        p
    }
}

pub fn find_cmd(name: &str) -> PathBuf {
    if name.contains('/') {
        return PathBuf::from(name);
    }
    for dir in &[
        "/system/bin",
        "/vendor/bin",
        "/data/adb/ksu/bin",
        "/data/adb/magisk",
        "/sbin",
    ] {
        let cand = Path::new(dir).join(name);
        if cand.exists() {
            return cand;
        }
    }
    PathBuf::from(name)
}

impl SysEnv {
    pub fn from_env() -> Self {
        let mod_dir = normalize_dir(
            std::env::var("MODDIR")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .map(PathBuf::from)
                .or_else(Self::detect_mod_dir)
                .unwrap_or_else(Self::default_mod_dir),
        );

        let conf_path = std::env::var("CONF")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| mod_dir.join(CONF_FILE));

        let log_dir = std::env::var("LOG_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| mod_dir.join("logs"));

        let vot_dir = env_path("VOT", "/proc/oplus-votable");
        let (batt_dir, batt_dir_ov) = env_path_candidates_tracked("BATTDIR", BATT_DIR_CANDIDATES);
        let (adp_file, adp_file_ov) = env_path_candidates_tracked("ADP", ADP_FILE_CANDIDATES);
        let (cpa_file, cpa_file_ov) = env_path_candidates_tracked("CPA", CPA_FILE_CANDIDATES);
        let (mmi_file, mmi_file_ov) =
            env_path_or_default_tracked("MMI", || batt_dir.join("mmi_charging_enable"));
        let (head_file, head_file_ov) =
            env_path_or_default_tracked("HEADFILE", || batt_dir.join("battery_log_head"));
        let (content_file, content_file_ov) =
            env_path_or_default_tracked("CONTENTFILE", || batt_dir.join("battery_log_content"));
        let cvchg_param_dir = env_path("CVCHG_PARAM_DIR", "/sys/module/cvchg/parameters");
        let (usb_online_file, usb_online_ov) =
            env_path_candidates_tracked("USB_ONLINE_FILE", USB_ONLINE_CANDIDATES);
        let (plc_file, plc_file_ov) = env_path_candidates_tracked("PLC_FILE", PLC_FILE_CANDIDATES);
        let thermal_root = env_path("THERMAL_ROOT", "/sys/class/thermal");
        let proc_modules = env_path("PROC_MODULES", "/proc/modules");
        let export_dir = env_path("EXPORT_DIR", "/sdcard/Download/cvchg");
        let ps_batt_dir = env_path("PS_BATT_DIR", "/sys/class/power_supply/battery");
        let oplus_mms_gauge_dir = env_path(
            "OPLUS_MMS_GAUGE_DIR",
            "/sys/devices/virtual/oplus_mms/gauge",
        );
        let (dt_root, dt_root_ov) = env_path_candidates_tracked("DT_ROOT", DT_ROOT_CANDIDATES);
        let (bcc_parms_file, bcc_parms_ov) =
            env_path_or_default_tracked("BCC_PARMS_FILE", || batt_dir.join("bcc_parms"));
        let dec_cv_cc_file = env_path("DEC_CV_CC_FILE", "/proc/charger/dec_cv_cc");
        let dt_term_coeff_file = std::env::var("DT_TERM_COEFF_FILE")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from);
        let boot_id_file = env_path("BOOT_ID_FILE", "/proc/sys/kernel/random/boot_id");
        let osrelease_file = env_path("OSRELEASE_FILE", "/proc/sys/kernel/osrelease");
        let proc_version_file = env_path("PROC_VERSION_FILE", "/proc/version");
        let dry_run = std::env::var("DRY_RUN").ok().as_deref() == Some("1");

        let env_overrides = SysEnvOverrides {
            batt_dir: batt_dir_ov,
            adp_file: adp_file_ov,
            cpa_file: cpa_file_ov,
            mmi_file: mmi_file_ov,
            head_file: head_file_ov,
            content_file: content_file_ov,
            usb_online_file: usb_online_ov,
            plc_file: plc_file_ov,
            dt_root: dt_root_ov,
            bcc_parms_file: bcc_parms_ov,
        };

        Self {
            mod_dir,
            conf_path,
            log_dir,
            vot_dir,
            batt_dir,
            adp_file,
            cpa_file,
            mmi_file,
            head_file,
            content_file,
            cvchg_param_dir,
            usb_online_file,
            plc_file,
            thermal_root,
            proc_modules,
            export_dir,
            ps_batt_dir,
            oplus_mms_gauge_dir,
            dt_root,
            bcc_parms_file,
            dec_cv_cc_file,
            dt_term_coeff_file,
            boot_id_file,
            osrelease_file,
            proc_version_file,
            dry_run,
            env_overrides,
        }
    }

    /// Re-scan candidate sysfs/devicetree paths for fields that were NOT explicitly overridden
    /// via environment variables. Prevents early-boot startup from permanently locking onto
    /// `candidates[0]` before kernel drivers finish creating alternate sysfs paths.
    pub fn reprobe_candidates(&mut self) {
        self.reprobe_candidates_from(
            BATT_DIR_CANDIDATES,
            ADP_FILE_CANDIDATES,
            CPA_FILE_CANDIDATES,
            USB_ONLINE_CANDIDATES,
            PLC_FILE_CANDIDATES,
            DT_ROOT_CANDIDATES,
        );
    }

    pub fn reprobe_candidates_from<P: AsRef<Path>>(
        &mut self,
        batt_cands: &[P],
        adp_cands: &[P],
        cpa_cands: &[P],
        usb_cands: &[P],
        plc_cands: &[P],
        dt_cands: &[P],
    ) {
        if !self.env_overrides.batt_dir {
            if let Some(p) = first_existing_candidate(batt_cands) {
                self.batt_dir = p;
            }
        }
        if !self.env_overrides.mmi_file {
            self.mmi_file = self.batt_dir.join("mmi_charging_enable");
        }
        if !self.env_overrides.head_file {
            self.head_file = self.batt_dir.join("battery_log_head");
        }
        if !self.env_overrides.content_file {
            self.content_file = self.batt_dir.join("battery_log_content");
        }
        if !self.env_overrides.bcc_parms_file {
            self.bcc_parms_file = self.batt_dir.join("bcc_parms");
        }
        if !self.env_overrides.adp_file {
            if let Some(p) = first_existing_candidate(adp_cands) {
                self.adp_file = p;
            }
        }
        if !self.env_overrides.cpa_file {
            if let Some(p) = first_existing_candidate(cpa_cands) {
                self.cpa_file = p;
            }
        }
        if !self.env_overrides.usb_online_file {
            if let Some(p) = first_existing_candidate(usb_cands) {
                self.usb_online_file = p;
            }
        }
        if !self.env_overrides.plc_file {
            if let Some(p) = first_existing_candidate(plc_cands) {
                self.plc_file = p;
            }
        }
        if !self.env_overrides.dt_root {
            if let Some(p) = first_existing_candidate(dt_cands) {
                self.dt_root = p;
            }
        }
    }

    fn detect_mod_dir() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?;
        let parent = exe.parent()?;
        if parent.file_name().and_then(|n| n.to_str()) == Some("bin") {
            let grand = parent.parent()?;
            if grand.join("module.prop").is_file()
                || grand.join(CONF_FILE).is_file()
                || grand.join(LEGACY_CONF_FILE).is_file()
                || grand.join("cvchg.conf").is_file()
            {
                return Some(grand.to_path_buf());
            }
        }
        if parent.join("module.prop").is_file() {
            return Some(parent.to_path_buf());
        }
        None
    }

    /// V3.4.0：默认模块目录。新目录优先；若新目录不存在而旧前身目录存在则兼容回退旧目录。
    fn default_mod_dir() -> PathBuf {
        let new_dir = PathBuf::from(DEFAULT_MODULE_DIR);
        if new_dir.is_dir() {
            return new_dir;
        }
        let old_dir = PathBuf::from(LEGACY_MODULE_DIR);
        if old_dir.is_dir() {
            return old_dir;
        }
        new_dir
    }

    /// V3.4.0：配置读取路径。`conf_path` 恒为新名（写盘统一落此）；仅当新名不存在且
    /// 同目录旧名 `menghua_ace5pro.conf` 存在时回退读旧名。
    pub fn conf_read_path(&self) -> PathBuf {
        if self.conf_path.is_file() {
            return self.conf_path.clone();
        }
        if let Some(dir) = self.conf_path.parent() {
            let legacy = dir.join(LEGACY_CONF_FILE);
            if legacy.is_file() {
                return legacy;
            }
        }
        self.conf_path.clone()
    }

    pub fn ht_hold_file(&self) -> PathBuf {
        std::env::var("HT_HOLD_FILE")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| self.mod_dir.join("logs/.ht_hold"))
    }

    pub fn shell_inject_file(&self) -> PathBuf {
        std::env::var("SHELL_INJECT_FILE")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| self.mod_dir.join("logs/.shell_inject"))
    }

    pub fn conf_lock_dir(&self) -> PathBuf {
        std::env::var("CONF_LOCK_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| self.mod_dir.join("logs/.conf.lock"))
    }

    pub fn state_file(&self) -> PathBuf {
        self.mod_dir.join("logs/.state")
    }

    /// 当前插线会话的握手/阻抗缓存（`logs/.session_adv`）。
    pub fn session_adv_file(&self) -> PathBuf {
        self.log_dir.join(".session_adv")
    }

    /// 运行态「本次临时充满 100%」标记（`logs/.temp_full_once`）。
    pub fn temp_full_file(&self) -> PathBuf {
        self.log_dir.join(".temp_full_once")
    }

    /// 运行态协议互斥单选预设（`logs/.proto_preset_once`）。
    pub fn proto_preset_file(&self) -> PathBuf {
        self.log_dir.join(".proto_preset_once")
    }

    /// V3.6.0 F02：功率因果跳变时间线（`logs/.reason_timeline`）。
    pub fn reason_timeline_file(&self) -> PathBuf {
        self.log_dir.join(".reason_timeline")
    }

    /// V3.6.0 F02：时间线系统重启断点记录（`logs/.timeline_boot_id`）。
    pub fn timeline_boot_id_file(&self) -> PathBuf {
        self.log_dir.join(".timeline_boot_id")
    }

    /// V3.6.0 F05：充电会话用户备注文件（`logs/session_notes.conf`）。
    pub fn session_notes_file(&self) -> PathBuf {
        self.log_dir.join("session_notes.conf")
    }

    /// V3.6.0 F01：单步配置修改事务记录（`logs/.last_conf_txn`）。
    pub fn last_conf_txn_file(&self) -> PathBuf {
        self.log_dir.join(".last_conf_txn")
    }

    pub fn thermal_file(&self) -> PathBuf {
        self.mod_dir.join("logs/.thermal")
    }

    pub fn log_file(&self) -> PathBuf {
        let new_log = self.log_dir.join(LOG_FILE);
        if new_log.is_file() {
            return new_log;
        }
        let old_log = self.log_dir.join(LEGACY_LOG_FILE);
        if old_log.is_file() {
            old_log
        } else {
            new_log
        }
    }

    pub fn kmi_gate_file(&self) -> PathBuf {
        self.log_dir.join(".kmi_gate")
    }

    /// 落盘 IDEA-05 门禁状态（`KMI_STATUS` / `HOOK_FAIL_REASON`），供 C2 `status` 读取。
    pub fn write_kmi_gate(&self, kmi_status: &str, hook_fail_reason: &str) {
        let body = format!(
            "KMI_STATUS={}\nHOOK_FAIL_REASON={}\n",
            kmi_status, hook_fail_reason
        );
        let _ = write_atomic(&self.kmi_gate_file(), &body, 0o644, false);
    }

    pub fn csv_cache_file(&self) -> PathBuf {
        self.log_dir.join(".csv_rows.cache")
    }

    /// V3.5.3 W4 F05+：历史充电会话轻量元数据缓存（`#m1`，与 `#v3` `.csv_rows.cache` 物理隔离）。
    pub fn csv_meta_cache_file(&self) -> PathBuf {
        self.log_dir.join(".csv_meta.cache")
    }

    /// V3.5.3 W4 F07：主守护进程 `service` 运行期事件计数器（带 `boot_id`）。
    pub fn svc_stats_file(&self) -> PathBuf {
        self.log_dir.join(".svc_stats")
    }

    /// V3.5.3 W4 F07：充电控制器上次会话终值快照（拔线 `cleanup` 顺路落盘，带 `boot_id`）。
    pub fn ctl_last_stats_file(&self) -> PathBuf {
        self.log_dir.join(".ctl_last_stats")
    }

    /// V3.5.3 W4 F07：高刷恢复守护运行期计数器（亮屏惰性/切频顺路落盘，带 `boot_id`）。
    pub fn display_oc_stats_file(&self) -> PathBuf {
        self.log_dir.join(".display_oc_stats")
    }

    /// V3.5.3 W4 F07：防超级省电守护运行期计数器（跳变/120s 变化落盘，带 `boot_id`）。
    pub fn low_batt_stats_file(&self) -> PathBuf {
        self.log_dir.join(".low_batt_stats")
    }

    /// V3.5.3 W4 F10：最近一次已确认健康兼容基线（12 维）。
    pub fn last_good_compat_file(&self) -> PathBuf {
        self.log_dir.join(".last_good_compat")
    }

    /// V3.5.3 W4 F10：跨版本 OTA 前的旧基线归档（12 维）。
    pub fn prev_good_compat_file(&self) -> PathBuf {
        self.log_dir.join(".prev_good_compat")
    }

    pub fn prop_file(&self) -> PathBuf {
        self.mod_dir.join("module.prop")
    }

    pub fn cvchg_lock_dir(&self) -> PathBuf {
        self.mod_dir.join("logs/.cvchg.lock")
    }

    pub fn service_lock_dir(&self) -> PathBuf {
        self.mod_dir.join("logs/.service.lock")
    }

    pub fn wait_pid_file(&self) -> PathBuf {
        self.mod_dir.join("logs/.wait.pid")
    }

    pub fn touch_loop_pid_file(&self) -> PathBuf {
        self.log_dir.join(".touch_loop.pid")
    }

    pub fn shell_back_cache_file(&self) -> PathBuf {
        self.mod_dir.join("logs/.shell_back_tz")
    }

    pub fn device_model_cache_file(&self) -> PathBuf {
        self.mod_dir.join("logs/.device_model")
    }

    pub fn soc_vendor_cache_file(&self) -> PathBuf {
        self.mod_dir.join("logs/.soc_vendor")
    }

    pub fn batt_num_cache_file(&self) -> PathBuf {
        self.mod_dir.join("logs/.batt_num")
    }

    pub fn voocphy_support_cache_file(&self) -> PathBuf {
        self.mod_dir.join("logs/.voocphy_support")
    }

    pub fn ko_guard_file(&self) -> PathBuf {
        self.log_dir.join(".ko_insmod_pending")
    }

    pub fn ko_last_err_file(&self) -> PathBuf {
        self.log_dir.join(".ko_last_err")
    }

    pub fn fcc_cache_file(&self) -> PathBuf {
        self.log_dir.join(".fcc_cache")
    }

    pub fn common_dir(&self) -> PathBuf {
        self.adp_file
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("/sys/devices/virtual/oplus_chg/common"))
    }
}

fn first_existing_candidate<P: AsRef<Path>>(candidates: &[P]) -> Option<PathBuf> {
    for cand in candidates {
        let p = cand.as_ref();
        if p.exists() {
            return Some(p.to_path_buf());
        }
    }
    None
}

fn env_path_candidates_tracked(key: &str, candidates: &[&str]) -> (PathBuf, bool) {
    if let Ok(v) = std::env::var(key) {
        let t = v.trim();
        if !t.is_empty() {
            return (PathBuf::from(t), true);
        }
    }
    if let Some(p) = first_existing_candidate(candidates) {
        return (p, false);
    }
    (
        PathBuf::from(candidates.first().copied().unwrap_or("")),
        false,
    )
}

fn env_path_or_default_tracked<F: FnOnce() -> PathBuf>(key: &str, default_fn: F) -> (PathBuf, bool) {
    if let Ok(v) = std::env::var(key) {
        let t = v.trim();
        if !t.is_empty() {
            return (PathBuf::from(t), true);
        }
    }
    (default_fn(), false)
}

fn env_path(key: &str, default: &str) -> PathBuf {
    std::env::var(key)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(default))
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BatteryLog {
    pub vbat_mv: i64,
    pub ibat_raw: i64,
    pub ibat_ma: i64,
    pub discharging: bool,
    pub ui_soc: i64,
    pub batt_soc: i64,
    pub batt_temp: i64,
    pub shell_temp: i64,
    pub wired_online: i64,
    pub charge_type: i64,
    pub wired_vbus_mv: i64,
    pub led_on: bool,
    pub fv_mv: i64,
    pub batt_rm: i64,
    pub batt_fcc: i64,
    pub batt_soh: i64,
    pub chg_cycle: Option<i64>,
    /// VOOC 专属列：切换 PPS/UFCS/PD 或拔线后可能保留陈旧值，仅 live VOOC/SVOOC 才可展示。
    pub vooc_sid: Option<u64>,
    pub adapter_id: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct ModulePids {
    pub svc_pid: u32,
    pub ctl_pid: u32,
    pub wait_pid: u32,
    /// `menghua_core touch --loop` 进程（V3.0 触控守护），由 `/proc` 扫描得到。
    pub touch_pid: u32,
}

pub fn read_trimmed(path: &Path) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let mut buf = String::new();
    f.read_to_string(&mut buf).ok()?;
    let line = buf.lines().next().unwrap_or("");
    Some(line.trim().to_string())
}

pub fn read_full(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}

/// V3.3.0 4G（N31）：读取 KV 规则文件；仅 `NotFound` 视为合法空列表，
/// 其余任何 I/O 错误（权限拒绝、目录顶替、读错误）一律返回 `Err`，调用方必须中止写入。
pub fn try_read_kv_file(path: &Path) -> std::io::Result<Vec<(String, String)>> {
    let txt = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let mut out = Vec::new();
    for raw in txt.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            let v = v.trim();
            if !k.is_empty() {
                out.push((k.to_string(), v.to_string()));
            }
        }
    }
    Ok(out)
}

/// V3.6.0 MHT-P1-15：原样读取 KV 映射文件（专供 `app_names.conf` 等值中可能包含 `#` 的文件）。
/// 仅 `NotFound` 返回 `Ok(vec![])`，其余任何 I/O 异常返回 `Err`；仅忽略以 `#` 开头的整行注释，绝不截断值内 `#`。
pub fn try_read_kv_literal_file(path: &Path) -> std::io::Result<Vec<(String, String)>> {
    let txt = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let mut out = Vec::new();
    for raw in txt.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let k = k.trim();
            let v = v.trim();
            if !k.is_empty() {
                out.push((k.to_string(), v.to_string()));
            }
        }
    }
    Ok(out)
}

/// V3.3.0 4G（A05/M04）：轻量模块日志追加（供 webui 等非守护路径记录明确错误）。
pub fn append_module_log(env: &SysEnv, tag: &str, msg: &str) {
    let _ = fs::create_dir_all(&env.log_dir);
    let path = env.log_dir.join(format!("{}.log", tag));
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{}] {}", format_ymd_hms(), msg);
    }
}

pub fn read_num_val(path: &Path) -> i64 {
    read_trimmed(path)
        .and_then(|s| parse_u64_strict(&s))
        .map(|v| v as i64)
        .unwrap_or(0)
}

pub fn parse_u64_strict(s: &str) -> Option<u64> {
    let t = s.trim();
    if t.is_empty() || t.len() > 15 || !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    t.parse::<u64>().ok()
}

pub fn parse_i64_strict(s: &str) -> Option<i64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let digits = t.strip_prefix('-').unwrap_or(t);
    if digits.is_empty() || digits.len() > 15 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    t.parse::<i64>().ok()
}

/// Monotonic milliseconds since boot (reads `/proc/uptime`, falls back to system time).
/// Never returns 0 (0 is reserved as unset sentinel).
pub fn now_ms() -> u64 {
    if let Some(s) = read_trimmed(Path::new("/proc/uptime")) {
        if let Some(tok) = s.split_whitespace().next() {
            let mut parts = tok.split('.');
            let secs = parts.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
            let frac_raw = parts.next().unwrap_or("0");
            let frac_digits: String = frac_raw
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            let ms_part = match frac_digits.len() {
                0 => 0,
                1 => frac_digits.parse::<u64>().unwrap_or(0) * 100,
                2 => frac_digits.parse::<u64>().unwrap_or(0) * 10,
                _ => frac_digits[..3].parse::<u64>().unwrap_or(0),
            };
            let v = secs.saturating_mul(1000).saturating_add(ms_part);
            return if v == 0 { 1 } else { v };
        }
    }
    let v = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(1);
    if v == 0 {
        1
    } else {
        v
    }
}

/// 单调时钟整数秒（`/proc/uptime`），供看门狗/低电驻留/触控缓存使用。
pub fn mono_secs() -> i64 {
    (now_ms() / 1000) as i64
}

/// V3.4.0：Unix 纪元毫秒（墙钟）。失败回退单调时钟，保证 > 0。
pub fn unix_epoch_ms() -> u64 {
    let v = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    if v == 0 {
        now_ms()
    } else {
        v
    }
}

/// `CLOCK_MONOTONIC` 秒（与 dmesg 打印时间戳同源），供握手采集锚点使用。
#[cfg(target_os = "linux")]
pub fn uptime_secs() -> Option<f64> {
    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }
    extern "C" {
        fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    }
    const CLOCK_MONOTONIC: i32 = 1;
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: 传入的 Timespec 为本函数栈上有效内存，clock_gettime 仅写入该结构。
    let rc = unsafe { clock_gettime(CLOCK_MONOTONIC, &mut ts) };
    if rc != 0 {
        return None;
    }
    let secs = ts.tv_sec as f64 + ts.tv_nsec as f64 / 1_000_000_000.0;
    (secs.is_finite() && secs >= 0.0).then_some(secs)
}

#[cfg(not(target_os = "linux"))]
pub fn uptime_secs() -> Option<f64> {
    None
}

pub fn epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn epoch_secs_f64() -> String {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => format!("{}.{:09}", d.as_secs(), d.subsec_nanos()),
        Err(_) => "0.000000000".to_string(),
    }
}

/// Parse `date +%z` format (e.g. "+0800", "-0530", "+0000") into seconds east of UTC.
pub fn parse_tz_offset_hhmm(raw: &str) -> Option<i64> {
    let s = raw.trim();
    let bytes = s.as_bytes();
    if bytes.len() != 5 {
        return None;
    }
    let sign = match bytes[0] {
        b'+' => 1i64,
        b'-' => -1i64,
        _ => return None,
    };
    if !bytes[1..].iter().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let hh = s[1..3].parse::<i64>().ok()?;
    let mm = s[3..5].parse::<i64>().ok()?;
    if hh > 14 || mm >= 60 {
        return None;
    }
    Some(sign * (hh * 3600 + mm * 60))
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct LibcTm {
    tm_sec: i32,
    tm_min: i32,
    tm_hour: i32,
    tm_mday: i32,
    tm_mon: i32,
    tm_year: i32,
    tm_wday: i32,
    tm_yday: i32,
    tm_isdst: i32,
    tm_gmtoff: isize,
    tm_zone: *const core::ffi::c_char,
}

#[cfg(target_os = "linux")]
extern "C" {
    fn localtime_r(timep: *const i64, result: *mut LibcTm) -> *mut LibcTm;
}

#[cfg(target_os = "linux")]
fn probe_libc_gmtoff(now_secs: i64) -> Option<i64> {
    let mut tm = LibcTm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 0,
        tm_mon: 0,
        tm_year: 0,
        tm_wday: 0,
        tm_yday: 0,
        tm_isdst: 0,
        tm_gmtoff: 0,
        tm_zone: core::ptr::null(),
    };
    let ptr = unsafe { localtime_r(&now_secs, &mut tm) };
    if ptr.is_null() {
        None
    } else {
        Some(tm.tm_gmtoff as i64)
    }
}

#[cfg(not(target_os = "linux"))]
fn probe_libc_gmtoff(_now_secs: i64) -> Option<i64> {
    None
}

/// 纯函数：判断 0 偏移（UTC+0）是否已被系统时区配置确认（避免英国冬令时/UTC 设备夜间慢充永久失效，
/// 同时防止 Android 早启 `persist.sys.timezone` 尚未就绪前过早锁死假 UTC）。
pub(crate) fn tz_zero_offset_confirmed(
    has_tz_env: bool,
    has_etc_localtime: bool,
    persist_tz_prop: &str,
) -> bool {
    has_tz_env || has_etc_localtime || !persist_tz_prop.trim().is_empty()
}

fn read_persist_sys_timezone() -> String {
    Command::new(find_cmd("getprop"))
        .arg("persist.sys.timezone")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Probe local timezone offset once. Returns `(offset_secs, confirmed_ready)`.
/// Does NOT mark ready when returning `0` without `TZ`, `/etc/localtime`, or a non-empty
/// `persist.sys.timezone` so early-boot services can refresh once Android timezone is initialized,
/// while genuine `UTC+0` / `Europe/London` devices with `persist.sys.timezone` set lock properly.
fn probe_local_tz_offset(now: i64) -> (i64, bool) {
    let has_tz_env = std::env::var("TZ")
        .ok()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let has_etc_localtime = Path::new("/etc/localtime").exists();
    if let Some(off) = probe_libc_gmtoff(now) {
        if off != 0 || has_tz_env || has_etc_localtime {
            return (off, true);
        }
    }
    let persist_tz = if !has_tz_env && !has_etc_localtime {
        read_persist_sys_timezone()
    } else {
        String::new()
    };
    let zero_ok = tz_zero_offset_confirmed(has_tz_env, has_etc_localtime, &persist_tz);
    // Android static musl fallback: query system `date +%z`
    if let Ok(out) = Command::new(find_cmd("date")).arg("+%z").output() {
        if out.status.success() {
            if let Some(off) = parse_tz_offset_hhmm(&String::from_utf8_lossy(&out.stdout)) {
                return (off, off != 0 || zero_ok);
            }
        }
    }
    if probe_libc_gmtoff(now) == Some(0) && zero_ok {
        return (0, true);
    }
    (0, false)
}

/// Force an immediate timezone re-probe (both after boot completion and on manual timezone refresh).
pub fn refresh_local_tz_offset() -> i64 {
    LOCAL_TZ_LAST_PROBE_MS.store(0, Ordering::Release);
    local_tz_offset_secs()
}

/// Detect local timezone offset in seconds east of UTC (low-frequency cached per process).
/// Re-probes at most once every `TZ_REPROBE_INTERVAL_MS` (10 min, monotonic `now_ms()`) even after
/// initial lock so DST transitions and user timezone changes take effect automatically without
/// breaking genuine `UTC+0` locales or losing a previously confirmed offset on transient probe error.
pub fn local_tz_offset_secs() -> i64 {
    if let Ok(v) = std::env::var("CVCHG_TZ_OFFSET_SECS") {
        if let Some(n) = parse_i64_strict(&v) {
            if (-50400..=50400).contains(&n) {
                return n;
            }
        }
    }
    let mono_ms = now_ms();
    let cached = LOCAL_TZ_OFFSET.load(Ordering::Relaxed);
    let last_probe = LOCAL_TZ_LAST_PROBE_MS.load(Ordering::Acquire);
    if cached != TZ_UNSET
        && last_probe != 0
        && mono_ms.saturating_sub(last_probe) < TZ_REPROBE_INTERVAL_MS
    {
        return cached;
    }
    let (off, ready) = probe_local_tz_offset(epoch_secs() as i64);
    LOCAL_TZ_LAST_PROBE_MS.store(mono_ms, Ordering::Release);
    if ready {
        LOCAL_TZ_OFFSET.store(off, Ordering::Relaxed);
        LOCAL_TZ_LOCKED.store(true, Ordering::Release);
        off
    } else if LOCAL_TZ_LOCKED.load(Ordering::Acquire) && cached != TZ_UNSET {
        // 已确认过时区但本次低频复探瞬时失败：保留上次有效偏移与锁定状态。
        cached
    } else {
        LOCAL_TZ_OFFSET.store(off, Ordering::Relaxed);
        off
    }
}

pub fn unix_to_civil_with_offset(secs: u64, offset_secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    let shifted = (secs as i64).saturating_add(offset_secs);
    let days = shifted.div_euclid(86400);
    let rem = shifted.rem_euclid(86400) as u32;
    let h = rem / 3600;
    let mi = (rem % 3600) / 60;
    let s = rem % 60;

    // Howard Hinnant civil-from-days algorithm
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let mo = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y_adj = if mo <= 2 { y + 1 } else { y };
    (y_adj, mo, d, h, mi, s)
}

pub fn format_hms() -> String {
    let (_, _, _, h, m, s) = unix_to_civil_with_offset(epoch_secs(), local_tz_offset_secs());
    format!("{:02}:{:02}:{:02}", h, m, s)
}

pub fn format_ymd_hms() -> String {
    let (y, mo, d, h, mi, s) = unix_to_civil_with_offset(epoch_secs(), local_tz_offset_secs());
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", y, mo, d, h, mi, s)
}

pub fn format_compact_ts() -> String {
    let (y, mo, d, h, mi, s) = unix_to_civil_with_offset(epoch_secs(), local_tz_offset_secs());
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", y, mo, d, h, mi, s)
}

/// 纯函数：时区锁定/覆盖判定 + 本地 `HH:MM` 换算（供单测无竞态验证）。
pub(crate) fn resolve_local_hhmm_if_locked(
    epoch: u64,
    tz_offset_secs: i64,
    tz_locked: bool,
    override_raw: Option<&str>,
) -> Option<u16> {
    let override_ok = override_raw
        .and_then(parse_i64_strict)
        .is_some_and(|n| (-50400..=50400).contains(&n));
    if !override_ok && !tz_locked {
        return None;
    }
    let (_, _, _, h, mi, _) = unix_to_civil_with_offset(epoch, tz_offset_secs);
    Some((h * 100 + mi) as u16)
}

/// 仅当系统时区已锁定或 `CVCHG_TZ_OFFSET_SECS` 合法覆盖时返回本地 `hh*100+mm`；
/// 否则返回 `None`（Fail-Safe：绝不按 UTC 0 偏移误判夜间时段）。
pub fn local_hhmm_if_locked() -> Option<u16> {
    let override_raw = std::env::var("CVCHG_TZ_OFFSET_SECS").ok();
    let off = local_tz_offset_secs();
    resolve_local_hhmm_if_locked(
        epoch_secs(),
        off,
        LOCAL_TZ_LOCKED.load(Ordering::Acquire),
        override_raw.as_deref(),
    )
}

pub fn chmod_mode(path: &Path, mode: u32) {
    if let Ok(meta) = fs::metadata(path) {
        let mut perm = meta.permissions();
        perm.set_mode(mode);
        let _ = fs::set_permissions(path, perm);
    }
}

pub fn write_atomic(dst: &Path, content: &str, mode: u32, sync: bool) -> std::io::Result<()> {
    if let Some(parent) = dst.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let pid = std::process::id();
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = PathBuf::from(format!("{}.tmp.{}.{}", dst.display(), pid, seq));
    {
        let mut f = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&tmp)?;
        f.write_all(content.as_bytes())?;
        let _ = f.flush();
        if sync {
            let _ = f.sync_all();
        }
    }
    chmod_mode(&tmp, mode);
    if let Err(e) = fs::rename(&tmp, dst) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

pub fn write_raw_line(path: &Path, val: &str) -> std::io::Result<()> {
    let mut f = OpenOptions::new().write(true).open(path)?;
    f.write_all(format!("{}\n", val).as_bytes())?;
    let _ = f.flush();
    Ok(())
}

pub fn read_proc_state_and_ppid(pid: u32) -> Option<(char, u32)> {
    let stat = read_trimmed(&Path::new("/proc").join(pid.to_string()).join("stat"))?;
    let rp = stat.rfind(')')?;
    let after = &stat[rp + 1..];
    let mut parts = after.split_whitespace();
    let st = parts.next()?.chars().next()?;
    let ppid = parts.next().and_then(|s| s.parse::<u32>().ok())?;
    Some((st, ppid))
}

pub fn pid_alive(pid: u32) -> bool {
    if pid <= 1 {
        return false;
    }
    if !Path::new(&format!("/proc/{}", pid)).exists() {
        return false;
    }
    match read_proc_state_and_ppid(pid) {
        Some((st, _)) => st != 'Z' && st != 'X',
        None => false,
    }
}

pub fn read_proc_argv(pid: u32) -> Option<Vec<String>> {
    let bytes = fs::read(format!("/proc/{}/cmdline", pid)).ok()?;
    let argv: Vec<String> = bytes
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).into_owned())
        .collect();
    if argv.is_empty() {
        None
    } else {
        Some(argv)
    }
}

pub fn classify_module_argv(mod_dir: &str, argv: &[String]) -> Option<&'static str> {
    if argv.is_empty() {
        return None;
    }
    let md = mod_dir.trim_end_matches('/');
    // V3.0 主控二进制：`$MODDIR/bin/menghua_core <subcommand>`。
    // 上游/旧版二进制名 `cvchg` 继续兼容（见下方 `bin_exact`）。
    let core_exact = if md.is_empty() {
        "/bin/menghua_core".to_string()
    } else {
        format!("{}/bin/menghua_core", md)
    };
    let arg0 = argv[0].trim();
    if arg0 == core_exact || arg0.ends_with("/bin/menghua_core") {
        return match argv.get(1).map(|s| s.trim()) {
            Some("service") => Some("service"),
            Some("run") => Some("run"),
            Some("wait") => Some("wait"),
            Some("touch") => Some("touch"),
            Some("low-batt") => Some("low-batt"),
            Some("display-oc") => Some("display-oc"),
            _ => None,
        };
    }
    let bin_exact = if md.is_empty() {
        "/bin/cvchg".to_string()
    } else {
        format!("{}/bin/cvchg", md)
    };
    if arg0 == bin_exact || arg0.ends_with("/cvchg/bin/cvchg") {
        return match argv.get(1).map(|s| s.trim()) {
            Some("service") => Some("service"),
            Some("run") => Some("run"),
            Some("wait") => Some("wait"),
            _ => None,
        };
    }

    // Legacy / wrapper script fallback (skip `sh -c ...` command-string probes).
    if argv.get(1).map(|s| s.trim()) == Some("-c") {
        return None;
    }
    let svc_exact = if md.is_empty() {
        "/service.sh".to_string()
    } else {
        format!("{}/service.sh", md)
    };
    let legacy_ctl = if md.is_empty() {
        "/bin/cvchg.sh".to_string()
    } else {
        format!("{}/bin/cvchg.sh", md)
    };
    let legacy_cw = if md.is_empty() {
        "/bin/charger_wait".to_string()
    } else {
        format!("{}/bin/charger_wait", md)
    };

    if arg0 == legacy_cw || arg0 == "charger_wait" || arg0.ends_with("/cvchg/bin/charger_wait") {
        return Some("wait");
    }
    for a in argv {
        let s = a.trim();
        if s == svc_exact || s.ends_with("/cvchg/service.sh") {
            return Some("service");
        }
        if s == legacy_ctl || s.ends_with("/cvchg/bin/cvchg.sh") {
            return Some("run");
        }
        if s == legacy_cw || s.ends_with("/cvchg/bin/charger_wait") {
            return Some("wait");
        }
    }
    None
}

pub fn is_valid_cell_vbat_mv(vbat_mv: i64) -> bool {
    (2500..=5200).contains(&vbat_mv)
}

#[cfg(target_os = "linux")]
extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

#[cfg(target_os = "linux")]
pub fn send_signal(pid: u32, sig: i32) -> bool {
    if pid <= 1 || pid > i32::MAX as u32 {
        return false;
    }
    unsafe { kill(pid as i32, sig) == 0 }
}

#[cfg(not(target_os = "linux"))]
pub fn send_signal(_pid: u32, _sig: i32) -> bool {
    false
}

/// V3.6.0 MHT-P1-13：纯函数判定 `DirLock` 记录的存活 PID `argv` 是否仍为本模块（或当前单测进程）持有。
/// 空 `cmdline`（内核线程复用）或无关系统守护复用该 PID 时返回 `false`，允许安全回收陈旧锁防死锁。
pub(crate) fn lock_holder_argv_is_ours(argv: Option<&[String]>, self_exe: Option<&str>) -> bool {
    let Some(args) = argv.filter(|a| !a.is_empty()) else {
        return false;
    };
    if let Some(exe) = self_exe.filter(|s| !s.is_empty()) {
        if args[0].trim() == exe {
            return true;
        }
    }
    args.iter().any(|a| {
        a.contains("menghua_core")
            || a.contains("/bin/cvchg")
            || a.ends_with("cvchg")
            || a.contains("menghua_tempo")
            || a.contains("menghua_ace5pro")
    })
}

/// Acquire a directory-based lock with stale-PID (including PID-reuse) reclaim and RAII Drop release.
pub struct DirLock {
    dir: PathBuf,
    pid: u32,
    acquired: bool,
}

impl DirLock {
    pub fn acquire(dir: PathBuf, max_tries: usize) -> Option<Self> {
        let my_pid = std::process::id();
        let self_exe = std::env::current_exe()
            .ok()
            .map(|p| p.to_string_lossy().into_owned());
        if let Some(parent) = dir.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let pid_file = dir.join("pid");
        for i in 0..max_tries {
            if fs::create_dir(&dir).is_ok() {
                let _ = fs::write(&pid_file, format!("{}\n", my_pid));
                return Some(Self {
                    dir,
                    pid: my_pid,
                    acquired: true,
                });
            }
            if i >= 3 {
                let lp = read_trimmed(&pid_file).unwrap_or_default();
                let stale = if !lp.is_empty() {
                    match lp.parse::<u32>() {
                        Ok(p) if p == my_pid => false,
                        Ok(p) if !pid_alive(p) => true,
                        Ok(p) => {
                            let argv = read_proc_argv(p);
                            !lock_holder_argv_is_ours(argv.as_deref(), self_exe.as_deref())
                        }
                        Err(_) => true,
                    }
                } else {
                    i >= 15
                };
                if stale {
                    let stale_dir = PathBuf::from(format!("{}.stale.{}", dir.display(), my_pid));
                    if fs::rename(&dir, &stale_dir).is_ok() {
                        let _ = fs::remove_dir_all(&stale_dir);
                        continue;
                    }
                }
            }
            thread::sleep(Duration::from_millis(100));
        }
        None
    }

    pub fn release(&mut self) {
        if !self.acquired {
            return;
        }
        self.acquired = false;
        let pid_file = self.dir.join("pid");
        if read_trimmed(&pid_file).as_deref() == Some(&self.pid.to_string()) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }
}

impl Drop for DirLock {
    fn drop(&mut self) {
        self.release();
    }
}

/// Normalize kernel bool sysfs readback ("Y"/"y"/"1" -> true, else false).
pub fn parse_kernel_bool(s: &str) -> bool {
    matches!(s.trim(), "Y" | "y" | "1")
}

/// Set a procfs/sysfs node by temporarily chmod 0644, writing, chmod 0444, verifying readback.
pub fn vset(env: &SysEnv, path: &Path, val: &str) -> bool {
    if env.dry_run {
        return true;
    }
    if !path.exists() {
        return false;
    }
    chmod_mode(path, 0o644);
    if write_raw_line(path, val).is_err() {
        chmod_mode(path, 0o444);
        return false;
    }
    chmod_mode(path, 0o444);
    read_trimmed(path).as_deref() == Some(val)
}

/// Idempotent disable/force_buck votable writer (caller MUST already hold conf_lock_dir).
/// Skips kernel write if current (force_active, force_val) already matches desired state
/// to prevent oplus votable callback storms (v1.24.5 fix).
pub fn set_disable_node_unlocked(env: &SysEnv, node: &str, val: u8) -> bool {
    if env.dry_run {
        return true;
    }
    let fa_path = env.vot_dir.join(node).join("force_active");
    let fv_path = env.vot_dir.join(node).join("force_val");
    if !fa_path.exists() || !fv_path.exists() {
        return false;
    }
    let expect_act = if val == 1 { "1" } else { "0" };
    let val_str = if val == 1 { "1" } else { "0" };

    let cur_act = read_trimmed(&fa_path).unwrap_or_default();
    let cur_val = read_trimmed(&fv_path).unwrap_or_default();
    if cur_act == expect_act && cur_val == val_str {
        return true;
    }
    chmod_mode(&fa_path, 0o644);
    chmod_mode(&fv_path, 0o644);
    if expect_act == "1" {
        if cur_act != "0" {
            let _ = write_raw_line(&fa_path, "0");
        }
        let _ = write_raw_line(&fv_path, val_str);
        let _ = write_raw_line(&fa_path, "1");
    } else {
        let _ = write_raw_line(&fa_path, "0");
        let _ = write_raw_line(&fv_path, val_str);
    }
    chmod_mode(&fa_path, 0o444);
    chmod_mode(&fv_path, 0o444);
    let ok_v = read_trimmed(&fv_path).as_deref() == Some(val_str);
    let ok_a = read_trimmed(&fa_path).as_deref() == Some(expect_act);
    ok_v && ok_a
}

pub fn set_disable_node(env: &SysEnv, node: &str, val: u8) -> bool {
    if env.dry_run {
        return true;
    }
    let _lock = match DirLock::acquire(env.conf_lock_dir(), 40) {
        Some(l) => l,
        None => return false,
    };
    set_disable_node_unlocked(env, node, val)
}

pub fn sync_plc_force_buck_unlocked(env: &SysEnv, enable: bool) -> bool {
    if env.dry_run {
        return true;
    }
    let fa = env.vot_dir.join("PLC_FORCE_BUCK/force_active");
    let fv = env.vot_dir.join("PLC_FORCE_BUCK/force_val");
    if !fa.exists() || !fv.exists() {
        return true;
    }
    set_disable_node_unlocked(env, "PLC_FORCE_BUCK", if enable { 1 } else { 0 })
}

pub fn sync_plc_force_buck(env: &SysEnv, enable: bool) -> bool {
    if env.dry_run {
        return true;
    }
    let _lock = match DirLock::acquire(env.conf_lock_dir(), 40) {
        Some(l) => l,
        None => return false,
    };
    sync_plc_force_buck_unlocked(env, enable)
}

pub fn plc_force_buck_active(env: &SysEnv) -> bool {
    let fa = env.vot_dir.join("PLC_FORCE_BUCK/force_active");
    let fv = env.vot_dir.join("PLC_FORCE_BUCK/force_val");
    read_trimmed(&fa).as_deref() == Some("1") && read_trimmed(&fv).as_deref() == Some("1")
}

/// 幂等写 `mmi_charging_enable`（`enable=false` → `0` 安全暂停充电；`true` → `1` 恢复）。
/// `dry_run` 直接返回 true；节点缺失返回 false（调用方 Fail-Safe 不强控）。
pub fn mmi_set_enable(env: &SysEnv, enable: bool) -> bool {
    if env.dry_run {
        return true;
    }
    if !env.mmi_file.exists() {
        return false;
    }
    let want = if enable { "1" } else { "0" };
    if read_trimmed(&env.mmi_file).as_deref() == Some(want) {
        chmod_mode(&env.mmi_file, 0o644);
        return true;
    }
    let ok = vset(env, &env.mmi_file, want);
    chmod_mode(&env.mmi_file, 0o644);
    ok
}

pub fn mmi_restore(env: &SysEnv) -> bool {
    mmi_set_enable(env, true)
}

fn clear_votable_nodes_unlocked(env: &SysEnv, nodes: &[&str], keep_chg_disable: bool) {
    for &v in nodes {
        if keep_chg_disable && v == "CHG_DISABLE" {
            continue;
        }
        let fa_path = env.vot_dir.join(v).join("force_active");
        let fv_path = env.vot_dir.join(v).join("force_val");
        if fa_path.exists() || fv_path.exists() {
            let cur_a = read_trimmed(&fa_path).unwrap_or_default();
            let cur_v = read_trimmed(&fv_path).unwrap_or_default();
            if cur_a == "0" && cur_v == "0" {
                continue;
            }
            chmod_mode(&fa_path, 0o644);
            chmod_mode(&fv_path, 0o644);
            if cur_a != "0" {
                let _ = write_raw_line(&fa_path, "0");
            }
            if cur_v != "0" {
                let _ = write_raw_line(&fv_path, "0");
            }
            chmod_mode(&fa_path, 0o444);
            chmod_mode(&fv_path, 0o444);
        }
    }
}

/// Clear only control-plane + stock handover votables while leaving `PROTO_DISABLE_NODES` intact.
/// Caller MUST already hold `conf_lock_dir`.
pub fn clear_control_forces_unlocked(env: &SysEnv, keep_chg_disable: bool) {
    if env.dry_run {
        return;
    }
    clear_votable_nodes_unlocked(env, CONTROL_VOT_NODES, keep_chg_disable);
    clear_votable_nodes_unlocked(env, STOCK_HANDOVER_NODES, keep_chg_disable);
    let _ = mmi_restore(env);
}

/// Clear only control-plane + stock handover votables while leaving `PROTO_DISABLE_NODES` intact.
/// Used for routine releases (`PROTO_LOST`, `BUS_DROP`, `PLC_BYPASS`, `DONE_FULL`, pre-start cleanup)
/// to eliminate `1 -> 0 -> 1` protocol-disable glitches.
pub fn clear_control_forces(env: &SysEnv, keep_chg_disable: bool) {
    if env.dry_run {
        return;
    }
    let _lock = DirLock::acquire(env.conf_lock_dir(), 40);
    clear_votable_nodes_unlocked(env, CONTROL_VOT_NODES, keep_chg_disable);
    clear_votable_nodes_unlocked(env, STOCK_HANDOVER_NODES, keep_chg_disable);
    drop(_lock);
    let _ = mmi_restore(env);
}

/// Full force release including `PROTO_DISABLE_NODES` (`UFCS_DISABLE`, `VOOC_DISABLE`, `PPS_DISABLE`).
/// Reserved for high-temp handover, `stop_and_clear`, `clear_forces`, `post-fs-data`, `uninstall`,
/// and abnormal exit / failsafe teardown.
/// Caller MUST already hold `conf_lock_dir` (V3.3.0 4F: avoids same-process `DirLock` re-entry).
pub fn clear_all_forces_unlocked(env: &SysEnv, keep_chg_disable: bool) {
    if env.dry_run {
        return;
    }
    clear_votable_nodes_unlocked(env, CONTROL_VOT_NODES, keep_chg_disable);
    clear_votable_nodes_unlocked(env, PROTO_DISABLE_NODES, keep_chg_disable);
    clear_votable_nodes_unlocked(env, STOCK_HANDOVER_NODES, keep_chg_disable);
    let _ = mmi_restore(env);
}

pub fn clear_all_forces(env: &SysEnv, keep_chg_disable: bool) {
    if env.dry_run {
        return;
    }
    let _lock = DirLock::acquire(env.conf_lock_dir(), 40);
    clear_all_forces_unlocked(env, keep_chg_disable);
    drop(_lock);
}

/// V3.3.0 4B：仅释放 `WIRED_ICL` / `WIRED_FCC`（固定档 PD 提速的两个投票节点）。
/// **调用方必须已持有 `conf_lock_dir`**（`cmd_set_conf` / `cmd_reset_conf` 在事务内调用），
/// 因此这里绝不再取锁，避免 `DirLock` 重入自死锁。
pub fn clear_wired_boost_forces_unlocked(env: &SysEnv) {
    if env.dry_run {
        return;
    }
    clear_votable_nodes_unlocked(env, &["WIRED_ICL", "WIRED_FCC"], false);
}

/// Idempotently sync `PROTO_DISABLE_NODES` (caller holds `conf_lock_dir`), respecting `PlatformCaps`:
/// missing `*_DISABLE` nodes (`ProtoDisableMode::StockOnlySkip`) are gracefully skipped without error.
pub fn sync_protocol_disables_with_caps_unlocked(
    env: &SysEnv,
    caps: &PlatformCaps,
    ufcs: u8,
    vooc: u8,
    pps: u8,
) -> bool {
    if env.dry_run {
        return true;
    }
    let mut ok = true;
    for &(node, en) in &[
        ("UFCS_DISABLE", ufcs),
        ("VOOC_DISABLE", vooc),
        ("PPS_DISABLE", pps),
    ] {
        if caps.disable_mode_for(node) == ProtoDisableMode::StockOnlySkip {
            continue;
        }
        let dis = if en == 0 { 1 } else { 0 };
        if !set_disable_node_unlocked(env, node, dis) {
            ok = false;
        }
    }
    ok
}

pub fn sync_protocol_disables_unlocked(env: &SysEnv, ufcs: u8, vooc: u8, pps: u8) -> bool {
    if env.dry_run {
        return true;
    }
    let caps = PlatformCaps::probe_votables(env);
    sync_protocol_disables_with_caps_unlocked(env, &caps, ufcs, vooc, pps)
}

pub fn sync_protocol_disables(env: &SysEnv, ufcs: u8, vooc: u8, pps: u8) -> bool {
    if env.dry_run {
        return true;
    }
    let _lock = match DirLock::acquire(env.conf_lock_dir(), 40) {
        Some(l) => l,
        None => return false,
    };
    sync_protocol_disables_unlocked(env, ufcs, vooc, pps)
}

pub fn cvchg_loaded(env: &SysEnv) -> bool {
    read_full(&env.proc_modules)
        .map(|s| s.lines().any(|l| l.starts_with("cvchg ")))
        .unwrap_or(false)
}

pub fn loaded_ko_abi(env: &SysEnv) -> Option<i64> {
    // V3.3.0 4G（B12）：文件为空、非数字或 <= 0 一律视为未知（绝不回退伪造 10）。
    read_trimmed(&env.cvchg_param_dir.join("ko_abi"))
        .and_then(|s| parse_i64_strict(&s))
        .filter(|&v| v > 0)
}

/// V3.3.0 4G（A05）：`/sys/module/cvchg/parameters/` 是否具备本模块专属参数特征。
/// 早期第三方同名模块没有 `ko_abi` + `pps_unlock_stat`/`svooc_canary`，绝不盲目 `rmmod`。
pub fn cvchg_module_owned(env: &SysEnv) -> bool {
    let p = &env.cvchg_param_dir;
    p.join("ko_abi").exists()
        && (p.join("pps_unlock_stat").exists() || p.join("svooc_canary").exists())
}

/// V3.3.0 4G（M04）：回读确认所有存在的受控 votable 节点均已释放（force_active == "0"）。
pub fn controlled_votables_released(env: &SysEnv) -> bool {
    for node in CONTROL_VOT_NODES
        .iter()
        .chain(STOCK_HANDOVER_NODES.iter())
        .chain(PROTO_DISABLE_NODES.iter())
    {
        let fa = env.vot_dir.join(node).join("force_active");
        if !fa.exists() {
            continue;
        }
        if read_trimmed(&fa).as_deref() != Some("0") {
            return false;
        }
    }
    true
}

pub fn cv_set(env: &SysEnv, param: &str, want: &str) -> bool {
    if env.dry_run {
        return true;
    }
    let p = env.cvchg_param_dir.join(param);
    if !p.exists() {
        return false;
    }
    if write_raw_line(&p, want).is_err() {
        return false;
    }
    if let Some(raw) = read_trimmed(&p) {
        let got = match raw.as_str() {
            "Y" | "y" => "1",
            "N" | "n" => "0",
            other => other,
        };
        return got == want;
    }
    true
}

pub fn clear_kernel_hooks_opts(env: &SysEnv, keep_svooc_init: bool) {
    if env.dry_run {
        return;
    }
    for param in &[
        "full_hook",
        "ladder_hook",
        "warm_hook",
        "pdo_hook",
        "svooc_ibus_ma",
        "svooc_init_cap_ma",
        "svooc_full_hook",
        "svooc_warm_hook",
        "pps_unlock_55w",
        "pps_ibat_target_ma",
    ] {
        if keep_svooc_init && *param == "svooc_init_cap_ma" {
            continue;
        }
        let p = env.cvchg_param_dir.join(param);
        if p.exists() {
            let _ = write_raw_line(&p, "0");
        }
    }
}

pub fn clear_kernel_hooks(env: &SysEnv) {
    clear_kernel_hooks_opts(env, false);
}

/// 三路壳温温区类型（优先级按数组顺序：`shell_back` 居首）。
pub const SHELL_TZ_TYPES: &[&str] = &["shell_back", "shell_front", "shell_frame"];

/// 三路壳温注入同步结果（支持外部低温自动让渡与高温差托底释放）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellInjectSync {
    Applied(usize),
    YieldedExternalLow,
    ReleasedEscort,
    Failed,
}

fn shell_tz_rank(tz_type: &str) -> Option<usize> {
    SHELL_TZ_TYPES.iter().position(|&t| t == tz_type)
}

fn write_tz_emul_temp(tz: &Path, val_s: &str) -> bool {
    let ok = write_raw_line(&tz.join("emul_temp"), val_s).is_ok();
    #[cfg(test)]
    if ok {
        let mirror = tz.join(".mock_emul_mirror");
        if mirror.is_file() {
            if val_s == "0" {
                if let Some(orig) = read_trimmed(&mirror) {
                    let _ = write_raw_line(&tz.join("temp"), &orig);
                }
            } else {
                let _ = write_raw_line(&tz.join("temp"), val_s);
            }
        }
    }
    ok
}

fn has_shell_inject_marker(env: &SysEnv) -> bool {
    env.shell_inject_file().is_file() || env.mod_dir.join("logs/.shell_inject").is_file()
}

/// 检查 `.shell_inject` 是否处于高温差外部低温托底（`escort`）态。
pub fn shell_temp_inject_is_escort(env: &SysEnv) -> bool {
    for p in [env.shell_inject_file(), env.mod_dir.join("logs/.shell_inject")] {
        if let Some(txt) = read_full(&p) {
            if txt.lines().any(|l| l.trim() == "escort") {
                return true;
            }
        }
    }
    false
}

/// 发现全部带 `emul_temp` 的三路壳温温区（`shell_back` / `shell_front` / `shell_frame`），
/// 优先将 `shell_back` 排在首位，并缓存多行路径至 `env.shell_back_cache_file()`。
pub fn find_shell_tzs(env: &SysEnv) -> Vec<PathBuf> {
    let cache = env.shell_back_cache_file();
    if let Some(raw) = read_full(&cache) {
        let mut cached_ranked: Vec<(usize, PathBuf)> = Vec::new();
        let mut all_valid = true;
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let p = PathBuf::from(trimmed);
            let rank = if p.starts_with(&env.thermal_root)
                && p.is_dir()
                && p.join("emul_temp").exists()
            {
                read_trimmed(&p.join("type")).and_then(|t| shell_tz_rank(&t))
            } else {
                None
            };
            if let Some(r) = rank {
                cached_ranked.push((r, p));
            } else {
                all_valid = false;
                break;
            }
        }
        if all_valid && !cached_ranked.is_empty() {
            cached_ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            cached_ranked.dedup_by(|a, b| a.1 == b.1);
            return cached_ranked.into_iter().map(|(_, p)| p).collect();
        }
    }

    let Ok(entries) = fs::read_dir(&env.thermal_root) else {
        return Vec::new();
    };
    let mut ranked: Vec<(usize, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.starts_with("thermal_zone") || !path.is_dir() {
            continue;
        }
        if !path.join("emul_temp").exists() {
            continue;
        }
        if let Some(r) = read_trimmed(&path.join("type")).and_then(|t| shell_tz_rank(&t)) {
            ranked.push((r, path));
        }
    }
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    ranked.dedup_by(|a, b| a.1 == b.1);
    let paths: Vec<PathBuf> = ranked.into_iter().map(|(_, p)| p).collect();
    if !paths.is_empty() {
        let body: String = paths
            .iter()
            .map(|p| format!("{}\n", p.display()))
            .collect();
        let _ = write_atomic(&cache, &body, 0o644, false);
    }
    paths
}

/// Find primary shell thermal zone (`shell_back` first) using cached path, preserving legacy signature.
pub fn find_shell_back_tz(env: &SysEnv) -> Option<PathBuf> {
    find_shell_tzs(env).into_iter().next()
}

/// 三路壳温智能同步（支持外部低温自动让渡与电芯 `>=43.5°C` 高温差托底/降温释放）。
pub fn shell_temp_inject_sync(env: &SysEnv, val01: i64, batt_temp01: i64) -> ShellInjectSync {
    if env.dry_run {
        return ShellInjectSync::Applied(1);
    }
    if !(350..=450).contains(&val01) {
        return ShellInjectSync::Failed;
    }
    let tzs = find_shell_tzs(env);
    if tzs.is_empty() {
        return ShellInjectSync::Failed;
    }

    let marker_exists = has_shell_inject_marker(env);
    let was_escort = marker_exists && shell_temp_inject_is_escort(env);
    if was_escort && batt_temp01 <= crate::control::SHELL_DELTA_RELEASE_BATT_01C {
        shell_temp_inject_clear(env);
        return ShellInjectSync::ReleasedEscort;
    }

    let mut escort = was_escort;
    if !marker_exists {
        let mut cur_temps: Vec<i64> = Vec::new();
        for tz in &tzs {
            if let Some(mc) = read_trimmed(&tz.join("temp")).and_then(|s| parse_i64_strict(&s)) {
                cur_temps.push(mc / 100);
            }
        }
        if !cur_temps.is_empty() {
            let min_cur = cur_temps.iter().copied().min().unwrap_or(0);
            let all_low = cur_temps.iter().all(|&t| t > 0 && t <= val01);
            if all_low
                && batt_temp01 < crate::control::SHELL_DELTA_GUARD_BATT_01C
                && batt_temp01.saturating_sub(min_cur) < crate::control::SHELL_MAX_SAFE_DELTA_01C
            {
                return ShellInjectSync::YieldedExternalLow;
            }
            if min_cur > 0 && min_cur <= val01 - 20 {
                escort = true;
            }
        }
    }

    let mc_s = (val01 * 100).to_string();
    let mut written = 0usize;
    for tz in &tzs {
        if write_tz_emul_temp(tz, &mc_s) {
            written += 1;
        }
    }
    if written == 0 || read_trimmed(&tzs[0].join("temp")).as_deref() != Some(mc_s.as_str()) {
        return ShellInjectSync::Failed;
    }
    let marker = env.shell_inject_file();
    if let Some(p) = marker.parent() {
        let _ = fs::create_dir_all(p);
    }
    let content = if escort {
        format!("{}\nescort\n", val01)
    } else {
        format!("{}\n", val01)
    };
    let _ = fs::write(&marker, content);
    ShellInjectSync::Applied(written)
}

#[allow(dead_code)]
pub fn shell_temp_inject_set(env: &SysEnv, val01: i64) -> Option<PathBuf> {
    if env.dry_run {
        return Some(PathBuf::from("dry_run"));
    }
    if !(350..=450).contains(&val01) {
        return None;
    }
    let tzs = find_shell_tzs(env);
    let primary = tzs.first()?.clone();
    let mc_s = (val01 * 100).to_string();
    let mut written = 0usize;
    for tz in &tzs {
        if write_tz_emul_temp(tz, &mc_s) {
            written += 1;
        }
    }
    if written == 0 || read_trimmed(&primary.join("temp")).as_deref() != Some(mc_s.as_str()) {
        return None;
    }
    let marker = env.shell_inject_file();
    if let Some(p) = marker.parent() {
        let _ = fs::create_dir_all(p);
    }
    let _ = fs::write(&marker, format!("{}\n", val01));
    Some(primary)
}

/// 严格归属守卫还原：仅当 `.shell_inject` 归属标记存在时才向全部壳温区写 `emul_temp=0` 并删标记；
/// 标记不存在时绝不盲写 `emul_temp=0`，避免破坏外部壳温伪造工具。
pub fn shell_temp_inject_clear(env: &SysEnv) {
    if env.dry_run || !has_shell_inject_marker(env) {
        return;
    }
    for tz in find_shell_tzs(env) {
        let _ = write_tz_emul_temp(&tz, "0");
    }
    let _ = fs::remove_file(env.shell_inject_file());
    let _ = fs::remove_file(env.mod_dir.join("logs/.shell_inject"));
}

pub fn shell_temp_inject_active(env: &SysEnv) -> bool {
    let marker = env.shell_inject_file();
    let mval = match read_trimmed(&marker).and_then(|s| parse_u64_strict(&s)) {
        Some(v) => v as i64,
        None => return false,
    };
    if let Some(tz) = find_shell_back_tz(env) {
        let expect = (mval * 100).to_string();
        return read_trimmed(&tz.join("temp")).as_deref() == Some(expect.as_str());
    }
    false
}

/// 纯函数：解析 `/proc/mounts` 文本，检测 `mmi_charging_enable` 是否被外部只读 bind-mount 遮蔽。
pub fn parse_mmi_bind_mounted(mounts: &str) -> bool {
    for line in mounts.lines() {
        let mut parts = line.split_whitespace();
        let _src = parts.next();
        if let Some(target) = parts.next() {
            if target == "/mmi_charging_enable" || target.ends_with("/mmi_charging_enable") {
                return true;
            }
        }
    }
    false
}

/// 进程内零 fork 检测 `mmi_charging_enable` 外部只读遮蔽（测试环境支持 `logs/.mock_mounts` 注入）。
pub fn is_mmi_bind_mounted(env: &SysEnv) -> bool {
    let mock = env.mod_dir.join("logs/.mock_mounts");
    if mock.is_file() {
        return read_full(&mock).is_some_and(|s| parse_mmi_bind_mounted(&s));
    }
    if env.dry_run {
        return false;
    }
    read_full(Path::new("/proc/mounts")).is_some_and(|s| parse_mmi_bind_mounted(&s))
}

/// Read ColorOS bypass charging (PLC) status ("status=<N>" -> Some("<N>")).
/// Kernel enum: 0=not_support 1=not_allow 2=disable 3=enable 4=wait 5=timeout 6=unknown.
pub fn read_plc_status(env: &SysEnv) -> Option<String> {
    let raw = read_trimmed(&env.plc_file)?;
    let v = raw.strip_prefix("status=").unwrap_or(&raw).trim();
    if parse_u64_strict(v).is_some() {
        Some(v.to_string())
    } else {
        None
    }
}

/// Returns (is_bypass_active, status_string).
pub fn plc_bypass_status(env: &SysEnv) -> (bool, String) {
    if let Some(st) = read_plc_status(env) {
        let active = st == "3" || st == "4";
        return (active, st);
    }
    let st_file = env.vot_dir.join("WIRED_CHARGING_DISABLE/status");
    if let Some(content) = read_full(&st_file) {
        for line in content.lines() {
            if line.contains("PLC_VOTER") && line.contains("en=1") {
                return (true, "voter".to_string());
            }
        }
    }
    (false, String::new())
}

/// Parsed line from `/proc/oplus-votable/<VOTABLE>/status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VotableStatusLine<'a> {
    Empty,
    Summary,
    Vote {
        client: &'a str,
        enabled: bool,
        val: i64,
    },
    Malformed,
}

/// Parse one line from an Oplus votable `status` file.
/// Supports both real kernel format (`<VOT>: <CLIENT>:\t\t\ten=<0|1> v=<int>`)
/// and comma-separated test stub format (`<VOT>: <CLIENT>: en=1, v=9100`),
/// while explicitly skipping summary lines (`<VOT>: effective=...`).
pub fn parse_votable_status_line(raw: &str) -> VotableStatusLine<'_> {
    let line = raw.trim();
    if line.is_empty() {
        return VotableStatusLine::Empty;
    }
    let Some((_, after_vot)) = line.split_once(':') else {
        return VotableStatusLine::Malformed;
    };
    let rest = after_vot.trim();
    if rest.starts_with("effective=") {
        return VotableStatusLine::Summary;
    }
    let Some((client_raw, body)) = rest.split_once(':') else {
        return VotableStatusLine::Malformed;
    };
    let client = client_raw.trim();
    if client.is_empty() {
        return VotableStatusLine::Malformed;
    }

    let mut enabled: Option<bool> = None;
    let mut val: Option<i64> = None;
    for tok in body.split(|c: char| c.is_ascii_whitespace() || c == ',') {
        if tok.is_empty() {
            continue;
        }
        if let Some(en_s) = tok.strip_prefix("en=") {
            match en_s {
                "0" => enabled = Some(false),
                "1" => enabled = Some(true),
                _ => return VotableStatusLine::Malformed,
            }
        } else if let Some(v_s) = tok.strip_prefix("v=") {
            match parse_i64_strict(v_s) {
                Some(v) => val = Some(v),
                None => return VotableStatusLine::Malformed,
            }
        }
    }

    match (enabled, val) {
        (Some(en), Some(v)) => VotableStatusLine::Vote {
            client,
            enabled: en,
            val: v,
        },
        _ => VotableStatusLine::Malformed,
    }
}

#[cfg(test)]
pub fn read_adapter_imax(env: &SysEnv) -> i64 {
    read_votable_client_val(env, "UFCS_CURR", "ADAPTER_IMAX_VOTER")
}

/// Single-pass parser extracting `(ADAPTER_IMAX_VOTER, BASE_MAX_VOTER)` (`en=1 && v > 0`)
/// from a `UFCS_CURR/status` snapshot.
pub fn parse_ufcs_cap_voters(content: &str) -> (i64, i64) {
    let mut adapter_imax = 0;
    let mut ufcs_base_max = 0;
    for line in content.lines() {
        if let VotableStatusLine::Vote {
            client,
            enabled,
            val,
        } = parse_votable_status_line(line)
        {
            if enabled && val > 0 {
                if client == "ADAPTER_IMAX_VOTER" {
                    adapter_imax = val;
                } else if client == "BASE_MAX_VOTER" {
                    ufcs_base_max = val;
                }
            }
        }
    }
    (adapter_imax, ufcs_base_max)
}

/// Read `(ADAPTER_IMAX_VOTER, BASE_MAX_VOTER)` from `UFCS_CURR/status` in a single file read.
pub fn read_ufcs_cap_voters(env: &SysEnv) -> (i64, i64) {
    let path = env.vot_dir.join("UFCS_CURR").join("status");
    match read_full(&path) {
        Some(content) => parse_ufcs_cap_voters(&content),
        None => (0, 0),
    }
}

/// Read an enabled positive voter value (`en=1 v>0`) for a specific client under `<vot_dir>/<node>/status`.
pub fn read_votable_client_val(env: &SysEnv, node: &str, target_client: &str) -> i64 {
    let path = env.vot_dir.join(node).join("status");
    let content = match read_full(&path) {
        Some(c) => c,
        None => return 0,
    };
    for line in content.lines() {
        if let VotableStatusLine::Vote {
            client,
            enabled,
            val,
        } = parse_votable_status_line(line)
        {
            if client == target_client {
                return if enabled && val > 0 { val } else { 0 };
            }
        }
    }
    0
}

/// Read runtime stock hardware UFCS max current from `UFCS_CURR/status` (`MAX_VOTER`, 11V bus mA).
pub fn read_ufcs_hw_max_ma(env: &SysEnv) -> i64 {
    read_votable_client_val(env, "UFCS_CURR", "MAX_VOTER")
}

/// Read runtime device rated max charging power in Watts from `oplus_chg/common/device_power` (mW -> W).
pub fn read_device_power_w(env: &SysEnv) -> i64 {
    if let Some(common_dir) = env.adp_file.parent() {
        let p = common_dir.join("device_power");
        let mw = read_num_val(&p);
        if (15_000..=300_000).contains(&mw) {
            return (mw + 500) / 1000;
        }
    }
    0
}

pub fn read_battery_log(env: &SysEnv) -> Option<BatteryLog> {
    let head = read_full(&env.head_file)?;
    let content = read_full(&env.content_file)?;
    let head_line = head.lines().find(|l| !l.trim().is_empty())?;
    let data_line = content.lines().find(|l| !l.trim().is_empty())?;

    let mut cols: HashMap<&str, usize> = HashMap::new();
    for (idx, name) in head_line.split(',').enumerate() {
        let k = name.trim();
        if !k.is_empty() {
            cols.insert(k, idx);
        }
    }
    let vals: Vec<&str> = data_line.split(',').map(|s| s.trim()).collect();
    let get = |name: &str| -> &str {
        cols.get(name)
            .and_then(|&i| vals.get(i))
            .copied()
            .unwrap_or("")
    };

    let vbat_mv = parse_i64_strict(get("vbat_mv"))?;
    let ibat_raw = parse_i64_strict(get("ibat_ma"))?;
    let ui_soc = parse_i64_strict(get("ui_soc"))?;
    let batt_soc = parse_i64_strict(get("batt_soc")).unwrap_or(ui_soc);
    let batt_temp = parse_i64_strict(get("batt_temp"))?;
    let shell_temp = parse_i64_strict(get("shell_temp")).unwrap_or(batt_temp);
    let wired_online = parse_i64_strict(get("wired_online"))?;
    let charge_type = parse_i64_strict(get("charge_type"))?;
    let wired_vbus_mv = parse_i64_strict(get("wired_vbus_mv"))?;

    // OPLUS battery_log polarity: ibat_ma < 0 means charging, > 50 means net discharging.
    let (ibat_ma, discharging) = if ibat_raw < 0 {
        (-ibat_raw, false)
    } else if ibat_raw > 50 {
        (0, true)
    } else {
        (0, false)
    };

    let batt_rm = parse_i64_strict(get("batt_rm")).filter(|&v| v >= 0).unwrap_or(0);

    let opt_hex_or_dec = |name: &str| -> Option<u64> {
        let v = get(name);
        v.strip_prefix("0x")
            .or_else(|| v.strip_prefix("0X"))
            .and_then(|h| u64::from_str_radix(h, 16).ok())
            .or_else(|| parse_u64_strict(v))
            .filter(|&n| n != 0)
    };

    Some(BatteryLog {
        vbat_mv,
        ibat_raw,
        ibat_ma,
        discharging,
        ui_soc,
        batt_soc,
        batt_temp,
        shell_temp,
        wired_online,
        charge_type,
        wired_vbus_mv,
        led_on: parse_i64_strict(get("led_on")).unwrap_or(0) != 0,
        fv_mv: parse_i64_strict(get("fv_mv")).unwrap_or(0),
        batt_rm,
        batt_fcc: parse_i64_strict(get("batt_fcc")).unwrap_or(0),
        batt_soh: parse_i64_strict(get("batt_soh")).unwrap_or(0),
        chg_cycle: parse_i64_strict(get("chg_cycle")),
        vooc_sid: opt_hex_or_dec("vooc_sid"),
        adapter_id: opt_hex_or_dec("adapter_id"),
    })
}

/// Pure parser extracting the latest real battery FCC (mAh) from kernel `dmesg`
/// (`bs_update_data ... fcc=<N>`, ColorOS 16/17).
pub fn parse_bs_update_fcc_from_dmesg(raw: &str) -> Option<i64> {
    for line in raw.lines().rev() {
        if line.contains("bs_update_data") {
            if let Some(rest) = line.split("fcc=").nth(1) {
                let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(v) = digits.parse::<i64>() {
                    if v > 500 {
                        return Some(v);
                    }
                }
            }
        }
    }
    None
}

/// Read real battery FCC (mAh) with a 60s cache in `<log_dir>/.fcc_cache`:
/// 1) `dmesg` `bs_update_data fcc=` (ColorOS 16/17);
/// 2) `oplus_mms/gauge/{item_id,data}` (restoring prior `item_id`, skipped on dry-run);
/// 3) fallback to `battery_log.batt_fcc` or `<batt_dir>/battery_fcc` (display value).
pub fn read_real_fcc(env: &SysEnv, fallback_batt_fcc: Option<i64>) -> (Option<i64>, &'static str) {
    let now = epoch_secs();
    let cache = env.fcc_cache_file();

    if let Some(cached) = read_trimmed(&cache) {
        let mut it = cached.split_whitespace();
        if let (Some(v), Some(src), Some(ts)) = (it.next(), it.next(), it.next()) {
            if let (Ok(val), Ok(t)) = (v.parse::<i64>(), ts.parse::<u64>()) {
                if now >= t && now - t < 60 && val > 0 {
                    let s = match src {
                        "bs" => "bs",
                        "mms" => "mms",
                        _ => "display",
                    };
                    return (Some(val), s);
                }
            }
        }
    }

    if !env.dry_run {
        if let Ok(out) = Command::new(find_cmd("dmesg")).output() {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Some(v) = parse_bs_update_fcc_from_dmesg(&text) {
                    let _ = write_atomic(&cache, &format!("{} bs {}\n", v, now), 0o644, false);
                    return (Some(v), "bs");
                }
            }
        }
    }

    let item_id = env.oplus_mms_gauge_dir.join("item_id");
    let data = env.oplus_mms_gauge_dir.join("data");
    if !env.dry_run && item_id.exists() && data.exists() {
        let orig = read_trimmed(&item_id);
        if fs::write(&item_id, "7\n").is_ok() {
            let raw = read_trimmed(&data).and_then(|s| parse_i64_strict(&s));
            if let Some(ref o) = orig {
                if o != "7" && !o.is_empty() {
                    let _ = fs::write(&item_id, format!("{}\n", o));
                }
            }
            if let Some(v) = raw.filter(|&v| v > 500) {
                let _ = write_atomic(&cache, &format!("{} mms {}\n", v, now), 0o644, false);
                return (Some(v), "mms");
            }
        }
    }

    let disp = fallback_batt_fcc.filter(|&v| v > 0).or_else(|| {
        read_trimmed(&env.batt_dir.join("battery_fcc"))
            .and_then(|s| parse_i64_strict(&s))
            .filter(|&v| v > 0)
    });
    if let Some(v) = disp {
        let _ = write_atomic(&cache, &format!("{} display {}\n", v, now), 0o644, false);
        return (Some(v), "display");
    }
    (None, "none")
}

pub fn ht_hold_set(env: &SysEnv) {
    let p = env.ht_hold_file();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&p, b"");
}

pub fn ht_hold_clear(env: &SysEnv) {
    let _ = fs::remove_file(env.ht_hold_file());
}

pub fn ht_hold_exists(env: &SysEnv) -> bool {
    env.ht_hold_file().is_file()
}

pub fn ht_hold_is_active(env: &SysEnv, temp: Option<i64>, max_t: i64, res_t: i64) -> bool {
    let t = temp.or_else(|| read_battery_log(env).map(|b| b.batt_temp));
    if let Some(tv) = t {
        if tv >= max_t {
            return true;
        }
        if ht_hold_exists(env) && tv > res_t {
            return true;
        }
        return false;
    }
    ht_hold_exists(env)
}

const HW_MODEL_CACHE_PREFIX: &str = "hw1:";
#[cfg(not(test))]
const HW_BUILD_PROP_PATHS: [&str; 5] = [
    "/my_manifest/build.prop",
    "/odm/build.prop",
    "/odm/etc/build.prop",
    "/my_product/build.prop",
    "/vendor/build.prop",
];
const HW_MODEL_PROP_KEYS: [&str; 4] = [
    "ro.product.odm.model",
    "ro.product.vendor.model",
    "ro.product.bootimage.model",
    "ro.product.model",
];

fn is_valid_device_model(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && !s.eq_ignore_ascii_case("UNKNOWN")
}

/// 从单个只读分区 `build.prop` 中按优先级提取硬件型号（忽略 `#` 注释、空值、`UNKNOWN` 与 `>64` B 异常串）。
fn read_hw_model_from_prop_file(path: &Path) -> Option<String> {
    let raw = read_full(path)?;
    let mut found: [Option<String>; 4] = Default::default();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        if !is_valid_device_model(v) {
            continue;
        }
        for (idx, &want) in HW_MODEL_PROP_KEYS.iter().enumerate() {
            if k == want && found[idx].is_none() {
                found[idx] = Some(v.to_string());
                break;
            }
        }
    }
    found.into_iter().flatten().next()
}

/// W5-B4：可纯离线单测的欧加硬件真身取证链（只读分区 `build.prop` + `/proc/oplusVersion/prjName` 双向硬锚 + 兜底回调）。
pub(crate) fn resolve_hw_device_model_with<F>(
    prop_paths: &[&Path],
    prj_name_path: &Path,
    fallback_getprop: F,
) -> Option<String>
where
    F: FnOnce() -> Option<String>,
{
    let prop_model = prop_paths
        .iter()
        .find_map(|p| read_hw_model_from_prop_file(p));
    let cand = prop_model
        .or_else(fallback_getprop)
        .filter(|s| is_valid_device_model(s));
    let prj = read_trimmed(prj_name_path)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.len() <= 32);

    if let Some(ref p) = prj {
        if p == "24811" {
            return match cand {
                Some(m) if crate::device::is_pkr110_model(&m) => Some(m),
                _ => Some("PKR110".to_string()),
            };
        }
        // 非 24811 外机防伪装 Fail-Closed：若候选型号被伪装为 PKR110，强制改写为 OPLUS_<prj>
        if let Some(ref m) = cand {
            if crate::device::is_pkr110_model(m) {
                return Some(format!("OPLUS_{}", p));
            }
        }
    }
    cand.or_else(|| prj.map(|p| format!("OPLUS_{}", p)))
}

/// 带可注入数据源的 `hw1:` 版本化缓存机型查询（供离线单测验证旧无头缓存作废与 `hw1:` 零 fork 命中）。
pub(crate) fn get_device_model_with_sources<F>(
    env: &SysEnv,
    prop_paths: &[&Path],
    prj_name_path: &Path,
    fallback_getprop: F,
) -> String
where
    F: FnOnce() -> Option<String>,
{
    if let Ok(m) = std::env::var("CVCHG_DEVICE_MODEL") {
        let t = m.trim();
        if !t.is_empty() {
            return t.to_string();
        }
    }
    let cache = env.device_model_cache_file();
    if let Some(cached) = read_trimmed(&cache) {
        if let Some(model) = cached.strip_prefix(HW_MODEL_CACHE_PREFIX) {
            let m = model.trim();
            if is_valid_device_model(m) {
                return m.to_string();
            }
        }
    }
    if let Some(resolved) =
        resolve_hw_device_model_with(prop_paths, prj_name_path, fallback_getprop)
    {
        if is_valid_device_model(&resolved) {
            let _ = write_atomic(
                &cache,
                &format!("{}{}\n", HW_MODEL_CACHE_PREFIX, resolved),
                0o644,
                false,
            );
            return resolved;
        }
    }
    "UNKNOWN".to_string()
}

/// Cached hardware device model lookup (0-fork read-only `build.prop` + `/proc/oplusVersion/prjName`
/// anti-spoof chain with `hw1:` versioned cache).
/// Returns `"UNKNOWN"` on lookup failure and NEVER writes a dirty fallback into `.device_model`.
pub fn get_device_model(env: &SysEnv) -> String {
    #[cfg(test)]
    {
        get_device_model_with_sources(env, &[], Path::new(""), || None)
    }
    #[cfg(not(test))]
    {
        let prop_paths: [&Path; 5] = [
            Path::new(HW_BUILD_PROP_PATHS[0]),
            Path::new(HW_BUILD_PROP_PATHS[1]),
            Path::new(HW_BUILD_PROP_PATHS[2]),
            Path::new(HW_BUILD_PROP_PATHS[3]),
            Path::new(HW_BUILD_PROP_PATHS[4]),
        ];
        get_device_model_with_sources(
            env,
            &prop_paths,
            Path::new("/proc/oplusVersion/prjName"),
            || {
                for key in [
                    "ro.product.odm.model",
                    "ro.product.vendor.model",
                    "ro.product.model",
                ] {
                    if let Ok(out) = Command::new(find_cmd("getprop")).arg(key).output() {
                        if out.status.success() {
                            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                            if is_valid_device_model(&s) {
                                return Some(s);
                            }
                        }
                    }
                }
                None
            },
        )
    }
}

/// V3.3.0 4D-2：service 进程内联等待时，`.wait.pid` 记录的是 service 自身 pid，
/// 故 wait 角色同时接受 "service"；其余 pid 文件仍严格按角色匹配。
pub(crate) fn pid_file_role_matches(expected_role: &str, role: Option<&str>) -> bool {
    role == Some(expected_role) || (expected_role == "wait" && role == Some("service"))
}

pub(crate) fn check_pid_file_role(
    pid_file: &Path,
    mod_dir: &str,
    expected_role: &str,
    my_pid: u32,
) -> u32 {
    let Some(s) = read_trimmed(pid_file) else {
        return 0;
    };
    let Ok(pid) = s.parse::<u32>() else {
        return 0;
    };
    if pid == my_pid || !pid_alive(pid) {
        return 0;
    }
    let Some(argv) = read_proc_argv(pid) else {
        return 0;
    };
    if pid_file_role_matches(expected_role, classify_module_argv(mod_dir, &argv)) {
        pid
    } else {
        0
    }
}

/// Fast O(1) PID probe using lock/pid files first; falls back to full `/proc` scan only when
/// daemon/worker PIDs cannot be confirmed via pid files (e.g. legacy shell processes or stopped state).
pub fn find_module_pids_fast(env: &SysEnv) -> ModulePids {
    let md = env.mod_dir.to_string_lossy();
    let my_pid = std::process::id();
    let svc_pid = check_pid_file_role(&env.service_lock_dir().join("pid"), &md, "service", my_pid);
    let ctl_pid = check_pid_file_role(&env.cvchg_lock_dir().join("pid"), &md, "run", my_pid);
    let wait_pid = check_pid_file_role(&env.wait_pid_file(), &md, "wait", my_pid);
    let touch_pid = check_pid_file_role(&env.touch_loop_pid_file(), &md, "touch", my_pid);

    if svc_pid != 0 && (ctl_pid != 0 || wait_pid != 0) {
        return ModulePids {
            svc_pid,
            ctl_pid,
            wait_pid,
            touch_pid,
        };
    }
    find_module_pids(env)
}

pub fn find_module_pids(env: &SysEnv) -> ModulePids {
    let mut res = ModulePids::default();
    let md = env.mod_dir.to_string_lossy();
    let my_pid = std::process::id();

    let entries = match fs::read_dir("/proc") {
        Ok(e) => e,
        Err(_) => return res,
    };
    let mut pids: Vec<u32> = entries
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .collect();
    pids.sort_unstable();

    for pid in pids {
        if pid == my_pid || !pid_alive(pid) {
            continue;
        }
        let argv = match read_proc_argv(pid) {
            Some(a) => a,
            None => continue,
        };
        match classify_module_argv(&md, &argv) {
            Some("service") if res.svc_pid == 0 => res.svc_pid = pid,
            Some("run") if res.ctl_pid == 0 => res.ctl_pid = pid,
            Some("wait") if res.wait_pid == 0 => res.wait_pid = pid,
            Some("touch") if res.touch_pid == 0 => res.touch_pid = pid,
            _ => {}
        }
    }
    // V3.3.0 4D-2：内联等待期间 `.wait.pid` 指向 service 自身，扫描结果需回填。
    if res.wait_pid == 0
        && res.svc_pid != 0
        && read_trimmed(&env.wait_pid_file()).and_then(|s| s.parse::<u32>().ok()) == Some(res.svc_pid)
    {
        res.wait_pid = res.svc_pid;
    }
    res
}

pub fn has_other_service_in_tree(
    my_pid: u32,
    candidates: &[u32],
    ppid_map: &HashMap<u32, u32>,
) -> bool {
    let mut ancestors: HashSet<u32> = HashSet::new();
    let mut cur_anc = my_pid;
    for _ in 0..16 {
        ancestors.insert(cur_anc);
        if cur_anc <= 1 {
            break;
        }
        match ppid_map.get(&cur_anc) {
            Some(&p) if p > 0 && p != cur_anc => cur_anc = p,
            _ => break,
        }
    }

    for &cand in candidates {
        if ancestors.contains(&cand) {
            continue;
        }
        let mut cur = cand;
        let mut is_desc = false;
        for _ in 0..16 {
            if cur == my_pid {
                is_desc = true;
                break;
            }
            if cur <= 1 {
                break;
            }
            match ppid_map.get(&cur) {
                Some(&p) if p > 0 && p != cur => cur = p,
                _ => break,
            }
        }
        if !is_desc {
            return true;
        }
    }
    false
}

/// Check if another live instance of the service (excluding self, ancestors, and descendants) exists.
pub fn other_service_running(env: &SysEnv) -> bool {
    let md = env.mod_dir.to_string_lossy();
    let my_pid = std::process::id();

    let mut ppid_map: HashMap<u32, u32> = HashMap::new();
    let mut candidates: Vec<u32> = Vec::new();

    if let Ok(entries) = fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let pid = match entry.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) {
                Some(p) => p,
                None => continue,
            };
            let Some((st, pp)) = read_proc_state_and_ppid(pid) else {
                continue;
            };
            ppid_map.insert(pid, pp);
            if pid == my_pid || st == 'Z' || st == 'X' {
                continue;
            }
            if let Some(argv) = read_proc_argv(pid) {
                if classify_module_argv(&md, &argv) == Some("service") {
                    candidates.push(pid);
                }
            }
        }
    }

    has_other_service_in_tree(my_pid, &candidates, &ppid_map)
}

/// V3.3.0 4D-2：`kill_module_procs` 的「等待者已终止」判定（纯函数，便于单测）。
/// 内联等待时 `wait_pid == svc_pid`：若本次不要求终止守护（`include_service == false`），
/// 或守护本就是调用者自身进程树内的祖先进程，则等待者不算「未清理干净」。
pub(crate) fn kill_wait_done(
    include_service: bool,
    wait_pid: u32,
    svc_pid: u32,
    wait_is_ancestor: bool,
) -> bool {
    wait_pid == 0
        || (!include_service && wait_pid == svc_pid)
        || (include_service && wait_is_ancestor)
}

/// 纯函数：给定模块子进程角色与 `include_service`，决定是否应纳入 `kill_module_procs` 终止范围。
/// V3.6.0 MHT-P1-13：`include_service == true`（卸载 / `stop_and_clear` / `restart_service`）时，
/// 必须同步终止 `touch` / `low-batt` / `display-oc` 子守护，彻底杜绝恢复硬件状态后的 2s 竞态回写。
pub(crate) fn should_kill_module_role(role: &str, include_service: bool) -> bool {
    role == "run"
        || role == "wait"
        || (include_service
            && matches!(role, "service" | "touch" | "low-batt" | "display-oc"))
}

pub fn kill_module_procs(env: &SysEnv, include_service: bool) {
    let md = env.mod_dir.to_string_lossy();
    let my_pid = std::process::id();

    for &sig in &[15i32, 9i32] {
        let mut ppid_map: HashMap<u32, u32> = HashMap::new();
        let mut raw_pids: Vec<(u32, &'static str)> = Vec::new();
        if let Ok(entries) = fs::read_dir("/proc") {
            for entry in entries.flatten() {
                let pid = match entry.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) {
                    Some(p) if p > 1 => p,
                    _ => continue,
                };
                if let Some((st, pp)) = read_proc_state_and_ppid(pid) {
                    ppid_map.insert(pid, pp);
                    if pid == my_pid || st == 'Z' || st == 'X' {
                        continue;
                    }
                } else {
                    continue;
                }
                if let Some(argv) = read_proc_argv(pid) {
                    if let Some(role) = classify_module_argv(&md, &argv) {
                        if should_kill_module_role(role, include_service) {
                            raw_pids.push((pid, role));
                        }
                    }
                }
            }
        }

        let mut ancestors: HashSet<u32> = HashSet::new();
        let mut cur = my_pid;
        for _ in 0..16 {
            ancestors.insert(cur);
            if cur <= 1 {
                break;
            }
            match ppid_map.get(&cur) {
                Some(&p) if p > 0 && p != cur => cur = p,
                _ => break,
            }
        }

        let targets: Vec<u32> = raw_pids
            .into_iter()
            .filter(|(p, _)| !ancestors.contains(p))
            .map(|(p, _)| p)
            .collect();
        if targets.is_empty() {
            return;
        }
        for &p in &targets {
            let _ = send_signal(p, sig);
        }
        if sig == 9 {
            for _ in 0..5 {
                if targets.iter().all(|&p| !pid_alive(p)) {
                    break;
                }
                thread::sleep(Duration::from_millis(50));
            }
            break;
        }
        for _ in 0..15 {
            let pids = find_module_pids(env);
            // V3.3.0 4D-2：内联等待时 `wait_pid == svc_pid`。未被要求终止的守护仍在等待，
            // 不能把它当作「还没杀干净」而白等 15×200ms 并升级到 SIGKILL 轮次。
            let wait_done = kill_wait_done(
                include_service,
                pids.wait_pid,
                pids.svc_pid,
                ancestors.contains(&pids.wait_pid),
            );
            let sub_done = targets.iter().all(|&p| !pid_alive(p));
            let done = if include_service {
                (pids.svc_pid == 0 || ancestors.contains(&pids.svc_pid))
                    && pids.ctl_pid == 0
                    && wait_done
                    && sub_done
            } else {
                pids.ctl_pid == 0 && wait_done && sub_done
            };
            if done {
                return;
            }
            thread::sleep(Duration::from_millis(200));
        }
    }
}
