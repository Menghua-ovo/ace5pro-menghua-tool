# AGENTS.md

本文件写给在本仓库里工作的 AI 代理。先读这里，再读具体文档。

## 项目一句话

**梦华萤律 · Menghua Tempo**（模块 `id=menghua_tempo`，原「梦华 Ace 5 Pro 工具箱」`menghua_ace5pro`；正式仓库 `Menghua-ovo/menghua-tempo`）：欧加系（一加 / OPPO / 真我）充电管理与系统调校 KernelSU / APatch / Magisk 模块，**一加 Ace 5 Pro（`PKR110`）旗舰深度定制**。
采用「`PKR110` 深度定制 + 欧加 `oplus_chg` 54+ 机型运行时 `sysfs + Device Tree` 自动标定」双层架构：提供 5-KMI `cvchg.ko`（`ko_abi=10`）闭环恒压与温控（UFCS / PPS / SuperVOOC）、免改 DTBO 5A PPS（Hook G，或搭配离线硬件破限工具 **萤律 DTBO** 修改版 DTBO 解锁 5A PPS / 公版 UFCS 7A / 双模高刷）、固定档 9V PD 有线提速、自定义停充与夜间慢充、前台应用联动、本次协议互斥预设、亮屏 8A 快充、硅碳电池去虚标真健康反推、20 节点实时 Votable 选票透视、解容、亮屏/解锁自动恢复超频刷新率、触控采样率、媒体音量、通用 ZRAM（及 `PKR110` 物理硬锁专属内置双变体 `lz4kds` 单开关侧载与跨大版本 OTA 自愈）、防超级省电，附带 `5+21` 页 Schema 驱动分级 WebUI（默认「萤律青」主题与自定义双壁纸）及可选桌面客户端 **「萤律」**（`com.menghua.tempo`）。

## 硬约束（红线，不要破）

1. **不修改系统分区**。模块全部运行时生效（sysfs / procfs / votable / setprop / bind mount / insmod / KSU `preinit`）。
   唯一涉及分区修改的是解锁满血 5A PPS 阶梯 / 公版 UFCS 7A / 静态刷新率超频档位所需的修改版 `dtbo`，那是**独立离线项目「萤律 DTBO」**（`ace5pro-dtbo-tweaker`，仅限 `PKR110`），不在本仓库（5A PPS 本模块已内置免改 DTBO 内核 Hook G 默认自动适配）。
2. **安全优先（Fail-Closed）与高危驱动物理硬锁**：
   - `宁可降级成纯用户态控流，也不能在不确定的情况下写内核内存`。内核钩子定位、KMI 交叉核验或金丝雀巡检失败一律 fail-closed 自动降级（`RUN_MODE=user_fallback` / `KO_FALLBACK=1`）。
   - 任何功能（含亮屏快充 `WIRED_FCC` 与固定档 9V PD 提速）不得绕过高温退回（≥49.5°C 交还原厂、保留 51.0°C+ 硬件硬杀）、旁路供电（PLC）、原厂安全禁充选票或过压锁存（FAILSAFE `CHG_DISABLE=1`）保护。
   - **机型与 CRC 物理硬锁**：内置双变体 `lz4kds` ZRAM `.ko` `preinit` 侧载与 `24811` 静态 TP 防断触 XML **严格锁死一加 Ace 5 Pro（`PKR110`）与精确内核符号 CRC**，外机必须自动跳过并在前端收敛，严禁放开跨机侧载。
