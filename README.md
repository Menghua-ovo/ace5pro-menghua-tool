<div align="center">

<h1>梦华 Ace 5 Pro 工具箱</h1>

<p><b>Menghua Tool for Ace 5 Pro · MHT</b></p>

<p>一加 Ace 5 Pro（PKR110）的 KernelSU / Magisk 模块：恒压充电、5A PPS、公版 UFCS 7A、亮屏快充、解容、触控采样率、媒体音量、ZRAM 与 2% 防超级省电，附带四页 WebUI 与可选 APK 外壳。</p>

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
> 5A PPS、公版 UFCS 7A 与刷新率 OC 依赖配套 [ace5pro-dtbo-tweaker](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker) 生成的修改版 DTBO；未刷 DTBO 时 PPS 保持原机 3A，其余功能正常。官方 100W 私有 UFCS 走 oplus 路径，不受影响、也不需要改 DTBO。

## 核心功能

| 分类 | 功能 | 说明 | 状态 / 前提 |
| :--- | :--- | :--- | :--- |
| 🦀 核心 | Rust 静态主控 | `menghua_core` 纯 `std` 静态二进制（aarch64-musl，零外部 crate）替代 V2.x Shell 主控；`service.sh` / `post-fs-data.sh` / `uninstall.sh` 为薄包装 | 内置 |
| ⚡ 充电 | 闭环恒压充电 | `SETPOINT` 4300–4585 mV，PID 三参可调 | 默认开启 |
| | 解锁 5A PPS | 原机 3A / 约 33W → 5A / 约 55W | 需修改版 DTBO，`PPS_5A_ENABLE=1` |
| | 公版 UFCS 7A | third 路径 7000 mA 起，阈值 7500 mA | 需修改版 DTBO |
| | 亮屏快充 | 接管 `WIRED_FCC`，亮屏 / 息屏上限可调 | 默认关闭 |
| | 闭环温控 | 目标 30–50°C（默认 50°C）；≥50°C 交还原厂，≤48°C 恢复 | 默认开启 |
| | 过压三重保护 | `VOLT_MAX` → `HARD_RED` → `FAILSAFE` 锁存 `CHG_DISABLE` | 内置 |
| | 协议独立开关 | UFCS / VOOC / PPS 可单独关闭 | 不可全关 |
| 🔋 电源 | 解容 | 默认只改软件关机电压（2800 mV）；电量计截止电压为高级选项 | `SHUTDOWN_ENABLE=1` |
| | 防超级省电 | native 原生策略 / dumpsys 电量伪装（≤2% 时） | 默认关闭 |
| 👆 触控 | 采样率 | 120 / 240 / 360 Hz 快捷 + 60–1000 Hz 自定义 | 采样率约 2 秒内实时生效；XML 挂载开关切换后需重启 |
| | 按应用切换 | 全局档 + 应用规则，可增删改 | `TOUCH_AUTO_SWITCH` |
| 🔊 音频 | 媒体音量 | 原厂 / 适中（30）/ 均衡（50）/ 自定义 5–100 阶 | 写 `system.prop`，重启生效 |
| 🧠 内存 | ZRAM | 算法自动检测，容量 256–32768 MB | 默认关闭，开机一次性应用 |
| 🎨 界面 | WebUI | 状态 / 配置 / 诊断 / 设置四页，MIUIX / Material 3 双风格 | 内置 |
| 📱 外壳 | APK | 可选桌面入口，启动时复制 `webroot/` 并注入 `window.ksu` 等价实现 | 需在管理器授权 root |
| 🧩 DTBO | 开机能力自动检测 | 读取设备树判定 5A PPS / 公版 UFCS 7A / 激活面板刷新率，写 `logs/.dtbo_caps` 并静默刷新 `logs/.ota_baseline` | 需修改版 DTBO 才解锁 |
| 🩺 诊断 | 运行模式 / 限流归因 / OTA 自检 / 快照导出 / 脱敏诊断包 | 区分内核钩子、用户态降级、FAILSAFE、看门狗熔断；诊断包含 `status` / `probe` / 配置 / 日志 / 最近 CSV | 内置 |

## 界面预览

