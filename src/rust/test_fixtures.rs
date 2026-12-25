// SPDX-License-Identifier: GPL-2.0-only
// 测试专用机型夹具（仅 #[cfg(test)] 编译，不进入发布二进制）。
// 产品机型表 `BUILTIN_PROFILES` 仅保留 PKR110；这里只保留上游 73 项控充/仿真/回放单测
// 对多机型场景所必需的最小夹具，不参与设备探测、配置生成与发布构建。
#![allow(dead_code)]

use crate::device::{DeviceProfile, SocVendor};

macro_rules! dev_profile {
    (
        $model:expr, $name:expr, $soc:expr, $series:expr,
        fv: $fv:expr, sp: $sp:expr, pps_sp: $pps_sp:expr, pps_clamp: $pps_clamp:expr,
        vmax: $vmax:expr, hred: $hred:expr, fs: $fs:expr, ufcs_cap: $ufcs_cap:expr,
        pps_cap: $pps_cap:expr, vooc_w: $vooc_w:expr, cal: $cal:expr
    ) => {
        dev_profile!(
            $model, $name, $soc, $series,
            fv: $fv, sp: $sp, pps_sp: $pps_sp, pps_clamp: $pps_clamp,
            ufcs_clamp: $pps_clamp, vmax: $vmax, hred: $hred, fs: $fs,
            ufcs_cap: $ufcs_cap, pps_cap: $pps_cap, vooc_w: $vooc_w,
            over_high: 510, cal: $cal
        )
    };
    (
        $model:expr, $name:expr, $soc:expr, $series:expr,
        fv: $fv:expr, sp: $sp:expr, pps_sp: $pps_sp:expr, pps_clamp: $pps_clamp:expr,
        vmax: $vmax:expr, hred: $hred:expr, fs: $fs:expr, ufcs_cap: $ufcs_cap:expr,
        pps_cap: $pps_cap:expr, vooc_w: $vooc_w:expr, over_high: $over_high:expr, cal: $cal:expr
    ) => {
        dev_profile!(
            $model, $name, $soc, $series,
            fv: $fv, sp: $sp, pps_sp: $pps_sp, pps_clamp: $pps_clamp,
            ufcs_clamp: $pps_clamp, vmax: $vmax, hred: $hred, fs: $fs,
            ufcs_cap: $ufcs_cap, pps_cap: $pps_cap, vooc_w: $vooc_w,
            over_high: $over_high, cal: $cal
        )
    };
    (
        $model:expr, $name:expr, $soc:expr, $series:expr,
        fv: $fv:expr, sp: $sp:expr, pps_sp: $pps_sp:expr, pps_clamp: $pps_clamp:expr,
        ufcs_clamp: $ufcs_clamp:expr, vmax: $vmax:expr, hred: $hred:expr, fs: $fs:expr,
        ufcs_cap: $ufcs_cap:expr, pps_cap: $pps_cap:expr, vooc_w: $vooc_w:expr,
        over_high: $over_high:expr, cal: $cal:expr
    ) => {
        DeviceProfile {
            model: $model,
            display_name: $name,
            soc_vendor: $soc,
            cell_series: $series,
            fv_default_mv: $fv,
            setpoint_mv: $sp,
            pps_setpoint_mv: $pps_sp,
            pps_no_ladder_clamp_mv: $pps_clamp,
            ufcs_no_ladder_clamp_mv: $ufcs_clamp,
            volt_max_mv: $vmax,
            hard_red_mv: $hred,
            failsafe_mv: $fs,
            ufcs_cap_max_ma: $ufcs_cap,
            pps_cap_max_ma: $pps_cap,
            vooc_max_w: $vooc_w,
            over_high_temp_01c: $over_high,
            calibrated: $cal,
        }
    };
}