3. **关闭充控 100% 免打扰**：`CHARGE_ENABLE=0` 时必须热释放全部充电节点、卸载 `cvchg.ko`，且主页所有充电 / KO / KMI 相关告警 100% 静默免打扰；其余独立系统功能按各自开关独立运行。
4. **已发布的 Release 不可变**：资产、tag 都锁死。tag 名用过后永久占用，**不要删 release 再重建**。要修只能升 `versionCode` 发新 release。
5. **不要改 `module.yaml` 的结构**，它和 KSU 门户审核绑定。
6. **不要改内核模块内部名 `cvchg`**：主控与脚本固定读写 `/sys/module/cvchg/parameters`（需保持与上游 `op13-cvchg` 同名模块的冲突检测）。
7. **不改 `module.prop` 的 description 风格**：不用括号（中文圆括号与英文括号均禁止）。
8. **不动 hosts、不改系统与网络代理配置**；未经明确确认，不主动 `git commit` / `git push` / 打 tag / 重启设备；ADB 调试一加 Ace 5 Pro 必须显式锁定 `adb -s f07ebc6`（严禁误碰并连设备）。
9. **签名与更新安全**：保持 `apk/menghua.jks` 签名密钥不变（禁止硬编码签名默认口令，禁止静默重新生成 keystore）；在线更新强制校验 64 位 SHA-256 与域名白名单，严禁裸拼 URL 进 root shell；脱敏诊断包新增内容必须 100% 走 `redact_text()`，严禁泄露序列号、IMEI、MAC 或第三方用户隐私包名。

## 目录地图

```text
module.prop                   模块元信息（id=menghua_tempo / name=梦华萤律 / version / versionCode）
module.yaml                   KSU 门户索引（schemaVersion 1）
update.json                   在线更新清单（含模块与「萤律」APK 独立版本及 SHA-256；打 Tag 后由 CI 回写 main）
customize.sh                  安装脚本：兼容性检测、幂等三源无损搬家（menghua_tempo / menghua_ace5pro / PKR110-menghuaovo）、自动卸旧壳 com.menghua.ace5pro、外部模块冲突分域避让
action.sh                     管理器模块卡片「操作」按钮入口：实时体检摘要 + 拉起/补装「萤律」APK
service.sh                    开机服务薄包装：exec bin/menghua_core service
post-fs-data.sh               启动早期薄包装：exec bin/menghua_core post-fs-data
uninstall.sh                  卸载清理薄包装：exec bin/menghua_core uninstall
menghua_tempo.conf            默认配置（所有可调项，首次安装与缺键回退基准）
README.md                     默认英文版项目说明（进模块 ZIP 与 module.yaml description）
README_CN.md                  完整简体中文版项目说明（仅留仓库根供 GitHub 浏览，严禁加入 ZIP 打包白名单）
banner_custom.jpg             管理器模块横幅图
bin/menghua_core              Rust 静态主控（纯 std、aarch64-musl、零外部 crate；CI 注入 ZIP，不入仓库）
bin/menghua_tempo_webui.sh    WebUI 后端薄包装：exec bin/menghua_core webui "$@"（保留 menghua_ace5pro_webui.sh 过渡兼容）
bin/ko/<kmi>.ko               CI 由 src/cvchg.c 编译注入 ZIP 的 5-KMI 内核模块（ko_abi=10，不入仓库）
lib/zram/oplus_bsp_*.ko       CI 编译注入 ZIP 的 PKR110 专属 c17/c16 双变体 LZ4KDS KO（默认不启用、不打包 preinit/）
webroot/                      WebUI 运行产物（index.html / app.js / style.css / material.css）
webroot-src/                  前端 ES 模块源码（含 js/registry.js Schema 注册表与 js/selftest.mjs，bun 构建为 webroot/app.js，不进发布 ZIP）
src/rust/                     Rust 主控源码（Cargo.toml 零依赖；含 device.rs 多机型 DT 标定、batt_health.rs 真健康反推、event_wait.rs epoll 零唤醒、display_oc.rs 高刷恢复、zram_lz4kds.rs 内置侧载与跨版本自愈、uv_unlock.rs 解容、bundle.rs 脱敏诊断包、webui/ 五子模块与 tests.rs 单测）
src/cvchg.c                   KO 源码（GPL-2.0-only，CVCHG_KO_ABI=10，同步上游安全加固）
src/cvchg.symvers             真机实证 CRC 覆盖表
src/legacy-shell-v242/        旧 V2.4.2 Shell 归档（不进发布 ZIP）
apk/                          「萤律」Android 原生桌面客户端（com.menghua.tempo，shell.prop 独立版本 V2.5.5 + build.py，无 Gradle）
tools/                        构建/ELF 门禁脚本（gen_symvers / verify_ko_elf / verify_zram_ko 等，不进发布 ZIP）
touch/                        PKR110（24811）专属触控防断触 XML（外机自动跳过挂载）
docs/images/                  README 图标、萤翼双态 SVG 装饰与界面预览截图（不进发布 ZIP）
dtbo/                         早期 DTBO 说明文档，不含镜像（完整功能见独立仓「萤律 DTBO」ace5pro-dtbo-tweaker，不进发布 ZIP）
.github/workflows/            release.yml：预检 + 编译 5-KMI KO / 双变体 ZRAM KO / Rust / APK + 白名单打包 + 发布 Release
```

