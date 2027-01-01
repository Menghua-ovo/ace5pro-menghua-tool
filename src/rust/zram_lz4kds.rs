// SPDX-License-Identifier: GPL-2.0-only
// 内置 LZ4KDS（LZ4KD + SDDC）ZRAM 零侵入按需 preinit 侧载引擎。
//
// 设计红线：
//   - 默认关闭，模块 ZIP 根目录绝不包含 preinit/；
//   - 启用前必须通过软门禁（Fail-Closed，含本机下游导出 CRC 的 KO 变体路由）；
//   - 关闭/卸载清理 $MODDIR/preinit/ 与 /metadata/{vold,watchdog,}/ksu/preinit/menghua_tempo
//     以及跨 ID 升级遗留的旧名 menghua_ace5pro（零孤儿残留）；
//   - 仅保留 $MODDIR/lib/zram/ 下的 C17/C16 KO 资产（旧单文件仅作 C17 兼容回退），便于随时重开；
//   - 全部路径可注入，离线单测不触碰真实 /metadata、/data。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::sys::{find_cmd, read_trimmed, SysEnv};
use crate::zram::Lz4kdsStatus;

pub const PREINIT_DIR: &str = "preinit";
pub const PREINIT_CONF: &str = "preinit.conf";
pub const PREINIT_KO: &str = "oplus_bsp_hybridswap_zram.ko";
/// 旧版单文件资产：仅作为 C17 的兼容回退（老版本模块未重新打包时）。
pub const KO_ASSET_REL: &str = "lib/zram/oplus_bsp_hybridswap_zram.ko";
pub const KO_ASSET_C17_REL: &str = "lib/zram/oplus_bsp_hybridswap_zram_c17.ko";
pub const KO_ASSET_C16_REL: &str = "lib/zram/oplus_bsp_hybridswap_zram_c16.ko";
pub const VENDOR_MODULES_DIR: &str = "/vendor_dlkm/lib/modules";
pub const STOCK_HYBRIDSWAP_KO: &str = "oplus_bsp_hybridswap_zram.ko";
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
    "/metadata/vold/ksu/preinit/menghua_tempo",
    "/metadata/watchdog/ksu/preinit/menghua_tempo",
    "/metadata/ksu/preinit/menghua_tempo",
];
/// V3.4.0：跨 ID 升级前遗留的旧名 preinit 元数据，关闭/卸载时必须一并清理。
pub const LEGACY_METADATA_PREINIT_ROOTS: &[&str] = &[
    "/metadata/vold/ksu/preinit/menghua_ace5pro",
    "/metadata/watchdog/ksu/preinit/menghua_ace5pro",
    "/metadata/ksu/preinit/menghua_ace5pro",
];
pub const DOWNSTREAM_MODULES: &[&str] = &[
    "oplus_bsp_zram_opt",
    "oplus_exit_mm_optimize",
    "oplus_bsp_fg_protect",
];
/// 三代一致的下游公共导出 CRC（`EXPORT_SYMBOL_GPL`）。
pub const CRC_FREE_ZRAM_IS_OK: u64 = 0x6707_077b;
/// 三代一致的上游 `oplus_bsp_zsmalloc.ko` 核心导出符号 CRC（ColorOS 15/16/16.0.10.500/17 通用）。
pub const ZSMALLOC_REQUIRED_EXPORT_CRCS: [(&str, u32); 4] = [
    ("zs_create_pool_oplus", 0x080b_16e8),
    ("zs_malloc_oplus", 0x236f_a0ce),
    ("zs_free_oplus", 0xbb05_eff9),
    ("zs_map_object_oplus", 0xa216_982b),
];
/// (符号, C17/6.6.118 CRC, C16/6.6.89 CRC)
pub const MEMCG_EXPORT_CRCS: [(&str, u32, u32); 4] = [
    ("get_mem_cgroup_app_name", 0x624f_07cb, 0x1d4a_9ccd),
    ("get_mem_cgroup_app_uid", 0xd4be_919d, 0xf866_e752),
    ("get_next_memcg", 0x5479_186f, 0xcd83_0fec),
    ("get_next_memcg_break", 0x3456_ab52, 0x0442_00e2),
];
/// 探测变体时优先读取的下游模块（C16/C17 存在，C15 不存在）。
pub const PROBE_DOWNSTREAM_MODULES: [&str; 2] = ["oplus_exit_mm_optimize", "oplus_bsp_fg_protect"];
pub const ZRAM_OPT_MODULE: &str = "oplus_bsp_zram_opt";
/// V3.3.0 4G（B07）：侧载刷新待完成标记（`ksud initrc refresh` 成功核验后才删除）。
pub const REFRESH_PENDING_FILE: &str = ".lz4kds_refresh_pending";

pub fn refresh_pending_path(env: &SysEnv) -> PathBuf {
    env.log_dir.join(REFRESH_PENDING_FILE)
}

/// 内置 KO 变体：C17 = ColorOS 17（6.6.118 导出 CRC 集），C16 = ColorOS 15/16（6.6.89 导出 CRC 集）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KoVariant {
    C17,
    C16,
}

impl KoVariant {
    pub fn asset_rel(self) -> &'static str {
        match self {
            KoVariant::C17 => KO_ASSET_C17_REL,
            KoVariant::C16 => KO_ASSET_C16_REL,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            KoVariant::C17 => "c17",
            KoVariant::C16 => "c16",
        }
    }
}

