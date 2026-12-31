# 「萤律」APK 外壳构建说明

**梦华萤律（Menghua Tempo）** 的可选桌面图形界面外壳（桌面显示名 **「萤律」**，包名 `com.menghua.tempo`，快捷磁贴 **「萤律充电」**）。

**纯体验增强，不改变任何模块控制逻辑。** 装与不装，主模块行为完全一致。适用于所有安装「梦华萤律」主模块的欧加系（一加 / OPPO / 真我）设备（一加 Ace 5 Pro 深度定制）。

> **旧版无损升级说明**：从原「梦华工具箱」旧桌面壳（`com.menghua.ace5pro`）升级时，刷入新版主模块 `customize.sh` 会在保留偏好配置后自动卸载旧包名壳防止桌面出现双图标；安装新版「萤律」APK 后首次启动会自动从主模块配置回读继承原有的实时通知与快捷磁贴设置。

---

## 这是什么

一个轻量级原生 WebView 壳，将主模块（`/data/adb/modules/menghua_tempo`）的 `webroot/` 包裹为独立桌面应用，并提供下拉快捷磁贴与插电实时通知。

```text
梦华萤律主模块（menghua_tempo，负责实际执行）
  ↕  文件系统 + bin/menghua_tempo_webui.sh
「萤律」APK（com.menghua.tempo，只负责图形界面、快捷磁贴与实时通知）
```

APK **不参与任何底层控流**，所有实际执行均由 Rust 静态主控 `menghua_core` 完成。

---

## 架构

| 文件 | 职责 |
|---|---|
| `MainActivity.java` | WebView 宿主、新旧模块目录探测与旧壳偏好继承、资源复制与自定义/系统壁纸热同步、Edge-to-Edge 系统栏 insets、系统 `fontScale` 桥接（锁死 `setTextZoom(100)` 防二次叠加暴涨）、`onShowFileChooser` 选图、返回键栈与外链跳转 |
| `ShellExecutor.java` | 常驻 `su` 进程封装，随机哨兵分隔输出与退出码，看门狗超时 |
| `KsuBridge.java` | 注入 `window.ksu`（`exec` / `moduleInfo` / 壳能力、通知简洁与详细模式、`hostFontScale` 桥接） |
| `ChargingNotifyService.java` | 插电态实时常驻通知服务（支持 `compact` 简洁单行与 `detailed` 详细双态热切换，拔线自动销毁，未插电零轮询） |
| `QuickTileService.java` | 下拉通知栏「萤律充电」快捷磁贴服务（带防连点重入锁、总开关关闭提示与写入失败保留原状态保护） |
| `ShellState.java` | 偏好存储、4 档预设匹配、新旧模块路径兼容与旧壳 `menghua_shell_prefs` 自动迁移 |
| `build.py` | 跨平台无 Gradle 构建脚本（支持 `--icon-variant 1A\|1B\|1C` 与 `--out`） |

---

## 构建

### 依赖

| 组件 | 要求 |
|---|---|
| JDK | 17（`javac` / `keytool`，严格 `-source 8 -target 8` 无 Lambda） |
| Android SDK | 含 `build-tools`（34.x 优先）与 `platforms/android-34` |
| Python | 3.8+（建议安装 `Pillow`；已内置各密度高清 mipmap 兜底） |

### 命令

```bash
# 标准构建（默认 1B：Adaptive Icon 分层自适应图标 + 「萤翼」单色剪影通知/磁贴）
python3 apk/build.py

# 按需切换其他图标候选变体（1A 闪电状态标 / 1C 静态方底）
python3 apk/build.py --icon-variant 1A --out /tmp/menghua-tempo-1A.apk
```

默认输出：`apk/menghua-tempo-<module_version>.apk`

APK 自身版本由 `apk/shell.prop` 独立维护（`V2.5.3` / `20503`），签名密钥保持原有 `apk/menghua.jks` 不变（通过环境变量 `KS_PASS` / `KS_ALIAS` / `KS_PATH` 传入，严禁硬编码口令或入库 `.jks`）。
