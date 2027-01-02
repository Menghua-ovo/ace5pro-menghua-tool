// SPDX-License-Identifier: GPL-2.0-only
// WebUI 配置事务写入与策略裁决命令：set_conf / reset_conf / set_hook / proto_preset /
// charge_limit_temp_full / conflict_resolve / zram_lz4kds_enable / zram_lz4kds_disable。

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::config::{conf_update_keys, conf_write_default, load_config_and_policy, Config};
use crate::device::DevicePolicy;
use crate::sys::{
    clear_all_forces_unlocked, clear_control_forces_unlocked, clear_kernel_hooks,
    clear_wired_boost_forces_unlocked, cvchg_loaded, epoch_secs, find_cmd, find_module_pids_fast,
    ht_hold_clear, kill_module_procs, read_battery_log, read_full, read_trimmed,
    shell_temp_inject_clear, sync_plc_force_buck_unlocked, sync_protocol_disables_unlocked,
    write_atomic, write_raw_line, DirLock, SysEnv,
};
use crate::uv_unlock::{evaluate_uv_conf_guard, UvConfGuardDecision, UvConfGuardInput};

use super::timeline::sanitize_tl_field;
use super::{err_out, ht_hold_status, read_log_phase_flags};

#[derive(Clone, Debug, PartialEq, Eq)]
struct ConfTxn {
    epoch: u64,
    entries: Vec<(String, String, String)>, // (key, old_val, new_val)
}

fn canonical_conf_key(raw: &str) -> String {
    match raw.trim() {
        "CAP_MAX" => "UFCS_CAP_MAX".to_string(),
        "PPS_55W_UNLOCK" => "PPS_55W_KO_ENABLE".to_string(),
        other => other.to_string(),
    }
}

fn config_kv_ordered(cfg: &Config) -> Vec<(String, String)> {
    let mut out = Vec::with_capacity(96);
    for line in cfg.emit_cfg_kv().lines() {
        if let Some((k, v)) = line.split_once('=') {
            if let Some(key) = k.strip_prefix("CFG_") {
                out.push((key.to_string(), v.to_string()));
            }
        }
    }
    out
}

fn config_kv_map(cfg: &Config) -> HashMap<String, String> {
    config_kv_ordered(cfg).into_iter().collect()
}

fn write_conf_txn(env: &SysEnv, entries: &[(String, String, String)]) -> bool {
    if entries.is_empty() {
        return true;
    }
    let ep = epoch_secs();
    let mut body = String::with_capacity(32 + entries.len() * 48);
    body.push_str(&format!("TXN|{}|{}\n", ep, entries.len()));
    for (k, old_v, new_v) in entries {
        body.push_str(&format!(
            "K|{}|{}|{}\n",
            sanitize_tl_field(k),
            sanitize_tl_field(old_v),
            sanitize_tl_field(new_v)
        ));
    }
    write_atomic(&env.last_conf_txn_file(), &body, 0o644, false).is_ok()
}

fn read_conf_txn(env: &SysEnv) -> Option<ConfTxn> {
    let text = read_full(&env.last_conf_txn_file())?;
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let head = lines.next()?;
    let hparts: Vec<&str> = head.split('|').collect();
    if hparts.len() < 3 || hparts[0] != "TXN" {
        return None;
    }
    let epoch = hparts[1].parse::<u64>().ok()?;
    let mut entries = Vec::new();
    for l in lines {
        let parts: Vec<&str> = l.split('|').collect();
        if parts.len() == 4 && parts[0] == "K" && !parts[1].is_empty() {
            entries.push((
                parts[1].to_string(),
                parts[2].to_string(),
                parts[3].to_string(),
            ));
        }
    }
    if entries.is_empty() {
        return None;
    }
    Some(ConfTxn { epoch, entries })
}

fn find_txn_conflicts(env: &SysEnv, txn: &ConfTxn) -> Vec<String> {
    let (cur_cfg, _) = load_config_and_policy(env);
    let cur_map = config_kv_map(&cur_cfg);
    let mut conflicts = Vec::new();
    for (k, _old_v, new_v) in &txn.entries {
        if cur_map.get(k).map(String::as_str) != Some(new_v.as_str()) {
            conflicts.push(k.clone());
        }
    }
    conflicts
}

fn extract_kv_line<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == key {
                return Some(v.trim());
            }
        }
    }
    None
}

/// Prefer lightweight `.state` file to check controller high-temp phase (avoids scanning
/// up to 512 KB `cvchg.log` on `set_conf` / `reset_conf`), falling back to log scan only if `.state` is absent.
pub(crate) fn read_ht_active_fast(env: &SysEnv, ctl_pid: u32) -> bool {
    if ctl_pid == 0 {
        return false;
    }
    if let Some(st_text) = read_full(&env.state_file()) {
        for line in st_text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == "PHASE" {
                    return v.trim() == "high_temp";
                }
            }
        }
        return false;
    }
    read_log_phase_flags(&env.log_file()).1
}


pub fn cmd_set_conf(env: &SysEnv, args: &[String]) -> (i32, String) {
    if args.is_empty() {
        return (1, err_out("invalid_arg", Some("empty_args")));
    }
    let _lock = match DirLock::acquire(env.conf_lock_dir(), 40) {
        Some(l) => l,
        None => return (1, err_out("lock_busy", None)),
    };
    set_conf_unlocked(env, args, true)
}

