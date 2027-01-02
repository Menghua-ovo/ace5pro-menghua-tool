// SPDX-License-Identifier: GPL-2.0-only
// V3.6.0 F04：全端 8 大子系统统一接管归属只读总表（复用既有探测与冲突扫描器，零重复造轮子）。

use std::path::Path;
use std::process::Command;

use crate::config::load_config_and_policy;
use crate::conflicts::{scan_conflicts, ConflictEntry, ConflictReport};
use crate::control::parse_pps_unlock_stat;
use crate::sys::{
    check_pid_file_role, controlled_votables_released, cvchg_loaded, cvchg_module_owned, find_cmd,
    find_module_pids_fast, is_mmi_bind_mounted, parse_i64_strict, parse_kernel_bool, read_full,
    read_trimmed, SysEnv,
};

use super::timeline::sanitize_tl_field;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OwnershipRow {
    pub id: &'static str,
    pub requested: u8,
    pub applied: u8,
    pub observed: &'static str,
    pub cleanup_pending: u8,
    pub restore_unconfirmed: u8,
    pub owner: String,
    pub note: String,
}

/// 解析 9 列 `pps_unlock_stat` 的第 9 列 `restore_unconfirmed`（兼容旧 8 列输出返回 0）。
pub(crate) fn parse_pps_restore_unconfirmed(raw: &str) -> u8 {
    let parts: Vec<&str> = raw.split_whitespace().collect();
    u8::from(
        parts
            .get(8)
            .and_then(|s| parse_i64_strict(s))
            .is_some_and(|v| v != 0),
    )
}

fn find_domain_conflict<'a>(rep: &'a ConflictReport, domain: &str) -> Option<&'a ConflictEntry> {
    rep.conflicts
        .iter()
        .find(|c| c.domains.contains(&domain) && !c.acked && !c.our_yielded)
        .or_else(|| rep.conflicts.iter().find(|c| c.domains.contains(&domain)))
}

fn format_owner_external(id: &str) -> String {
    format!("external:{}", sanitize_tl_field(id))
}

fn read_watchdog_active(env: &SysEnv) -> bool {
    let Some(wd) = read_full(&env.log_dir.join(".watchdog")) else {
        return false;
    };
    let mut tripped_at: i64 = 0;
    let mut cooldown: i64 = 0;
    let mut until_mono: i64 = 0;
    for line in wd.lines() {
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "tripped_at" => tripped_at = v.trim().parse().unwrap_or(0),
                "cooldown" => cooldown = v.trim().parse().unwrap_or(0),
                "until_mono" => until_mono = v.trim().parse().unwrap_or(0),
                _ => {}
            }
        }
    }
    let now_s = (crate::sys::now_ms() / 1000) as i64;
    let until = if until_mono > 0 {
        until_mono
    } else {
        tripped_at.saturating_add(cooldown)
    };
    until > now_s && (until_mono > 0 || (tripped_at > 0 && cooldown > 0))
}