## 常用命令

### 模块包

推 tag（`V*`）触发 `.github/workflows/release.yml`，或推送 `main` / 手动 `workflow_dispatch` 构建测试产物。
- 发布附件统一为无单机型后缀的 **`menghua-tempo-<version>.zip`** 与 **`menghua-tempo-<version>.apk`**。
- 模块 ZIP **内置** `apk/menghua_tempo.apk` 与 `apk/version`（取自 `apk/shell.prop` 的 `versionCode`），供首次向导或 WebUI 设置页一键安装 / 升级 / 卸载桌面入口。
- `.github/workflows/release.yml` 采用严格白名单打包并断言 ZIP 清单（`.github/`、`docs/`、`assets/`、`tools/`、`dtbo/`、`apk/` 源码、`webroot-src/`、`src/`、`*.zip`、`module.yaml`、`update.json`、`SHA256SUMS.txt` 等均不进模块 ZIP，且安装包根目录严禁包含 `preinit/`）。

### 「萤律」APK（`com.menghua.tempo`）

```bash
# 需要 ANDROID_HOME / ANDROID_SDK_ROOT（含 build-tools 与 platforms）+ JDK 17 + Pillow
# 必须提供环境变量 KS_PASS（正式构建禁止默认弱口令）；可选 KS_ALIAS、KS_PATH
python3 apk/build.py
```

- APK 壳版本由 `apk/shell.prop` 独立维护（当前 `V2.5.5` / `20505`），仅在壳代码/资源变化时递增；签名密钥沿用 `apk/menghua.jks`。
- 包含 6 项桌面级原生能力：`2×2` 零轮询状态小组件（`TempoWidgetProvider`，`updatePeriodMillis=0`）、长按桌面图标 `App Shortcuts`（`128-bit` `shortcut_token` 鉴权）、下拉「萤律充电」快捷磁贴（防连点锁）、插电双动态切档按钮 + 停充进度条 + 简洁/详细双态常驻通知、拔线一行静音快充小战报、纯原生 `TempoShareProvider` 诊断包与 Canvas 电池体检长图系统分享（`shareImageBase64`）及本机应用真实彩色图标，以及 Android 14+ `OnBackAnimationCallback` 预测性返回桥接。

### KO（5-KMI 内核钩子矩阵与 PKR110 双变体 ZRAM KO）

- `cvchg.ko`（`ko_abi=10`，内部模块名恒为 `cvchg`）由 CI 并行编译 5 套 GKI KMI：
  - **Production（必需）**：`6.6-android15-8-4k`、`6.12-android16-6-4k`、`6.12-android16-5-4k`
  - **Experimental（可选）**：`6.1-android14-11-4k`、`6.18-android17-5-4k`
  - 全部需过 `tools/verify_ko_elf.py` ELF/ABI/11 符号白名单/全非零 CRC（含 `6.12+` `__version_ext_crcs`）门禁；运行期由 `menghua_kmi_key` 解析 `uname -r` 并与 `/proc/version` 交叉核验，加载后需 `puc_stat` 满足 `kprobe_ok=1` 且 `poisoned=0`（同时持续巡检 `svooc_canary=0` 与 `warm` 邻域金丝雀）。
