// SPDX-License-Identifier: GPL-2.0-only
// 梦华 Ace 5 Pro 独占：ZRAM 压缩管理（对齐 Shell `zram_*` 与 `service.sh` 开机应用）。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::Config;
use crate::sys::{find_cmd, read_full, read_trimmed, write_atomic, SysEnv};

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

/// 当前生效算法名：真实内核回读带 `[algo]`；离线假节点写入单 token 时按内容回退。
fn current_algo_name(root: &Path) -> String {
    let a = active_algo(root);
    if !a.is_empty() {
        return a;
    }
    let txt = read_trimmed(&root.join("comp_algorithm")).unwrap_or_default();
    if txt.split_whitespace().count() == 1 {
        txt
    } else {
        String::new()
    }
}

/// 当前容量（MB）：真实 sysfs 回读为字节数，离线假节点可能保留 `16384M` 文本。
pub fn current_mb(root: &Path) -> i64 {
    let Some(s) = read_trimmed(&root.join("disksize")) else {
        return 0;
    };
    if let Some(m) = s.strip_suffix('M') {
        return m.parse::<i64>().unwrap_or(0);
    }
    s.parse::<i64>().unwrap_or(0) / MIB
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

/// V3.3.0 4G（A05）：当前启动会话 `boot_id`（缺失时回落 `noboot`）。
pub fn boot_id(env: &SysEnv) -> String {
    read_trimmed(&env.boot_id_file)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "noboot".to_string())
}

/// V3.3.0 4G（A05）：写入真实接管凭证（boot_id + 实写 algo/size + 改前原值 + 实写后回读值）。
pub fn write_managed_marker(
    env: &SysEnv,
    root: &Path,
    algo: &str,
    size_mb: i64,
    old_mb: i64,
    old_algo: &str,
) {
    let body = format!(
        "boot_id={}\nalgo={}\nsize_mb={}\nold_mb={}\nold_algo={}\ncur_mb={}\ncur_algo={}\n",
        boot_id(env),
        algo,
        size_mb,
        old_mb,
        old_algo,
        current_mb(root),
        current_algo_name(root)
    );
    let _ = write_atomic(&managed_marker(env), &body, 0o644, false);
}

/// V3.3.0 4G（A05）：归属核验——boot_id 一致且当前算法/容量仍与本模块实写记录匹配。
pub fn managed_owned(env: &SysEnv, root: &Path) -> bool {
    let Some(txt) = read_full(&managed_marker(env)) else {
        return false;
    };
    let get = |key: &str| -> Option<String> {
        txt.lines().find_map(|l| {
            l.split_once('=')
                .filter(|(k, _)| k.trim() == key)
                .map(|(_, v)| v.trim().to_string())
        })
    };
    let (Some(b), Some(cur_mb), Some(cur_algo)) = (
        get("boot_id"),
        get("cur_mb").and_then(|v| v.parse::<i64>().ok()),
        get("cur_algo"),
    ) else {
        return false;
    };
    b == boot_id(env) && current_mb(root) == cur_mb && current_algo_name(root) == cur_algo
}

/// V3.3.0 4G（A06）：apply 可注入执行器（便于离线单测失败与回滚路径）。
pub(crate) trait ZramOps {
    fn swap_active(&self) -> bool;
    fn run(&self, cmd: &str, arg: &str) -> bool;
    fn write(&self, path: &Path, content: &str) -> bool;
}

pub(crate) struct RealZramOps;

impl ZramOps for RealZramOps {
    fn swap_active(&self) -> bool {
        swap_active()
    }
    fn run(&self, cmd: &str, arg: &str) -> bool {
        run_cmd(cmd, arg)
    }
    fn write(&self, path: &Path, content: &str) -> bool {
        fs::write(path, content).is_ok()
    }
}

