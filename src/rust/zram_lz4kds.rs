// SPDX-License-Identifier: GPL-2.0-only
// 内置 LZ4KDS（LZ4KD + SDDC）ZRAM 零侵入按需 preinit 侧载引擎。
//
// 设计红线：
//   - 默认关闭，模块 ZIP 根目录绝不包含 preinit/；
//   - 启用前必须通过 6 项软门禁（Fail-Closed）；
//   - 关闭/卸载清理 $MODDIR/preinit/ 与 /metadata/{vold,watchdog,}/ksu/preinit/menghua_ace5pro；
//   - 仅保留 $MODDIR/lib/zram/oplus_bsp_hybridswap_zram.ko 资产，便于随时重开；
//   - 全部路径可注入，离线单测不触碰真实 /metadata、/data。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::sys::{find_cmd, read_trimmed, SysEnv};
use crate::zram::Lz4kdsStatus;

pub const PREINIT_DIR: &str = "preinit";
pub const PREINIT_CONF: &str = "preinit.conf";
pub const PREINIT_KO: &str = "oplus_bsp_hybridswap_zram.ko";
pub const KO_ASSET_REL: &str = "lib/zram/oplus_bsp_hybridswap_zram.ko";
pub const STOCK_ZSMALLOC: &str = "/vendor_dlkm/lib/modules/oplus_bsp_zsmalloc.ko";
pub const KSU_DIR: &str = "/data/adb/ksu";
pub const KSUD_PATH: &str = "/data/adb/ksu/bin/ksud";
pub const MOD_SYS_DIR: &str = "/sys/module/oplus_bsp_hybridswap_zram";
pub const METADATA_DIR: &str = "/metadata";
pub const METADATA_MIN_KB: u64 = 10240;
pub const VALID_ALGOS: &[&str] = &[
    "lz4kds", "lz4kd", "lz4", "zstd", "lzo", "lzo-rle", "lz4hc", "842", "lz4k", "zstdn",
    "zstdn_o", "off",
];
pub const METADATA_PREINIT_ROOTS: &[&str] = &[
    "/metadata/vold/ksu/preinit/menghua_ace5pro",
    "/metadata/watchdog/ksu/preinit/menghua_ace5pro",
    "/metadata/ksu/preinit/menghua_ace5pro",
];
pub const DOWNSTREAM_MODULES: &[&str] = &[
    "oplus_bsp_zram_opt",
    "oplus_exit_mm_optimize",
    "oplus_bsp_fg_protect",
];

// ---------------------------------------------------------------------------
// 6 项软门禁
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PreinitGateContext {
    pub ksu_dir_exists: bool,
    pub ksud_executable: bool,
    pub late_load: bool,
    pub arch: String,
    pub page_size: u64,
    pub kernel_release: String,
    pub vendor_zsmalloc_exists: bool,
    pub ko_asset_exists: bool,
    pub metadata_avail_kb: Option<u64>,
    pub external_module_id: Option<String>,
}

/// 6 项软门禁纯判定（Fail-Closed）。返回错误码供 WebUI 展示。
pub fn check_preinit_gate(ctx: &PreinitGateContext) -> Result<(), String> {
    if !ctx.ksu_dir_exists || !ctx.ksud_executable {
        return Err("not_ksu".to_string());
    }
    if ctx.late_load {
        return Err("ksu_late_load".to_string());
    }
    if ctx.arch != "aarch64" && ctx.arch != "arm64" {
        return Err("bad_arch".to_string());
    }
    if ctx.page_size != 4096 {
        return Err("bad_pagesize".to_string());
    }
    if !ctx.kernel_release.starts_with("6.6.118-android15-8-") {
        return Err("kmi_mismatch".to_string());
    }
    if !ctx.vendor_zsmalloc_exists {
        return Err("vendor_zsmalloc_missing".to_string());
    }
    if !ctx.ko_asset_exists {
        return Err("ko_asset_missing".to_string());
    }
    match ctx.metadata_avail_kb {
        Some(kb) if kb >= METADATA_MIN_KB => {}
        _ => return Err("metadata_low_space".to_string()),
    }
    if let Some(id) = &ctx.external_module_id {
        return Err(format!("external_conflict:{}", id));
    }
    Ok(())
}

