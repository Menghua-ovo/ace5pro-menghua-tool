<div align="center">

<h1>梦华 Ace 5 Pro 工具箱</h1>

<p><b>Menghua Tool for Ace 5 Pro · MHT</b></p>

<p>一加 Ace 5 Pro（PKR110）的 KernelSU / Magisk 模块：UFCS / PPS / SuperVOOC 恒压控充、5A PPS（支持修改版 DTBO 与免改 DTBO 内核 Hook G 自动适配）、公版 UFCS 7A、自定义停充与夜间慢充、前台应用联动、本次协议互斥预设、亮屏 8A 快充、解容、亮屏/解锁自动恢复超频刷新率、触控采样率、媒体音量、ZRAM（含零侵入内置 <code>lz4kds</code> 单开关侧载）与防超级省电，附带五页分级 WebUI（支持自定义与系统桌面壁纸）及可选 APK 外壳。</p>

<!-- 第一排：动态实时徽章 -->
<p>
  <a href="https://github.com/Menghua-ovo/ace5pro-menghua-tool/releases/latest">
    <img src="https://img.shields.io/github/v/release/Menghua-ovo/ace5pro-menghua-tool?style=flat-square&logo=github&label=Release&color=0969da" alt="Latest Release" />
  </a>
  <a href="https://github.com/Menghua-ovo/ace5pro-menghua-tool/releases">
    <img src="https://img.shields.io/github/downloads/Menghua-ovo/ace5pro-menghua-tool/total?style=flat-square&logo=github&label=Downloads&color=2ea44f" alt="Total Downloads" />
  </a>
  <a href="https://github.com/Menghua-ovo/ace5pro-menghua-tool/stargazers">
    <img src="https://img.shields.io/github/stars/Menghua-ovo/ace5pro-menghua-tool?style=flat-square&logo=github&label=Stars&color=e3b341" alt="GitHub Stars" />
  </a>
  <a href="https://github.com/Menghua-ovo/ace5pro-menghua-tool/actions/workflows/release.yml">
    <img src="https://img.shields.io/github/actions/workflow/status/Menghua-ovo/ace5pro-menghua-tool/release.yml?style=flat-square&logo=githubactions&logoColor=white&label=CI" alt="Workflow Status" />
  </a>
  <a href="https://github.com/Menghua-ovo/ace5pro-menghua-tool/blob/main/LICENSE">
    <img src="https://img.shields.io/github/license/Menghua-ovo/ace5pro-menghua-tool?style=flat-square&label=License&color=6e7681" alt="License" />
  </a>
</p>

<!-- 第二排：适配环境静态徽章 -->
<p>
  <img src="https://img.shields.io/badge/Device-OnePlus%20Ace%205%20Pro-eb0028?style=flat-square&logo=oneplus&logoColor=white" alt="Device" />
  <img src="https://img.shields.io/badge/Platform-Android%20Root-3ddc84?style=flat-square&logo=android&logoColor=white" alt="Platform" />
  <img src="https://img.shields.io/badge/Root-KernelSU%20%2F%20Magisk-4c8bf5?style=flat-square" alt="Root" />
  <img src="https://img.shields.io/badge/ColorOS-15%E2%80%9317-0969da?style=flat-square" alt="ColorOS 15-17" />
</p>

<!-- 第三排：社区交流 -->
<p>
  <a href="https://qm.qq.com/q/8QIkbbEARG">
    <img src="https://img.shields.io/badge/Project%20MHT%20QQ%E7%BE%A4-1139289736-12B7F5?style=flat-square&logo=qq&logoColor=white" alt="QQ 群：Project MHT（1139289736）" />
  </a>
</p>

<!-- 页内快速导航 -->
<p>
  <a href="#核心功能">核心功能</a> ·
  <a href="#5a-pps-路线对比">5A PPS 路线对比</a> ·
  <a href="#系统架构">系统架构</a> ·
  <a href="#界面预览">界面预览</a> ·
  <a href="#环境要求">环境要求</a> ·
  <a href="#安装与使用">安装与使用</a> ·
  <a href="#常见问题">常见问题</a> ·
  <a href="#关联项目">关联项目</a> ·
  <a href="https://github.com/Menghua-ovo/ace5pro-menghua-tool/releases/latest">下载最新版本</a>
</p>

</div>

---

> [!CAUTION]
> 仅适配一加 Ace 5 Pro（PKR110），其他机型未测试。底层调参有风险，操作前请备份数据与原厂分区镜像。**刷入修改版 DTBO 后严禁回锁 Bootloader**（AVB hash 校验失败会直接变砖）；需要恢复原厂请先刷回官方 DTBO / 系统包，再考虑回锁。

> [!WARNING]
> 与 byby 等电池 / 充电类模块、上游 `op13-cvchg` 模块冲突（内核模块内部名同为 `cvchg`），请二选一，不要同时启用。`service.sh` 检测到 `/data/adb/modules/cvchg` 并存时会在日志中告警。

> [!IMPORTANT]
> 5A PPS 现同时支持**配套 [ace5pro-dtbo-tweaker](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker) 修改版 DTBO** 与 **免改 DTBO 内核 Hook G（`V3.2.0` 起默认开启自动适配，已刷 5A DTBO 自动跳过）**两条路线；公版 UFCS 7A 与屏幕刷新率超频档位注入仍需修改版 DTBO（本模块同步提供亮屏/解锁自动跳板恢复超频刷新率，通吃 DTBO OC 与 KO OC）。官方 100W 私有 UFCS 走 `oplus` 路径，不受影响、也不需要改 DTBO。

## 核心功能

