// SPDX-License-Identifier: GPL-2.0-only
// 梦华 Ace 5 Pro 独占：2% 防超级省电驻留（对齐 Shell `low_batt_hold_*` 与 `super_ps_*`）。

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use crate::sys::{
    find_cmd, format_ymd_hms, pid_alive, read_proc_argv, read_trimmed, send_signal, write_atomic,
    SysEnv,
};

pub const POLICY_XML_DEFAULT: &str = "/data/system/oplus_devicepolicy_data_customize.xml";
pub const POLICY_KEY: &str = "oplus_diable_super_power_saving_mode";

pub fn policy_xml() -> PathBuf {
    std::env::var("MHT_SUPER_PS_XML")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(POLICY_XML_DEFAULT))
}

pub fn backup_file(env: &SysEnv) -> PathBuf {
    env.log_dir.join("devicepolicy.orig.xml")
}

pub fn orig_state_file(env: &SysEnv) -> PathBuf {
    env.log_dir.join(".devicepolicy.orig")
}

pub fn applied_file(env: &SysEnv) -> PathBuf {
    env.log_dir.join(".devicepolicy.applied")
}

pub fn version_file(env: &SysEnv) -> PathBuf {
    env.log_dir.join(".devicepolicy.ver")
}

/// V3.3.0 4G（A09）：备份指纹与目标键片段记录。
pub fn fingerprint_file(env: &SysEnv) -> PathBuf {
    env.log_dir.join(".devicepolicy.fp")
}

/// V3.3.0 4G（N22）：落盘的 `dumpsys battery set level 2` 伪装残留标记。
pub fn faked_marker(env: &SysEnv) -> PathBuf {
    env.log_dir.join(".low_batt_faked")
}

pub fn applied(env: &SysEnv) -> bool {
    applied_file(env).is_file()
}