/// 内置 preinit 待重启判定（双向：开启未生效 / 刚关闭但内核仍驻留）。
pub fn builtin_reboot_pending(
    builtin_preinit_enabled: bool,
    builtin_active: bool,
    module_active: bool,
    sddc_present: bool,
    algo_present: bool,
) -> bool {
    (builtin_preinit_enabled && !builtin_active)
        || (!builtin_preinit_enabled
            && !module_active
            && (sddc_present || algo_present))
}

fn is_executable_file(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        match fs::metadata(path) {
            Ok(m) => m.is_file() && (m.permissions().mode() & 0o111) != 0,
            Err(_) => false,
        }
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

#[cfg(target_os = "linux")]
fn native_u64(b: &[u8]) -> u64 {
    let mut arr = [0u8; 8];
    arr.copy_from_slice(&b[..8]);
    u64::from_ne_bytes(arr)
}

/// 读取当前进程页大小（/proc/self/auxv 的 AT_PAGESZ=6），失败返回 0（门禁拒绝）。
#[cfg(target_os = "linux")]
pub fn detect_page_size() -> u64 {
    if let Ok(bytes) = fs::read("/proc/self/auxv") {
        for chunk in bytes.chunks_exact(16) {
            let kind = native_u64(&chunk[..8]);
            if kind == 0 {
                break;
            }
            if kind == 6 {
                return native_u64(&chunk[8..]);
            }
        }
    }
    0
}

#[cfg(not(target_os = "linux"))]
pub fn detect_page_size() -> u64 {
    0
}

/// 解析 `df -k <dir>` 输出第 2 行第 4 列（可用 1K 块数）。
pub fn parse_df_avail_kb(text: &str) -> Option<u64> {
    let line = text.lines().nth(1)?;
    let col = line.split_whitespace().nth(3)?;
    col.parse::<u64>().ok()
}

/// 使用 `df -k /metadata` 查询剩余空间（严禁手写 statvfs 结构体）。
pub fn metadata_avail_kb(path: &Path) -> Option<u64> {
    let out = Command::new(find_cmd("df"))
        .arg("-k")
        .arg(path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_df_avail_kb(&String::from_utf8_lossy(&out.stdout))
}

/// 实机采集门禁上下文；单测环境或前置条件不满足时不 fork df。
pub fn collect_gate_context(env: &SysEnv, status: &Lz4kdsStatus) -> PreinitGateContext {
    let ksu_dir_exists = Path::new(KSU_DIR).is_dir();
    let ksud_executable = is_executable_file(Path::new(KSUD_PATH));
    let late_load = std::env::var("KSU_LATE_LOAD")
        .map(|v| v == "1")
        .unwrap_or(false)
        || std::env::var("KSU_RUNTIME_MODE")
            .map(|v| v == "late-load")
            .unwrap_or(false);
    let ko_asset_exists = env.mod_dir.join(KO_ASSET_REL).is_file();
    let metadata_avail_kb = if !cfg!(test) && ksu_dir_exists && ko_asset_exists {
        metadata_avail_kb(Path::new(METADATA_DIR))
    } else {
        None
    };
    PreinitGateContext {
        ksu_dir_exists,
        ksud_executable,
        late_load,
        arch: std::env::consts::ARCH.to_string(),
        page_size: detect_page_size(),
        kernel_release: read_trimmed(Path::new("/proc/sys/kernel/osrelease")).unwrap_or_default(),
        vendor_zsmalloc_exists: Path::new(STOCK_ZSMALLOC).is_file(),
        ko_asset_exists,
        metadata_avail_kb,
        external_module_id: status.external_module_id.clone(),
    }
}

// ---------------------------------------------------------------------------
// 1:1 物理运存默认对齐
// ---------------------------------------------------------------------------

/// 按 `/proc/meminfo` 的 `MemTotal` 对齐 1:1 运存；低内存返回 0（沿用原厂）。
pub fn default_size_mb_from_meminfo(meminfo_text: &str) -> i64 {
    for raw in meminfo_text.lines() {
        let line = raw.trim_start();
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            let kb = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(0);
            if kb > 20_971_520 {
                return 24576;
            }
            if kb > 13_631_488 {
                return 16384;
            }
            if kb > 9_437_184 {
                return 12288;
            }
            if kb > 6_291_456 {
                return 8192;
            }
            return 0;
        }
    }
    0
}

// ---------------------------------------------------------------------------
// preinit.conf 读写与算法白名单校验
// ---------------------------------------------------------------------------

pub fn valid_algo(algo: &str) -> bool {
    VALID_ALGOS.contains(&algo)
}

pub fn valid_size_mb(size_mb: i64) -> bool {
    size_mb == 0 || (512..=65536).contains(&size_mb)
}

/// 固定格式生成 preinit.conf；`size_mb == 0` 时省略 `zram_size_mb=` 参数。
pub fn render_preinit_conf(size_mb: i64, algo: &str) -> Option<String> {
    if !valid_size_mb(size_mb) || !valid_algo(algo) {
        return None;
    }
    let mut out = String::new();
    out.push_str("# SPDX-License-Identifier: GPL-2.0-only\n");
    out.push_str("# Managed by menghua_ace5pro (reuse stock zsmalloc, Fail-Closed fallback to vendor.modprobe)\n");
    out.push_str("insmod /vendor_dlkm/lib/modules/oplus_bsp_zsmalloc.ko\n");
    if size_mb == 0 {
        out.push_str(&format!(
            "insmod oplus_bsp_hybridswap_zram.ko zram_algo={}\n",
            algo
        ));
    } else {
        out.push_str(&format!(
            "insmod oplus_bsp_hybridswap_zram.ko zram_size_mb={} zram_algo={}\n",
            size_mb, algo
        ));
    }
    Some(out)
}

/// 解析 preinit.conf；仅接受白名单算法与合法容量，任何注入/非法参数返回 None。
pub fn parse_preinit_conf(text: &str) -> Option<(i64, String)> {
    let mut size: i64 = 0;
    let mut algo: Option<String> = None;
    let mut found = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut toks = line.split_whitespace();
        if toks.next() != Some("insmod") {
            return None;
        }
        let target = toks.next()?;
        if target == STOCK_ZSMALLOC {
            if toks.next().is_some() {
                return None;
            }
            continue;
        }
        if target != PREINIT_KO {
            return None;
        }
        found = true;
        for tok in toks {
            if let Some(v) = tok.strip_prefix("zram_size_mb=") {
                if v.is_empty() || !v.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                size = v.parse::<i64>().ok()?;
            } else {
                let v = tok.strip_prefix("zram_algo=")?;
                if !valid_algo(v) {
                    return None;
                }
                algo = Some(v.to_string());
            }
        }
    }
    if !found {
        return None;
    }
    let algo = algo?;
    if !valid_size_mb(size) {
        return None;
    }
    Some((size, algo))
}