| 分类 | 功能 | 说明 | 状态 / 前提 |
| :--- | :--- | :--- | :--- |
| 🦀 核心 | Rust 静态主控 | `menghua_core` 纯 `std` 静态二进制（aarch64-musl，零外部 crate）搭配 `cvchg.ko`（`ko_abi=10`）；`service.sh` / `post-fs-data.sh` / `uninstall.sh` 为薄包装 | 内置 |
| ⚡ 充电 | 闭环恒压充电 | `SETPOINT` 4300–4585 mV，PID 三参可调；支持 `UFCS BASE_MAX_VOTER` 与 `TrThrottleTracker` 加固 | 默认开启 |
| | SuperVOOC 协同控充 | V3.0+ 已接管 SuperVOOC（AP 侧 `VOOC_CURR` 温控 PI + `T_FG` 保护 + 49.5°C WARM 温区，保留原厂电压曲线） | 默认开启（`SVOOC_CV_ENABLE=1`） |
| | 5A PPS（DTBO 路线） | 配合修改版 DTBO 将 PPS 从原机 3A / 约 33W 放开至 5A / 约 55W | 需修改版 DTBO，`PPS_5A_ENABLE=1` |
| | 免改 DTBO 5A PPS（Hook G） | 原厂 3A DTBO 运行期对齐电芯 OCP（6400 mA），实测峰值 **44.40 W / `ibat=5042 mA`**，释放原子归位 `4400 mA`；前端统一呈现 55W PPS 激活状态 | 默认开启（`PPS_55W_KO_ENABLE=1`）；已刷 5A DTBO 自动走原生路线 |
| | 公版 UFCS 7A | third 路径 7000 mA 起，阈值 7500 mA | 需修改版 DTBO |
| | 亮屏快充 | 接管 `WIRED_FCC`，亮屏（默认 `8000 mA`）/ 息屏（默认 `13700 mA`）上限可调 | 默认开启（`BRIGHT_SCREEN_CAP_ENABLE=1`） |
| | 闭环温控 | 目标 30.0–49.5°C 可调（填 50.0°C 自动钳制至 49.5°C）；统一高温交还门限默认 **49.5°C**，≤48.0°C 滞回恢复，保留 51.0°C+ 原厂过温硬杀 | 默认开启 |
| | 过压三重保护 | `VOLT_MAX` → `HARD_RED` → `FAILSAFE` 锁存 `CHG_DISABLE` | 内置 |
| | 自定义停充 / 夜间慢充 / 前台联动 | 支持 70–95% 停充（优先 PLC 旁路或 `mmi_charging_enable=0`）+ 本次临时充满 100%、跨午夜夜间慢充调度、前台应用联动充电档位 | 按需开启 |
| | 协议独立开关与本次互斥预设 | UFCS / VOOC / PPS 可单独开关，并支持「本次协议互斥预设」（仅本次生效、拔线 ≥4 秒自动还原，不污染配置文件） | 不可全关 |
| 🔋 电源 | 解容 | 默认只改软件关机电压（2800 mV），含 50 mV 低电压防关机拦截、DDRC 实时档与 `uvctl` 让渡；电量计截止电压为高级选项 | `SHUTDOWN_ENABLE=1` |
| | 防超级省电 | native 原生策略 / dumpsys 电量伪装（极低电量时） | 默认关闭 |
| 🖥️ 显示 | 亮屏恢复超频刷新率 | 运行期动态解析 `DISPLAY_MAX_HZ` 与 0-based 模式索引，息屏重亮/解锁自动多级阶梯跳板爬升（如 `130 → 141 → 144 Hz`）恢复超频高刷（通吃 DTBO OC 与 KO OC；支持开机只读预填、息屏直按屏下指纹秒解锁防漏触发、WebUI 立即重踢/刷新档位） | 默认关闭（`DISPLAY_OC_RESTORE_ENABLE=0`）；默认 800 ms 延迟避指纹 |
| 👆 触控 | 采样率 | 120 / 240 / 360 Hz 快捷 + 60–1000 Hz 自定义 | 采样率约 2 秒内实时生效；XML 挂载开关切换后需重启 |
| | 按应用切换 | 全局档 + 应用规则，可增删改 | `TOUCH_AUTO_SWITCH` |
| 🔊 音频 | 媒体音量 | 原厂 / 适中（30）/ 均衡（50）/ 自定义 5–100 阶 | 写 `system.prop`，重启生效 |
| 🧠 内存 | ZRAM 与内置 `lz4kds` | 单开关算法驱动一体化：开启 ZRAM 选 `lz4kds` / `lz4kd` 自动写入 KSU `preinit` 侧载（安装包根绝不含 `preinit/`），内置 ColorOS 17（`c17`）与 ColorOS 15/16（`c16`）双变体 KO 按机内下游 CRC 自动选包，切回原厂算法或关闭开关自动清理还原原厂；全算法常驻压缩比、`sddc_stat` 省内存与算法对比指南；检测到外部独立 `lz4kds` 模块活跃时自动让渡防双加载（`rc=7`） | 默认关闭，按需开启 |
| 🎨 界面 | 五页分级 WebUI 与主题中心 | 状态 / 充电 / 功能 / 诊断 / 设置五页 + 19 个推入式二级详情页与「如何设置」指引（状态页单行紧凑 Hero 遥测 + 平铺充电通道 2×2 / 智能温控 2×2 高可读子卡，诊断页铺开充电会话曲线，设置页平铺关于/生态/鸣谢三卡并独立「检查更新」二级页）；MIUIX / Material 3 双设计语言 × 浅 / 深 / 纯黑 AMOLED；支持自定义全局壁纸、首页状态卡背景图、交互式 Canvas 裁剪与「使用系统桌面壁纸」一键导入；全站自绘 `mx-sheet`（零可见 `<select>`，零 `innerHTML`） | 内置 |
| 📱 外壳 | APK（`V2.5.0`） | 可选桌面入口，注入 `window.ksu` 等价实现，支持快捷磁贴、充电实时通知、文件选图（`onShowFileChooser`）、返回键联动二级页与壁纸热同步 | 需在管理器授权 root |
| 🧩 DTBO | 开机能力自动检测 | 读取设备树判定 5A PPS / 公版 UFCS 7A / 激活面板刷新率，写 `logs/.dtbo_caps` 并静默刷新 `logs/.ota_baseline` | 需修改版 DTBO 才解锁 |
| 🩺 诊断 | 握手阻抗 / 冲突体检 / 脱敏诊断包 | 诊断页分层聚合：历史充电会话曲线、`adv_info` 多协议握手与链路阻抗、进程/钩子/Votable 节点、冲突模块一键只读体检、日志快照与自动脱敏 `.tar.gz` 诊断包 | 内置 |

## 5A PPS 路线对比

不确定该开免改 DTBO 补丁还是刷修改版 DTBO？看下表快速决策：

| 对比维度 | 原厂 3A DTBO + 内核 Hook G（`PPS_55W_KO_ENABLE=1`） | 配套 [`ace5pro-dtbo-tweaker`](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker) 修改版 5A DTBO |
| :--- | :--- | :--- |
| **是否修改系统分区** | ❌ **免改分区**（纯运行期内核钩子，卸载/重启即还原） | ⚠️ 需刷写 `dtbo` 分区（解锁态免禁 AVB，但刷后严禁回锁 BL） |
| **PKR110 实测表现** | 峰值 **44.40 W / `ibat=5042 mA`**，释放原子归位 `4400 mA` | 5A / 约 55W 硬件满血上限，阶梯叠加额外收益 |
| **公版 UFCS 7A / 刷新率超频** | ❌ 不包含（仍维持原厂 DTBO 上限） | ✅ **一并解锁**公版 UFCS 7A、SuperVOOC 阶梯与 30–200 Hz 刷新率档位 |
| **系统 OTA 后成本** | ✅ 同 KMI 下无需补刷 DTBO | ⚠️ 系统大更新覆盖 `dtbo` 后需用工具箱重新生成刷入 |
| **互不冲突机制** | 检测到已刷 5A DTBO 时 WebUI 自动灰化且内核**零触发** | 与本模块协同控流、叠加增益 |
| **推荐人群** | 只想要 5A PPS、不想动任何分区、追求零刷机风险的用户 | 同时需要 5A PPS、公版 UFCS 7A 或屏幕刷新率超频的进阶用户 |

