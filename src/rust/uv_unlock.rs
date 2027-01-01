// SPDX-License-Identifier: GPL-2.0-only
// 解容（shutdown/term voltage unlock）安全应用与 50 mV 低压防掉电守卫。
// 纯决策层（`evaluate_uv_guard` / `evaluate_uv_conf_guard`）不触碰文件系统，便于单测；
// 薄 I/O 壳（`sync_shutdown_voltage*`）保持既有节点语义与 `.uv_guard` 文件格式不变。

use std::fs;

use crate::ddrc::{
    effective_restore_target_mv, low_vbat_guard_allow, probe_ddrc_summary, read_live_vbat_cell_mv,
    uv_conflict, UV_LOW_VBAT_GUARD_MARGIN_MV,
};
use crate::sys::{read_trimmed, vset, write_atomic, SysEnv};
use crate::units::CellSeries;

/// `.uv_guard` 拦截原因文件名（位于 `env.log_dir`）。
const UV_GUARD_FILE_NAME: &str = ".uv_guard";

/// 解容双电压节点（对齐 Shell `shutdown_volt_nodes`）。
const SHUTDOWN_VOLT_NODES: [&str; 4] = [
    "GAUGE_SHUTDOWN_VOLTAGE",
    "GAUGE_TERM_VOLTAGE",
    "TARGET_SHUTDOWN_VOLTAGE",
    "TARGET_TERM_VOLTAGE",
];

// ───────────────────────── 纯决策层（无 I/O，可单测） ─────────────────────────

/// 单个关机/截止电压节点的 50 mV 裕量决策输入。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UvGuardInput {
    /// TERM 节点（`GAUGE_TERM_VOLTAGE` / `TARGET_TERM_VOLTAGE`）。
    pub is_term: bool,
    /// 节点当前 `force_active == "1"`。
    pub cur_active: bool,
    /// 节点当前 `force_val`。
    pub cur_mv: i64,
    /// 本次是否强制该节点（`enable == 1 && (!is_term || term_enable == 1)`）。
    pub force: bool,
    /// 归一化后的目标电压 `sval`（越界回落 2800 mV）。
    pub target_mv: i64,
    /// 原厂/双保险恢复目标（`effective_restore_target_mv`）。
    pub restore_target_mv: i64,
    /// 实时单芯电压，0 = 不可用。
    pub vbat_mv: i64,
    /// 显式 `UV_FORCE=1` 放行。
    pub uv_force: bool,
}

/// 节点层决策结果。`Block.reason` 文本内已包含 `target_eff + 50` 门槛。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UvGuardDecision {
    Allow,
    Block { reason: String },
}

/// 纯函数：节点层 50 mV 守卫，逐行等价于原 `sync_shutdown_voltage_with_opts` 的
/// `target_eff` / `need_guard` / `low_vbat_guard_allow` 判定。
pub fn evaluate_uv_guard(input: &UvGuardInput) -> UvGuardDecision {
    let target_eff = if input.force {
        input.target_mv
    } else {
        input.restore_target_mv
    };
    let need_guard = if input.cur_active {
        // 解容当前生效中：抬高目标或关闭解容还原原厂档都需要 50mV 裕量。
        if input.force {
            input.target_mv > input.cur_mv
        } else {
            input.restore_target_mv > input.cur_mv
        }
    } else {
        // 当前已在原厂档：仅显式强制设高于原厂档的电压才需要 50mV 裕量；
        // 开启解容降压 (sval <= restore_target) 或保持关闭 (!force) 绝不拦截。
        input.force && input.target_mv > input.restore_target_mv
    };
    if input.is_term
        || !need_guard
        || input.uv_force
        || low_vbat_guard_allow(input.vbat_mv, target_eff)
    {
        return UvGuardDecision::Allow;
    }
    let need = target_eff + UV_LOW_VBAT_GUARD_MARGIN_MV;
    let reason = if input.vbat_mv <= 0 {
        format!("vbat_unavailable(need>{}mV)", need)
    } else {
        format!("vbat={}<need={}", input.vbat_mv, need)
    };
    UvGuardDecision::Block { reason }
}