fn current_build() -> String {
    Command::new(find_cmd("getprop"))
        .arg("ro.build.display.id")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn policy_set(val: &str) -> bool {
    let call = format!(
        "service call oplusdevicepolicy 1 s16 {} s16 {} i32 1",
        POLICY_KEY, val
    );
    Command::new(find_cmd("su"))
        .arg("1000")
        .arg("-c")
        .arg(&call)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn policy_get() -> bool {
    let call = format!(
        "service call oplusdevicepolicy 4 s16 {} i32 1",
        POLICY_KEY
    );
    Command::new(find_cmd("su"))
        .arg("1000")
        .arg("-c")
        .arg(&call)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("t.r.u.e"))
        .unwrap_or(false)
}

// ───────────────────────── 纯函数：键值级 XML 安全还原（A09） ─────────────────────────

/// FNV-1a 指纹（用于记录修改前文件指纹，不依赖外部 crate）。
pub(crate) fn xml_fingerprint(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// 定位包含 `POLICY_KEY` 的单个 XML 元素片段（`<item ...>...</item>` / `<key>..</key>` / 自闭合）。
fn find_policy_span(xml: &str) -> Option<(usize, usize)> {
    let key_pos = xml.find(POLICY_KEY)?;
    let open = xml[..key_pos].rfind('<')?;
    let rest = &xml[open..];
    let tag_end_rel = rest.find('>')?;
    let tag_end = open + tag_end_rel;
    if xml[open..=tag_end].ends_with("/>") {
        return Some((open, tag_end + 1));
    }
    let name_start = open + 1;
    let name_end = xml[name_start..]
        .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .map(|i| name_start + i)?;
    let name = &xml[name_start..name_end];
    if name.is_empty() {
        return None;
    }
    let close = format!("</{}>", name);
    let close_rel = xml[tag_end..].find(&close)?;
    Some((open, tag_end + close_rel + close.len()))
}

/// 提取备份中目标键的原始片段（不存在返回 `None`）。
pub(crate) fn extract_policy_fragment(xml: &str) -> Option<String> {
    find_policy_span(xml).map(|(s, e)| xml[s..e].to_string())
}

/// 仅把当前 XML 中目标键片段恢复为 `orig`（`None` = 删除该片段），其余内容原样保留。
/// 无法安全定位标签边界时返回 `None`（调用方必须保留现场并报错）。
pub(crate) fn merge_policy_key(current: &str, orig: Option<&str>) -> Option<String> {
    match (find_policy_span(current), orig) {
        (Some((s, e)), Some(frag)) => {
            let mut out = String::with_capacity(current.len() + frag.len());
            out.push_str(&current[..s]);
            out.push_str(frag);
            out.push_str(&current[e..]);
            Some(out)
        }
        (Some((s, e)), None) => {
            let mut out = String::with_capacity(current.len());
            out.push_str(&current[..s]);
            out.push_str(&current[e..]);
            Some(out)
        }
        (None, Some(frag)) => {
            // 当前没有该键但备份有：插入到根元素结束标签之前。
            let root_end = current.rfind("</")?;
            let mut out = String::with_capacity(current.len() + frag.len());
            out.push_str(&current[..root_end]);
            out.push_str(frag);
            out.push_str(&current[root_end..]);
            Some(out)
        }
        (None, None) => Some(current.to_string()),
    }
}

/// V3.6.0 MHT-P1-11（D02）：结构化 XML 实质为空判定（专用于 `absent` 场景决定是否可安全删除文件）。
/// 仅当剥离空白、XML 声明 `<?...?>` 与注释 `<!--...-->` 后满足下列之一时返回 `true`：
/// - 无任何元素标签且无文本；
/// - 仅剩单个无子元素、无文本且不携带任何业务属性（如 `name=`/`value=`/`package=`）的空根容器标签（如 `<map/>`、`<map></map>`）。
///
/// 凡包含任何子元素（如 `<list><item name="foo" value="1"/></list>`）或属性节点一律返回 `false` 保留文件。
pub(crate) fn is_xml_effectively_empty(xml: &str) -> bool {
    let mut rest = xml.trim();
    let mut root_name: Option<&str> = None;
    let mut root_closed = false;

    while !rest.is_empty() {
        let trimmed = rest.trim_start();
        if trimmed.is_empty() {
            break;
        }
        if !trimmed.starts_with('<') {
            // 标签外出现任何非空白文本 → 非空
            return false;
        }
        if trimmed.starts_with("<!--") {
            let Some(end) = trimmed.find("-->") else {
                return false;
            };
            rest = &trimmed[end + 3..];
            continue;
        }
        if trimmed.starts_with("<?") {
            let Some(end) = trimmed.find("?>") else {
                return false;
            };
            rest = &trimmed[end + 2..];
            continue;
        }
        if trimmed.starts_with("<![") {
            return false;
        }
        let Some(gt) = trimmed.find('>') else {
            return false;
        };
        let inside = trimmed[1..gt].trim();
        if inside.is_empty() {
            return false;
        }
        if let Some(close_name) = inside.strip_prefix('/') {
            let cname = close_name.trim();
            if root_closed || root_name != Some(cname) {
                return false;
            }
            root_closed = true;
            rest = &trimmed[gt + 1..];
            continue;
        }
        // 出现第二个元素起始/自闭合标签（即存在子元素，含纯属性 `<item .../>`）→ 绝非空！
        if root_name.is_some() {
            return false;
        }
        let self_closing = inside.ends_with('/');
        let body = inside.strip_suffix('/').unwrap_or(inside).trim();
        let mut parts = body.split_whitespace();
        let Some(tag_name) = parts.next().filter(|s| !s.is_empty()) else {
            return false;
        };
        // 检查根标签自身是否带有非命名空间/非版本号的业务属性（如单行 `<item name="x" value="1"/>`）
        for attr in parts {
            let key = attr.split('=').next().unwrap_or("").trim();
            if !key.is_empty()
                && key != "version"
                && key != "encoding"
                && key != "standalone"
                && key != "xmlns"
                && !key.starts_with("xmlns:")
            {
                return false;
            }
        }
        // 单行根标签如 `<item .../>` 名字本身是数据项标签也保守保留
        if matches!(
            tag_name.to_ascii_lowercase().as_str(),
            "item" | "string" | "boolean" | "int" | "long" | "float" | "set" | "entry"
        ) {
            return false;
        }
        root_name = Some(tag_name);
        if self_closing {
            root_closed = true;
        }
        rest = &trimmed[gt + 1..];
    }

    match root_name {
        None => true,
        Some(_) => root_closed,
    }
}

fn restore_xml_owner_and_selinux(xml: &Path) {
    let _ = Command::new(find_cmd("chown"))
        .arg("system:system")
        .arg(xml)
        .output();
    let _ = Command::new(find_cmd("chmod"))
        .arg("0600")
        .arg(xml)
        .output();
    let _ = Command::new(find_cmd("restorecon")).arg(xml).output();
}

// ───────────────────────── 薄 I/O ─────────────────────────

/// 备份原生策略 XML 并记录系统版本（对齐 `super_ps_policy_backup`）。
pub fn backup(env: &SysEnv, xml: &Path) -> bool {
    let _ = fs::create_dir_all(&env.log_dir);
    let bf = backup_file(env);
    let sf = orig_state_file(env);
    if xml.is_file() {
        let copied = fs::copy(xml, &bf);
        if copied.is_err() {
            return false;
        }
        if fs::write(&sf, "existed\n").is_err() {
            return false;
        }
        // V3.3.0 4G（A09）：记录修改前文件指纹与目标键片段存在性。
        if let Ok(bytes) = fs::read(&bf) {
            let fp = xml_fingerprint(&bytes);
            let has_key = String::from_utf8_lossy(&bytes)
                .contains(POLICY_KEY);
            let _ = fs::write(fingerprint_file(env), format!("{}|{}\n", fp, u8::from(has_key)));
        }
    } else {
        if bf.exists() && fs::remove_file(&bf).is_err() {
            return false;
        }
        if fs::write(&sf, "absent\n").is_err() {
            return false;
        }
        let _ = fs::write(fingerprint_file(env), "0|0\n");
    }
    let _ = fs::write(version_file(env), format!("{}\n", current_build()));
    true
}

/// 启用原生防超级省电策略（对齐 `super_ps_native_apply`）。
pub fn native_apply(env: &SysEnv, xml: &Path) -> bool {
    if !orig_state_file(env).is_file() && !backup(env, xml) {
        return false;
    }
    if !env.dry_run && !policy_set("true") {
        return false;
    }
    if !env.dry_run {
        thread::sleep(Duration::from_secs(1));
        if !policy_get() {
            return false;
        }
    }
    let _ = fs::write(applied_file(env), "");
    true
}

/// 恢复原生策略与原始 XML（对齐 `super_ps_native_restore`）。
/// V3.3.0 4G（A09/纠偏 4）：仅精准恢复本模块改动的目标键片段；备份丢失/结构异常/目录顶替
/// 一律保留现场与状态标记并返回 `false`，绝不静默清标记假装成功。
pub fn native_restore(env: &SysEnv, xml: &Path) -> bool {
    if !env.dry_run {
        let _ = policy_set("false");
        thread::sleep(Duration::from_secs(1));
    }
    let sf = orig_state_file(env);
    let bf = backup_file(env);
    if let Some(orig) = read_trimmed(&sf) {
        match orig.as_str() {
            "existed" => {
                // 备份丢失 → 保留现场与标记，返回失败。
                if !bf.is_file() {
                    return false;
                }
                // 目标被目录/特殊文件顶替 → 立即失败（绝不把 EISDIR 当空文件跳过）。
                if xml.exists() && !xml.is_file() {
                    return false;
                }
                let Ok(backup_bytes) = fs::read(&bf) else {
                    return false;
                };
                let Ok(backup_xml) = String::from_utf8(backup_bytes) else {
                    return false;
                };
                let orig_frag = extract_policy_fragment(&backup_xml);
                let backup_is_xml = backup_xml.contains('<');
                let cur = match fs::read(xml) {
                    Ok(b) => Some(b),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                    // 权限拒绝/I/O 错误 → 保留现场
                    Err(_) => return false,
                };
                let written = match cur {
                    None => write_atomic(xml, &backup_xml, 0o600, false).is_ok(),
                    Some(bytes) => {
                        let is_abx = bytes.starts_with(b"ABX\0");
                        match String::from_utf8(bytes) {
                            Ok(cur_s) if !is_abx && backup_is_xml => {
                                match merge_policy_key(&cur_s, orig_frag.as_deref()) {
                                    Some(merged) => {
                                        write_atomic(xml, &merged, 0o600, false).is_ok()
                                    }
                                    None => return false,
                                }
                            }
                            // 非 XML 夹具（如单测纯文本备份）：整份写回备份
                            Ok(_) if !backup_is_xml => {
                                write_atomic(xml, &backup_xml, 0o600, false).is_ok()
                            }
                            // 二进制 XML 且备份也是 XML：不可安全文本合并，保守失败
                            _ => false,
                        }
                    }
                };
                if !written {
                    return false;
                }
                restore_xml_owner_and_selinux(xml);
            }
            "absent" => {
                if xml.exists() && !xml.is_file() {
                    return false;
                }
                match fs::read(xml) {
                    Ok(bytes) => {
                        if bytes.starts_with(b"ABX\0") {
                            return false;
                        }
                        let Ok(cur_s) = String::from_utf8(bytes) else {
                            return false;
                        };
                        match merge_policy_key(&cur_s, None) {
                            Some(merged) if merged.trim() != cur_s.trim() => {
                                if is_xml_effectively_empty(&merged) {
                                    if fs::remove_file(xml).is_err() {
                                        return false;
                                    }
                                } else {
                                    if write_atomic(xml, &merged, 0o600, false).is_err() {
                                        return false;
                                    }
                                    restore_xml_owner_and_selinux(xml);
                                }
                            }
                            // 目标键不存在：保留系统新增的文件内容
                            Some(_) => {}
                            None => return false,
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(_) => return false,
                }
            }
            _ => return false,
        }
        if fs::remove_file(&sf).is_err() && sf.exists() {
            return false;
        }
        let _ = fs::remove_file(&bf);
        let _ = fs::remove_file(version_file(env));
        let _ = fs::remove_file(fingerprint_file(env));
    }
    let _ = fs::remove_file(applied_file(env));
    true
}

/// 按开关/模式同步原生策略（对齐 `super_ps_sync`）。
/// V3.3.0 4G（A09）：返回真实结果（不再恒为 true）。
pub fn sync(env: &SysEnv, enable: u8, mode: &str, xml: &Path) -> bool {
    if enable == 1 && mode == "native" {
        native_apply(env, xml)
    } else if applied(env) {
        native_restore(env, xml)
    } else {
        true
    }
}

/// 原生备份是否来自旧系统版本（`OTA_SUPER_PS_WARN`）。
pub fn backup_old(env: &SysEnv, cur_build: &str, enable: u8, mode: &str) -> bool {
    if enable != 1 || mode != "native" {
        return false;
    }
    if !backup_file(env).is_file() {
        return false;
    }
    let ver = read_trimmed(&version_file(env)).unwrap_or_default();
    ver.is_empty() || ver != cur_build
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoldDecision {
    pub reset_fake: bool,
    pub apply_native: bool,
    pub restore_native: bool,
    pub fake2: bool,
    pub sleep_secs: u64,
}

fn interval_for(soc: i64) -> u64 {
    if soc <= 5 {
        3
    } else if soc <= 20 {
        10
    } else if soc <= 80 {
        120
    } else {
        240
    }
}

/// 低电驻留状态机（纯函数，便于离线单测）。
pub fn decide(
    enable: u8,
    mode: &str,
    soc: Option<i64>,
    charging: bool,
    faked: bool,
    native_applied: bool,
) -> HoldDecision {
    if enable != 1 {
        return HoldDecision {
            reset_fake: faked,
            apply_native: false,
            restore_native: native_applied,
            fake2: false,
            sleep_secs: 30,
        };
    }
    if mode == "native" {
        return HoldDecision {
            reset_fake: faked,
            apply_native: !native_applied,
            restore_native: false,
            fake2: false,
            sleep_secs: 60,
        };
    }
    let Some(s) = soc else {
        return HoldDecision {
            reset_fake: false,
            apply_native: false,
            restore_native: native_applied,
            fake2: false,
            sleep_secs: 30,
        };
    };
    let interval = interval_for(s);
    let fake2 = s <= 2 && !charging && !faked;
    let reset_fake = faked && (s > 2 || charging);
    HoldDecision {
        reset_fake,
        apply_native: false,
        restore_native: native_applied,
        fake2,
        sleep_secs: interval,
    }
}

/// V3.3.0 4G（N22）：`dumpsys battery` 命令（可注入路径），返回是否成功。
fn battery_cmd_with(env: &SysEnv, bin: &Path, args: &[&str]) -> bool {
    if env.dry_run {
        return true;
    }
    Command::new(bin)
        .arg("battery")
        .args(args)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn dumpsys_bin() -> PathBuf {
    find_cmd("dumpsys")
}

fn read_soc() -> Option<i64> {
    read_trimmed(Path::new("/sys/class/power_supply/battery/capacity"))
        .and_then(|s| s.parse::<i64>().ok())
}

fn read_charging(env: &SysEnv) -> bool {
    if read_trimmed(&env.usb_online_file).as_deref() == Some("1") {
        return true;
    }
    match read_trimmed(Path::new("/sys/class/oplus_chg/wireless/wireless_mode")) {
        Some(v) => !v.is_empty() && v != "0",
        None => false,
    }
}

fn log_lb(env: &SysEnv, msg: &str) {
    let path = env.log_dir.join("low_batt.log");
    let _ = fs::create_dir_all(&env.log_dir);
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{}] {}", format_ymd_hms(), msg);
    }
}

/// V3.3.0 4G（N22）：低电守护运行态（进程内 `faked` + 落盘 `.low_batt_faked` + W4 F07 轻量计数）。
#[derive(Clone, Copy, Debug, Default)]
pub struct HoldRuntime {
    pub faked: bool,
    pub checks: u64,
    pub skips: u64,
    pub ops: u64,
    pub last_soc: Option<i64>,
    pub last_flush_s: i64,
}

fn flush_low_batt_stats(env: &SysEnv, boot_id: &str, rt: &HoldRuntime) {
    let _ = crate::webui::runtime_stats::write_boot_kv_stats(
        &env.low_batt_stats_file(),
        boot_id,
        &[("checks", rt.checks), ("skips", rt.skips), ("ops", rt.ops)],
        &[],
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldStep {
    Continue(u64),
    Exit,
}

fn reset_fake(env: &SysEnv, dumpsys: &Path, rt: &mut HoldRuntime) -> bool {
    if !battery_cmd_with(env, dumpsys, &["reset"]) {
        return false;
    }
    rt.faked = false;
    let _ = fs::remove_file(faked_marker(env));
    true
}

/// 单步低电驻留状态机（可注入 dumpsys 路径，便于离线单测）。
pub(crate) fn step_hold_once(
    env: &SysEnv,
    xml: &Path,
    rt: &mut HoldRuntime,
    dumpsys: &Path,
) -> HoldStep {
    if !rt.faked && faked_marker(env).is_file() {
        rt.faked = true;
    }
    let (cfg, _) = crate::config::load_config_and_policy(env);
    // V3.3.0 4G（N22）：关闭且未应用原生策略时，若存在 dumpsys 2% 伪装残留必须先复位并确认成功。
    if cfg.low_batt_hold_enable == 0 && !applied(env) {
        if rt.faked || faked_marker(env).is_file() {
            if reset_fake(env, dumpsys, rt) {
                log_lb(env, "low_batt_hold reset dumpsys fake before exit");
                return HoldStep::Exit;
            }
            log_lb(env, "low_batt_hold reset failed -> keep loop until confirmed");
            return HoldStep::Continue(5);
        }
        log_lb(env, "low_batt_hold loop exit (disabled & nothing applied)");
        return HoldStep::Exit;
    }
    let mode = cfg.low_batt_hold_mode.as_str();
    let soc = read_soc();
    let charging = read_charging(env);
    let native = applied(env);
    let d = decide(cfg.low_batt_hold_enable, mode, soc, charging, rt.faked, native);
    rt.checks = rt.checks.saturating_add(1);
    let mut did_op = false;
    if d.reset_fake {
        if reset_fake(env, dumpsys, rt) {
            rt.ops = rt.ops.saturating_add(1);
            did_op = true;
            log_lb(
                env,
                &format!(
                    "low_batt_hold reset (soc={} chg={})",
                    soc.unwrap_or(-1),
                    u8::from(charging)
                ),
            );
        } else {
            log_lb(env, "low_batt_hold reset failed (retry next tick)");
        }
    }
    if d.restore_native {
        if native_restore(env, xml) {
            rt.ops = rt.ops.saturating_add(1);
            did_op = true;
            log_lb(env, "super_ps native restored");
        } else {
            log_lb(env, "super_ps native restore FAILED (state kept)");
        }
    }
    if d.apply_native && native_apply(env, xml) {
        rt.ops = rt.ops.saturating_add(1);
        did_op = true;
        log_lb(env, "super_ps native applied");
    }
    if d.fake2 && battery_cmd_with(env, dumpsys, &["set", "level", "2"]) {
        rt.faked = true;
        rt.ops = rt.ops.saturating_add(1);
        did_op = true;
        let _ = write_atomic(&faked_marker(env), "1\n", 0o644, false);
        log_lb(
            env,
            &format!("low_batt_hold fake=2 (soc={})", soc.unwrap_or(-1)),
        );
    }
    if !did_op {
        rt.skips = rt.skips.saturating_add(1);
    }
    let now_s = crate::sys::mono_secs();
    let soc_changed = soc != rt.last_soc;
    if did_op || (soc_changed && (rt.last_flush_s <= 0 || now_s.saturating_sub(rt.last_flush_s) >= 120))
    {
        let bid = crate::zram::boot_id(env);
        flush_low_batt_stats(env, &bid, rt);
        rt.last_flush_s = now_s;
        rt.last_soc = soc;
    }
    HoldStep::Continue(d.sleep_secs)
}

/// V3.6.0 MHT-P1-11（D02）：父守护已退出时，若曾注入 `dumpsys` 假 2% 电量，必须先复位并清标记。
/// 返回 `true` 表示父守护已消亡、当前子循环应立即退出。
pub(crate) fn handle_parent_gone(
    env: &SysEnv,
    parent_alive: bool,
    dumpsys: &Path,
    rt: &mut HoldRuntime,
) -> bool {
    if parent_alive {
        return false;
    }
    if (rt.faked || faked_marker(env).is_file()) && reset_fake(env, dumpsys, rt) {
        log_lb(env, "low_batt_hold reset dumpsys fake on parent exit");
    }
    true
}

/// 常驻低电驻留循环（由 `low-batt --parent <pid>` 拉起）。
pub fn hold_loop(env: &SysEnv, parent_pid: u32, xml: &Path) -> i32 {
    let mut rt = HoldRuntime::default();
    let dumpsys = dumpsys_bin();
    let bid = crate::zram::boot_id(env);
    flush_low_batt_stats(env, &bid, &rt);
    rt.last_flush_s = crate::sys::mono_secs();
    log_lb(
        env,
        &format!("low_batt_hold loop start (parent={})", parent_pid),
    );
    loop {
        if parent_pid > 1 && handle_parent_gone(env, pid_alive(parent_pid), &dumpsys, &mut rt) {
            log_lb(
                env,
                &format!("low_batt_hold loop exit (parent {} gone)", parent_pid),
            );
            return 0;
        }
        match step_hold_once(env, xml, &mut rt, &dumpsys) {
            HoldStep::Exit => return 0,
            HoldStep::Continue(secs) => thread::sleep(Duration::from_secs(secs)),
        }
    }
}

fn ppid_of(pid: u32) -> Option<u32> {
    let txt = fs::read_to_string(format!("/proc/{}/stat", pid)).ok()?;
    let close = txt.rfind(')')?;
    let rest = txt.get(close + 1..)?;
    rest.split_whitespace().nth(1)?.parse::<u32>().ok()
}

fn pid_file(env: &SysEnv) -> PathBuf {
    env.log_dir.join(".low_batt.pid")
}

fn read_pid_file(env: &SysEnv) -> Option<u32> {
    read_trimmed(&pid_file(env)).and_then(|s| s.parse::<u32>().ok())
}

/// 纯函数：校验 `/proc/<pid>/cmdline` 是否确属本模块 `low-batt` 子守护（Fail-Closed：`None` 恒返 `false`）。
pub(crate) fn low_batt_argv_is_ours(mod_dir: &str, argv: Option<&[String]>) -> bool {
    let Some(args) = argv else {
        return false;
    };
    crate::sys::classify_module_argv(mod_dir, args) == Some("low-batt")
        && args.iter().any(|a| a.contains(mod_dir) || a == "low-batt")
}

fn pid_is_ours(pid: u32, env: &SysEnv) -> bool {
    if !pid_alive(pid) {
        return false;
    }
    let md = env.mod_dir.to_string_lossy();
    let argv = read_proc_argv(pid);
    low_batt_argv_is_ours(&md, argv.as_deref())
}

fn kill_stale(env: &SysEnv, pid: u32) {
    if !pid_is_ours(pid, env) {
        return;
    }
    send_signal(pid, 15);
    for _ in 0..10 {
        thread::sleep(Duration::from_millis(100));
        if !pid_alive(pid) {
            return;
        }
    }
    // 1s 后二次校验确仍为我方 low-batt 进程才升级 SIGKILL，严防 PID 瞬间复用误杀其他进程。
    if pid_is_ours(pid, env) {
        send_signal(pid, 9);
    }
}

/// V3.3.0 4G（N22）：子进程被停后若见 `.low_batt_faked` 残留，兜底复位一次并核验清标记。
fn ensure_reset_stale_fake(env: &SysEnv) {
    if !faked_marker(env).is_file() {
        return;
    }
    let bin = dumpsys_bin();
    if battery_cmd_with(env, &bin, &["reset"]) {
        let _ = fs::remove_file(faked_marker(env));
        log_lb(env, "low_batt ensure: dumpsys battery reset (stale fake cleared)");
    } else {
        log_lb(env, "low_batt ensure: dumpsys reset failed (fake marker kept)");
    }
}

/// 确保低电驻留守护在运行（对齐 `low_batt_hold_ensure`）。
pub fn ensure(env: &SysEnv, _xml: &Path) -> i32 {
    // V3.3.0 4F（M01）：关闭且未应用原生策略时无需常驻低电守护。
    let (cfg, _) = crate::config::load_config_and_policy(env);
    if cfg.low_batt_hold_enable == 0 && !applied(env) {
        if let Some(opid) = read_pid_file(env) {
            kill_stale(env, opid);
        }
        let _ = fs::remove_file(pid_file(env));
        // V3.3.0 4G（N22）：停子进程后兜底复位残留的 dumpsys 2% 伪装。
        ensure_reset_stale_fake(env);
        return 0;
    }
    if let Some(opid) = read_pid_file(env) {
        if pid_is_ours(opid, env) && ppid_of(opid) == Some(std::process::id()) {
            return 0;
        }
        kill_stale(env, opid);
    }
    let _ = fs::remove_file(pid_file(env));
    ensure_reset_stale_fake(env);
    if cfg!(test) {
        return 0;
    }
    let exe = std::env::current_exe().unwrap_or_else(|_| env.mod_dir.join("bin/menghua_core"));
    let log = env
        .log_dir
        .join("low_batt.log");
    let out = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
        .map(std::process::Stdio::from)
        .unwrap_or_else(|_| std::process::Stdio::null());
    let child = Command::new(exe)
        .arg("low-batt")
        .arg("--parent")
        .arg(std::process::id().to_string())
        .env("MODDIR", &env.mod_dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(out)
        .spawn();
    if let Ok(c) = child {
        let _ = fs::write(pid_file(env), format!("{}\n", c.id()));
        0
    } else {
        1
    }
}

/// 停止低电驻留守护并恢复真实电量（对齐 `low_batt_hold_stop`）。
pub fn stop(env: &SysEnv, xml: &Path) {
    if let Some(opid) = read_pid_file(env) {
        kill_stale(env, opid);
    }
    let _ = fs::remove_file(pid_file(env));
    if applied(env) {
        let _ = native_restore(env, xml);
    }
    if battery_cmd_with(env, &dumpsys_bin(), &["reset"]) || env.dry_run {
        let _ = fs::remove_file(faked_marker(env));
    }
}