## 系统架构

```mermaid
flowchart LR
  L1["DTBO 硬件层 (可选解锁 5A PPS / 7A UFCS / 高刷档位)"] --> L2["内核层 (cvchg.ko ko_abi=10 · 七钩子 + 双金丝雀 · 11 符号白名单)"]
  L2 --> L3["Rust 静态主控 (menghua_core · 闭环恒压/温控/解容/亮屏跳板高刷/触控/ZRAM)"]
  L3 --> L4["交互层 (五页分级 WebUI 双风格 · 主题壁纸中心 + 可选 APK 壳 V2.5.0)"]
```

## 界面预览

<table>
  <tr>
    <td align="center">
      <img src="docs/images/webui-overview.jpg" width="240" alt="状态页" /><br />
      <sub><b>状态页</b> · 环形电量跑道、功率曲线与功能落地总览</sub>
    </td>
    <td align="center">
      <img src="docs/images/webui-charging.jpg" width="240" alt="充电页" /><br />
      <sub><b>充电页</b> · 充电接管总开关、快捷预设与控充目录</sub>
    </td>
    <td align="center">
      <img src="docs/images/webui-features.jpg" width="240" alt="功能页" /><br />
      <sub><b>功能页</b> · 内置 LZ4KDS、高刷恢复、触控与解容</sub>
    </td>
  </tr>
  <tr>
    <td align="center">
      <img src="docs/images/webui-diag.jpg" width="240" alt="诊断页" /><br />
      <sub><b>诊断页</b> · 会话曲线、握手阻抗、钩子与冲突体检</sub>
    </td>
    <td align="center">
      <img src="docs/images/webui-settings.jpg" width="240" alt="设置页" /><br />
      <sub><b>设置页</b> · 外观主题、APK 壳集成、更新与生态</sub>
    </td>
    <td align="center">
      <img src="docs/images/webui-theme.jpg" width="240" alt="外观与主题中心" /><br />
      <sub><b>外观与主题</b> · 实时手机预览与 MIUIX / Material 3</sub>
    </td>
  </tr>
  <tr>
    <td align="center">
      <img src="docs/images/webui-wallpaper.jpg" width="240" alt="自定义壁纸与沉浸状态卡" /><br />
      <sub><b>自定义壁纸</b> · 全局壁纸与首页状态卡独立背景</sub>
    </td>
    <td align="center">
      <img src="docs/images/webui-zram.jpg" width="240" alt="内置 LZ4KDS 内存压缩" /><br />
      <sub><b>内置 LZ4KDS</b> · 单开关算法联动、4.87x 压缩与去重</sub>
    </td>
    <td align="center">
      <img src="docs/images/webui-conflicts.jpg" width="240" alt="冲突模块体检与二选一裁决" /><br />
      <sub><b>冲突治理</b> · 分域自动避让与 WebUI 二选一裁决</sub>
    </td>
  </tr>
</table>

## 环境要求

| 项目 | 实际要求 / 实测状态 |
| :--- | :--- |
| **适配机型** | 一加 Ace 5 Pro（PKR110）；ColorOS 15–17（Android 15+，`arm64-v8a`） |
| **Root 方案** | KernelSU 或 Magisk；临时 Root 支持刷入安装（`V3.0.1` 已兼容三层探测与自包含兜底），但因临时 Root 重启失效，日常常驻仍推荐 KernelSU / Magisk；越狱 Root 未测试 |
| **内核 KMI** | `6.6-android15-8-4k` 自动匹配并加载内置 KO；其他 KMI 自动降级纯用户态，充电照常 |
| **安全状态** | 模块不修改系统分区（运行时生效），实测支持 SELinux Enforcing（仓库未要求关闭 SELinux）；修改版 DTBO 在当前 PKR110 固件下无需禁用 AVB，但刷后严禁回锁 Bootloader |
| **前置依赖** | 无需元模块；在线更新需 `curl` 或 busybox `wget`（KernelSU 自带 busybox；Magisk 的 busybox 在 `/data/adb/magisk/busybox`） |
| **冲突** | 不要与 byby 等电池 / 充电模块、上游 `op13-cvchg` 同时启用 |

## 安装与使用

