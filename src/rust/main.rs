// SPDX-License-Identifier: GPL-2.0-only
// cvchg — Oplus-family multi-device constant-voltage charging controller (Rust).
// Architecture inspired by mingzun09/op13-cvchg (GPL-2.0-only).

mod adv_info;
mod app_charge;
mod batt_health;
mod bundle;
mod charge_limit;
mod config;
mod conflicts;
mod control;
mod ddrc;
mod device;
mod display_oc;
mod dtbo;
mod event_wait;
mod ko_elf;
mod low_batt;
mod netlink;
mod night_mode;
mod power;
mod proto_preset;
mod service;
mod sys;
mod touch;
mod units;
mod uv_unlock;
mod volume;
mod wallpaper;
mod webui;
mod zram;
mod zram_lz4kds;

use std::path::Path;
use std::process::ExitCode;

use crate::config::{check_conf_file, conf_write_default_for_policy, load_config_and_policy};
use crate::control::run_controller;
use crate::device::{check_platform_support, run_recon, DevicePolicy};
use crate::netlink::wait_for_charger;
use crate::service::{run_post_fs_data, run_service, run_service_daemon, run_uninstall};
use crate::sys::{SysEnv, MODULE_VERSION};
use crate::webui::dispatch_webui;

fn usage_text() -> String {
    format!(
        "menghua_core {} — 梦华 Ace 5 Pro 恒压充电控制器 (Rust)\n\
         Usage:\n  \
           menghua_core run              Run constant-voltage & thermal controller\n  \
           menghua_core wait [0|1]       Zero-polling netlink USB plug listener (default 1)\n  \
           menghua_core service          Boot daemon (multi-KMI insmod + wait + run + failsafe guard)\n  \
           menghua_core service-daemon   Spawn detached background service daemon (reparented)\n  \
           menghua_core post-fs-data     Early boot stale state cleanup\n  \
           menghua_core uninstall        Stop service, restore nodes/hooks, rmmod\n  \
           menghua_core recon            Read-only hardware, topology, FV & GKI CRC reconnaissance\n  \
           menghua_core bundle [csv]     Export sanitized diagnostic .zip bundle to EXPORT_DIR\n  \
           menghua_core check-platform   Verify Oplus oplus_chg_v2 votables (used by customize.sh)\n  \
           menghua_core init-conf        Generate device-calibrated default menghua_tempo.conf\n  \
           menghua_core check-conf       Read-only safety check of menghua_tempo.conf against active device policy\n  \
           menghua_core webui <cmd> ...  WebUI backend CLI (status/nodes/diag/set_conf/...)\n  \
           menghua_core touch [--loop <pid>|--once|--restore]  Touch sampling rate policy\n  \
           menghua_core zram [apply|reset]  ZRAM management\n  \
           menghua_core zram-ko-asset     Print selected LZ4KDS KO asset relative path (used by customize.sh)\n  \
           menghua_core display-oc [--parent <pid>|once|stop|ensure|probe]  Display refresh-rate OC auto-restore\n  \
           menghua_core volume           Sync media volume steps to system.prop\n  \
           menghua_core low-batt [--parent <pid>|stop|ensure]  2% low-battery hold daemon\n  \
           menghua_core --version        Print version\n  \
           menghua_core --help           Show this help\n",
        MODULE_VERSION
    )
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let sub = args.get(1).map(|s| s.as_str()).unwrap_or("");
    let env = SysEnv::from_env();

    let rc = match sub {
        "run" => run_controller(env),
        "wait" => {
            let target = args.get(2).map(|s| s.as_str()) != Some("0");
            wait_for_charger(&env.usb_online_file, target)
        }
        "service" => run_service(env),
        "service-daemon" => run_service_daemon(env),
        "post-fs-data" => run_post_fs_data(env),
        "uninstall" => run_uninstall(env),
        "recon" => {
            print!("{}", run_recon(&env));
            0
        }
        "bundle" => {
            let mut bargs = vec!["export".to_string(), "bundle".to_string()];
            bargs.extend_from_slice(&args[2..]);
            let (code, output) = dispatch_webui(&env, &bargs);
            print!("{}", output);
            code
        }
        "check-platform" => match check_platform_support(&env) {
            Ok(()) => {
                let policy = DevicePolicy::resolve(&env, 0);
                println!(
                    "platform ok: model={} series={} profile={} ufcs_cap={}mA pps_cap={}mA",
                    policy.model,
                    policy.cell_series.as_str(),
                    policy.profile_label,
                    policy.ufcs_cap_max.0,
                    policy.pps_cap_max.0
                );
                0
            }
            Err(msg) => {
                eprintln!("{}", msg);
                1
            }
        },
        "init-conf" => {
            let policy = DevicePolicy::resolve(&env, 0);
            if conf_write_default_for_policy(&env, &policy, false) {
                println!(
                    "init-conf ok: model={} series={} profile={} fv={}mV",
                    policy.model,
                    policy.cell_series.as_str(),
                    policy.profile_label,
                    policy.fv_default.0
                );
                0
            } else {
                eprintln!("init-conf failed: cannot write {}", env.conf_path.display());
                1
            }
        }
        "check-conf" => {
            let (code, output) = check_conf_file(&env);
            print!("{}", output);
            code
        }
        "webui" => {
            let (code, output) = dispatch_webui(&env, &args[2..]);
            print!("{}", output);
            code
        }
        "touch" => {
            let mode = args.get(2).map(|s| s.as_str()).unwrap_or("--loop");
            match mode {
                "--restore" => touch::restore(&env),
                "--once" => touch::apply_once(&env),
                _ => {
                    let parent = args
                        .get(3)
                        .and_then(|s| s.parse::<u32>().ok())
                        .unwrap_or(0);
                    touch::run_loop(&env, parent)
                }
            }
        }
        "zram" => {
            let act = args.get(2).map(|s| s.as_str()).unwrap_or("apply");
            let (cfg, _) = load_config_and_policy(&env);
            let root = Path::new(zram::ZRAM_ROOT);
            let dev = Path::new(zram::ZRAM_DEV);
            if act == "reset" {
                zram::reset(&env, root, dev)
            } else {
                if cfg.zram_enable == 1 && zram::detect_lz4kds(&env).module_active {
                    println!(
                        "WARN lz4kds_module_active (manual zram apply overrides the third-party lz4kds module)"
                    );
                }
                zram::apply(&env, &cfg, root, dev)
            }
        }
        "zram-ko-asset" => match zram_lz4kds::resolve_install_ko_rel(&env) {
            Ok(rel) => {
                println!("{}", rel);
                0
            }
            Err(code) => {
                eprintln!("{}", code);
                1
            }
        },
        "display-oc" => {
            let act = args.get(2).map(|s| s.as_str()).unwrap_or("loop");
            let parent = args
                .iter()
                .position(|a| a == "--parent")
                .and_then(|i| args.get(i + 1))
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(0);
            match act {
                "once" => {
                    let (cfg, _) = load_config_and_policy(&env);
                    let out = display_oc::kick_once(&env, &cfg);
                    print!("{}", out.to_kv());
                    out.exit_code()
                }
                "stop" => {
                    display_oc::stop(&env);
                    0
                }
                "ensure" => display_oc::ensure(&env),
                "probe" => {
                    if display_oc::probe_and_cache(&env).is_some() {
                        0
                    } else {
                        1
                    }
                }
                _ => display_oc::run_loop(&env, parent),
            }
        }
        "volume" => {
            let (cfg, _) = load_config_and_policy(&env);
            if volume::sync_media_volume_prop(&env, cfg.media_volume_steps) {
                0
            } else {
                1
            }
        }
        "low-batt" => {
            let act = args.get(2).map(|s| s.as_str()).unwrap_or("loop");
            let parent = args
                .iter()
                .position(|a| a == "--parent")
                .and_then(|i| args.get(i + 1))
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(0);
            let xml = low_batt::policy_xml();
            match act {
                "stop" => {
                    low_batt::stop(&env, &xml);
                    0
                }
                "ensure" => low_batt::ensure(&env, &xml),
                _ => low_batt::hold_loop(&env, parent, &xml),
            }
        }
        "--version" | "-V" | "version" => {
            println!("menghua_core {} (Rust / Ace 5 Pro)", MODULE_VERSION);
            0
        }
        "--help" | "-h" | "help" => {
            print!("{}", usage_text());
            0
        }
        _ => {
            eprint!("{}", usage_text());
            2
        }
    };

    ExitCode::from((rc & 0xff) as u8)
}

#[cfg(test)]
mod test_fixtures;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod replay_corpus;