/// 已持有 `conf_lock_dir` 锁的 `set_conf` 核心实现（供 `cmd_set_conf` 与 `cmd_conf_undo` 共用，
/// 彻底消除 `conf_undo` 同进程重入 `DirLock` 自锁及检查-写入 TOCTOU 竞态）。
fn set_conf_unlocked(env: &SysEnv, args: &[String], record_txn: bool) -> (i32, String) {
    if args.is_empty() {
        return (1, err_out("invalid_arg", Some("empty_args")));
    }
    // `UV_FORCE=1` 是解容事务放行开关，绝不落盘（否则 check-conf 会报 unknown_key）。
    let mut uv_force = std::env::var("UV_FORCE").ok().as_deref() == Some("1");
    let mut conf_pairs: Vec<String> = Vec::new();
    for a in args {
        if let Some((k, v)) = a.split_once('=') {
            if k == "UV_FORCE" {
                if v == "1" {
                    uv_force = true;
                }
                continue;
            }
        }
        conf_pairs.push(a.clone());
    }
    if conf_pairs.is_empty() {
        return (1, err_out("invalid_arg", Some("empty_args")));
    }

    let (mut cfg, mut policy) = load_config_and_policy(env);
    let old_map = if record_txn {
        config_kv_map(&cfg)
    } else {
        HashMap::new()
    };
    let old_charge_enable = cfg.charge_enable;
    let old_shutdown_enable = cfg.shutdown_enable;
    let old_shutdown_term_enable = cfg.shutdown_term_enable;
    let old_gauge_shutdown = cfg.gauge_shutdown_voltage;
    let old_gauge_term = cfg.gauge_term_voltage;
    let old_ufcs = cfg.ufcs_enable;
    let old_vooc = cfg.vooc_enable;
    let old_pps = cfg.pps_enable;
    let old_svooc_cv = cfg.svooc_cv_enable;
    let old_svooc_cap = cfg.svooc_cap_max;
    let old_bypass_buck = cfg.bypass_force_buck;
    let old_cell_series = cfg.cell_series;
    let old_touch_en = cfg.touch_enable;
    let old_touch_rate = cfg.touch_rate;
    let old_touch_auto = cfg.touch_auto_switch;
    let old_touch_global = cfg.touch_rate_global;
    let old_media = cfg.media_volume_steps;
    let old_zram_en = cfg.zram_enable;
    let old_zram_algo = cfg.zram_algo.clone();
    let old_zram_size = cfg.zram_size_mb;
    let old_low_batt = cfg.low_batt_hold_enable;
    let old_low_batt_mode = cfg.low_batt_hold_mode.clone();
    let old_doc_enable = cfg.display_oc_restore_enable;
    let old_doc_target = cfg.display_oc_target_hz;
    let old_doc_step = cfg.display_oc_step_hz;
    let old_doc_trigger = cfg.display_oc_trigger.clone();
    let old_doc_delay = cfg.display_oc_delay_ms;
    let old_doc_gap = cfg.display_oc_step_gap_ms;

    for arg in &conf_pairs {
        let Some((k, v)) = arg.split_once('=') else {
            return (1, err_out("invalid_arg", Some(arg.as_str())));
        };
        if let Err(e) = cfg.set_var(k, v) {
            return (1, err_out(e.code, Some(&e.detail)));
        }
    }

    if cfg.cell_series != old_cell_series {
        policy = DevicePolicy::resolve(env, cfg.cell_series);
    }

    if let Err(e) = cfg.validate_for(&policy) {
        return (1, err_out(e.code, Some(&e.detail)));
    }

    // V3.3.0 4G（N21/B06）：普通 ZRAM 模式（非内置 lz4kds/lz4kd）禁止落盘容量 0。
    if !crate::zram_lz4kds::is_lz4kds_algo(&cfg.zram_algo)
        && cfg.zram_enable == 1
        && cfg.zram_size_mb == 0
    {
        return (
            1,
            err_out("invalid_zram_size", Some("0_only_for_builtin_lz4kds")),
        );
    }

    // ---- 解容事务：写盘之前完成 50mV 低压校验与节点热同步（失败绝不改写磁盘）----
    let shutdown_touched = conf_pairs.iter().any(|a| {
        a.starts_with("SHUTDOWN_ENABLE=")
            || a.starts_with("SHUTDOWN_TERM_ENABLE=")
            || a.starts_with("GAUGE_SHUTDOWN_VOLTAGE=")
            || a.starts_with("GAUGE_TERM_VOLTAGE=")
            || a.starts_with("SHUTDOWN_VOLTAGE=")
    });
    let shutdown_changed = shutdown_touched
        || cfg.shutdown_enable != old_shutdown_enable
        || cfg.shutdown_term_enable != old_shutdown_term_enable
        || cfg.gauge_shutdown_voltage != old_gauge_shutdown
        || cfg.gauge_term_voltage != old_gauge_term;
    let cell_series = policy.cell_series;
    if shutdown_changed {
        let uv_conf = crate::ddrc::uv_conflict(env);
        if uv_conf != "none" {
            return (1, err_out("uv_conflict", Some(uv_conf)));
        }
        let restore_target = crate::ddrc::effective_restore_target_mv(
            env,
            &crate::ddrc::probe_ddrc_summary(env),
        );
        // 门槛计算收口到 uv_unlock 纯函数（50mV 裕量、抬高/关闭解容两个方向）。
        let decision = evaluate_uv_conf_guard(&UvConfGuardInput {
            old_enable: old_shutdown_enable,
            new_enable: cfg.shutdown_enable,
            old_term_enable: old_shutdown_term_enable,
            new_term_enable: cfg.shutdown_term_enable,
            old_gauge_shutdown_mv: old_gauge_shutdown,
            new_gauge_shutdown_mv: cfg.gauge_shutdown_voltage,
            old_gauge_term_mv: old_gauge_term,
            new_gauge_term_mv: cfg.gauge_term_voltage,
            restore_target_mv: restore_target,
            vbat_mv: crate::ddrc::read_live_vbat_cell_mv(env, cell_series),
            uv_force,
        });
        if let UvConfGuardDecision::Block { detail } = decision {
            return (1, err_out("uv_low_vbat", Some(&detail)));
        }
        // V3.3.0 4G（B01/纠偏 3）：从开启切关闭需释放节点，但现场连一个目标组节点都不存在 → 视为失败。
        let releasing_shutdown = old_shutdown_enable == 1 && cfg.shutdown_enable == 0;
        let releasing_term = old_shutdown_enable == 1
            && old_shutdown_term_enable == 1
            && (cfg.shutdown_enable == 0 || cfg.shutdown_term_enable == 0);
        let release_missing = (releasing_shutdown
            && !crate::uv_unlock::shutdown_nodes_present(env, false))
            || (releasing_term && !crate::uv_unlock::shutdown_nodes_present(env, true));
        // 校验通过：先热同步 4 个内核节点（透传 uv_force=true 避免 1mV 边界差二次拦截）。
        let synced = crate::service::sync_shutdown_voltage_with_opts(
            env,
            cfg.shutdown_enable,
            cfg.gauge_shutdown_voltage,
            cfg.gauge_term_voltage,
            cfg.shutdown_term_enable,
            cell_series,
            true,
        ) && !release_missing;
        // V3.3.0 4G（B01）：热同步失败先回滚并核验回滚结果，再拒绝落盘。
        if !synced {
            let rolled = crate::service::sync_shutdown_voltage_with_opts(
                env,
                old_shutdown_enable,
                old_gauge_shutdown,
                old_gauge_term,
                old_shutdown_term_enable,
                cell_series,
                true,
            );
            return if rolled {
                (
                    1,
                    format!(
                        "{}APPLY_STAGE=saved_apply_failed\nNEED_REBOOT=0\nNEED_REPLUG=0\nROLLED_BACK=1\n",
                        err_out("sync_failed", None)
                    ),
                )
            } else {
                (
                    1,
                    format!(
                        "{}APPLY_STAGE=saved_apply_failed\nNEED_REBOOT=0\nNEED_REPLUG=0\nROLLED_BACK=unknown\n",
                        err_out(
                            "sync_rollback_failed",
                            Some("shutdown_voltage_rollback_unconfirmed"),
                        )
                    ),
                )
            };
        }
    }

    if !conf_update_keys(env, &conf_pairs, true) {
        let mut rolled_ok = false;
        if shutdown_changed {
            rolled_ok = crate::service::sync_shutdown_voltage_with_opts(
                env,
                old_shutdown_enable,
                old_gauge_shutdown,
                old_gauge_term,
                old_shutdown_term_enable,
                cell_series,
                true,
            );
        }
        let rb = if rolled_ok { "1" } else { "0" };
        return (
            1,
            format!(
                "{}APPLY_STAGE=write_failed\nNEED_REBOOT=0\nNEED_REPLUG=0\nROLLED_BACK={}\n",
                err_out("write_failed", None),
                rb
            ),
        );
    }

    // ---- 充电接管总开关热切换（1->0 精准同步停控充释节点清状态；0->1 拉起 service-daemon）----
    let mut charge_cleanup_ok = 1u8;
    if cfg.charge_enable != old_charge_enable {
        if cfg.charge_enable == 0 {
            // V3.6.0 MHT-P1-04（BC02）：同步等待 run/wait 进程彻底退出（保护内联 wait_pid==svc_pid 不杀 service），
            // 消除控制器尾拍与节点释放/rmmod 竞态，并清理 .state/.thermal 残留。
            kill_module_procs(env, false);
            clear_kernel_hooks(env);
            shell_temp_inject_clear(env);
            // V3.3.0 4F（A04）：已持有 conf_lock_dir，必须走 unlocked 版本避免同进程重入自锁。
            clear_all_forces_unlocked(env, false);
            let plc_ok = sync_plc_force_buck_unlocked(env, false);
            let _ = crate::sys::mmi_set_enable(env, true);
            ht_hold_clear(env);
            let _ = fs::remove_file(env.state_file());
            let _ = fs::remove_file(env.thermal_file());
            let mut rmmod_ok = true;
            if !cfg!(test) && cvchg_loaded(env) {
                if crate::sys::cvchg_module_owned(env) {
                    rmmod_ok = Command::new(find_cmd("rmmod"))
                        .arg("cvchg")
                        .output()
                        .map(|o| o.status.success() || !cvchg_loaded(env))
                        .unwrap_or(false);
                } else {
                    rmmod_ok = false;
                }
            }
            charge_cleanup_ok = u8::from(
                plc_ok && rmmod_ok && crate::sys::controlled_votables_released(env),
            );
        } else if !cfg!(test) {
            let pids = find_module_pids_fast(env);
            if pids.svc_pid == 0 {
                let self_exe = std::env::current_exe()
                    .unwrap_or_else(|_| env.mod_dir.join("bin/menghua_core"));
                let _ = Command::new(self_exe)
                    .arg("service-daemon")
                    .env("MODDIR", &env.mod_dir)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn();
            }
        }
    }

    let pids = find_module_pids_fast(env);
    // V3.3.0 4B：无控制器时关闭固定档 PD 提速必须即时释放 WIRED_ICL / WIRED_FCC（已持 conf_lock，用 unlocked 版）。
    if cfg.pd_wired_boost_enable == 0 && pids.ctl_pid == 0 && cfg.charge_enable == 1 {
        clear_wired_boost_forces_unlocked(env);
    }
    let ht_active = read_ht_active_fast(env, pids.ctl_pid);
    let ht_hold = ht_hold_status(env, &cfg, &policy, None, None, pids.ctl_pid, ht_active);

    let mut replug = 0u8;
    let mut deferred_ht = 0u8;

    // Keep conf_lock held across protocol/PLC node sync via *_unlocked to prevent race window.
    if cfg.ufcs_enable != old_ufcs || cfg.vooc_enable != old_vooc || cfg.pps_enable != old_pps {
        // V3.3.0 4G（A03）：CHARGE_ENABLE=0 时统一禁止下发协议禁用节点。
        if cfg.charge_enable != 1 {
            // 仅保存配置供下次开启使用，绝不写节点。
        } else if ht_hold {
            deferred_ht = 1;
        } else if pids.ctl_pid == 0 {
            let preset = crate::proto_preset::proto_preset_read(env);
            let raw = crate::proto_preset::resolve_effective_proto_switches(&cfg, preset);
            let online = read_trimmed(&env.usb_online_file).as_deref() == Some("1");
            let cur_ct = if online {
                read_battery_log(env)
                    .filter(|b| b.wired_online == 1 && b.charge_type > 0)
                    .map(|b| b.charge_type)
            } else {
                None
            };
            let ((eu, ev, ep), _) =
                crate::proto_preset::defer_online_conflict_proto(online, preset, cur_ct, raw);
            let _ = sync_protocol_disables_unlocked(env, eu, ev, ep);
        }
        if cfg.charge_enable == 1
            && read_trimmed(&env.usb_online_file).as_deref() == Some("1")
        {
            replug = 1;
        }
    }

    if cfg.bypass_force_buck != old_bypass_buck {
        // V3.3.0 4G（A03）：CHARGE_ENABLE=0 时禁止写 PLC 强制降压节点（仅保存配置）。
        if cfg.charge_enable != 1 {
            if pids.ctl_pid == 0 {
                let _ = sync_plc_force_buck_unlocked(env, false);
            }
        } else if ht_hold {
            deferred_ht = 1;
        } else if pids.ctl_pid == 0 {
            let _ = sync_plc_force_buck_unlocked(env, cfg.bypass_force_buck == 1);
        }
    }

    if cfg.svooc_cv_enable != old_svooc_cv
        || cfg.svooc_cap_max != old_svooc_cap
        || cfg.vooc_enable != old_vooc
    {
        // V3.3.0 4G（A03）：CHARGE_ENABLE=0 时禁止写 SVOOC init cap 节点。
        if cfg.charge_enable != 1 {
            // 仅保存配置供下次开启使用。
        } else if ht_hold {
            deferred_ht = 1;
        } else if pids.ctl_pid == 0 {
            let _ = crate::service::sync_svooc_init_cap_for(env, &cfg, &policy);
        }
    }

    // V3.3.0 4G（A03）：总开关关闭或显式关闭壳温注入时，仅释放（清理）节点。
    if (cfg.shell_temp_inject == 0 || cfg.charge_enable == 0) && pids.ctl_pid == 0 {
        shell_temp_inject_clear(env);
    }

    let mut vol_changed = 0u8;
    let mut zram_changed = 0u8;
    let mut zram_rc = 0i32;
    let mut zram_applied_mb: i64 = 0;
    let mut zram_applied_algo = String::new();
    let mut zram_fallback = 0u8;
    let mut low_batt_sync_ok = 1u8;
    let mut touch_apply_ok = 1u8;
    if cfg.touch_enable != old_touch_en
        || cfg.touch_rate != old_touch_rate
        || cfg.touch_auto_switch != old_touch_auto
        || cfg.touch_rate_global != old_touch_global
    {
        touch_apply_ok = u8::from(crate::touch::apply_once(env) == 0);
    }
    let media_touched = cfg.media_volume_steps != old_media;
    let mut volume_sync_ok = 1u8;
    if media_touched
        || (cfg.media_volume_steps != 0 && !crate::volume::system_prop_path(env).is_file())
    {
        vol_changed = 1;
        volume_sync_ok = u8::from(crate::volume::sync_media_volume_prop(
            env,
            cfg.media_volume_steps,
        ));
    }
    let zram_touched = cfg.zram_enable != old_zram_en
        || cfg.zram_algo != old_zram_algo
        || cfg.zram_size_mb != old_zram_size;
    let mut preinit_res = crate::zram_lz4kds::PreinitSyncOutcome::default();
    if zram_touched {
        preinit_res = crate::zram_lz4kds::sync_algo_driven_preinit(
            env,
            cfg.zram_enable,
            cfg.zram_size_mb,
            &cfg.zram_algo,
        );
    }
    // V3.2.0 / V3.6.0 MHT-P1-15：门禁拒绝 lz4kds/lz4kd 时不得把被拒算法留在 conf，
    // 且必须同步清理可能残留的孤儿 preinit/ 目录，彻底消除 conf=zstd 而 preinit/ 存在的永久脑裂。
    let mut lz4kds_algo_reverted = String::new();
    if let Some(fallback) = crate::zram_lz4kds::blocked_algo_revert(
        &old_zram_algo,
        &cfg.zram_algo,
        preinit_res.action == "blocked",
    ) {
        if cfg.zram_algo != fallback {
            cfg.zram_algo = fallback.clone();
            let _ = conf_update_keys(env, &[format!("ZRAM_ALGO={}", fallback)], true);
        }
        if !crate::zram_lz4kds::is_lz4kds_algo(&cfg.zram_algo) {
            crate::zram_lz4kds::cleanup_orphan_preinit_on_revert(env);
        }
        lz4kds_algo_reverted = fallback;
    }
    let pending_lz4kds_reboot = crate::zram_lz4kds::is_lz4kds_algo(&cfg.zram_algo)
        && matches!(preinit_res.action, "enabled" | "updated")
        && !crate::zram::available_algos(Path::new(crate::zram::ZRAM_ROOT))
            .iter()
            .any(|a| a == &cfg.zram_algo);

    if cfg.zram_enable == 1 && zram_touched && !pending_lz4kds_reboot {
        zram_changed = 1;
        zram_rc = crate::zram::apply_guarded(
            env,
            &cfg,
            Path::new(crate::zram::ZRAM_ROOT),
            Path::new(crate::zram::ZRAM_DEV),
        );
        if zram_rc == 0 {
            zram_applied_mb = cfg.zram_size_mb;
            let applied = crate::zram::active_algo(Path::new(crate::zram::ZRAM_ROOT));
            if !applied.is_empty() {
                zram_applied_algo = applied;
                if zram_applied_algo != cfg.zram_algo
                    && !matches!(preinit_res.action, "enabled" | "updated" | "disabled")
                {
                    zram_fallback = 1;
                    let _ = conf_update_keys(
                        env,
                        &[format!("ZRAM_ALGO={}", zram_applied_algo)],
                        true,
                    );
                }
            }
        }
    }
    let preinit_synced = u8::from(preinit_res.synced);
    let preinit_reboot = u8::from(preinit_res.reboot_required);
    let preinit_action = preinit_res.action;
    let preinit_block = preinit_res.block_reason.unwrap_or_default();
    if cfg.low_batt_hold_enable != old_low_batt || cfg.low_batt_hold_mode != old_low_batt_mode {
        let mut lb_ok = true;
        if cfg.low_batt_hold_enable != 1 {
            lb_ok = Command::new(find_cmd("dumpsys"))
                .args(["battery", "reset"])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
                || cfg!(test);
        }
        lb_ok &= crate::low_batt::sync(
            env,
            cfg.low_batt_hold_enable,
            &cfg.low_batt_hold_mode,
            &crate::low_batt::policy_xml(),
        );
        low_batt_sync_ok = u8::from(lb_ok);
    }
    let doc_touched = args
        .iter()
        .any(|a| a.split_once('=').is_some_and(|(k, _)| k.starts_with("DISPLAY_OC_")));
    if doc_touched
        || cfg.display_oc_restore_enable != old_doc_enable
        || cfg.display_oc_target_hz != old_doc_target
        || cfg.display_oc_step_hz != old_doc_step
        || cfg.display_oc_trigger != old_doc_trigger
        || cfg.display_oc_delay_ms != old_doc_delay
        || cfg.display_oc_step_gap_ms != old_doc_gap
    {
        let _ = crate::display_oc::ensure(env);
    }

    // V3.4.0 / V3.6.0 MHT-P1-15：统一写操作回执（修复音量 NEED_REBOOT 布尔反转，并豁免 zram rc=7 正常让渡）。
    let touch_touched = cfg.touch_enable != old_touch_en
        || cfg.touch_rate != old_touch_rate
        || cfg.touch_auto_switch != old_touch_auto
        || cfg.touch_rate_global != old_touch_global;
    let zram_apply_err = zram_changed == 1
        && zram_rc != 0
        && zram_rc != crate::zram::APPLY_RC_DEFERRED_LZ4KDS;
    let need_reboot = u8::from(
        (media_touched && volume_sync_ok == 1)
            || (touch_touched && touch_apply_ok == 0)
            || preinit_reboot == 1
            || pending_lz4kds_reboot
            || zram_apply_err,
    );
    let need_replug = replug;
    let apply_failed = volume_sync_ok == 0
        || touch_apply_ok == 0
        || low_batt_sync_ok == 0
        || charge_cleanup_ok == 0
        || zram_apply_err
        || preinit_action == "blocked";
    let apply_stage = if apply_failed {
        "saved_apply_failed"
    } else if need_reboot == 1 {
        "saved_pending_reboot"
    } else if need_replug == 1 {
        "saved_pending_replug"
    } else {
        "saved_and_applied"
    };
    let rolled_back = if zram_apply_err {
        "unknown"
    } else {
        "0"
    };

    // V3.6.0 F01（补强 #1）：在全部子系统同步及 ZRAM fallback 二次回写完成后，
    // 重新从磁盘读取最终生效配置与 old_map 做 diff，仅实际变更键 >= 1 时原子记录 `.last_conf_txn`。
    if record_txn {
        let (final_cfg, _) = load_config_and_policy(env);
        let final_map = config_kv_map(&final_cfg);
        let mut seen: Vec<String> = Vec::new();
        let mut changed: Vec<(String, String, String)> = Vec::new();
        for arg in &conf_pairs {
            if let Some((raw_k, _)) = arg.split_once('=') {
                let k = canonical_conf_key(raw_k);
                if seen.contains(&k) {
                    continue;
                }
                seen.push(k.clone());
                if let (Some(old_v), Some(new_v)) = (old_map.get(&k), final_map.get(&k)) {
                    if old_v != new_v {
                        changed.push((k, old_v.clone(), new_v.clone()));
                    }
                }
            }
        }
        if !changed.is_empty() {
            let _ = write_conf_txn(env, &changed);
        }
    }

    (
        0,
        format!(
            "RESULT=ok\nCODE=ok\nREPLUG_REQUIRED={}\nDEFERRED_HIGH_TEMP={}\nVOLUME_REBOOT_REQUIRED={}\nZRAM_CHANGED={}\nZRAM_APPLY_RC={}\nZRAM_APPLIED_MB={}\nZRAM_APPLIED_ALGO={}\nZRAM_FALLBACK={}\nZRAM_LZ4KDS_PREINIT_SYNCED={}\nZRAM_LZ4KDS_REBOOT_REQUIRED={}\nZRAM_LZ4KDS_ACTION={}\nZRAM_LZ4KDS_BLOCK_REASON={}\nZRAM_LZ4KDS_ALGO_REVERTED={}\nTOUCH_APPLY_OK={}\nVOLUME_SYNC_OK={}\nLOW_BATT_SYNC_OK={}\nCHARGE_CLEANUP_OK={}\nAPPLY_STAGE={}\nNEED_REBOOT={}\nNEED_REPLUG={}\nROLLED_BACK={}\n",
            replug,
            deferred_ht,
            vol_changed,
            zram_changed,
            zram_rc,
            zram_applied_mb,
            zram_applied_algo,
            zram_fallback,
            preinit_synced,
            preinit_reboot,
            preinit_action,
            preinit_block,
            lz4kds_algo_reverted,
            touch_apply_ok,
            volume_sync_ok,
            low_batt_sync_ok,
            charge_cleanup_ok,
            apply_stage,
            need_reboot,
            need_replug,
            rolled_back
        ),
    )
}

