// SPDX-License-Identifier: GPL-2.0-only
// 梦华 Ace 5 Pro 独占：媒体音量阶数同步（对齐 Shell `sync_media_volume_prop`）。

use std::fs;
use std::path::PathBuf;

use crate::sys::{write_atomic, SysEnv};

pub fn system_prop_path(env: &SysEnv) -> PathBuf {
    env.mod_dir.join("system.prop")
}

/// 合法档数：0（关闭/清理）或 5..=100。
pub fn valid_steps(steps: i64) -> bool {
    steps == 0 || (5..=100).contains(&steps)
}

/// 写入/清理模块 `system.prop`；`steps=0` 表示恢复系统默认（删除文件）。
pub fn sync_media_volume_prop(env: &SysEnv, steps: i64) -> bool {
    if !valid_steps(steps) {
        return false;
    }
    let dst = system_prop_path(env);
    if steps == 0 {
        // V3.3.0 4F（M04）：核验底层删除结果，失败明确返回 false。
        if dst.exists() && fs::remove_file(&dst).is_err() {
            return false;
        }
        return true;
    }
    let body = format!(
        "# Managed by Menghua Ace 5 Pro Tool (MHT)\n# Total media volume steps = ro.config.media_vol_steps + 1\nro.config.media_vol_steps={}\n",
        steps - 1
    );
    write_atomic(&dst, &body, 0o644, true).is_ok()
}