- 内置 ZRAM `oplus_bsp_hybridswap_zram_{c17,c16}.ko` 仅驻留模块 `lib/zram/`，物理锁死 `PKR110` + 原生 KSU `preinit` + 下游符号 CRC 精确匹配；跨 ColorOS 大版本 OTA 后由 `reconcile_builtin_preinit_on_boot` 在开机自动检测陈旧变体并自愈替换或 Fail-Closed 清理。

### 语法与预检

```bash
# Shell：优先用 mksh -n（与 Android /system/bin/sh 一致），宿主机无 mksh 再回退 sh -n
SH_BIN=$(command -v mksh || command -v sh)
for f in customize.sh action.sh service.sh post-fs-data.sh uninstall.sh lib/*.sh bin/*.sh META-INF/com/google/android/update-binary; do
  [ -f "$f" ] || continue
  "$SH_BIN" -n "$f" || exit 1
done

# WebUI：确定性重建 + 离线自测 + 语法（CI 会校验 webroot/app.js 与 webroot-src 一致）
bun webroot-src/build.mjs
bun webroot-src/js/selftest.mjs
node --check webroot/app.js

# Rust（WSL 下建议显式指定 CARGO_TARGET_DIR=/tmp/mht_target 避免仓库内残留 target/）：
# 零外部依赖 + Clippy(-D warnings) + 全量单测
cargo clippy --all-targets -- -D warnings
cargo test -- --nocapture
# 发布门禁：menghua_core stripped 静态二进制 < 1.8 MiB（1887436 bytes）；Cargo.toml 严禁 panic = "abort"

# 元数据
python3 -m json.tool update.json >/dev/null
```

## 踩坑清单

- **Android `/system/bin/sh` 是 `mksh`，32 位有符号整数（上限 `2,147,483,647`）**：
  - 10 位 Unix 秒时间戳（`date +%s`）会撞 `is_num()` 的 9 位限制；所有计时差值一律改用 `/proc/uptime` 单调时钟。
  - ZRAM `>= 2048 MB` 时 `$((size_mb * 1048576))` 会溢出成 0 或负数，写 `disksize` 必须用 `${size_mb}M` 或 `awk`。
