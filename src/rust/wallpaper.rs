// SPDX-License-Identifier: GPL-2.0-only
// V3.2.0 3E：自定义模块内壁纸安全原子落盘管理（纯 std，零外部 crate）。
//
// 安全红线：
//   - 仅写入 `$MODDIR/webroot/custom_wallpaper.jpg`（0644），绝不写入 menghua_ace5pro.conf；
//   - 严格校验图片魔数（JPEG / PNG / WebP）与体积上限（<= 768 KiB）；
//   - 支持分片 base64 事务（规避 Android Linux 单 argv 128 KiB MAX_ARG_STRLEN 上限）；
//   - 本地路径导入仅允许 `/sdcard/` 或 `/storage/emulated/0/` 且禁止 `..` 与符号链接。

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::sys::SysEnv;

pub const WALLPAPER_REL: &str = "webroot/custom_wallpaper.jpg";
pub const HERO_BG_REL: &str = "webroot/custom_hero_bg.jpg";
pub const MAX_WALLPAPER_BYTES: usize = 768 * 1024;
const MAX_B64_STAGING_BYTES: usize = 1100 * 1024;
const MAX_SYS_WALLPAPER_BYTES: usize = 24 * 1024 * 1024;
const SYS_STAGE_EXTS: &[&str] = &["jpg", "png", "webp"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum ImageSlot {
    Bg,
    Hero,
}

impl ImageSlot {
    fn rel(self) -> &'static str {
        match self {
            Self::Bg => WALLPAPER_REL,
            Self::Hero => HERO_BG_REL,
        }
    }

    fn staging_name(self) -> &'static str {
        match self {
            Self::Bg => ".wp_upload.b64",
            Self::Hero => ".wp_hero_upload.b64",
        }
    }

    fn tmp_prefix(self) -> &'static str {
        match self {
            Self::Bg => ".custom_wallpaper.tmp",
            Self::Hero => ".custom_hero_bg.tmp",
        }
    }

    fn kv_prefix(self) -> &'static str {
        match self {
            Self::Bg => "WALLPAPER",
            Self::Hero => "HERO_BG",
        }
    }
}

#[cfg(test)]
pub fn wallpaper_path(env: &SysEnv) -> PathBuf {
    env.mod_dir.join(WALLPAPER_REL)
}

#[cfg(test)]
pub fn hero_bg_path(env: &SysEnv) -> PathBuf {
    env.mod_dir.join(HERO_BG_REL)
}

fn slot_path(env: &SysEnv, slot: ImageSlot) -> PathBuf {
    env.mod_dir.join(slot.rel())
}

fn staging_b64_path_for(env: &SysEnv, slot: ImageSlot) -> PathBuf {
    env.log_dir.join(slot.staging_name())
}

fn slot_meta(env: &SysEnv, slot: ImageSlot) -> (bool, u64, u64) {
    let p = slot_path(env, slot);
    let Ok(m) = fs::metadata(&p) else {
        return (false, 0, 0);
    };
    if !m.is_file() || m.len() == 0 {
        return (false, 0, 0);
    }
    let mtime = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    (true, m.len(), mtime)
}

/// 读取当前壁纸状态：(exists, size_bytes, mtime_secs)。
pub fn wallpaper_meta(env: &SysEnv) -> (bool, u64, u64) {
    slot_meta(env, ImageSlot::Bg)
}

/// 读取首页状态卡独立背景图状态：(exists, size_bytes, mtime_secs)。
pub fn hero_bg_meta(env: &SysEnv) -> (bool, u64, u64) {
    slot_meta(env, ImageSlot::Hero)
}

/// 严格校验图片文件魔数（JPEG / PNG / WebP），并返回真实扩展名。
pub fn detect_image_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() < 12 {
        return None;
    }
    // JPEG: FF D8 FF
    if bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some("jpg");
    }
    // PNG: 89 50 4E 47 0D 0A 1A 0A
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some("png");
    }
    // WebP: RIFF .... WEBP
    if &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("webp");
    }
    None
}

/// 严格校验图片文件魔数（JPEG / PNG / WebP）。
pub fn is_valid_image_magic(bytes: &[u8]) -> bool {
    detect_image_ext(bytes).is_some()
}

/// 纯 std Base64 解码（忽略空白字符，支持可选 `data:image/...;base64,` 前缀）。
pub fn decode_base64_image(input: &str) -> Result<Vec<u8>, &'static str> {
    let trimmed = input.trim();
    let body = if let Some(idx) = trimmed.find(";base64,") {
        &trimmed[idx + 8..]
    } else {
        trimmed
    };
    let mut out = Vec::with_capacity((body.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    let mut saw_pad = false;

    for b in body.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            saw_pad = true;
            continue;
        }
        if saw_pad {
            return Err("invalid_base64");
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return Err("invalid_base64"),
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
            if out.len() > MAX_WALLPAPER_BYTES {
                return Err("image_too_large");
            }
        }
    }
    if out.is_empty() {
        return Err("empty_image");
    }
    Ok(out)
}

