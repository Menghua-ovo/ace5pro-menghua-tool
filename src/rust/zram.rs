// SPDX-License-Identifier: GPL-2.0-only
// 梦华 Ace 5 Pro 独占：ZRAM 压缩管理（对齐 Shell `zram_*` 与 `service.sh` 开机应用）。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::Config;
use crate::sys::{find_cmd, read_full, read_trimmed, SysEnv};

pub const ZRAM_ROOT: &str = "/sys/block/zram0";
pub const ZRAM_DEV: &str = "/dev/block/zram0";
pub const MODULES_DIR: &str = "/data/adb/modules";
const MIB: i64 = 1_048_576;

pub fn managed_marker(env: &SysEnv) -> PathBuf {
    env.log_dir.join(".zram_managed")
}

pub fn supported(root: &Path) -> bool {
    root.join("disksize").exists() && root.join("comp_algorithm").exists()
}

pub fn available_algos(root: &Path) -> Vec<String> {
    read_trimmed(&root.join("comp_algorithm"))
        .map(|s| {
            s.split_whitespace()
                .map(|t| t.trim_matches(|c| c == '[' || c == ']').to_string())
                .collect()
        })
        .unwrap_or_default()
}

pub fn active_algo(root: &Path) -> String {
    let txt = read_trimmed(&root.join("comp_algorithm")).unwrap_or_default();
    txt.split_whitespace()
        .find(|s| s.starts_with('['))
        .map(|s| s.trim_matches(|c| c == '[' || c == ']').to_string())
        .unwrap_or_default()
}

pub fn current_mb(root: &Path) -> i64 {
    read_trimmed(&root.join("disksize"))
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0)
        / MIB
}

/// 优先配置值，其次 zstd/lz4/lzo/deflate/zstdn，最后列表首个。
pub fn resolve_algo(want: &str, available: &[String]) -> Option<String> {
    if !want.is_empty() && available.iter().any(|a| a == want) {
        return Some(want.to_string());
    }
    for cand in ["zstd", "lz4", "lzo", "deflate", "zstdn"] {
        if available.iter().any(|a| a == cand) {
            return Some(cand.to_string());
        }
    }
    available.first().cloned()
}

/// `disksize` 用 `MB` 后缀，避免 32 位 Shell 下 `size_mb * 1048576` 溢出。
pub fn disksize_value(size_mb: i64) -> String {
    format!("{}M", size_mb)
}

pub fn swap_active_text(text: &str) -> bool {
    text.lines().any(|raw| {
        let l = raw.trim_start();
        l.starts_with("/dev/block/zram0 ") || l.starts_with("/dev/block/zram0\t")
            || l.starts_with("zram0 ")
            || l.starts_with("zram0\t")
    })
}

/// V3.3.0 4F（纠偏 2）：`/proc/swaps` 首行永远是表头，必须 `read_full` 全文匹配。
pub fn swap_active_at(swaps_path: &Path) -> bool {
    read_full(swaps_path)
        .map(|s| swap_active_text(&s))
        .unwrap_or(false)
}

pub fn swap_active() -> bool {
    swap_active_at(Path::new("/proc/swaps"))
}

/// `ZRAM_ACTIVE` 真实启用态：`disksize > 0` 且（dry_run 或 swap 已挂载）。
pub fn compute_zram_active(disksize_bytes: i64, swap_mounted: bool) -> u8 {
    u8::from(disksize_bytes > 0 && swap_mounted)
}