/// 按配置应用 zram0。返回 0=成功/已匹配 1=参数无效 2=内核不支持 3=算法写入失败
/// 4=容量写入失败 5=mkswap 失败 6=swapon 失败 7=让渡 8=回滚失败 9=swapoff 失败。
pub fn apply(env: &SysEnv, cfg: &Config, root: &Path, dev: &Path) -> i32 {
    apply_with(env, cfg, root, dev, &RealZramOps)
}

pub(crate) fn apply_with(
    env: &SysEnv,
    cfg: &Config,
    root: &Path,
    dev: &Path,
    ops: &dyn ZramOps,
) -> i32 {
    if cfg.zram_enable != 1 {
        return 0;
    }
    if !supported(root) {
        return 2;
    }
    if !(512..=32768).contains(&cfg.zram_size_mb) {
        return 1;
    }
    let avail = available_algos(root);
    let Some(algo) = resolve_algo(&cfg.zram_algo, &avail) else {
        return 3;
    };
    let cur_mb = current_mb(root);
    let cur_algo = current_algo_name(root);
    let swap_ok = if env.dry_run { false } else { ops.swap_active() };
    if cur_mb == cfg.zram_size_mb && cur_algo == algo && swap_ok {
        // V3.3.0 4F（A05）：初始即匹配的既有 swap 不声明为本模块托管，卸载时不越界 reset。
        return 0;
    }
    let (old_mb, old_algo, was_swap) = (cur_mb, cur_algo, swap_ok);
    let dev_str = dev.to_string_lossy().to_string();
    if !env.dry_run && was_swap {
        // V3.3.0 4G（A06）：已挂载态 swapoff 失败立即中止，绝不继续写 reset。
        if !ops.run("swapoff", &dev_str) {
            return APPLY_RC_SWAPOFF_FAILED;
        }
        let _ = ops.run("swapoff", "/dev/block/zram0");
    }
    let fail = |rc: i32| -> i32 {
        // V3.3.0 4G（A06）：一旦执行过 swapoff/reset，任何失败分支都必须统一回滚并回读核验。
        if rollback_zram_verified(root, dev, old_mb, &old_algo, was_swap, ops) {
            rc
        } else {
            let _ = fs::remove_file(managed_marker(env));
            APPLY_RC_ROLLBACK_FAILED
        }
    };
    if root.join("reset").exists() {
        let _ = ops.write(&root.join("reset"), "1");
    }
    if root.join("mem_limit").exists() {
        let _ = ops.write(&root.join("mem_limit"), "0");
    }
    if !root.join("comp_algorithm").exists() {
        return fail(3);
    }
    if !ops.write(&root.join("comp_algorithm"), &algo) {
        return fail(3);
    }
    if !ops.write(&root.join("disksize"), &disksize_value(cfg.zram_size_mb)) {
        return fail(4);
    }
    if !env.dry_run {
        if !ops.run("mkswap", &dev_str) {
            return fail(5);
        }
        if !ops.run("swapon", &dev_str) {
            return fail(6);
        }
        // 成功应用也必须回读确认 swap 已真实上线。
        if !ops.swap_active() {
            return fail(6);
        }
        let _ = Command::new(find_cmd("stop")).arg("lmkd").output();
        let _ = Command::new(find_cmd("start")).arg("lmkd").output();
    }
    write_managed_marker(env, root, &algo, cfg.zram_size_mb, old_mb, &old_algo);
    0
}

/// V3.3.0 4G（A06）：按旧容量/旧算法回滚并回读核验 `swap_active`、算法与容量。
/// 无旧态可回滚时返回 true；回滚动作或核验失败返回 false。
pub(crate) fn rollback_zram_verified(
    root: &Path,
    dev: &Path,
    old_mb: i64,
    old_algo: &str,
    was_swap: bool,
    ops: &dyn ZramOps,
) -> bool {
    if !was_swap || old_mb <= 0 || old_algo.is_empty() {
        return true;
    }
    if root.join("reset").exists() {
        let _ = ops.write(&root.join("reset"), "1");
    }
    let _ = ops.write(&root.join("comp_algorithm"), old_algo);
    let _ = ops.write(&root.join("disksize"), &disksize_value(old_mb));
    let dev_s = dev.to_string_lossy().to_string();
    if !(ops.run("mkswap", &dev_s) && ops.run("swapon", &dev_s)) {
        return false;
    }
    let verified =
        ops.swap_active() && current_algo_name(root) == old_algo && current_mb(root) == old_mb;
    if verified {
        let _ = Command::new(find_cmd("stop")).arg("lmkd").output();
        let _ = Command::new(find_cmd("start")).arg("lmkd").output();
    }
    verified
}