pub(crate) fn collect_ownership(env: &SysEnv) -> Vec<OwnershipRow> {
    let (cfg, policy) = load_config_and_policy(env);
    let pids = find_module_pids_fast(env);
    let hook_ld = cvchg_loaded(env);
    let conflicts = scan_conflicts(env);
    let mod_dir_str = env.mod_dir.to_string_lossy();
    let my_pid = std::process::id();

    let mut rows = Vec::with_capacity(8);

    // 1. charging（恒压控充主引擎）
    {
        let puc_stat = read_trimmed(&env.cvchg_param_dir.join("puc_stat")).unwrap_or_default();
        let puc_ok = {
            let parts: Vec<&str> = puc_stat.split_whitespace().collect();
            parts.len() >= 4 && parts[2] == "1" && parts[3] == "0"
        };
        let ko_fb = !(hook_ld && puc_ok);
        let wd_active = read_watchdog_active(env);
        let vot_released = controlled_votables_released(env);
        let requested = cfg.charge_enable;
        let applied = u8::from(pids.ctl_pid != 0 || (requested == 1 && (pids.svc_pid != 0 || hook_ld)));
        let cleanup_pending = u8::from(
            requested == 0
                && (!vot_released
                    || (hook_ld && cvchg_module_owned(env))
                    || env.state_file().is_file()),
        );
        let restore_unconfirmed = u8::from(requested == 0 && !vot_released);
        let conf_entry = find_domain_conflict(&conflicts, "charging");
        let (observed, owner, mut note) = if let Some(c) = conf_entry.filter(|c| !c.our_yielded && !c.acked) {
            (
                "conflict",
                format_owner_external(&c.id),
                format!("检测到充电模块冲突 {}", c.id),
            )
        } else if requested == 0 {
            if let Some(c) = conf_entry {
                (
                    "deferred",
                    format_owner_external(&c.id),
                    format!("已让渡给外部模块 {}", c.id),
                )
            } else if cleanup_pending == 1 {
                (
                    "degraded",
                    "tempo".to_string(),
                    "已关闭充控但仍有残留投票或内核钩子待释放".to_string(),
                )
            } else {
                ("off", "stock".to_string(), "充电接管总开关已关闭".to_string())
            }
        } else if wd_active {
            ("degraded", "tempo".to_string(), "看门狗冷却保护中".to_string())
        } else if ko_fb {
            (
                "degraded",
                "tempo".to_string(),
                "内核钩子未就绪，用户态降级".to_string(),
            )
        } else if pids.ctl_pid != 0 {
            ("ok", "tempo".to_string(), "控充主引擎活跃接管中".to_string())
        } else if pids.svc_pid != 0 {
            ("idle", "tempo".to_string(), "守护待命等待接入快充".to_string())
        } else {
            ("unknown", "none".to_string(), "守护未运行".to_string())
        };
        if is_mmi_bind_mounted(env)
            && (cfg.charge_limit_enable == 1
                || (cfg.night_mode_enable == 1 && cfg.night_hold_soc >= 70))
        {
            note.push_str("（mmi_charging_enable 被外部只读挂载遮蔽，非旁路态停充受限）");
        }
        rows.push(OwnershipRow {
            id: "charging",
            requested,
            applied,
            observed,
            cleanup_pending,
            restore_unconfirmed,
            owner,
            note,
        });
    }

    // 2. pps55w（免 DTBO 55W PPS / Hook G，含 9 列 restore_unconfirmed）
    {
        let pps_raw =
            read_trimmed(&env.cvchg_param_dir.join("pps_unlock_stat")).unwrap_or_default();
        let pps_stat = parse_pps_unlock_stat(&pps_raw);
        let hook_pps_on = parse_kernel_bool(
            &read_trimmed(&env.cvchg_param_dir.join("pps_unlock_55w")).unwrap_or_default(),
        );
        let restore_unconfirmed = parse_pps_restore_unconfirmed(&pps_raw);
        let canary = pps_stat.is_some_and(|s| s.canary);
        let dtbo = crate::dtbo::read_dtbo_caps(env);
        let requested = u8::from(
            cfg.charge_enable == 1
                && cfg.pps_enable == 1
                && cfg.pps_5a_enable == 1
                && cfg.pps_55w_ko_enable == 1,
        );
        let applied = u8::from(hook_pps_on || pps_stat.is_some_and(|s| s.active));
        let cleanup_pending = u8::from(requested == 0 && applied == 1);
        let (observed, owner, note) = if restore_unconfirmed == 1 || canary {
            (
                "degraded",
                "tempo".to_string(),
                if restore_unconfirmed == 1 {
                    "Hook G 还原未确认，已熔断禁写".to_string()
                } else {
                    "Hook G 金丝雀触发，已保护性降级".to_string()
                },
            )
        } else if dtbo.pps_5a == Some(true) || !policy.pps_55w_unlockable {
            (
                "deferred",
                "stock".to_string(),
                "DTBO 原生支持 5A 或无需 Hook G".to_string(),
            )
        } else if requested == 0 {
            ("off", "stock".to_string(), "免 DTBO 55W 补丁未启用".to_string())
        } else if applied == 1
            && pps_stat.is_some_and(|s| s.is_ready_for_target(policy.pps_ibat_over_target_ma()))
        {
            ("ok", "tempo".to_string(), "Hook G 55W PPS 运行中".to_string())
        } else if hook_ld {
            ("idle", "tempo".to_string(), "KO 就绪，接入 5A PPS 自动激活".to_string())
        } else {
            (
                "degraded",
                "stock".to_string(),
                "cvchg.ko 未加载，无法激活 Hook G".to_string(),
            )
        };
        rows.push(OwnershipRow {
            id: "pps55w",
            requested,
            applied,
            observed,
            cleanup_pending,
            restore_unconfirmed,
            owner,
            note,
        });
    }

    // 3. zram（ZRAM 与内置/外部 LZ4KDS）
    {
        let lz4kds = crate::zram::detect_lz4kds(env);
        let zram_root = Path::new(crate::zram::ZRAM_ROOT);
        let zram_bytes = read_trimmed(&zram_root.join("disksize"))
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);
        let zram_active = crate::zram::compute_zram_active(
            zram_bytes,
            env.dry_run || crate::zram::swap_active(),
        );
        let zram_mb = zram_bytes / (1024 * 1024);
        let comp = read_trimmed(&zram_root.join("comp_algorithm")).unwrap_or_default();
        let zram_algo_active = comp
            .split_whitespace()
            .find(|s| s.starts_with('['))
            .map(|s| s.trim_matches(|c| c == '[' || c == ']').to_string())
            .unwrap_or_default();
        let zram_managed = cfg.zram_enable == 1
            && zram_active == 1
            && zram_mb == cfg.zram_size_mb
            && (zram_algo_active == cfg.zram_algo || zram_algo_active.is_empty());
        let requested = u8::from(cfg.zram_enable == 1 || lz4kds.builtin_preinit_enabled);
        let cleanup_pending = u8::from(
            crate::zram_lz4kds::refresh_pending_path(env).is_file()
                || (requested == 0 && crate::zram::managed_marker(env).is_file()),
        );
        let conf_entry = find_domain_conflict(&conflicts, "zram");
        let (applied, observed, owner, note) = if lz4kds.module_active {
            let ext_id = lz4kds
                .external_module_id
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or("lz4kds");
            let obs = if cfg.zram_enable == 1 {
                "conflict"
            } else {
                "deferred"
            };
            (
                0,
                obs,
                format_owner_external(ext_id),
                format!("外部 LZ4KDS 模块接管 ({})", ext_id),
            )
        } else if let Some(c) = conf_entry {
            let obs = if c.our_yielded { "deferred" } else { "conflict" };
            (
                0,
                obs,
                format_owner_external(&c.id),
                format!("检测到 ZRAM 模块冲突 {}", c.id),
            )
        } else if lz4kds.builtin_preinit_enabled {
            let active = lz4kds.algo_present || lz4kds.sddc_present;
            (
                1,
                if active { "ok" } else { "idle" },
                "builtin".to_string(),
                if active {
                    "内置 LZ4KDS + SDDC 运行中".to_string()
                } else {
                    "内置 LZ4KDS 已部署，重启生效".to_string()
                },
            )
        } else if cfg.zram_enable == 1 {
            (
                u8::from(zram_active == 1),
                if zram_managed {
                    "ok"
                } else if zram_active == 1 {
                    "degraded"
                } else {
                    "idle"
                },
                "tempo".to_string(),
                if zram_managed {
                    format!("{} {}MB 运行中", cfg.zram_algo, cfg.zram_size_mb)
                } else {
                    "等待重建或与当前 swap 参数未对齐".to_string()
                },
            )
        } else {
            (0, "off", "stock".to_string(), "保持系统默认 ZRAM".to_string())
        };
        rows.push(OwnershipRow {
            id: "zram",
            requested,
            applied,
            observed,
            cleanup_pending,
            restore_unconfirmed: 0,
            owner,
            note,
        });
    }

    // 4. touch（触控采样率与 24811 XML 覆盖）
    {
        let mut touch_applied = 0u8;
        let mut touch_note = String::new();
        if let Some(tt) = read_full(&env.log_dir.join(".touch_state")) {
            for line in tt.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    match k.trim() {
                        "applied" => touch_applied = v.trim().parse().unwrap_or(0),
                        "note" => touch_note = v.trim().to_string(),
                        _ => {}
                    }
                }
            }
        }
        let requested = cfg.touch_enable;
        let cleanup_pending = u8::from(requested == 0 && touch_applied == 1);
        let restore_unconfirmed = u8::from(touch_note == "restore_failed");
        let conf_entry = find_domain_conflict(&conflicts, "touch");
        let (observed, owner, note) = if let Some(c) = conf_entry.filter(|c| !c.our_yielded && !c.acked) {
            (
                "conflict",
                format_owner_external(&c.id),
                format!("检测到触控模块冲突 {}", c.id),
            )
        } else if restore_unconfirmed == 1 {
            (
                "degraded",
                "tempo".to_string(),
                "触控节点还原失败，请检查权限或重启".to_string(),
            )
        } else if requested == 0 {
            if let Some(c) = conf_entry {
                (
                    "deferred",
                    format_owner_external(&c.id),
                    format!("已让渡给外部模块 {}", c.id),
                )
            } else {
                ("off", "stock".to_string(), "触控调优未启用".to_string())
            }
        } else if touch_applied == 1 {
            (
                "ok",
                "tempo".to_string(),
                format!("触控 {}Hz 生效中", cfg.touch_rate),
            )
        } else {
            (
                "idle",
                "tempo".to_string(),
                if touch_note.is_empty() {
                    "已配置，待节点应用".to_string()
                } else {
                    touch_note
                },
            )
        };
        rows.push(OwnershipRow {
            id: "touch",
            requested,
            applied: touch_applied,
            observed,
            cleanup_pending,
            restore_unconfirmed,
            owner,
            note,
        });
    }

    // 5. jierong（电池解容关机/截止电压）
    {
        let uv_conf = crate::ddrc::uv_conflict(env);
        let ddrc = crate::ddrc::probe_ddrc_summary(env);
        let restore_target = crate::ddrc::effective_restore_target_mv(env, &ddrc);
        let eff_uv = read_full(&env.vot_dir.join("GAUGE_SHUTDOWN_VOLTAGE/status"))
            .and_then(|s| crate::batt_health::parse_votable_effective_mv(&s))
            .map(|v| v as i64);
        let requested = cfg.shutdown_enable;
        let applied = u8::from(
            requested == 1 && eff_uv.is_some_and(|v| v == cfg.gauge_shutdown_voltage),
        );
        let cleanup_pending =
            u8::from(requested == 0 && eff_uv.is_some_and(|v| v > 0 && v < restore_target));
        let restore_unconfirmed = cleanup_pending;
        let conf_entry = find_domain_conflict(&conflicts, "jierong");
        let (observed, owner, note) = if uv_conf != "none" {
            (
                "conflict",
                format_owner_external(uv_conf),
                format!("检测到外部解容冲突 {}", uv_conf),
            )
        } else if let Some(c) = conf_entry.filter(|c| !c.our_yielded && !c.acked) {
            (
                "conflict",
                format_owner_external(&c.id),
                format!("检测到解容模块冲突 {}", c.id),
            )
        } else if requested == 0 {
            if restore_unconfirmed == 1 {
                (
                    "degraded",
                    "tempo".to_string(),
                    format!("已关闭解容但内核仍为 {}mV", eff_uv.unwrap_or(0)),
                )
            } else if let Some(c) = conf_entry {
                (
                    "deferred",
                    format_owner_external(&c.id),
                    format!("已让渡给外部模块 {}", c.id),
                )
            } else {
                ("off", "stock".to_string(), "未启用软件解容".to_string())
            }
        } else if applied == 1 {
            (
                "ok",
                "tempo".to_string(),
                format!("关机门槛 {}mV 已同步", cfg.gauge_shutdown_voltage),
            )
        } else {
            (
                "idle",
                "tempo".to_string(),
                "已启用解容，待电压门槛核验".to_string(),
            )
        };
        rows.push(OwnershipRow {
            id: "jierong",
            requested,
            applied,
            observed,
            cleanup_pending,
            restore_unconfirmed,
            owner,
            note,
        });
    }

    // 6. low_batt（防低电强制超级省电）
    {
        let super_ps_applied = env.log_dir.join(".devicepolicy.applied").is_file();
        let super_ps_backup = env.log_dir.join("devicepolicy.orig.xml").is_file()
            || env.log_dir.join(".devicepolicy.orig").is_file();
        let live_lb_pid = check_pid_file_role(
            &env.log_dir.join(".low_batt.pid"),
            &mod_dir_str,
            "low-batt",
            my_pid,
        );
        let requested = cfg.low_batt_hold_enable;
        let applied = u8::from(super_ps_applied || live_lb_pid != 0);
        let cleanup_pending = u8::from(requested == 0 && applied == 1);
        let restore_unconfirmed = u8::from(super_ps_applied && !super_ps_backup);
        let (observed, owner, note) = if restore_unconfirmed == 1 {
            (
                "degraded",
                "tempo".to_string(),
                "已改写策略但缺失原始 devicepolicy 备份".to_string(),
            )
        } else if requested == 0 && applied == 0 {
            ("off", "stock".to_string(), "防低电超级省电未启用".to_string())
        } else if cleanup_pending == 1 {
            (
                "degraded",
                "tempo".to_string(),
                "配置已关闭但策略/守护残留待恢复".to_string(),
            )
        } else if applied == 1 {
            (
                "ok",
                "tempo".to_string(),
                format!("{} 模式运行中", cfg.low_batt_hold_mode),
            )
        } else {
            ("idle", "tempo".to_string(), "已启用，待下发策略".to_string())
        };
        rows.push(OwnershipRow {
            id: "low_batt",
            requested,
            applied,
            observed,
            cleanup_pending,
            restore_unconfirmed,
            owner,
            note,
        });
    }

    // 7. volume（媒体音量总阶数）
    {
        let media_managed = env.mod_dir.join("system.prop").is_file();
        let media_raw = Command::new(find_cmd("getprop"))
            .arg("ro.config.media_vol_steps")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        let media_active = media_raw.parse::<i64>().map(|n| n + 1).unwrap_or(0);
        let requested = u8::from(cfg.media_volume_steps > 0);
        let applied = u8::from(media_managed);
        let cleanup_pending = u8::from(requested == 0 && media_managed);
        let conf_entry = find_domain_conflict(&conflicts, "volume");
        let (observed, owner, note) = if let Some(c) = conf_entry.filter(|c| !c.our_yielded && !c.acked) {
            (
                "conflict",
                format_owner_external(&c.id),
                format!("检测到音量模块冲突 {}", c.id),
            )
        } else if requested == 0 {
            if let Some(c) = conf_entry {
                (
                    "deferred",
                    format_owner_external(&c.id),
                    format!("已让渡给外部模块 {}", c.id),
                )
            } else {
                ("off", "stock".to_string(), "保持系统默认音量阶数".to_string())
            }
        } else if media_managed && media_active == cfg.media_volume_steps {
            (
                "ok",
                "tempo".to_string(),
                format!("{} 阶媒体音量已生效", cfg.media_volume_steps),
            )
        } else if media_managed {
            (
                "idle",
                "tempo".to_string(),
                format!("已写入 {} 阶，重启生效", cfg.media_volume_steps),
            )
        } else {
            ("idle", "tempo".to_string(), "尚未生成 system.prop".to_string())
        };
        rows.push(OwnershipRow {
            id: "volume",
            requested,
            applied,
            observed,
            cleanup_pending,
            restore_unconfirmed: 0,
            owner,
            note,
        });
    }

    // 8. display_oc（亮屏/解锁高刷超频恢复）
    {
        let doc_state = crate::display_oc::read_state(env);
        let doc_running = crate::display_oc::running(env);
        let requested = cfg.display_oc_restore_enable;
        let applied = u8::from(doc_running);
        let cleanup_pending = u8::from(requested == 0 && doc_running);
        let ext_oc_active = doc_state
            .last_result
            .starts_with("skip:external_oc_daemon")
            || (cfg!(test) && env.log_dir.join(".mock_ext_oc").is_file())
            || (!cfg!(test) && crate::display_oc::detect_external_oc_daemon().is_some());
        let (observed, owner, note) = if ext_oc_active {
            (
                "deferred",
                "external:oc_daemon".to_string(),
                "检测到外部屏幕超频守护活跃，本模块自动让渡".to_string(),
            )
        } else if requested == 0 {
            ("off", "stock".to_string(), "高刷自动恢复未启用".to_string())
        } else if doc_running {
            (
                "ok",
                "tempo".to_string(),
                format!("守护运行中，最近结果 {}", doc_state.last_result),
            )
        } else {
            ("idle", "tempo".to_string(), "已启用，守护待拉起".to_string())
        };
        rows.push(OwnershipRow {
            id: "display_oc",
            requested,
            applied,
            observed,
            cleanup_pending,
            restore_unconfirmed: 0,
            owner,
            note,
        });
    }

    rows
}

pub(crate) fn cmd_ownership(env: &SysEnv) -> (i32, String) {
    let rows = collect_ownership(env);
    let mut out = String::with_capacity(512);
    out.push_str("RESULT=ok\n");
    out.push_str(&format!("OWN_COUNT={}\n", rows.len()));
    for (i, r) in rows.iter().enumerate() {
        out.push_str(&format!(
            "OWN_{}={}|{}|{}|{}|{}|{}|{}|{}\n",
            i + 1,
            sanitize_tl_field(r.id),
            r.requested,
            r.applied,
            sanitize_tl_field(r.observed),
            r.cleanup_pending,
            r.restore_unconfirmed,
            sanitize_tl_field(&r.owner),
            sanitize_tl_field(&r.note),
        ));
    }
    (0, out)
}
