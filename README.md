# 梦华 Ace 5 Pro 工具箱（Menghua Tool for Ace 5 Pro / MHT）

- **当前版本**：`V2.4.0`（`versionCode=20400`）
- **适用环境**：一加 Ace 5 Pro（`PKR110` / ColorOS 15–17 / KernelSU & Magisk）
- **作者**：酷安@使一颗心免于哀伤_ / GitHub@Menghua-ovo
- **致谢**：恒压充电部分基于 [`aapplle/op13-cvchg`](https://github.com/aapplle/op13-cvchg)（GPL-2.0）适配
- **下载 / 文档**：[Releases](https://github.com/Menghua-ovo/ace5pro-menghua-tool/releases) · [更新日志](CHANGELOG.md) · [配套 DTBO 工具箱](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker)

## 版本说明（近期更新）

- **`V2.4.0`（`versionCode=20400`）**：新增 UI-1 实时限流归因（充电卡片限流原因条与快捷跳转）与 UI-2 OTA 自检联动（开机 DTBO 能力缓存、OTA 自检卡片、DTBO 工具箱一键补刷与忽略基线）；兼容升级，保留配置与日志；APK 壳无变更（保持 V2.3.6 / 20306）。
- **`V2.3.7`（`versionCode=20307`）**：安全与稳定性加固——亮屏快充 / FAILSAFE / 高温与旁路闸门收口，ZRAM / 看门狗 / DTBO 大端解析与卸载防误拆修复，低电量防省电与触控 / CSV 兼容改进；CI 白名单打包与双仓文档对齐；本版本含 APK 壳更新（壳版本 20306），建议同步更新 APK。
- **`V2.3.6`（`versionCode=20306`）**：新增首次安装检测摘要与首次打开 WebUI / APK 的设置向导（分页、15 秒倒计时、可跳过）；模块包内置 APK 壳，向导里可一键安装/更新；APK 壳版本独立（`apk/shell.prop`），模块更新不再触发 APK 更新提示。
- **`V2.3.5`（`versionCode=20305`）**：修复 APK 更新后临时文件残留（安装 APK 会结束应用进程，清理改为与安装同一条 root 命令）。
- **`V2.3.4`（`versionCode=20304`）**：更新校验加严（强制 SHA-256、域名白名单、临时文件清理）；下载进度与取消、更新说明正文预览、APK 更新提示；模块包瘦身（移除无关文件、压缩 banner）；APK 随机哨兵与 webroot 版本缓存。
- **`V2.3.3`（`versionCode=20303`）**：相对 V2.3.0 汇总——状态页卡片/磁贴点击直达设置（居中显示并闪烁提示）、诊断页运行模式与「导出快照」、看门狗熔断、解容健康度建议、发布前 CI 校验；修复充电详情等弹层返回键直接退出模块的问题。
- **`V2.3.0`（`versionCode=20300`）**：设置页界面优化——当前版本归位信息列表，检查更新独立成区（留白、分隔线、状态与按钮左右排布），双风格一致。
- **`V2.2.5`（`versionCode=20205`）**：相对 V2.2.1 新增在线更新（管理器 `updateJson` 提示 + WebUI / APK 设置页「检查更新」与一键下载安装，下载走 root shell 后台 curl 并校验 SHA-256）；设置页精简，检查更新并入关于卡片，版本显示统一。
- **`V2.2.1`（`versionCode=20201`）**：相对 V2.1.1：KO 跟进上游 v2.2.0、加载闸门改 GKI KMI 匹配、防超级省电双模式、解容默认行为调整、媒体音量新预设；文档优化（README 精简、FAQ 重新归类、版本说明置顶）。
- **`V2.1.1`（`versionCode=20101`）**：配置键 `PPS_55W_ENABLE` 改名 `PPS_5A_ENABLE`（自动迁移）；新增可选 APK 外壳（`com.menghua.ace5pro`）。
- **`V2.1.0`（`versionCode=20100`）**：亮屏快充、解容双电压独立可调、触控按应用切换、应用选择器。
- **`V2.0.0`（`versionCode=20000`）**：四页 WebUI、双风格、实时功率曲线、媒体音量、ZRAM、防超级省电。
- **`V1.1.0`（`versionCode=10100`）**：MHT 品牌与触控整合。
- **`V1.0.0`（`versionCode=10000`）**：首个发布版。

完整历史见 [CHANGELOG.md](CHANGELOG.md) 与 git log。

## 功能一览

| 分类 | 功能 | 说明 |
|---|---|---|
| ⚡ 充电 | 闭环恒压充电 | `SETPOINT` 4300–4585 mV，PID 三参可调 |
| | 解锁 5A PPS 快充 | 原机 3A / 约 33W → 5A / 约 55W；**需修改版 dtbo** |
| | 公版 UFCS 7A | third 路径 7000mA 起（阈值 7500mA）；**需修改版 dtbo** |
| | 亮屏快充 | 接管 `WIRED_FCC`，亮屏 / 息屏上限可调，默认关闭 |
| | 闭环温控 | 目标 `THERMAL_TARGET` 30–50°C，默认 50°C |
| | 高温交还原厂 | 到 `ENGAGE_MAX_TEMP` 交还，回落到 `ENGAGE_RESUME_TEMP` 恢复 |
| | 过压三重保护 | `VOL_MAX` → `HARD_RED` → `FAILSAFE` 锁存 |
| | 协议独立开关 | UFCS / VOOC / PPS 可单独关闭（不可全关） |
| 🔋 电源 | 解容 | 默认只改软件关机电压（2800mV）；电量计截止电压为高级选项 |
| | 防超级省电 | native 原生策略 / dumpsys 电量伪装，默认关闭 |
| 👆 触控 | 采样率 | 120 / 240 / 360Hz 快捷 + 60–1000Hz 自定义 |
| | 按应用切换 | 全局档 + 应用规则，规则可增删改 |
| 🔊 音频 | 媒体音量 | 原厂 / 适中（30）/ 均衡（50）/ 自定义 5–100 阶 |
| 🧠 内存 | ZRAM | 算法自动检测，容量 256–32768 MB |
| 🎨 界面 | WebUI | 四页导航，MIUIX / Material 3 双风格，亮暗独立 |
| 📱 外壳 | APK | 可选桌面入口，纯体验优化，不装不影响功能 |

## 环境与适配

兼容性矩阵（PKR110 / 一加 Ace 5 Pro）：

| ColorOS | 内核 KMI | Root 方案 | 运行形态 | 说明 |
|---|---|---|---|---|
| 15 / 16 / 17 | `6.6-android15-8-4k` | KernelSU 或 Magisk | KO 全功能 | 自动加载内置 KO，启用满充票拦截、阶梯末档改写、WARM 放宽、PDO 自愈 |
| 15 / 16 / 17 | 同 KMI 的 6.6.x 小版本 OTA | KernelSU 或 Magisk | KO 全功能 | 按 KMI 匹配，小版本变化无需换 KO；探针异常时自动降级 |
| 15 / 16 / 17 | 同 KMI，但 `puc_stat` 探针异常（`kprobe_ok=0` / `poisoned=1`） | KernelSU 或 Magisk | 用户态降级 | 钩子关闭，按用户态包络控流；诊断页「运行模式」显示降级原因 |
| 其他 KMI（如 6.12 / android16） | 任意 | KernelSU 或 Magisk | 用户态降级 | 不加载 KO，PPS 4480mV / 3A、UFCS ≤4500mV、温控 43°C，充电照常 |
| 任意 | 任意 | 临时 root | 不支持 | 依赖模块加载，重启失效 |

模块版本与功能：

| 功能 | 起始版本 | 说明 |
|---|---|---|
| 在线更新（管理器 `updateJson` + WebUI / APK「检查更新」） | V2.2.2（下载修复见 V2.2.5） | 下载走 root shell 后台 `curl`（无 curl 时回退 `busybox wget`）并校验 SHA-256 |
| 设置页精简（检查更新并入关于卡片） | V2.3.0 | 双风格一致 |
| 状态页卡片直达设置 | V2.3.2 | 点击磁贴 / 卡片切页并居中显示目标卡片 |
| 诊断页运行模式、诊断快照导出 | V2.3.2 | 运行模式区分 KO / 用户态降级 / FAILSAFE / 看门狗熔断 |
| 看门狗熔断（连续异常退出回退原厂） | V2.3.2 | 10 分钟内 3 次异常退出 → 回退并冷却 300 秒 |
| 解容按健康度给出建议 | V2.3.2 | 仅提示，不写配置 |
| 弹层返回键（先关弹层再退出） | V2.3.3 | 充电详情 / 电池详情 / 会话选择 / 确认弹窗 |
| 更新校验加严 / 进度取消 / 说明预览 / APK 提示 | V2.3.4 | 强制 SHA-256、域名白名单、临时文件清理 |
| APK 更新临时文件清理 | V2.3.5 | 安装与清理放在同一条 root 命令 |
| 首次安装检测摘要与设置向导 / 模块内置 APK / 壳版本独立 | V2.3.6 | 首次打开 WebUI / APK 引导设置（15 秒倒计时、可跳过）；模块包内置 APK 壳并支持向导一键安装；壳版本由 `apk/shell.prop` 独立维护 |
| 安全防砖修复 / 稳定性加固 / CI 白名单与双仓文档对齐 | V2.3.7 | 亮屏快充与 FAILSAFE 闸门收口、ZRAM / 看门狗 / DTBO 解析修复、低电量与触控 / CSV 兼容改进；含 APK 壳更新（壳版本 20306） |
| 限流归因 / OTA 自检联动 | V2.4.0 | 状态页显示当前限流原因与来源；开机缓存 DTBO 能力，OTA 后自检并联动 DTBO 工具箱；APK 壳无变更（20306） |

DTBO 相关：

| 条件 | 影响 |
|---|---|
| 已刷修改版 dtbo（DTBO 工具箱生成） | 解锁 5A PPS、公版 UFCS 7A、屏幕刷新率 OC |
| 未刷 dtbo | PPS 停原机 3A；其余功能正常 |
| 官方 100W 私有 UFCS | 原厂 9100mA，不依赖 dtbo |

> 已知雷区：ColorOS 小版本或内核节点路径变更后，KO 可能加载失败或探针不命中，此时会自动降级（诊断页「运行模式」显示用户态降级）；不要直接刷来源不明的 dtbo 镜像。

> 仅适配一加 Ace 5 Pro（PKR110），其他机型未测试，风险自担。

## 仓库与职责

| 仓库 | 职责 |
|---|---|
| `ace5pro-menghua-tool`（本仓库） | 模块本体：KO、脚本、WebUI、APK 外壳、Release 与更新日志 |
| [`ace5pro-dtbo-tweaker`](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker) | 修改 dtbo：5A PPS / 公版 UFCS 7A 阈值与阶梯、刷新率 OC |
| 归档目录（本地，不入库） | 历史版本的 ZIP / APK 与 CI 产物备份 |

版本对应：模块版本号见 `module.prop`；APK 壳版本见 `apk/shell.prop`（独立于模块版本，只有壳代码变化时才递增）；每个 Release 的资产名带模块版本号；`update.json` 始终指向最新发布版本，其中 `apkVersionCode` 取壳版本，因此壳未变时不会提示 APK 更新。

## 配对项目：ace5pro-dtbo-tweaker

想解锁 5A PPS、公版 UFCS 7A 或屏幕刷新率 OC，需配合
[`ace5pro-dtbo-tweaker`](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker)。
该工具修改 DTBO 后会重建 FDT 并把 vbmeta 重摆到 4096 对齐位置，当前 PKR110 固件下无需禁用 AVB。

> **【红线警示】刷入修改版 DTBO 后严禁回锁 Bootloader**：修改后的 DTBO 会改变 AVB hash，回锁会因校验失败直接变砖。需要恢复原厂请先刷回官方 DTBO / 系统包，再考虑回锁。

- **官方 100W 私有 UFCS**（`ufcs_charge_oplus_strategy`）：原厂 9100mA / 阈值 10500mA，约 11V/9.1A，**不需要改 dtbo**。
- **公版 / 第三方 UFCS**（`ufcs_charge_third_strategy`）：原厂阈值 5400mA、阶梯 3000mA 起，工具箱改为阈值 7500mA、阶梯 7000mA 起。
- 两条路径独立，工具箱只改 third，不碰 oplus，不影响官方 100W。
- 不建议直接刷来源不明的 dtbo 镜像；建议用工具箱从本机或 OTA 包提取后生成，并先备份原镜像。

## 安装与升级

1. 在 KernelSU / Magisk 中刷入 `ace5pro-menghua-tool-V2.4.0.zip` 并重启；也可以在 WebUI / APK 设置页点「检查更新」一键安装。
2. 覆盖升级会保留 `menghua_ace5pro.conf` 与 `logs/`；安装脚本会迁移旧模块配置并合并旧触控模块。
3. 解锁 5A PPS / 公版 UFCS 7A 需先刷修改版 dtbo。
4. 刷完可检查：`uname -r`、`cat /sys/module/cvchg/parameters/puc_stat`、`logs/menghua_ace5pro.log`。

> 在线更新依赖设备上的 `curl` 或 `busybox wget`（KernelSU 自带 busybox；Magisk 的 busybox 在 `/data/adb/magisk/busybox`）。`update.json` 里的 SHA-256 与下载地址来自同一份文件，可防传输 / CDN 篡改，但不能防仓库账号被攻破；介意的话请只信任官方 Release 并自行核对 SHA-256。

## 常用配置

完整配置项见 `menghua_ace5pro.conf` 内注释；WebUI 修改后 1–2 秒热重载（协议开关需重新拔插）。

| 键名 | 默认 | 说明 |
|---|---|---|
| `PPS_5A_ENABLE` | `1` | 开启 5A PPS（需 dtbo）；`0` 封顶 3000mA |
| `PPS_CAP_MAX` | `5000` | PPS 请求上限 |
| `CAP_MAX` | `13700` | 全局电流上限 |
| `SETPOINT` / `PPS_SETPOINT` | `4560` / `4550` | 恒压目标（单芯 mV） |
| `THERMAL_TARGET` | `500` | 温控目标 50.0°C |
| `ENGAGE_MAX_TEMP` / `ENGAGE_RESUME_TEMP` | `500` / `480` | 高温交还 / 恢复门限 |
| `PPS_5A_ENABLE` 之外的温度档 | — | `<41°C` 5000mA、`41–42.9°C` 3000mA、`>=43°C` 2000mA |
| `BRIGHT_SCREEN_CAP_ENABLE` | `0` | 亮屏快充开关 |
| `BRIGHT_SCREEN_CAP_MAX` / `SCREEN_OFF_CAP_MAX` | `8000` / `13700` | 亮屏 / 息屏上限 |
| `SHUTDOWN_ENABLE` | `1` | 解容开关 |
| `GAUGE_SHUTDOWN_VOLTAGE` | `2800` | 软件关机电压（2600–3100） |
| `SHUTDOWN_TERM_ENABLE` | `0` | 高级：同时改电量计截止电压 |
| `GAUGE_TERM_VOLTAGE` | `2800` | 电量计截止电压（需上一项为 1） |
| `LOW_BATT_HOLD_ENABLE` / `_MODE` | `0` / `native` | 防超级省电开关 / 方式 |
| `TOUCH_ENABLE` / `TOUCH_RATE` | `1` / `360` | 触控开关 / 基础采样率 |
| `MEDIA_VOLUME_STEPS` | `30` | 媒体音量档数（0=原厂） |
| `ZRAM_ENABLE` | `0` | ZRAM 接管开关 |

## 核心行为（简版）

- **协议**：UFCS 目标 4560mV、PPS 目标 4550mV；SVOOC / PD 默认让渡原厂；旁路供电（PLC）开启时自动让渡并关闭钩子。
- **温控**：闭环 PI 控温，目标 50°C；到 `ENGAGE_MAX_TEMP` 完整交还原厂并清空投票，回落到 `ENGAGE_RESUME_TEMP` 再接管。
- **CV**：SOC ≥ `SOC_CV_ONLY`（85%）或端压 ≥ `VBAT_CV_ONLY`（4560mV）进入只降不升。
- **过压**：`FAILSAFE` 触发降流并锁存 `CHG_DISABLE`，回落到 `FAILSAFE_RECOVER_MV` 或拔线解锁。
- **看门狗**：控制器 10 分钟内连续 3 次异常退出（非 0 / 非 42）时自动清空强控、回退原厂并冷却 300 秒，诊断页「运行模式」显示「看门狗熔断」。
- **降级**：KO 不可用时关闭全部钩子，PPS 4480mV / 3A、UFCS ≤4500mV、温控 43°C，不改配置文件。
- **解容**：默认只强制 `GAUGE/TARGET_SHUTDOWN_VOLTAGE`；`SHUTDOWN_TERM_ENABLE=1` 才同时强制 `TERM`。
- **防超级省电**：`native` 通过 `oplusdevicepolicy` 关闭超级省电并备份/恢复策略 XML；`dumpsys` 仅在 ≤2% 时伪装电量。

## 内核模块（KO）

- KO 来自上游 `aapplle/op13-cvchg` v2.2.0 的 `6.6-android15-8-4k.ko`（KMI `6.6-android15-8-4k`）。
- 加载闸门：`menghua_kmi_key` 解析 `uname -r` 得到 KMI，匹配才加载；加载后 `puc_stat` 需 `kprobe_ok=1` 且 `poisoned=0`。
- 四个钩子：`full_hook`（满充票）、`ladder_hook`（阶梯末档）、`warm_hook`（WARM 44→50°C）、`pdo_hook`（UFCS PDO 就绪位自愈）。
- 任一校验失败即 fail-closed 降级；停服、高温、拔线、卸载时原子还原。

## 其他功能

- **触控**：4 个 XML 开机 bind mount（失败回退 overlayfs）；每 2 秒写采样率；按应用规则切换。
- **媒体音量**：写 `system.prop` 的 `ro.config.media_vol_steps = 档数 − 1`，需重启生效；`0` 不生成。
- **ZRAM**：开机一次性应用；算法从本机 `comp_algorithm` 实时读取；卸载恢复默认。
- **防超级省电**：默认关闭；WebUI 有「备份 / 恢复原厂」；卸载时恢复原厂策略。
- **APK 外壳**：可选；启动时复制 `webroot/` 并注入 `window.ksu` 等价实现；需在管理器给「梦华工具箱」授权 root。壳版本独立（`apk/shell.prop`），模块更新不会触发 APK 更新提示。
- **WebUI**：状态 / 配置 / 诊断 / 设置四页；实时功率曲线、电池卡片、双风格、自定义强调色。
- **诊断**：诊断页显示运行模式（内核钩子 / 用户态降级 / FAILSAFE 锁存 / 看门狗熔断）与保护触发次数；「导出快照」把版本、KMI、配置、节点状态与最近日志打包到 Download。

## ❓ 常见问题（FAQ）

> 以下问题整理自酷安评论区、群聊和近期实机反馈，按主题归类。当前公开版 `V2.4.0`（`versionCode=20400`）。

| 问题 | 简答 |
|---|---|
| 适配其他机型 / 系统版本吗？ | 仅一加 Ace 5 Pro（`PKR110`）适配调参；ColorOS 15–17 可试。KO 按 GKI KMI `6.6-android15-8-4k` 自动匹配，不匹配时自动降级纯用户态，充电不受影响 |
| 越狱 root / 临时 root 能用吗？ | 依赖 KernelSU / Magisk 模块加载；临时 root 重启即失效，越狱 root 未测试 |
| 为什么 KSU 里搜不到 / 没有在线更新？ | 已提交 KernelSU 模块仓库，需人工审核通过后才会出现在在线列表；最新版以 GitHub Releases 为准 |
| 会和 byby 的电池 / 充电模块冲突吗？ | 会，都改充电 votable / 温控，二选一 |
| 会和上游 `op13-cvchg` 模块冲突吗？ | 会。两者内核模块内部名同为 `cvchg`（`/sys/module/cvchg`），不要同时刷入或加载；安装脚本会迁移旧 `cvchg` 模块，`service.sh` 若检测到 `/data/adb/modules/cvchg` 并存会在日志里告警 |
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
| 怎么升级到新版本？ | WebUI / APK 设置页「检查更新」→「下载并安装」，或管理器里检测更新；也可手动刷入对应 zip 并重启。同 KMI 自动加载，其他 KMI 自动降级 |
| 防超级省电 native 和 dumpsys 有什么区别？ | native 改系统策略（自动备份 / 恢复原厂 XML）；dumpsys 只在 ≤2% 时伪装电量。默认关闭 |
| 日志在哪，怎么反馈？ | `/data/adb/modules/menghua_ace5pro/logs/menghua_ace5pro.log` 和同目录 CSV；另附 `cat /sys/module/cvchg/parameters/puc_stat`、`dmesg | grep -i cvchg` |