#[cfg(unix)]
fn set_mode_0644(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = fs::metadata(path) {
        let mut perms = meta.permissions();
        perms.set_mode(0o644);
        let _ = fs::set_permissions(path, perms);
    }
}

#[cfg(not(unix))]
fn set_mode_0644(_path: &Path) {}

fn write_slot_bytes(env: &SysEnv, slot: ImageSlot, bytes: &[u8]) -> Result<(u64, u64), &'static str> {
    if bytes.is_empty() {
        return Err("empty_image");
    }
    if bytes.len() > MAX_WALLPAPER_BYTES {
        return Err("image_too_large");
    }
    if !is_valid_image_magic(bytes) {
        return Err("unsupported_image_format");
    }
    let dst = slot_path(env, slot);
    let Some(parent) = dst.parent() else {
        return Err("write_failed");
    };
    fs::create_dir_all(parent).map_err(|_| "write_failed")?;
    let tmp = parent.join(format!("{}.{}", slot.tmp_prefix(), std::process::id()));
    fs::write(&tmp, bytes).map_err(|_| "write_failed")?;
    set_mode_0644(&tmp);
    if !cfg!(test) {
        #[cfg(unix)]
        {
            let _ = std::os::unix::fs::chown(&tmp, Some(0), Some(0));
        }
    }
    if fs::rename(&tmp, &dst).is_err() {
        let _ = fs::remove_file(&tmp);
        return Err("write_failed");
    }
    let (_, sz, mt) = slot_meta(env, slot);
    Ok((sz, mt))
}

fn is_safe_sdcard_path(p: &str) -> bool {
    if p.contains("..") || p.contains('\0') {
        return false;
    }
    p.starts_with("/sdcard/") || p.starts_with("/storage/emulated/0/")
}

fn clear_slot(env: &SysEnv, slot: ImageSlot) -> Result<(), &'static str> {
    let p = slot_path(env, slot);
    if p.exists() {
        fs::remove_file(&p).map_err(|_| "delete_failed")?;
    }
    let _ = fs::remove_file(staging_b64_path_for(env, slot));
    Ok(())
}

