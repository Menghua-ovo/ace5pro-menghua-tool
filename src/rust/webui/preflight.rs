// SPDX-License-Identifier: GPL-2.0-only
// V3.6.0 F06：升级前资产盘点与迁移核对只读清单（7 项固定盘点，PF_READY=1 当且仅当 PF_WARN_COUNT==0）。

use crate::config::{check_conf_file, load_config_and_policy};
use crate::conflicts::scan_conflicts;
use crate::sys::{try_read_kv_file, try_read_kv_literal_file, SysEnv};
use crate::zram_lz4kds::{refresh_pending_path, PREINIT_CONF, PREINIT_DIR, PREINIT_KO};

use super::csv::load_session_notes_map;
use super::storage::collect_storage_stats;
use super::timeline::sanitize_tl_field;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreflightItem {
    pub id: &'static str,
    pub status: &'static str, // ok | warn | info
    pub label: &'static str,
    pub detail: String,
}

pub(crate) fn collect_preflight_items(env: &SysEnv) -> Vec<PreflightItem> {
    let (cfg, _) = load_config_and_policy(env);
    let mut items = Vec::with_capacity(7);

    // 1. conf：主配置存在性、解析与政策校验
    {
        let conf_path = env.conf_read_path();
        let (rc, msg) = check_conf_file(env);
        let (status, detail) = if rc == 0 {
            let fname = conf_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("menghua_tempo.conf");
            ("ok", format!("{} 校验通过，升级将无损保留", fname))
        } else if rc == 2 && !conf_path.exists() {
            ("info", "尚未落盘主配置，安装/启动时将自动生成默认配置".to_string())
        } else {
            let first = msg.lines().next().unwrap_or("配置存在告警或不可读");
            ("warn", first.to_string())
        };
        items.push(PreflightItem {
            id: "conf",
            status,
            label: "主配置校验",
            detail,
        });
    }

    // 2. rules：触控规则 + 前台充电规则 + 应用中文名缓存
    {
        let touch_r = try_read_kv_file(&env.mod_dir.join("touch_rules.conf"));
        let app_r = try_read_kv_file(&env.mod_dir.join("app_charge_rules.conf"));
        let names_r = try_read_kv_literal_file(&env.mod_dir.join("app_names.conf"));
        let (status, detail) = match (touch_r, app_r, names_r) {
            (Ok(tr), Ok(ar), Ok(nr)) => {
                let total = tr.len() + ar.len() + nr.len();
                let st = if total > 0 { "ok" } else { "info" };
                (
                    st,
                    format!(
                        "触控 {} 条 · 前台联动 {} 条 · 应用别名 {} 条",
                        tr.len(),
                        ar.len(),
                        nr.len()
                    ),
                )
            }
            _ => ("warn", "部分规则文件存在读取异常，建议先核查权限".to_string()),
        };
        items.push(PreflightItem {
            id: "rules",
            status,
            label: "应用规则资产",
            detail,
        });
    }

    // 3. sessions：历史 CSV 份数、用户备注条数与存储预算
    {
        let stats = collect_storage_stats(env, &cfg);
        let note_count = load_session_notes_map(env).len();
        let mb = stats.total_bytes as f64 / (1024.0 * 1024.0);
        let (status, detail) = if stats.over_budget {
            (
                "warn",
                format!(
                    "CSV {} 份 / 备注 {} 条 / {:.1} MiB（超出预算 {}/{}MiB）",
                    stats.csv_count, note_count, mb, cfg.csv_max_files, cfg.log_budget_mb
                ),
            )
        } else {
            (
                "ok",
                format!(
                    "CSV {} 份 · 备注 {} 条 · 占用 {:.1} MiB（预算内）",
                    stats.csv_count, note_count, mb
                ),
            )
        };
        items.push(PreflightItem {
            id: "sessions",
            status,
            label: "充电会话与预算",
            detail,
        });
    }

    // 4. wallpaper：.ui_prefs.json 与自定义双壁纸存在性
    {
        let prefs_ok = env
            .log_dir
            .join(".ui_prefs.json")
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() > 2);
        let (wp_ok, wp_sz, _) = crate::wallpaper::wallpaper_meta(env);
        let (hero_ok, hero_sz, _) = crate::wallpaper::hero_bg_meta(env);
        let any_asset = prefs_ok || wp_ok || hero_ok;
        let detail = if any_asset {
            format!(
                "偏好镜像={} · 背景壁纸={}KB · 状态卡图={}KB",
                if prefs_ok { "已存" } else { "无" },
                wp_sz / 1024,
                hero_sz / 1024
            )
        } else {
            "未配置自定义壁纸与外观镜像（默认主题）".to_string()
        };
        items.push(PreflightItem {
            id: "wallpaper",
            status: if any_asset { "ok" } else { "info" },
            label: "外观与壁纸资产",
            detail,
        });
    }

    // 5. preinit：内置 LZ4KDS preinit 归属一致性（补强 #3：未启用且无 preinit/ 时不误报 warn）
    {
        let lz4kds = crate::zram::detect_lz4kds(env);
        let preinit_dir = env.mod_dir.join(PREINIT_DIR);
        let has_dir = preinit_dir.is_dir();
        let has_ko = preinit_dir.join(PREINIT_KO).is_file();
        let has_conf = preinit_dir.join(PREINIT_CONF).is_file();
        let pending = refresh_pending_path(env).is_file();
        let (status, detail) = if pending {
            (
                "warn",
                "存在待完成的 ksud preinit 刷新标记，建议先重启确认".to_string(),
            )
        } else if lz4kds.builtin_preinit_enabled || has_dir {
            if has_ko && has_conf {
                ("ok", "内置 LZ4KDS preinit 驱动与配置齐全".to_string())
            } else {
                (
                    "warn",
                    format!(
                        "preinit 资产不完整（ko={} conf={}），建议重新启用或关闭清理",
                        u8::from(has_ko),
                        u8::from(has_conf)
                    ),
                )
            }
        } else {
            ("info", "未启用内置 LZ4KDS preinit 侧载".to_string())
        };
        items.push(PreflightItem {
            id: "preinit",
            status,
            label: "ZRAM preinit 归属",
            detail,
        });
    }

    // 6. low_batt_bak：防低电超级省电原始备份完整性
    {
        let applied = env.log_dir.join(".devicepolicy.applied").is_file();
        let has_bak = env.log_dir.join("devicepolicy.orig.xml").is_file()
            || env.log_dir.join(".devicepolicy.orig").is_file();
        let (status, detail) = if applied && !has_bak {
            (
                "warn",
                "已应用防超级省电覆盖但缺失 devicepolicy.orig.xml 原始备份".to_string(),
            )
        } else if has_bak {
            ("ok", "devicepolicy 原始备份完整，可随时无损还原".to_string())
        } else {
            ("info", "未启用原生防超级省电覆盖".to_string())
        };
        items.push(PreflightItem {
            id: "low_batt_bak",
            status,
            label: "防省电原始备份",
            detail,
        });
    }

    // 7. conflicts：待处理冲突模块与裁决记录
    {
        let rep = scan_conflicts(env);
        let pending = rep
            .conflicts
            .iter()
            .filter(|c| !c.acked && !c.our_yielded)
            .count();
        let dec_count = try_read_kv_file(&env.log_dir.join("conflict_decisions.conf"))
            .map(|v| v.len())
            .unwrap_or(0);
        let (status, detail) = if pending > 0 {
            (
                "warn",
                format!(
                    "存在 {} 项待处理冲突模块（已扫描 {} 个，已裁决 {} 条）",
                    pending, rep.scanned_total, dec_count
                ),
            )
        } else {
            (
                "ok",
                format!(
                    "无待处理冲突（已扫描 {} 个模块，裁决记录 {} 条）",
                    rep.scanned_total, dec_count
                ),
            )
        };
        items.push(PreflightItem {
            id: "conflicts",
            status,
            label: "模块冲突体检",
            detail,
        });
    }

    items
}

pub(crate) fn cmd_preflight_audit(env: &SysEnv) -> (i32, String) {
    let items = collect_preflight_items(env);
    let warn_count = items.iter().filter(|it| it.status == "warn").count();
    let ready = u8::from(warn_count == 0);
    let mut out = String::with_capacity(512);
    out.push_str("RESULT=ok\n");
    out.push_str(&format!("PF_READY={}\n", ready));
    out.push_str(&format!("PF_WARN_COUNT={}\n", warn_count));
    out.push_str(&format!("PF_ITEM_COUNT={}\n", items.len()));
    for (i, it) in items.iter().enumerate() {
        out.push_str(&format!(
            "PF_ITEM_{}={}|{}|{}|{}\n",
            i + 1,
            sanitize_tl_field(it.id),
            sanitize_tl_field(it.status),
            sanitize_tl_field(it.label),
            sanitize_tl_field(&it.detail),
        ));
    }
    (0, out)
}
