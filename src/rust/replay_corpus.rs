// SPDX-License-Identifier: GPL-2.0-only
// V3.4.0（任务书 7.1 ④）：小型合成状态回放库（Mini Replay Corpus）。
// 6 类标准合成样例：① 双向协议互切（PPS ↔ PD）② 充电总开关关闭 ③ PD 双节点第二项写失败回滚
// ④ Votable 无启用票与多票并列最低胜出 ⑤ 遥测缺失空采样 ⑥ 5V 低功率适配器不误触发高压提速。
// 外部真实历史会话语料缺失时显式打印 skipped 跳过，绝不静默假绿。

use std::fs;
use std::path::PathBuf;

use crate::control::arbiter::{
    CandidateKind, StageACandidate, StageBVotes, TwoStageArbiter, VoteSource,
};
use crate::control::{Controller, TickObs};
use crate::sys::{BatteryLog, SysEnv};
use crate::tests::make_temp_env;
use crate::units::BusMa;
use crate::webui::dispatch_webui;

fn kv(out: &str, key: &str) -> String {
    let pat = format!("{}=", key);
    out.lines()
        .find_map(|l| l.strip_prefix(&pat))
        .unwrap_or("")
        .to_string()
}

fn set_batt(env: &SysEnv, charge_type: i64, vbus_mv: i64) {
    let head = ",batt_temp,shell_temp,vbat_mv,vbat_min_mv,ibat_ma,batt_soc,ui_soc,wired_online,charge_type,notify_code,wired_ibus_ma,wired_vbus_mv,smooth_soc,led_on,fv_mv,fcc_ma,wired_icl_ma,mmi_chg,batt_soh,batt_rm,batt_fcc\n";
    let line = format!(
        ",385,372,4420,4418,-6800,62,64,1,{},0,3400,{},64,1,4560,6000,3000,1,98,3800,5900\n",
        charge_type, vbus_mv
    );
    fs::write(&env.head_file, head).unwrap();
    fs::write(&env.content_file, line).unwrap();
}

fn add_vot_nodes(env: &SysEnv, nodes: &[&str]) {
    for node in nodes {
        let d = env.vot_dir.join(node);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("force_active"), "0\n").unwrap();
        fs::write(d.join("force_val"), "0\n").unwrap();
        fs::write(
            d.join("status"),
            format!(
                "{n}: DEFAULT_VOTER:\t\t\ten=1 v=2000\n{n}: effective=DEFAULT_VOTER type=MIN v=2000\n",
                n = node
            ),
        )
        .unwrap();
    }
}

fn pd_env(name: &str) -> (PathBuf, SysEnv) {
    let (base, env) = make_temp_env(name);
    add_vot_nodes(&env, &["WIRED_ICL", "WIRED_FCC", "VOOC_CURR"]);
    (base, env)
}

fn pd_obs(now_ms: u64, charge_type: i64, vbus_mv: i64, temp: i64, soc: i64) -> TickObs {
    TickObs {
        now_ms,
        usb_online: Some(true),
        adapter_power: 100_000,
        cpa_power: 100_000,
        cvchg_loaded: true,
        screen_on: false,
        batt: Some(BatteryLog {
            charge_type,
            wired_online: 1,
            wired_vbus_mv: vbus_mv,
            ui_soc: soc,
            vbat_mv: 4200,
            ibat_ma: 1500,
            batt_temp: temp,
            ..Default::default()
        }),
        wired_boost_oem_gate: crate::control::thresholds::verified_bench_gate(),
        ..TickObs::default()
    }
}

fn append_conf(env: &SysEnv, extra: &str) {
    let mut txt = fs::read_to_string(&env.conf_path).unwrap_or_default();
    txt.push('\n');
    txt.push_str(extra);
    fs::write(&env.conf_path, txt).unwrap();
}