static TEST_PROFILES: &[DeviceProfile] = &[
dev_profile!("PJZ110",  "OnePlus 13",              SocVendor::Qcom, 2, fv: 4560, sp: 4560, pps_sp: 4550, pps_clamp: 4480, vmax: 4565, hred: 4570, fs: 4575, ufcs_cap: 9100,  pps_cap: 5000, vooc_w: 100, cal: true),
dev_profile!("CPH2653", "OnePlus 13 (Global)",     SocVendor::Qcom, 2, fv: 4560, sp: 4560, pps_sp: 4550, pps_clamp: 4480, vmax: 4565, hred: 4570, fs: 4575, ufcs_cap: 9100,  pps_cap: 5000, vooc_w: 100, cal: true),
dev_profile!("PKX110",  "OnePlus 13T",             SocVendor::Qcom, 1, fv: 4550, sp: 4550, pps_sp: 4540, pps_clamp: 4480, vmax: 4555, hred: 4560, fs: 4565, ufcs_cap: 7300,  pps_cap: 5000, vooc_w: 80,  cal: true),
dev_profile!("PKJ110",  "OPPO Find X8 Ultra",      SocVendor::Qcom, 2, fv: 4560, sp: 4560, pps_sp: 4550, pps_clamp: 4480, vmax: 4565, hred: 4570, fs: 4575, ufcs_cap: 9100,  pps_cap: 5000, vooc_w: 100, cal: true),
dev_profile!("OPD2409", "OPPO Pad 4 Pro",          SocVendor::Qcom, 1, fv: 4485, sp: 4485, pps_sp: 4475, pps_clamp: 4450, vmax: 4490, hred: 4495, fs: 4505, ufcs_cap: 4000,  pps_cap: 5000, vooc_w: 67,  cal: true),
dev_profile!("PKB110",  "OPPO Find X8",            SocVendor::Mtk,  1, fv: 4500, sp: 4500, pps_sp: 4490, pps_clamp: 4480, vmax: 4505, hred: 4510, fs: 4520, ufcs_cap: 4000,  pps_cap: 5000, vooc_w: 80,  cal: true),
dev_profile!("PKT110",  "OPPO Find X8s",           SocVendor::Mtk,  1, fv: 4540, sp: 4540, pps_sp: 4530, pps_clamp: 4480, vmax: 4545, hred: 4550, fs: 4560, ufcs_cap: 7300,  pps_cap: 5000, vooc_w: 80,  cal: true),
dev_profile!("PLC110",  "OnePlus Ace 5 Ultra",     SocVendor::Mtk,  2, fv: 4560, sp: 4560, pps_sp: 4550, pps_clamp: 4480, vmax: 4565, hred: 4570, fs: 4575, ufcs_cap: 9100,  pps_cap: 3000, vooc_w: 100, cal: true),
dev_profile!("RMX6688", "realme GT7",              SocVendor::Mtk,  1, fv: 4550, sp: 4550, pps_sp: 4540, pps_clamp: 4480, vmax: 4555, hred: 4560, fs: 4565, ufcs_cap: 9100,  pps_cap: 5000, vooc_w: 100, cal: true),
dev_profile!("PLK110",  "OnePlus 15",              SocVendor::Qcom, 2, fv: 4560, sp: 4560, pps_sp: 4550, pps_clamp: 4480, vmax: 4565, hred: 4570, fs: 4575, ufcs_cap: 10900, pps_cap: 5000, vooc_w: 120, cal: true),
dev_profile!("PLZ110",  "OnePlus 15T",             SocVendor::Qcom, 1, fv: 4550, sp: 4550, pps_sp: 4540, pps_clamp: 4530, vmax: 4555, hred: 4560, fs: 4565, ufcs_cap: 9100,  pps_cap: 5000, vooc_w: 100, cal: true),
dev_profile!("PLG110",  "OPPO Find X9 Pro",        SocVendor::Mtk,  1, fv: 4550, sp: 4550, pps_sp: 4540, pps_clamp: 4480, vmax: 4555, hred: 4560, fs: 4565, ufcs_cap: 7300,  pps_cap: 5000, vooc_w: 80,  over_high: 500, cal: true),
dev_profile!("PMB110",  "OnePlus Ace 6 Ultra",     SocVendor::Mtk,  2, fv: 4560, sp: 4560, pps_sp: 4550, pps_clamp: 4550, vmax: 4565, hred: 4570, fs: 4575, ufcs_cap: 10950, pps_cap: 5000, vooc_w: 120, over_high: 500, cal: true),
dev_profile!("PYB110",  "Oplus Art 2S (PYB110)",   SocVendor::Qcom, 2, fv: 4560, sp: 4560, pps_sp: 4550, pps_clamp: 4550, vmax: 4565, hred: 4570, fs: 4575, ufcs_cap: 9100,  pps_cap: 5000, vooc_w: 100, cal: true),
dev_profile!("PMX110",  "OPPO Find X10 Pro Max",   SocVendor::Mtk,  1, fv: 4550, sp: 4550, pps_sp: 4540, pps_clamp: 4530, vmax: 4555, hred: 4560, fs: 4565, ufcs_cap: 7300,  pps_cap: 5000, vooc_w: 80,  cal: true),
dev_profile!("PJD110",  "OnePlus 12",              SocVendor::Qcom, 2, fv: 4470, sp: 4470, pps_sp: 4460, pps_clamp: 4450, vmax: 4475, hred: 4480, fs: 4490, ufcs_cap: 3000,  pps_cap: 3000, vooc_w: 100, cal: true),
dev_profile!("PJX110",  "OnePlus Ace 3 Pro",       SocVendor::Qcom, 2, fv: 4540, sp: 4540, pps_sp: 4530, pps_clamp: 4450, vmax: 4545, hred: 4550, fs: 4560, ufcs_cap: 3000,  pps_cap: 3000, vooc_w: 100, cal: true),
dev_profile!("PKG110",  "OnePlus Ace 5",           SocVendor::Qcom, 1, fv: 4550, sp: 4550, pps_sp: 4540, pps_clamp: 4480, vmax: 4555, hred: 4560, fs: 4565, ufcs_cap: 3000,  pps_cap: 5000, vooc_w: 80,  cal: true),
dev_profile!("PHZ110",  "OPPO Find X7",            SocVendor::Mtk,  2, fv: 4470, sp: 4470, pps_sp: 4460, pps_clamp: 4450, vmax: 4475, hred: 4480, fs: 4490, ufcs_cap: 3000,  pps_cap: 3000, vooc_w: 100, cal: true),
dev_profile!("RMX5060", "realme Neo7",             SocVendor::Mtk,  1, fv: 4500, sp: 4500, pps_sp: 4490, pps_clamp: 4470, vmax: 4505, hred: 4510, fs: 4520, ufcs_cap: 4000,  pps_cap: 5000, vooc_w: 80,  cal: true),
dev_profile!("RMX5010", "realme GT7 Pro",          SocVendor::Qcom, 2, fv: 4560, sp: 4560, pps_sp: 4550, pps_clamp: 4480, vmax: 4565, hred: 4570, fs: 4575, ufcs_cap: 10900, pps_cap: 5000, vooc_w: 120, cal: true),
];

/// 与 device.rs::lookup_profile 相同的分隔符边界匹配。
pub fn lookup(model: &str) -> Option<&'static DeviceProfile> {
    let m = model.trim();
    if m.is_empty() {
        return None;
    }
    let up = m.to_ascii_uppercase();
    TEST_PROFILES.iter().find(|p| {
        if up == p.model {
            return true;
        }
        if let Some(rest) = up.strip_prefix(p.model) {
            return matches!(
                rest.as_bytes().first().copied(),
                Some(b'-' | b'_' | b' ' | b'/' | b'(')
            );
        }
        false
    })
}
