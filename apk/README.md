# APK 外壳构建说明

梦华 Ace 5 Pro 工具箱的可选图形界面外壳。

**纯体验优化，不改变任何模块功能。** 装与不装，模块行为完全一致。

---

## 这是什么

一个约 189 KB 的 WebView 壳，把模块的 `webroot/` 包裹成独立应用，省去「打开管理器 → 模块列表 → 点打开」三层操作。

```
模块（负责实际执行）
  ↕  文件系统 + bin/menghua_ace5pro_webui.sh
APK（只负责图形界面）
```

APK **不参与任何控制逻辑**，所有实际执行均由 Rust 静态主控 `menghua_core` 完成（`bin/menghua_ace5pro_webui.sh` 为薄包装）。

---

## 架构

| 文件 | 职责 |
|---|---|
| `MainActivity.java` | WebView 宿主、资源复制与自定义/系统壁纸热同步、系统栏 insets、`onShowFileChooser` 选图、返回键联动二级页与弹层、外链跳转 |
| `ShellExecutor.java` | 常驻 `su` 进程封装，哨兵分隔输出与退出码，看门狗超时 |
| `KsuBridge.java` | 注入 `window.ksu`（`exec` / `moduleInfo` / 壳特性与磁贴/通知桥接），供 WebUI 零改动调用 |
| `ChargingNotifyService.java` | 插电态实时常驻通知服务（拔线自动销毁） |
| `QuickTileService.java` | 下拉通知栏快捷磁贴服务 |
| `build.py` | 跨平台构建脚本，无 Gradle |

### 关键实现点

**为什么用常驻 su 进程**
每条命令都 `fork` 一次 `su` 要 50–100 ms，WebUI 轮询密集时会明显卡顿。这里只启动一次，之后复用 stdin/stdout。

**怎么区分输出与退出码**
每次调用生成一个随机哨兵，写完命令后追加一行：

```sh
(命令)
echo "__MENGHUA_DONE_<随机串>__${?}"
```

命令整体放在子 shell 中执行，哨兵另起一行输出（前置换行），避免命令末尾无换行或带 `#` 注释时哨兵拼在行尾导致匹配失败；`stderr` 不并入 `stdout`，由独立线程消费到 logcat，避免污染 `sha256sum` / `id -u` 等输出解析。读到以该次随机哨兵开头的行即为结束，后半段是退出码。随机化避免命令输出恰好包含固定前缀时被提前截断。

**为什么复制 webroot 而不是直接加载**
模块目录 `/data/adb/modules/.../webroot` 属主是 root，SELinux 上下文与 URL 不匹配，WebView 的 `file://` 无法直接读。复制到应用私有目录后：

```sh
cp -rf <模块webroot>/. '<应用私有目录>'
chown -R <应用uid>:<应用uid> '<应用私有目录>'   # 必须，否则 700 权限下应用自己读不到
chmod -R 700 '<应用私有目录>'
```

**为什么用 `shouldInterceptRequest` 而不是 `loadDataWithBaseURL`**
虚拟主机方案（`https://appassets.local/`）让相对路径、`fetch`、`XHR` 全部正常工作，且不会和真实网络混淆。站外链接在 `shouldOverrideUrlLoading` 里跳浏览器。

---

## 构建

### 依赖

| 组件 | 要求 |
|---|---|
| JDK | 17（`javac` / `keytool`） |
| Android SDK | 含 `build-tools`（34.x 优先）与 `platforms/android-34` |
| Python | 3.8+，需 `Pillow` |

SDK 通过 `ANDROID_HOME` / `ANDROID_SDK_ROOT` 探测；未设置时回退常见路径。

### 命令

```bash
cd apk
python build.py
```

输出：`menghua-ace5pro-toolbox-<version>.apk`

APK 版本从 `apk/shell.prop` 读取（`versionName` / `versionCode`），**独立于模块版本**：
只有壳代码（Java / 资源 / 构建脚本 / manifest）变化时才递增；模块发版不会带动壳版本，
手机端也就不会提示「APK 可更新」。输出文件名仍用 `../module.prop` 的模块版本，便于对应 Release。

### 构建流程

```
生成各密度图标
  → aapt2 compile     编译资源
  → aapt2 link        链接资源 + 生成 R.java
  → javac             编译 Java
  → d8                转 dex
  → 打包 classes.dex
  → zipalign          4 字节对齐
  → apksigner         签名
```

### 注意：aapt2 不支持中文路径

脚本每次都会把 `src` / `res` / `AndroidManifest.xml` 复制到系统临时目录构建，产物再复制回 `apk/`。这样既兼容含中文的路径，也不会改动仓库内的文件。

### 环境变量（可选）

| 变量 | 默认 | 说明 |
|---|---|---|
| `KS_PASS` | 无（必填） | 签名密钥密码，未设置时构建直接失败；通过 `env:KS_PASS` 传给签名工具，不出现在命令行参数里 |
| `KS_ALIAS` | `menghua` | 签名别名 |
| `KS_PATH` | `apk/menghua.jks` | 密钥路径 |

密钥文件缺失时默认直接失败；如确需新建签名密钥，需显式执行 `python3 apk/build.py --init-keystore`。

CI 里由 GitHub Secrets 提供（`KEYSTORE_BASE64` / `KS_PASS` / `KS_ALIAS`），workflow 解码到 `$RUNNER_TEMP` 临时文件并在步骤结束时删除。

---

## 签名

`menghua.jks` **不入库**（`.gitignore` 已排除）。丢失后无法更新已安装的 APK —— 只能换签名，用户必须卸载重装。

备份位置：

1. 本地 `apk/menghua.jks`
2. GitHub Secret `KEYSTORE_BASE64`（base64 编码）

证书指纹（SHA-256）：

```
c50117aa4ad341b5153c4fd34cad24597d2e6c411c2f55c84156e98b46f18c5d
```

---

## 已知边界

| 限制 | 说明 |
|---|---|
| 必须有 root | SukiSU 的 root 隐藏会让未授权应用看不到 `su`，需先在管理器授权 |
| 依赖模块本体 | 模块未安装或未重启时提示「未检测到模块」 |
| 不支持低于 API 29 | `minSdk=29`，WebView 特性依赖较新版本 |
| webroot 按模块版本缓存 | 模块 `version`/`versionCode` 与 `index.html` / `app.js` / `style.css` / `material.css` / `custom_wallpaper.jpg` / `custom_hero_bg.jpg` 时间戳未变时跳过删拷；`V2.5.0+` 支持运行期自定义壁纸、首页状态卡背景图与系统桌面壁纸暂存文件免重启热同步 |
| `V2.5.2` 真沉浸系统栏、返回栈与净放电同步 | 开启 Edge-to-Edge 全屏透明状态栏/手势导航栏（自定义壁纸全屏穿透，仅动态切换系统栏图标明暗色）；回前台（`onResume`）自动同步通知开关状态；返回键优先走 `__menghuaHandleBack()` 顶层栈（确认弹窗优先于底层会话详情）；插电净放电（`IBAT_MA > 0`）通知标题与 WebUI 统一带负号与「净放电」标注 |

---

## 调试

```bash
# 看注入桥的日志
adb logcat -s MenghuaShell

# 检查应用私有目录里的资源
adb shell su -c 'ls -la /data/data/com.menghua.ace5pro/files/webroot/'
```

错误页会直接显示 `spawn` 失败的具体路径与 errno，便于判断是 PATH 问题还是权限问题。