/// 兼容旧单测签名的 best-effort 回滚包装。
#[cfg(test)]
pub(crate) fn rollback_zram(root: &Path, dev: &Path, old_mb: i64, old_algo: &str, was_swap: bool) {
    let _ = rollback_zram_verified(root, dev, old_mb, old_algo, was_swap, &RealZramOps);
}

/// 卸载时安全重置 zram0 并清理托管标记。
/// V3.3.0 4G（A05）：仅本模块真实接管（boot_id 与实写 algo/size 均匹配）才重置，
/// 陈旧/被外部接手的标记只清理标记本身，绝不越界 reset 对方状态。
pub fn reset(env: &SysEnv, root: &Path, dev: &Path) -> i32 {
    if !managed_owned(env, root) {
        let _ = fs::remove_file(managed_marker(env));
        return 0;
    }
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
/// V3.3.0 4G（A06）：回滚后仍无法确认旧 swap 恢复上线。
pub const APPLY_RC_ROLLBACK_FAILED: i32 = 8;
/// V3.3.0 4G（A06）：已挂载态 `swapoff` 失败，立即中止。
pub const APPLY_RC_SWAPOFF_FAILED: i32 = 9;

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

/// V3.3.0 4G（B05）：让渡来源（正交定义：`module_active` × `builtin_preinit_enabled` × `sddc_present`）。
/// 真机上外部模块生效时 `sddc_stat` 必然同时存在，仍归 `"external"`；
/// `"both"` 仅表示外部模块与本模块内置 preinit 二者共存。
pub fn lz4kds_defer_source(status: &Lz4kdsStatus) -> &'static str {
    match (
        status.module_active,
        status.builtin_preinit_enabled,
        status.sddc_present,
    ) {
        (true, true, _) => "both",
        (true, false, _) => "external",
        (false, true, _) => "builtin",
        (false, false, true) => "sddc",
        (false, false, false) => "none",
    }
}

/// V3.3.0 4G（B05）：冲突种类 `none | external | sddc | both`（内置 preinit 属本模块托管不算冲突）。
pub fn lz4kds_conflict_kind(status: &Lz4kdsStatus, cfg_zram_enable: u8) -> &'static str {
    if cfg_zram_enable != 1 {
        return "none";
    }
    match lz4kds_defer_source(status) {
        "builtin" | "none" => "none",
        other => other,
    }
}

/// 冲突判定：开启工具箱 ZRAM 且存在外部模块 / 未知 SDDC 接管痕迹（内置 preinit 不算冲突）。
pub fn lz4kds_conflict(status: &Lz4kdsStatus, cfg_zram_enable: u8) -> bool {
    lz4kds_conflict_kind(status, cfg_zram_enable) != "none"
}

/// 可注入模块目录与自身模块目录的让渡应用（开机与 `webui set_conf` 使用）。
/// V3.3.0 4G（B05/纠偏 1）：`builtin | external | sddc | both` 四态统一返回 7 让渡。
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
    if lz4kds_defer_source(&status) != "none" {
        return APPLY_RC_DEFERRED_LZ4KDS;
    }
    apply(env, cfg, root, dev)
}

/// 默认路径让渡应用。
pub fn apply_guarded(env: &SysEnv, cfg: &Config, root: &Path, dev: &Path) -> i32 {
    apply_guarded_at(env, cfg, root, dev, Path::new(MODULES_DIR), &env.mod_dir)
}