// ---------------------------------------------------------------------------
// 启用 / 关闭 / 清理
// ---------------------------------------------------------------------------

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(path)
        .map_err(|_| "chmod_failed".to_string())?
        .permissions();
    perms.set_mode(mode);
    fs::set_permissions(path, perms).map_err(|_| "chmod_failed".to_string())
}

#[cfg(not(unix))]
fn set_mode(_path: &Path, _mode: u32) -> Result<(), String> {
    Ok(())
}

fn chown_root(path: &Path) {
    if cfg!(test) {
        return;
    }
    #[cfg(unix)]
    {
        let _ = std::os::unix::fs::chown(path, Some(0), Some(0));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

fn run_ksud_refresh(ksud: &Path) {
    if cfg!(test) {
        return;
    }
    let _ = Command::new(ksud).args(["initrc", "refresh"]).output();
}

fn write_conf_atomic(dir: &Path, conf: &str) -> Result<(), String> {
    let conf_path = dir.join(PREINIT_CONF);
    let tmp = dir.join(format!("{}.tmp", PREINIT_CONF));
    fs::write(&tmp, conf).map_err(|_| "conf_write_failed".to_string())?;
    set_mode(&tmp, 0o644)?;
    if fs::rename(&tmp, &conf_path).is_err() {
        let _ = fs::remove_file(&tmp);
        return Err("conf_write_failed".to_string());
    }
    Ok(())
}

/// 启用内置 preinit（实机采集门禁上下文）。
pub fn enable_builtin_preinit(env: &SysEnv, size_mb: i64, algo: &str) -> Result<(), String> {
    let status = crate::zram::detect_lz4kds(env);
    let gate = collect_gate_context(env, &status);
    enable_builtin_preinit_with(env, &gate, size_mb, algo)
}

/// 启用内置 preinit（门禁上下文可注入，离线单测）。
pub fn enable_builtin_preinit_with(
    env: &SysEnv,
    gate: &PreinitGateContext,
    size_mb: i64,
    algo: &str,
) -> Result<(), String> {
    let conf = render_preinit_conf(size_mb, algo).ok_or_else(|| "invalid_arg".to_string())?;
    check_preinit_gate(gate)?;
    let preinit_dir = env.mod_dir.join(PREINIT_DIR);
    let ko_src = env.mod_dir.join(KO_ASSET_REL);
    fs::create_dir_all(&preinit_dir).map_err(|_| "preinit_dir_failed".to_string())?;
    set_mode(&preinit_dir, 0o755)?;
    let ko_dst = preinit_dir.join(PREINIT_KO);
    fs::copy(&ko_src, &ko_dst).map_err(|_| "ko_copy_failed".to_string())?;
    set_mode(&ko_dst, 0o644)?;
    write_conf_atomic(&preinit_dir, &conf)?;
    chown_root(&preinit_dir);
    chown_root(&ko_dst);
    chown_root(&preinit_dir.join(PREINIT_CONF));
    if !cfg!(test) && !env.dry_run {
        run_ksud_refresh(Path::new(KSUD_PATH));
    }
    Ok(())
}

/// 热同步 preinit.conf（Fail-Closed：先校验白名单，非法则拒绝覆写）。
pub fn sync_preinit_conf(env: &SysEnv, size_mb: i64, algo: &str) -> bool {
    let Some(conf) = render_preinit_conf(size_mb, algo) else {
        return false;
    };
    let preinit_dir = env.mod_dir.join(PREINIT_DIR);
    if !preinit_dir.join(PREINIT_CONF).is_file() {
        return false;
    }
    if write_conf_atomic(&preinit_dir, &conf).is_err() {
        return false;
    }
    chown_root(&preinit_dir.join(PREINIT_CONF));
    if !cfg!(test) && !env.dry_run {
        run_ksud_refresh(Path::new(KSUD_PATH));
    }
    true
}

/// 清理指定 preinit 目录与 metadata 根（路径全部可注入）。
pub fn cleanup_at(
    preinit_dir: &Path,
    metadata_roots: &[PathBuf],
    ksud: &Path,
    run_external: bool,
) -> Result<(), String> {
    if preinit_dir.exists() {
        fs::remove_dir_all(preinit_dir).map_err(|_| "preinit_remove_failed".to_string())?;
    }
    for root in metadata_roots {
        if root.exists() {
            let _ = fs::remove_dir_all(root);
        }
    }
    if run_external {
        run_ksud_refresh(ksud);
    }
    Ok(())
}

/// 关闭内置 preinit：删除 `$MODDIR/preinit/` 与 3 个 metadata 路径，保留 `lib/zram` KO 资产。
pub fn disable_builtin_preinit(env: &SysEnv) -> Result<(), String> {
    let live = !cfg!(test) && !env.dry_run;
    let roots: Vec<PathBuf> = if live {
        METADATA_PREINIT_ROOTS.iter().map(PathBuf::from).collect()
    } else {
        Vec::new()
    };
    cleanup_at(
        &env.mod_dir.join(PREINIT_DIR),
        &roots,
        Path::new(KSUD_PATH),
        live,
    )
}

/// 卸载清理入口（`service.rs::run_uninstall` 调用）。
pub fn cleanup_preinit_and_metadata(env: &SysEnv) -> Result<(), String> {
    disable_builtin_preinit(env)
}

// ---------------------------------------------------------------------------
// 运行态只读遥测解析
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ZramMmStat {
    pub orig_data_size: u64,
    pub compr_data_size: u64,
    pub mem_used_total: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SddcStat {
    pub enabled: u64,
    pub aliases: u64,
    pub deltas: u64,
    pub saved_bytes: u64,
    pub saved_bytes_total: u64,
    pub conversion_failures: u64,
    pub decode_failures: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModuleParams {
    pub selftest_codec: Option<String>,
    pub selftest_io: Option<String>,
    pub lz4kds_nodegrade: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DownstreamHolders {
    pub holders: Vec<String>,
    pub downstream_ok: bool,
}

/// 解析 `/sys/block/zram0/mm_stat` 前 3 列。
pub fn parse_mm_stat(text: &str) -> Option<ZramMmStat> {
    let mut it = text.split_whitespace();
    let orig_data_size = it.next()?.parse::<u64>().ok()?;
    let compr_data_size = it.next()?.parse::<u64>().ok()?;
    let mem_used_total = it.next()?.parse::<u64>().ok()?;
    Some(ZramMmStat {
        orig_data_size,
        compr_data_size,
        mem_used_total,
    })
}

/// 解析 `/sys/block/zram0/sddc_stat`（18 行 `key: value`），提取核心字段。
pub fn parse_sddc_stat(text: &str) -> Option<SddcStat> {
    let mut stat = SddcStat::default();
    let mut seen_known = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let (k, v) = line.split_once(':')?;
        let val = v.trim().parse::<u64>().ok()?;
        match k.trim() {
            "enabled" => {
                stat.enabled = val;
                seen_known = true;
            }
            "aliases" => {
                stat.aliases = val;
                seen_known = true;
            }
            "deltas" => {
                stat.deltas = val;
                seen_known = true;
            }
            "saved_bytes" => {
                stat.saved_bytes = val;
                seen_known = true;
            }
            "saved_bytes_total" => {
                stat.saved_bytes_total = val;
                seen_known = true;
            }
            "conversion_failures" => {
                stat.conversion_failures = val;
                seen_known = true;
            }
            "decode_failures" => {
                stat.decode_failures = val;
                seen_known = true;
            }
            _ => {}
        }
    }
    if seen_known {
        Some(stat)
    } else {
        None
    }
}

/// 读取模块参数 `selftest_codec` / `selftest_io` / `lz4kds_nodegrade`。
pub fn read_module_params(mod_sys_dir: &Path) -> ModuleParams {
    let params = mod_sys_dir.join("parameters");
    ModuleParams {
        selftest_codec: read_trimmed(&params.join("selftest_codec")).filter(|s| !s.is_empty()),
        selftest_io: read_trimmed(&params.join("selftest_io")).filter(|s| !s.is_empty()),
        lz4kds_nodegrade: read_trimmed(&params.join("lz4kds_nodegrade"))
            .filter(|s| !s.is_empty()),
    }
}

/// 读取 `holders/` 目录项排序列表，判定下游 3 模块是否全部挂载。
pub fn read_downstream_holders(mod_sys_dir: &Path) -> DownstreamHolders {
    let mut holders = Vec::new();
    if let Ok(rd) = fs::read_dir(mod_sys_dir.join("holders")) {
        for entry in rd.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                holders.push(name.to_string());
            }
        }
    }
    holders.sort();
    let downstream_ok = DOWNSTREAM_MODULES
        .iter()
        .all(|m| holders.iter().any(|h| h == m));
    DownstreamHolders {
        holders,
        downstream_ok,
    }
}
