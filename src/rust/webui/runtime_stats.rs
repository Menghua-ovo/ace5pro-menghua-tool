// SPDX-License-Identifier: GPL-2.0-only
// V3.5.3 W4 F07：5 大子系统运行期轻量计数器面（自证后台零跑电，全量 boot_id 隔离，零额外待机写盘）。

use std::collections::HashMap;
use std::path::Path;

use crate::config::load_config_and_policy;
use crate::sys::{
    check_pid_file_role, find_module_pids_fast, read_full, uptime_secs, write_atomic, SysEnv,
};

use super::timeline::sanitize_tl_field;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RuntimeStatRow {
    pub id: &'static str,
    pub running: u8,
    pub pid: u32,
    pub primary: u64,
    pub skips: u64,
    pub writes: u64,
    pub note: String,
}

/// 原子写入带 `boot_id` 标记的轻量 KV 计数器文件（全部落于 `logs/.*`，天然受 `storage.rs` 豁免）。
pub(crate) fn write_boot_kv_stats(
    path: &Path,
    boot_id: &str,
    nums: &[(&str, u64)],
    extra: &[(&str, &str)],
) -> bool {
    let mut body = String::with_capacity(128);
    body.push_str("boot_id=");
    body.push_str(boot_id);
    body.push('\n');
    for &(k, v) in nums {
        body.push_str(k);
        body.push('=');
        body.push_str(&v.to_string());
        body.push('\n');
    }
    for &(k, v) in extra {
        body.push_str(k);
        body.push('=');
        body.push_str(&sanitize_tl_field(v));
        body.push('\n');
    }
    write_atomic(path, &body, 0o644, false).is_ok()
}

/// 读取带 `boot_id` 校验的 KV 统计文件；若文件缺失或 `boot_id` 与当前开机不一致返回 `None`。
pub(crate) fn read_boot_kv_stats(
    path: &Path,
    expected_boot_id: &str,
) -> Option<HashMap<String, String>> {
    let text = read_full(path)?;
    let mut map = HashMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    let bid = map.get("boot_id").map(String::as_str).unwrap_or("");
    if expected_boot_id.is_empty() || bid == expected_boot_id {
        Some(map)
    } else {
        None
    }
}

fn read_plain_kv(path: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Some(text) = read_full(path) {
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                map.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    map
}

fn kv_u64(map: &Option<HashMap<String, String>>, key: &str) -> u64 {
    map.as_ref()
        .and_then(|m| m.get(key))
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0)
}

fn map_u64(map: &HashMap<String, String>, key: &str) -> u64 {
    map.get(key)
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0)
}