/// 配置事务（`cmd_set_conf`）抬高/恢复关机电压时的安全门槛计算输入。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UvConfGuardInput {
    pub old_enable: u8,
    pub new_enable: u8,
    pub old_term_enable: u8,
    pub new_term_enable: u8,
    pub old_gauge_shutdown_mv: i64,
    pub new_gauge_shutdown_mv: i64,
    pub old_gauge_term_mv: i64,
    pub new_gauge_term_mv: i64,
    /// 原厂/双保险恢复目标（`effective_restore_target_mv`）。
    pub restore_target_mv: i64,
    /// 实时单芯电压；`None` = 不可用（映射为 `unavailable`）。
    pub vbat_mv: Option<i64>,
    /// 显式 `UV_FORCE=1` 放行。
    pub uv_force: bool,
}

/// 事务层决策结果。`Block.detail` 即 `uv_low_vbat` 的 `DETAIL=` 文本（已含 `target_mv`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UvConfGuardDecision {
    Allow,
    Block { detail: String },
}

/// 纯函数：配置事务层门槛，逐行等价于原 `cmd_set_conf` 内联计算。
/// 注意：事务层沿用原 `vbat <= target + 50` 拦截（等值拦截），与节点层 `>=` 放行不同，
/// 两处边界语义刻意各自保留、不统一。
pub fn evaluate_uv_conf_guard(input: &UvConfGuardInput) -> UvConfGuardDecision {
    let restore = input.restore_target_mv;
    let old_eff = if input.old_enable == 1 {
        input.old_gauge_shutdown_mv
    } else {
        restore
    };
    let new_eff = if input.new_enable == 1 {
        input.new_gauge_shutdown_mv
    } else {
        restore
    };
    let old_term_eff = if input.old_enable == 1 && input.old_term_enable == 1 {
        input.old_gauge_term_mv
    } else {
        restore
    };
    let new_term_eff = if input.new_enable == 1 && input.new_term_enable == 1 {
        input.new_gauge_term_mv
    } else {
        restore
    };
    let disabling = input.old_enable == 1 && input.new_enable == 0;
    let mut target = 0i64;
    if disabling || new_eff > old_eff {
        target = target.max(new_eff);
    }
    if (disabling && input.old_term_enable == 1) || new_term_eff > old_term_eff {
        target = target.max(new_term_eff);
    }
    if target <= 0 || input.uv_force {
        return UvConfGuardDecision::Allow;
    }
    let blocked = match input.vbat_mv {
        Some(v) => v <= target + UV_LOW_VBAT_GUARD_MARGIN_MV,
        None => true,
    };
    if !blocked {
        return UvConfGuardDecision::Allow;
    }
    let detail = format!(
        "vbat_cell_mv={};target_mv={}",
        input
            .vbat_mv
            .map(|v| v.to_string())
            .unwrap_or_else(|| "unavailable".to_string()),
        target
    );
    UvConfGuardDecision::Block { detail }
}

// ───────────────────────── 薄 I/O 壳（保持原签名） ─────────────────────────

/// 解容双电压安全应用（对齐 Shell `sync_shutdown_voltage`）：
/// `SHUTDOWN_ENABLE=1` 强制 SHUTDOWN 节点；TERM 节点仅 `SHUTDOWN_TERM_ENABLE=1` 时强制，
/// 否则释放；`SHUTDOWN_ENABLE=0` 全部释放。电压越界按默认 2800mV。
pub fn sync_shutdown_voltage(
    env: &SysEnv,
    enable: u8,
    shutdown_mv: i64,
    term_mv: i64,
    term_enable: u8,
) -> bool {
    let (_, policy) = crate::config::load_config_and_policy(env);
    sync_shutdown_voltage_with_opts(
        env,
        enable,
        shutdown_mv,
        term_mv,
        term_enable,
        policy.cell_series,
        false,
    )
}