fn clear_sys_stage_files(env: &SysEnv) {
    let webroot = env.mod_dir.join("webroot");
    for ext in SYS_STAGE_EXTS {
        let _ = fs::remove_file(webroot.join(format!(".sys_wp_stage.{ext}")));
    }
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

pub struct SysWallpaperStage {
    pub file_name: String,
    pub mode: &'static str,
    pub size: u64,
    pub mtime: u64,
}

/// 从固定系统白名单路径只读提取当前桌面壁纸并原子暂存至 `webroot/.sys_wp_stage.<ext>`，
/// 供前端按比例 Canvas 裁剪压缩后写入受 `<= 768 KiB` 红线约束的目标图槽。
pub fn stage_system_wallpaper_from(
    env: &SysEnv,
    sys_user_dir: &Path,
    oplus_thumb_path: &Path,
) -> Result<SysWallpaperStage, &'static str> {
    let info_bytes = fs::read(sys_user_dir.join("wallpaper_info.xml")).unwrap_or_default();
    let has_static_hint = contains_subslice(&info_bytes, b"ImageWallpaper");
    let has_live_hint = !has_static_hint
        && (contains_subslice(&info_bytes, b"LiveWallpaper")
            || contains_subslice(&info_bytes, b"WallpaperService"));

    let candidates: [(PathBuf, &'static str); 4] = [
        (
            sys_user_dir.join("wallpaper"),
            if has_live_hint { "live_fallback" } else { "static" },
        ),
        (
            sys_user_dir.join("wallpaper_orig"),
            if has_live_hint { "live_fallback" } else { "static" },
        ),
        (sys_user_dir.join("wallpaper_screenshot.png"), "live_fallback"),
        (oplus_thumb_path.to_path_buf(), "live_fallback"),
    ];

    let mut saw_too_large = false;
    for (src, mode) in &candidates {
        let Ok(meta) = fs::symlink_metadata(src) else {
            continue;
        };
        if !meta.file_type().is_file() || meta.len() == 0 {
            continue;
        }
        if meta.len() as usize > MAX_SYS_WALLPAPER_BYTES {
            saw_too_large = true;
            continue;
        }
        let Ok(bytes) = fs::read(src) else {
            continue;
        };
        let Some(ext) = detect_image_ext(&bytes) else {
            continue;
        };
        clear_sys_stage_files(env);
        let webroot = env.mod_dir.join("webroot");
        fs::create_dir_all(&webroot).map_err(|_| "write_failed")?;
        let file_name = format!(".sys_wp_stage.{ext}");
        let dst = webroot.join(&file_name);
        let tmp = webroot.join(format!(".sys_wp_stage.tmp.{}", std::process::id()));
        fs::write(&tmp, &bytes).map_err(|_| "write_failed")?;
        set_mode_0644(&tmp);
        if !cfg!(test) {
            #[cfg(unix)]
            {
                let _ = std::os::unix::fs::chown(&tmp, Some(0), Some(0));
            }
        }
        if fs::rename(&tmp, &dst).is_err() {
            let _ = fs::remove_file(&tmp);
            return Err("write_failed");
        }
        let mtime = fs::metadata(&dst)
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        return Ok(SysWallpaperStage {
            file_name,
            mode,
            size: bytes.len() as u64,
            mtime,
        });
    }
    if saw_too_large {
        Err("image_too_large")
    } else {
        Err("no_system_wallpaper")
    }
}

/// 纯 std 标准 Base64 编码（供系统壁纸兼容分片传输给旧版 APK 壳 WebView 使用）。
pub fn encode_base64(bytes: &[u8]) -> String {
    const LUT: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(LUT[((n >> 18) & 0x3F) as usize] as char);
        out.push(LUT[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(LUT[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(LUT[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn is_valid_sys_stage_name(name: &str) -> bool {
    matches!(
        name,
        ".sys_wp_stage.jpg" | ".sys_wp_stage.png" | ".sys_wp_stage.webp"
    )
}

fn read_sys_stage_chunk(
    env: &SysEnv,
    file_name: &str,
    offset: usize,
    max_len: usize,
) -> Result<(String, usize, bool), &'static str> {
    use std::io::{Read, Seek, SeekFrom};
    if !is_valid_sys_stage_name(file_name) {
        return Err("invalid_path");
    }
    let path = env.mod_dir.join("webroot").join(file_name);
    let meta = fs::metadata(&path).map_err(|_| "not_found")?;
    if !meta.is_file() {
        return Err("not_found");
    }
    let total = meta.len() as usize;
    if offset >= total {
        return Ok((String::new(), total, true));
    }
    let want = max_len.clamp(1, 256 * 1024).min(total - offset);
    let mut f = fs::File::open(&path).map_err(|_| "read_failed")?;
    f.seek(SeekFrom::Start(offset as u64))
        .map_err(|_| "read_failed")?;
    let mut buf = vec![0u8; want];
    f.read_exact(&mut buf).map_err(|_| "read_failed")?;
    let next_offset = offset + want;
    let eof = next_offset >= total;
    Ok((encode_base64(&buf), next_offset, eof))
}

fn fmt_slot_ok(slot: ImageSlot, exists: u8, sz: u64, mt: u64) -> String {
    let p = slot.kv_prefix();
    format!(
        "RESULT=ok\nCODE=ok\n{p}_EXISTS={exists}\n{p}_SIZE={sz}\n{p}_MTIME={mt}\n"
    )
}

/// WebUI CLI 分发：`menghua_core webui wallpaper <status|set|set_path|chunk_begin|chunk_append|chunk_commit|clear|hero_*>`
pub fn cmd_wallpaper(env: &SysEnv, args: &[String]) -> (i32, String) {
    let raw_sub = args.first().map(|s| s.as_str()).unwrap_or("status");
    let (slot, sub) = if let Some(rest) = raw_sub.strip_prefix("hero_") {
        (ImageSlot::Hero, rest)
    } else {
        (ImageSlot::Bg, raw_sub)
    };
    match sub {
        "status" => {
            let (exists, sz, mt) = wallpaper_meta(env);
            let (h_exists, h_sz, h_mt) = hero_bg_meta(env);
            (
                0,
                format!(
                    "RESULT=ok\nCODE=ok\nWALLPAPER_EXISTS={}\nWALLPAPER_SIZE={}\nWALLPAPER_MTIME={}\nHERO_BG_EXISTS={}\nHERO_BG_SIZE={}\nHERO_BG_MTIME={}\n",
                    u8::from(exists),
                    sz,
                    mt,
                    u8::from(h_exists),
                    h_sz,
                    h_mt
                ),
            )
        }
        "clear" => match clear_slot(env, slot) {
            Ok(()) => (0, fmt_slot_ok(slot, 0, 0, 0)),
            Err(code) => (1, format!("RESULT=err\nERR={}\n", code)),
        },
        "set" => {
            let b64 = args.get(1).map(|s| s.as_str()).unwrap_or("");
            match decode_base64_image(b64).and_then(|bytes| write_slot_bytes(env, slot, &bytes)) {
                Ok((sz, mt)) => (0, fmt_slot_ok(slot, 1, sz, mt)),
                Err(code) => (1, format!("RESULT=err\nERR={}\n", code)),
            }
        }
        "set_path" => {
            let raw = args.get(1).map(|s| s.as_str()).unwrap_or("");
            if !is_safe_sdcard_path(raw) {
                return (1, "RESULT=err\nERR=invalid_path\n".to_string());
            }
            let path = Path::new(raw);
            let Ok(meta) = fs::symlink_metadata(path) else {
                return (1, "RESULT=err\nERR=not_found\n".to_string());
            };
            if !meta.file_type().is_file() {
                return (1, "RESULT=err\nERR=invalid_path\n".to_string());
            }
            if meta.len() as usize > MAX_WALLPAPER_BYTES {
                return (1, "RESULT=err\nERR=image_too_large\n".to_string());
            }
            let Ok(bytes) = fs::read(path) else {
                return (1, "RESULT=err\nERR=read_failed\n".to_string());
            };
            match write_slot_bytes(env, slot, &bytes) {
                Ok((sz, mt)) => (0, fmt_slot_ok(slot, 1, sz, mt)),
                Err(code) => (1, format!("RESULT=err\nERR={}\n", code)),
            }
        }
        "chunk_begin" => {
            let chunk = args.get(1).map(|s| s.as_str()).unwrap_or("");
            if chunk.len() > MAX_B64_STAGING_BYTES {
                return (1, "RESULT=err\nERR=image_too_large\n".to_string());
            }
            let _ = fs::create_dir_all(&env.log_dir);
            let sp = staging_b64_path_for(env, slot);
            if fs::write(&sp, chunk.as_bytes()).is_err() {
                return (1, "RESULT=err\nERR=write_failed\n".to_string());
            }
            (0, "RESULT=ok\nCODE=ok\n".to_string())
        }
        "chunk_append" => {
            let chunk = args.get(1).map(|s| s.as_str()).unwrap_or("");
            let sp = staging_b64_path_for(env, slot);
            let cur_len = fs::metadata(&sp).map(|m| m.len() as usize).unwrap_or(0);
            if cur_len + chunk.len() > MAX_B64_STAGING_BYTES {
                let _ = fs::remove_file(&sp);
                return (1, "RESULT=err\nERR=image_too_large\n".to_string());
            }
            let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&sp) else {
                return (1, "RESULT=err\nERR=write_failed\n".to_string());
            };
            if f.write_all(chunk.as_bytes()).is_err() {
                return (1, "RESULT=err\nERR=write_failed\n".to_string());
            }
            (0, "RESULT=ok\nCODE=ok\n".to_string())
        }
        "chunk_commit" => {
            let sp = staging_b64_path_for(env, slot);
            let raw = fs::read_to_string(&sp).unwrap_or_default();
            let _ = fs::remove_file(&sp);
            match decode_base64_image(&raw).and_then(|bytes| write_slot_bytes(env, slot, &bytes)) {
                Ok((sz, mt)) => (0, fmt_slot_ok(slot, 1, sz, mt)),
                Err(code) => (1, format!("RESULT=err\nERR={}\n", code)),
            }
        }
        "stage_sys" => match stage_system_wallpaper_from(
            env,
            Path::new("/data/system/users/0"),
            Path::new("/data/oplus/os/0_wallpaper_thumb_image.png"),
        ) {
            Ok(st) => (
                0,
                format!(
                    "RESULT=ok\nCODE=ok\nSYS_WP_PATH={}\nSYS_WP_MODE={}\nSYS_WP_SIZE={}\nSYS_WP_MTIME={}\n",
                    st.file_name, st.mode, st.size, st.mtime
                ),
            ),
            Err(code) => (1, format!("RESULT=err\nERR={}\n", code)),
        },
        "clear_sys_stage" => {
            clear_sys_stage_files(env);
            (0, "RESULT=ok\nCODE=ok\n".to_string())
        }
        "read_sys_chunk" => {
            let name = args.get(1).map(|s| s.as_str()).unwrap_or("");
            let offset = args
                .get(2)
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0);
            let len = args
                .get(3)
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(192 * 1024);
            match read_sys_stage_chunk(env, name, offset, len) {
                Ok((b64, next_off, eof)) => (
                    0,
                    format!(
                        "RESULT=ok\nCODE=ok\nNEXT_OFFSET={next_off}\nEOF={}\nDATA={b64}\n",
                        u8::from(eof)
                    ),
                ),
                Err(code) => (1, format!("RESULT=err\nERR={}\n", code)),
            }
        }
        _ => (1, "RESULT=err\nERR=invalid_arg\n".to_string()),
    }
}
