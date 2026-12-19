# AGENTS.md

本文件写给在本仓库里工作的 AI 代理。先读这里，再读具体文档。

## 项目一句话

**梦华 Ace 5 Pro 工具箱**（`menghua_ace5pro`）：一加 Ace 5 Pro（PKR110）的 KernelSU/Magisk 模块。
提供充电恒压控制、5A PPS、公版 UFCS 7A（需修改版 dtbo）、亮屏快充、解容、触控采样率、媒体音量、ZRAM、2% 防省电，以及可选的 APK 外壳。

## 硬约束（红线，不要破）

1. **不修改系统分区**。模块全部运行时生效（sysfs / procfs / votable / setprop / overlay mount / insmod）。
   唯一例外是解锁 5A PPS 需要的修改版 dtbo，那是**独立项目**，不在本仓库。
2. **安全优先**：`宁可降级成纯用户态控流，也不能在不确定的情况下写内核内存`。
   内核钩子定位失败一律 fail-closed，并自动降级（`apply_no_hook_fallback()`）。
3. **已发布的 release 不可变**：资产、tag 都锁死。tag 名用过后永久占用，**不要删 release 再重建**。
   要修只能升 `versionCode` 发新 release。
4. **不要改 `module.yaml` 的结构**，它和 KSU 门户审核绑定。
5. **不要改模块内部名 `cvchg`**：脚本写死 `/sys/module/cvchg/parameters`。
6. **不改 `module.prop` 的 description 风格**：不用括号。
7. **不动 hosts、不改系统配置**。

## 目录地图

```
module.prop            模块元信息（id / version / versionCode）
module.yaml            KSU 门户索引（schemaVersion 1）
customize.sh           安装脚本：配置迁移、合并旧模块、权限
service.sh             开机守护：加载 KO、启动控制器、ZRAM、防省电
post-fs-data.sh        启动早期：触控 XML overlay、清残留
uninstall.sh           卸载清理
menghua_ace5pro.conf   默认配置（所有可调项）
lib/                   公共库（配置读写、降级逻辑、壳温注入）
bin/                   主控脚本 + menghua_ace5pro_power_policy.ko
webroot/               WebUI（index.html / app.js / style.css / material.css）
apk/                   Android WebView 外壳（build.py，无 Gradle）
tools/                 构建/分析脚本
touch/                 触控 XML
dtbo/                  仅文档与说明，不含镜像
.github/workflows/     release.yml：推 tag 自动打包 + 构建 APK + 发布
```

## 常用命令

### 模块包

推 tag（`V*`）触发 `.github/workflows/release.yml`，或手动 `workflow_dispatch`。
打包时会自动排除 `.github/`、`docs/`、`assets/`、`apk/`、`*.zip`、除 `README.md` 外的 `*.md`。

### APK

```bash
# 需要 ANDROID_HOME / ANDROID_SDK_ROOT（含 build-tools 与 platforms）
python apk/build.py
# 可选环境变量：KS_PASS（默认 menghua2024）、KS_ALIAS（menghua）、KS_PATH
```

### KO（内核钩子）

KO 由上游 `aapplle/op13-cvchg` 维护，本仓库只同步其 `bin/ko/6.6-android15-8-4k.ko`（重命名为 `bin/menghua_ace5pro_power_policy.ko`）。
不要自行编译或跨 KMI 搬运 KO；KO 内部模块名必须是 `cvchg`。加载闸门为 `KO_KMI_ALLOW="6.6-android15-8-4k"`（`menghua_kmi_key` 解析 `uname -r`）。

### 语法检查

```bash
for f in customize.sh service.sh post-fs-data.sh uninstall.sh lib/*.sh bin/*.sh; do sh -n "$f"; done
bun build --no-bundle webroot/app.js --outfile=/tmp/chk.js   # 或 node -c
```

## 踩坑清单

- **Android `/system/bin/sh` 是 mksh，32 位有符号整数**：epoch 毫秒直接算术会溢出；用差值比较，`is_num()` 限 9 位。
- **`android.jar` 没有 `LambdaMetafactory`**：APK 里的 Java 只能用匿名内部类，不能写 lambda。
- **aapt2 不认非 ASCII 路径**：在 ASCII 临时目录里编译 APK。
- **`sort -h` 在 Android toybox 上不支持**：用 `du -sm | sort -rn`。
- **PowerShell 里 `gh api --jq` 会拆参数**：用 `ConvertFrom-Json`，或 `-F`/`-f`。
- **PowerShell 双引号里的 `$var` 会被展开**：写 `.ps1`/`.py` 脚本，或用单引号。
- **KO 的 vermagic / 符号 CRC 绑定内核**：KO 跟随上游 `aapplle/op13-cvchg` 发布，不要跨 KMI 直接搬。
- **WebView 文件选择器**：APK 壳没有 `setWebChromeClient` / `onShowFileChooser`，`<input type="file">` 点了没反应（已知限制）。
- **KSU 门户**：不是 PR 制，在 https://developers.kernelsu.org 提交；首次审核通过后新 release 自动收录。

## 文档索引

| 文档 | 内容 |
|---|---|
| `README.md` | 功能总览、适配矩阵、配置说明、KO 说明（KMI 闸门、钩子、上游 Rust 重构说明） |
| `apk/README.md` | APK 外壳架构、构建、已知限制 |
| `CHANGELOG.md` | 版本历史 |

## 修改约定

- 默认中文；先结论再理由；不确定就说不确定。
- 改文件前先读；改完说明改了哪些。
- 不主动提交、不主动推送——除非用户明确要求。
- 更新日志只记功能变化，酷安公告不放图。
- 新功能要同时考虑 **WebUI 和 APK**（APK 运行时读模块 `webroot/`，通常改 WebUI 即生效）。
- 涉及充电/温控的改动必须保留降级路径和 fail-closed。
