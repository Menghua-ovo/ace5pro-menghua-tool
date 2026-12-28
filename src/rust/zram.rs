// SPDX-License-Identifier: GPL-2.0-only
// 梦华 Ace 5 Pro 独占：ZRAM 压缩管理（对齐 Shell `zram_*` 与 `service.sh` 开机应用）。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::Config;
use crate::sys::{find_cmd, read_trimmed, SysEnv};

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

fn swap_active() -> bool {
    read_trimmed(Path::new("/proc/swaps"))
        .map(|s| swap_active_text(&s))
        .unwrap_or(false)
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
    if cfg.zram_size_mb < 256 {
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
        let _ = fs::write(managed_marker(env), "");
        return 0;
    }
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
            return 5;
        }
        if !run_cmd("swapon", &dev_s) {
            return 6;
        }
        let _ = Command::new(find_cmd("stop")).arg("lmkd").output();
        let _ = Command::new(find_cmd("start")).arg("lmkd").output();
    }
    let _ = fs::write(managed_marker(env), "");
    0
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

/// 让渡返回码：独立 `lz4kds` 模块活跃时跳过工具箱自动重建。
pub const APPLY_RC_DEFERRED_LZ4KDS: i32 = 7;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lz4kdsStatus {
    /// `/data/adb/modules/lz4kds` 是目录且不含 `disable` 与 `remove`。
    pub module_active: bool,
    /// `/sys/block/zram0/sddc_stat` 存在（SDDC 接管痕迹）。
    pub sddc_present: bool,
    /// `comp_algorithm` 严格包含 `"lz4kds"`（绝不匹配原厂自带的 `"lz4kd"`）。
    pub algo_present: bool,
    pub detected: bool,
}

/// 可注入路径的纯检测函数（离线可单测）。
pub fn detect_lz4kds_at(modules_dir: &Path, zram_root: &Path) -> Lz4kdsStatus {
    let module_dir = modules_dir.join("lz4kds");
    let module_active = module_dir.is_dir()
        && !module_dir.join("disable").exists()
        && !module_dir.join("remove").exists();
    let sddc_present = zram_root.join("sddc_stat").exists();
    let algo_present = available_algos(zram_root)
        .iter()
        .any(|a| a == "lz4kds");
    Lz4kdsStatus {
        module_active,
        sddc_present,
        algo_present,
        detected: module_active || sddc_present || algo_present,
    }
}

/// 默认路径包装：`/data/adb/modules` 与 `/sys/block/zram0`。
pub fn detect_lz4kds() -> Lz4kdsStatus {
    detect_lz4kds_at(Path::new(MODULES_DIR), Path::new(ZRAM_ROOT))
}

/// 冲突判定：开启工具箱 ZRAM 且独立模块活跃或存在 SDDC 接管痕迹。
pub fn lz4kds_conflict(status: Lz4kdsStatus, cfg_zram_enable: u8) -> bool {
    cfg_zram_enable == 1 && (status.module_active || status.sddc_present)
}

/// 可注入模块目录的让渡应用（开机与 `webui set_conf` 使用）。
pub fn apply_guarded_at(
    env: &SysEnv,
    cfg: &Config,
    root: &Path,
    dev: &Path,
    modules_dir: &Path,
) -> i32 {
    if cfg.zram_enable != 1 {
        return 0;
    }
    let status = detect_lz4kds_at(modules_dir, root);
    if status.module_active {
        return APPLY_RC_DEFERRED_LZ4KDS;
    }
    apply(env, cfg, root, dev)
}

/// 默认路径让渡应用。
pub fn apply_guarded(env: &SysEnv, cfg: &Config, root: &Path, dev: &Path) -> i32 {
    apply_guarded_at(env, cfg, root, dev, Path::new(MODULES_DIR))
}
