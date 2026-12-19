# 梦华 Ace 5 Pro 工具箱（Menghua Tool for Ace 5 Pro / MHT）

- **当前版本**：`V2.2.0`（`versionCode=20200`）
- **适用环境**：一加 Ace 5 Pro（`PKR110` / ColorOS 15–17 / KernelSU & Magisk）
- **作者**：酷安@使一颗心免于哀伤_ / GitHub@Menghua-ovo
- **致谢**：恒压充电部分基于 [`aapplle/op13-cvchg`](https://github.com/aapplle/op13-cvchg)（原作者 `aapplle`，GPL-2.0）适配；Ace 5 Pro 适配、功率曲线与充电监控、亮屏快充、解容、触控按应用切换、媒体音量、ZRAM、2% 防省电及后续维护由 [酷安@使一颗心免于哀伤_](https://www.coolapk.com/u/2890594) / [GitHub@Menghua-ovo](https://github.com/Menghua-ovo) 完成。
- **快速跳转**：[功能一览](#功能一览) · [适配性矩阵](#-适配性矩阵) · [dtbo 配对](#-配对项目ace5pro-dtbo-tweaker) · [APK 外壳](#-apk-外壳可选commenghuaace5pro) · [配置说明](#配置说明menghua_ace5proconf) · [常见问题 FAQ](#-常见问题faq) · [版本演进](#近期版本演进)

## 功能一览

> 一张表看完这个模块能做什么、能改到什么范围。详细说明见下方各章节。

| 分类 | 功能 | 范围 / 说明 |
|---|---|---|
| ⚡ **充电** | 闭环恒压充电 | `SETPOINT` 4300–4585 mV，PID 三参各 0–100 |
| | 解锁 5A PPS 快充 | **原机 3A / 约 33W** → **解锁 5A / 约 55W**（`PPS_CAP_MAX` 500–5000 mA）—— **硬前提：需刷入修改版 dtbo** |
| | 公版 UFCS 7A | 第三方 UFCS 路径：配合修改版 dtbo（`ufcs_ibat_over_third=7500`、third 阶梯 7000mA 起）可放开到 7A；模块 `CAP_MAX=13700` 不主动封顶，实际受充电头、温度、线材与原厂策略限制。**官方 100W 走私有 UFCS（11V/9.1A），原厂已放开，与本项无关** |
| | 亮屏快充 | `BRIGHT_SCREEN_CAP_MAX` 亮屏上限 / `SCREEN_OFF_CAP_MAX` 息屏上限，接管 `WIRED_FCC` 投票，解除原厂亮屏 7~9W 限流 |
| | 闭环温控 | `THERMAL_TARGET` 30.0–50.0 ℃；最低电流 300–2000 mA |
| | 高温交还原厂 | `ENGAGE_MAX_TEMP` 35.0–50.0 ℃，带滞回恢复 |
| | 协议独立开关 | UFCS / VOOC / PPS 各自可关（三者不可全关） |
| | 起始爬升 | `RAMP_COARSE_MA` 0–2000 mA/拍，0 = 关闭粗调 |
| | 满充终止 | 100–3000 mA / 90–100% SOC / 连续 1–10 拍 |
| | 过压三重保护 | `VOL_MAX` → `HARD_RED` → `FAILSAFE` 锁存 |
| | 重接管熔断 | `MAX_REENGAGE` 0–10 次（0 = 首次掉线即熔断） |
| | 槽位保护 | `SOC_CV_ONLY` / `VBAT_CV_ONLY` 双条件 |
| 🔋 **电源** | 解容（关机 / 截止电压） | 默认只改软件关机电压 `GAUGE_SHUTDOWN_VOLTAGE`（2800，原厂 3100），电量计截止电压 `GAUGE_TERM_VOLTAGE` 默认释放投票、保持原厂；高级选项 `SHUTDOWN_TERM_ENABLE=1` 才同时改 TERM。可开关，走 votable 动态下发，随时可回收 |
| | 防超级省电 | 可选**原生策略**（`oplusdevicepolicy` 关闭超级省电，自动备份/恢复策略 XML）或**电量伪装**（≤2% 时 dumpsys 锁定 2%）；默认关闭 |
| 👆 **触控** | 采样率 | 120 / 240 / 360 快捷 + 60–1000 Hz 自定义 |
| | 全局 + 按应用切换 | 可设全局档（`TOUCH_RATE_GLOBAL`），也可按应用指定；前台应用命中规则时自动切换，规则可增删改，应用名可搜索 |
| | 触控 XML | 4 个文件 bind mount，失败回退 overlayfs |
| 🔊 **音频** | 媒体音量档数 | 15 / 30 / 50 快捷 + 5–100 自定义（重启生效） |
| 🧠 **内存** | ZRAM 压缩 | 算法自动检测（lzo / lz4 / zstd…），容量 256–32768 MB |
| 🎨 **界面** | WebUI | MIUIX / Material 3 双风格，亮暗色独立调节，自定义强调色 |
| | 实时功率曲线 | 充电监控与可视化 |
| | **APK 外壳（可选）** | 桌面图标直接进 WebUI，省去「管理器 → 模块 → 打开」三层；**纯体验优化，不装也完全不影响功能** |
| ⚙️ **内核钩子** | 满充票拦截 | 需 ko，不可用时自动降级为纯用户态控流 |
| | 阶梯末档改写 | 需 ko，margin 0–40 mV |


## 🧩 适配性矩阵

**两个独立条件决定了你能用到哪些功能** —— 先看这张表判断自己的环境：

1. **内核 KMI 是否为 `6.6-android15-8-4k`** → 决定模块自带的 `ko` 能否加载（`service.sh` 按 KMI 自动判断，无需手动操作）
2. **是否刷了修改版 dtbo** → 决定硬件上限能否放开（需单独刷写，见下方配对项目）

### 一、环境 × 功能可用性

| 功能 | 内核匹配<br>（ko 可用） | 内核不匹配<br>（无 ko） | 需刷<br>dtbo | 缺失时的表现 |
|---|:---:|:---:|:---:|---|
| 闭环恒压充电 / 温控 / 高温交还 | ✅ | ✅ | — | 无 ko 时降级为纯用户态控流 |
| 协议独立开关（UFCS / VOOC / PPS） | ✅ | ✅ | — | 无 ko 时仍可用 |
| **亮屏快充** | ✅ | ✅ | — | 只需 `WIRED_FCC` 节点，缺失则静默跳过 |
| **解容（关机 / 截止电压）** | ✅ | ✅ | — | 只需 votable 节点，缺失则保持原厂投票 |
| 触控采样率 | ✅ | ✅ | — | 独立服务，与 ko 无关 |
| **触控按应用自动切换** | ✅ | ✅ | — | 需 `dumpsys activity`，取不到则回落全局档 |
| 应用选择器 / 名称映射 | ✅ | ✅ | — | 需 `pm list packages`，为空时可手输包名 |
| 媒体音量总阶数 | ✅ | ✅ | — | 需重启生效 |
| ZRAM 内存压缩 | ✅ | ✅ | — | 算法自动检测，不支持则回退 |
| 防超级省电（原生策略 / 电量伪装） | ✅ | ✅ | — | 原生策略依赖 `oplusdevicepolicy` 服务 |
| 多页 WebUI / 实时功率曲线 | ✅ | ✅ | — | — |
| **内核钩子**（满充票 / 阶梯末档 / WARM / PDO） | ✅ | ❌ | — | **必须 ko**；无 ko 自动关闭全部钩子 |
| **SuperVOOC 提速** | ✅ | ❌ | — | **必须 ko**（`warm_hook` 把 WARM 门槛 44→50°C）；**与 dtbo 无关** |
| **5A PPS 快充** | ✅ 5A | ⚠️ 仅 3A | **必需** | 无 dtbo 停在原机 3A（约 33W） |
| **公版 UFCS 7A** | ✅ 可用 | ⚠️ 受限 | **必需** | 无 dtbo 停在原厂 third 路径（阈值 5400mA / 阶梯 3000mA 起） |
| **屏幕刷新率 OC** | ❌ 未实现 | ❌ 未实现 | **必需** | 本模块不涉及；技术上 `ko` 层亦可实现，但未纳入本模块（风险较高），当前只能靠 dtbo |

### 二、系统节点依赖明细

| 功能 | 依赖的节点 / 工具 |
|---|---|
| 恒压充电 / 温控 / 协议开关 | `/proc/oplus-votable/*`（`UFCS_CURR` / `PPS_CURR` / `WIRED_FCC` / `VOOC_CURR`） |
| **亮屏快充** | `/proc/oplus-votable/WIRED_FCC`、`debug.tracing.screen_state` |
| **解容** | 默认 `GAUGE_SHUTDOWN_VOLTAGE` / `TARGET_SHUTDOWN_VOLTAGE`；高级选项再加 `GAUGE_TERM_VOLTAGE` / `TARGET_TERM_VOLTAGE` |
| **5A PPS** | DT `curr_max_ma`、`pps_ibat_over_*`、`pps_full_normal_*_vbat` |
| 触控采样率 | `touchHidlTest` 寄存器 |
| **触控按应用切换** | `dumpsys activity activities`（`ResumedActivity`） |
| 应用选择器 | `pm list packages` + `pm path` |
| 媒体音量 | `system.prop` 的 `ro.config.media_vol_steps` |
| ZRAM | `/sys/block/zram0`（`comp_algorithm` / `disksize`） |
| 防超级省电 | `oplusdevicepolicy` 服务（原生策略）/ `dumpsys battery set/reset`（电量伪装） |
| 内核钩子 | `/sys/module/cvchg/parameters/puc_stat` |

### 三、结论

- **只刷模块**：除「内核钩子 / SuperVOOC 提速」（需 ko，`6.6-android15-8-4k` KMI 自动加载）与「5A PPS / 公版 UFCS 7A / 屏幕 OC」（需 dtbo）之外，**全部功能可用**。
- **刷了 dtbo**：额外获得 **5A PPS（原机 3A → 5A）**、**公版 UFCS 7A（third 路径）** 与 **屏幕刷新率 OC**。官方 100W 充电头的私有 UFCS 9.1A 路径原厂就是放开的，不依赖 dtbo 补丁。
- **dtbo 不是必需品** —— 不刷也能正常用，只是 PPS 停在原机 3A。
- **关于屏幕 OC**：理论上 `ko` 层也能实现刷新率超频，但本模块**没有做**（涉及显示时序，风险高且机型差异大）。目前唯一途径是配合 dtbo 工具。

## 🔗 配对项目：ace5pro-dtbo-tweaker

> **想解锁 5A PPS 快充、公版 UFCS 7A、或自定义屏幕刷新率（OC），必须刷这个 dtbo 工具。**
>
> 👉 **<https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker>**

**它做三件事：**

- **PPS 3A → 5A**：在 DTBO 层放开 `curr_max_ma`、`pps_strategy_normal_current`、`pps_ibat_over_*`、`pps_full_normal_*_vbat` 等硬件上限。原机非认证头限 3A（约 33W），放开后配合本模块可跑 5A（约 55W）。
- **公版 UFCS 3A → 7A**：改的是第三方 UFCS 路径（`ufcs_charge_third_strategy`），把 `oplus,ufcs_ibat_over_third` 提到 7500mA、起手阶梯提到 7000mA。**官方 100W 头走的是另一条私有 UFCS 路径**（`ufcs_charge_oplus_strategy`，原厂已是 9100mA / `ibat_over_oplus=10500`，约 11V/9.1A），工具不改它，也不依赖它；两条路径互不影响。
- **屏幕刷新率 OC**：解锁自定义屏幕刷新率上限，可在原厂档位之外设定（具体档位与风险见该项目说明）。**本模块不做屏幕 OC** —— 虽然 `ko` 层理论上也能实现，但涉及显示时序、机型差异大，未纳入模块范围，目前只能靠 dtbo 实现。

**✅ 全程不需要禁用 AVB 验证。** 工具修改属性后会重建 FDT 树，并把镜像内的 `vbmeta` 重摆到按 4096 对齐的新位置、同步 AVB footer。Bootloader 已解锁时可直接刷入；当前 `PKR110` 固件的顶层 `vbmeta_a` 不包含 DTBO hash，因此**无需** `fastboot --disable-verity` / `--disable-verification`，也不用刷空 `vbmeta`。（本仓库 `dtbo/` 里的 `build_final_dtbo.mjs` 只是早期 PPS 原地补丁辅助脚本，不含 7A UFCS 与屏幕 OC，完整功能请用上面的工具。）

支持 ColorOS 15 / 16 / 17，可直接从 OTA 包提取 `dtbo` 修改，不必等第三方镜像。

本模块负责运行时控流与温度保护，两者分工不重叠 —— **配合使用才能稳定跑满 5A PPS 与公版 UFCS 7A**。

> **关于 UFCS 的两条路径**：① **官方 100W 头**走私有 UFCS（`ufcs_charge_oplus_strategy`，原厂 9100mA / 阈值 10500mA，约 11V/9.1A），不刷 dtbo 也照常能用，模块只是按自己的恒压/温控规则接管；② **普通第三方 UFCS 头**走公版路径（`ufcs_charge_third_strategy`，原厂 `ibat_over_third=5400`、阶梯 3000mA 起），需要刷工具箱生成的 dtbo（阈值 7500mA、阶梯 7000mA 起）才能放开到 7A。本模块 UFCS 不主动封顶（`CAP_MAX=13700mA`），实际电流仍受充电头、线材、温度和原厂策略限制。
>
> **关于 SuperVOOC**：提速与 dtbo 无关，靠模块 `ko` 的 `warm_hook` 把 WARM 门槛从 44°C 抬到 50°C。

---

> **一加 Ace 5 Pro 适配说明（必读）**
> - 本包默认按 Ace 5 Pro 性能档配置：UFCS 目标 `4560mV`、PPS 目标 `4550mV`、`FAILSAFE=4575mV`、`PPS_CAP_MAX=5000mA`、温控目标 `50.0°C`。
> - **解锁 5A PPS**：原机上限 **3A（约 33W）**；`PPS_5A_ENABLE=1` 时模块允许 PPS 请求 5000mA（**5A，约 55W**），并按原厂温度档限流：电池 `<41.0°C` 5000mA、`41.0–42.9°C` 3000mA、`>=43.0°C` 2000mA；关闭开关则硬封顶 3000mA（约 33W）。**解锁 5A PPS 的硬前提是已刷入修改版 dtbo**（`pps_ibat_over_*=6400`、`pps_full_normal_*_vbat=4560/4580`，并放开 PPS 侧 `curr_max_ma`）。只刷模块时，5A 请求会被原厂 `pps_ibat_over_*`（4400mA）与 `pps_full_normal_*`（4500/4540mV）提前打断，无法稳定 5A。
> - `bin/menghua_ace5pro_power_policy.ko` 取自上游 cvchg v2.2.0 的 `6.6-android15-8-4k.ko`（GKI KMI `6.6-android15-8-4k`，vermagic `6.6.118-4k`），已在本机 Ace 5 Pro `6.6.118-android15-8-g9bc34d5b0c79-abogki537459655-4k`（`PKR110_17.0.0.101(CN01)`）实测加载成功，`puc_stat` 的 `kprobe_ok=1`、`poisoned=0`，full/ladder/warm/pdo 四类钩子可用。`service.sh` 按 GKI KMI 匹配（`menghua_kmi_key` 解析 `uname -r`），同 KMI 下不同 6.6.x 小版本 OTA 会自动加载；加载后再以 `puc_stat` 判定；其他 KMI 或探针异常会自动降级为纯用户态控充。
> - **解容（关机 / 截止电压）**：默认只对 `GAUGE_SHUTDOWN_VOLTAGE` / `TARGET_SHUTDOWN_VOLTAGE` 写入 `force_val` + `force_active=1`，压低软件关机门限（默认 2800mV，原厂 3100mV），并释放 `GAUGE_TERM_VOLTAGE` / `TARGET_TERM_VOLTAGE` 的 force（保持原厂，对齐 uvctl Mode A1）。打开高级选项 `SHUTDOWN_TERM_ENABLE=1` 才同时强制电量计截止电压。允许范围 `2600–3100mV`，建议不低于 `2800mV`；`SHUTDOWN_ENABLE=0`、停服或卸载时自动清除 force 恢复原厂。
> - 无可用 `menghua_ace5pro_power_policy.ko` 时仍保留纯用户态控充：UFCS/PPS 恒压调流、闭环温控、50°C 高温退回、旁路让渡、协议开关、WebUI 与曲线记录；此时自动关闭 5A、把 PPS 压到 `4480mV/3000mA`、UFCS 压到 `<=4500mV`、温控压到 `43.0°C`，不会阻塞充电或写坏原厂节点。

---

## 一加 Ace 5 Pro 关键规格与适配差异

| 项目 | 一加 13（原版） | 一加 Ace 5 Pro（本包） |
|---|---|---|
| 型号 | PJZ110 | PKR110 |
| 电池 | 2×3000mAh / 7.64V / 6000mAh 等效 | 2×3050mAh / 7.66V / 6100mAh 等效 |
| 有线快充 | 100W SUPERVOOC | 100W SUPERVOOC |
| 三方 UFCS/PPS 原厂策略 | 非认证头最高 44W | **PPS 3A（约 33W）；公版 UFCS 阈值 5400mA、阶梯 3000mA 起** |
| 本模块 PPS 默认 | — | `PPS_CAP_MAX=5000mA`（**5A / 约 55W**）+ `PPS_5A_ENABLE=1`；原机 3A，已刷修改版 dtbo 后可稳定 5A |
| 本模块 UFCS 默认 | — | `CAP_MAX=13700mA` 不主动封顶；**官方原装 100W 头走私有 UFCS（约 11V/9.1A，原厂 oplus 路径已放开）**；**第三方公版 UFCS** 走 third 路径，需刷工具箱生成的 dtbo（阈值 7500mA / 阶梯 7000mA 起）才能放开到 7A |
| 原厂 PPS 满充参考 | 三方组 4500mV | 原 DT `pps_full_normal_hw_vbat=4540mV`；修改版 dtbo 已改为 `sw/hw=4560/4580` |
| 旁路供电 | 支持 | 支持 |
| 内核 | 6.6.118 系列 | 6.6.118 系列（`PKR110_17.0.0.101` 实测通过） |

> 电压均为**单芯 mV**；整包功率 = `2 × 单芯电压 × 电池电流`。Ace 5 Pro 为 2S 双电芯，本包使用原性能档 `4560mV` 单芯包络；若更换为其他电芯体系或原厂固件策略变化，请自行下调 `SETPOINT/PPS_SETPOINT/FV_TARGET` 并保持 `FAILSAFE` 高于目标 10–15mV。

### dtbo 前置条件、AVB 与恢复

修改版 dtbo（用于解锁 5A PPS 与屏幕刷新率 OC）只做**原地属性值替换**，保持 FDT 结构、条目顺序与容器大小不变；修改后用设备端 `obk` 以自定义 AVB key 重签，并校验嵌入 vbmeta 的 DTBO hash。已验证的 A 槽镜像可正常开机，顶层 `vbmeta_a` 不包含 DTBO hash，因此风险主要在 DTBO 本身而非 vbmeta 链。

#### 需要禁用 AVB 吗？

**在当前 PKR110 固件和本包提供的已重签 DTBO 下，不需要全局禁用 AVB。** 整个流程没有执行 `fastboot --disable-verity` / `--disable-verification`，也没有刷空 `vbmeta`。已验证的路径是：

1. **Bootloader 已解锁**（`fastboot getvar unlocked` = `yes`），允许刷入自定义签名镜像。
2. **DTBO 已用自定义 AVB key 重签**：通过设备端 `obk avb sign` 生成 `dtbo_a_final_signed.img`，DTBO 自身的 AVB footer/hash 自洽。
3. **顶层 `vbmeta_a` 不包含 DTBO hash**：已核对当前固件，因此不会触发 vbmeta 链对 DTBO 的校验失败。
4. **实机已验证**：刷入后正常开机，`sys.boot_completed=1`，`dmesg` 已确认 `normal_current=5000`、`pps_ibat_over_*=6400`、`pps_full_normal_*=4560/4580` 生效。

注意事项：

- 仅适用于 `PKR110_17.0.0.101(CN01)` 对应固件；其他版本请先确认其顶层 `vbmeta` 是否包含 DTBO hash。
- Bootloader 必须保持解锁；回锁会校验失败。
- 如果某固件的 `vbmeta` 包含 DTBO 摘要，就不能只刷 DTBO，需要同步处理 `vbmeta`；**不建议把“禁用 AVB”作为常规方案**。
- OTA 前恢复原厂 DTBO；B 槽需按相同流程用 `obk` 重签后再刷。

- **必须满足**：Bootloader 已解锁；已备份原机 `dtbo_a` / `dtbo_b`；了解改分区后 OTA 可能失败、需先恢复原厂 DTBO。
- **刷入 A 槽**（fastboot）：
  ```bash
  adb reboot bootloader
  fastboot flash dtbo_a dtbo_a_final_signed.img
  fastboot reboot
  ```
- **恢复原厂 A 槽**（任选一种）：
  ```bash
  fastboot flash dtbo_a dtbo_a_stock_signed.img
  # 或使用完整备份
  fastboot flash dtbo_a dtbo_a_full.img
  ```
  进入系统后用 `adb shell su -c 'dd if=/sdcard/dtbo_a_stock_signed.img of=/dev/block/by-name/dtbo_a'` 也可恢复（写前确认槽位）。
- **B 槽**：`dtbo_b_final_data.img` 为同规则数据镜像，需按当前槽位签名后刷入；跨槽 OTA/切槽前务必确认目标槽 DTBO 与期望一致。
- **验证生效**：`adb shell su -c 'dmesg | grep -E "normal_current|pps_ibat_over|pps_full_normal"'` 应看到 `normal_current=5000`、`pps_ibat_over_oplus/third=6400`、`pps_full_normal_*_vbat=4560/4580`。
- **回滚安全**：模块侧 `PPS_5A_ENABLE=0` 可立即把 PPS 封顶 3000mA；即使 DTBO 保留 5A 能力，不开启开关也不会主动请求 5A。

---

## 触控优化（`touch_policy`）

- **触控 XML**：模块内 `touch/odm/firmware/tp/24811/` 放置 4 个 XML（`sys_edge_touch_config.xml`、`sys_touch_algo_feature_config.xml`、`sys_touch_function_feature_config.xml`、`sys_touch_scene_config.xml`），与已实机验证的触控模块 V1.1.1 同源。`post-fs-data.sh` 在开机早期按 `TOUCH_ENABLE` 逐文件 bind mount 到 `/odm/firmware/tp/24811`；单文件 bind 全部失败时回退 overlayfs 整目录挂载，日志写入 `logs/touch-mount.log`。模块不修改系统分区，卸载或关闭后重启即恢复原厂 XML。
- **采样率写入**：`bin/menghua_ace5pro_touch_policy.sh` 每 2 秒检查配置并写入 `touchHidlTest` 寄存器：`0 24 0`、`0 25 100`、`0 182 <rate>`、`0 183 1`、`0 184 1`；关闭时恢复 `0 182 120`、`0 183 0`、`0 184 0`。脚本按 `/odm/bin`、`/vendor/bin`、`/system/bin` 等顺序探测绝对路径，避免依赖 PATH 导致写入静默失败。
- **采样率范围**：WebUI 提供 120/240/360Hz 快捷档与 60–1000Hz 自定义输入；实际可用档位由 S3910 触控固件决定，非标准值可能被固件钳位。
- **按应用自动切换（`TOUCH_AUTO_SWITCH`）**：开启后每 2 秒读取前台包名（`dumpsys activity activities` 的 `ResumedActivity`），命中 `touch_rules.conf` 里的规则就切到该规则的采样率，未命中则回落到 `TOUCH_RATE_GLOBAL`（留空则用 `TOUCH_RATE`）。规则可在 WebUI 增删改，支持按应用名或包名搜索本机应用；应用显示名来自内置映射表（覆盖常见游戏与应用），未收录的显示包名。规则文件与名称映射在升级时保留。
- **生效时机**：采样率切换后立即写入；触控 XML 的开关变更需重启后生效。关闭 `TOUCH_ENABLE` 会立即恢复 120Hz 并关闭增强位，下次开机跳过 XML 挂载。
- **与独立触控模块的关系**：安装脚本会读取 `OPlusTouchOptimize_ACE5P/touch.conf` 的 `enabled/rate`，合并到 `TOUCH_ENABLE/TOUCH_RATE`，然后移除独立模块，避免两个服务同时写寄存器。升级自旧 `pkr110_menghuaovo` 时会迁移配置、日志与 CSV。

---

## 媒体音量总阶数（`media_volume`）

- **作用**：覆盖系统媒体音量总档位数。WebUI 提供三档预设：**原厂**（`MEDIA_VOLUME_STEPS=0`，不做修改、不生成 `system.prop`，沿用系统默认 15 阶）、**适中**（30 阶，模块默认）、**均衡**（50 阶），或自定义 5–100 档。
- **实现方式**：写入模块 `system.prop` 的 `ro.config.media_vol_steps`，属性值 = **总档位 − 1**（例如 30 档 → `29`）。该属性是只读属性，运行期 `setprop` 无效，**修改后必须重启生效**。
- **不覆盖选项**：`MEDIA_VOLUME_STEPS=0` 表示不覆盖系统默认值，此时不生成 `system.prop`，完全沿用原厂档位。
- **兼容性**：KernelSU 与 Magisk 均支持 `system.prop` 机制，无需运行期 `setprop`。
- **卸载行为**：卸载脚本会删除模块 `system.prop` 并尝试 `resetprop --delete ro.config.media_vol_steps`，重启后回到系统默认档位。

---

## ZRAM 内存压缩（`zram`）

- **作用**：接管 `/sys/block/zram0`，按配置设置压缩算法与容量，替换系统默认 ZRAM 策略。
- **默认关闭**：`ZRAM_ENABLE=0` 时不触碰 zram0，完全沿用系统行为；开启后在**开机时应用一次**（`service.sh` 的 `zram_boot_apply`），WebUI 改配置后也会立即应用。
- **压缩算法自动检测**：可选算法从本机内核的 `/sys/block/zram0/comp_algorithm` 实时读取（本机实测支持 `lzo lzo-rle lz4 zstd lz4k zstdn zstdn_o`），不写死列表；若配置的算法在本机不可用，自动回退到本机支持项并把实际算法写回配置。
- **容量**：预设 10 / 12 / 16 / 20 / 24 GB，支持自定义，校验范围 256–32768 MB。
- **应用顺序**：`swapoff` → 写 `reset=1` → `mem_limit=0` → 写 `comp_algorithm` → 写 `disksize` → `mkswap` → `swapon` → 重启 `lmkd`（与 EasyZRAM 参考实现一致）。
- **卸载行为**：卸载脚本会停用 zram0 的 swap 并 `reset`，重启后由系统按自身默认参数重建，不会残留非默认容量或算法。

---

## WebUI 界面（`webui_config`）

- **四页导航**：
  - **状态**：实时功率曲线、模块生效总览、电池（实时 + 健康度）、充电（协议与电流包络）、智能温控
  - **配置**：协议与 5A PPS、触控采样率、媒体音量、ZRAM、解容、防超级省电、温控与进阶参数
  - **诊断**：充电会话管理（选择/导出/删除/详细分析）、进程与内核钩子、Votable 节点、运行日志
  - **设置**：外观（主题/风格/强调色）、维护操作、关于信息
- **实时功率曲线**：嵌在状态页 hero 卡片内，复用已有 2.5 秒轮询，浏览器内存保留最近 10 分钟（240 点）。带渐变填充、末端圆点与峰值/跨度标注；未插电时显示「最后一段走势」。不新增后端请求。
- **电池卡片**：分「实时」与「健康度」两组。实时组显示电量 SOC、单芯电压、电池电流、电池/壳温；健康度组显示 SOH、循环次数、剩余/满充容量、关机截止电压。右上角「全部数据」可打开底部弹层，查看 QMAX、DOD0、生产日期、通知码、预估充满时间等完整数据。
- **信息分类**：状态页按语义拆为「模块状态 / 电池 / 充电 / 温控」四张卡片，避免同一数据在多处重复出现（例如电池温度只在电池卡，温控卡只放闭环参数）。
- **双界面风格**：`MIUIX`（默认）与 `Material 3`。风格与亮暗主题**独立调节**，偏好分别存 `localStorage`（`mht_ui_style` / `mht_theme`）。
- **亮暗主题**：跟随系统 / 固定亮色 / 固定暗色三态，均在设置页切换。
- **自定义强调色**：6 个预设色块 + 系统取色器 + `#RRGGBB` 手动输入（回车即应用），支持一键恢复默认蓝。**双风格均生效**，偏好存 `localStorage`（`mht_accent`）。
- **配色实现**：JS 只注入原始色 `--accent-base`，各风格用 CSS `color-mix()` 按当前主题派生按下态、浅底与暗色版本，因此暗色下强调色会自动压暗、亮色下自动收敛。
- **视觉规范**：圆角统一为 12px（大卡片）/ 8px（小元素）两档；容器一律纯色，不用渐变与装饰性毛玻璃；卡片内不再嵌套小卡片，遥测格用竖分隔线分栏，模块状态磁贴用左侧 3px 色条表示健康状态。
- **液态玻璃底栏**：底部导航为悬浮胶囊（320dp 宽、64dp 高、全圆角），半透明底 + `backdrop-filter: blur(30px)` 背景模糊 + 顶部高光描边。**形态由基础样式统一定义，双风格只覆盖配色**，因此切换主题时底栏形状完全一致。
- **返回顶部**：滚动超过 320px 时右下角出现悬浮按钮，点击平滑回到当前页顶部；切换页签自动重新判断。
- **外链跳转**：GitHub 与酷安按钮优先唤起本机 App（`github://`、`coolmarket://`），1.2 秒内未响应则回退浏览器并提示。
- **折叠卡片**：配置页的「高温退回原厂」「内核钩子开关」等次要卡片默认折叠，点击展开。
- **数据注释**：各数据项带 `title` 说明，长按或悬停可看到字段含义与取值范围。
- **预览模式**：在普通浏览器中打开 `webroot/index.html` 时无 `ksu` 环境，界面显示"预览模式"并渲染空态，可直接查看双风格的实际观感。

---

## 📱 APK 外壳（可选，`com.menghua.ace5pro`）

**纯体验优化，不改变任何功能。装与不装，模块行为完全一致。**

### 解决什么

原先进 WebUI 要走三层：打开 KernelSU/SukiSU 管理器 → 模块列表 → 点「打开」。装了 APK 后桌面直接点图标进入，还能加桌面快捷方式、后台常驻。

### 怎么工作

APK 只是个壳，**所有实际执行仍由模块完成**：

```
模块（负责实际执行）
  ↕  文件系统 + bin/menghua_ace5pro_webui.sh
APK（只负责图形界面）
```

1. 启动时用 `su` 检查 root
2. 把模块的 `webroot/` 复制到应用私有目录（绕过 SELinux），并 `chown` 回应用自身 uid
3. 系统 WebView 加载本地资源
4. 向页面注入 `window.ksu` 的等价实现（`ksu.exec` / `moduleInfo`），后端用常驻 `su` 进程驱动

因此 **WebUI 源码一行未改**，同一套界面在管理器和 APK 里完全一致。

### 前置条件

1. 已刷入本模块本体（ZIP）
2. **在 SukiSU / KernelSU 中给「梦华工具箱」授予 root**

> ⚠️ SukiSU 的 root 隐藏会让**未授权应用完全看不到 `su` 二进制**，此时 APK 会提示「未取得 root 权限」。
> 这是正常行为，不是 bug。请到管理器「超级用户」页找到「梦华工具箱」并打开开关。

### 安装

```
1. 下载 release 里的 menghua-ace5pro-toolbox-<版本>.apk
2. 直接安装（与模块 ZIP 版本号一致）
3. 打开应用 → 弹窗中允许 root
```

若提示「未取得 root 权限」，点页面上的「重试」按钮即可重新检测，无需重装。

### 常见问题

| 现象 | 原因与处理 |
|---|---|
| 提示「未取得 root 权限」 | 未在管理器授权。去超级用户页打开开关后点「重试」 |
| 提示「未检测到模块」 | 模块本体没刷或刷完没重启 |
| 界面空白 / 资源缺失 | 模块目录被改动。重装模块后重启，再打开 APK |
| 升级后界面没变 | APK 每次启动都会重新复制 `webroot`；若仍不变，重启模块服务 |

### 自行构建

源码在 [`apk/`](apk/)，详见 [apk/README.md](apk/README.md)。无 Gradle，`aapt2 + javac + d8 + zipalign + apksigner` 直出，约 173 KB。

---

## 防超级省电（`LOW_BATT_HOLD_ENABLE` + `LOW_BATT_HOLD_MODE`）

- **作用**：电量极低时避免系统强制进入超级省电。两种方式可自选：
  - `LOW_BATT_HOLD_MODE=native`（默认）：原生策略。通过 `service call oplusdevicepolicy` 设置 `oplus_diable_super_power_saving_mode=true`，系统级关闭超级省电；开启前自动备份 `/data/system/oplus_devicepolicy_data_customize.xml`，关闭/恢复/卸载时回写原厂策略并清除 key。
  - `LOW_BATT_HOLD_MODE=dumpsys`：电量伪装。电量 ≤2% 时用 `dumpsys battery set level 2` 把显示电量锁在 2%（分档轮询 3/10/120/240 秒），充电或回血自动恢复。
- **默认关闭**：`LOW_BATT_HOLD_ENABLE=0`。WebUI 开关与方式切换即时生效。
- **备份/恢复**：WebUI 提供「备份」与「恢复原厂」按钮；原生策略启用前也会自动备份。恢复原厂会回写策略 XML、清除 key 并关闭本功能。
- **注意事项**：电量伪装期间所有读电量的应用都会看到 2%（包括本 WebUI）；原生策略是系统级关闭超级省电，不改变显示电量。
- **卸载行为**：卸载脚本会恢复原生策略、停止守护并执行 `dumpsys battery reset`。

---

## 核心行为

1. **协议分工与功率封顶**
   - **UFCS（`charge_type=15`）**：默认目标 `SETPOINT=4560 mV`、`FV_TARGET=4560 mV`；接入高压门限 `6500 mV`（与 `BUS_DROP < 6000 mV` 保持 500 mV 滞回）。电流上限由 `min(adapter_power, cpa_power)`、11V 单调查表、`ADAPTER_IMAX_VOTER` 与 `CAP_MAX`（默认 `13700`）共同收敛：按充电器实际协商功率自适应；Ace 5 Pro 三方 33W 头通常约 `3.6A@9V`，不会因为 `CAP_MAX` 较大而超功率拉取。
   - **PPS（`charge_type=8`）**：默认目标 `PPS_SETPOINT=4550 mV`；`PPS_5A_ENABLE=1` 时上限 `min(CAP_MAX, PPS_CAP_MAX=5000 mA)`（**5A，约 55W**；原机 3A / 约 33W），并叠加原厂温度档：电池 `<41.0°C` 5000mA、`41.0–42.9°C` 3000mA、`>=43.0°C` 2000mA（40/42°C 滞回恢复）。`PPS_5A_ENABLE=0` 时模块把 PPS 硬封顶在 3000mA（**3A，约 33W，即原机水平**）。默认 `LADDER_HOOK_ENABLE=1`，把 DT 阶梯末档抬到 `eff_setpoint + LADDER_MV_MARGIN`（`4550+15=4565mV`，钳制 `<=FAILSAFE-5`）。
   - **5A PPS 的 dtbo 硬前提**：本机修改版 dtbo 已将 `oplus,curr_max_ma` 与 `pps_strategy_normal_current` 提至 `5000`、`pps_ibat_over_oplus/third` 提至 `6400`，并把 `pps_full_normal_sw/hw_vbat` 同步到 `4560/4580`（third 同值），否则模块 force 会被原厂满充判据和电池过流保护提前打断。**只刷模块不刷 DTBO 时，5A 开关不会真正生效**；修改版 dtbo 刷写与 AVB 风险见下文。模块开关只控制策略与运行期电流上限，不能替代 DTBO。
   - **UFCS 说明（公版 vs 官方私有）**：
     - **官方原装 100W 头**：走 OPPO 私有 UFCS，约 `11V / 9.1A = 100W`。它落在 `charge_type=15`，所以**模块照常接管**——`UFCS_CURR` / `WIRED_FCC` 都能压，恒压目标与温控、过压保护全部生效。模块不会主动限制电流，9.1A 由充电器自己给。
     - **公版 UFCS（第三方通用协议）**：模块侧 `CAP_MAX=13700 mA` **不做主动封顶**。原厂 third 路径阈值只有 `5400mA`、阶梯 3000mA 起；用 DTBO 工具箱生成并刷入（`ufcs_ibat_over_third=7500`、阶梯 7000mA 起）后，公版 UFCS 才能按 7A 档位请求，实际仍受充电头、线材、温度与原厂策略限制。**这不影响官方 100W 的私有 oplus 路径**（原厂 9100mA / 阈值 10500mA，已放开）。
     - 高电流下**温度先成为瓶颈**：`THERMAL_TARGET` 与高温交还原厂逻辑对两条路线都生效，实际功率视电池温度与 SOC 而定。
   - **SVOOC（`14`）/ PD（`6`）/ 未知功率**：主控直接旁路交还原厂，不写入 `VOOC_CURR` / `WIRED_FCC` / `WIRED_ICL`。
   - **系统旁路充电（ColorOS PLC）自动让渡**：主控实时监测 `/sys/class/oplus_chg/common/plc`（缺节点时回退检查 `WIRED_CHARGING_DISABLE` 的 `PLC_VOTER`）；一旦检测到系统/游戏助手开启旁路供电（`status=3 enable` 或 `4 wait`），立即释放全部强控 votable（避免 `force_active=1` 覆盖内核 `PLC_VOTER`）、关闭 4 个内核钩子，完整交还原厂；内置 180s Watchdog（`status=5 timeout -> 3`）续期防抖，关闭旁路后连续确证退出即平滑恢复接管。
   - **三协议开关（`UFCS_ENABLE` / `VOOC_ENABLE` / `PPS_ENABLE`）**：对应控制 `{UFCS,VOOC,PPS}_DISABLE` 节点，切换后需**物理重新拔插充电器**生效；三者禁止同时关闭（前后端均拦截，运行期兜底恢复 `PPS_ENABLE=1`）。
   - **无可用 `menghua_ace5pro_power_policy.ko` 的自动降级**：`load_conf()` 每拍调用 `apply_no_hook_fallback()`；当模块未加载、参数不可写，或 `puc_stat` 的 `kprobe_ok=0/poisoned=1` 时，强制关闭全部内核钩子（`full/ladder/warm/pdo`）与 5A 策略，把 `PPS_SETPOINT` 压到 `4480 mV`、`PPS_CAP_MAX` 回到 `3000 mA`、`SETPOINT` 压到 `<=4500 mV`，并同步收敛 `FV_TARGET/STOP/WARN/VOLT_MAX/HARD_RED/FAILSAFE`；温控目标压到 `<=43.0°C` 以避开原厂 44.0°C WARM 门槛。降级只修改运行期内存变量，不改写 `menghua_ace5pro.conf`。

2. **闭环预测温控与 50°C 高温退回原厂**
   - **临界阻尼速度型 PI 温控（外环）**：以 30s 滑动窗口计算温升速率（预测展示仅正向外推），采用匹配 $I^2 R$ 的电流缩放速度型 PI 律 + 稳态死区（`[target-0.4°C, target+0.1°C]` 锁流）+ 极缓升流（`<= 22 mA/s`）+ **Anti-Windup**（5V/重协商/CV/实测欠流时冻结升流），允许小幅超调后平滑回落并稳在 `THERMAL_TARGET`，消除反复升降流波动。
   - **壳温注入与旁路强制 Buck 已移除**：早期实验项（`SHELL_TEMP_INJECT` / `BYPASS_FORCE_BUCK`）在 Ace 5 Pro 实机上收益不稳定，V1.0.0 已从 WebUI 与默认配置中删除；旧配置中的同名键会被解析器忽略，不影响启动。
   - **高温退回（`>= ENGAGE_MAX_TEMP`，默认 `500` = 50.0°C）**：清空全部 9 个活动 votable 与 3 个交接防御节点（`VOOC_CURR WIRED_FCC WIRED_ICL`），关闭内核钩子，恢复 `mmi_charging_enable=1`，写入 `logs/.ht_hold` 完整交还原厂；期间严禁再写任何 `*_DISABLE=1`。温度回落至 `<= ENGAGE_RESUME_TEMP`（默认 `480` = 48.0°C）后清除标记并恢复协议开关。

3. **过压红线、`BUS_DROP` 与满充复充**
   - **过压锁存**：`FAILSAFE=4575 mV` 触发首拍即快速降流（PPS 按首拍/新鲜帧相对实测电流逐级降 `600 mA`，避免与内核 `now_curr` 差值过大阻塞 `-100 mV` 快降门控；UFCS 直降 `DERATE_FLOOR_MA`），跨有效新采样（或超时保底）累计 `FAILSAFE_HOLD_TICKS=3` 拍（极端过压 `>= min(FAILSAFE+25, 4610) mV` 零延迟瞬锁）才锁存 `CHG_DISABLE=1`，直到单芯回落 `< FAILSAFE_RECOVER_MV`（默认 `4200 mV`）或拔线解锁（锁存期遇瞬时 `PROTO_LOST` 亦保持锁存不误解）；解锁后完整释放并等待高压重协商再按标准流程重新接管。**优先级高于高温交还**，即使主控异常退出且仍插电，守护服务也会保留该锁存。
   - **`CV_ONLY`**：达到 `SOC_CV_ONLY=85%` 或 `VBAT_CV_ONLY=4560 mV` 后进入只降不升模式，仅在同时满足 `SOC < SOC_CV_ONLY` 且 `vbat < eff_setpoint - 30 mV` 连续 10 拍时解锁。
   - **`TIMER_RESET` 已停用**：V1.0.0 从 WebUI 删除 Timer Reset 参数，`TIMER_RESET_ENABLE` 默认 `0`，旧配置中的相关键会被忽略；仅保留控制器内部兼容逻辑，不再作为可调功能。
   - **`BUS_DROP` 与熔断恢复**：连续低母线电压 `>= 3500ms` 计一次 `BUS_DROP`（低流尾段做隔离避免误判）；重接管保留温控积分 `ith_cur`；达到 `MAX_REENGAGE` 熔断后，若电池降温 `>= 3.0°C`、SOC 上升 `>= 10` 或满 5 分钟自动衰减/复位，不会一次抖动终身熔断。
   - **满充自动复充**：触发 `TERMINATE`（`done_full=1`）后若未拔线且电量跌至 `< TERM_SOC - 5`（默认 `< 95%`），自动解除终止状态恢复接管。

4. **内核辅助 `menghua_ace5pro_power_policy.ko`（Ace 5 Pro 6.6-android15-8-4k KMI 实测可用）**
   - **兼容性与加载闸门**：本包 `bin/menghua_ace5pro_power_policy.ko` 取自上游 cvchg v2.2.0 的 `6.6-android15-8-4k.ko`（GKI KMI `6.6-android15-8-4k`，vermagic `6.6.118-4k`），已在一加 Ace 5 Pro `6.6.118-android15-8-g9bc34d5b0c79-abogki537459655-4k`（`PKR110_17.0.0.101(CN01)`）实测加载成功，`puc_stat` 的 `kprobe_ok=1`、`poisoned=0`，四类钩子可用。`service.sh` 按 GKI KMI 匹配（`menghua_kmi_key` 解析 `uname -r`），同 KMI 下不同 6.6.x 小版本 OTA 自动加载；加载成功后再由 `ko_hooks_usable()` 检查 `puc_stat` 的 `kprobe_ok=1` 且 `poisoned=0`，任一不满足即自动关闭钩子并降级。其他 KMI 或探针异常不会强行加载。
   - **重编建议（仅在需要改 ko 内部名或新增钩子时）**：使用 OnePlusOSS 对应分支的 `android_kernel_common_oneplus_sm8750` + `android_kernel_oneplus_sm8750` 源码，按 `src/build.sh` 的 `KT/EXTRA_SYMVERS` 方式为目标内核重编，并在实机确认 `cat /sys/module/cvchg/parameters/puc_stat` 首字段 `calls` 会增长、`kprobe_ok=1`、`poisoned=0`。当前 4560mV / 5A / 亮屏限流 / 解容功能均不需要重编 ko。
   - **`vote` kprobe（`full_hook`）**：严格按 `votable->name` 白名单过滤，仅拦截 `PPS_DISABLE` / `PPS_NOT_ALLOW` / `UFCS_DISABLE` / `UFCS_NOT_ALLOW` 下的 `CHG_FULL_VOTER`（`en=0`）、`CHG_FULL_COOL_VOTER` 与 `CHG_FULL_WARM_VOTER`（`en=0, val=0`），防止 44.5°C `WARM` 区间 4130 mV 满充锁死 UFCS。
   - **`puc_strategy_get_data` kprobe（`ladder_hook`）**：通过 `puc2_strategy_register` 自动锚点定位函数与结构偏移，先校验整表再改写末档 `target_vbat`，关钩子或卸载时恢复原值；校验或表满 fail-closed 停写（状态见 `puc_stat`）。
   - **WARM 温区改写（`warm_hook`，固定 `44.0 → 50.0°C`）**：跨 C15–C17 自动扫描 `oplus_{ufcs,pps}_monitor_work` 滞回与 `default` 回写指纹（辅以 `gauge_update_work` / `pps_charge_allow_check`），四重连续字段值域校验后将 WARM 门槛抬至 `50.0°C`（保留 `51.0°C+` 原厂过温强杀），消除 `44.5°C` `SWITCH_TEMP_RANGE` 与 `43.0°C` `BATT_TEMP_VOTER` 锁 5V；关闭/高温/拔线/卸载原子恢复 `44.0°C`。
   - **UFCS PDO 就绪位自愈（`pdo_hook`）**：跨 C15–C17 零硬编码扫描 `oplus_chg_adsp_ufcs_pdo_set`，在 UFCS 接管期拦截 `ufcs_power_ready` 超时竞态死锁并自动复位就绪位，同时用户态对 `UFCS_CURR` 实施 50 mA 量化去重，根治温控微步刷写导致 `ibat` 冻结撞高压掉 5V。
   - **统一生命周期**：`full_hook`/`ladder_hook` 仅在 `ENGAGE` 接管期开启，`pdo_hook` 仅在 UFCS 接管期开启，`warm_hook` 在插电在线、`< 50°C`、非 `FAILSAFE`、非满充且非 SVOOC 时开启；待机、拔线、切 SVOOC、高温、停服务、卸载一律清 `0`。

5. **解容：关机电压与电量计截止电压（不改系统分区）**
   - 原厂 `GAUGE_SHUTDOWN_VOLTAGE` 由 `SPEC_VOTER=3000`、`DEEP_COUNT_VOTER=3100`、`SUPER_ENDURANCE_MODE_VOTER=3100` 投票，实际生效 `3100mV`。模块对 `GAUGE_SHUTDOWN_VOLTAGE` 与 `TARGET_SHUTDOWN_VOLTAGE` 写入 `force_val` + `force_active=1`，实测 `effective=DEBUG_FORCE_CLIENT type=Max`，从而压低关机门限（对齐上游 uvctl Mode A1）。
   - **默认只改软件关机电压**：`GAUGE_SHUTDOWN_VOLTAGE` 是系统关机判据（`TARGET_SHUTDOWN_VOLTAGE` 同名跟随），默认 `2800mV`；`GAUGE_TERM_VOLTAGE` / `TARGET_TERM_VOLTAGE` 默认**释放投票**（保持原厂，不强制）。
   - **「电量计截止电压」是高级选项**：需把 `SHUTDOWN_TERM_ENABLE=1`（WebUI 里「高级：同时修改电量计截止电压」开关）打开，才会同时强制 `GAUGE_TERM_VOLTAGE` / `TARGET_TERM_VOLTAGE` 到设定值（可与关机电压独立设置，范围 `2600–3100mV`）。它参与电量计 SOC 计算，建议保持与软件关机电压一致，不确定时不要动。
   - `service.sh` 开机、`menghua_ace5pro_power_policy.sh` 热重载与插电时都会调用 `sync_shutdown_voltage()` 重建 force；`SHUTDOWN_ENABLE=0`、停服、卸载时写 `force_active=0`、`force_val=0`，恢复原厂 3.1V 投票。调低会减少低电量提前关机，但过度放电加速电池老化，**建议不低于 `2800mV`**（最低允许 `2600mV`），日常 `2800mV` 已足够。

---

## 🧬 内核模块（KO）

### ⚠️ 设计原则（必读）

本模块的内核钩子遵循一条铁律：

> **宁可降级成纯用户态控流，也不能在不确定的情况下写内核内存。**

| 保护措施 | 实现方式 |
|---|---|
| **六道递进校验** | 锚点可解析 → 地址合法 → 描述符解码 → 入口指纹 → 结构偏移指纹 → 行步长指纹，**任一步失败即不注册钩子** |
| **内核闸门** | `menghua_kmi_key` 解析 `uname -r` 得到的 GKI KMI 不是 `6.6-android15-8-4k` → 直接不加载 KO，不尝试 |
| **运行时探针校验** | `puc_stat` 的 `kprobe_ok=0`（探针注册失败）或 `poisoned=1`（触发保护）→ 自动关闭全部钩子 |
| **改写前值域校验** | 每处内存改写前做四重连续字段值域校验，不符即停写 |
| **原子还原** | 停服务、高温交还、拔线、`rmmod` 时把改过的字段原子写回原值 |
| **失败可诊断** | 失败原因写入 `puc_stat` 的 `skip_reason` 与 `logs/menghua_ace5pro.log` |

**所以目标是「尽可能多识别、识别不了就安静降级」。** 非 `6.6-android15-8-4k` KMI 的内核上依然能正常工作——只是没有内核钩子加持，改走纯用户态控流。

### 当前支持范围

| 项 | 值 |
|---|---|
| KO 来源 | 上游 `aapplle/op13-cvchg` v2.2.0 的 `6.6-android15-8-4k.ko`（GKI KMI `6.6-android15-8-4k`，vermagic `6.6.118-4k`） |
| 已实机验证的内核 | `6.6.118-android15-8-g9bc34d5b0c79-abogki537459655-4k`（`PKR110_17.0.0.101(CN01)`） |
| 加载闸门（脚本层） | `menghua_kmi_key` 解析 `uname -r` 得到 GKI KMI，匹配 `6.6-android15-8-4k` |
| 加载后校验（运行时） | `cat /sys/module/cvchg/parameters/puc_stat` 需满足 `kprobe_ok=1` 且 `poisoned=0` |
| 不匹配时 | **自动降级**为纯用户态控流，不阻塞充电、不写坏原厂节点 |

**只有 KMI 为 `6.6-android15-8-4k` 的内核（含 6.6.118 / 6.6.119 / … 等 6.6.x 小版本）、且 `puc_stat` 探针正常的机器，才会启用内核钩子。** 其他 KMI 的内核仍可用除钩子外的全部功能（见[适配性矩阵](#-适配性矩阵)）。

### 四个钩子分别改什么

| 钩子 | 挂载点 | 作用 |
|---|---|---|
| `ladder_hook`（A） | `puc_strategy_get_data` | 把三方 PPS/UFCS 阶梯末档 `target_vbat` 从 4500mV 抬到 `LADDER_MV_MARGIN` 后的值（默认 4565mV），避免策略提前 curve exit 掉回 5V |
| `full_hook`（B） | `vote` | 只对 `PPS_DISABLE` / `PPS_NOT_ALLOW` / `UFCS_DISABLE` / `UFCS_NOT_ALLOW` 四条 votable 撤销 `CHG_FULL_VOTER` / `CHG_FULL_COOL_VOTER` / `CHG_FULL_WARM_VOTER`，阻止低电流误判满充与 WARM 4130mV 满充锁死；**绝不触碰** `CHG_DISABLE` / `VOOC_DISABLE` / `BATT_TEMP` / `IBAT_OVER` 等安全 voter |
| `warm_hook`（C） | 动态扫描 `oplus_ufcs_monitor_work` / `oplus_pps_monitor_work` | 把 WARM 门槛 44.0°C → 50.0°C，消除 44.5°C `SWITCH_TEMP_RANGE` 强退与 43.0°C `BATT_TEMP_VOTER` 重入锁死；保留原厂 51.0°C+ 过温强杀 |
| `pdo_hook`（D） | `oplus_chg_adsp_ufcs_pdo_set` | 自愈 UFCS ADSP PDO 就绪位死锁：ADSP 抢先回推时 `ufcs_power_ready` 被反写为 0 且永不复位，导致 UFCS 电流冻结到 CV 过压掉 5V；此钩子在确认 USB 在线且就绪位确为 0 时把它复位为 1 |

> **KO 由上游 [`aapplle/op13-cvchg`](https://github.com/aapplle/op13-cvchg) 维护**（v2.2.0 起原生支持 Ace 5 Pro，内置 5 个 KMI）。本模块不再自己编译 KO，只跟随上游发布同步 `6.6-android15-8-4k.ko`。跨 KMI 的 OTA 等上游更新即可；指纹失配时自动降级纯用户态。

---

## 关于内核 KMI 与上游 Rust 重构（V2.2.0 说明）

### 内核问题：为什么换 KO 后能自动适配同一 KMI 下的系统版本

上游 `aapplle/op13-cvchg` 从 v2.1.0 起把 KO 按 **GKI KMI** 组织（不再按内核小版本号写死），v2.2.0 起把 Ace 5 Pro（`PKR110`）纳入标定机型。

本模块的 KO 取自上游 v2.2.0 的 `6.6-android15-8-4k.ko`，加载闸门也从 `6.6.118*` 改成 **KMI 匹配**：

- `menghua_kmi_key` 从 `uname -r` 解析 KMI：`6.6.118-android15-8-g9bc34d5b0c79-...-4k` → `6.6-android15-8-4k`
- 只要系统 OTA 后仍在这条 KMI 上（6.6.118 / 6.6.119 / … 等 6.6.x 小版本），同一个 KO 自动加载，不用为每个 ColorOS 版本重编
- KO 内部靠符号名 + 指令指纹 + 多偏移探测自定位钩子（`ladder` / `warm` / `pdo` 均支持多代内核），不再依赖固定地址
- 匹配不到 / 探针异常 → fail-closed，自动降级纯用户态控流（PPS≤4480、UFCS≤4500、温控≤43°C），不会写坏内核

**仍然需要换 KO 的情况**：

- OTA 换到其他 KMI（例如 6.12 / android16）：需要对应 KMI 的 KO（上游包内共 5 颗，本模块只内置了 Ace 5 Pro 用的 `6.6-android15-8-4k.ko`）
- OTA 改了 `oplus_chg_v2.ko` 的指令结构导致指纹失配：KO 会 `kprobe_ok=0` 并降级；需等上游更新指纹或自行重编

### 为什么没有同步上游的 Rust 重构

上游 v2.1.0 起把原来的 shell + `charger_wait.c` 主控整体重写成单个静态 Rust 二进制 `bin/cvchg`（v2.2.0 已支持 59 款机型 / 5 个 KMI）。本模块**只同步了 KO 和 KMI 闸门**，主控仍是自己的 shell 实现，原因：

1. **充电能力没有缺**：本模块的 shell 版已经移植了 `TIMER_RESET`、`BYPASS_FORCE_BUCK`、`SHELL_TEMP_INJECT`、`DERATE_FLOOR_MA`、`ENGAGE_RESUME_TEMP`、`RAMP_COARSE`、`MAX_REENGAGE` 等，恒压 / 温控 / 协议开关 / 5A / 解容 / 亮屏快充都在
2. **本模块是 Ace 5 Pro 专用**：上游 Rust 版的主要增量是多机型 Profile（59 款）和 1S/2S 自动识别，对本模块没有价值
3. **Rust 主控与我们的 WebUI / APK / 其他功能耦合**：上游二进制自带 service / WebUI / config 全套，换过去等于重写整个模块
4. **明确知道会缺的（代价）**：
   - 性能：上游 Rust 版 WebUI 状态查询 10–19ms、内存约 1.6MB；我们 shell 版约 76ms、约 4.2MB
   - 健壮性：上游有 cgroup 逃逸 + `oom_score_adj=0`（管理器划掉后服务不被杀）、RAII / catch_unwind 异常退出释放、`.ko_insmod_pending` 防循环守卫；我们只有 `setsid` 和 shell trap
   - 多机型 Profile、`cvchg recon`、`cvchg init-conf` 这些上游命令没有

**结论**：对 Ace 5 Pro 单机型 + 自带 WebUI/APK 的定位，只跟进 KO 性价比最高；将来若要做多机型通用版，再考虑迁到上游 Rust 主控。

---

## 模块文件结构

```text
梦华 Ace 5 Pro 工具箱/
├── module.prop         # 模块元信息（梦华 Ace 5 Pro 工具箱 / V2.2.0 / versionCode=20200 / banner）
├── banner_custom.jpg   # SukiSU 管理器横幅图
├── customize.sh        # 安装权限设置；覆盖升级保留 menghua_ace5pro.conf 与 logs/；合并移除旧模块（触控/音量/ZRAM/解容辅助 DTBO）；生成 system.prop
├── service.sh          # 开机自启守护（进程表+锁双防双开、日志轮转、充电主控与触控循环保活、ZRAM 一次性应用、防超级省电守护）
├── post-fs-data.sh     # 启动早期清理残留实例/强控节点/锁，并挂载触控 XML
├── uninstall.sh        # 停服、清钩子、rmmod cvchg（内核内部名）、释放节点与关机电压 force、恢复 120Hz、归还 ZRAM/音量/防超级省电策略与伪装
├── menghua_ace5pro.conf         # 主配置文件
├── README.md           # 本文档
├── LICENSE             # GPL-2.0
├── lib/menghua_ace5pro_common.sh       # 公共库（votable、.conf.lock、关机电压、功率封顶、5A 温度档、音量/ZRAM/电池健康辅助、配置校验/原子写）
├── bin/
│   ├── menghua_ace5pro_charger_wait    # Netlink uevent 零轮询阻塞监听插电
│   ├── menghua_ace5pro_power_policy.ko   # 内核辅助模块（内部模块名仍为 cvchg；Ace 5 Pro 6.6.118 系列实测可用）
│   ├── menghua_ace5pro_power_policy.sh              # 主充电控制器（power_policy：UFCS / PPS / 5A / 亮屏限流 / 解容）
│   ├── menghua_ace5pro_touch_policy.sh              # 触控采样率服务（touch_policy：--loop/--once/--restore，含按应用切换）
│   └── menghua_ace5pro_webui.sh        # WebUI 后端 CLI（webui_config）
├── touch/odm/firmware/tp/24811/         # 4 个触控 XML（开机 bind mount，失败回退 overlayfs）
├── logs/                                # 运行日志、充电 CSV、触控挂载/状态、防超级省电日志与策略备份
└── webroot/            # WebUI（index.html / app.js / style.css / material.css）
```

---

## 配置说明（`menghua_ace5pro.conf`）

通过 WebUI 保存采用**增量写入**（只写入实际变更的键），一般 1–2 秒内由运行中的 `menghua_ace5pro_power_policy.sh` 热重载生效；三协议开关需物理重新拔插生效。

> 2S 串联电池说明：以下所有电压均为**单芯 mV**，整包功率 = `2 × 单芯电压 × 电池电流`。温度单位统一为 `0.1°C`（WebUI 界面按 `°C` 显示与输入）。

| 分组 | 键名 | 默认值 | 校验范围与约束 |
|---|---|---:|---|
| 协议开关 | `UFCS_ENABLE` | `1` | `0` / `1`（与下两项不可同时为 `0`，拔插生效） |
| 协议开关 | `VOOC_ENABLE` | `1` | `0` / `1`（`1` 时 SVOOC 交还原厂；`0` 禁用 SVOOC） |
| 协议开关 | `PPS_ENABLE` | `1` | `0` / `1`（三协议不可全关） |
| 5A PPS | `PPS_5A_ENABLE` | `1` | `0` / `1`（开启=3A 放开到 5A，PPS 上限 5000mA 并按温度档限流；关闭=硬封顶 3000mA 即原机水平。dtbo 是硬前提。旧键 `PPS_55W_ENABLE` 自动迁移） |
| 闭环温控 | `THERMAL_TARGET` | `500` | `300..500`（`0.1°C`，默认 `50.0°C`；无 ko 时运行期压到 `430`=`43.0°C`） |
| 闭环温控 | `DERATE_FLOOR_MA` | `910` | `300..2000`（mA，温控最低电流天花板） |
| 高温交还 | `ENGAGE_MAX_TEMP` | `500` | `350..500`（`0.1°C`，达到即交还原厂） |
| 高温交还 | `ENGAGE_RESUME_TEMP` | `480` | `300..< ENGAGE_MAX_TEMP`（滞回恢复门限） |
| 电流上限 | `CAP_MAX` | `13700` | `500..13700`（mA，全局上限；UFCS 也受此限，但实际由充电器投票决定，公版 UFCS 头约 7000mA） |
| 电流上限 | `PPS_CAP_MAX` | `5000` | `500..5000`（mA，PPS 请求上限；实际还受 `PPS_5A_ENABLE` 与电池温度档约束） |
| 起始爬升 | `RAMP_COARSE_MA` | `500` | `0..2000`（mA/拍，`0` 表示关闭粗调爬升） |
| 起始爬升 | `RAMP_COARSE_BELOW_PCT` | `85` | `0..100`（`%`，低于 cap 此比例且端压距目标 >120 mV 走粗调） |
| 恒压目标 | `SETPOINT` | `4560` | `4300..4585`（mV，UFCS 目标单芯电压；无 ko 时运行期压到 <=4500） |
| 恒压目标 | `PPS_SETPOINT` | `4550` | `4200..4590`（mV；`LADDER_HOOK_ENABLE=0` 时必须 `<= 4490`） |
| 恒压目标 | `FV_TARGET` | `4560` | `4000..4600`（mV，必须 `>= SETPOINT`） |
| 电压区间 | `WARN_ZONE` | `4500` | `4200..< STOP_ZONE`（mV） |
| 电压区间 | `STOP_ZONE` | `4530` | `4201..< SETPOINT`（mV） |
| 电压区间 | `VOLT_MAX` | `4565` | `SETPOINT..4600`（mV，超过触发 `EMERG` 降流） |
| 过压红线 | `HARD_RED` | `4570` | `> SETPOINT` 且 `<= 4595`（mV） |
| 过压红线 | `FAILSAFE` | `4575` | `> HARD_RED` 且 `<= 4600`（mV，触发锁存） |
| 过压红线 | `FAILSAFE_HOLD_TICKS` | `3` | `1..10`（连续达标拍数） |
| 过压红线 | `FAILSAFE_RECOVER_MV` | `4200` | `3800..<= WARN_ZONE`（mV，低于此值解锁） |
| CV_ONLY | `SOC_CV_ONLY` | `85` | `0..100`（`%`） |
| CV_ONLY | `VBAT_CV_ONLY` | `4560` | `4000..4600`（mV） |
| 解容 | `SHUTDOWN_ENABLE` | `1` | `0` / `1`（默认开启；`0`=恢复原厂 3100mV） |
| 解容 | `SHUTDOWN_TERM_ENABLE` | `0` | `0` / `1`（高级选项：默认 `0` 只强制软件关机电压；`1` 才同时强制电量计截止电压） |
| 解容 | `GAUGE_SHUTDOWN_VOLTAGE` | `2800` | `2600..3100`（mV，软件关机电压；写入 gauge+target 两组节点；建议不低于 2800） |
| 解容 | `GAUGE_TERM_VOLTAGE` | `2800` | `2600..3100`（mV，电量计截止电压；需 `SHUTDOWN_TERM_ENABLE=1` 才生效，建议与关机电压一致） |
| 防超级省电 | `LOW_BATT_HOLD_ENABLE` | `0` | `0` / `1`（默认关闭） |
| 防超级省电 | `LOW_BATT_HOLD_MODE` | `native` | `native` / `dumpsys`（原生策略 / 电量伪装） |
| 亮屏快充 | `BRIGHT_SCREEN_CAP_ENABLE` | `0` | `0` / `1`（开启后按亮灭屏切换 `WIRED_FCC` 上限） |
| 亮屏快充 | `BRIGHT_SCREEN_CAP_MAX` | `8000` | `500..13700`（mA，亮屏时的电流上限） |
| 亮屏快充 | `SCREEN_OFF_CAP_MAX` | `13700` | `500..13700`（mA，息屏时的电流上限） |
| 触控 | `TOUCH_ENABLE` | `1` | `0` / `1`（总开关；`0` 恢复 120Hz 且不再挂载 XML） |
| 触控 | `TOUCH_RATE` | `240` | `60..1000`（Hz，基础采样率） |
| 触控 | `TOUCH_AUTO_SWITCH` | `0` | `0` / `1`（按应用自动切换采样率） |
| 触控 | `TOUCH_RATE_GLOBAL` | 空 | `60..1000` 或留空（未命中规则时的回落档，留空用 `TOUCH_RATE`） |
| 内核钩子 | `FULL_HOOK_ENABLE` | `1` | `0` / `1`（接管期启用满充票拦截；ko 不可用时自动降级） |
| 内核钩子 | `FULL_HOOK_MAX_TEMP` | `500` | `300..500`（`0.1°C`，钩子温度安全阀） |
| 内核钩子 | `LADDER_HOOK_ENABLE` | `1` | `0` / `1`（接管期改写阶梯末档电压；ko 不可用时自动降级） |
| 内核钩子 | `LADDER_MV_MARGIN` | `15` | `0..40`（mV，末档 = `min(eff_setpoint + margin, FAILSAFE-5)`，钳在 `4400..4590`） |
| 重接管 | `MAX_REENGAGE` | `3` | `0..10`（`0` 表示首次 `BUS_DROP` 即熔断，不阻断首次接管） |
| PID 参数 | `KP` / `KI` / `KD` | `2` / `1` / `6` | 各 `0..100` |
| 满充终止 | `TERM_CURR` | `1100` | `100..3000`（mA） |
| 满充终止 | `TERM_SOC` | `100` | `90..100`（`%`；拔线前跌至 `< TERM_SOC - 5` 自动复充） |
| 满充终止 | `TERM_COUNT` | `3` | `1..10`（连续达标拍数） |
| 底层参数 | `GAUGE_RATE` | `1000` | `100..1000`（ms，电量计更新周期投票） |
| 底层参数 | `VOTABLE_DIV` | `1` | `1..10`（电流投票除数） |

---

## 安装、日志与 WebUI 操作

1. **安装 / 覆盖升级**：在 KernelSU 或 Magisk 管理器中刷入 `ace5pro-menghua-tool-V2.2.0.zip` 并重启。覆盖升级自动保留已有 `menghua_ace5pro.conf` 与 `logs/`（自动清理旧瞬态锁与状态文件）。**安装脚本会自动迁移旧 `pkr110_menghuaovo` 与更早 `cvchg` 的配置、日志与 CSV，并移除旧模块；若检测到独立触控模块 `OPlusTouchOptimize_ACE5P`，会先合并其 `touch.conf` 采样率设置再移除，避免双服务。** 解锁 5A PPS 另需先刷入修改版 dtbo。
2. **日志与历史记录**：
   - 运行日志：`/data/adb/modules/menghua_ace5pro/logs/menghua_ace5pro.log`（超过 512KB 自动轮转，固定保留 3 份：`menghua_ace5pro.log`、`.1`、`.2`）。
   - 会话记录：`logs/menghua_ace5pro-run-<epoch>.csv`（历史会话自动压缩为 `.csv.gz` 并**永久保留**，不会自动删除；可在 WebUI 总览卡片、会话列表或详情弹窗中手动删除，正在写入的当前会话受保护禁止误删）。
3. **WebUI 安全约束**：
   - 充电接管运行期间，诊断/操作区的「仅清强控节点/MMI」按钮会自动灰置并拦截，避免与运行中的控制器打架；如需立即恢复原厂，请点击「停用并释放节点」。
   - 卸载模块时 `uninstall.sh` 会自动停止全部后台进程、清零内核钩子、`rmmod cvchg`（内核内部名）、释放全部投票节点，并清除关机电压节点的 force（默认 2 个，开启高级选项时 4 个），同时恢复原生防超级省电策略。
4. **刷入后实机验证（Ace 5 Pro 必做）**：
   - `uname -r` 的 GKI KMI 应为 `6.6-android15-8-4k`（`menghua_kmi_key` 解析）；`logs/menghua_ace5pro.log` 应出现 `insmod cvchg rc=0` 与 `KO_HOOKS_OK`，`cat /sys/module/cvchg/parameters/puc_stat` 应为 `calls patched kprobe_ok=1 poisoned=0 ...`。
   - 若 KMI 不是 `6.6-android15-8-4k` 或 `puc_stat` 异常，日志会出现 `KO_SKIP`/`KO_UNAVAILABLE`/`KO_HOOKS_DEGRADED`，模块自动降级为 `PPS 4480mV / UFCS <=4500mV / 温控 <=43.0°C`，不影响正常充电。
   - 解容：`cat /proc/oplus-votable/GAUGE_SHUTDOWN_VOLTAGE/status` 与 `GAUGE_TERM_VOLTAGE/status` 的 `effective` 行都应显示 `DEBUG_FORCE_CLIENT ... v=2800`（或你设定的值）；两者可不同。关闭 `SHUTDOWN_ENABLE` 后应恢复原厂 `3100` 投票。
   - 触控：`cat /data/adb/modules/menghua_ace5pro/logs/.touch_state` 应显示 `available=1 enabled=1 rate=360 applied=1`；`/odm/bin/touchHidlTest -c ro 0 182` 应返回配置采样率（如 `360`）；`grep 24811 /proc/mounts` 应看到 bind mount 或 overlay。关闭 `TOUCH_ENABLE` 后应恢复 `120`，且下次开机不再挂载 XML。
   - PPS 5A：先在 WebUI 开启「5A PPS 策略」，使用支持 5A PPS PDO 的充电器，在电池 `<41°C`、SOC 较低时观察 `PPS_CURR/effective` 与 `LAST_TARGET_MA` 应接近 `5000`，日志出现 `CAP proto=8 ... pps_cap=5000 pps_5a=1`，且 `dmesg` 中 `normal_current=5000`、`pps_ibat_over_oplus/third=6400`、`pps_full_normal_*_vbat=4560/4580`。若未刷 dtbo，5A 请求会被 `PPS_ERR_IBAT_OVER` 或原厂 4500/4540mV 满充判据打断，停在原机 3A 水平。
   - 5A 关闭时：`PPS_5A_ENABLE=0` 后日志 `CAP ... pps_cap=3000 pps_5a=0`，实际请求上限回落到 3000mA（3A / 33W，即原机水平）。
    - WebUI 总览应显示 `梦华 Ace 5 Pro 工具箱`、版本 `V2.2.0`，并正确显示钩子/解容电压/协议/触控/亮屏限流状态。
    - 媒体音量：改档并重启后 `adb shell getprop ro.config.media_vol_steps` 应等于「总档位 − 1」；设为 `0`（不覆盖）时模块目录下不应存在 `system.prop`。
    - ZRAM：开启后 `cat /sys/block/zram0/disksize` 应等于配置容量（字节），`cat /sys/block/zram0/comp_algorithm` 中 `[]` 括起的应为配置算法，`/proc/swaps` 中 `zram0` 应已挂载。

---

## ❓ 常见问题（FAQ）

> 以下问题整理自酷安评论区、群聊和近期实机反馈，按主题归类。当前公开版 `V2.2.0`（`versionCode=20200`）。

| 问题 | 简答 |
|---|---|
| 适配其他机型 / 系统版本吗？ | 仅一加 Ace 5 Pro（`PKR110`）适配调参；ColorOS 15–17 可试。KO 按 GKI KMI `6.6-android15-8-4k` 自动匹配，不匹配时自动降级为纯用户态，充电不受影响 |
| 越狱 root / 临时 root 能用吗？ | 依赖 KernelSU / Magisk 模块加载；临时 root 重启即失效，越狱 root 未测试 |
| 为什么 KSU 里搜不到 / 没有在线更新？ | 已提交 KernelSU 模块仓库，需人工审核通过后才会出现在在线列表；最新版以 GitHub Releases 为准。本次 `V2.2.0` 沿用原模块 ID 和仓库地址，不重新提交，不改 `module.yaml` 结构 |
| 会和 byby 的电池 / 充电模块冲突吗？ | 会，都改充电 votable / 温控，二选一 |
| 需要元模块吗？ | 不需要，普通 KernelSU / Magisk 模块直接刷 |
| 亮屏快充怎么开？ | 配置页往下滑 →「亮屏快充」；默认亮屏上限 8000mA、息屏 13700mA |
| 解容到底改哪两个电压？ | 默认只改软件关机电压（2800mV）；打开「高级：同时修改电量计截止电压」才同时改电量计截止电压（TERM）。范围 2600–3100mV |
| 媒体音量怎么恢复原厂？ | 选「原厂」= `MEDIA_VOLUME_STEPS=0`，不做修改，沿用系统默认 15 阶 |
| 触控和游戏助手打架？ | 模块全局 / 按应用规则都会写采样率，和游戏助手同时写时后写生效；建议关掉游戏助手的触控优化，用模块统一管理 |
| 屏幕刷新率能超频吗？ | 本模块不做，用 DTBO 工具箱 |
| 80% 以后变慢正常吗？ | 正常。进入恒压阶段电流自然收；85% 后模块只降不升，50°C 交还原厂 |
| 低温和 SuperVOOC 充得慢，是模块限流吗？ | SuperVOOC 默认交还原厂，模块不参与；低温下电池内阻升高、恒压点提前，电流自然掉。模块的 50°C 温控目标不是这里瓶颈 |
| 官方 100W 9.1A 和公版 7A UFCS 是一回事吗？ | 不是。官方走私有 UFCS（oplus 路径，原厂 9100mA）；公版 7A 走 third 路径，要工具箱改 dtbo（阈值 7500mA、阶梯 7000mA 起） |
| 别人发的 c17 dtbo 能直接刷吗？ | 不推荐。实测拆包：entry 0 还是 33W/3A，entry 1 改了阶梯但 third 阈值仍是 5400mA、PPS 阈值仍是 4400mA；建议用工具箱按本机读取后生成 |
| 刷了 dtbo 会不会影响官方 100W？ | 不会，工具不动 oplus 路径 |
| 为什么 90% 以后只有 0.3–0.6A，还会瞬间掉到 0？ | 低温 + 恒压末段 + 充电头重协商共同作用；19°C 左右 90%+ 很常见，可看 CSV 日志确认，不是模块故障 |
| 2.2.0 换 KO 后怎么升级？ | 直接覆盖刷入 `ace5pro-menghua-tool-V2.2.0.zip` 并重启；同 KMI 自动加载，其他 KMI 自动降级 |
| 防超级省电 native 和 dumpsys 有什么区别？ | native 改系统策略（自动备份 / 恢复原厂 XML）；dumpsys 只在 ≤2% 时伪装电量。默认关闭 |
| 日志在哪，怎么反馈？ | `/data/adb/modules/menghua_ace5pro/logs/menghua_ace5pro.log` 和同目录 CSV；另附 `cat /sys/module/cvchg/parameters/puc_stat`、`dmesg \| grep -i cvchg` |

### 机型与兼容性

**Q：能适配不同系统版本吗？内核不一样是不是就用不了？**

- 充电本身照常能用。内核钩子（满充票拦截、阶梯末档改写、WARM 放宽到 50°C）只对匹配的内核生效；匹配不上会自动降级为纯用户态控流（PPS 4480mV / 3A、UFCS ≤4500mV、温控 43°C），充电和其他功能都正常，只是没有温控放宽和 5A。
- `V2.1.1` 的闸门是 `6.6.118*`；`V2.2.0` 起按 GKI KMI 匹配（`6.6-android15-8-4k`），同一 KMI 下的 6.6.x 小版本（如 `6.6.89-android15-8-c6-...-4k`）会尝试加载新 KO，能否成功以 `puc_stat` 为准，失败仍自动降级。其他 KMI（如 6.12 / android16）需要等上游提供对应 KO。
- KO 由上游 [`aapplle/op13-cvchg`](https://github.com/aapplle/op13-cvchg) 维护，本模块只跟随上游同步。

**Q：Ace 5 标准版 / Ace 5 / Ace 7 Pro 可以用吗？**

- 本模块只针对一加 Ace 5 Pro（`PKR110`）适配和调参，其他机型没测试、不保证。除内核钩子外的大部分功能逻辑通用，但参数按 Ace 5 Pro（2S 双电芯 / 4560mV）设定，别的机型直接刷风险自担。

**Q：越狱 root / 临时 root 可以用吗？**

- 模块不改系统分区，但依赖 KernelSU / Magisk 的模块加载与开机自启。临时 root 重启即失效，功能也会失效；越狱 root 没测过，理论上支持模块加载就能用，不保证。

**Q：为什么 KSU 里收不到更新？**

- 已提交 KernelSU 模块仓库，人工审核通过后才会出现在在线列表。更新以 GitHub Releases 为准，当前最新为 `V2.2.0`。本次发布沿用原模块 ID（`menghua_ace5pro`）和原仓库地址，只更新仓库文件、tag 与 Release，不修改 `module.yaml` 的结构，因此不会重新提交审核、也不影响排队位置和 30 天计时。
- 如果 KSU 在线列表仍显示旧版，属于门户侧还没同步，直接去 GitHub Releases 下载即可。

**Q：会和 byby 的电池 / 充电模块冲突吗？**

- 不建议同时用：都改充电 votable / 温控会互相覆盖，谁后写谁生效。要用本模块请先停用其他改充电的模块。

**Q：需要元模块吗？**

- 不需要，普通 KernelSU / Magisk 模块直接刷。

**Q：在哪下载？刷模块失败怎么办？**

- 在 GitHub Releases 下载完整 zip，用 KernelSU / Magisk 管理器刷入并重启。自带浏览器看不到 Releases 就换浏览器。
- 刷入失败先确认下的是完整 zip（不是解压后的目录），仍失败把管理器报错截图发出来。

### 充电、低温与 DTBO

**Q：为什么低温下充电很慢？是模块把电流压了吗？**

- 先分清协议：`SuperVOOC`（`chgtype=14`）默认交还原厂，模块 CSV 里通常只有一行 `start`，不走模块控流。低温慢主要来自电芯本身和原厂策略：温度低 → 内阻高 → 端电压更早顶到恒压点 → 电流提前下降；90% 以后本来就进入 CV 末段，电流更小。
- 模块接管的 `UFCS`（`chgtype=15`）在 18–27°C 夜充时也能看到同样现象：`SOC 27%/37%/45%` 就提前触发 `CV_ONLY`（`vbat≈4560mV`），之后电流从约 4A 一路降到 0.5A；85→95% 可能花 20 分钟以上。此时温度远低于 50°C 目标，不是 `THERMAL_TARGET` 在限流。
- 23:07 左右若出现 `vbus` 9.0V → 8.5V 抖动、`ibat` 多次掉到 0，是末段小电流下充电器 / 协议重协商或掉压，模块侧只是被动记录；可在 WebUI 诊断页查看 CSV 和 `note` 列（`CV_ONLY` / `EMERG` / `HIGH_TEMP_RELEASE`）。

**Q：官方 100W 9.1A UFCS 和公版 7A UFCS 有什么区别？**

- 两条独立路径，参数表、阈值都不同：

| 项目 | 官方 100W 私有 UFCS | 公版 / 第三方 UFCS 7A |
|---|---|---|
| DTBO 策略表 | `ufcs_charge_oplus_strategy` | `ufcs_charge_third_strategy` |
| 过流阈值 | `ufcs_ibat_over_oplus=10500` | `ufcs_ibat_over_third`（原厂 5400，工具箱改 7500） |
| 电流 / 阶梯 | 原厂已是 9100mA 起手、`curr_max_ma=9100` | 原厂 3000mA 起手；工具箱改 7000mA 起 |
| 满充阈值 | `ufcs_full_normal_sw_vbat=4600` / `hw=4610` | `..._third`：`sw=4500` / `hw=4540` |
| 是否需要改 dtbo | 不需要，原厂已放开 | 需要，改 third 阈值 + third 阶梯 |
| 常见场景 | 原装 100W 充电头，约 11V/9.1A | 第三方 UFCS 充电头 / 充电宝 |

- 所以「解锁 7A UFCS」和「用原装 100W 跑 9.1A」不冲突：工具箱只改 third 路径，不碰 oplus 路径。
- 注意：官方 100W 头插上后是否由模块接管，取决于系统上报的协议类型和模块开关；`SuperVOOC`/原厂路径默认让渡，充电仍会按原厂逻辑进行。

**Q：模块和 `ace5pro-dtbo-tweaker` 是什么关系？必须都刷吗？**

- 模块是「运行时控流 + 温控 + 各种系统功能」；DTBO 工具箱是「改硬件充电上限 + 屏幕刷新率档位」。两者分工不重叠。
- 只刷模块：充电、解容、触控、媒体音量、ZRAM、防超级省电都能用，但 5A PPS / 公版 7A UFCS / 屏幕 OC 不生效（PPS 会停原机 3A）。
- 想跑 5A PPS 或公版 7A UFCS，先用工具箱从本机读取 dtbo（或从 OTA 包提取）生成并刷入修改版 dtbo，再配合模块使用。
- 本仓库 `dtbo/` 里的 `build_final_dtbo.mjs` 只是早期 PPS 5A 原地补丁辅助脚本，不含 7A UFCS、也不会动 vbmeta 重摆；完整功能请用 [`ace5pro-dtbo-tweaker`](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker)。

**Q：网上发的 c17 / 204 等修改版 dtbo 能直接刷吗？**

- 不建议直接套用别人的镜像。实测拆过一份 `100dtbo_ACE5PRO(60-144解锁公版7AUFCS+5APPS)c17.img`：entry 0 仍是 33W PPS / 3A UFCS；entry 1 虽把 third 阶梯拉到 9100mA，但 `ufcs_ibat_over_third` 仍 5400、`pps_ibat_over_third` 仍 4400，与阶梯不匹配，实际会被阈值拦住或触发过流保护。且本机 `ro.boot.dtbo_idx=0`，bootloader 若按索引选 entry 0，改的更大可能是没生效的那份。
- 更稳的做法：用工具箱读取本机当前 dtbo / OTA 全量包，生成后备份原镜像再刷；`dtbo_a`/`dtbo_b` 都要按同流程处理。

**Q：SuperVOOC 提速和 dtbo 有关吗？**

- 无关。靠模块 KO 的 `warm_hook` 把 WARM 门槛从 44°C 抬到 50°C；dtbo 只影响充电协议上限表和屏幕 OC。SuperVOOC 会话默认让渡原厂，模块日志里通常只有 `start`。

**Q：温控 50°C 会不会伤电池？**

- 模块 `THERMAL_TARGET=500`（50.0°C），到 `ENGAGE_MAX_TEMP=500` 会交还原厂并打 `HIGH_TEMP_RELEASE`，回落到 `ENGAGE_RESUME_TEMP=480` 再接管；50°C 以上仍有原厂过温保护。高温段模块会自动降流，不会无脑顶满。

**Q：怎么确认现在走的是 PPS / UFCS 还是 SuperVOOC？**

- 看 WebUI 状态页协议，或日志 CSV 的 `chgtype`：`8`=PPS、`15`=UFCS、`14`=SuperVOOC。`PPS` 5A 还需 dtbo 已改 + 模块 `PPS_5A_ENABLE=1`；`UFCS` 公版 7A 需 dtbo third 已改；官方 100W 9.1A 看原厂 oplus 路径。

**Q：充电时掉流 / 掉压怎么排查？**

- 先看是否低温（<25°C）或高 SOC；再看日志 `note` 有 `CV_ONLY`（提前恒压）、`EMERG`（端压超限紧急降流）、`HIGH_TEMP_RELEASE`（高温交还原厂）、`BUS_DROP`（母线掉压）。记录 `vbus` / `vbat` / `ibat` / `temp` 即可判断是充电头重协商还是模块主动限流。

### 功能使用

**Q：亮屏满速充电怎么设置？**

- 配置页往下滑 → 打开「亮屏快充」开关。默认亮屏上限 `8000mA`、息屏 `13700mA`，可自行调整。

**Q：解容怎么看生效？**

- WebUI 状态 / 电池卡片里看「截止电压」是否为 `2800mV`（原厂 3100mV）。默认只改软件关机电压；电量计截止电压默认释放投票、保持原厂，需打开「高级：同时修改电量计截止电压」开关（`SHUTDOWN_TERM_ENABLE=1`）才会同时强制。允许范围 `2600–3100mV`，建议不低于 `2800mV`。

**Q：防超级省电的 native 和 dumpsys 怎么选？**

- `native`（默认）：通过 `oplusdevicepolicy` 设置 `oplus_diable_super_power_saving_mode`，会先备份原厂策略 XML，WebUI 有「备份 / 恢复原厂」按钮，卸载时也恢复原厂。适合想真正关掉超级省电策略的人。
- `dumpsys`：仅在电量 ≤2% 时用 `dumpsys battery set level 2` 伪装，轻量但可能被系统其他逻辑覆盖。想省心选 native，想零系统策略改动选 dumpsys；不需要就关掉。

**Q：能关掉媒体音量总阶数吗？**

- 选「原厂」就是不做修改：`MEDIA_VOLUME_STEPS=0`，不生成 `system.prop`，完全沿用系统默认（Ace 5 Pro 是 15 阶）。
- 模块默认是「适中」30 阶；另有「均衡」50 阶和 5–100 自定义。想完全回到手机未改动的状态选「原厂」即可。

**Q：有单独改触控的模块吗？**

- 有，[`Menghua-ovo/Ace5Pro-Touch-Module`](https://github.com/Menghua-ovo/Ace5Pro-Touch-Module)（已停止更新，功能已并入工具箱）。不想用整套工具箱可以只刷它。

**Q：触控 360 能覆盖游戏助手吗？游戏助手会自动切到 280。**

- 模块触控是全局的，也支持按应用规则切换。若游戏助手自己也在切采样率，两者会互相覆盖（以最后写入为准），建议关掉游戏助手里的触控优化，或用模块的按应用规则统一管理。

**Q：能做个顺序切换指定刷新率吗（120-126-138-144）？超频 144 但锁屏回 120。**

- 屏幕刷新率超频 / 切换不在本模块范围，目前没有做 KO 超频的打算；超频请用 DTBO 工具等其他工具。本模块管的是触控采样率，不是屏幕刷新率。

### 充电现象

**Q：电量 80% 以后功率会降低吗？**

- 会，正常。80% 后电池进入恒压阶段，电压接近 4.56V，电流慢慢收。模块在 85% SOC（或端压到 4560mV）进入「只降不升」；75% 以上起步也更保守；温度高了还会限流，50°C 交还原厂。

**Q：怎么冲着冲着自动重启？**

- 模块本身没有自动重启的代码，过压保护也只是写 `CHG_DISABLE` 停充。需要定位请提供：模块版本、充电头类型（PPS / UFCS / SuperVOOC）、重启时电量和电池温度、是否每次充都重启，以及日志：
  - `cat /sys/module/cvchg/parameters/puc_stat`
  - `dmesg | grep -i cvchg`
  - `cat /sys/fs/pstore/console-ramoops-0`（或 `console-ramoops`）
  - `/data/adb/modules/menghua_ace5pro/logs/menghua_ace5pro.log`
  - `logcat -b crash`
- 对比测试：停用模块服务（或禁用模块）再充一次，若仍重启，多半不是模块问题。

### 降级提示与冲突

**Q：出现「用户态安全降级」提示是什么意思？**

- 内核钩子不可用（KMI 不匹配 / KO 未加载 / 探针异常），模块自动降级为纯用户态控流：充电和其他功能都正常，但 5A PPS 回退 3A（约 33W）、PPS 目标 4480mV、UFCS ≤4500mV、温控目标 43°C，没有满充票拦截、阶梯末档改写、WARM 放宽到 50°C。日志里会有 `KO_SKIP` / `KO_UNAVAILABLE` / `KO_HOOKS_DEGRADED`。

**Q：上游原版 cvchg 和这个工具箱能一起刷吗？**

- 不要。两者都接管充电（内部模块名都是 `cvchg`），会互相抢控制权，二选一。

---

## 近期版本演进

- **`V2.2.0`（`versionCode=20200`，上游 KO 与 KMI 闸门版）**：
  - **KO 跟进上游 v2.2.0**：`bin/menghua_ace5pro_power_policy.ko` 换为上游 `cvchg-universal-v2.2.0` 的 `6.6-android15-8-4k.ko`（GKI KMI `6.6-android15-8-4k`，vermagic `6.6.118-4k`），四类钩子锚点全部命中（`puc_stat` `kprobe_ok=1`、`poisoned=0`，`full_stat`/`warm_stat`/`pdo_stat` 正常）
  - **加载闸门改为 KMI 匹配**：新增 `menghua_kmi_key()` 从 `uname -r` 解析 GKI KMI，`KO_KMI_ALLOW="6.6-android15-8-4k"`；同 KMI 下不同 6.6.x 小版本 OTA 自动加载，跨 KMI 或探针异常自动降级纯用户态
  - **文档**：README 新增「关于内核 KMI 与上游 Rust 重构」说明；移除不再需要的 KO 自行适配文档与编译脚本（KO 已由上游维护）
- **`V2.1.0`（`versionCode=20100`，亮屏快充与解容版）**
  - **新增「亮屏快充」**：接管 `WIRED_FCC` 投票，解除原厂亮屏 7~9W 限流。亮屏 / 息屏电流上限分别可调（默认 `8000` / `13700` mA），默认关闭；上限设为 `>=13700` 时自动清除 force 交还原厂。需要系统存在 `WIRED_FCC` 节点与 `debug.tracing.screen_state`，缺失时静默跳过、不影响充电。
  - **「2.8V 关机截止」升级为「解容」**：软件关机电压（`GAUGE_SHUTDOWN_VOLTAGE`）与电量计截止电压（`GAUGE_TERM_VOLTAGE`）拆成两个**独立可调**值，可只压低其中一个。原厂均 3100mV，默认 2800mV。旧配置键 `SHUTDOWN_VOLTAGE` 自动迁移为两者同值。电池卡片与「全部数据」弹层同步展示双电压。
  - **触控新增「按应用自动切换」**：可设全局档（`TOUCH_RATE_GLOBAL`），也可按应用指定采样率；前台应用命中规则时自动切换，未命中回落全局档。规则支持增删改，规则行可点击直接改采样率。
  - **新增「应用选择器」**：从本机已安装应用中选择（支持按应用名或包名搜索），不再需要手输包名。内置常见应用名称映射，选中时自动记录到 `app_names.conf`。
  - **界面**：2% 防超级省电取消折叠；充电卡片新增「亮屏上限（FCC）」状态项；充电会话详情弹层上下留白，不再顶到状态栏；Material 3 修复分段控件换行（ZRAM 6 档）与自定义输入行对齐。
  - **修复**：表单倍率错误导致电流值保存后回落默认；触控规则命令参数下标错误导致关键词不生效；应用列表超长被截断导致部分应用搜不到（改为后端关键词搜索）。
  - **安装**：升级时保留 `touch_rules.conf`（按应用规则）与 `app_names.conf`（应用名称）。
- **`V2.0.0`（`versionCode=20000`，四页 WebUI 与双风格版）**：① WebUI 重构为四页导航（状态 / 配置 / 诊断 / 设置）；② 状态页新增实时功率曲线（240 点/10 分钟，复用现有轮询）与电池卡片（实时状态 + 健康度，含「全部数据」弹层）；③ 状态页按语义重新分类为模块状态 / 电池 / 充电 / 温控，消除同一数据多处重复；④ 新增双界面风格 `MIUIX`（默认）与 `Material 3`，各含亮暗双版本，风格与亮暗独立调节并持久化；⑤ 新增自定义强调色（6 色块 + 取色器 + `#RRGGBB` 输入 + 重置），双风格通用，派生色由 CSS `color-mix()` 按主题计算；⑥ 视觉规范改为小圆角（12/8px）+ 纯色容器，去掉装饰性渐变与毛玻璃，卡片内不再嵌套小卡（遥测格用竖分隔线、状态磁贴用左侧色条）；⑦ 底栏改为形态统一的悬浮液态玻璃胶囊（320dp / 64dp / 全圆角 / blur 30px，双风格仅覆盖配色）+ 返回顶部按钮；⑧ 新增媒体音量总阶数（15/30/50 或 5–100）与 ZRAM 内存压缩（压缩算法自动检测 + 容量预设/自定义，开机一次性接管）；⑨ 新增 2% 防超级省电（默认关闭）；⑩ 安装脚本自动合并并移除独立音量模块、独立内存压缩模块与解容辅助模块；⑪ 集成模块管理器横幅；⑫ 外链改为优先唤起本机应用；⑬ 诊断页移除重复的曲线预览图，改为入口按钮。
- **`V1.1.0`（`versionCode=10100`，MHT 品牌与触控整合版）**：① 仓库更名为 `ace5pro-menghua-tool`，模块 ID 改为 `menghua_ace5pro`，显示名统一为「梦华 Ace 5 Pro 工具箱（Menghua Tool for Ace 5 Pro / MHT）」；② 内部脚本、配置、日志、CSV、锁文件、状态文件与 WebUI 品牌/路径全部改为 `menghua_ace5pro_*`；③ 集成 `touch_policy`：4 个触控 XML 开机 bind mount（失败回退 overlayfs）、采样率 120/240/360Hz 与 60–1000Hz 自定义、WebUI 触控卡片与状态；④ 安装脚本迁移旧 `pkr110_menghuaovo`/`cvchg` 配置与历史记录，并合并/移除独立触控模块；⑤ 保留 5A PPS、4560mV 性能档、2.8V 关机、智能温控与旁路让渡。
- **`V1.0.0`（`versionCode=10000`，`PKR110-menghuaovo` 首个发布版）**：① 显示名、WebUI、README、安装提示统一为 `PKR110-menghuaovo`，作者 `酷安@使一颗心免于哀伤_ / GitHub@Menghua-ovo`，模块 ID/路径为 `pkr110_menghuaovo`，并自动迁移旧 `cvchg` 配置与历史记录；② 实机验证 5A PPS：模块新增 `PPS_5A_ENABLE` 开关并叠加原厂 41/43°C 温度档；③ 默认包络 `SETPOINT=4560mV`、`PPS_SETPOINT=4550mV`、`FAILSAFE=4575mV`、`THERMAL_TARGET=50.0°C`；④ 2.8V 关机/终止电压改为 WebUI 明确开关，固定 `2800mV`；⑤ 删除壳温注入、Timer Reset 参数、旁路强制 Buck 与无关进阶项；⑥ WebUI 修正 `PPS_CAP_MAX` 上限为 5000，新增 5A 状态徽标与 `PPS_CAP_EFF` 显示。

- **V1.0.0 之前的演进**（摘要）：v1.24.x 系列聚焦三方 PPS/UFCS 稳定性——修复 `FAILSAFE` 误锁存、旁路供电让渡、WARM 温区改写（44→50°C）、UFCS PDO 就绪位自愈、电量计冻读与 `BUS_DROP` 防抖；v1.9–v1.15 移除三点折线与无效 APDO 学习，转向闭环温控与 `CAP_MAX` 统一封顶；v1.5–v1.6 引入 `vote` / `puc_strategy_get_data` 双 kprobe 与 `RAMP_COARSE_MA` 起始粗调。完整历史见 git log。
