<div align="center">

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/repo-hero-zh-dark.svg" />
    <img src="docs/images/repo-hero-zh-light.svg" width="100%" alt="梦华萤律 · Menghua Tempo" />
  </picture>
</p>

<p><b><a href="README.md">English</a> · 简体中文</b></p>

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/wing-inline-dark.svg" />
    <img src="docs/images/wing-inline-light.svg" width="18" height="14" alt="" />
  </picture>
  <b>欧加系（一加 / OPPO / 真我）充电管理与系统调校模块｜一加 Ace 5 Pro（PKR110）深度定制</b>
</p>

<p>一眼看清手机为什么限流，按需设定停充电量与夜间慢充，一站式管理 5-KMI 内核恒压快充、免改 DTBO 55W PPS、硅碳电池真健康透视、实时选票归因、触控采样率、高刷恢复与内存压缩。<br />日常使用只需安装「<b>梦华萤律</b>」模块；若想要桌面 <code>2×2</code> 零耗电小组件、长按图标快捷切档、「萤律充电」下拉磁贴、插电进度通知与拔线小结，可在 WebUI「设置」中一键安装或卸载配套「<b>萤律</b>」App。</p>

<!-- 第一排：动态实时徽章 -->
<p>
  <a href="https://github.com/Menghua-ovo/menghua-tempo/releases/latest"><img src="https://img.shields.io/github/v/release/Menghua-ovo/menghua-tempo?style=flat-square&logo=github&label=Release&color=0f9d8a&cacheSeconds=300" alt="Latest Release" /></a>
  <a href="https://github.com/Menghua-ovo/menghua-tempo/releases"><img src="https://img.shields.io/github/downloads/Menghua-ovo/menghua-tempo/total?style=flat-square&logo=github&label=Downloads&color=2ea44f&cacheSeconds=300" alt="Total Downloads" /></a>
  <a href="https://github.com/Menghua-ovo/menghua-tempo/stargazers"><img src="https://img.shields.io/github/stars/Menghua-ovo/menghua-tempo?style=flat-square&logo=github&label=Stars&color=e3b341&cacheSeconds=300" alt="GitHub Stars" /></a>
  <a href="https://github.com/Menghua-ovo/menghua-tempo/actions/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/Menghua-ovo/menghua-tempo/release.yml?style=flat-square&logo=githubactions&logoColor=white&label=CI&cacheSeconds=300" alt="Workflow Status" /></a>
  <a href="https://github.com/Menghua-ovo/menghua-tempo/blob/main/LICENSE"><img src="https://img.shields.io/github/license/Menghua-ovo/menghua-tempo?style=flat-square&label=License&color=6e7681&cacheSeconds=300" alt="License" /></a>
</p>

<!-- 第二排：适配环境静态徽章 -->
<p>
  <img src="https://img.shields.io/badge/OPLUS-OnePlus%20%2F%20OPPO%20%2F%20Realme-0f9d8a?style=flat-square&logo=oneplus&logoColor=white" alt="OPLUS Devices" />
  <img src="https://img.shields.io/badge/Deep%20Tuned-Ace%205%20Pro%20(PKR110)-eb0028?style=flat-square" alt="Ace 5 Pro Deep Tuned" />
  <img src="https://img.shields.io/badge/Kernel-GKI%206.1%E2%80%936.18%20(5--KMI)-FCC624?style=flat-square&logo=linux&logoColor=black" alt="GKI 6.1-6.18" />
  <img src="https://img.shields.io/badge/Root-KernelSU%20%2F%20APatch%20%2F%20Magisk-4c8bf5?style=flat-square" alt="Root" />
</p>

<!-- 第三排：社区交流 -->
<p>
  <a href="https://qm.qq.com/q/8QIkbbEARG"><img src="https://img.shields.io/badge/Project%20MHT%20QQ%E7%BE%A4-1139289736-12B7F5?style=flat-square&logo=qq&logoColor=white" alt="QQ 群：Project MHT（1139289736）" /></a>
</p>

<!-- 页内快速导航 -->
<p>
  <a href="#第一次使用下载哪个">下载指引</a> ·
  <a href="#界面预览">界面预览</a> ·
  <a href="#机型支持分级与内核矩阵">机型与内核</a> ·
  <a href="#安装与首次设置">安装与默认项</a> ·
  <a href="#我还需要其他项目吗">生态按需选</a> ·
  <a href="#核心功能">核心功能</a> ·
  <a href="#5a-pps-路线对比仅-ace-5-pro">5A PPS 对比</a> ·
  <a href="#常见问题">常见问题</a> ·
  <a href="https://github.com/Menghua-ovo/menghua-tempo/releases/latest">下载正式版</a>
</p>

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/wing-divider-dark.svg" />
    <img src="docs/images/wing-divider-light.svg" width="100%" alt="" />
  </picture>
</p>

</div>

> [!NOTE]
> **品牌升级与无损搬家说明**：原「梦华 Ace 5 Pro 工具箱」（`id=menghua_ace5pro`）自 **`V3.5.0`** 起正式全面升级为 **「梦华萤律 · Menghua Tempo」**（`id=menghua_tempo`），配套桌面应用升级为 **「萤律」**（`com.menghua.tempo`，`V2.5.5`）。老用户无需手动卸载旧版，直接刷入新版 `menghua-tempo-<版本>.zip` 重启即可**自动无损继承原有配置、应用规则、历史充电记录与自定义壁纸，并自动清理旧模块目录与旧桌面壳**。

## 第一次使用，下载哪个？

