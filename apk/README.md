# 「萤律」APK 外壳构建说明

**梦华萤律（Menghua Tempo）** 的可选桌面图形界面外壳（桌面显示名 **「萤律」**，包名 `com.menghua.tempo`，快捷磁贴 **「萤律充电」**，当前壳版本 **`V2.5.5` / `versionCode=20505`**）。

**纯体验增强，不改变任何模块控制逻辑。** 装与不装，主模块行为完全一致。适用于所有安装「梦华萤律」主模块的欧加系（一加 / OPPO / 真我）设备（一加 Ace 5 Pro 深度定制）。

> **旧版无损升级说明**：从原「梦华工具箱」旧桌面壳（`com.menghua.ace5pro`）升级时，刷入新版主模块 `menghua-tempo-V3.5.0.zip` 的 `customize.sh` 会在保留偏好配置后自动卸载旧包名壳防止桌面出现双图标；安装新版「萤律」APK 后首次启动会自动从主模块配置回读继承原有的实时通知与快捷磁贴设置。

---

## 这是什么

一个轻量级纯原生 Android 桌面客户端（零 AndroidX / 零第三方库依赖），将主模块（`/data/adb/modules/menghua_tempo`）的 `webroot/` 包裹为独立沉浸式应用，并提供管理器 WebUI 无法触达的 **6 项桌面级原生扩展能力**（支持在 WebUI「设置 → 『萤律』App 桌面入口」中随时一键安装、覆盖升级或卸载）：

1. **桌面 `2×2` 零耗电状态小组件（`TempoWidgetProvider`）**：`updatePeriodMillis=0` 零后台定时轮询；插电期顺路搭 `ChargingNotifyService` 便车实时刷新功率与温度，待机期静态展示电量、去虚标真健康度、停充线、场景预设与内存压缩状态，支持点击 `↻` 单次刷新。
2. **桌面长按图标快捷菜单（`App Shortcuts`）**：无需打开主界面即可一键触发「本次临时充满 100%」、「切换边玩边充 / 日常均衡」，或直达「电池真健康详情」与「最近充电曲线」（内置 `128-bit` `shortcut_token` 鉴权防外部伪造调用）。
3. **下拉通知栏「萤律充电」快捷磁贴**：一键切换亮屏快充或 4 档场景预设（带防连点锁、充电总开关关闭提示与写入失败回退保护）。
4. **插电实时通知（双动态切档按钮 + 原生停充进度条 + 简洁/详细双态）**：插电自动唤醒、拔线自动销毁，支持在通知栏直接点按「本次充满 / 恢复停充」与「边玩边充 / 切回日常」，并兼容 Android 16 / ColorOS 流体云进度元数据。
5. **拔线瞬间一行静音快充小战报**：拔下充电器瞬间可选推送静音小结（起止电量、耗时、峰值功率与最高温），点开直达历史会话曲线。
6. **原生系统分享直传与本机应用真实彩色图标**：纯原生 `TempoShareProvider` 支持导出脱敏诊断包或 Canvas 电池体检长图（`shareImageBase64`）后直接唤起 Android 系统分享面板发 QQ / 酷安；`PackageManager` 内存缓存为应用规则选择器提供真实彩色应用图标。

```text
梦华萤律主模块（menghua_tempo，负责实际执行）
  ↕  文件系统 + bin/menghua_tempo_webui.sh
「萤律」APK（com.menghua.tempo，只负责沉浸式界面、小组件、快捷方式、磁贴与实时通知）
```

APK **不参与任何底层控流**，所有实际执行均由 Rust 静态主控 `menghua_core` 完成。

---

## 架构

