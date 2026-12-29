# AGENTS.md

本文件写给在本仓库里工作的 AI 代理。先读这里，再读具体文档。

## 项目一句话

**梦华 Ace 5 Pro 工具箱**（`menghua_ace5pro`）：一加 Ace 5 Pro（`PKR110`）的 KernelSU / Magisk 模块。
提供充电恒压控制（UFCS / PPS / SuperVOOC）、5A PPS（修改版 dtbo 或免 dtbo 内核 Hook G 可选）、公版 UFCS 7A（需修改版 dtbo）、亮屏快充、解容、亮屏/解锁自动恢复超频刷新率、触控采样率、媒体音量、ZRAM（含第三方 `lz4kds` 友好共存）、2% 防超级省电，以及可选的 APK 外壳。

## 硬约束（红线，不要破）

1. **不修改系统分区**。模块全部运行时生效（sysfs / procfs / votable / setprop / overlay mount / insmod）。
   唯一例外是解锁 5A PPS（修改版路线）/ 7A UFCS / 刷新率 OC 档位注入需要的修改版 dtbo，那是**独立项目**（`ace5pro-dtbo-tweaker`），不在本仓库（5A PPS 另提供免 dtbo 内核 Hook G 可选）。
2. **安全优先（Fail-Closed）**：`宁可降级成纯用户态控流，也不能在不确定的情况下写内核内存`。
   - 内核钩子定位失败一律 fail-closed，并自动降级（Rust 侧等价于纯用户态包络控流；状态见 `RUN_MODE=user_fallback` / `KO_FALLBACK=1`）。
   - 任何功能（含亮屏快充 `WIRED_FCC`）不得绕过高温退回（≥50°C）、旁路供电（PLC）或过压锁存（FAILSAFE `CHG_DISABLE=1`）保护。
3. **已发布的 Release 不可变**：资产、tag 都锁死。tag 名用过后永久占用，**不要删 release 再重建**。
   要修只能升 `versionCode` 发新 release。
4. **不要改 `module.yaml` 的结构**，它和 KSU 门户审核绑定。
5. **不要改模块内部名 `cvchg`**：脚本写死 `/sys/module/cvchg/parameters`（需注意与上游 `op13-cvchg` 同名模块的冲突检测）。
6. **不改 `module.prop` 的 description 风格**：不用括号。
7. **不动 hosts、不改系统配置**；不主动 `git commit` / `git push` / 打 tag。
8. **签名与更新安全**：禁止硬编码签名默认口令，禁止静默重新生成 keystore；在线更新强制校验 64 位 SHA-256 与域名白名单，严禁裸拼 URL 进 root shell。

## 目录地图

```text
module.prop            模块元信息（id / version / versionCode）
module.yaml            KSU 门户索引（schemaVersion 1）
update.json            在线更新清单（含模块与 APK 壳独立版本及 SHA-256；打 Tag 后由 CI 回写 main）
customize.sh           安装脚本：兼容性检测、配置迁移、合并旧模块、权限
action.sh              管理器模块卡片「操作」按钮入口：实时体检摘要 + 拉起 APK 壳
service.sh             开机服务薄包装：exec bin/menghua_core service
post-fs-data.sh        启动早期薄包装：exec bin/menghua_core post-fs-data
uninstall.sh           卸载清理薄包装：exec bin/menghua_core uninstall
menghua_ace5pro.conf   默认配置（所有可调项）
bin/menghua_core       Rust 静态主控（纯 std、aarch64-musl、零外部 crate；含 webui 后端 CLI）
bin/menghua_ace5pro_webui.sh  WebUI 后端薄包装：exec bin/menghua_core webui "$@"
bin/ko/6.6-android15-8-4k.ko  CI 由 src/cvchg.c 编译的 KO（ko_abi=10，不入仓库，由 build 作业注入 ZIP）
webroot/               WebUI（index.html / app.js / style.css / material.css）
webroot-src/           前端 ES 模块源码（bun 构建为 webroot/app.js，不进发布 ZIP）
src/rust/              Rust 主控源码（Cargo.toml 零依赖；含 display_oc.rs 亮屏恢复超频高刷；tests.rs 单测）
src/cvchg.c            KO 源码（GPL-2.0-only，CVCHG_KO_ABI=10）
src/cvchg.symvers      真机实证 CRC 覆盖表（CI 生成 Module.symvers 时叠加）
src/legacy-shell-v242/ 旧 V2.4.2 Shell 归档（不进发布 ZIP）
apk/                   Android WebView 外壳（shell.prop 独立壳版本 + build.py，无 Gradle）
tools/                 构建/分析脚本（gen_symvers / verify_ko_elf 等，不进发布 ZIP）
touch/                 触控 XML
dtbo/                  仅文档与说明，不含镜像（不进发布 ZIP）
lib/                   已清空（旧 Shell 公共库已归档到 src/legacy-shell-v242/）
.github/workflows/     release.yml：预检 + 构建 KO / Rust / APK + 打包模块 ZIP + 发布 Release
```

## 常用命令

### 模块包