/// 解容双电压安全应用（可注入电芯串联数与 `uv_force`；`cmd_set_conf` 事务校验通过后透传
/// `uv_force=true` 以避免 1mV 边界差导致二次拦截）。
pub fn sync_shutdown_voltage_with_opts(
    env: &SysEnv,
    enable: u8,
    shutdown_mv: i64,
    term_mv: i64,
    term_enable: u8,
    cell_series: CellSeries,
    uv_force: bool,
) -> bool {
    if env.dry_run {
        return true;
    }
    let sval = if (2600..=3500).contains(&shutdown_mv) {
        shutdown_mv
    } else {
        2800
    };
    let tval = if (2600..=3500).contains(&term_mv) {
        term_mv
    } else {
        sval
    };
    let conflict = uv_conflict(env);
    let restore_target = effective_restore_target_mv(env, &probe_ddrc_summary(env));
    let vbat_mv = read_live_vbat_cell_mv(env, cell_series).unwrap_or(0);
    let mut ok = true;
    let mut guard_blocked = false;
    let mut seen_shutdown = 0usize;
    let mut seen_term = 0usize;
    for node in SHUTDOWN_VOLT_NODES {
        let is_term = node == "GAUGE_TERM_VOLTAGE" || node == "TARGET_TERM_VOLTAGE";
        let force = enable == 1 && (!is_term || term_enable == 1);
        let fa = env.vot_dir.join(node).join("force_active");
        let fv = env.vot_dir.join(node).join("force_val");
        if !fa.exists() || !fv.exists() {
            continue;
        }
        if is_term {
            seen_term += 1;
        } else {
            seen_shutdown += 1;
        }
        if conflict != "none" {
            // V3.6.0 MHT-P1-15：检测到外部独立 uvctl/uv2800 解容模块时，整组让渡全部 4 个
            // SHUTDOWN + TERM 电压节点，绝不单边清零对方的 TERM_VOLTAGE。
            continue;
        }
        let cur = read_trimmed(&fv)
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);
        let cur_active = read_trimmed(&fa).as_deref() == Some("1");
        let decision = evaluate_uv_guard(&UvGuardInput {
            is_term,
            cur_active,
            cur_mv: cur,
            force,
            target_mv: sval,
            restore_target_mv: restore_target,
            vbat_mv,
            uv_force,
        });
        if let UvGuardDecision::Block { reason } = decision {
            guard_blocked = true;
            write_uv_guard(env, &reason);
            ok = false;
            continue;
        }
        if force {
            let v = if is_term { tval } else { sval };
            ok &= vset(env, &fv, &v.to_string());
            ok &= vset(env, &fa, "1");
        } else {
            ok &= vset(env, &fa, "0");
            ok &= vset(env, &fv, "0");
        }
    }
    // V3.3.0 4G（B01/纠偏 3）：按「关机电压组 / 截止电压组」分组判定缺节点，绝不因别名节点缺失误伤；
    // 外部独立模块让渡态（conflict != "none"）不作为缺节点失败。
    if enable == 1 && conflict == "none" && seen_shutdown == 0 {
        ok = false;
    }
    if enable == 1 && term_enable == 1 && conflict == "none" && seen_term == 0 {
        ok = false;
    }
    if !guard_blocked {
        clear_uv_guard(env);
    }
    ok
}

/// V3.3.0 4G（B01）：现场是否存在任一「关机电压组」/「截止电压组」节点文件对。
pub fn shutdown_nodes_present(env: &SysEnv, term: bool) -> bool {
    let nodes: &[&str] = if term {
        &["GAUGE_TERM_VOLTAGE", "TARGET_TERM_VOLTAGE"]
    } else {
        &["GAUGE_SHUTDOWN_VOLTAGE", "TARGET_SHUTDOWN_VOLTAGE"]
    };
    nodes.iter().any(|n| {
        let d = env.vot_dir.join(n);
        d.join("force_active").exists() && d.join("force_val").exists()
    })
}

/// 读取 `.uv_guard` 拦截原因；无文件 / 空文件返回 `None`。
pub fn uv_guard_reason(env: &SysEnv) -> Option<String> {
    read_trimmed(&env.log_dir.join(UV_GUARD_FILE_NAME)).filter(|s| !s.is_empty())
}

fn write_uv_guard(env: &SysEnv, reason: &str) {
    let _ = write_atomic(
        &env.log_dir.join(UV_GUARD_FILE_NAME),
        &format!("{}\n", reason),
        0o644,
        false,
    );
}

fn clear_uv_guard(env: &SysEnv) {
    let _ = fs::remove_file(env.log_dir.join(UV_GUARD_FILE_NAME));
}