/// 同分支 GKI 6.6 4K KMI：`6.6.<数字>-android15-8-*`（保留末尾 `-`）。
pub fn kmi_supported(release: &str) -> bool {
    let Some(rest) = release.strip_prefix("6.6.") else {
        return false;
    };
    let digits = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    digits > 0 && rest[digits..].starts_with("-android15-8-")
}

// ---------------------------------------------------------------------------
// 本机下游导出 CRC 自动路由（只读，Fail-Closed）
// ---------------------------------------------------------------------------

fn read_versions(path: &Path) -> Option<Vec<(String, u64)>> {
    let data = fs::read(path).ok()?;
    let elf = crate::ko_elf::Elf64::parse(&data).ok()?;
    elf.versions()
        .map(|v| v.into_iter().map(|(s, c)| (s.to_string(), c)).collect())
}

/// 同组 mem_cgroup 导出 CRC 必须一致；任一命中未知 CRC 或组内互相矛盾 → export_crc_mismatch。
fn classify_memcg(vs: &[(String, u64)]) -> Result<Option<KoVariant>, String> {
    let mut got: Option<KoVariant> = None;
    let mut saw_next = false;
    for (sym, c17, c16) in MEMCG_EXPORT_CRCS {
        let Some((_, crc)) = vs.iter().find(|(s, _)| s == sym) else {
            continue;
        };
        if sym == "get_next_memcg" {
            saw_next = true;
        }
        let v = if *crc == c17 as u64 {
            KoVariant::C17
        } else if *crc == c16 as u64 {
            KoVariant::C16
        } else {
            return Err("export_crc_mismatch".to_string());
        };
        match got {
            None => got = Some(v),
            Some(prev) if prev != v => return Err("export_crc_mismatch".to_string()),
            _ => {}
        }
    }
    if saw_next {
        Ok(got)
    } else {
        Ok(None)
    }
}

/// 按 Fail-Closed 优先级探测本机应选用的 KO 变体：
/// 1. 下游 exit_mm / fg_protect 的 __versions mem_cgroup CRC；
/// 2. 两类下游均不存在（C15）时核验 zram_opt 的 free_zram_is_ok；
/// 3. 兜底解析原厂 hybridswap KO 的 __kcrctab_gpl。
pub fn select_ko_variant_at(vendor_modules_dir: &Path) -> Result<KoVariant, String> {
    let mut probe_present = false;
    for m in PROBE_DOWNSTREAM_MODULES {
        let p = vendor_modules_dir.join(format!("{}.ko", m));
        if !p.is_file() {
            continue;
        }
        probe_present = true;
        if let Some(vs) = read_versions(&p) {
            if let Some(v) = classify_memcg(&vs)? {
                return Ok(v);
            }
        }
    }
    if !probe_present {
        let p = vendor_modules_dir.join(format!("{}.ko", ZRAM_OPT_MODULE));
        if p.is_file() {
            if let Some(vs) = read_versions(&p) {
                if let Some((_, crc)) = vs.iter().find(|(s, _)| s == "free_zram_is_ok") {
                    if *crc != CRC_FREE_ZRAM_IS_OK {
                        return Err("export_crc_mismatch".to_string());
                    }
                    return Ok(KoVariant::C16);
                }
            }
        }
    }
    if let Ok(data) = fs::read(vendor_modules_dir.join(STOCK_HYBRIDSWAP_KO)) {
        if let Ok(elf) = crate::ko_elf::Elf64::parse(&data) {
            for (sym, crc) in elf.export_crcs() {
                if sym == "get_next_memcg" {
                    return match crc {
                        0x5479_186f => Ok(KoVariant::C17),
                        0xcd83_0fec => Ok(KoVariant::C16),
                        _ => Err("export_crc_mismatch".to_string()),
                    };
                }
            }
        }
    }
    Err("export_crc_mismatch".to_string())
}

/// 选定变体对应的本机 KO 资产；C17 允许回退旧单文件，C16 只认 `_c16.ko`。
pub fn resolve_ko_asset(mod_dir: &Path, variant: KoVariant) -> Option<PathBuf> {
    let primary = mod_dir.join(variant.asset_rel());
    if primary.is_file() {
        return Some(primary);
    }
    if variant == KoVariant::C17 {
        let legacy = mod_dir.join(KO_ASSET_REL);
        if legacy.is_file() {
            return Some(legacy);
        }
    }
    None
}

/// 只读校验上游 `/vendor_dlkm/lib/modules/oplus_bsp_zsmalloc.ko` 的稳定核心 `_oplus` 导出符号 CRC。
/// 解耦 `zs_lookup_class_index*` 后，只需确保共用核心 `_oplus` 符号与基线一致，即可通吃 6.6.89 与 6.6.118。
pub fn verify_zsmalloc_exports_at(zsmalloc_ko: &Path) -> Result<(), &'static str> {
    if !zsmalloc_ko.is_file() {
        return Err("vendor_zsmalloc_missing");
    }
    let data = fs::read(zsmalloc_ko).map_err(|_| "export_crc_mismatch")?;
    let elf = crate::ko_elf::Elf64::parse(&data).map_err(|_| "export_crc_mismatch")?;
    let exports = elf.export_crcs();
    for (sym, expected_crc) in ZSMALLOC_REQUIRED_EXPORT_CRCS {
        let matched = exports
            .iter()
            .any(|(s, crc)| *s == sym && *crc == expected_crc);
        if !matched {
            return Err("export_crc_mismatch");
        }
    }
    Ok(())
}

/// `menghua_core zram-ko-asset`：安装脚本用只读选包接口。
pub fn resolve_install_ko_rel(env: &SysEnv) -> Result<&'static str, String> {
    resolve_install_ko_rel_at(env, Path::new(VENDOR_MODULES_DIR))
}