/// 采集 5 大子系统运行期轻量计数器（顺序固定：`service`, `charging`, `touch`, `display_oc`, `low_batt`）。
pub(crate) fn collect_runtime_stats(env: &SysEnv) -> (String, u64, [RuntimeStatRow; 5]) {
    let boot_id = crate::zram::boot_id(env);
    let uptime = uptime_secs().map_or(0, |v| if v > 0.0 { v as u64 } else { 0 });
    let (cfg, _) = load_config_and_policy(env);
    let pids = find_module_pids_fast(env);
    let md = env.mod_dir.to_string_lossy();
    let my_pid = std::process::id();

    // 1. service
    let svc_kv = read_boot_kv_stats(&env.svc_stats_file(), &boot_id);
    let svc_wakes = kv_u64(&svc_kv, "epoll_wakes");
    let svc_spawns = kv_u64(&svc_kv, "ctl_spawns");
    let svc_reloads = kv_u64(&svc_kv, "conf_reloads");
    let svc_skips = kv_u64(&svc_kv, "skips");
    let svc_writes = svc_spawns.saturating_add(svc_reloads);
    let svc_running = u8::from(pids.svc_pid != 0);
    let svc_note = if svc_running == 1 {
        format!(
            "epoll 阻塞零周期唤醒（拉起子控 {} / 重载配置 {}）",
            svc_spawns, svc_reloads
        )
    } else {
        "主守护未运行".to_string()
    };

    // 2. charging
    let ctl_running = u8::from(pids.ctl_pid != 0);
    let (chg_ticks, chg_skips, chg_writes, chg_note) = if ctl_running == 1 {
        let st = read_plain_kv(&env.state_file());
        let ticks = map_u64(&st, "STAT_TICKS");
        let skips = map_u64(&st, "STAT_SKIPS");
        let writes = map_u64(&st, "STAT_WRITES");
        let phase = st.get("PHASE").map(String::as_str).unwrap_or("active");
        (
            ticks,
            skips,
            writes,
            format!("有线控流运行中（phase={} · 幂等/零fork跳过 {}）", phase, skips),
        )
    } else {
        let last = read_boot_kv_stats(&env.ctl_last_stats_file(), &boot_id);
        let ticks = kv_u64(&last, "ticks");
        let skips = kv_u64(&last, "skips");
        let writes = kv_u64(&last, "writes");
        let note = if cfg.charge_enable != 1 {
            "充控总开关已关闭（0 唤醒 0 写盘）".to_string()
        } else if last.is_some() && (ticks > 0 || skips > 0 || writes > 0) {
            format!(
                "当前未插电 0.00% 休眠 · 上次会话累计跳过 {} 次 / 写节点 {} 次",
                skips, writes
            )
        } else {
            "当前未插电 0.00% 休眠（本轮开机尚未接入快充）".to_string()
        };
        (ticks, skips, writes, note)
    };

    // 3. touch
    let touch_kv = read_boot_kv_stats(&env.log_dir.join(".touch_state"), &boot_id);
    let touch_polls = kv_u64(&touch_kv, "stat_polls");
    let touch_skips = kv_u64(&touch_kv, "stat_skips");
    let touch_writes = kv_u64(&touch_kv, "stat_writes");
    let touch_running = u8::from(pids.touch_pid != 0);
    let touch_note = if touch_running == 1 {
        if cfg.touch_enable == 0 && cfg.app_charge_enable == 0 {
            "空载 5s 静默休眠（0 fork / 0 写盘）".to_string()
        } else {
            format!("触控循环就绪（零开销跳过 {} / 写寄存器 {}）", touch_skips, touch_writes)
        }
    } else {
        "触控循环未运行".to_string()
    };

    // 4. display_oc
    let doc_pid = crate::display_oc::running_pid(env);
    let doc_running = u8::from(doc_pid != 0);
    let doc_kv = read_boot_kv_stats(&env.display_oc_stats_file(), &boot_id);
    let doc_polls = kv_u64(&doc_kv, "polls");
    let doc_zero_fork = kv_u64(&doc_kv, "zero_fork_polls");
    let doc_kicks = kv_u64(&doc_kv, "kicks");
    let doc_note = if doc_running == 1 {
        format!(
            "高刷恢复守护运行中（零fork保活 {} / 切频 {}）",
            doc_zero_fork, doc_kicks
        )
    } else if cfg.display_oc_restore_enable == 0 {
        "高刷恢复未启用（零常驻进程）".to_string()
    } else {
        "高刷恢复守护待启动".to_string()
    };

    // 5. low_batt
    let lb_pid = check_pid_file_role(&env.log_dir.join(".low_batt.pid"), &md, "low-batt", my_pid);
    let lb_running = u8::from(lb_pid != 0);
    let lb_kv = read_boot_kv_stats(&env.low_batt_stats_file(), &boot_id);
    let lb_checks = kv_u64(&lb_kv, "checks");
    let lb_skips = kv_u64(&lb_kv, "skips");
    let lb_ops = kv_u64(&lb_kv, "ops");
    let lb_note = if lb_running == 1 {
        format!("dumpsys 低电守护运行中（跳过 {} / 操作 {}）", lb_skips, lb_ops)
    } else if cfg.low_batt_hold_enable == 1 && cfg.low_batt_hold_mode != "dumpsys"
        || crate::low_batt::applied(env)
    {
        "native 静态策略已生效（零常驻进程）".to_string()
    } else {
        "防超级省电未启用（零常驻进程）".to_string()
    };

    let rows = [
        RuntimeStatRow {
            id: "service",
            running: svc_running,
            pid: pids.svc_pid,
            primary: svc_wakes,
            skips: svc_skips,
            writes: svc_writes,
            note: sanitize_tl_field(&svc_note),
        },
        RuntimeStatRow {
            id: "charging",
            running: ctl_running,
            pid: pids.ctl_pid,
            primary: chg_ticks,
            skips: chg_skips,
            writes: chg_writes,
            note: sanitize_tl_field(&chg_note),
        },
        RuntimeStatRow {
            id: "touch",
            running: touch_running,
            pid: pids.touch_pid,
            primary: touch_polls,
            skips: touch_skips,
            writes: touch_writes,
            note: sanitize_tl_field(&touch_note),
        },
        RuntimeStatRow {
            id: "display_oc",
            running: doc_running,
            pid: doc_pid,
            primary: doc_polls,
            skips: doc_zero_fork,
            writes: doc_kicks,
            note: sanitize_tl_field(&doc_note),
        },
        RuntimeStatRow {
            id: "low_batt",
            running: lb_running,
            pid: lb_pid,
            primary: lb_checks,
            skips: lb_skips,
            writes: lb_ops,
            note: sanitize_tl_field(&lb_note),
        },
    ];
    (boot_id, uptime, rows)
}

pub fn cmd_runtime_stats(env: &SysEnv) -> (i32, String) {
    let (boot_id, uptime, rows) = collect_runtime_stats(env);
    let mut out = String::with_capacity(512);
    out.push_str("RESULT=ok\n");
    out.push_str(&format!("BOOT_ID={}\n", sanitize_tl_field(&boot_id)));
    out.push_str(&format!("UPTIME_SEC={}\n", uptime));
    out.push_str("RT_COUNT=5\n");
    for (idx, r) in rows.iter().enumerate() {
        out.push_str(&format!(
            "RT_{}={}|{}|{}|{}|{}|{}|{}\n",
            idx + 1,
            r.id,
            r.running,
            r.pid,
            r.primary,
            r.skips,
            r.writes,
            sanitize_tl_field(&r.note),
        ));
    }
    (0, out)
}