| 发布附件 | 用途与安装方式 |
| :--- | :--- |
| **`menghua-tempo-<版本>.zip`** | **主模块「梦华萤律」（必装）**。在 [Releases](https://github.com/Menghua-ovo/menghua-tempo/releases/latest) 附件中下载，交由 KernelSU / APatch / Magisk 安装并重启（压缩包内已内置配套 APK，可在首次向导或 WebUI「设置 → 『萤律』App 桌面入口」中随时一键安装、升级或卸载）。 |
| **`menghua-tempo-<版本>.apk`** | **桌面应用「萤律」（可选）**。提供桌面 `2×2` 零耗电状态小组件、长按图标快捷切档、「萤律充电」下拉磁贴、插电双按钮进度通知、拔线快充小结、诊断包系统直传与应用彩色图标。**单装 APK 无法代替主模块**。 |
| `Source code (zip / tar.gz)` | GitHub 自动生成的开发者源码包，**不是模块刷机包**，请勿刷入。 |

> [!WARNING]
> **互斥与刷机安全红线**：
> 1. **充电模块二选一**：请勿与上游 `op13-cvchg`（内核模块内部名同为 `cvchg`）、byby 等电池/充电接管模块或早期 `ace5pro-pps5a-ko` 研究模块同时启用。
> 2. **DTBO 回锁红线**：本模块**不修改任何系统分区**（纯运行时生效，卸载即还原）；若一加 Ace 5 Pro 用户额外使用了配套 **萤律 DTBO** 刷写修改版 `dtbo` 分区，**刷入修改版 DTBO 后严禁回锁 Bootloader**（AVB 校验失败会直接变砖），回锁前必须先刷回官方原厂 DTBO / 系统包。

## 界面预览

<p align="center">
  <img src="docs/images/webui-overview.jpg" width="31%" alt="状态首页：动态流光电量环、实时功率曲线与六宫格功能总览" />
  <img src="docs/images/webui-charging.jpg" width="31%" alt="充电主页：充电接管总开关、四档场景预设与快捷操作" />
  <img src="docs/images/webui-features.jpg" width="31%" alt="功能主页：内置 LZ4KDS、高刷恢复、触控采样率与解容" />
</p>
<p align="center"><sub><b>状态首页</b> · <b>充电主页</b> · <b>功能主页</b>（出厂默认启用「萤律青」双态渐变主题，支持白底描边 / 沉浸融合小卡、简洁 / 专家双密度、全站秒搜与 75%–125% 界面缩放）</sub></p>

<p align="center">
  <img src="docs/images/webui-diag.jpg" width="31%" alt="诊断页：充电会话曲线、多协议握手阻抗与内核钩子" />
  <img src="docs/images/webui-settings.jpg" width="31%" alt="设置页：外观与主题、萤律桌面入口、检查更新与生态联动" />
  <img src="docs/images/webui-theme.jpg" width="31%" alt="外观与主题中心：六宫格分类、实时手机预览与 MIUIX / Material 3" />
</p>
<p align="center"><sub><b>诊断与会话曲线</b> · <b>设置与关于</b> · <b>外观与主题六宫格</b></sub></p>

<p align="center">
  <img src="docs/images/webui-wallpaper.jpg" width="31%" alt="自定义全局壁纸磨砂沉浸效果" />
  <img src="docs/images/webui-battery.jpg" width="31%" alt="独立电池全部数据二级页：去虚标真健康反推、Qmax 与库仑积分" />
  <img src="docs/images/webui-zram.jpg" width="31%" alt="ZRAM 与内置 LZ4KDS 内核侧载：5.06x 压缩比与去重省内存透视" />
</p>
<p align="center"><sub><b>自定义壁纸磨砂沉浸</b> · <b>电池全部数据（真健康透视）</b> · <b>ZRAM 与内置 LZ4KDS</b></sub></p>

<p align="center">
  <img src="docs/images/webui-voters.jpg" width="31%" alt="实时 Votable 选票透视抽屉：5A PPS 接管与强制覆盖结论先行" />
  <img src="docs/images/webui-conflicts.jpg" width="31%" alt="冲突模块一键体检与二选一裁决" />
  <img src="docs/images/webui-shell.jpg" width="31%" alt="「萤律」App 桌面入口与集成：一键装卸、2×2 小组件、磁贴绑定与插电/拔线通知" />
</p>
<p align="center"><sub><b>实时 Votable 选票透视（5A PPS 接管）</b> · <b>冲突模块一键体检与裁决</b> · <b>「萤律」桌面入口与通知集成</b></sub></p>

## 机型支持分级与内核矩阵

梦华萤律采用 **「一加 Ace 5 Pro 旗舰深度定制 + 欧加系 `oplus_chg` 通用自动标定」** 双层架构，并对硬件绑定型驱动实施严格的设备与内核 CRC 硬门禁：

| 支持层级 | 覆盖设备范围 | 充电控流与内核钩子 | 系统增强与独立功能 |
| :--- | :--- | :--- | :--- |
| **🎯 旗舰深度定制** | **一加 Ace 5 Pro（`PKR110`）**<br />ColorOS 15–17 | 满血深度调校：UFCS / PPS / SuperVOOC 闭环恒压与温控、免改 DTBO 55W PPS（Hook G 实测 44.4W）、**萤律 DTBO** 7A UFCS / 5A PPS 阶梯协同、固定 9V PD 提速、硅碳真健康反推与 20 节点选票透视 | **全功能解锁**：**专属内置双变体 `LZ4KDS + SDDC` ZRAM 驱动侧载**（C15 / C16 / `16.0.10.500` 混合 ABI / C17 按 CRC 自动路由 + 跨大版本 OTA 开机自愈）、专属 `24811` 防断触 TP XML 挂载、触控采样率、亮屏高刷恢复（含外部守护让渡与指纹 LHBM 避让）、媒体音量、电池解容、1% 防超级省电 |
| **🌐 欧加通用适配** | **一加 / OPPO / 真我 `oplus_chg` 机型**<br />ColorOS / RealmeUI（Android 14–17，含一加 12/13/13T/15、Ace 3/3 Pro/5/6、Find X7/X8/X9、GT5 Pro/GT6/GT7 Pro/Neo7 等 54+ 机型） | 运行时基于本机 `sysfs + Device Tree` 零静态表自动标定单/双电芯拓扑、满充电压、最大电流与温控节点；匹配 5-KMI 即自动启用 `cvchg.ko` 七钩子（含免改 DTBO 5A PPS 动态探测） | **通用功能直接放开**：`touchHidlTest` 全局/按应用触控采样率、媒体音量阶数、`SurfaceFlinger` 动态高刷恢复、1% 防超级省电、原厂内核 ZRAM 容量与算法、设备树探测型电池解容 / 真健康透视 / 9V PD 提速。<br />🔒 *安全硬锁：内置 `LZ4KDS` `.ko` 侧载与 `24811` 静态 TP XML 物理锁定 `PKR110`，外机自动隐藏/跳过，零跨机风险* |

### 内置 5-KMI 内核模块（`cvchg.ko` · `ko_abi=10`）矩阵

| 支持级别 | GKI KMI 标识 | 典型 Android / 内核代数 | 运行表现 |
| :--- | :--- | :--- | :--- |
| **Production（主力稳定）** | `6.6-android15-8-4k`<br />`6.12-android16-6-4k`<br />`6.12-android16-5-4k` | Android 15–17（Linux 6.6 / 6.12） | 自动匹配加载 `bin/ko/<kmi>.ko`，启用满充票抑制、阶梯末档改写、49.5°C WARM 放宽、PDO 自愈、SVOOC 协同、保护板温探针与 Hook G 免改 DTBO 5A PPS |
| **Experimental（实验兼容）** | `6.1-android14-11-4k`<br />`6.18-android17-5-4k` | Android 14（Linux 6.1）/ Android 17（Linux 6.18） | 通过 KMI 与 `/proc/version` 双重核验及双金丝雀巡检后启用；探针不匹配时自动回退用户态 |
| **其他 / 非标自编内核** | 其他 KMI 或关闭 `CHARGE_ENABLE` | 任意 arm64 4K 环境 | **自动 Fail-Closed 降级纯用户态**（或交还原厂），充电照常进行，WebUI 诊断页明确展示原因且不刷误报警告 |

## 安装与首次设置

1. 在 KernelSU / APatch / Magisk 中刷入 `menghua-tempo-<版本>.zip` 并重启，打开模块 WebUI。首次进入可跟随 **5 步环境自检与设置引导**（9 维硬件/内核/健康自检、起步充电场景、系统增强与外观主题实时预览）快速上手；需要桌面入口时，可在引导向导、「设置 → 『萤律』App 桌面入口」或管理器模块卡片「操作」按钮一键安装「萤律」App（首次授予 Root 权限时应用名为 **「萤律」**）。
2. 打开 **「状态」** 页即可查看实时功率、电芯温度、四态动态流光电量环与当前限流原因（点击「查看选票」可直看内核 Votable 胜出选票结论；点击电量环或电池核心卡可进入独立 **「电池全部数据」** 二级页查看未补偿真健康度与双电芯压差）。
3. 在 **「充电」** 页按需选择 4 档场景预设、自定义停充电量（70–95%）、跨午夜夜间慢充或前台应用联动策略；顶部的 **「充电接管总开关」** 关闭后立即卸载 `cvchg.ko` 并 100% 屏蔽充电相关告警，不影响触控、ZRAM、高刷等独立功能。
4. 顶部搜索按钮支持**全站设置项秒搜直达**（输入中文关键词或拼音如“停充”“壁纸”“ZRAM”“PD”“缩放”即可直接定位并高亮目标控件）。

### 安装后会改哪些设置？

以下为首次全新安装的源码默认配置。旧版覆盖升级、安装期外部冲突自动避让以及首次向导选择均会保留或调整实际值，请以 WebUI 本机回读为准：

| 功能域 | 首次默认状态 | 说明 |
| :--- | :--- | :--- |
| **充电接管与亮屏快充** | **默认开启** | 亮屏上限默认 `8000 mA`，免改 DTBO 5A PPS（Hook G）默认自动适配；实际功率由手机、线材与充电器共同决定 |
| **固定 9V PD 提速 / 停充 / 夜间慢充** | **默认关闭** | 按需在「充电」页开启，不改变日常默认拔插习惯 |
| **电池解容** | **默认开启（仅软件关机电压 `2800 mV`）** | 含 `50 mV` 低压防掉电保护与 `uvctl` 自动让渡；单独修改电量计截止电压（TERM）默认关闭 |
| **触控采样率与媒体音量** | **触控 `360 Hz` / 音量 `30 阶`** | 检测到系统存在其他触控或音量模块时，安装期自动避让关闭本模块对应项 |
| **ZRAM 内存压缩 / 高刷恢复 / 防超级省电** | **默认关闭（不接管）** | 按需在「功能」页开启；Ace 5 Pro 开启 ZRAM 并选 `lz4kds` 时自动完成 KSU `preinit` 侧载 |

## 我还需要其他项目吗？

- **日常充电管理与系统调校**：**只装本模块 `梦华萤律` 即可**。只想免改分区体验 5A PPS 时，无需刷写任何 DTBO。
- **只想单独用 Ace 5 Pro 的 LZ4KDS 内存压缩（不装整套工具箱）**：可单独选择 [Ace 5 Pro LZ4KDS ZRAM](https://github.com/Menghua-ovo/ace5pro-lz4kds-zram)（`v1.1.2`，仅限一加 Ace 5 Pro `PKR110` + 支持原生 `preinit` 的 KernelSU，**与本模块内置 `lz4kds` 单开关二选一**，同时存在时本模块自动让渡不双加载）。
- **需要解锁 Ace 5 Pro 额外硬件上限（公版 UFCS 7A / 标准 ≤144Hz 或超限 AD296 真物理 218Hz 刷新率超频）**：属进阶可选操作，日常使用非必装。仅一加 Ace 5 Pro（`PKR110`）用户可搭配离线分区工具 [**萤律 DTBO**（`ace5pro-dtbo-tweaker`）](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker) 使用（操作前务必阅读其备份与严禁回锁 BL 红线）；本模块的「亮屏恢复超频刷新率」负责防息屏回落 120 Hz，不负责往分区写入新刷新率档位。

### 外部模块冲突自动避让与旧版迁移

- **外部模块冲突治理（绝不静默删改对方文件）**：安装与运行期只读扫描充电、ZRAM、解容、触控、音量等六大功能域；检测到重叠模块时自动避让本模块对应项，可在「诊断 → 冲突模块一键体检」中直观二选一裁决（保留对方 / 标记卸载对方并启用本功能）。
- **原「梦华 Ace 5 Pro 工具箱」（`menghua_ace5pro`）**：无需卸载，直接刷入新版 `menghua-tempo-<版本>.zip` 重启即可自动无损继承全部配置与壁纸，并自动移除旧壳。
- **[早期独立触控模块](https://github.com/Menghua-ovo/Ace5Pro-Touch-Module)**：功能已完整并入梦华萤律，移除旧模块重启后在「功能 → 触控采样率」配置即可。
- **[5A PPS 早期研究归档](https://github.com/Menghua-ovo/ace5pro-pps5a-ko)**：仅作机理留档，请移除旧实验模块后直接使用梦华萤律内置 Hook G。
- **[早期仅充电 DTBO 工具](https://github.com/Menghua-ovo/ace5pro-dtbo-charging-tweaker)**：已由新版 [**萤律 DTBO**](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker) 全面接替。

## 核心功能

| 分类 | 功能 | 说明 | 默认 / 适用范围 |
| :--- | :--- | :--- | :--- |
| 🦀 核心 | Rust 静态主控 + 5-KMI 内核 | `menghua_core` 纯 `std` 静态二进制（`aarch64-musl`，零外部 crate，`epoll` 待机零周期唤醒）搭配 5-KMI `cvchg.ko`（`ko_abi=10`）与欧加运行时设备树自动标定 | 内置 · 全系欧加 |
| ⚡ 充电 | 闭环恒压与 SuperVOOC 协同 | UFCS / PPS / SuperVOOC 三协议闭环恒压与速度型 PI 温控（目标 30.0–49.5°C，统一 49.5°C 高温交还原厂、≤48.0°C 滞回恢复，保留 51.0°C+ 硬件过温硬杀）与过压三重锁存保护 | 默认开启 · 全系欧加 |
| | 免改 DTBO 5A PPS（Hook G） | 原厂 3A DTBO 下运行期动态反解对齐电芯 OCP，卸载/释放即原子归位；Ace 5 Pro 实测峰值 **44.40 W / `ibat=5042 mA`** | 默认开启 · 已刷 5A DTBO 自动跳过 |
| | 固定档 PD (9V) 有线提速 | 仅握手 `PD(6)` 且 `VBUS ≥ 8000 mV` 时受控介入 `WIRED_ICL` / `WIRED_FCC`（含三分类原厂安全选票门控，零 `.ko` 钩子，5V 电脑口绝不误介入） | 默认关闭 · 按需开启 |
| | 亮屏快充 / 停充 / 夜间慢充 / 前台联动 | 亮屏（默认 8A）/ 息屏独立上限；70–95% 停充（PLC 旁路优先）+ 本次临时充满 100%；跨午夜夜间慢充；前台应用自动切档；本次协议互斥单选预设 | 亮屏快充默认开，其余按需 |
| 🔋 电池 | 硅碳电池真健康体检 & 选票透视 | 独立二级页「电池全部数据」：按需解析设备树 `deep_spec,term_coeff` 与生效截止电压反推**未补偿原始健康度 / 满充容量**（新增 **A/B/C 可信分级**与 **720px 电池体检长图一键原生分享**），并列展示双电芯压差、化学容量 `Qmax`、循环扣压 `FV_DEC` 与 CSV 积分趋势；支持 20 个 Votable 节点实时选票抽屉白话结论透视 | 纯只读零后台轮询 · 探测可用即展示 |
| | 电池解容与防超级省电 | 软件关机电压（默认 `2800 mV`，含 `50 mV` 低压防掉电事务守卫与 DDRC 联动）+ 可选电量计截止电压；1% 防超级省电双模式（`native` / `dumpsys`） | 解容默认开 · 防省电默认关 |
| 🖥️ 显示 | 亮屏/解锁恢复超频刷新率 | 动态解析 `SurfaceFlinger` 真实模式表，息屏重亮/解锁后按可配延迟（默认 `800 ms`）多级跳板恢复超频高刷；内置外部超频守护自动让渡（`skip:external_oc_daemon`）与屏下光学指纹 LHBM 激发窗口有界避让及补踢 | 默认关闭 · 全系欧加通用 |
| 👆 触控 | 全局与按应用触控采样率 | `touchHidlTest` 60–1000 Hz 采样率实时下发 + 按前台应用自动切换规则；Ace 5 Pro 额外支持 `24811` 防断触 XML Fail-Closed 挂载 | 默认 `360 Hz` · 全系欧加通用 |
| 🔊 音频 | 媒体音量精细阶数 | 原厂 / 适中（30 阶）/ 均衡（50 阶）/ 自定义 5–100 阶（写 `system.prop`，重启生效） | 默认 `30 阶` · 全系通用 |
| 🧠 内存 | 通用 ZRAM 与专属内置 `LZ4KDS` | 全系支持原厂内核 ZRAM 容量与算法切换；**一加 Ace 5 Pro（`PKR110`）专享单开关内置双变体 `LZ4KDS + SDDC` KSU `preinit` 驱动侧载**（C15 / C16 / `16.0.10.500` 混合 ABI / C17 按机内 CRC 自动选包 + **跨 ColorOS 大版本 OTA 陈旧变体开机自愈**，`sddc_stat` 去重省内存实时透视，外部独立模块活跃时 `rc=7` 自动让渡） | 默认关闭 · `LZ4KDS` 侧载锁死 `PKR110` |
| 🎨 界面 | 五页 + 21 二级页 WebUI 与六宫格主题中心 | Schema 注册表驱动五页分级导航 + 21 个推入式二级页（新增**统一应用规则工作台**、保存前 `旧值 → 新值` Diff 预览与冲突安全单步撤销、首页事件驱动**功率变化轨迹**时间线）；默认启用 **「萤律青」** 全站渐变主题与四态动态流光电量环；「外观与主题」六宫格整合 **颜色**、**背景**、**首页卡片**、**交互手势**（Android 14+ 预测性返回、边缘横移返回、跨轴翻页、`75%–125%` 全局界面缩放）、**界面细节**与 **主题方案**；配备全站秒搜、待处理中心与自定义首页 | 内置 |
| 📱 桌面 | 「萤律」APK（`V2.6.0`）六大原生能力 | WebUI 设置页一键装卸桌面入口；桌面 `2×2` `updatePeriodMillis=0` 零耗电状态小组件；桌面长按图标 `App Shortcuts`；下拉「萤律充电」防连点快捷磁贴；插电双动态按钮 + 停充进度条 + 简洁/详细双态常驻通知；拔线一行静音快充小战报；纯原生 `TempoShareProvider` 诊断包与电池体检长图 PNG 系统分享（`shareImageBase64`）及本机应用真实彩色图标 | 可选安装 · 模块包已内置 |
| 🩺 诊断 | 全端归属 / 多会话对比 / 预览式脱敏采证 | 8 大子系统**全端接管归属总表**、7 项**升级前资产自检**、本地存储留存预算与自动清理；充电曲线自动事件书签、80 字用户备注与 **2–3 份会话重叠电量叠加对比**；`adv_info` 握手阻抗与六大冲突域扫描；一键脱敏 `.tar.gz` 诊断包支持导出前清单预览、可选 `--no-csv` 与双重脱敏问题复现模板（`00_repro_note.txt`） | 内置 |

## 5A PPS 路线对比（仅 Ace 5 Pro）

一加 Ace 5 Pro（`PKR110`）用户不确定该直接用内置免改 DTBO 补丁，还是搭配 **萤律 DTBO** 刷配套修改版 DTBO？按需对照：

| 对比维度 | 原厂 3A DTBO + 内置 Hook G（`PPS_55W_KO_ENABLE=1`） | 配套 [**萤律 DTBO**（`ace5pro-dtbo-tweaker`）](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker) 修改版 5A DTBO |
| :--- | :--- | :--- |
| **是否修改系统分区** | ❌ **免改分区**（纯运行期内核钩子，卸载/关闭即原子归位） | ⚠️ 需刷写 `dtbo` 分区（解锁态免禁 AVB，**刷后严禁回锁 BL**） |
| **PKR110 实测表现** | 峰值 **44.40 W / `ibat=5042 mA`**，释放归位 `4400 mA` | 5A / 约 55W 硬件满血上限，阶梯叠加约 +3W 额外增益 |
| **公版 UFCS 7A / 刷新率超频** | ❌ 不包含（维持原厂 DTBO 档位） | ✅ **一并解锁**公版 UFCS 7A、SuperVOOC 阶梯与双模式刷新率超频（标准 ≤144Hz / 超限 AD296 真物理 218Hz） |
| **系统 OTA 后维护成本** | ✅ 同 KMI 下无需补刷任何镜像 | ⚠️ 系统 OTA 覆盖 `dtbo` 后需用萤律 DTBO 重新生成刷入（主模块开机自检支持一键互跳） |
| **自动避让机制** | 检测到已刷 5A DTBO 时 WebUI 自动标注跳过、内核**零重复写入** | 与梦华萤律闭环温控、过压保护及高刷跳板恢复无缝双向协同 |
| **推荐人群** | **绝大多数用户首选**：不动分区、零刷机风险直接用 5A PPS | 同时需要公版 UFCS 7A 或屏幕刷新率超频的 Ace 5 Pro 进阶玩家 |

## 系统架构

```mermaid
flowchart LR
  L1["设备树与硬件层 (运行时 DT 自动标定 54+ 机型 · Ace 5 Pro 可选萤律 DTBO 协同)"] --> L2["内核层 (5-KMI cvchg.ko ko_abi=10 · 七钩子 + 双金丝雀 · 11 符号白名单)"]
  L2 --> L3["Rust 静态主控 (menghua_core · epoll 零唤醒 · 闭环恒压/温控/解容/高刷/触控/ZRAM)"]
  L3 --> L4["交互层 (五页+21二级页 WebUI · 萤律青六宫格主题/全局秒搜 + 可选「萤律」APK V2.5.5)"]
```

## 卸载、更新与回滚

- **在线或本地更新**：支持在 WebUI /「萤律」App「设置 → 检查更新」一键下载校验 SHA-256 更新，或在管理器直接刷入新版 `menghua-tempo-<版本>.zip`（自动保留 `menghua_tempo.conf`、应用规则、历史 CSV 与自定义壁纸）。
- **常规卸载**：在管理器中移除「梦华萤律」并重启。`uninstall.sh` 会停止守护进程、清空内核钩子并卸载 `cvchg.ko`、释放全部 Votable 强制选票、归还解容电压、还原原生防超级省电 XML、仅在本模块托管过 ZRAM / `preinit` 时清理还原原厂 ZRAM，并移除模块 `system.prop`。
- **回退版本**：刷回上一版正式 ZIP（配置与日志保留）并重启即可。若曾单独刷写过修改版 DTBO，卸载本模块不会改写 `dtbo` 分区，需使用 **萤律 DTBO** 备份恢复。

## 常见问题

<details>
<summary><b>点击展开：常见问题排查（FAQ）</b></summary>

| 问题 | 简答 |
| :--- | :--- |
| 除一加 Ace 5 Pro 外的其他一加 / OPPO / 真我机型能用吗？ | 可以。`V3.5.0` 起已内置 **5-KMI `cvchg.ko`（GKI 6.1 / 6.6 / 6.12 / 6.18）** 与欧加 54+ 机型运行时设备树自动标定，充电控流、免改 DTBO 5A PPS（兼容驱动下）、触控采样率、音量阶数、动态高刷恢复、1% 防超级省电、通用 ZRAM、探测型解容与真健康透视均可通用；唯独**内置 `LZ4KDS` 驱动侧载**与 **`24811` TP XML** 物理锁定 Ace 5 Pro（`PKR110`），外机自动隐藏跳过，确保安全。 |
| 从旧版「梦华 Ace 5 Pro 工具箱」升级需要卸载旧版吗？ | **不需要**。直接刷入新版 `menghua-tempo-<版本>.zip` 重启，安装脚本会自动把旧目录 `menghua_ace5pro` 的配置、触控/充电规则、日志和自定义壁纸无损搬迁到 `menghua_tempo`，并自动卸载旧包名桌面壳 `com.menghua.ace5pro`（新「萤律」App 也会自动继承旧壳通知/磁贴偏好）。 |
| 会和上游 `op13-cvchg` 或 byby 的电池模块冲突吗？ | 会。本模块与 `op13-cvchg` 内核模块名均为 `cvchg`，与各类充电/温控模块同样操作 `oplus-votable`，请严格二选一，切勿同时启用。 |
| 开启模块的「自定义停充」后，需要关闭系统自带的「智能充电保护」和「自定义充电上限」吗？「优先旁路」是什么意思？ | **建议把系统这两个开关都关掉，统一交给模块管理**。虽然同时开不会引发危险故障（不同于双开充电 Root 模块），但底层限制取交集（谁阈值低谁先停）——例如模块设 `90%` 停充而系统开了「智能充电保护」，夜间系统仍会在 `80%` 提前截停，甚至拦住模块的「本次临时充满 100%」。另外，停充模式中的「优先旁路（`plc_or_suspend`）」指**到达阈值时若系统恰好在跑游戏 PLC 旁路直供则保留旁路不断供，日常待机未激活 PLC 时则走 `mmi_charging_enable=0` 安全暂停充电**（并非在普通待机时强开硬件 PLC）。 |
| 玩游戏时 ColorOS 游戏助手自带「旁路供电」，还需要同时开模块的「前台应用联动充电」吗？ | **按使用场景选即可，即使同时开启也不会打架**。游戏助手触发的是欧加**原生硬件级 PLC 旁路直供**（电源按主板功耗直供、电池接近零充放），模块每拍检测到系统 PLC 激活会自动进入 `PLC_BYPASS_HOLD` 100% 让位，退游戏后平滑恢复快充。若你**只在主流游戏里用旁路**，直接用游戏助手自带旁路体验最佳；若想给**刷视频、看直播、导航、视频通话等非游戏应用**也按前后台全自动切档控温、限流或暂停充电（低于底线电量自动回充），再开启模块的前台应用联动。 |
| 关掉「充电接管总开关」后，ZRAM、触控、高刷还会生效吗？ | 会正常生效。关闭 `CHARGE_ENABLE` 仅卸载 `cvchg.ko`、释放全部充电节点并将主页充电/KO 告警 100% 静默免打扰；其余独立系统功能按各自开关独立运行。 |
| 内置 `lz4kds` ZRAM 会和独立 `ace5pro-lz4kds-zram` 模块打架吗？跨 ColorOS 大版本升级怎么办？ | 不会打架。安装包根目录绝不含 `preinit/` 且默认关闭；仅在 Ace 5 Pro（`PKR110`）开启 ZRAM 选 `lz4kds`/`lz4kd` 且通过门禁时写入 KSU `preinit`，检测到外部独立 `lz4kds` 模块活跃会自动让渡（`ZRAM_APPLY_RC=7`）。若从 ColorOS 16 跨版本 OTA 升级到 ColorOS 17，`V3.5.0` 开机服务会自动检测陈旧 `c16.ko` 并原子替换为 `c17.ko` 刷新 `ksud initrc`，再重启一次即可恢复生效。 |
| 电池详情里的「未补偿原始健康度」为什么比系统设置里低？ | 欧加部分硅碳电池机型在设备树配了 `deep_spec,term_coeff` 截止电压补偿系数，会在底层把表显 SOH 往上补偿并封顶 `100%`。本模块按内核整数规则只读反推未补偿前的真实容量与健康度；若你开启了解容且截止电压低于起算档（如 `2800 mV < 3000 mV`），会自动按零偏移展示，绝不误扣。 |
| 80% 以后充电变慢，或者低温下电流回落是模块限流吗？ | 正常电化学保护现象。进入恒压（CV）阶段后电流会自然收窄，85% 后模块只降不升；低温下电芯内阻升高、端压提前触达恒压点也会自然降流。你可随时点击首页限流条右侧「查看选票」确认当前究竟是模块控温还是原厂电量计投票限流。 |
| 日志和诊断包在哪里，反馈问题需要附什么？ | 可直接在 WebUI「诊断 → 日志与维护」点击 **「导出脱敏诊断包」**（自动打包至 `/sdcard/Download/` 并支持「萤律」App 一键系统分享，已对序列号/账号/第三方隐私应用包名做全量脱敏），或在议题中附上机型、系统版本、`uname -r`、操作步骤与 `/data/adb/modules/menghua_tempo/logs/menghua_tempo.log`。 |

</details>

<details>
<summary><b>点击展开：配置项速查（完整见 <code>menghua_tempo.conf</code> 内注释）</b></summary>

WebUI 修改后 1–2 秒内由 `inotify` 事件驱动即时热重载；协议开关变更需重新拔插充电器生效。

| 键名 | 默认 | 说明 |
| :--- | :--- | :--- |
| `CHARGE_ENABLE` | `1` | 充电接管总开关（`0` 时热释放全部充电节点、卸载 `cvchg.ko` 并静默充电告警，独立功能保留） |
| `PPS_5A_ENABLE` | `1` | 允许 5A PPS 上限；`0` 封顶 `3000 mA` |
| `PPS_55W_KO_ENABLE` | `1` | 免改 DTBO 5A PPS 内核 Hook G 开关（已刷 5A DTBO 自动跳过） |
| `PD_WIRED_BOOST_ENABLE` | `0` | 固定档 PD (9V) 有线提速开关（默认关闭；仅握手 `PD(6)` 且 `≥8000 mV` 介入，零 `.ko` 钩子） |
| `PD_WIRED_ICL_MA` / `PD_WIRED_FCC_MA` | `2200` / `2200` | 固定档 PD 提速输入端上限（`1000–3000 mA`）/ 电池端上限（`1000–4500 mA`） |
| `PPS_CAP_MAX` / `UFCS_CAP_MAX` / `SVOOC_CAP_MAX` | `5000` / `13700` / `9100` | 各协议请求电流上限（mA；外机自动按运行时设备树标定边界安全钳制） |
| `SETPOINT` / `PPS_SETPOINT` | `4560` / `4550` | 恒压目标（单芯等效 mV，外机自动按设备树 `vbat_full_mv` 对齐） |
| `THERMAL_TARGET` | `500` | 温控目标（`0.1°C`，有效范围 `30.0–49.5°C`，运行期上限钳制 `49.5°C`） |
| `ENGAGE_MAX_TEMP` / `ENGAGE_RESUME_TEMP` | `495` / `480` | 统一高温交还原厂（`49.5°C`）/ 滞回恢复门限（`48.0°C`） |
| `BRIGHT_SCREEN_CAP_ENABLE` | `1` | 亮屏快充开关（默认开启） |
| `BRIGHT_SCREEN_CAP_MAX` / `SCREEN_OFF_CAP_MAX` | `8000` / `13700` | 亮屏 / 息屏电流上限（mA） |
| `CHARGE_LIMIT_ENABLE` / `_SOC` / `_HYST` / `_MODE` | `0` / `85` / `3` / `plc_or_suspend` | 自定义停充开关 / 目标电量（`70–95%`）/ 回差（`1–10%`）/ PLC 旁路优先模式 |
| `NIGHT_MODE_ENABLE` / `_START_HM` / `_END_HM` / `NIGHT_HOLD_SOC` | `0` / `23:00` / `07:00` / `0` | 分时段 / 夜间慢充时间窗与夜间暂缓停充上限（`0`=关闭，`70–95%` 时段内达标暂停、到结束时间自动放开起床前充满） |
| `SHELL_TEMP_INJECT` / `SHELL_TEMP_INJECT_VAL` | `1` / `360` | 三路（`shell_back/front/frame`）门控壳温智能护航（`36.0°C`；电芯升温或外壳 `≥40.0°C` 触发，自动对 `Extreme GT AB` 低温让渡并在高电芯温度托底防 `15°C` 温差断充） |
| `APP_CHARGE_ENABLE` | `0` | 前台应用联动充电策略开关（按应用配置 `default` / `gentle` / `cap` / `bypass`） |
| `SHUTDOWN_ENABLE` / `GAUGE_SHUTDOWN_VOLTAGE` | `1` / `2800` | 电池解容开关与软件关机电压（`2600–3100 mV`，含 `50 mV` 低压保护） |
| `SHUTDOWN_TERM_ENABLE` / `GAUGE_TERM_VOLTAGE` | `0` / `2800` | 高级：同时修改电量计截止电压（默认关闭） |
| `LOW_BATT_HOLD_ENABLE` / `_MODE` | `0` / `native` | 1% 防超级省电开关与模式（`native` / `dumpsys`） |
| `DISPLAY_OC_RESTORE_ENABLE` / `_TARGET_HZ` / `_DELAY_MS` | `0` / `0` / `800` | 亮屏/解锁自动跳板恢复超频高刷开关 / 目标频率（`0`=自动取最高档）/ 避指纹延迟 |
| `TOUCH_ENABLE` / `TOUCH_RATE` | `1` / `360` | 触控采样率开关与全局基准档位（`60–1000 Hz`） |
| `MEDIA_VOLUME_STEPS` | `30` | 媒体音量阶数（`0`=原厂默认 15 阶，`5–100` 可调） |
| `ZRAM_ENABLE` / `ZRAM_ALGO` | `0` / `zstd` | ZRAM 开关与压缩算法（Ace 5 Pro 选 `lz4kds`/`lz4kd` 自动联动 KSU `preinit` 侧载） |
| `CSV_MAX_FILES` / `LOG_BUDGET_MB` | `60` / `20` | 历史充电 CSV 最多保留份数（`10–500`）与本地日志+CSV+导出包空间总预算（`5–200 MiB`，仅统计托管文件） |

</details>

<details>
<summary><b>点击展开：近期更新摘要</b></summary>

> 完整发行记录见 [CHANGELOG.md](CHANGELOG.md) 与 [Releases](https://github.com/Menghua-ovo/menghua-tempo/releases)。

- **V3.5.3**（2027-01-02，伴侣「萤律」APK 同步升级 **`V2.5.5` / `20505`**）：**可观测体验、治理工作台与三路壳温智能协同版**——新增首页事件驱动「功率变化轨迹」时间线（`F02`，待机零写盘）、电池真健康 **A/B/C 可信分级** + 720px Canvas「电池体检」长图一键原生系统分享（`F03` + APK `V2.5.5` `shareImageBase64`）、单会话自动事件书签 + 80 字用户备注 + **2–3 份会话重叠电量叠加对比**（`F05`）、充电页「本次充电临时策略」集中管理卡（`F08`）与**夜间暂缓停充 / 起床前定时充满**（`F13`，`NIGHT_HOLD_SOC`）；新增保存前 `旧值 → 新值` Diff 预览与冲突安全单步撤销（`F01`）、8 大子系统全端接管归属总表（`F04`）、7 项升级前资产自检清单（`F06`）、第 21 二级页「统一应用规则工作台」（按包名聚合触控采样率 + 前台联动充电，`F09`）、脱敏诊断包导出前清单预览与双重脱敏问题复现模板（`F12`）及本地空间留存预算自动清理（`N06`）；砍除高刷守护与触控循环 98.5% 亮屏稳态 `getprop` 派生开销且严守 OLED AOD 边界（`PERF-V360-01`），升级三路门控壳温智能护航与 `Extreme GT AB` 低温让渡/防 `15°C` 温差断充无感协同（`OPT-V360-02`），补齐 `mmi=0` 停充在线态连续性、防呆文案与界面细节精简（`UX-V360-03 / U01 / U02`，`445` 项 Rust 单测 + `1,980+` 项前端门禁全绿）。
- **V3.5.2**（2027-01-01，伴侣「萤律」APK 同步升级 **`V2.5.4` / `20504`**，独立仓 `ace5pro-lz4kds-zram` 同步 **`v1.1.2`**）：全栈 BUG 清零与稳定性加固维护版——根治 ColorOS 内存拓展（`HybridSwap`）换出页读回 `-EIO`、`HybridSwap × crystal_sddc` 双向隔离、`disksize_store` 自检 UAF 与 `sddc_lifecycle_lock -> init_lock` AB-BA 死锁，以及 `cvchg.ko` Hook G 金丝雀立即还原与加载/卸载防 UAF；彻底闭合 `CHARGE_ENABLE=0` 四重旁路、`PdBoost` 温控锯齿震荡、`mmi=0` 离线死锁、原装 SuperVOOC 亮屏限流、免 DTBO 55W 重置自锁 33W 与非 `PKR110` 外机默认项；根治旧壳在线更新自杀截断 `customize.sh`（后置延迟 3 秒卸旧壳 + 启动脚本 `chmod` 自愈）、补齐跨 ID `low_batt` 搬家与 `bundle.rs` 隐私真脱敏；「萤律」APK 升至 `V2.5.4`（`WindowInsets.Type.ime()` 桥接、Android 14 FUSE 分享、`<queries>` 彩标、通知权限分流、`onDestroy` 拔线小结兜底、小组件 `goAsync` & `failsafe_latched`、`ShellExecutor` 加固与确定性复建）；修复 WebUI 应用选择器闭包串名（自动自愈旧版污染名称并改为仅展示本机已装应用）、电池详情 5 列历史趋势图、`OTA_ALERT`、自动深色 AMOLED 倒转白底、17 处未定义 CSS 变量与 M3 ZRAM 3×2 网格，消除 200ms `getprop` / 2.5s 全扫 `/proc` 与重复写触控，放行 Android 14（`androidMinApi: 34`），CI 锁定不可变内核 SHA 并扩容至 `1553` 项自动化门禁。
- **V3.5.1**（2027-01-01，伴侣「萤律」APK 维持 `V2.5.3` / `20503`）：修复 ColorOS `16.0.10.500` 混合 ABI（`6.6.118` `zsmalloc` + C16 `mem_cgroup`）内置 `LZ4KDS` 重启回退问题（驱动解耦 `zs_lookup_class_index*` 外部导入并校验上游 4 个稳定核心 `_oplus` 导出 CRC）；根治 `100% / 125%` 全局缩放排版挤压与全站 12 处弹窗 `--vh-unit` 顶出屏幕问题，搜索/输入抽屉接入 `--eff-kb-inset` 与顶部停靠防软键盘遮挡，首页实时功率曲线升级为前台常驻采样（未插电绘制放电走势、退后台零唤醒），修复 AMOLED 深色主题分类卡左缘亮青细缝，并为 WebUI 包装脚本补充 `chmod 0755` 权限自愈与结构化错误码。
- **V3.5.0**（2027-01-01，「萤律」APK 同步升级 `V2.5.3` / `20503`）：**「梦华萤律 · Menghua Tempo」全面品牌焕新、WebUI 全景重构、APK 六大桌面原生扩展与 5-KMI 欧加多机型通用适配里程碑**——模块与桌面应用全面升级为「梦华萤律」（`id=menghua_tempo` / `menghua-tempo-*.zip`）与「萤律」（`com.menghua.tempo` /「萤律充电」磁贴 /「萤翼」自适应分层图标），支持从旧版 `menghua_ace5pro` 一键刷入无损搬家并自动卸旧壳；同步上游 `op13-cvchg v2.6.0-beta.1` 内核加固并扩展 **5-KMI `cvchg.ko` 编译矩阵**（`6.6` / `6.12-kmi6` / `6.12-kmi5` + 实验 `6.1` / `6.18`）与 **54+ 欧加机型运行时 `sysfs + Device Tree` 自动标定**（一加 Ace 5 Pro `PKR110` 100% 保持旗舰深度定制，简单通用功能全系放开，内置 `LZ4KDS` 侧载与 `24811` TP XML 物理硬锁 `PKR110`，并新增跨 ColorOS 大版本 OTA `preinit` 陈旧变体开机自愈与多机型早启/兼容脱敏采证）；WebUI 建立 Schema 注册表底座与 `320px × 130%` 零破版门禁，默认开启「萤律青」双态渐变主题、四态动态流光电量环、白底描边/沉浸融合双小卡风格与 SukiSU 风格六宫格外观中心（含 Android 14+ 预测性返回、边缘横移返回、`75%–125%` 全局界面缩放与无视主页警告），新增简洁/专家双密度、全站秒搜、待处理中心、自定义首页、独立第 20「电池全部数据」二级页、5 步重制向导与关充控 100% 免打扰；「萤律」APK 新增设置页桌面入口一键装卸、`2×2` 零轮询桌面小组件、桌面长按快捷菜单、插电双动态切档按钮与停充进度条+双态通知、拔线一行静音快充小战报、纯原生 `TempoShareProvider` 诊断包系统分享与本机应用真实彩色图标。
- **V3.3.0**（2026-12-30，APK `V2.5.2` / `20502`）：新增冰川硅碳电池「去虚标真健康度体检」（设备树 `deep_spec,term_coeff` 反推未补偿 SOH/FCC、双电芯压差、Qmax、`FV_DEC` 与 CSV 积分趋势）；新增固定档 `PD(6)` 9V 有线提速（三分类安全选票门控、零 `.ko` 钩子）；新增 20 节点实时 Votable 选票透视抽屉与 40+ 中文白话字典；Rust 主控拆分 `webui/` 五子模块并引入单 `epoll` 待机零周期唤醒；APK 开启 Edge-to-Edge 真沉浸透明状态栏。
- **V3.2.0**（2026-12-29，APK `V2.5.0` / `20500`）：升级五页分级导航 + 19 个推入式二级详情页与独立「外观与主题」中心（全局/状态卡双壁纸 Canvas 裁剪、一键导入系统桌面壁纸、纯黑 AMOLED）；内置 `LZ4KDS` 升级为单开关算法驱动一体化并扩展 ColorOS 15/16/17 双变体 CRC 自动路由；新增 `CHARGE_ENABLE` 总开关、冲突治理引擎与 5 步无倒计时向导。
- **V3.1.0**（2026-12-29）：首次内置纯源码 CI 编译 `LZ4KDS` ZRAM 侧载；新增自定义停充 + PLC 旁路让渡 + 临时充满 100%、跨午夜夜间慢充、前台应用联动充电、本次协议互斥单选预设与 `adv_info` 握手阻抗诊断。
- **V3.0.1**（2026-12-28）：内核模块升 `ko_abi=10` 七钩子（新增 Hook G 免改 DTBO 5A PPS）；新增亮屏多级跳板恢复超频刷新率、全站自绘 `mx-sheet` 底部弹层。
- **V3.0.0**（2026-12-26）：主控全面迁移至纯 `std` Rust 静态二进制 `menghua_core`（`aarch64-musl`）。

</details>

<div align="center">
<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/wing-divider-dark.svg" />
    <img src="docs/images/wing-divider-light.svg" width="100%" alt="" />
  </picture>
</p>
<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/tempo-eco-badge-dark.svg" />
    <img src="docs/images/tempo-eco-badge-light.svg" height="28" alt="梦华萤律生态 · Menghua Tempo" />
  </picture>
</p>
</div>

## 关联项目

生态开源仓库分工一览（按需选择不踩坑）：

| 仓库 | 定位与适用机型 | 说明 / 协作与互斥规则 |
| :--- | :--- | :--- |
| [**`menghua-tempo`**](https://github.com/Menghua-ovo/menghua-tempo)（本仓） | **主力综合入口**<br />欧加系通用 · Ace 5 Pro 深度定制 | **梦华萤律**（原梦华 Ace 5 Pro 工具箱）：Rust 静态主控 + 5-KMI `cvchg.ko` + `5+20` 页 WebUI 与「萤律」APK；日常控充、真健康透视、高刷恢复、触控/音量/解容与 Ace 5 Pro 内置单开关 `LZ4KDS` 一站式入口 |
| [**`ace5pro-dtbo-tweaker`**](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker) | **进阶离线分区工具 · 萤律 DTBO**<br />仅一加 Ace 5 Pro（`PKR110`） | **萤律 DTBO**：硬件级修改 DTBO 解锁满血 5A PPS 阶梯、公版 UFCS 7A、SuperVOOC 阶梯与双模式刷新率超频（标准 ≤144Hz 免守护 / 超限 AD296 真物理 218Hz），免禁 AVB、支持 OTA 提取。**日常非必装**，与本仓双向协同；**刷后严禁回锁 BL** |
| [**`ace5pro-lz4kds-zram`**](https://github.com/Menghua-ovo/ace5pro-lz4kds-zram) | **独立 ZRAM 侧载仓（`v1.1.2`）**<br />仅一加 Ace 5 Pro（`PKR110`） | 纯源码 CI 编译 GPL-2.0 `LZ4KDS + SDDC` KSU `preinit` 模块（通吃 ColorOS 15 / 16 / `16.0.10.500` 混合 ABI / 17 双变体 CRC 自动选包）；面向**不装整套工具箱、仅需独立 ZRAM 压缩**的 Ace 5 Pro 用户，**与本仓内置方案二选一（`rc=7` 自动让渡）** |
| [**`ace5pro-pps5a-ko`**](https://github.com/Menghua-ovo/ace5pro-pps5a-ko) | **研究归档**（停更）<br />仅一加 Ace 5 Pro | 原厂 3A DTBO 免改分区 5A PPS 早期 25 项可逆写入 PoC 研究留档（日常请直接用本仓 Hook G）；**严禁与本仓同时加载** |
| [`Ace5Pro-Touch-Module`](https://github.com/Menghua-ovo/Ace5Pro-Touch-Module) | **历史归档**（停更） | 早期独立触控采样率模块，功能已完整并入本仓 |
| [`ace5pro-dtbo-charging-tweaker`](https://github.com/Menghua-ovo/ace5pro-dtbo-charging-tweaker) | **历史归档**（停更） | 早期仅充电 DTBO 工具，已由 **萤律 DTBO**（`ace5pro-dtbo-tweaker`）取代 |

更多文档：[apk/README.md](apk/README.md)（「萤律」APK 架构与构建）· [dtbo/README.md](dtbo/README.md)（DTBO 协同与 AVB 风险）· [CHANGELOG.md](CHANGELOG.md) · [AGENTS.md](AGENTS.md)（开发约定与门禁红线）

## 致谢

- [**枫落1911**](https://github.com/aapplle) — 上游项目 [`aapplle/op13-cvchg`](https://github.com/aapplle/op13-cvchg)（GPL-2.0）作者。本模块恒压充电、5-KMI `cvchg.ko` 内核钩子与欧加设备树自动标定同步并适配自上游；同时感谢其在模块迭代与更新上提供的建议。
- [**WASD_Destroy**](https://github.com/WASDDestroy) — 感谢在开发过程中提供的技术支持，以及对部分功能给予的实现思路与启发。

## 开源协议与反馈交流

- **开源协议**：本项目基于 [GNU GPL-2.0](./LICENSE) 协议免费开源，按「原样（AS-IS）」提供，请勿在任何第三方付费渠道购买。
- **开发与维护**：GitHub [**@Menghua-ovo**](https://github.com/Menghua-ovo) / 酷安 [**@使一颗心免于哀伤_**](https://www.coolapk.com/u/2890594)。
- **问题反馈（首选 Issues）**：前往 [GitHub Issues](https://github.com/Menghua-ovo/menghua-tempo/issues) 提交时，请写明机型、系统构建号、`uname -r`、模块与 APK 版本、操作复现步骤及期望/实际结果，并附上诊断页导出的脱敏诊断包（充电问题请一并说明充电器型号与限流选票提示；界面问题请附主题、系统字号与截图）。
- **开源交流群**：QQ 群 [**Project MHT**](https://qm.qq.com/q/8QIkbbEARG)（群号 `1139289736`），欢迎反馈体验与交流玩机心得。