pub fn resolve_install_ko_rel_at(
    env: &SysEnv,
    vendor_modules_dir: &Path,
) -> Result<&'static str, String> {
    let release = read_trimmed(&env.osrelease_file).unwrap_or_default();
    if !kmi_supported(&release) {
        return Err("kmi_mismatch".to_string());
    }
    verify_zsmalloc_exports_at(&vendor_modules_dir.join("oplus_bsp_zsmalloc.ko"))
        .map_err(|e| e.to_string())?;
    let variant = select_ko_variant_at(vendor_modules_dir)?;
    let primary = variant.asset_rel();
    if env.mod_dir.join(primary).is_file() {
        return Ok(primary);
    }
    if variant == KoVariant::C17 && env.mod_dir.join(KO_ASSET_REL).is_file() {
        return Ok(KO_ASSET_REL);
    }
    Err("ko_asset_missing".to_string())
}

/// 只读诊断：描述本机变体探测的命中 CRC / 缺失原因（供诊断包使用，不参与门禁决策）。
pub fn describe_ko_variant_probe(vendor_modules_dir: &Path) -> String {
    let mut out = String::new();
    let mut probe_present = false;
    for m in PROBE_DOWNSTREAM_MODULES {
        let p = vendor_modules_dir.join(format!("{}.ko", m));
        if !p.is_file() {
            out.push_str(&format!("{}.ko: absent\n", m));
            continue;
        }
        probe_present = true;
        match read_versions(&p) {
            Some(vs) => {
                let mut any = false;
                for (sym, c17, c16) in MEMCG_EXPORT_CRCS {
                    if let Some((_, crc)) = vs.iter().find(|(s, _)| s == sym) {
                        any = true;
                        let tag = if *crc == c17 as u64 {
                            "c17"
                        } else if *crc == c16 as u64 {
                            "c16"
                        } else {
                            "unknown"
                        };
                        out.push_str(&format!(
                            "{}.ko: {}={:#010x} -> {}\n",
                            m, sym, crc, tag
                        ));
                    }
                }
                if !any {
                    out.push_str(&format!("{}.ko: no mem_cgroup version entries\n", m));
                }
            }
            None => out.push_str(&format!("{}.ko: unreadable or invalid ELF\n", m)),
        }
    }
    if !probe_present {
        let p = vendor_modules_dir.join(format!("{}.ko", ZRAM_OPT_MODULE));
        if p.is_file() {
            match read_versions(&p) {
                Some(vs) => match vs.iter().find(|(s, _)| s == "free_zram_is_ok") {
                    Some((_, crc)) => out.push_str(&format!(
                        "{}.ko: free_zram_is_ok={:#010x} (expect {:#010x})\n",
                        ZRAM_OPT_MODULE, crc, CRC_FREE_ZRAM_IS_OK
                    )),
                    None => out.push_str(&format!("{}.ko: free_zram_is_ok absent\n", ZRAM_OPT_MODULE)),
                },
                None => out.push_str(&format!(
                    "{}.ko: unreadable or invalid ELF\n",
                    ZRAM_OPT_MODULE
                )),
            }
        } else {
            out.push_str(&format!("{}.ko: absent\n", ZRAM_OPT_MODULE));
        }
    }
    let stock = vendor_modules_dir.join(STOCK_HYBRIDSWAP_KO);
    if stock.is_file() {
        match fs::read(&stock) {
            Ok(data) => match crate::ko_elf::Elf64::parse(&data) {
                Ok(elf) => {
                    let mut found = false;
                    for (sym, crc) in elf.export_crcs() {
                        if sym == "get_next_memcg" {
                            found = true;
                            out.push_str(&format!(
                                "stock {}: get_next_memcg={:#010x}\n",
                                STOCK_HYBRIDSWAP_KO, crc
                            ));
                        }
                    }
                    if !found {
                        out.push_str(&format!(
                            "stock {}: get_next_memcg absent\n",
                            STOCK_HYBRIDSWAP_KO
                        ));
                    }
                }
                Err(_) => out.push_str(&format!(
                    "stock {}: unreadable or invalid ELF\n",
                    STOCK_HYBRIDSWAP_KO
                )),
            },
            Err(_) => out.push_str(&format!("stock {}: read failed\n", STOCK_HYBRIDSWAP_KO)),
        }
    } else {
        out.push_str(&format!("stock {}: absent\n", STOCK_HYBRIDSWAP_KO));
    }
    match select_ko_variant_at(vendor_modules_dir) {
        Ok(v) => out.push_str(&format!("selected={}\n", v.label())),
        Err(code) => out.push_str(&format!("selected=error:{}\n", code)),
    }
    out
}

// ---------------------------------------------------------------------------
// 软门禁（Fail-Closed）
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PreinitGateContext {
    /// 本机机型（`get_device_model`）；非 PKR110 一律第 1 道门拒绝，杜绝跨机侧载内存 KO。
    pub device_model: String,
    pub ksu_dir_exists: bool,
    pub ksud_executable: bool,
    pub late_load: bool,
    pub arch: String,
    pub page_size: u64,
    pub kernel_release: String,
    pub vendor_zsmalloc_exists: bool,
    /// 上游 `oplus_bsp_zsmalloc.ko` 核心 `_oplus` 导出符号 CRC 与基线一致（Fail-Closed）。
    pub vendor_zsmalloc_exports_ok: bool,
    /// 本机下游导出 CRC 选定的 KO 变体；None = 无法确认（Fail-Closed）。
    pub ko_variant: Option<KoVariant>,
    pub ko_asset_exists: bool,
    pub metadata_avail_kb: Option<u64>,
    pub external_module_id: Option<String>,
}