1. 前往 [Releases](https://github.com/Menghua-ovo/ace5pro-menghua-tool/releases/latest) 下载模块包 `ace5pro-menghua-tool-<版本>.zip`（不要下载自动生成的 `Source code` 源码包）。
2. 在 KernelSU / Magisk 中刷入并重启；也可在 WebUI / APK 设置页点「检查更新」一键下载安装（管理器 `updateJson` 也会提示）。
3. 首次打开 WebUI 会进入新版 5 步设置向导（无倒计时催促，支持上一步/下一步/跳过与风险红线说明）；模块包已内置 APK 壳（`V2.5.0`），可在向导里一键安装 / 更新（独立资产：`menghua-ace5pro-toolbox-<版本>.apk`）。
4. 需要公版 UFCS 7A / 满血 5A PPS / 刷新率超频时，可先按配套 DTBO 工具箱生成并刷入修改版 DTBO；如果只想免改分区体验 5A PPS，也可直接在配置页按需开启「免改 DTBO 5A PPS（Hook G）」（已刷 5A DTBO 会自动识别并跳过）。
5. 验证是否生效：
   - `uname -r` 确认内核 KMI；
   - `cat /sys/module/cvchg/parameters/puc_stat` 应为 `kprobe_ok=1` 且 `poisoned=0`；
   - WebUI 诊断页「运行模式」显示内核钩子即全功能；显示用户态降级 / FAILSAFE / 看门狗熔断时按提示排查；
   - 日志在 `/data/adb/modules/menghua_ace5pro/logs/menghua_ace5pro.log`。
6. 在 KernelSU / APatch / Magisk 的模块卡片点击「操作」按钮（`action.sh`）可一键输出实时充电体检摘要，并自动拉起已安装的梦华工具箱 App（未安装时会尝试补装模块内置 APK）。

> [!NOTE]
> 在线更新的 SHA-256 与下载地址来自同一份 `update.json`，可防传输 / CDN 篡改，但不能防仓库账号被攻破；介意的话请只信任官方 Release 并自行核对 SHA-256（根目录 [SHA256SUMS.txt](SHA256SUMS.txt) 记录当前版本的模块包与 APK 校验值）。

> [!TIP]
> 覆盖升级会保留 `menghua_ace5pro.conf` 与 `logs/`，安装脚本只迁移本模块旧前身 `PKR110-menghuaovo` 的配置与历史记录。检测到外部充电 / ZRAM / 触控 / 音量 / 解容模块时，安装脚本**绝不触碰对方模块文件**，只自动关闭本模块对应功能域避让，开机后可在 WebUI 诊断页二选一裁决（保留对方 / 标记卸载对方并启用本功能）。首次使用建议先在诊断页「导出快照」，出问题时可对照回看。

> [!NOTE]
> 「充电」页顶部提供**充电接管总开关**（`CHARGE_ENABLE`，默认开启）。关闭后仅停用充电控流与 `cvchg.ko` 并释放充电节点，ZRAM / 触控 / 高刷 / 解容等独立功能不受影响，可随时重新开启（约 3 秒内恢复接管）。

### 卸载与回滚

- **常规卸载**：在 KernelSU / Magisk 中移除模块并重启。`uninstall.sh` 会停止控制器与触控进程、清空 KO 钩子并 `rmmod cvchg`、清除 votable 强制值、归还解容电压、停止 2% 伪装、还原原生防超级省电策略、仅在模块接管过 ZRAM 时重置 zram0，并移除模块生成的 `system.prop`。
- **回退版本**：在管理器中刷回上一版本 ZIP（保留 conf 与 logs）→ 重启。
- **DTBO 恢复**：先刷回官方 DTBO / 系统包，再考虑回锁 Bootloader。
- **卸载后仍异常**：保留 `logs/` 与 `dmesg | grep -i cvchg` 输出，必要时重刷官方系统包。

## 常见问题

<details>
<summary><b>点击展开：常见问题排查（FAQ）</b></summary>

| 问题 | 简答 |
| :--- | :--- |
| 适配其他机型 / 系统版本吗？ | 仅一加 Ace 5 Pro（`PKR110`）适配调参；ColorOS 15–17 可试。KO 按 GKI KMI `6.6-android15-8-4k` 自动匹配，不匹配时自动降级纯用户态，充电不受影响 |
| 越狱 root / 临时 root 能用吗？ | 临时 Root 在 `V3.0.1` 已支持刷入安装（三层探测 + 自包含兜底），但因临时 Root 重启即失效，日常常驻仍推荐 KernelSU / Magisk；越狱 Root 未测试 |
| 会和 byby 的电池 / 充电模块冲突吗？ | 会，都改充电 votable / 温控，二选一 |
| 会和上游 `op13-cvchg` 模块冲突吗？ | 会。两者内核模块内部名同为 `cvchg`（`/sys/module/cvchg`），不要同时刷入或加载；安装脚本会迁移旧 `cvchg` 模块，`service.sh` 若检测到并存会在日志里告警 |
| 需要元模块吗？ | 不需要，普通 KernelSU / Magisk 模块直接刷 |
| 亮屏快充怎么开？ | `V3.2.0+` 默认已开启（亮屏上限 `8000 mA`、息屏 `13700 mA`），可在底栏「充电 → 智能温控与亮屏快充」按需调整 |
| 解容到底改哪两个电压？ | 默认只改软件关机电压（2800 mV）；打开「高级：同时修改电量计截止电压」才同时改电量计截止电压（TERM）。范围 2600–3100 mV |
| 媒体音量怎么恢复原厂？ | 选「原厂」= `MEDIA_VOLUME_STEPS=0`，不做修改，沿用系统默认 15 阶 |
| 触控和游戏助手打架？ | 模块全局 / 按应用规则都会写采样率，和游戏助手同时写时后写生效；建议关掉游戏助手的触控优化，用模块统一管理 |
| 屏幕刷新率能超频吗？ | 超频档位注入仍由 [DTBO 工具箱](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker) 或显示 OC 模块完成；本模块 `V3.0.1+` 已内置**息屏重亮/解锁自动跳板恢复超频刷新率**功能（防息屏回落 120 Hz，通吃 DTBO OC 与 KO OC） |
| 80% 以后变慢正常吗？ | 正常。进入恒压阶段电流自然收；85% 后模块只降不升，统一高温交还门限默认 49.5°C |
| 低温和 SuperVOOC 充得慢，是模块限流吗？ | 不是。V3.0+ 已通过 `cvchg.ko` 接管 SuperVOOC 温控与恒压策略（`SVOOC_CV_ENABLE=1`，仅 PD 让渡原厂）；低温下电池内阻升高、恒压点提前，电流会自然回落 |
| 免改 DTBO 5A PPS（Hook G）和刷修改版 DTBO 有什么区别？该选哪个？ | Hook G 不改任何分区、卸载即还原，在 PKR110 原厂 3A DTBO 上实测可达 44.40 W（`ibat=5042 mA`；因刻意不改 CPA 展示功率表，系统通知可能仍显示 `PublicPPS 33W`，以实际功率为准）；修改版 DTBO 则可同时放开 5A PPS、公版 UFCS 7A 与刷新率超频。只求免刷机用 5A PPS 选 Hook G，需要 UFCS 7A 或高刷超频选 DTBO 工具箱。作者前期已在 [`ace5pro-pps5a-ko`](https://github.com/Menghua-ovo/ace5pro-pps5a-ko) 独立跑通可逆写入 PoC 并取得实测成果，此后上游 `v2.5.0` 更新了动态反解单点 OCP 对齐方案，为避免双实现分叉与后续兼容性问题，主线工具箱 `V3.0.1` 沿用上游统一方案 |
| 内置 `lz4kds` ZRAM 会和第三方独立模块冲突吗？ | 不会。安装包根目录绝不含 `preinit/`、默认关闭；仅在开启 ZRAM 并选择 `lz4kds` / `lz4kd` 且通过 6 项软门禁时写入 `$MODDIR/preinit/`，切回原厂算法、关闭或卸载自动清理 100% 还原原厂；若已安装第三方独立 `lz4kds` 模块，工具箱自动让渡并拦截双加载（`ZRAM_APPLY_RC=7`） |
| 亮屏自动恢复超频刷新率会影响指纹解锁或锁死触控吗？ | 不会。默认延迟 800 ms 避开屏下指纹识别窗，支持息屏直按屏下指纹秒解锁防漏触发；实测触控 124.8 Hz 零锁死，且运行期绝不调用无效 `-1` 索引 |
| 可以自选当前充电协议吗？ | 支持。在「充电 → 协议开关与 55W PPS」可独立开关三协议；在「充电」一级页顶部还提供「本次协议互斥预设」（仅 UFCS / 仅 PPS / 仅 SuperVOOC，仅本次生效且拔线 ≥4 秒自动还原，不污染配置） |
| 官方 100W 9.1A 和公版 7A UFCS 是一回事吗？ | 不是。官方走私有 UFCS（oplus 路径，原厂 9100 mA）；公版 7A 走 third 路径，要工具箱改 dtbo（阈值 7500 mA、阶梯 7000 mA 起） |
| 别人发的 c17 dtbo 能直接刷吗？ | 不推荐。实测拆包：entry 0 还是 33W/3A，entry 1 改了阶梯但 third 阈值仍是 5400 mA、PPS 阈值仍是 4400 mA；建议用工具箱按本机读取后生成 |
| 刷了 dtbo 会不会影响官方 100W？ | 不会，工具不动 oplus 路径 |
| 为什么 90% 以后只有 0.3–0.6A，还会瞬间掉到 0？ | 低温 + 恒压末段 + 充电头重协商共同作用；19°C 左右 90%+ 很常见，可看 CSV 日志确认，不是模块故障 |
| 怎么升级到新版本？ | WebUI / APK 设置页「检查更新」→「下载并安装」，或管理器里检测更新；也可手动刷入对应 zip 并重启。同 KMI 自动加载，其他 KMI 自动降级 |
| 防超级省电 native 和 dumpsys 有什么区别？ | native 改系统策略（自动备份 / 恢复原厂 XML）；dumpsys 只在 ≤2% 时伪装电量。默认关闭 |
| 日志在哪，怎么反馈？ | `/data/adb/modules/menghua_ace5pro/logs/menghua_ace5pro.log` 和同目录 CSV；另附 `cat /sys/module/cvchg/parameters/puc_stat`、以及 `dmesg` 里 grep `cvchg` 的输出 |

</details>

<details>
<summary><b>点击展开：配置项速查（完整见 <code>menghua_ace5pro.conf</code> 内注释）</b></summary>

WebUI 修改后 1–2 秒热重载；协议开关需重新拔插。

| 键名 | 默认 | 说明 |
| :--- | :--- | :--- |
| `CHARGE_ENABLE` | `1` | 充电接管总开关（`0` 时热释放全部充电节点并卸载 `cvchg.ko`，ZRAM / 触控 / 音量等独立保留） |
| `PPS_5A_ENABLE` | `1` | 开启 5A PPS（需修改版 dtbo）；`0` 封顶 3000 mA |
| `PPS_55W_KO_ENABLE` | `1` | 免改 DTBO 5A PPS 内核 Hook G 开关（`V3.2.0` 起默认开启；已刷 5A DTBO 自动跳过） |
| `PD_WIRED_BOOST_ENABLE` | `0` | 固定档 PD (9V) 有线提速开关（默认关闭；仅握手 `PD(6)` 且 `≥8000 mV` 介入，零 `.ko` 钩子） |
| `PD_WIRED_ICL_MA` / `PD_WIRED_FCC_MA` | `2200` / `2200` | 固定档 PD 提速输入端上限（1000–3000 mA）/ 电池端上限（1000–4500 mA，受温控与亮屏共同约束） |
| `PPS_CAP_MAX` | `5000` | PPS 请求上限（mA） |
| `UFCS_CAP_MAX` | `13700` | UFCS / 全局电流上限（兼容旧键 `CAP_MAX`） |
| `SVOOC_CAP_MAX` | `9100` | SuperVOOC 电流上限（PKR110 默认 `9100`，上限 `12700 mA`） |
| `SETPOINT` / `PPS_SETPOINT` | `4560` / `4550` | 恒压目标（单芯 mV） |
| `THERMAL_TARGET` | `500` | 温控目标（0.1°C，有效范围 30.0–49.5°C，默认 500 运行期钳制至 49.5°C） |
| `ENGAGE_MAX_TEMP` / `ENGAGE_RESUME_TEMP` | `495` / `480` | 统一高温交还（49.5°C 上限钳制）/ 恢复门限（48.0°C） |
| `BRIGHT_SCREEN_CAP_ENABLE` | `1` | 亮屏快充开关（`V3.2.0` 起默认开启） |
| `BRIGHT_SCREEN_CAP_MAX` / `SCREEN_OFF_CAP_MAX` | `8000` / `13700` | 亮屏 / 息屏上限（默认亮屏 8A） |
| `CHARGE_LIMIT_ENABLE` / `_SOC` / `_HYST` / `_MODE` | `0` / `85` / `3` / `plc_or_suspend` | 自定义停充开关 / 目标电量（70–95%）/ 回差（1–10%）/ 旁路优先模式 |
| `NIGHT_MODE_ENABLE` / `_START_HM` / `_END_HM` | `0` / `23:00` / `07:00` | 分时段 / 夜间慢充开关与窗口（支持跨午夜） |
| `APP_CHARGE_ENABLE` | `0` | 前台应用联动充电策略开关（按应用配置 `default`/`gentle`/`cap`/`bypass`） |
| `SHUTDOWN_ENABLE` | `1` | 解容开关（含 50 mV 低电压防关机拦截与 `uvctl` 让渡） |
| `GAUGE_SHUTDOWN_VOLTAGE` | `2800` | 软件关机电压（2600–3100） |
| `SHUTDOWN_TERM_ENABLE` | `0` | 高级：同时改电量计截止电压 |
| `GAUGE_TERM_VOLTAGE` | `2800` | 电量计截止电压（需上一项为 1） |
| `LOW_BATT_HOLD_ENABLE` / `_MODE` | `0` / `native` | 防超级省电开关 / 方式 |
| `DISPLAY_OC_RESTORE_ENABLE` | `0` | 亮屏/解锁自动跳板恢复超频刷新率开关 |
| `DISPLAY_OC_TARGET_HZ` / `_STEP_HZ` | `0` / `130` | 目标刷新率（`0`=自动取 `DISPLAY_MAX_HZ`）/ 跳板中间档 |
| `DISPLAY_OC_TRIGGER` / `_DELAY_MS` / `_STEP_GAP_MS` | `unlock` / `800` / `200` | 触发边沿（`unlock`/`wake`）/ 防指纹延迟（ms）/ 跳板间隔（ms） |
| `TOUCH_ENABLE` / `TOUCH_RATE` | `1` / `360` | 触控开关 / 基础采样率 |
| `MEDIA_VOLUME_STEPS` | `30` | 媒体音量档数（0=原厂） |
| `ZRAM_ENABLE` / `ZRAM_ALGO` | `0` / `zstd` | ZRAM 单开关算法驱动一体化：选 `lz4kds`/`lz4kd` 自动写入 KSU `preinit`，切回原厂算法或关闭自动清理还原；检测到外部独立 `lz4kds` 活跃时自动让渡（`rc=7`） |

5A PPS 温度档：`<41°C` 5000 mA、`41–42.9°C` 3000 mA、`>=43°C` 2000 mA。

</details>

<details>
<summary><b>点击展开：内核钩子（KO）与降级机制</b></summary>

- KO 由本仓库 `src/cvchg.c` 在 CI 中以 LLVM/kCFI + PAC/SCS 编译为 `bin/ko/6.6-android15-8-4k.ko`（KMI `6.6-android15-8-4k`、`ko_abi=10`，11 符号白名单零新增），并过 ELF/ABI/CRC 门禁校验；内核模块内部名仍为 `cvchg`。
- 加载闸门：`menghua_kmi_key` 解析 `uname -r` 并与 `/proc/version` 交叉核验 KMI，匹配才加载；加载后 `puc_stat` 需 `kprobe_ok=1` 且 `poisoned=0`，同时持续巡检 `svooc_canary` 与 `warm` 邻域金丝雀。
- 七个钩子：`full_hook`（满充票）、`ladder_hook`（阶梯末档）、`warm_hook`（WARM 44.0→49.5°C，保留 51.0°C+ 过温硬杀）、`pdo_hook`（UFCS PDO 就绪位自愈）、`svooc` 钩子组（`svooc_full_hook` / `svooc_warm_hook` 等）、`tfg_stat`（保护板电量计温度只读探针）、以及 Hook G `pps_unlock_55w`（`pps_ibat_target_ma` / `pps_unlock_stat`，免改 DTBO 5A PPS 运行期电芯 OCP 对齐）。
- 任一校验失败即 fail-closed 降级；停服、高温、拔线、卸载时原子还原。
- 降级行为：关闭全部钩子，PPS 4480 mV / 3A、UFCS ≤4500 mV、温控 43°C，不改配置文件。

| ColorOS | 内核 KMI | Root 方案 | 运行形态 | 说明 |
| :--- | :--- | :--- | :--- | :--- |
| 15 / 16 / 17 | `6.6-android15-8-4k` | KernelSU 或 Magisk | KO 全功能 | 自动加载内置 KO，启用满充票拦截、阶梯末档改写、WARM 放宽、PDO 自愈、SVOOC 协同与可选 Hook G 5A PPS |
| 15 / 16 / 17 | 同 KMI 的 6.6.x 小版本 OTA | KernelSU 或 Magisk | KO 全功能 | 按 KMI 匹配，小版本变化无需换 KO；探针异常时自动降级 |
| 15 / 16 / 17 | 同 KMI，但 `puc_stat` 探针异常（`kprobe_ok=0` / `poisoned=1`） | KernelSU 或 Magisk | 用户态降级 | 钩子关闭，按用户态包络控流；诊断页「运行模式」显示降级原因 |
| 其他 KMI（如 6.12 / android16） | 任意 | KernelSU 或 Magisk | 用户态降级 | 不加载 KO，PPS 4480 mV / 3A、UFCS ≤4500 mV、温控 43°C，充电照常 |
| 任意 | 任意 | 临时 root | 仅当次生效 | `V3.0.1` 已兼容刷入安装，但临时 Root 重启即失效，日常常驻仍推荐 KernelSU / Magisk |

充电策略要点：协议上 UFCS 目标 4560 mV、PPS 目标 4550 mV，UFCS / PPS / SuperVOOC 三协议协同控充，固定档 PD 默认让渡原厂（可按需开启 9V PD 有线提速 `WIRED_ICL`/`WIRED_FCC`）；旁路供电（PLC）开启时自动让渡并关闭钩子；SOC ≥ `SOC_CV_ONLY`（85%）或端压 ≥ `VBAT_CV_ONLY`（4560 mV）进入只降不升；`FAILSAFE` 触发降流并锁存 `CHG_DISABLE`，回落到 `FAILSAFE_RECOVER_MV` 或拔线解锁；控制器 10 分钟内连续 3 次异常退出（非 0 / 非 42）时看门狗自动清空强控、回退原厂并冷却 300 秒。

</details>

<details>
<summary><b>点击展开：其他实现要点</b></summary>

- **触控**：4 个 XML 开机 bind mount，严格 fail-closed——显式 `chmod 0644` / `chown 0:0` / `chcon u:object_r:vendor_configs_file:s0` 并 `ls -Z` 回读校验，任一失败即不挂载、保留原厂 XML（已移除 overlayfs 回退），结果写入 `.touch_overlay`；每 2 秒写采样率；按应用规则切换。
- **媒体音量**：写 `system.prop` 的 `ro.config.media_vol_steps = 档数 − 1`，需重启生效；`0` 不生成。
- **ZRAM**：单开关算法驱动一体化——安装包根目录绝不含 `preinit/`，CI 同树双变体编译 `c17`（ColorOS 17 / `6.6.118+`，绑定 `zs_lookup_class_index_oplus`）与 `c16`（ColorOS 15/16 / `6.6.89`，绑定 `zs_lookup_class_index`）两套独立导入/导出 CRC 变体 KO（均过七重门禁与 `__versions` 隔离校验），运行时按本机原厂下游模块符号 CRC 自动选包，无法确认即 Fail-Closed 拒绝；开启 ZRAM 并选 `lz4kds`/`lz4kd` 且通过软门禁后自动写入 `$MODDIR/preinit/` 并刷新 `ksud initrc`，切回原厂算法、关闭或卸载自动清理还原原厂；检测到外部独立 `lz4kds` 模块（如 `ace5pro-lz4kds-zram`）活跃时自动让渡防双加载（`rc=7`）。
- **防超级省电**：默认关闭；WebUI 有「备份 / 恢复原厂」；卸载时恢复原厂策略。
- **APK 外壳（`V2.5.2`）**：可选；启动时复制 `webroot/` 并注入 `window.ksu` 等价实现，支持 Edge-to-Edge 真沉浸透明状态栏/导航栏（自定义壁纸全屏穿透）、快捷磁贴、充电实时通知（含 `pd_boost` 与插电净放电方向标注）、文件选图（`onShowFileChooser`）、返回键统一顶层弹层/二级页栈与壁纸运行期热同步；需在管理器给「梦华工具箱」授权 root。壳版本独立（`apk/shell.prop`），仅壳代码变更时更新。
- **诊断**：显示运行模式与保护触发次数；「导出快照」把版本、KMI、配置、节点状态与最近日志打包到 Download。
- **发布**：推 `V*` tag 触发 `.github/workflows/release.yml`：预检 + 编译 KO（GKI 6.6 + ELF/ABI/CRC 门禁）与 Rust 静态主控 + 构建 APK + 白名单打包模块 ZIP + 发布 Release，并回写 `update.json` 与 `SHA256SUMS.txt`；`push` 到 `main` 或手动 `workflow_dispatch` 跑至构建/打包上传测试产物（不发 Release）；PR 跑预检与 KO / Rust 编译门禁。模块 ZIP 采用白名单打包并断言清单。

</details>

<details>
<summary><b>点击展开：近期更新摘要</b></summary>

> 完整记录见 [CHANGELOG.md](CHANGELOG.md) 与 [Releases](https://github.com/Menghua-ovo/ace5pro-menghua-tool/releases)。

- **V3.3.0**（2026-12-30，APK 壳同步升 `V2.5.2` / `20502`）：新增冰川硅碳电池「去虚标真健康度体检」（按需只读解析 `deep_spec,term_coeff` 与 `GAUGE_TERM_VOLTAGE` 生效值反推原始 SOH/FCC，兼容解容零偏移，并列展示双电芯独立电压差、Qmax、循环老化扣压 `FV_DEC` 与历史 CSV 积分趋势）；新增固定档 `PD(6)` 9V 有线提速（`WIRED_ICL` + `WIRED_FCC`，默认关闭、8000mV 门控、零 `.ko` 钩子）；新增核心节点与限流条「实时 Votable 选票透视抽屉」（20 节点白名单含 `*_NOT_ALLOW` 禁入票面 + 40+ 欧加中文白话字典 + 胜出选票置顶与一键复制快照）；补全 0–15 协议枚举并消除「协议旁路」文案歧义；Rust 主控拆分为 `webui/` 五子模块与 `uv_unlock.rs`，引入单 `epoll`（netlink + inotify + self-pipe）实现充电等待器待机零周期唤醒；修复夜间慢充时间输入漏冒号报错并支持数字键盘无冒号自动归一化；WebUI 壁纸顶栏改为首屏透明下滑渐显护底，APK 壳升级 `V2.5.2` 开启 Edge-to-Edge 真沉浸透明状态栏、修正嵌套弹层返回键优先级并统一插电净放电通知语义。
- **V3.2.0**（2026-12-29，APK 壳同步升 `V2.5.0` / `20500`）：底栏升级为「状态 / 充电 / 功能 / 诊断 / 设置」五页分级导航 + 19 个推入式二级详情页与「如何设置」白话指引（状态页单行紧凑 Hero 遥测、平铺充电通道 2×2 / 智能温控 2×2 高可读子卡并对齐顶栏，充电/功能按领域分块且专家调参 7 项全折叠，诊断页铺开充电会话曲线并合并日志/诊断包与维护重置，设置页解耦独立「检查更新」二级页并平铺关于/生态/鸣谢三卡）；新增独立「外观与主题」中心（自定义全局壁纸与首页状态卡独立背景图、交互式 Canvas 裁剪、一键「使用系统桌面壁纸」、纯黑 AMOLED 与高对比度文字）；ZRAM 升级为单开关算法驱动一体化内置 `lz4kds` 且扩展至 ColorOS 15/16/17 全系官包（双变体独立导入/导出 CRC 编译并通过 ColorOS 16 真机实证），修复 `NODEGRADE` 回切原厂配置覆写；默认开启亮屏 8A 快充与 55W PPS 自动适配；新增冲突模块一键只读体检与 5 步无倒计时引导向导；APK 壳补齐文件选图、返回键二级页联动与壁纸热同步。
- **V3.1.0**（2026-12-29）：首次内置零侵入纯源码 CI 编译 `lz4kds` ZRAM 侧载（默认关闭、6 项软门禁、`sddc_stat` 实时监控、独立仓自动让渡 `rc=7`）；新增自定义停充阈值 + PLC 旁路让渡 + 本次临时充满 100%、跨午夜夜间慢充调度、前台应用联动充电策略、本次协议互斥单选预设，以及 `adv_info` 多协议握手与链路阻抗诊断。
- **V3.0.1**（2026-12-28）：内核模块升级 `ko_abi=10`（同步上游 `v2.5.0` 七钩子，新增 Hook G 免改 DTBO 5A PPS 可选、双金丝雀巡检）；新增亮屏/解锁自动多级阶梯跳板恢复超频刷新率（通吃 DTBO OC 与 KO OC、息屏指纹秒解锁防漏触发）、第三方 `lz4kds` ZRAM 算法直选与独立模块自动让渡（`rc=7`）、临时 Root 安装脚本兜底、解容低电压防关机拦截与 `uvctl` 让渡、`stock_tail` 尾段 CSV；WebUI 全站统一自绘 `mx-sheet` 底部弹层（MIUIX 悬浮 + Material 3 贴底圆角，零可见原生 `<select>`），补齐电池扩展状态与 `KO_LAST_ERR` / `SVOOC_CANARY` 诊断告警。
- **V3.0.0**（2026-12-26）：主控迁移为纯 `std` Rust 静态二进制 `menghua_core`（aarch64-musl）；KO 升 `ko_abi=7` 并由 CI 编译 `bin/ko/6.6-android15-8-4k.ko`；开机自动检测 DTBO 能力并静默刷新 OTA 基线；诊断包双出口 + 统一脱敏 + 修复中文乱码 + 新增 `probe.txt`；触控 XML overlay 改 fail-closed；CSV 新旧双前缀兼容；APK 壳保持 V2.4.2（20402）不变。
- **V2.4.2**（2026-12-25）：一键脱敏诊断包（`diag_bundle` + 诊断页导出）；APK 壳下拉快捷磁贴（亮屏快充 / 4 档预设）与充电实时常驻通知；`WebChromeClient` logcat 转发与原生剪贴板桥接；温度越界提示美化；APK 壳更新至 V2.4.2（20402），V2.x 最终功能封版。
- **V2.4.1**（2026-12-24）：前端拆分为 12 个 ES 模块并接入 bun 1.4.5 确定性构建与 CI 校验；4 档一键场景预设 + 高级调参折叠；配置分享码升级为语义代号直读真值差量格式（40 白名单 / 24 受限字段隔离）；补齐 status 缺失的 11 个配置键；APK 壳无变更（20306）。
- **V2.4.0**（2026-12-22）：限流归因（状态页显示限流原因与投票来源）+ OTA 自检联动（DTBO 能力缓存、自检卡片、一键补刷）；APK 壳无变更（20306）。
- **V2.3.7**（2026-12-22）：安全与稳定性加固——亮屏快充 / FAILSAFE / 高温与旁路闸门收口，ZRAM / 看门狗 / DTBO 大端解析修复，卸载防误拆；含 APK 壳更新（20306）。
- **V2.3.6**（2026-12-21）：首次安装检测摘要与设置向导；模块包内置 APK 壳，壳版本独立。
- **V2.3.5**（2026-12-21）：修复 APK 更新后临时文件残留。
- **V2.3.4**（2026-12-21）：更新校验加严（强制 SHA-256、域名白名单）、下载进度与取消、APK 更新提示、模块包瘦身。
- **V2.3.3**（2026-12-20）：弹层返回键先关弹层再退出；合并 V2.3.0 以来更新日志。
- **V2.3.2**（2026-12-20）：状态页卡片直达设置；诊断页运行模式与快照导出；看门狗熔断；解容健康度建议。
- **V2.3.0**（2026-12-19）：设置页界面优化，检查更新独立成区。
- **V2.2.5**（2026-12-19）：在线更新（管理器 `updateJson` 提示 + WebUI / APK 检查更新与一键安装，root shell 后台 `curl` 下载并校验 SHA-256）。
- **V2.2.1**（2026-12-19）：KO 跟进上游 v2.2.0、KMI 匹配闸门、防超级省电双模式、解容默认行为调整、媒体音量新预设。
- **V2.1.1**（2026-12-10）：`PPS_55W_ENABLE` 改名 `PPS_5A_ENABLE`（自动迁移）；新增可选 APK 外壳（`com.menghua.ace5pro`）。
- **V2.1.0**（2026-12-10）：亮屏快充、解容双电压独立可调、触控按应用切换、应用选择器。
- **V2.0.0**（2026-12-08）：四页 WebUI、双风格、实时功率曲线、媒体音量、ZRAM、防超级省电。
- **V1.1.0**（2026-12-07）：MHT 品牌与触控整合。
- **V1.0.0**（2026-12-06）：首个发布版。

> 说明：`V2.2.0` / `V2.2.2` / `V2.2.3` / `V2.2.4` 仅有 git tag，没有对应 GitHub Release。

</details>

## 关联项目

一加 Ace 5 Pro（`PKR110`）系列 6 个开源仓库生态分工一览（选谁不踩坑）：

| 仓库 | 定位与版本 | 说明 / 协作与互斥规则 |
| :--- | :--- | :--- |
| [**`ace5pro-menghua-tool`**](https://github.com/Menghua-ovo/ace5pro-menghua-tool)（本仓） | **综合主入口** · `V3.3.0`（APK `V2.5.2`） | 一站式主力模块：Rust 静态主控（充电等待器 `epoll` 零周期唤醒）+ `cvchg.ko`（`ko_abi=10`）+ 五页分级 WebUI 与真沉浸壁纸中心；闭环控充、亮屏 8A、免 DTBO 55W PPS、固定档 9V PD 提速、硅碳真健康体检、实时选票透视、停充/夜间慢充/前台联动/协议互斥、高刷恢复、触控/音量、**单开关内置 `lz4kds`** 与冲突体检 |
| [**`ace5pro-dtbo-tweaker`**](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker) | **离线分区工具** · `v1.1.0` | 硬件级修改 DTBO：解锁满血 5A PPS、公版 UFCS 7A、SuperVOOC 阶梯与 30–200 Hz 刷新率超频；解锁态免禁 AVB。**与本仓深度协同**（DTBO 放开硬件上限，本仓接管闭环控流与高刷恢复）；**刷后严禁回锁 BL** |
| [**`ace5pro-lz4kds-zram`**](https://github.com/Menghua-ovo/ace5pro-lz4kds-zram) | **独立 ZRAM 侧载仓** · `v1.1.0` | 纯源码 CI 编译 GPL-2.0 `LZ4KDS + SDDC` KSU `preinit` 模块（ColorOS 15/16/17 双变体 CRC 自动选包）；面向**不需要整套工具箱、仅需轻量独立 ZRAM 压缩**的用户。与本仓内置单开关 `lz4kds` **自动互斥让渡（`rc=7` 不双加载）** |
| [**`ace5pro-pps5a-ko`**](https://github.com/Menghua-ovo/ace5pro-pps5a-ko) | **研究归档**（停更 · `v0.4`） | 原厂 3A DTBO 免改分区 5A PPS 早期 25 项可逆写入 PoC 实证归档（日常请直接用本仓 Hook G）；**严禁与本仓 `cvchg.ko` 或上游 `op13-cvchg` 同时加载** |
| [`Ace5Pro-Touch-Module`](https://github.com/Menghua-ovo/Ace5Pro-Touch-Module) | **历史归档**（停更 · `V1.1.1`） | 早期独立触控采样率模块，全部功能已并入本仓 |
| [`ace5pro-dtbo-charging-tweaker`](https://github.com/Menghua-ovo/ace5pro-dtbo-charging-tweaker) | **历史归档**（停更 · `v1.0.0`） | 早期仅充电 DTBO 修改工具，已由 `ace5pro-dtbo-tweaker` 取代 |

- **官方 100W 私有 UFCS**（`ufcs_charge_oplus_strategy`）：原厂 9100 mA / 阈值 10500 mA，约 11V/9.1A，**不需要改 dtbo**。
- **公版 / 第三方 UFCS**（`ufcs_charge_third_strategy`）：原厂阈值 5400 mA、阶梯 3000 mA 起，工具箱改为阈值 7500 mA、阶梯 7000 mA 起。两条路径独立，工具箱只改 third，不碰 oplus。

更多文档：[apk/README.md](apk/README.md)（APK 外壳架构、构建与已知限制）· [dtbo/README.md](dtbo/README.md)（DTBO 说明与 AVB 风险）· [CHANGELOG.md](CHANGELOG.md) · [AGENTS.md](AGENTS.md)（开发约定与红线）

## 致谢

- [**枫落1911**](https://github.com/aapplle) — 上游项目 [`aapplle/op13-cvchg`](https://github.com/aapplle/op13-cvchg)（GPL-2.0）作者。本模块恒压充电部分基于该项目适配，内置 `cvchg.ko` 亦同步自上游；同时感谢其在模块迭代与更新上提供的建议。
- [**WASD_Destroy**](https://github.com/WASDDestroy) — 感谢在开发过程中提供的技术支持，以及对部分功能给予的实现思路与启发。

## 开源协议

本项目基于 [GNU GPL-2.0](./LICENSE) 开源。

## 反馈与交流

- **开发与维护**：GitHub [**@Menghua-ovo**](https://github.com/Menghua-ovo) / 酷安 [**@使一颗心免于哀伤_**](https://www.coolapk.com/u/2890594)。
- **提 Issue（首选）**：请附带机型与 ColorOS 版本、`uname -r`、`cat /sys/module/cvchg/parameters/puc_stat`、`/data/adb/modules/menghua_ace5pro/logs/menghua_ace5pro.log` 与同目录 CSV、诊断页「导出诊断包 / 快照」压缩包，以及问题复现步骤。
- **开源交流群**：QQ 群 [**Project MHT**](https://qm.qq.com/q/8QIkbbEARG)（群号 `1139289736`），欢迎反馈问题、交流使用经验。