<table>
  <tr>
    <td align="center">
      <img src="docs/images/webui-overview.png" width="220" alt="状态页" /><br />
      <sub><b>状态页</b> · 充电功率曲线与模块生效状态</sub>
    </td>
    <td align="center">
      <img src="docs/images/webui-tuning.png" width="220" alt="配置页" /><br />
      <sub><b>配置页</b> · 协议开关与 5A PPS</sub>
    </td>
  </tr>
  <tr>
    <td align="center">
      <img src="docs/images/webui-diag.png" width="220" alt="诊断页" /><br />
      <sub><b>诊断页</b> · 运行模式与内核钩子</sub>
    </td>
    <td align="center">
      <img src="docs/images/webui-settings.png" width="220" alt="设置页" /><br />
      <sub><b>设置页</b> · 主题 / 风格 / 强调色</sub>
    </td>
  </tr>
</table>

## 环境要求

| 项目 | 实际要求 / 实测状态 |
| :--- | :--- |
| **适配机型** | 一加 Ace 5 Pro（PKR110）；ColorOS 15–17（Android 15+，`arm64-v8a`） |
| **Root 方案** | KernelSU 或 Magisk；临时 root 不支持（重启失效），越狱 root 未测试 |
| **内核 KMI** | `6.6-android15-8-4k` 自动匹配并加载内置 KO；其他 KMI 自动降级纯用户态，充电照常 |
| **安全状态** | 模块不修改系统分区（运行时生效），实测支持 SELinux Enforcing（仓库未要求关闭 SELinux）；修改版 DTBO 在当前 PKR110 固件下无需禁用 AVB，但刷后严禁回锁 Bootloader |
| **前置依赖** | 无需元模块；在线更新需 `curl` 或 busybox `wget`（KernelSU 自带 busybox；Magisk 的 busybox 在 `/data/adb/magisk/busybox`） |
| **冲突** | 不要与 byby 等电池 / 充电模块、上游 `op13-cvchg` 同时启用 |

## 安装与使用