推 tag（`V*`）触发 `.github/workflows/release.yml`，或手动 `workflow_dispatch` 预检。
- 模块 ZIP **内置** `apk/menghua_ace5pro_toolbox.apk` 与 `apk/version`（取自 `apk/shell.prop` 的 `versionCode`），供首次向导一键安装/更新。
- 除 `README.md` 与上述内置 APK 资产外，`.github/`、`docs/`、`assets/`、`tools/`、`dtbo/`、`apk/` 源码、`*.zip`、`module.yaml`、`update.json`、`SHA256SUMS.txt` 等均不打入模块 ZIP；`.github/workflows/release.yml` 采用白名单打包并断言 ZIP 清单。

### APK

```bash
# 需要 ANDROID_HOME / ANDROID_SDK_ROOT（含 build-tools 与 platforms）+ JDK 17 + Pillow
# 必须提供环境变量 KS_PASS（正式构建禁止默认弱口令）；可选 KS_ALIAS、KS_PATH
python3 apk/build.py
```

- APK 壳版本由 `apk/shell.prop` 独立维护，仅在壳代码/资源变化时递增，模块小更新不触发 APK 更新提示。

### KO（内核钩子）

KO 由本仓库 `src/cvchg.c` 在 CI 的 `build-ko` 作业用 GKI 6.6 源码树 + LLVM/kCFI + PAC/SCS 编译，产物 `bin/ko/6.6-android15-8-4k.ko`（`ko_abi=10`，不进仓库，由 `build` 作业注入模块 ZIP），并过 `tools/verify_ko_elf.py` 的 ELF/ABI/CRC 门禁。
不要跨 KMI 搬运 KO；KO 内部模块名必须是 `cvchg`。加载闸门为 `KO_KMI_ALLOW="6.6-android15-8-4k"`（`menghua_kmi_key` 解析 `uname -r`，并与 `/proc/version` 交叉核验），编译期需过 `tools/verify_ko_elf.py` 7 参数 ELF/ABI/CRC 门禁，加载后需 `puc_stat` 满足 `kprobe_ok=1` 且 `poisoned=0`（同时巡检 `svooc_canary=0`）。

### 语法与预检

```bash
# Shell：优先用 mksh -n（与 Android /system/bin/sh 一致），宿主机无 mksh 再回退 sh -n
SH_BIN=$(command -v mksh || command -v sh)
for f in customize.sh action.sh service.sh post-fs-data.sh uninstall.sh lib/*.sh bin/*.sh META-INF/com/google/android/update-binary; do
  [ -f "$f" ] || continue
  "$SH_BIN" -n "$f" || exit 1
done

# WebUI：重建 + 离线自测 + 语法（CI 会校验 webroot/app.js 与 webroot-src 一致）
bun webroot-src/build.mjs
bun webroot-src/js/selftest.mjs
node --check webroot/app.js

# Rust：零依赖 + Clippy(-D warnings) + 单测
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
- **Device Tree `u32` 是大端序（Big-Endian）**：ARM64 主机直接 `od -An -tu4` 会按小端读出乱码并溢出，必须用 `od -An -tx1 -N4` 配合 `awk` 按大端转换；且禁止硬编码 `fragment@79`（ColorOS 15 与 16/17 编号偏移 +6）。
- **`android.jar` 没有 `LambdaMetafactory`**：APK 里的 Java 只能用匿名内部类，不能写 lambda。
- **`aapt2` 不认非 ASCII 路径**：必须在纯 ASCII 临时目录里编译 APK。
- **`sort -h` 在 Android toybox 上不支持**：用 `du -sm | sort -rn`。
- **PowerShell 坑**：`gh api --jq` 会拆参数（用 `ConvertFrom-Json` 或 `-F`/`-f`）；双引号里的 `$var` 会被展开（写脚本或用单引号）。
- **WebView 文件选择器**：APK 壳 `V2.5.0+` 已实现 `setWebChromeClient / onShowFileChooser`（旧版壳仍不支持）。
- **KSU 门户**：不是 PR 制，在 `https://developers.kernelsu.org` 提交；首次审核通过后新 release 自动收录。
- **配对 DTBO 提醒**：刷入修改版 DTBO 后严禁回锁 Bootloader（会因 AVB hash 校验失败变砖）。

## 文档索引

| 文档 | 内容 |
|---|---|
| `README.md` | 功能总览、适配矩阵、配置说明、KO 说明、FAQ |
| `apk/README.md` | APK 外壳架构、构建、已知限制 |
| `CHANGELOG.md` | 版本历史 |
| `changelog/<版本>.md` | 管理器可读的短更新日志（打 Tag 前必须存在，CI 校验） |

## 修改约定

- 默认中文；先结论再理由；不确定就说不确定。
- 改文件前先读；改完说明改了哪些并跑本地语法/构建校验。
- 不主动提交、不主动推送——除非用户明确要求。
- 更新日志只记功能变化，酷安公告不放图。
- 新功能要同时考虑 **WebUI 和 APK**（APK 运行时读模块 `webroot/`，通常改 WebUI 即生效）。
- 涉及充电/温控的改动必须保留降级路径和 fail-closed。