/// 软门禁纯判定（Fail-Closed）。返回错误码供 WebUI 展示。
pub fn check_preinit_gate(ctx: &PreinitGateContext) -> Result<(), String> {
    // 第 1 道门：Ace 5 Pro（PKR110）专属内置 LZ4KDS 侧载，其余机型物理硬锁。
    if !crate::device::is_pkr110_model(&ctx.device_model) {
        return Err("unsupported_device_model".to_string());
    }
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
    if !kmi_supported(&ctx.kernel_release) {
        return Err("kmi_mismatch".to_string());
    }
    if !ctx.vendor_zsmalloc_exists {
        return Err("vendor_zsmalloc_missing".to_string());
    }
    if !ctx.vendor_zsmalloc_exports_ok {
        return Err("export_crc_mismatch".to_string());
    }
    if ctx.ko_variant.is_none() {
        return Err("export_crc_mismatch".to_string());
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
    let ko_variant = select_ko_variant_at(Path::new(VENDOR_MODULES_DIR)).ok();
    let ko_asset_exists = ko_variant
        .and_then(|v| resolve_ko_asset(&env.mod_dir, v))
        .is_some();
    let metadata_avail_kb = if !cfg!(test) && ksu_dir_exists && ko_asset_exists {
        metadata_avail_kb(Path::new(METADATA_DIR))
    } else {
        None
    };
    PreinitGateContext {
        device_model: crate::sys::get_device_model(env),
        ksu_dir_exists,
        ksud_executable,
        late_load,
        arch: std::env::consts::ARCH.to_string(),
        page_size: detect_page_size(),
        kernel_release: read_trimmed(&env.osrelease_file).unwrap_or_default(),
        vendor_zsmalloc_exists: Path::new(STOCK_ZSMALLOC).is_file(),
        vendor_zsmalloc_exports_ok: verify_zsmalloc_exports_at(Path::new(STOCK_ZSMALLOC)).is_ok(),
        ko_variant,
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

/// 是否为需要内置 LZ4KDS preinit 内核侧载的压缩算法（V3.2.0 3B 单开关算法驱动）。
pub fn is_lz4kds_algo(algo: &str) -> bool {
    matches!(algo, "lz4kds" | "lz4kd")
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PreinitSyncOutcome {
    pub synced: bool,
    pub action: &'static str, // "none" | "enabled" | "updated" | "disabled" | "blocked"
    pub reboot_required: bool,
    pub block_reason: Option<String>,
}

/// V3.2.0 3B 单开关算法驱动核心：
/// - `zram_enable == 1 && is_lz4kds_algo(algo)`：通过软门禁则自动启用或热同步 `preinit/`；
/// - `zram_enable == 0 || !is_lz4kds_algo(algo)`：若内置 `preinit/` 当前存在则自动清理并刷新 `ksud initrc`；
/// - 外部独立模块活跃时由门禁拒绝（Fail-Closed），绝不双加载。
pub fn sync_algo_driven_preinit_with(
    env: &SysEnv,
    gate: &PreinitGateContext,
    zram_enable: u8,
    zram_size_mb: i64,
    zram_algo: &str,
) -> PreinitSyncOutcome {
    sync_algo_driven_preinit_paths(
        env,
        gate,
        zram_enable,
        zram_size_mb,
        zram_algo,
        Path::new(KSUD_PATH),
        !cfg!(test) && !env.dry_run,
    )
}

/// V3.3.0 4G（B07）：可注入 `ksud` 路径的刷新版本（离线单测注入 mock 脚本，不改全局 PATH）。
pub fn sync_algo_driven_preinit_paths(
    env: &SysEnv,
    gate: &PreinitGateContext,
    zram_enable: u8,
    zram_size_mb: i64,
    zram_algo: &str,
    ksud: &Path,
    run_external: bool,
) -> PreinitSyncOutcome {
    let preinit_dir = env.mod_dir.join(PREINIT_DIR);
    let preinit_conf = preinit_dir.join(PREINIT_CONF);
    let had_preinit = preinit_conf.is_file() || preinit_dir.is_dir();

    if zram_enable == 1 && is_lz4kds_algo(zram_algo) {
        let size = if valid_size_mb(zram_size_mb) {
            zram_size_mb
        } else {
            0
        };
        if let Err(reason) = check_preinit_gate(gate) {
            return PreinitSyncOutcome {
                synced: false,
                action: "blocked",
                reboot_required: false,
                block_reason: Some(reason),
            };
        }
        if preinit_conf.is_file() {
            let old = fs::read_to_string(&preinit_conf)
                .ok()
                .and_then(|t| parse_preinit_conf(&t));
            let conf_same = old.as_ref().is_some_and(|(s, a)| *s == size && a == zram_algo);
            let ko_copied = match ensure_preinit_ko(env, gate) {
                Ok(copied) => copied,
                Err(reason) => {
                    return PreinitSyncOutcome {
                        synced: false,
                        action: "blocked",
                        reboot_required: false,
                        block_reason: Some(reason),
                    };
                }
            };
            if conf_same {
                // V3.3.0 4G（B07）：仅 `.ko` 变更或存在待刷新标记时都必须刷新 `ksud initrc` 并核验结果。
                let pending = refresh_pending_path(env).is_file();
                if !ko_copied && !pending {
                    return PreinitSyncOutcome {
                        synced: false,
                        action: "none",
                        reboot_required: false,
                        block_reason: None,
                    };
                }
                if run_external {
                    let _ = crate::sys::write_atomic(
                        &refresh_pending_path(env),
                        "refresh\n",
                        0o644,
                        false,
                    );
                    let ksud_ok = run_ksud_refresh_at(ksud);
                    if !ksud_ok {
                        return PreinitSyncOutcome {
                            synced: false,
                            action: "blocked",
                            reboot_required: false,
                            block_reason: Some("ksud_refresh_failed".to_string()),
                        };
                    }
                    let _ = fs::remove_file(refresh_pending_path(env));
                }
                return PreinitSyncOutcome {
                    synced: ko_copied || pending,
                    action: "updated",
                    reboot_required: ko_copied,
                    block_reason: None,
                };
            }
            return match sync_preinit_conf_paths(env, size, zram_algo, ksud, run_external) {
                Ok(()) => PreinitSyncOutcome {
                    synced: true,
                    action: "updated",
                    reboot_required: true,
                    block_reason: None,
                },
                Err(reason) => PreinitSyncOutcome {
                    synced: false,
                    action: "blocked",
                    reboot_required: false,
                    block_reason: Some(reason),
                },
            };
        }
        match enable_builtin_preinit_paths(env, gate, size, zram_algo, ksud, run_external) {
            Ok(()) => PreinitSyncOutcome {
                synced: true,
                action: "enabled",
                reboot_required: true,
                block_reason: None,
            },
            Err(reason) => PreinitSyncOutcome {
                synced: false,
                action: "blocked",
                reboot_required: false,
                block_reason: Some(reason),
            },
        }
    } else if had_preinit {
        match disable_builtin_preinit(env) {
            Ok(()) => PreinitSyncOutcome {
                synced: true,
                action: "disabled",
                reboot_required: true,
                block_reason: None,
            },
            Err(reason) => PreinitSyncOutcome {
                synced: false,
                action: "blocked",
                reboot_required: false,
                block_reason: Some(reason),
            },
        }
    } else {
        PreinitSyncOutcome {
            synced: false,
            action: "none",
            reboot_required: false,
            block_reason: None,
        }
    }
}

/// 实机算法驱动联动入口（采集真实 6 项软门禁上下文）。
pub fn sync_algo_driven_preinit(
    env: &SysEnv,
    zram_enable: u8,
    zram_size_mb: i64,
    zram_algo: &str,
) -> PreinitSyncOutcome {
    let status = crate::zram::detect_lz4kds(env);
    let gate = collect_gate_context(env, &status);
    sync_algo_driven_preinit_with(env, &gate, zram_enable, zram_size_mb, zram_algo)
}

pub fn valid_size_mb(size_mb: i64) -> bool {
    size_mb == 0 || (512..=32768).contains(&size_mb)
}

/// 固定格式生成 preinit.conf；`size_mb == 0` 时省略 `zram_size_mb=` 参数。
pub fn render_preinit_conf(size_mb: i64, algo: &str) -> Option<String> {
    if !valid_size_mb(size_mb) || !valid_algo(algo) {
        return None;
    }
    let mut out = String::new();
    out.push_str("# SPDX-License-Identifier: GPL-2.0-only\n");
    out.push_str("# Managed by menghua_tempo (reuse stock zsmalloc, Fail-Closed fallback to vendor.modprobe)\n");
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

#[allow(dead_code)]
fn run_ksud_refresh(ksud: &Path) -> bool {
    if cfg!(test) {
        return true;
    }
    Command::new(ksud)
        .args(["initrc", "refresh"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// 显式注入路径的 `ksud initrc refresh`（供 `cleanup_at` 单测注入 mock 脚本验证）。
fn run_ksud_refresh_at(ksud: &Path) -> bool {
    Command::new(ksud)
        .args(["initrc", "refresh"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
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

/// 选定变体对应的本机 KO 资产路径（门禁已通过，仍做防御性校验）。
fn install_ko_source(env: &SysEnv, gate: &PreinitGateContext) -> Result<PathBuf, String> {
    let variant = gate
        .ko_variant
        .ok_or_else(|| "export_crc_mismatch".to_string())?;
    resolve_ko_asset(&env.mod_dir, variant).ok_or_else(|| "ko_asset_missing".to_string())
}

/// 确保 `preinit/` 内的 KO 与当前选定变体字节一致；返回是否实际重写了 KO。
fn ensure_preinit_ko(env: &SysEnv, gate: &PreinitGateContext) -> Result<bool, String> {
    let src = install_ko_source(env, gate)?;
    let preinit_dir = env.mod_dir.join(PREINIT_DIR);
    let dst = preinit_dir.join(PREINIT_KO);
    let want = fs::read(&src).map_err(|_| "ko_copy_failed".to_string())?;
    if fs::read(&dst).ok().as_deref() == Some(want.as_slice()) {
        return Ok(false);
    }
    fs::create_dir_all(&preinit_dir).map_err(|_| "preinit_dir_failed".to_string())?;
    set_mode(&preinit_dir, 0o755)?;
    let tmp = preinit_dir.join(format!("{}.tmp", PREINIT_KO));
    fs::write(&tmp, &want).map_err(|_| "ko_copy_failed".to_string())?;
    set_mode(&tmp, 0o644)?;
    if fs::rename(&tmp, &dst).is_err() {
        let _ = fs::remove_file(&tmp);
        return Err("ko_copy_failed".to_string());
    }
    chown_root(&dst);
    Ok(true)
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
    enable_builtin_preinit_paths(
        env,
        gate,
        size_mb,
        algo,
        Path::new(KSUD_PATH),
        !cfg!(test) && !env.dry_run,
    )
}

/// 启用内置 preinit（`ksud` 路径可注入，失败时自动回滚新建的孤儿 `preinit/`）。
pub fn enable_builtin_preinit_paths(
    env: &SysEnv,
    gate: &PreinitGateContext,
    size_mb: i64,
    algo: &str,
    ksud: &Path,
    run_external: bool,
) -> Result<(), String> {
    let conf = render_preinit_conf(size_mb, algo).ok_or_else(|| "invalid_arg".to_string())?;
    check_preinit_gate(gate)?;
    let preinit_dir = env.mod_dir.join(PREINIT_DIR);
    let had_conf_before = preinit_dir.join(PREINIT_CONF).is_file();
    let ko_src = install_ko_source(env, gate)?;
    fs::create_dir_all(&preinit_dir).map_err(|_| "preinit_dir_failed".to_string())?;
    set_mode(&preinit_dir, 0o755)?;
    let ko_dst = preinit_dir.join(PREINIT_KO);
    fs::copy(&ko_src, &ko_dst).map_err(|_| "ko_copy_failed".to_string())?;
    set_mode(&ko_dst, 0o644)?;
    write_conf_atomic(&preinit_dir, &conf)?;
    chown_root(&preinit_dir);
    chown_root(&ko_dst);
    chown_root(&preinit_dir.join(PREINIT_CONF));
    if run_external {
        // V3.3.0 4G（B07）：刷新前写 pending 标记，ksud 成功核验后才删除。
        let _ = crate::sys::write_atomic(
            &refresh_pending_path(env),
            "enable\n",
            0o644,
            false,
        );
        if !run_ksud_refresh_at(ksud) {
            if !had_conf_before {
                // V3.6.0 MHT-P1-15：首次新建 preinit 遭遇 ksud 刷新失败时立即清理孤儿目录，
                // 防止上层把 conf 回退为 zstd 后残留未生效的 preinit/ 造成永久脑裂。
                let _ = fs::remove_dir_all(&preinit_dir);
                let _ = fs::remove_file(refresh_pending_path(env));
            }
            return Err("ksud_refresh_failed".to_string());
        }
        let _ = fs::remove_file(refresh_pending_path(env));
    }
    Ok(())
}

/// V3.6.0 MHT-P1-15：当 `preinit` 联动被门禁拒绝且 `ZRAM_ALGO` 已回退为非 `lz4kds` 算法时，
/// 清理模块目录下残留的孤儿 `preinit/` 与待刷新标记，消除 `conf != preinit` 脑裂。
pub fn cleanup_orphan_preinit_on_revert(env: &SysEnv) {
    let preinit_dir = env.mod_dir.join(PREINIT_DIR);
    if preinit_dir.exists() {
        let _ = disable_builtin_preinit(env);
        let _ = fs::remove_dir_all(&preinit_dir);
    }
    let _ = fs::remove_file(refresh_pending_path(env));
}

/// 热同步 preinit.conf（Fail-Closed：先校验白名单，非法则拒绝覆写）。
/// V3.3.0 4G（B07）：`Err` 明确区分 `conf_write_failed` 与 `ksud_refresh_failed`。
#[cfg(test)]
pub fn sync_preinit_conf(env: &SysEnv, size_mb: i64, algo: &str) -> Result<(), String> {
    sync_preinit_conf_paths(
        env,
        size_mb,
        algo,
        Path::new(KSUD_PATH),
        !cfg!(test) && !env.dry_run,
    )
}

pub fn sync_preinit_conf_paths(
    env: &SysEnv,
    size_mb: i64,
    algo: &str,
    ksud: &Path,
    run_external: bool,
) -> Result<(), String> {
    let Some(conf) = render_preinit_conf(size_mb, algo) else {
        return Err("conf_write_failed".to_string());
    };
    let preinit_dir = env.mod_dir.join(PREINIT_DIR);
    if !preinit_dir.join(PREINIT_CONF).is_file() {
        return Err("conf_write_failed".to_string());
    }
    if write_conf_atomic(&preinit_dir, &conf).is_err() {
        return Err("conf_write_failed".to_string());
    }
    chown_root(&preinit_dir.join(PREINIT_CONF));
    if run_external {
        let _ = crate::sys::write_atomic(&refresh_pending_path(env), "conf\n", 0o644, false);
        if !run_ksud_refresh_at(ksud) {
            return Err("ksud_refresh_failed".to_string());
        }
        let _ = fs::remove_file(refresh_pending_path(env));
    }
    Ok(())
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
        if root.exists() && fs::remove_dir_all(root).is_err() {
            return Err("metadata_remove_failed".to_string());
        }
    }
    if run_external && !run_ksud_refresh_at(ksud) {
        return Err("ksud_refresh_failed".to_string());
    }
    Ok(())
}

/// 关闭内置 preinit：删除 `$MODDIR/preinit/` 与 3 个 metadata 路径，保留 `lib/zram` KO 资产。
pub fn disable_builtin_preinit(env: &SysEnv) -> Result<(), String> {
    let live = !cfg!(test) && !env.dry_run;
    let roots: Vec<PathBuf> = if live {
        METADATA_PREINIT_ROOTS
            .iter()
            .chain(LEGACY_METADATA_PREINIT_ROOTS.iter())
            .map(PathBuf::from)
            .collect()
    } else {
        Vec::new()
    };
    let res = cleanup_at(
        &env.mod_dir.join(PREINIT_DIR),
        &roots,
        Path::new(KSUD_PATH),
        live,
    );
    if res.is_ok() {
        // V3.3.0 4G（B07）：清理成功后待刷新标记一并作废。
        let _ = fs::remove_file(refresh_pending_path(env));
    }
    res
}

/// 卸载清理入口（`service.rs::run_uninstall` 调用）。
pub fn cleanup_preinit_and_metadata(env: &SysEnv) -> Result<(), String> {
    disable_builtin_preinit(env)
}

// ---------------------------------------------------------------------------
// V3.5.0（5C.7 & 5C.6）：跨大版本 OTA preinit 变体开机自愈与只读诊断巡检
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreinitBootReconcileOutcome {
    Noop,
    Repaired { variant: &'static str },
    Cleaned { reason: String },
    Error { reason: String },
}

/// 跨大版本 OTA 后内置 LZ4KDS `preinit` 变体开机自愈（全路径可注入，离线可单测）。
/// - 仅当 `cfg.zram_enable == 1 && is_lz4kds_algo(&cfg.zram_algo)` 且 `$MODDIR/preinit/preinit.conf` 存在、
///   本机当前未激活 `lz4kds`（`!status.sddc_present && !status.algo_present`）且无外部冲突模块（`!status.module_active`）时触发；
/// - 门禁通过：调用 `ensure_preinit_ko` 核对 `preinit/oplus_bsp_hybridswap_zram.ko` 与当前选定变体资产字节是否一致；
///   若发生替换（如 C16 升 C17 残留 `c16.ko`）或存在 `.lz4kds_refresh_pending`，立刻执行 `ksud initrc refresh` 并返回 `Repaired`；
///   若已字节一致且无挂起刷新则返回 `Noop`；
/// - 门禁拒绝（如换了不兼容内核或非 PKR110）：Fail-Closed 清理失效 `preinit/` 与自身 metadata 副本并返回 `Cleaned`。
pub fn reconcile_builtin_preinit_on_boot_paths(
    env: &SysEnv,
    cfg: &crate::config::Config,
    status: &Lz4kdsStatus,
    gate: &PreinitGateContext,
    metadata_roots: &[PathBuf],
    ksud: &Path,
    run_external: bool,
) -> PreinitBootReconcileOutcome {
    if cfg.zram_enable != 1 || !is_lz4kds_algo(&cfg.zram_algo) {
        return PreinitBootReconcileOutcome::Noop;
    }
    let preinit_conf = env.mod_dir.join(PREINIT_DIR).join(PREINIT_CONF);
    if !preinit_conf.is_file() {
        return PreinitBootReconcileOutcome::Noop;
    }
    if status.sddc_present || status.algo_present || status.module_active {
        return PreinitBootReconcileOutcome::Noop;
    }

    match check_preinit_gate(gate) {
        Ok(()) => {
            let ko_copied = match ensure_preinit_ko(env, gate) {
                Ok(copied) => copied,
                Err(reason) => return PreinitBootReconcileOutcome::Error { reason },
            };
            let pending = refresh_pending_path(env).is_file();
            if !ko_copied && !pending {
                return PreinitBootReconcileOutcome::Noop;
            }
            if run_external {
                let _ = crate::sys::write_atomic(
                    &refresh_pending_path(env),
                    "boot_repair\n",
                    0o644,
                    false,
                );
                if !run_ksud_refresh_at(ksud) {
                    return PreinitBootReconcileOutcome::Error {
                        reason: "ksud_refresh_failed".to_string(),
                    };
                }
                let _ = fs::remove_file(refresh_pending_path(env));
            }
            let variant = gate.ko_variant.map_or("unknown", KoVariant::label);
            PreinitBootReconcileOutcome::Repaired { variant }
        }
        Err(reason) => {
            match cleanup_at(
                &env.mod_dir.join(PREINIT_DIR),
                metadata_roots,
                ksud,
                run_external,
            ) {
                Ok(()) => {
                    let _ = fs::remove_file(refresh_pending_path(env));
                    PreinitBootReconcileOutcome::Cleaned { reason }
                }
                Err(err_code) => PreinitBootReconcileOutcome::Error { reason: err_code },
            }
        }
    }
}

/// 实机开机自愈入口（供 `service.rs` 在 `ZRAM_DEFER rc=7 source=builtin` 分支调用）。
pub fn reconcile_builtin_preinit_on_boot(
    env: &SysEnv,
    cfg: &crate::config::Config,
) -> PreinitBootReconcileOutcome {
    if cfg.zram_enable != 1 || !is_lz4kds_algo(&cfg.zram_algo) {
        return PreinitBootReconcileOutcome::Noop;
    }
    if !env.mod_dir.join(PREINIT_DIR).join(PREINIT_CONF).is_file() {
        return PreinitBootReconcileOutcome::Noop;
    }
    let status = crate::zram::detect_lz4kds(env);
    if status.sddc_present || status.algo_present || status.module_active {
        return PreinitBootReconcileOutcome::Noop;
    }
    let gate = collect_gate_context(env, &status);
    let live = !cfg!(test) && !env.dry_run;
    let roots: Vec<PathBuf> = if live {
        METADATA_PREINIT_ROOTS
            .iter()
            .chain(LEGACY_METADATA_PREINIT_ROOTS.iter())
            .map(PathBuf::from)
            .collect()
    } else {
        Vec::new()
    };
    reconcile_builtin_preinit_on_boot_paths(
        env,
        cfg,
        &status,
        &gate,
        &roots,
        Path::new(KSUD_PATH),
        live,
    )
}

/// 只读核对 `$MODDIR/preinit/oplus_bsp_hybridswap_zram.ko` 与本机当前应选变体资产字节是否一致。
/// 返回 `"ok" | "stale_variant" | "missing" | "variant_unknown"`。
pub fn check_preinit_ko_match(env: &SysEnv, vendor_modules_dir: &Path) -> &'static str {
    let preinit_ko = env.mod_dir.join(PREINIT_DIR).join(PREINIT_KO);
    if !preinit_ko.is_file() {
        return "missing";
    }
    let Ok(variant) = select_ko_variant_at(vendor_modules_dir) else {
        return "variant_unknown";
    };
    let Some(asset_path) = resolve_ko_asset(&env.mod_dir, variant) else {
        return "variant_unknown";
    };
    let (Ok(cur), Ok(want)) = (fs::read(&preinit_ko), fs::read(&asset_path)) else {
        return "variant_unknown";
    };
    if cur == want {
        "ok"
    } else {
        "stale_variant"
    }
}

/// 只读解析上游 `/vendor_dlkm/lib/modules/oplus_bsp_zsmalloc.ko` 的导出符号与 CRC（`__kcrctab_gpl` 等）。
pub fn describe_zsmalloc_exports_at(zsmalloc_ko: &Path) -> String {
    const KEY_SYMS: &[&str] = &[
        "zs_lookup_class_index",
        "zs_lookup_class_index_oplus",
        "zs_create_pool",
        "zs_create_pool_oplus",
        "zs_malloc",
        "zs_map_object",
    ];
    if !zsmalloc_ko.is_file() {
        return format!("path={}\nstatus=absent\n", zsmalloc_ko.display());
    }
    let Ok(data) = fs::read(zsmalloc_ko) else {
        return format!("path={}\nstatus=read_failed\n", zsmalloc_ko.display());
    };
    let Ok(elf) = crate::ko_elf::Elf64::parse(&data) else {
        return format!("path={}\nstatus=invalid_elf\n", zsmalloc_ko.display());
    };
    let exports = elf.export_crcs();
    let mut out = format!(
        "path={}\nstatus=ok\ntotal_exports={}\n",
        zsmalloc_ko.display(),
        exports.len()
    );
    for sym in KEY_SYMS {
        match exports.iter().find(|(s, _)| s == sym) {
            Some((_, crc)) => out.push_str(&format!("{}=present ({:#010x})\n", sym, crc)),
            None => out.push_str(&format!("{}=absent\n", sym)),
        }
    }
    out
}

fn format_meta_entry(label: &str, path: &Path) -> String {
    match fs::symlink_metadata(path) {
        Ok(md) => {
            let kind = if md.file_type().is_symlink() {
                "symlink"
            } else if md.is_dir() {
                "dir"
            } else {
                "file"
            };
            #[cfg(unix)]
            {
                use std::os::unix::fs::{MetadataExt, PermissionsExt};
                format!(
                    "{}: present=1 type={} size={} mode={:04o} uid={} gid={}\n",
                    label,
                    kind,
                    md.len(),
                    md.permissions().mode() & 0o7777,
                    md.uid(),
                    md.gid()
                )
            }
            #[cfg(not(unix))]
            {
                format!("{}: present=1 type={} size={}\n", label, kind, md.len())
            }
        }
        Err(_) => format!("{}: present=0\n", label),
    }
}

/// 只读巡检 `/metadata/{vold,watchdog,}/ksu/preinit/{menghua_tempo,menghua_ace5pro}` 存在性、大小、八进制权限与 UID/GID。
pub fn inspect_metadata_preinit_roots(roots: &[PathBuf]) -> String {
    let mut out = String::new();
    for root in roots {
        let root_label = root.to_string_lossy();
        out.push_str(&format_meta_entry(&root_label, root));
        if root.is_dir() {
            if let Ok(rd) = fs::read_dir(root) {
                let mut children: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
                children.sort();
                for child in children.into_iter().take(16) {
                    let child_label = child.to_string_lossy();
                    out.push_str(&format_meta_entry(&child_label, &child));
                }
            }
        }
    }
    out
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

/// 读取 `holders/` 目录项排序列表，判定本机实际存在的下游模块是否全部挂载。
pub fn read_downstream_holders(mod_sys_dir: &Path) -> DownstreamHolders {
    read_downstream_holders_with(mod_sys_dir, Path::new(VENDOR_MODULES_DIR))
}

/// 可注入 vendor 模块目录的 holders 判定：只要求 `/vendor_dlkm/lib/modules/<mod>.ko`
/// 在本机实际存在的下游模块出现在 `holders` 中（C15 仅有 zram_opt，不再误报下游异常）。
pub fn read_downstream_holders_with(
    mod_sys_dir: &Path,
    vendor_modules_dir: &Path,
) -> DownstreamHolders {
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
        .filter(|m| vendor_modules_dir.join(format!("{}.ko", m)).is_file())
        .all(|m| holders.iter().any(|h| h == m));
    DownstreamHolders {
        holders,
        downstream_ok,
    }
}

/// 门禁拒绝 lz4kds/lz4kd 时返回应回写 conf 的安全算法；否则 None。
pub fn blocked_algo_revert(old_algo: &str, requested_algo: &str, blocked: bool) -> Option<String> {
    if !blocked || !is_lz4kds_algo(requested_algo) {
        return None;
    }
    let old = old_algo.trim();
    if !old.is_empty() && !is_lz4kds_algo(old) {
        Some(old.to_string())
    } else {
        Some("zstd".to_string())
    }
}
