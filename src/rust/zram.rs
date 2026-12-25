// SPDX-License-Identifier: GPL-2.0-only
// 梦华 Ace 5 Pro 独占：ZRAM 压缩管理（对齐 Shell `zram_*` 与 `service.sh` 开机应用）。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::Config;
use crate::sys::{find_cmd, read_trimmed, SysEnv};

pub const ZRAM_ROOT: &str = "/sys/block/zram0";
pub const ZRAM_DEV: &str = "/dev/block/zram0";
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