1. 前往 [Releases](https://github.com/Menghua-ovo/ace5pro-menghua-tool/releases/latest) 下载模块包 `ace5pro-menghua-tool-<版本>.zip`（不要下载自动生成的 `Source code` 源码包）。
2. 在 KernelSU / Magisk 中刷入并重启；也可在 WebUI / APK 设置页点「检查更新」一键下载安装（管理器 `updateJson` 也会提示）。
3. 首次打开 WebUI 会进入设置向导（每项 15 秒，不选按默认继续）；模块包已内置 APK 壳，可在向导里一键安装 / 更新（独立资产：`menghua-ace5pro-toolbox-<版本>.apk`）。
4. 需要 5A PPS / 公版 UFCS 7A 时，先按配套 DTBO 工具箱生成并刷入修改版 DTBO，再回来开启对应开关。
5. 验证是否生效：
   - `uname -r` 确认内核 KMI；
   - `cat /sys/module/cvchg/parameters/puc_stat` 应为 `kprobe_ok=1` 且 `poisoned=0`；
   - WebUI 诊断页「运行模式」显示内核钩子即全功能；显示用户态降级 / FAILSAFE / 看门狗熔断时按提示排查；
   - 日志在 `/data/adb/modules/menghua_ace5pro/logs/menghua_ace5pro.log`。

> [!NOTE]
> 在线更新的 SHA-256 与下载地址来自同一份 `update.json`，可防传输 / CDN 篡改，但不能防仓库账号被攻破；介意的话请只信任官方 Release 并自行核对 SHA-256（根目录 [SHA256SUMS.txt](SHA256SUMS.txt) 记录当前版本的模块包与 APK 校验值）。

> [!TIP]
> 覆盖升级会保留 `menghua_ace5pro.conf` 与 `logs/`，安装脚本会自动迁移旧 `PKR110-menghuaovo` / `cvchg` 配置并合并旧触控模块。首次使用建议先在诊断页「导出快照」，出问题时可对照回看。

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
| 越狱 root / 临时 root 能用吗？ | 依赖 KernelSU / Magisk 模块加载；临时 root 重启即失效，越狱 root 未测试 |
| 会和 byby 的电池 / 充电模块冲突吗？ | 会，都改充电 votable / 温控，二选一 |
| 会和上游 `op13-cvchg` 模块冲突吗？ | 会。两者内核模块内部名同为 `cvchg`（`/sys/module/cvchg`），不要同时刷入或加载；安装脚本会迁移旧 `cvchg` 模块，`service.sh` 若检测到并存会在日志里告警 |
| 需要元模块吗？ | 不需要，普通 KernelSU / Magisk 模块直接刷 |
| 亮屏快充怎么开？ | 配置页往下滑 →「亮屏快充」；默认亮屏上限 8000 mA、息屏 13700 mA |
| 解容到底改哪两个电压？ | 默认只改软件关机电压（2800 mV）；打开「高级：同时修改电量计截止电压」才同时改电量计截止电压（TERM）。范围 2600–3100 mV |
| 媒体音量怎么恢复原厂？ | 选「原厂」= `MEDIA_VOLUME_STEPS=0`，不做修改，沿用系统默认 15 阶 |
| 触控和游戏助手打架？ | 模块全局 / 按应用规则都会写采样率，和游戏助手同时写时后写生效；建议关掉游戏助手的触控优化，用模块统一管理 |
| 屏幕刷新率能超频吗？ | 本模块不做，用 [DTBO 工具箱](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker) |
| 80% 以后变慢正常吗？ | 正常。进入恒压阶段电流自然收；85% 后模块只降不升，50°C 交还原厂 |
| 低温和 SuperVOOC 充得慢，是模块限流吗？ | SuperVOOC 默认交还原厂，模块不参与；低温下电池内阻升高、恒压点提前，电流自然掉。模块的 50°C 温控目标不是这里瓶颈 |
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
| `PPS_5A_ENABLE` | `1` | 开启 5A PPS（需 dtbo）；`0` 封顶 3000 mA |
| `PPS_CAP_MAX` | `5000` | PPS 请求上限 |
| `CAP_MAX` | `13700` | 全局电流上限 |
| `SETPOINT` / `PPS_SETPOINT` | `4560` / `4550` | 恒压目标（单芯 mV） |
| `THERMAL_TARGET` | `500` | 温控目标 50.0°C |
| `ENGAGE_MAX_TEMP` / `ENGAGE_RESUME_TEMP` | `500` / `480` | 高温交还 / 恢复门限 |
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

5A PPS 温度档：`<41°C` 5000 mA、`41–42.9°C` 3000 mA、`>=43°C` 2000 mA。

</details>

<details>
<summary><b>点击展开：内核钩子（KO）与降级机制</b></summary>

- KO 由本仓库 `src/cvchg.c` 在 CI 中以 LLVM/kCFI + PAC/SCS 编译为 `bin/ko/6.6-android15-8-4k.ko`（KMI `6.6-android15-8-4k`、`ko_abi=7`），并过 ELF/ABI/CRC 门禁校验；内核模块内部名仍为 `cvchg`。
- 加载闸门：`menghua_kmi_key` 解析 `uname -r` 得到 KMI，匹配才加载；加载后 `puc_stat` 需 `kprobe_ok=1` 且 `poisoned=0`。
- 六个钩子：`full_hook`（满充票）、`ladder_hook`（阶梯末档）、`warm_hook`（WARM 44→50°C）、`pdo_hook`（UFCS PDO 就绪位自愈）、`svooc_full_hook`（SVOOC 满充）、`svooc_warm_hook`（SVOOC 温控）。
- 任一校验失败即 fail-closed 降级；停服、高温、拔线、卸载时原子还原。
- 降级行为：关闭全部钩子，PPS 4480 mV / 3A、UFCS ≤4500 mV、温控 43°C，不改配置文件。

| ColorOS | 内核 KMI | Root 方案 | 运行形态 | 说明 |
| :--- | :--- | :--- | :--- | :--- |
| 15 / 16 / 17 | `6.6-android15-8-4k` | KernelSU 或 Magisk | KO 全功能 | 自动加载内置 KO，启用满充票拦截、阶梯末档改写、WARM 放宽、PDO 自愈 |
| 15 / 16 / 17 | 同 KMI 的 6.6.x 小版本 OTA | KernelSU 或 Magisk | KO 全功能 | 按 KMI 匹配，小版本变化无需换 KO；探针异常时自动降级 |
| 15 / 16 / 17 | 同 KMI，但 `puc_stat` 探针异常（`kprobe_ok=0` / `poisoned=1`） | KernelSU 或 Magisk | 用户态降级 | 钩子关闭，按用户态包络控流；诊断页「运行模式」显示降级原因 |
| 其他 KMI（如 6.12 / android16） | 任意 | KernelSU 或 Magisk | 用户态降级 | 不加载 KO，PPS 4480 mV / 3A、UFCS ≤4500 mV、温控 43°C，充电照常 |
| 任意 | 任意 | 临时 root | 不支持 | 依赖模块加载，重启失效 |

充电策略要点：协议上 UFCS 目标 4560 mV、PPS 目标 4550 mV，SVOOC / PD 默认让渡原厂，旁路供电（PLC）开启时自动让渡并关闭钩子；SOC ≥ `SOC_CV_ONLY`（85%）或端压 ≥ `VBAT_CV_ONLY`（4560 mV）进入只降不升；`FAILSAFE` 触发降流并锁存 `CHG_DISABLE`，回落到 `FAILSAFE_RECOVER_MV` 或拔线解锁；控制器 10 分钟内连续 3 次异常退出（非 0 / 非 42）时看门狗自动清空强控、回退原厂并冷却 300 秒。

</details>

<details>
<summary><b>点击展开：其他实现要点</b></summary>

- **触控**：4 个 XML 开机 bind mount，严格 fail-closed——显式 `chmod 0644` / `chown 0:0` / `chcon u:object_r:vendor_configs_file:s0` 并 `ls -Z` 回读校验，任一失败即不挂载、保留原厂 XML（已移除 overlayfs 回退），结果写入 `.touch_overlay`；每 2 秒写采样率；按应用规则切换。
- **媒体音量**：写 `system.prop` 的 `ro.config.media_vol_steps = 档数 − 1`，需重启生效；`0` 不生成。
- **ZRAM**：开机一次性应用；算法从本机 `comp_algorithm` 实时读取；卸载恢复默认。
- **防超级省电**：默认关闭；WebUI 有「备份 / 恢复原厂」；卸载时恢复原厂策略。
- **APK 外壳**：可选；启动时复制 `webroot/` 并注入 `window.ksu` 等价实现；需在管理器给「梦华工具箱」授权 root。壳版本独立（`apk/shell.prop`），模块更新不会触发 APK 更新提示。
- **诊断**：显示运行模式与保护触发次数；「导出快照」把版本、KMI、配置、节点状态与最近日志打包到 Download。
- **发布**：推 `V*` tag 触发 `.github/workflows/release.yml`：预检 + 构建 APK + 打包模块 ZIP + 发布 Release，并更新 `update.json`；手动 `workflow_dispatch` 只跑到构建/打包；普通 push / PR 只跑预检。模块 ZIP 采用白名单打包并断言清单。

</details>

<details>
<summary><b>点击展开：近期更新摘要</b></summary>

> 完整记录见 [CHANGELOG.md](CHANGELOG.md) 与 [Releases](https://github.com/Menghua-ovo/ace5pro-menghua-tool/releases)。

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

| 仓库 | 说明 |
| :--- | :--- |
| [`ace5pro-dtbo-tweaker`](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker) | 修改 DTBO：5A PPS / 公版 UFCS 7A 阈值与阶梯、刷新率 OC。修改后会重建 FDT 并把 vbmeta 重摆到 4096 对齐位置，当前 PKR110 固件下无需禁用 AVB |
| [`Ace5Pro-Touch-Module`](https://github.com/Menghua-ovo/Ace5Pro-Touch-Module) | 已归档：触控功能已并入本仓库 |
| [`ace5pro-dtbo-charging-tweaker`](https://github.com/Menghua-ovo/ace5pro-dtbo-charging-tweaker) | 已归档：已停止更新，请使用 `ace5pro-dtbo-tweaker` |

- **官方 100W 私有 UFCS**（`ufcs_charge_oplus_strategy`）：原厂 9100 mA / 阈值 10500 mA，约 11V/9.1A，**不需要改 dtbo**。
- **公版 / 第三方 UFCS**（`ufcs_charge_third_strategy`）：原厂阈值 5400 mA、阶梯 3000 mA 起，工具箱改为阈值 7500 mA、阶梯 7000 mA 起。两条路径独立，工具箱只改 third，不碰 oplus。

更多文档：[apk/README.md](apk/README.md)（APK 外壳架构、构建与已知限制）· [dtbo/README.md](dtbo/README.md)（DTBO 说明与 AVB 风险）· [CHANGELOG.md](CHANGELOG.md) · [AGENTS.md](AGENTS.md)（开发约定与红线）

**致谢**：恒压充电部分基于 [`aapplle/op13-cvchg`](https://github.com/aapplle/op13-cvchg)（GPL-2.0）适配，内置 KO 亦来自上游。

## 开源协议

本项目基于 [GNU GPL-2.0](./LICENSE) 开源。

## 反馈

提 Issue 请附带：机型与 ColorOS 版本、`uname -r`、`cat /sys/module/cvchg/parameters/puc_stat`、`/data/adb/modules/menghua_ace5pro/logs/menghua_ace5pro.log` 与同目录 CSV、诊断页「导出快照」压缩包，以及问题复现步骤。

开源交流群：QQ 群 [**Project MHT**](https://qm.qq.com/q/8QIkbbEARG)（群号 `1139289736`），欢迎反馈问题、交流使用经验；提 Issue 仍是首选的反馈方式。