| 文件 | 职责 |
|---|---|
| `MainActivity.java` | WebView 宿主、新旧模块目录探测与旧壳偏好继承、动态快捷方式注册与深层路由分发（`__menghuaNavigateTarget`）、资源复制与自定义/系统壁纸热同步、Edge-to-Edge 系统栏 insets、系统 `fontScale` 单次桥接（锁死 `setTextZoom(100)` 防二次叠加暴涨）、Android 14+ `OnBackAnimationCallback` 预测性返回手势桥接、`onShowFileChooser` 选图、返回键栈与外链跳转 |
| `ShellExecutor.java` | 常驻 `su` 进程封装，随机哨兵分隔输出与退出码，`stderr` 独立线程消费至 logcat 防污染，看门狗超时 |
| `KsuBridge.java` | 注入 `window.ksu`（`exec` / `moduleInfo` / 壳能力、通知双态、拔线小结开关、`shareLocalFile` 系统分享、`getAppIconBase64` 内存缓存应用彩标、`hostFontScale` 与预测性返回深度同步桥接） |
| `ChargingNotifyService.java` | 插电态实时常驻通知服务（支持 `compact`/`detailed` 双态、双动态切档 Action 按钮、`setProgress` 停充进度条、插电净放电负号对齐、拔线静音快充小战报及小组件搭便车刷新，拔线自动 `stopSelf` 零驻留） |
| `QuickTileService.java` | 下拉通知栏「萤律充电」快捷磁贴服务（带防连点重入锁、总开关关闭提示与写入失败保留原状态保护） |
| `TempoWidgetProvider.java` | `2×2` 流萤青 / 琉璃宝蓝桌面状态小组件（`updatePeriodMillis=0` 禁用定时唤醒，支持插电搭便车与按需单次刷新） |
| `ShortcutActionActivity.java` | 桌面长按快捷方式免开主界面后台瞬时执行器（校验 128-bit 私有 `shortcut_token`） |
| `TempoShareProvider.java` | 纯原生 `ContentProvider` 只读文件分享提供器（严格限定脱敏诊断包白名单路径） |
| `ShellState.java` | 偏好存储、快捷动作工作线程事务、4 档预设匹配、新旧模块路径兼容与旧壳 `menghua_shell_prefs` 自动迁移 |
| `build.py` | 跨平台无 Gradle 构建脚本（`aapt2 → javac → d8 → zipalign → apksigner`，支持 `--icon-variant 1A\|1B\|1C` 与 `--out`） |

### 关键实现点

- **常驻 `su` 会话与随机哨兵**：仅在启动时派生一次 `su` 并复用 `stdin/stdout`，避免高频轮询反复 `fork` 的 50–100 ms 开销；每次命令在子 shell 内执行并另起一行输出随机哨兵 `__MENGHUA_DONE_<随机串>__${?}`，彻底避免注释行尾拼接或固定前缀误截断。
- **私有目录缓存同步 + `https://appassets.local/` 虚拟源**：因 `/data/adb/modules/menghua_tempo/webroot` 为 root 属主且 SELinux 上下文受限，启动与热同步时拷入应用私有目录并 `chown`/`chmod 0700`，通过 `shouldInterceptRequest` 映射为同源 HTTPS 虚拟主机。
- **Android 14+ 原生预测性返回桥接**：当 WebUI 处于二级详情页或打开底部弹层（栈深 `> 0`）时动态注册 `OnBackAnimationCallback`，将系统侧滑手势进度实时传入前端执行平滑微缩预览；回到一级顶层首页（栈深 `== 0`）时自动注销回调，无损交还系统原生的「退回桌面缩小预览」动画。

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
# 标准构建（默认 1B：Adaptive Icon 分层自适应「萤翼」图标 + 单色剪影通知/磁贴）
python3 apk/build.py

# 按需切换其他图标候选变体
python3 apk/build.py --icon-variant 1A --out /tmp/menghua-tempo-1A.apk
```

默认输出：`apk/menghua-tempo-<module_version>.apk`（构建全程自动借道系统纯 ASCII 临时目录，兼容含中文的仓库路径）。

### 签名与环境变量

| 变量 | 默认 | 说明 |
|---|---|---|
| `KS_PASS` | 无（必填） | 签名密钥口令，未设置时构建直接失败；通过 `env:KS_PASS` 传入，不出现在命令行参数中 |
| `KS_ALIAS` | `menghua` | 签名别名 |
| `KS_PATH` | `apk/menghua.jks` | 密钥路径（`.gitignore` 已排除，严禁入库；缺失时默认直接报错，仅显式传 `--init-keystore` 才允许新建） |

证书指纹（SHA-256，与历代版本保持一致以支持覆盖升级）：

```text
c50117aa4ad341b5153c4fd34cad24597d2e6c411c2f55c84156e98b46f18c5d
```

---

## 已知边界与调试

- **Root 授权**：首次安装新版「萤律」（`com.menghua.tempo`）后，需在 KernelSU / APatch / Magisk 管理器中为 **「萤律」** 授予 Root 权限。
- **最低系统版本**：`minSdk=29`（Android 10+）；预测性返回手势预览在 Android 14（API 34+）及以上系统生效，低版本自动走标准返回回调。

```bash
# 查看注入桥与生命周期日志
adb logcat -s MenghuaShell

# 检查应用私有目录缓存的 WebUI 资源
adb shell su -c 'ls -la /data/data/com.menghua.tempo/files/webroot/'
```