fn run_cmd(cmd: &str, arg: &str) -> bool {
    Command::new(find_cmd(cmd))
        .arg(arg)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// 按配置应用 zram0。返回 0=成功/已匹配 1=参数无效 2=内核不支持 3=算法写入失败
/// 4=容量写入失败 5=mkswap 失败 6=swapon 失败（与 Shell 一致）。
pub fn apply(env: &SysEnv, cfg: &Config, root: &Path, dev: &Path) -> i32 {
    if cfg.zram_enable != 1 {
        return 0;
    }
    if !supported(root) {
        return 2;
    }
    if cfg.zram_size_mb < 512 {
        return 1;
    }
    let avail = available_algos(root);
    let Some(algo) = resolve_algo(&cfg.zram_algo, &avail) else {
        return 3;
    };
    let cur_mb = current_mb(root);
    let cur_algo = active_algo(root);
    let swap_ok = if env.dry_run { false } else { swap_active() };
    if cur_mb == cfg.zram_size_mb && cur_algo == algo && swap_ok {
        // V3.3.0 4F（A05）：初始即匹配的既有 swap 不声明为本模块托管，卸载时不越界 reset。
        return 0;
    }
    let old_mb = cur_mb;
    let old_algo = cur_algo.clone();
    let was_swap = swap_ok;
    if !env.dry_run {
        let _ = Command::new(find_cmd("swapoff")).arg(dev).output();
        let _ = Command::new(find_cmd("swapoff"))
            .arg("/dev/block/zram0")
            .output();
    }
    if root.join("reset").exists() {
        let _ = fs::write(root.join("reset"), "1");
    }
    if root.join("mem_limit").exists() {
        let _ = fs::write(root.join("mem_limit"), "0");
    }
    if !root.join("comp_algorithm").exists() {
        return 3;
    }
    if fs::write(root.join("comp_algorithm"), &algo).is_err() {
        return 3;
    }
    if fs::write(root.join("disksize"), disksize_value(cfg.zram_size_mb)).is_err() {
        return 4;
    }
    if !env.dry_run {
        let dev_s = dev.to_string_lossy().to_string();
        if !run_cmd("mkswap", &dev_s) {
            rollback_zram(root, dev, old_mb, &old_algo, was_swap);
            return 5;
        }
        if !run_cmd("swapon", &dev_s) {
            rollback_zram(root, dev, old_mb, &old_algo, was_swap);
            return 6;
        }
        let _ = Command::new(find_cmd("stop")).arg("lmkd").output();
        let _ = Command::new(find_cmd("start")).arg("lmkd").output();
    }
    let _ = fs::write(managed_marker(env), "");
    0
}

/// V3.3.0 4F（A06）：`swapoff`/`reset` 后 `mkswap`/`swapon` 失败时，按旧容量与旧算法 best-effort 恢复。
pub(crate) fn rollback_zram(root: &Path, dev: &Path, old_mb: i64, old_algo: &str, was_swap: bool) {
    if !was_swap || old_mb <= 0 || old_algo.is_empty() {
        return;
    }
    if root.join("reset").exists() {
        let _ = fs::write(root.join("reset"), "1");
    }
    let _ = fs::write(root.join("comp_algorithm"), old_algo);
    let _ = fs::write(root.join("disksize"), disksize_value(old_mb));
    let dev_s = dev.to_string_lossy().to_string();
    if run_cmd("mkswap", &dev_s) && run_cmd("swapon", &dev_s) {
        let _ = Command::new(find_cmd("stop")).arg("lmkd").output();
        let _ = Command::new(find_cmd("start")).arg("lmkd").output();
    }
}

/// 卸载时安全重置 zram0 并清理托管标记。
pub fn reset(env: &SysEnv, root: &Path, dev: &Path) -> i32 {
    if !env.dry_run {
        let _ = Command::new(find_cmd("swapoff")).arg(dev).output();
        let _ = Command::new(find_cmd("swapoff"))
            .arg("/dev/block/zram0")
            .output();
        if root.join("reset").exists() {
            let _ = fs::write(root.join("reset"), "1");
        }
    }
    let _ = fs::remove_file(managed_marker(env));
    0
}

// ---------------------------------------------------------------------------
// 第三方 lz4kds 检测与防双重建让渡（纯用户态只读，绝不触碰用户模块文件）
// ---------------------------------------------------------------------------

/// 让渡返回码：外部 `lz4kds` 模块活跃或内置 `preinit` 已开启时跳过工具箱运行期重建。
pub const APPLY_RC_DEFERRED_LZ4KDS: i32 = 7;

/// 外部独立 LZ4KDS 类 ZRAM 模块目录白名单（按优先级排列）。
pub const EXTERNAL_LZ4KDS_IDS: &[&str] = &[
    "ace5pro_lz4kds",
    "lz4kds",
    "lz4kds_sidecar",
    "op13_zram_extend",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lz4kdsStatus {
    /// 白名单中首个「目录存在且不含 `disable` 与 `remove`」的外部模块 ID。
    pub external_module_id: Option<String>,
    /// 等价于 `external_module_id.is_some()`。
    pub module_active: bool,
    /// 内置 preinit 已开启：`$MODDIR/preinit/preinit.conf` 与同名 KO 均存在。
    pub builtin_preinit_enabled: bool,
    /// `/sys/block/zram0/sddc_stat` 存在（SDDC 接管痕迹）。
    pub sddc_present: bool,
    /// `comp_algorithm` 严格包含 `"lz4kds"`（绝不匹配原厂自带的 `"lz4kd"`）。
    pub algo_present: bool,
    pub detected: bool,
}

/// 可注入路径的纯检测函数（离线可单测）。
pub fn detect_lz4kds_at(
    modules_dir: &Path,
    zram_root: &Path,
    self_mod_dir: &Path,
) -> Lz4kdsStatus {
    let external_module_id = EXTERNAL_LZ4KDS_IDS.iter().find_map(|id| {
        let dir = modules_dir.join(id);
        if dir.is_dir() && !dir.join("disable").exists() && !dir.join("remove").exists() {
            Some((*id).to_string())
        } else {
            None
        }
    });
    let module_active = external_module_id.is_some();
    let preinit_dir = self_mod_dir.join("preinit");
    let builtin_preinit_enabled = preinit_dir.join("preinit.conf").is_file()
        && preinit_dir.join("oplus_bsp_hybridswap_zram.ko").is_file();
    let sddc_present = zram_root.join("sddc_stat").exists();
    let algo_present = available_algos(zram_root)
        .iter()
        .any(|a| a == "lz4kds");
    Lz4kdsStatus {
        external_module_id,
        module_active,
        builtin_preinit_enabled,
        sddc_present,
        algo_present,
        detected: module_active || builtin_preinit_enabled || sddc_present || algo_present,
    }
}

/// 默认路径包装：`/data/adb/modules`、`/sys/block/zram0` 与 `env.mod_dir`。
pub fn detect_lz4kds(env: &SysEnv) -> Lz4kdsStatus {
    detect_lz4kds_at(Path::new(MODULES_DIR), Path::new(ZRAM_ROOT), &env.mod_dir)
}

/// V3.3.0 4F（B06）：区分冲突来源——`none` / `external`（外部 lz4kds 模块）/ `sddc`（SDDC 痕迹且内置 preinit 未开启）。
/// 内置 `preinit` 属本模块自身托管，不算外部冲突。
pub fn lz4kds_conflict_kind(status: &Lz4kdsStatus, cfg_zram_enable: u8) -> &'static str {
    if cfg_zram_enable != 1 {
        return "none";
    }
    if status.module_active {
        "external"
    } else if !status.builtin_preinit_enabled && status.sddc_present {
        "sddc"
    } else {
        "none"
    }
}

/// 冲突判定：开启工具箱 ZRAM 且外部模块活跃，或存在 SDDC 接管痕迹但内置 preinit 未开启。
pub fn lz4kds_conflict(status: &Lz4kdsStatus, cfg_zram_enable: u8) -> bool {
    lz4kds_conflict_kind(status, cfg_zram_enable) != "none"
}

/// 可注入模块目录与自身模块目录的让渡应用（开机与 `webui set_conf` 使用）。
pub fn apply_guarded_at(
    env: &SysEnv,
    cfg: &Config,
    root: &Path,
    dev: &Path,
    modules_dir: &Path,
    self_mod_dir: &Path,
) -> i32 {
    if cfg.zram_enable != 1 {
        return 0;
    }
    let status = detect_lz4kds_at(modules_dir, root, self_mod_dir);
    if status.module_active || status.builtin_preinit_enabled {
        return APPLY_RC_DEFERRED_LZ4KDS;
    }
    apply(env, cfg, root, dev)
}

/// 默认路径让渡应用。
pub fn apply_guarded(env: &SysEnv, cfg: &Config, root: &Path, dev: &Path) -> i32 {
    apply_guarded_at(env, cfg, root, dev, Path::new(MODULES_DIR), &env.mod_dir)
}