- **Device Tree `u32` 是大端序（Big-Endian）**：ARM64 主机直接 `od -An -tu4` 会按小端读出乱码并溢出，必须按大端字节序解析；且禁止硬编码 `fragment@79`（ColorOS 15 与 16/17 编号偏移 +6）。
- **`android.jar` 没有 `LambdaMetafactory`**：APK 里的 Java 只能用匿名内部类（`-source 8 -target 8`），严禁写 lambda；严禁引入 AndroidX / 第三方依赖。
- **WebView 系统大字号防二次暴涨**：APK `WebSettings` 必须锁死 `setTextZoom(100)`，改由 `hostFontScale` 单次桥接前端 `--ui-font-scale`，并保持 `320px × 130%` 零横向溢出。
- **`aapt2` 不认非 ASCII 路径**：必须在纯 ASCII 临时目录里编译 APK。
- **`sort -h` 在 Android toybox 上不支持**：用 `du -sm | sort -rn`；`tar -tzf` 条目常带 `./` 前缀，解压核验优先 `-C <tmpdir>`。
- **PowerShell 5.1 坑**：不支持 `&&` / `||`；反斜杠 `\` 不是转义符，双引号内的 `$var` / `$()` 会被 PowerShell 本地展开（复杂 ADB/WSL shell 一律写纯 LF 临时 `.sh` 脚本或用单引号）；`gh api --jq` 会拆参数（改用 `ConvertFrom-Json`）。
- **高刷恢复共存边界**：`display_oc.rs` 检测到外部独立屏幕超频 `.ko` / `*_ltps` 守护时必须 `skip:external_oc_daemon` 自动让渡；遇到屏下指纹激发 `hbm != 0` 需有界避让（上限 `750 ms`）防吞切档指令。
- **配对「萤律 DTBO」提醒**：刷入修改版 DTBO 后严禁回锁 Bootloader（会因 AVB hash 校验失败直接变砖）。

## 文档索引

| 文档 | 内容 |
|---|---|
| `README.md` | 默认英文版功能总览、欧加分级支持与 5-KMI 矩阵、安装与默认项、5A PPS 对比、生态分工、FAQ（唯一打入模块 ZIP 的 Markdown） |
| `README_CN.md` | 完整简体中文版功能总览（与 `README.md` 同步维护、顶部互链；仅留仓库根，严禁加入 ZIP 打包白名单） |
| `apk/README.md` | 「萤律」APK 外壳六大原生能力、架构、构建与已知边界 |
| `dtbo/README.md` | 早期 5A PPS DTBO 脚本说明与「萤律 DTBO」协同/AVB 风险指引 |
| `CHANGELOG.md` | 完整版本发行历史（Release 说明自动提取源；后续新版本在同一个 `## V<版本>` 下按 `### English` / `### 简体中文` 双语编写） |
| `changelog/<版本>.md` | SukiSU / KSU / Magisk 管理器与 WebUI 更新弹窗可读的简体中文精简更新日志（打 Tag 前必须存在，CI 强校验） |

## 修改约定

- 默认简体中文；先结论再理由；不确定就直说不确定，绝不编造节点、符号或未执行的验证结果。
- 改文件前先读；保持所有源码与脚本纯 LF（无 CRLF、无 UTF-8 BOM）；改完说明改了哪些并跑本地语法/构建/单测校验。
- 不主动提交、不主动推送、不主动打 Tag——除非用户明确下令。
- **双语文档与双语更新日志规范（除管理器展示外，全面英文优先 + 简体中文在后）**：
  - 根 `README.md` 为默认英文版、`README_CN.md` 为完整简体中文版，两份顶部互链且保持内容同步；徽章 `<a><img></a>` 不得内部换行（防 GitHub 蓝色下划线尾）；`README_CN.md` 严禁加入 `release.yml` ZIP 白名单，`module.yaml` 保持 `description: README.md` 与 `schemaVersion: 1` 不变。
  - 从 `V3.5.0` 之后的每个新版本起，所有对外日志与文本文档均采用 **英文在前 + 简体中文在后** 双语格式；`CHANGELOG.md` 须将英文与中文放在**同一个 `## V<版本号>` 段落内，用 `### English` / `### 简体中文`（内用 `####` 分节，严禁出现第二个 `## ` 导致 `release.yml` `awk` 截断）**。
  - **唯一默认中文例外（SukiSU / KSU / Magisk 管理器模块显示）**：`module.prop` 与 `changelog/<版本>.md`（供管理器模块卡片与更新弹窗直接渲染）保持**简体中文默认**，确保国内 Root 管理器首屏清晰易读。
- **发版后群文件同步习惯**：每次正式打 Tag 且 GitHub Actions 完成 Release 后，从 GitHub Releases 下载正式版 `menghua-tempo-<版本>.zip`（及如有更新的 `menghua-tempo-<版本>.apk`）各存一份到 `D:\桌面\` 方便上传 QQ 群文件（不传 `SHA256SUMS.txt`）。
- 更新日志只记功能与修复变化，酷安首发正文采用纯文本分段排版、不放图片链接。
- 新功能要同时考虑 **管理器 WebUI 和「萤律」APK**（注意顶栏 insets、返回栈、`data-subcard-style="immersive"` 沉浸融合模式与全局壁纸玻璃态兼容）。
- 涉及充电/温控/解容/内核侧载的改动必须保留完整降级路径和 fail-closed 保护。