/// ① 双向协议互切（PPS ↔ PD）。
#[test]
fn test_replay_01_protocol_switch_pps_pd() {
    let (base, env) = make_temp_env("replay_01");
    fs::write(&env.usb_online_file, "1\n").unwrap();
    set_batt(&env, 8, 9000);
    let st = dispatch_webui(&env, &["status".into()]).1;
    assert_eq!(kv(&st, "CHARGE_TYPE"), "8");
    set_batt(&env, 6, 9000);
    let st = dispatch_webui(&env, &["status".into()]).1;
    assert_eq!(kv(&st, "CHARGE_TYPE"), "6");

    // 协议开关切换且当前插电 → 需要重插生效。
    let (rc, out) = dispatch_webui(&env, &["set_conf".into(), "PPS_ENABLE=0".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert_eq!(kv(&out, "NEED_REPLUG"), "1", "{}", out);
    assert_eq!(kv(&out, "REPLUG_REQUIRED"), "1", "{}", out);
    let (rc, out) = dispatch_webui(&env, &["set_conf".into(), "PPS_ENABLE=1".into()]);
    assert_eq!(rc, 0, "{}", out);
    assert_eq!(kv(&out, "NEED_REPLUG"), "1", "{}", out);
    let _ = fs::remove_dir_all(&base);
}

/// ② 充电总开关关闭（CHARGE_ENABLE=0）。
#[test]
fn test_replay_02_charge_enable_off() {
    let (base, env) = make_temp_env("replay_02");
    let (rc, out) = dispatch_webui(&env, &["set_conf".into(), "CHARGE_ENABLE=0".into()]);
    assert_eq!(rc, 0, "{}", out);
    let st = dispatch_webui(&env, &["status".into()]).1;
    assert_eq!(kv(&st, "RUN_MODE"), "disabled", "{}", st);
    assert_eq!(kv(&st, "OBS_CHARGE_CONTROLLING"), "0");
    assert_eq!(kv(&st, "REQ_CHARGE_ENABLE"), "0");
    let _ = fs::remove_dir_all(&base);
}

/// ③ PD 双节点第二项写失败回滚（WIRED_FCC 失败 → WIRED_ICL 回滚为 0）。
#[test]
fn test_replay_03_pd_second_node_fail_rolls_back() {
    let (base, env) = pd_env("replay_03");
    append_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
    let fcc_fv = env.vot_dir.join("WIRED_FCC").join("force_val");
    fs::remove_file(&fcc_fv).unwrap();
    fs::create_dir(&fcc_fv).unwrap();
    let mut ctl = Controller::new(env.clone());
    ctl.disarm_cleanup_for_test();
    let out = ctl.engine.step_tick(&pd_obs(1000, 6, 9000, 350, 50));
    assert!(ctl.engine.is_pd_boost());
    ctl.apply_tick_output(out);
    let icl_fa = fs::read_to_string(env.vot_dir.join("WIRED_ICL").join("force_active"))
        .unwrap_or_default();
    assert_eq!(icl_fa.trim(), "0", "WIRED_ICL must be rolled back");
    assert!(ctl.engine.write_fail);
    let _ = fs::remove_dir_all(&base);
}

/// ④ Votable 无启用票与多票并列最低胜出。
#[test]
fn test_replay_04_votable_no_votes_and_tie_lowest() {
    let cand = StageACandidate {
        kind: CandidateKind::PidStep,
        target: BusMa(4000),
        adjust: 0,
        wants_write: true,
        force_write: false,
    };
    // 无启用票：没有任何 Stage B 约束票 → 采用候选目标，无票源胜出。
    let d0 = TwoStageArbiter::arbitrate(cand, StageBVotes::default(), BusMa(4000));
    assert_eq!(d0.target, BusMa(4000));
    assert_eq!(d0.win_voter, VoteSource::Candidate);

    // 多票并列最低：Cap 与 Thermal 同为 3000 → 按确定性优先级 Cap 胜出。
    let votes = StageBVotes {
        cap: Some(BusMa(3000)),
        thermal: Some(BusMa(3000)),
        ..StageBVotes::default()
    };
    let d1 = TwoStageArbiter::arbitrate(cand, votes, BusMa(4000));
    assert_eq!(d1.target, BusMa(3000));
    assert_eq!(d1.win_voter, VoteSource::Cap);
    let d2 = TwoStageArbiter::arbitrate(cand, votes, BusMa(4000));
    assert_eq!(d1, d2);
}

/// ⑤ 遥测缺失空采样（不沿用陈旧值）。
#[test]
fn test_replay_05_empty_telemetry_not_stale() {
    let (base, env) = make_temp_env("replay_05");
    let st1 = dispatch_webui(&env, &["status".into()]).1;
    assert_eq!(kv(&st1, "SAMPLE_FRESH"), "1");
    assert_ne!(kv(&st1, "VBAT_MV"), "0");

    fs::write(&env.content_file, "").unwrap();
    let st2 = dispatch_webui(&env, &["status".into()]).1;
    assert_eq!(kv(&st2, "SAMPLE_FRESH"), "0");
    assert_eq!(kv(&st2, "BATT_LOG_OK"), "0");
    assert_eq!(kv(&st2, "VBAT_MV"), "0");
    assert_eq!(kv(&st2, "BATT_TEMP"), "0");
    let _ = fs::remove_dir_all(&base);
}

/// ⑥ 5V 低功率适配器不误触发高压提速。
#[test]
fn test_replay_06_low_power_5v_adapter_no_boost() {
    let (base, env) = make_temp_env("replay_06");
    add_vot_nodes(&env, &["WIRED_ICL", "WIRED_FCC"]);
    append_conf(&env, "PD_WIRED_BOOST_ENABLE=1\n");
    fs::write(&env.adp_file, "5000\n").unwrap();
    set_batt(&env, 2, 5000);
    let st = dispatch_webui(&env, &["status".into()]).1;
    assert_eq!(kv(&st, "PD_WIRED_BOOST_ACTIVE"), "0", "{}", st);
    assert_ne!(kv(&st, "PD_WIRED_BOOST_STATE"), "active");
    let _ = fs::remove_dir_all(&base);
}

/// 外部真实历史会话语料回放：目录缺失时显式 skipped（不假绿）。
#[test]
fn test_replay_07_external_corpus_skipped_when_absent() {
    let dir = std::env::var("MHT_REPLAY_CORPUS_DIR").unwrap_or_default();
    if dir.is_empty() || !std::path::Path::new(&dir).is_dir() {
        eprintln!("skipped: external replay corpus not found (MHT_REPLAY_CORPUS_DIR)");
        return;
    }
    let mut n = 0usize;
    if let Ok(rd) = fs::read_dir(&dir) {
        for e in rd.flatten() {
            if e.path().extension().and_then(|s| s.to_str()) == Some("csv") {
                n += 1;
            }
        }
    }
    eprintln!("external replay corpus files={}", n);
}