pub fn cmd_reset_conf(env: &SysEnv) -> (i32, String) {
    let _lock = match DirLock::acquire(env.conf_lock_dir(), 40) {
        Some(l) => l,
        None => return (1, err_out("lock_busy", None)),
    };
    let had_conf = env.conf_read_path().is_file();
    let (old, _) = load_config_and_policy(env);
    let old_ordered = if had_conf {
        config_kv_ordered(&old)
    } else {
        Vec::new()
    };
    if !conf_write_default(env, true) {
        return (
            1,
            format!(
                "{}APPLY_STAGE=write_failed\nNEED_REBOOT=0\nNEED_REPLUG=0\nROLLED_BACK=0\n",
                err_out("write_failed", None)
            ),
        );
    }
    let (cfg, policy) = load_config_and_policy(env);
    if had_conf {
        let new_map = config_kv_map(&cfg);
        let mut changed: Vec<(String, String, String)> = Vec::new();
        for (k, old_v) in &old_ordered {
            if let Some(new_v) = new_map.get(k) {
                if old_v != new_v {
                    changed.push((k.clone(), old_v.clone(), new_v.clone()));
                }
            }
        }
        if !changed.is_empty() {
            let _ = write_conf_txn(env, &changed);
        }
    }
    // V3.2.0 3G：恢复默认后同步清理内置 LZ4KDS preinit 与一次性暂存标记。
    if let Err(code) = crate::zram_lz4kds::disable_builtin_preinit(env) {
        crate::sys::append_module_log(
            env,
            "webui",
            &format!("reset_conf: disable_builtin_preinit failed code={}", code),
        );
    }
    let _ = fs::remove_file(env.log_dir.join(".temp_full_once"));
    let _ = fs::remove_file(env.log_dir.join(".proto_preset_once"));
    // 充电接管总开关由 0 恢复为默认 1 时，若无 service 则拉起守护（主循环 3s 内接管加载 KO）。
    if old.charge_enable == 0 && cfg.charge_enable == 1 && !cfg!(test) {
        let pids = find_module_pids_fast(env);
        if pids.svc_pid == 0 {
            let self_exe = std::env::current_exe()
                .unwrap_or_else(|_| env.mod_dir.join("bin/menghua_core"));
            let _ = Command::new(self_exe)
                .arg("service-daemon")
                .env("MODDIR", &env.mod_dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
    }
    let pids = find_module_pids_fast(env);
    let ht_active = read_ht_active_fast(env, pids.ctl_pid);
    let ht_hold = ht_hold_status(env, &cfg, &policy, None, None, pids.ctl_pid, ht_active);

    let mut deferred_ht = 0u8;
    let mut plc_release_ok = true;
    if ht_hold {
        deferred_ht = 1;
        if pids.ctl_pid == 0 {
            clear_control_forces_unlocked(env, false);
            plc_release_ok = sync_plc_force_buck_unlocked(env, false);
        }
    } else if pids.ctl_pid == 0 {
        clear_control_forces_unlocked(env, false);
        let _ = sync_protocol_disables_unlocked(env, 1, 1, 1);
        plc_release_ok = sync_plc_force_buck_unlocked(env, false);
    }
    if pids.ctl_pid == 0 {
        clear_kernel_hooks(env);
        shell_temp_inject_clear(env);
        // V3.3.0 4B：reset_conf 把 PD 提速还原为默认关闭，无控制器时同步释放两个投票节点。
        clear_wired_boost_forces_unlocked(env);
        if !ht_hold {
            let _ = crate::service::sync_svooc_init_cap_for(env, &cfg, &policy);
        }
    }
    let replug = if (old.ufcs_enable != 1 || old.vooc_enable != 1 || old.pps_enable != 1)
        && read_trimmed(&env.usb_online_file).as_deref() == Some("1")
    {
        1
    } else {
        0
    };
    let mut vol_changed = 0u8;
    let mut volume_sync_ok = 1u8;
    if cfg.media_volume_steps != old.media_volume_steps
        || !crate::volume::system_prop_path(env).is_file()
    {
        vol_changed = 1;
        volume_sync_ok = u8::from(crate::volume::sync_media_volume_prop(
            env,
            cfg.media_volume_steps,
        ));
    }
    let touch_apply_ok = u8::from(crate::touch::apply_once(env) == 0);
    let shutdown_sync_ok = u8::from(crate::service::sync_shutdown_voltage_with_opts(
        env,
        cfg.shutdown_enable,
        cfg.gauge_shutdown_voltage,
        cfg.gauge_term_voltage,
        cfg.shutdown_term_enable,
        policy.cell_series,
        false,
    ));
    let lb_sync_ok = crate::low_batt::sync(
        env,
        cfg.low_batt_hold_enable,
        &cfg.low_batt_hold_mode,
        &crate::low_batt::policy_xml(),
    );
    let _ = crate::display_oc::ensure(env);
    let dumpsys_reset_ok = Command::new(find_cmd("dumpsys"))
        .args(["battery", "reset"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
        || cfg!(test);
    let low_batt_sync_ok = u8::from(lb_sync_ok && dumpsys_reset_ok);
    // V3.6.0 MHT-P1-15：高温保持延后（deferred_ht=1）时未触碰协议禁用节点属安全预期，
    // 仅核验控制面节点已释放，避免高温延后被误报 CHARGE_CLEANUP_OK=0 -> saved_apply_failed。
    let control_only_released = crate::sys::CONTROL_VOT_NODES
        .iter()
        .chain(crate::sys::STOCK_HANDOVER_NODES.iter())
        .all(|n| {
            let fa = env.vot_dir.join(n).join("force_active");
            !fa.exists() || read_trimmed(&fa).as_deref() == Some("0")
        });
    let charge_cleanup_ok = if pids.ctl_pid != 0 {
        1u8
    } else if deferred_ht == 1 {
        u8::from(plc_release_ok && control_only_released)
    } else {
        u8::from(plc_release_ok && crate::sys::controlled_votables_released(env))
    };
    // V3.4.0：统一写操作回执（追加，不改既有键）。恢复默认会清 preinit，需重启生效。
    let apply_failed = volume_sync_ok == 0
        || touch_apply_ok == 0
        || shutdown_sync_ok == 0
        || low_batt_sync_ok == 0
        || charge_cleanup_ok == 0;
    let apply_stage = if apply_failed {
        "saved_apply_failed"
    } else {
        "saved_pending_reboot"
    };
    (
        0,
        format!(
            "RESULT=ok\nCODE=ok\nREPLUG_REQUIRED={}\nDEFERRED_HIGH_TEMP={}\nVOLUME_REBOOT_REQUIRED={}\nZRAM_CHANGED=0\nZRAM_APPLY_RC=0\nTOUCH_APPLY_OK={}\nVOLUME_SYNC_OK={}\nSHUTDOWN_SYNC_OK={}\nLOW_BATT_SYNC_OK={}\nCHARGE_CLEANUP_OK={}\nAPPLY_STAGE={}\nNEED_REBOOT=1\nNEED_REPLUG={}\nROLLED_BACK=0\n",
            replug,
            deferred_ht,
            vol_changed,
            touch_apply_ok,
            volume_sync_ok,
            shutdown_sync_ok,
            low_batt_sync_ok,
            charge_cleanup_ok,
            apply_stage,
            replug
        ),
    )
}


pub fn cmd_set_hook(env: &SysEnv, param: &str, val: &str) -> (i32, String) {
    let node = match param {
        "full" => {
            if val != "0" && val != "1" {
                return (1, err_out("invalid_value", None));
            }
            "full_hook"
        }
        "ladder" => {
            if val != "0" && val != "1" {
                return (1, err_out("invalid_value", None));
            }
            "ladder_hook"
        }
        "warm" => {
            if val != "0" && val != "1" {
                return (1, err_out("invalid_value", None));
            }
            "warm_hook"
        }
        "pdo" => {
            if val != "0" && val != "1" {
                return (1, err_out("invalid_value", None));
            }
            "pdo_hook"
        }
        "reset" => {
            if val != "1" {
                return (1, err_out("invalid_value", None));
            }
            "ladder_reset"
        }
        _ => return (1, err_out("invalid_arg", None)),
    };
    if !cvchg_loaded(env) {
        return (1, err_out("cvchg_not_loaded", None));
    }
    if param != "reset" && val == "1" {
        return (1, err_out("use_set_conf", None));
    }
    if write_raw_line(&env.cvchg_param_dir.join(node), val).is_err() {
        return (1, err_out("write_failed", None));
    }
    (0, "RESULT=ok\nCODE=ok\n".to_string())
}


pub(super) fn cmd_zram_lz4kds_enable(env: &SysEnv, args: &[String]) -> (i32, String) {
    let (cfg, _) = load_config_and_policy(env);
    let mut size_mb: Option<i64> = None;
    let mut algo: Option<String> = None;
    for arg in args {
        let Some((k, v)) = arg.split_once('=') else {
            return (1, err_out("invalid_arg", Some(arg)));
        };
        match k {
            "size_mb" => match v.parse::<i64>() {
                Ok(n) => size_mb = Some(n),
                Err(_) => return (1, err_out("invalid_arg", Some(arg))),
            },
            "algo" => algo = Some(v.to_string()),
            _ => return (1, err_out("invalid_arg", Some(arg))),
        }
    }
    let size_mb = match size_mb {
        Some(n) => n,
        None if cfg.zram_enable == 1 => cfg.zram_size_mb,
        None => {
            let text = fs::read_to_string("/proc/meminfo").unwrap_or_default();
            crate::zram_lz4kds::default_size_mb_from_meminfo(&text)
        }
    };
    let algo = algo.unwrap_or_else(|| "lz4kds".to_string());
    if !crate::zram_lz4kds::valid_size_mb(size_mb) || !crate::zram_lz4kds::valid_algo(&algo) {
        return (1, err_out("invalid_arg", Some("zram_size_or_algo")));
    }
    match crate::zram_lz4kds::enable_builtin_preinit(env, size_mb, &algo) {
        Ok(()) => (
            0,
            format!(
                "RESULT=ok\nCODE=ok\nREBOOT_REQUIRED=1\nZRAM_LZ4KDS_BUILTIN_ENABLED=1\nZRAM_LZ4KDS_BUILTIN_SIZE_MB={}\nZRAM_LZ4KDS_BUILTIN_ALGO={}\nAPPLY_STAGE=saved_pending_reboot\nNEED_REBOOT=1\nNEED_REPLUG=0\nROLLED_BACK=0\n",
                size_mb, algo
            ),
        ),
        Err(code) => (
            1,
            format!(
                "{}APPLY_STAGE=write_failed\nNEED_REBOOT=0\nNEED_REPLUG=0\nROLLED_BACK=0\n",
                err_out(&code, None)
            ),
        ),
    }
}

pub(super) fn cmd_zram_lz4kds_disable(env: &SysEnv) -> (i32, String) {
    match crate::zram_lz4kds::disable_builtin_preinit(env) {
        Ok(()) => (
            0,
            "RESULT=ok\nCODE=ok\nREBOOT_REQUIRED=1\nZRAM_LZ4KDS_BUILTIN_ENABLED=0\nAPPLY_STAGE=saved_pending_reboot\nNEED_REBOOT=1\nNEED_REPLUG=0\nROLLED_BACK=0\n".to_string(),
        ),
        Err(code) => (
            1,
            format!(
                "{}APPLY_STAGE=write_failed\nNEED_REBOOT=0\nNEED_REPLUG=0\nROLLED_BACK=0\n",
                err_out(&code, None)
            ),
        ),
    }
}

pub(super) fn cmd_charge_limit_temp_full(env: &SysEnv, args: &[String]) -> (i32, String) {
    let arg = args.first().map(|s| s.as_str()).unwrap_or("1");
    let enable = match arg {
        "1" => true,
        "0" => false,
        _ => return (1, err_out("invalid_arg", Some(arg))),
    };
    if !crate::charge_limit::temp_full_set(env, enable) {
        return (1, err_out("write_failed", None));
    }
    if enable && read_trimmed(&env.mmi_file).as_deref() == Some("0") {
        let _ = crate::sys::mmi_set_enable(env, true);
    }
    (
        0,
        format!(
            "RESULT=ok\nCODE=ok\nTEMP_FULL_ONCE_ACTIVE={}\n",
            u8::from(crate::charge_limit::temp_full_active(env))
        ),
    )
}


/// `cmd_proto_preset` 切回 `Auto` 的同步策略（纯函数，便于单测覆盖全部优先级）：
/// 返回 `(skip_sync, deferred, switches)`。
/// - 控充运行中（`ctl_running`）且 `Auto`：仅删一次性标记交由主控下一拍平滑接管（`skip_sync=true`）；
/// - 高温保持：`deferred=true` 不写节点；
/// - 否则：在线且无控充进程时套用在线防毛刺守卫（避免当场把当前握手协议写 `*_DISABLE=1`）。
pub fn proto_preset_sync_plan(
    preset_is_auto: bool,
    ctl_running: bool,
    ht_hold: bool,
    online: bool,
    cur_ct: Option<i64>,
    raw: (u8, u8, u8),
) -> (bool, bool, (u8, u8, u8)) {
    if preset_is_auto && ctl_running {
        return (true, false, raw);
    }
    if ht_hold {
        return (false, true, raw);
    }
    if online && !ctl_running {
        let preset = if preset_is_auto {
            crate::proto_preset::ProtoPreset::Auto
        } else {
            // 非 Auto 预设不做在线守卫（显式选择即刻生效）
            return (false, false, raw);
        };
        let (sw, _) = crate::proto_preset::defer_online_conflict_proto(
            online,
            preset,
            cur_ct,
            raw,
        );
        return (false, false, sw);
    }
    (false, false, raw)
}

pub(super) fn cmd_proto_preset(env: &SysEnv, args: &[String]) -> (i32, String) {
    let act = args.first().map(|s| s.as_str()).unwrap_or("get");
    let preset = match act {
        "get" => {
            return (
                0,
                format!(
                    "RESULT=ok\nPROTO_PRESET={}\n",
                    crate::proto_preset::proto_preset_read(env).as_str()
                ),
            );
        }
        "set" => {
            let v = args.get(1).map(|s| s.as_str()).unwrap_or("");
            match crate::proto_preset::ProtoPreset::parse(v) {
                Some(p) => p,
                None => return (1, err_out("invalid_arg", Some(v))),
            }
        }
        "clear" => crate::proto_preset::ProtoPreset::Auto,
        _ => return (1, err_out("invalid_arg", Some(act))),
    };
    if !crate::proto_preset::proto_preset_set(env, preset) {
        return (1, err_out("write_failed", None));
    }
    let (cfg, policy) = load_config_and_policy(env);
    let (u, v, p) = crate::proto_preset::resolve_effective_proto_switches(&cfg, preset);
    let online_flag = read_trimmed(&env.usb_online_file).as_deref() == Some("1");
    let online = u8::from(online_flag);
    // V3.6.0 MHT-P1-15：CHARGE_ENABLE=0 时严禁写任何协议禁用投票节点（仅记录/清除标记文件）。
    if cfg.charge_enable != 1 {
        if preset == crate::proto_preset::ProtoPreset::Auto {
            let _ = fs::remove_file(env.log_dir.join(".proto_preset_once"));
        }
        return (
            0,
            format!(
                "RESULT=ok\nCODE=ok\nPROTO_PRESET={}\nONLINE={}\nDEFERRED_HIGH_TEMP=0\n",
                preset.as_str(),
                online
            ),
        );
    }
    let pids = find_module_pids_fast(env);
    let cur_ct = if online_flag {
        read_battery_log(env)
            .filter(|b| b.wired_online == 1 && b.charge_type > 0)
            .map(|b| b.charge_type)
    } else {
        None
    };
    let ht_active = read_ht_active_fast(env, pids.ctl_pid);
    let ht_hold = ht_hold_status(env, &cfg, &policy, None, None, pids.ctl_pid, ht_active);
    let (skip_sync, deferred_flag, (eu, ev, ep)) = proto_preset_sync_plan(
        preset == crate::proto_preset::ProtoPreset::Auto,
        pids.ctl_pid != 0,
        ht_hold,
        online_flag,
        cur_ct,
        (u, v, p),
    );
    let deferred = u8::from(deferred_flag);
    if skip_sync {
        // 控充运行中切回 Auto：仅删一次性标记，交由主控下一拍平滑接管，避免当场断流。
        let _ = fs::remove_file(env.log_dir.join(".proto_preset_once"));
    } else if deferred == 0 {
        let _ = crate::sys::sync_protocol_disables(env, eu, ev, ep);
    }
    (
        0,
        format!(
            "RESULT=ok\nCODE=ok\nPROTO_PRESET={}\nONLINE={}\nDEFERRED_HIGH_TEMP={}\n",
            preset.as_str(),
            online,
            deferred
        ),
    )
}

/// V3.6.0 F08：一键清除本次充电临时策略（temp_full + 非 auto 的 proto_preset），
/// 严禁吞写盘失败错误，严禁在 CHARGE_ENABLE=0 下写协议投票节点，且绝不篡改持久配置规则。
pub(super) fn cmd_temp_session_clear(env: &SysEnv) -> (i32, String) {
    let mut cleared: Vec<String> = Vec::new();
    let mut remaining: Vec<String> = Vec::new();

    // 1) 清除「本次临时充满 100%」标记（写/删失败必须显式报错，绝不吞错）
    if crate::charge_limit::temp_full_active(env) {
        if !crate::charge_limit::set_temp_full(env, false) {
            return (1, err_out("write_failed", Some("temp_full")));
        }
        cleared.push("temp_full".to_string());
    }

    let (cfg, policy) = load_config_and_policy(env);
    let pids = find_module_pids_fast(env);
    let batt_opt = read_battery_log(env);
    let online_flag = match read_trimmed(&env.usb_online_file).as_deref() {
        Some("1") => true,
        Some("0") => false,
        _ => batt_opt.as_ref().is_some_and(|b| b.wired_online == 1),
    };

    // 2) 若运行态协议预设 != auto，恢复为 auto 并按既有安全策略同步节点
    let cur_preset = crate::proto_preset::proto_preset_read(env);
    if cur_preset != crate::proto_preset::ProtoPreset::Auto {
        if !crate::proto_preset::proto_preset_set(env, crate::proto_preset::ProtoPreset::Auto) {
            return (1, err_out("write_failed", Some("proto_preset")));
        }
        if cfg.charge_enable == 1 {
            let (u, v, p) = crate::proto_preset::resolve_effective_proto_switches(
                &cfg,
                crate::proto_preset::ProtoPreset::Auto,
            );
            let cur_ct = if online_flag {
                batt_opt
                    .as_ref()
                    .filter(|b| b.wired_online == 1 && b.charge_type > 0)
                    .map(|b| b.charge_type)
            } else {
                None
            };
            let ht_active = read_ht_active_fast(env, pids.ctl_pid);
            let ht_hold = ht_hold_status(env, &cfg, &policy, None, cur_ct, pids.ctl_pid, ht_active);
            let (skip_sync, deferred_flag, (eu, ev, ep)) = proto_preset_sync_plan(
                true,
                pids.ctl_pid != 0,
                ht_hold,
                online_flag,
                cur_ct,
                (u, v, p),
            );
            if !skip_sync && !deferred_flag {
                let _ = crate::sys::sync_protocol_disables(env, eu, ev, ep);
            }
        }
        cleared.push(format!("proto_{}", cur_preset.as_str()));
    }

    // 3) 仅只读上报仍由持久配置触发的会话态（绝不篡改 menghua_tempo.conf 或 app_charge_rules.conf）
    let mut state_phase = String::new();
    let mut state_limit_code = String::new();
    let mut st_night_active: Option<bool> = None;
    if pids.ctl_pid != 0 && cfg.charge_enable == 1 {
        if let Some(st_text) = read_full(&env.state_file()) {
            for line in st_text.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    let v = v.trim();
                    match k.trim() {
                        "PHASE" => state_phase = v.to_string(),
                        "LIMIT_CODE" => state_limit_code = v.to_string(),
                        "NIGHT_ACTIVE" => st_night_active = Some(v == "1"),
                        _ => {}
                    }
                }
            }
        }
    }
    let night_live =
        crate::night_mode::evaluate_night_mode(&cfg, crate::sys::local_hhmm_if_locked());
    let night_active = st_night_active.unwrap_or(night_live.active);
    let eff_charge_limit = crate::charge_limit::resolve_effective_charge_limit(&cfg, night_active);
    let (eff_limit_soc, eff_limit_src) = eff_charge_limit.unwrap_or((0, "none"));
    let mmi_supported = env.mmi_file.exists() && !crate::sys::is_mmi_bind_mounted(env);
    let was_active = mmi_supported && read_trimmed(&env.mmi_file).as_deref() == Some("0");
    let (plc_active, _) = crate::sys::plc_bypass_status(env);
    let ui_soc = batt_opt.as_ref().map_or(0, |b| b.ui_soc);
    let charge_limit_hold = state_phase == "charge_limit"
        || (pids.ctl_pid == 0
            && online_flag
            && cfg.charge_enable == 1
            && crate::charge_limit::evaluate_charge_limit(crate::charge_limit::ChargeLimitInput {
                enable: eff_charge_limit.is_some(),
                limit_soc: eff_limit_soc,
                hyst: cfg.charge_limit_hyst,
                mode: crate::charge_limit::ChargeLimitMode::from_conf(&cfg.charge_limit_mode),
                ui_soc,
                was_active,
                temp_full_once: false,
                plc_on: plc_active,
                mmi_supported,
            })
            .is_hold());
    if charge_limit_hold {
        if eff_limit_src == "night_hold" || state_limit_code == "night_hold" {
            remaining.push("night_hold".to_string());
        } else {
            remaining.push("charge_limit_hold".to_string());
        }
    }
    let app_charge_bypass = if state_phase == "app_bypass" {
        true
    } else if pids.ctl_pid == 0 && online_flag && cfg.charge_enable == 1 && cfg.app_charge_enable == 1
    {
        let rules = crate::app_charge::read_rules_file(&env.mod_dir.join("app_charge_rules.conf"));
        let fg = crate::touch::fg_pkg(env);
        let rule = fg
            .as_deref()
            .and_then(|p| crate::app_charge::lookup_rule(&rules, p));
        let dec = crate::app_charge::evaluate_app_charge(crate::app_charge::AppChargeInput {
            enable: true,
            screen_on: crate::sys::screen_is_on(env),
            fg_pkg: fg.as_deref(),
            rule,
            gentle_thermal: cfg.app_charge_gentle_thermal,
            cap_ma: cfg.app_charge_cap_ma,
            bypass_min_soc: cfg.app_charge_bypass_min_soc,
            plc_on: plc_active,
            ui_soc,
            mmi_supported,
            was_low_soc: false,
        });
        dec.active && dec.tag == "bypass"
    } else {
        false
    };
    if app_charge_bypass {
        remaining.push("app_charge_bypass".to_string());
    }

    let session_id = super::status::resolve_charge_session_id(env, online_flag, pids.ctl_pid);
    (
        0,
        format!(
            "RESULT=ok\nCLEARED_ITEMS={}\nREMAINING_ITEMS={}\nSESSION_ID={}\n",
            cleared.join(","),
            remaining.join(","),
            session_id,
        ),
    )
}

/// V3.6.0 F01：只读查询最近一次配置修改事务与冲突状态。
pub(super) fn cmd_conf_txn_info(env: &SysEnv) -> (i32, String) {
    let Some(txn) = read_conf_txn(env) else {
        return (0, "RESULT=ok\nHAS_TXN=0\n".to_string());
    };
    let conflicts = find_txn_conflicts(env, &txn);
    let mut out = String::with_capacity(128 + txn.entries.len() * 48);
    out.push_str("RESULT=ok\nHAS_TXN=1\n");
    out.push_str(&format!("TXN_EPOCH={}\n", txn.epoch));
    out.push_str(&format!("TXN_COUNT={}\n", txn.entries.len()));
    out.push_str(&format!(
        "TXN_CONFLICT={}\n",
        u8::from(!conflicts.is_empty())
    ));
    out.push_str(&format!("CONFLICT_KEYS={}\n", conflicts.join(",")));
    for (i, (k, old_v, new_v)) in txn.entries.iter().enumerate() {
        out.push_str(&format!(
            "TXN_{}={}|{}|{}\n",
            i + 1,
            sanitize_tl_field(k),
            sanitize_tl_field(old_v),
            sanitize_tl_field(new_v)
        ));
    }
    (0, out)
}

/// V3.6.0 F01：冲突安全单步撤销（全程持同一把 `conf_lock_dir` 防 TOCTOU 与同进程重入自锁）。
pub(super) fn cmd_conf_undo(env: &SysEnv) -> (i32, String) {
    let _lock = match DirLock::acquire(env.conf_lock_dir(), 40) {
        Some(l) => l,
        None => return (1, err_out("lock_busy", None)),
    };
    let Some(txn) = read_conf_txn(env) else {
        return (1, err_out("no_txn", None));
    };
    let conflicts = find_txn_conflicts(env, &txn);
    if !conflicts.is_empty() {
        return (
            1,
            format!(
                "RESULT=err\nCODE=undo_conflict\nERR=undo_conflict\nCONFLICT_KEYS={}\n",
                conflicts.join(",")
            ),
        );
    }
    let undo_pairs: Vec<String> = txn
        .entries
        .iter()
        .map(|(k, old_v, _)| format!("{}={}", k, old_v))
        .collect();
    let (rc, sub_out) = set_conf_unlocked(env, &undo_pairs, false);
    if rc != 0 {
        return (rc, sub_out);
    }
    let _ = fs::remove_file(env.last_conf_txn_file());
    let undone_keys: Vec<&str> = txn.entries.iter().map(|(k, _, _)| k.as_str()).collect();
    let need_reboot = extract_kv_line(&sub_out, "NEED_REBOOT").unwrap_or("0");
    let apply_stage = extract_kv_line(&sub_out, "APPLY_STAGE").unwrap_or("saved_and_applied");
    (
        0,
        format!(
            "RESULT=ok\nUNDONE_COUNT={}\nUNDONE_KEYS={}\nNEED_REBOOT={}\nAPPLY_STAGE={}\n",
            txn.entries.len(),
            undone_keys.join(","),
            need_reboot,
            apply_stage,
        ),
    )
}

fn valid_conflict_module_id(id: &str) -> bool {
    if id.is_empty() || id.len() > 64 || id.starts_with('.') || id.contains("..") {
        return false;
    }
    if id == crate::sys::MODULE_ID || id == crate::sys::LEGACY_MODULE_ID {
        return false;
    }
    id.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn parse_conflict_domains(csv: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for raw in csv.split(',') {
        let d = raw.trim();
        if d.is_empty() {
            continue;
        }
        let Some(known) = crate::conflicts::DOMAINS.iter().find(|x| **x == d) else {
            return Vec::new();
        };
        if !out.contains(known) {
            out.push(*known);
        }
    }
    out
}

fn conflict_module_roots(env: &SysEnv) -> Vec<PathBuf> {
    if cfg!(test) {
        return env
            .mod_dir
            .parent()
            .map(|p| vec![p.to_path_buf()])
            .unwrap_or_default();
    }
    let mut v = Vec::new();
    for r in ["/data/adb/modules", "/data/adb/modules_update"] {
        if Path::new(r).is_dir() {
            v.push(PathBuf::from(r));
        }
    }
    if v.is_empty() {
        if let Some(p) = env.mod_dir.parent() {
            v.push(p.to_path_buf());
        }
    }
    v
}

fn module_prop_id(dir: &Path) -> Option<String> {
    let txt = fs::read_to_string(dir.join("module.prop")).ok()?;
    for raw in txt.lines() {
        if let Some((k, v)) = raw.trim().split_once('=') {
            if k.trim() == "id" {
                let id = v.trim();
                if !id.is_empty() {
                    return Some(id.to_string());
                }
            }
        }
    }
    None
}

fn locate_conflict_module_dirs(env: &SysEnv, id: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in conflict_module_roots(env) {
        let d = root.join(id);
        if d.is_dir() && !out.contains(&d) {
            out.push(d);
        }
        // V3.6.0 MHT-P1-15：兼容模块目录名 != module.prop `id=` 的第三方模块。
        if let Ok(rd) = fs::read_dir(&root) {
            for entry in rd.flatten() {
                let p = entry.path();
                if !p.is_dir() || out.contains(&p) {
                    continue;
                }
                let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if fname.starts_with('.')
                    || fname == crate::sys::MODULE_ID
                    || fname == crate::sys::LEGACY_MODULE_ID
                {
                    continue;
                }
                if module_prop_id(&p).as_deref() == Some(id) {
                    out.push(p);
                }
            }
        }
    }
    out
}

fn rewrite_lines_removing_id(path: &Path, remove: impl Fn(&str) -> bool) -> bool {
    let txt = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
        Err(_) => return false,
    };
    let kept: Vec<&str> = txt
        .lines()
        .filter(|l| !l.trim().is_empty() && !remove(l))
        .collect();
    let mut body = String::new();
    for l in kept {
        body.push_str(l);
        body.push('\n');
    }
    write_atomic(path, &body, 0o644, true).is_ok()
}

fn refresh_conflict_cache(env: &SysEnv) {
    let rep = crate::conflicts::scan_conflicts(env);
    let _ = crate::conflicts::refresh_pending_cache(env, &rep);
}

/// WebUI 冲突二选一裁决：
/// - `uninstall_theirs`：仅对目标模块打 `disable`+`remove`（绝不 `rm -rf`），重开我方域；
/// - `keep_theirs`：停用我方冲突域并立即热释放，写 `conflict_decisions.conf`。
pub(super) fn cmd_conflict_resolve(env: &SysEnv, args: &[String]) -> (i32, String) {
    let action = args.first().map(|s| s.as_str()).unwrap_or("");
    let target_id = args.get(1).map(|s| s.as_str()).unwrap_or("");
    let domains_csv = args.get(2).map(|s| s.as_str()).unwrap_or("");
    if action != "uninstall_theirs" && action != "keep_theirs" {
        return (1, err_out("invalid_arg", Some("action")));
    }
    if !valid_conflict_module_id(target_id) {
        return (1, err_out("invalid_module_id", Some(target_id)));
    }
    let domains = parse_conflict_domains(domains_csv);
    if domains.is_empty() {
        return (1, err_out("invalid_domains", Some(domains_csv)));
    }
    let target_dirs = locate_conflict_module_dirs(env, target_id);
    if target_dirs.is_empty() {
        return (1, err_out("module_not_found", Some(target_id)));
    }
    let _lock = match DirLock::acquire(env.conf_lock_dir(), 40) {
        Some(l) => l,
        None => return (1, err_out("lock_busy", None)),
    };
    let decisions_path = env.log_dir.join("conflict_decisions.conf");
    let yields_path = env.log_dir.join("install_yields.conf");
    let id_owned = target_id.to_string();
    if action == "uninstall_theirs" {
        for target_dir in &target_dirs {
            // V3.6.0 MHT-P1-15：核验 disable/remove 标记写入结果，失败立即报错绝不假装退役成功。
            if fs::write(target_dir.join("disable"), "").is_err()
                || fs::write(target_dir.join("remove"), "").is_err()
            {
                return (1, err_out("write_failed", Some("disable_or_remove")));
            }
        }
        if !cfg!(test) {
            let mut names = vec![target_id.to_string()];
            for td in &target_dirs {
                if let Some(dn) = td.file_name().and_then(|s| s.to_str()) {
                    if !dn.is_empty() && !names.iter().any(|n| n == dn) {
                        names.push(dn.to_string());
                    }
                }
            }
            let mut roots: Vec<PathBuf> = Vec::new();
            for base in [
                "/metadata/vold/ksu/preinit",
                "/metadata/watchdog/ksu/preinit",
                "/metadata/ksu/preinit",
            ] {
                for nm in &names {
                    roots.push(PathBuf::from(base).join(nm));
                }
            }
            let _ = crate::zram_lz4kds::cleanup_at(
                &PathBuf::from("/nonexistent-menghua-preinit"),
                &roots,
                Path::new(crate::zram_lz4kds::KSUD_PATH),
                true,
            );
        }
        let mut pairs: Vec<String> = Vec::new();
        for d in &domains {
            match *d {
                "charging" => pairs.push("CHARGE_ENABLE=1".to_string()),
                "shell_temp" => pairs.push("SHELL_TEMP_INJECT=1".to_string()),
                "touch" => pairs.push("TOUCH_ENABLE=1".to_string()),
                "jierong" => pairs.push("SHUTDOWN_ENABLE=1".to_string()),
                "volume" => pairs.push("MEDIA_VOLUME_STEPS=30".to_string()),
                "zram" => pairs.push("ZRAM_ENABLE=1".to_string()),
                _ => {}
            }
        }
        if !pairs.is_empty() && !conf_update_keys(env, &pairs, true) {
            return (1, err_out("write_failed", None));
        }
        let (cfg, policy) = load_config_and_policy(env);
        let mut volume_sync_ok = 1u8;
        let mut touch_apply_ok = 1u8;
        let mut shutdown_sync_ok = 1u8;
        if domains.contains(&"volume") {
            volume_sync_ok = u8::from(crate::volume::sync_media_volume_prop(
                env,
                cfg.media_volume_steps,
            ));
        }
        if domains.contains(&"zram") {
            let _ = crate::zram_lz4kds::sync_algo_driven_preinit(
                env,
                cfg.zram_enable,
                cfg.zram_size_mb,
                &cfg.zram_algo,
            );
        }
        if domains.contains(&"touch") && cfg.touch_enable == 1 {
            touch_apply_ok = u8::from(crate::touch::apply_once(env) == 0);
        }
        if domains.contains(&"jierong") && cfg.shutdown_enable == 1 {
            shutdown_sync_ok = u8::from(crate::service::sync_shutdown_voltage_with_opts(
                env,
                cfg.shutdown_enable,
                cfg.gauge_shutdown_voltage,
                cfg.gauge_term_voltage,
                cfg.shutdown_term_enable,
                policy.cell_series,
                false,
            ));
        }
        if domains.contains(&"charging") && cfg.charge_enable == 1 && !cfg!(test) {
            let pids = find_module_pids_fast(env);
            if pids.svc_pid == 0 {
                let self_exe = std::env::current_exe()
                    .unwrap_or_else(|_| env.mod_dir.join("bin/menghua_core"));
                let _ = Command::new(self_exe)
                    .arg("service-daemon")
                    .env("MODDIR", &env.mod_dir)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn();
            }
        }
        let _ = rewrite_lines_removing_id(&decisions_path, |l| {
            l.split_once('=').is_some_and(|(k, _)| k.trim() == id_owned)
        });
        let _ = rewrite_lines_removing_id(&yields_path, |l| {
            l.split('\t').nth(1).is_some_and(|id| id.trim() == id_owned)
        });
        refresh_conflict_cache(env);
        let apply_stage = if volume_sync_ok == 0 || touch_apply_ok == 0 || shutdown_sync_ok == 0 {
            "saved_apply_failed"
        } else {
            "saved_pending_reboot"
        };
        return (
            0,
            format!(
                "RESULT=ok\nCODE=ok\nACTION=uninstall_theirs\nREBOOT_REQUIRED=1\nTOUCH_APPLY_OK={}\nVOLUME_SYNC_OK={}\nSHUTDOWN_SYNC_OK={}\nAPPLY_STAGE={}\nNEED_REBOOT=1\nNEED_REPLUG=0\nROLLED_BACK=0\n",
                touch_apply_ok, volume_sync_ok, shutdown_sync_ok, apply_stage
            ),
        );
    }

    // keep_theirs：置 0 我方冲突域并立即热释放（M04：完整采集子系统回执，不吞错）
    let mut pairs: Vec<String> = Vec::new();
    for d in &domains {
        match *d {
            "charging" => pairs.push("CHARGE_ENABLE=0".to_string()),
            "shell_temp" => pairs.push("SHELL_TEMP_INJECT=0".to_string()),
            "touch" => {
                pairs.push("TOUCH_ENABLE=0".to_string());
                pairs.push("TOUCH_AUTO_SWITCH=0".to_string());
            }
            "jierong" => {
                pairs.push("SHUTDOWN_ENABLE=0".to_string());
                pairs.push("SHUTDOWN_TERM_ENABLE=0".to_string());
            }
            "volume" => pairs.push("MEDIA_VOLUME_STEPS=0".to_string()),
            "zram" => pairs.push("ZRAM_ENABLE=0".to_string()),
            _ => {}
        }
    }
    if !pairs.is_empty() && !conf_update_keys(env, &pairs, true) {
        return (1, err_out("write_failed", None));
    }
    let (cfg, policy) = load_config_and_policy(env);
    let mut reboot = 0u8;
    let mut charge_cleanup_ok = 1u8;
    let mut touch_apply_ok = 1u8;
    let mut volume_sync_ok = 1u8;
    let mut shutdown_sync_ok = 1u8;
    if domains.contains(&"charging") && cfg.charge_enable == 0 {
        kill_module_procs(env, false);
        clear_kernel_hooks(env);
        shell_temp_inject_clear(env);
        // V3.3.0 4F（A04）：已持有 conf_lock_dir，必须走 unlocked 版本避免同进程重入自锁。
        clear_all_forces_unlocked(env, false);
        let plc_ok = sync_plc_force_buck_unlocked(env, false);
        let _ = crate::sys::mmi_set_enable(env, true);
        ht_hold_clear(env);
        let _ = fs::remove_file(env.state_file());
        let _ = fs::remove_file(env.thermal_file());
        let mut rmmod_ok = true;
        if !cfg!(test) && cvchg_loaded(env) && crate::sys::cvchg_module_owned(env) {
            rmmod_ok = Command::new(find_cmd("rmmod"))
                .arg("cvchg")
                .output()
                .map(|o| o.status.success() || !cvchg_loaded(env))
                .unwrap_or(false);
        }
        charge_cleanup_ok =
            u8::from(plc_ok && rmmod_ok && crate::sys::controlled_votables_released(env));
    }
    if domains.contains(&"shell_temp") && cfg.shell_temp_inject == 0 {
        shell_temp_inject_clear(env);
    }
    if domains.contains(&"touch") {
        touch_apply_ok = u8::from(crate::touch::restore(env) == 0);
    }
    if domains.contains(&"jierong") {
        let restore =
            crate::ddrc::effective_restore_target_mv(env, &crate::ddrc::probe_ddrc_summary(env));
        shutdown_sync_ok = u8::from(crate::service::sync_shutdown_voltage_with_opts(
            env,
            0,
            restore,
            restore,
            0,
            policy.cell_series,
            false,
        ));
    }
    if domains.contains(&"volume") {
        volume_sync_ok = u8::from(crate::volume::sync_media_volume_prop(
            env,
            cfg.media_volume_steps,
        ));
        if volume_sync_ok == 1 {
            reboot = 1;
        }
    }
    if domains.contains(&"zram") {
        let _ = crate::zram_lz4kds::disable_builtin_preinit(env);
        let _ = crate::zram_lz4kds::sync_algo_driven_preinit(
            env,
            0,
            cfg.zram_size_mb,
            &cfg.zram_algo,
        );
        reboot = 1;
    }
    // 写裁决记录（先去重同模块历史行，避免重复点击叠加多行，原子写入并校验结果）
    if !rewrite_lines_removing_id(&decisions_path, |l| {
        l.split_once('=').is_some_and(|(k, _)| k.trim() == id_owned)
    }) {
        return (1, err_out("write_failed", Some("conflict_decisions")));
    }
    let mut decisions = match fs::read_to_string(&decisions_path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(_) => return (1, err_out("read_failed", Some("conflict_decisions"))),
    };
    if !decisions.ends_with('\n') && !decisions.is_empty() {
        decisions.push('\n');
    }
    decisions.push_str(&format!("{}={}\n", target_id, domains_csv));
    if write_atomic(&decisions_path, &decisions, 0o644, true).is_err() {
        return (1, err_out("write_failed", Some("conflict_decisions")));
    }
    let _ = rewrite_lines_removing_id(&yields_path, |l| {
        l.split('\t').nth(1).is_some_and(|id| id.trim() == id_owned)
    });
    refresh_conflict_cache(env);
    let apply_failed = charge_cleanup_ok == 0
        || touch_apply_ok == 0
        || volume_sync_ok == 0
        || shutdown_sync_ok == 0;
    let apply_stage = if apply_failed {
        "saved_apply_failed"
    } else if reboot == 1 {
        "saved_pending_reboot"
    } else {
        "saved_and_applied"
    };
    (
        0,
        format!(
            "RESULT=ok\nCODE=ok\nACTION=keep_theirs\nREBOOT_REQUIRED={}\nCHARGE_CLEANUP_OK={}\nTOUCH_APPLY_OK={}\nVOLUME_SYNC_OK={}\nSHUTDOWN_SYNC_OK={}\nAPPLY_STAGE={}\nNEED_REBOOT={}\nNEED_REPLUG=0\nROLLED_BACK=0\n",
            reboot,
            charge_cleanup_ok,
            touch_apply_ok,
            volume_sync_ok,
            shutdown_sync_ok,
            apply_stage,
            reboot
        ),
    )
}
