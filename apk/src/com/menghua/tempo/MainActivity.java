package com.menghua.tempo;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.res.Configuration;
import android.graphics.Color;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.util.Log;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.window.BackEvent;
import android.window.OnBackAnimationCallback;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;
import android.webkit.ConsoleMessage;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.TextView;

import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;

/**
 * 「萤律」（梦华萤律 · Menghua Tempo 桌面入口）—— APK 外壳（V2.5.3 / 20503）。
 *
 * 职责：
 *   1. 检查 Root 并引导首次授权
 *   2. 探测主模块目录（优先 menghua_tempo，兼容 menghua_ace5pro）并一次性吸收旧壳偏好
 *   3. 把模块的 webroot 复制到应用私有目录（绕过 SELinux）
 *   4. 用 WebView 加载，注入 window.ksu 的等价实现，并桥接系统 fontScale 防二次乘积放大
 *   5. 处理 Edge-to-Edge 系统栏 insets、返回键栈、文件选图与外链
 */
public final class MainActivity extends Activity {

    private static final String ASSET_HOST = "appassets.local";
    private static final String START_URL = "https://" + ASSET_HOST + "/index.html";
    private static final String TAG_WEBVIEW = "TempoWebView";
    private static final int REQ_POST_NOTIFICATIONS = 20402;
    private static final int REQ_FILE_CHOOSER = 20500;
    static final int PERM_TARGET_NONE = 0;
    static final int PERM_TARGET_LIVE_NOTIFY = 1;
    static final int PERM_TARGET_PLUG_SUMMARY = 2;
    /** WebView 本地资源安全响应头：内联脚本/样式与 data/blob 图标放行，框架与对象一律隔离。 */
    private static final String CSP_HEADER =
            "default-src 'self'; "
                    + "script-src 'self' 'unsafe-inline'; "
                    + "style-src 'self' 'unsafe-inline'; "
                    + "img-src 'self' data: blob:; "
                    + "font-src 'self' data:; "
                    + "connect-src 'self' https://github.com https://raw.githubusercontent.com "
                    + "https://objects.githubusercontent.com https://cdn.jsdelivr.net; "
                    + "frame-src 'none'; child-src 'none'; object-src 'none'; "
                    + "base-uri 'self'; form-action 'none';";

    private FrameLayout root;
    private WebView webView;
    private final ShellExecutor shell = new ShellExecutor();
    private KsuBridge bridge;
    private File webrootDir;
    private ValueCallback<Uri[]> filePathCallback;
    private volatile String activeModuleDir = ShellState.MODULE_DIR;
    private volatile String lastWallpaperQuery = null;
    private volatile String lastHeroBgQuery = null;
    private volatile String lastSysStageQuery = null;

    private int lastTop = -1;
    private int lastBottom = -1;
    private int lastIme = -1;
    private volatile String pendingNavTarget = null;
    private volatile boolean pageLoaded = false;
    private volatile int hostBackdropColor = 0;
    private volatile int pendingNotifPermTarget = PERM_TARGET_NONE;
    private BroadcastReceiver hostPowerReceiver;
    private boolean backInterceptActive = false;
    private boolean predictiveBackEnabled = true;
    private Object registeredBackCallback = null;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        enableEdgeToEdge();
        captureNavTarget(getIntent());
        ShellState.registerDynamicShortcuts(this);

        webrootDir = new File(getFilesDir(), "webroot");
        root = new FrameLayout(this);
        root.setBackgroundColor(bgColor());
        setContentView(root);

        refreshNativeBackCallback();
        showLoading();
        prepareAsync();
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        captureNavTarget(intent);
        dispatchPendingNavTargetJs();
    }

    private void captureNavTarget(Intent it) {
        if (it == null) {
            return;
        }
        String t = it.getStringExtra("tempo_target");
        if ("battery_detail".equals(t) || "diag_sessions".equals(t)) {
            pendingNavTarget = t;
        }
    }

    private void dispatchPendingNavTargetJs() {
        final String t = pendingNavTarget;
        if (!pageLoaded || t == null || webView == null) {
            return;
        }
        pendingNavTarget = null;
        evalJs("if(typeof window.__menghuaNavigateTarget==='function'){"
                + "window.__menghuaNavigateTarget(" + KsuBridge.jsStr(t) + ");}");
    }

    /** 开启 Edge-to-Edge 全屏透明状态栏/导航栏，让自定义壁纸完整穿透系统栏背后。 */
    @SuppressWarnings("deprecation")
    private void enableEdgeToEdge() {
        try {
            Window window = getWindow();
            if (window == null) {
                return;
            }
            boolean night = isNightMode();
            window.setStatusBarColor(Color.TRANSPARENT);
            window.setNavigationBarColor(Color.TRANSPARENT);
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                window.setStatusBarContrastEnforced(false);
                window.setNavigationBarContrastEnforced(false);
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                window.setDecorFitsSystemWindows(false);
                WindowInsetsController c = window.getInsetsController();
                if (c != null) {
                    int mask = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                            | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
                    c.setSystemBarsAppearance(night ? 0 : mask, mask);
                }
            } else {
                int flags = View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                        | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION;
                if (!night) {
                    flags = flags | View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR
                            | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
                }
                window.getDecorView().setSystemUiVisibility(flags);
            }
        } catch (Throwable ignored) {
        }
    }

    /** 当前系统是否处于深色模式（夜间用纯黑窗口底，避免冷启动闪白屏）。 */
    private boolean isNightMode() {
        int mode = getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK;
        return mode == Configuration.UI_MODE_NIGHT_YES;
    }

    private int bgColor() {
        return isNightMode() ? Color.parseColor("#0E152B") : Color.parseColor("#EBF4FA");
    }

    /** 供 KsuBridge.syncSystemBars 同步宿主容器底色（兼容前端手动亮/暗切换与 AMOLED 纯黑模式）。 */
    void applyHostBackdrop(boolean isDark, boolean isAmoled) {
        int c = isDark ? (isAmoled ? Color.BLACK : Color.parseColor("#0E152B"))
                : Color.parseColor("#EBF4FA");
        hostBackdropColor = c;
        if (root != null) {
            root.setBackgroundColor(c);
        }
        if (webView != null) {
            webView.setBackgroundColor(c);
        }
    }

    /** 当前宿主容器底色：优先沿用前端同步过的亮/暗/AMOLED 状态，避免系统配置变化覆写纯黑。 */
    private int currentBackdropColor() {
        int c = hostBackdropColor;
        return c != 0 ? c : bgColor();
    }

    /**
     * 读取当前 Android 系统字体缩放比例（钳位 0.85 ~ 1.60）。
     * WebView 自身已锁死 setTextZoom(100)，前端选「跟随系统」时仅消费此比例一次，
     * 彻底杜绝系统 textZoom 与前端字号发生乘积式二次放大。
     */
    float getHostFontScale() {
        try {
            float scale = getResources().getConfiguration().fontScale;
            if (Float.isNaN(scale) || Float.isInfinite(scale) || scale <= 0f) {
                return 1.0f;
            }
            if (scale < 0.85f) scale = 0.85f;
            if (scale > 1.60f) scale = 1.60f;
            return Math.round(scale * 1000f) / 1000f;
        } catch (Throwable t) {
            return 1.0f;
        }
    }

    @Override
    public void onConfigurationChanged(Configuration newConfig) {
        super.onConfigurationChanged(newConfig);
        try {
            int c = currentBackdropColor();
            if (root != null) {
                root.setBackgroundColor(c);
            }
            if (webView != null) {
                webView.setBackgroundColor(c);
            }
            injectHostFontScaleJs();
        } catch (Throwable ignored) {
        }
    }

    // ==================== 启动流程 ====================

    private void prepareAsync() {
        Thread t = new Thread(new Runnable() {
            @Override
            public void run() {
                prepareBlocking();
            }
        }, "prepare");
        t.setDaemon(true);
        t.start();
    }

    private void prepareBlocking() {
        ShellState.clearModuleDirCache();
        if (!shell.checkRoot()) {
            ShellExecutor.Result probe = shell.exec("id -u", 15000L);
            postError("未取得 Root 权限\n\n"
                    + "「萤律」是梦华萤律的桌面入口。\n"
                    + "请在弹出的授权窗口中允许「萤律」\n"
                    + "（KernelSU / SukiSU / Magisk）\n\n"
                    + "诊断信息：\ncode=" + probe.code + "\n"
                    + "out=" + (probe.out.trim().isEmpty() ? "(空)" : probe.out.trim()) + "\n"
                    + "err=" + (probe.err.isEmpty() ? "(空)" : probe.err)
                    + "\n\nspawn:\n"
                    + (ShellExecutor.lastError.isEmpty() ? "(无)" : ShellExecutor.lastError));
            return;
        }

        String modDir = ShellState.resolveActiveModuleDir(shell);
        if (modDir == null) {
            postError("未检测到主模块\n\n"
                    + "「萤律」是梦华萤律的桌面入口。\n"
                    + "请先刷入「梦华萤律」模块并重启，\n"
                    + "再打开本应用。");
            return;
        }
        activeModuleDir = modDir;
        ShellState.migrateLegacyPrefsIfNeeded(this, shell, modDir);

        // 按模块目录与版本缓存 webroot：目录/版本/核心前端文件/自定义壁纸未变且文件完整时跳过删拷，加快冷启动
        ShellExecutor.Result verRes = shell.exec(
                "echo 'dir=" + modDir + "' && "
                        + "grep -E '^(id|version|versionCode)=' '" + modDir + "/module.prop' && "
                        + "stat -c %Y '" + modDir + "/webroot/index.html' "
                        + "'" + modDir + "/webroot/app.js' "
                        + "'" + modDir + "/webroot/style.css' "
                        + "'" + modDir + "/webroot/material.css' && "
                        + "for _wp in custom_wallpaper.jpg custom_hero_bg.jpg; do "
                        + "[ -f '" + modDir + "/webroot/'\"$_wp\" ] "
                        + "&& stat -c %Y '" + modDir + "/webroot/'\"$_wp\" || echo 0; done");
        String modVer = verRes.out.trim();
        android.content.SharedPreferences prefs = getSharedPreferences("menghua_apk", MODE_PRIVATE);
        boolean needCopy = verRes.code != 0
                || !modVer.equals(prefs.getString("webroot_key", ""))
                || !new File(webrootDir, "index.html").isFile()
                || !new File(webrootDir, "app.js").isFile();

        if (needCopy) {
            deleteRecursive(webrootDir);
            if (!webrootDir.isDirectory() && !webrootDir.mkdirs()) {
                postError("无法创建资源目录");
                return;
            }

            String dst = webrootDir.getAbsolutePath();
            // 以 root 复制后必须把属主改回本应用，否则 700 权限下应用自己读不到
            int uid = android.os.Process.myUid();
            ShellExecutor.Result cp = shell.exec(
                    "for _f in '" + modDir + "'/webroot/* '" + modDir + "'/webroot/.*; do "
                            + "[ -e \"$_f\" ] || continue; "
                            + "_b=${_f##*/}; "
                            + "case \"$_b\" in .|..|.sys_wp_stage*) continue ;; esac; "
                            + "cp -rf \"$_f\" '" + dst + "' || exit 1; "
                            + "done"
                            + " && chown -R " + uid + ":" + uid + " '" + dst + "'"
                            + " && chmod -R 700 '" + dst + "'"
                            + " && echo __COPIED__");
            if (!cp.out.contains("__COPIED__")) {
                String detail = cp.out.trim();
                if (detail.isEmpty()) {
                    detail = cp.err.trim();
                }
                if (detail.isEmpty()) {
                    detail = "未知错误";
                }
                postError("复制 WebUI 资源失败\n\n" + detail);
                return;
            }
            prefs.edit().putString("webroot_key", modVer).apply();
        }

        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                showWebView();
            }
        });
    }

    private void postError(final String message) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                showError(message);
            }
        });
    }

    // ==================== WebView ====================

    @SuppressLint({"SetJavaScriptEnabled", "AddJavascriptInterface"})
    private void showWebView() {
        if (isFinishing() || isDestroyed()) {
            return;
        }
        if (webView != null) {
            return;
        }

        webView = new WebView(this);
        webView.setLayoutParams(new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        webView.setBackgroundColor(currentBackdropColor());

        WebSettings s = webView.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setDatabaseEnabled(true);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setSupportZoom(false);
        s.setBuiltInZoomControls(false);
        s.setTextZoom(100);
        s.setCacheMode(WebSettings.LOAD_NO_CACHE);
        s.setMediaPlaybackRequiresUserGesture(true);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.LOLLIPOP) {
            s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        }

        bridge = new KsuBridge(this, shell, activeModuleDir);
        webView.addJavascriptInterface(bridge, "ksu");

        webView.setWebViewClient(new WebViewClient() {
            @Override
            public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
                return serveLocal(request.getUrl());
            }

            @Override
            @SuppressWarnings("deprecation")
            public WebResourceResponse shouldInterceptRequest(WebView view, String url) {
                return serveLocal(Uri.parse(url));
            }

            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                return handleUrl(request.getUrl());
            }

            @Override
            @SuppressWarnings("deprecation")
            public boolean shouldOverrideUrlLoading(WebView view, String url) {
                return handleUrl(Uri.parse(url));
            }

            @Override
            public void onPageFinished(WebView view, String url) {
                pageLoaded = true;
                injectHostFontScaleJs();
                if (lastTop >= 0 && lastBottom >= 0) {
                    injectInsetsJs(lastTop, lastBottom, lastIme < 0 ? 0 : lastIme);
                }
                applyInsets();
                dispatchPendingNavTargetJs();
                evalJs("window.__menghuaSyncBackState && window.__menghuaSyncBackState();");
            }
        });

        webView.setWebChromeClient(new WebChromeClient() {
            @Override
            public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> callback,
                                             FileChooserParams params) {
                if (filePathCallback != null) {
                    try {
                        filePathCallback.onReceiveValue(null);
                    } catch (Throwable ignored) {
                    }
                    filePathCallback = null;
                }
                filePathCallback = callback;
                Intent intent;
                try {
                    intent = (params != null) ? params.createIntent() : null;
                } catch (Throwable ignored) {
                    intent = null;
                }
                if (intent == null) {
                    intent = new Intent(Intent.ACTION_GET_CONTENT);
                    intent.addCategory(Intent.CATEGORY_OPENABLE);
                    intent.setType("image/*");
                } else {
                    String[] accepts = (params != null) ? params.getAcceptTypes() : null;
                    if (accepts != null && accepts.length > 0 && accepts[0] != null
                            && accepts[0].startsWith("image/")) {
                        intent.setType("image/*");
                    }
                }
                try {
                    startActivityForResult(Intent.createChooser(intent, "选择图片"), REQ_FILE_CHOOSER);
                    return true;
                } catch (Throwable e) {
                    if (filePathCallback != null) {
                        try {
                            filePathCallback.onReceiveValue(null);
                        } catch (Throwable ignored) {
                        }
                        filePathCallback = null;
                    }
                    return false;
                }
            }

            @Override
            public boolean onConsoleMessage(ConsoleMessage cm) {
                if (cm == null) {
                    return true;
                }
                String message = cm.message();
                if (message == null) {
                    message = "";
                }
                String source = cm.sourceId();
                if (source == null) {
                    source = "";
                }
                String line = source + ":" + cm.lineNumber() + " " + message;
                ConsoleMessage.MessageLevel level = cm.messageLevel();
                if (level == ConsoleMessage.MessageLevel.ERROR) {
                    Log.e(TAG_WEBVIEW, line);
                } else if (level == ConsoleMessage.MessageLevel.WARNING) {
                    Log.w(TAG_WEBVIEW, line);
                } else {
                    Log.d(TAG_WEBVIEW, line);
                }
                return true;
            }
        });

        webView.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            @Override
            public WindowInsets onApplyWindowInsets(View v, WindowInsets insets) {
                updateInsets(insets);
                return insets;
            }
        });

        root.removeAllViews();
        root.addView(webView);
        pageLoaded = false;
        webView.loadUrl(START_URL);
        applyInsets();
    }

    /** 把请求映射到应用私有目录里的 webroot 文件。 */
    private WebResourceResponse serveLocal(Uri uri) {
        if (uri == null) {
            return null;
        }
        if (!"https".equals(uri.getScheme())) {
            return null;
        }
        if (!ASSET_HOST.equals(uri.getHost())) {
            return null;
        }

        String path = uri.getPath();
        if (path == null || path.isEmpty() || "/".equals(path)) {
            path = "/index.html";
        }
        if (path.contains("..")) {
            return notFound();
        }

        // 运行期自定义壁纸 / 首页状态卡背景图 / 系统桌面壁纸暂存热同步（无需重启 APK 即刻生效）
        if ("/custom_wallpaper.jpg".equals(path)) {
            syncCustomAsset("custom_wallpaper.jpg", uri.getQuery(), 0);
        } else if ("/custom_hero_bg.jpg".equals(path)) {
            syncCustomAsset("custom_hero_bg.jpg", uri.getQuery(), 1);
        } else if ("/.sys_wp_stage.jpg".equals(path)
                || "/.sys_wp_stage.png".equals(path)
                || "/.sys_wp_stage.webp".equals(path)) {
            syncCustomAsset(path.substring(1), uri.getQuery(), 2);
        }

        File f = new File(webrootDir, path.substring(1));
        try {
            String rootPath = webrootDir.getCanonicalPath();
            String abs = f.getCanonicalPath();
            if (!abs.startsWith(rootPath + File.separator)) {
                return notFound();
            }
            if (!f.isFile()) {
                return notFound();
            }
            Map<String, String> headers = new HashMap<String, String>();
            headers.put("Cache-Control", "no-store");
            headers.put("Content-Security-Policy", CSP_HEADER);
            String mime = mimeOf(path);
            return new WebResourceResponse(
                    mime, isTextMime(mime) ? "UTF-8" : null, 200, "OK", headers, new FileInputStream(f));
        } catch (Exception e) {
            return notFound();
        }
    }

    /** 把模块目录最新自定义图片或系统壁纸暂存文件同步到应用私有 webrootDir。 */
    private void syncCustomAsset(String fileName, String query, int slotKind) {
        String key = fileName + "?" + ((query == null) ? "" : query);
        File dstFile = new File(webrootDir, fileName);
        String prevKey = (slotKind == 1) ? lastHeroBgQuery
                : ((slotKind == 2) ? lastSysStageQuery : lastWallpaperQuery);
        if (key.equals(prevKey) && dstFile.isFile()) {
            return;
        }
        String src = activeModuleDir + "/webroot/" + fileName;
        String dst = dstFile.getAbsolutePath();
        int uid = android.os.Process.myUid();
        String r = runSuShort(
                "if [ -f '" + src + "' ]; then "
                        + "cp -f '" + src + "' '" + dst + "'"
                        + " && chown " + uid + ":" + uid + " '" + dst + "'"
                        + " && chmod 600 '" + dst + "'"
                        + " && echo __WP_OK__; "
                        + "else rm -f '" + dst + "'; echo __WP_NONE__; fi");
        if (r.contains("__WP_OK__") || r.contains("__WP_NONE__")) {
            if (slotKind == 1) {
                lastHeroBgQuery = key;
            } else if (slotKind == 2) {
                lastSysStageQuery = key;
            } else {
                lastWallpaperQuery = key;
            }
        }
    }

    private static WebResourceResponse notFound() {
        Map<String, String> headers = new HashMap<String, String>();
        headers.put("Cache-Control", "no-store");
        headers.put("Content-Security-Policy", CSP_HEADER);
        byte[] body = "<meta charset='utf-8'><body style='font:14px sans-serif;color:#6B6B70;padding:24px'>"
                .concat("<b>资源缺失</b><br><br>未找到请求的 WebUI 文件。<br>")
                .concat("请确认「梦华萤律」主模块已正确安装，然后重启本应用。")
                .getBytes();
        return new WebResourceResponse("text/html", "UTF-8", 404, "Not Found",
                headers, new ByteArrayInputStream(body));
    }

    /** 文本类 MIME 才传 UTF-8；二进制图片/字体必须传 null，避免解码错乱。 */
    private static boolean isTextMime(String mime) {
        if (mime == null) {
            return false;
        }
        return mime.startsWith("text/")
                || "application/javascript".equals(mime)
                || "application/json".equals(mime)
                || "image/svg+xml".equals(mime);
    }

    private static final String[] SU_SHORT_CANDIDATES = {
            "/system/bin/su",
            "/debug_ramdisk/su",
            "/sbin/su",
            "/data/adb/ksu/bin/su",
            "/data/adb/ap/bin/su",
            "/system/xbin/su",
            "su"
    };
    private static final int SU_SHORT_MAX_BYTES = 65536;
    private static final long SU_SHORT_TIMEOUT_SEC = 5L;

    /** 独立短生命周期 su -c 执行（不经过 ShellExecutor 全局锁，带多路径回退与 5s 超时），返回合并输出。 */
    private static String runSuShort(String cmd) {
        Process p = null;
        for (int i = 0; i < SU_SHORT_CANDIDATES.length; i++) {
            String bin = SU_SHORT_CANDIDATES[i];
            if (!"su".equals(bin) && !new File(bin).exists()) {
                continue;
            }
            try {
                p = new ProcessBuilder(bin, "-c", cmd).redirectErrorStream(true).start();
                break;
            } catch (Exception ignored) {
                p = null;
            }
        }
        if (p == null) {
            return "";
        }
        final java.io.InputStream in = p.getInputStream();
        final java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        Thread reader = new Thread(new Runnable() {
            @Override
            public void run() {
                byte[] buf = new byte[512];
                int total = 0;
                try {
                    int n;
                    while ((n = in.read(buf)) > 0) {
                        int allow = Math.min(n, SU_SHORT_MAX_BYTES - total);
                        if (allow > 0) {
                            bos.write(buf, 0, allow);
                            total += allow;
                        }
                    }
                } catch (Exception ignored) {
                }
            }
        }, "tempo-su-short");
        reader.setDaemon(true);
        reader.start();
        try {
            boolean done = p.waitFor(SU_SHORT_TIMEOUT_SEC, java.util.concurrent.TimeUnit.SECONDS);
            if (!done) {
                p.destroyForcibly();
                try {
                    reader.join(300L);
                } catch (InterruptedException ignored) {
                    Thread.currentThread().interrupt();
                }
                return "";
            }
            reader.join(500L);
            return new String(bos.toByteArray(), "UTF-8");
        } catch (Exception e) {
            p.destroyForcibly();
            return "";
        }
    }

    private static String mimeOf(String path) {
        String p = path.toLowerCase();
        if (p.endsWith(".html") || p.endsWith(".htm")) return "text/html";
        if (p.endsWith(".js")) return "application/javascript";
        if (p.endsWith(".css")) return "text/css";
        if (p.endsWith(".json")) return "application/json";
        if (p.endsWith(".svg")) return "image/svg+xml";
        if (p.endsWith(".png")) return "image/png";
        if (p.endsWith(".jpg") || p.endsWith(".jpeg")) return "image/jpeg";
        if (p.endsWith(".webp")) return "image/webp";
        if (p.endsWith(".woff2")) return "font/woff2";
        return "application/octet-stream";
    }

    /** 站内链接交给 WebView，站外链接跳浏览器。 */
    private boolean handleUrl(Uri uri) {
        if (uri == null) {
            return false;
        }
        String host = uri.getHost();
        String scheme = uri.getScheme();
        if (ASSET_HOST.equals(host)) {
            return !"https".equals(scheme);
        }
        if (host != null && host.contains("kernelsu.org")) {
            return true;
        }
        if ("http".equals(scheme) || "https".equals(scheme)) {
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, uri));
            } catch (Exception ignored) {
            }
            return true;
        }
        return true;
    }

    // ==================== 系统栏 insets 与字号缩放注入 ====================

    private void applyInsets() {
        if (webView != null) {
            webView.requestApplyInsets();
        }
    }

    private void updateInsets(WindowInsets insets) {
        if (insets == null) {
            return;
        }
        int topPx;
        int bottomPx;
        int imePx = 0;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            android.graphics.Insets sb = insets.getInsets(
                    WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            topPx = sb.top;
            bottomPx = sb.bottom;
            android.graphics.Insets ime = insets.getInsets(WindowInsets.Type.ime());
            imePx = ime.bottom;
        } else {
            topPx = insets.getSystemWindowInsetTop();
            bottomPx = insets.getSystemWindowInsetBottom();
        }
        float density = getResources().getDisplayMetrics().density;
        if (density <= 0f) {
            density = 1f;
        }
        int top = (int) Math.ceil(topPx / density);
        int bottom = (int) Math.ceil(bottomPx / density);
        int ime = (int) Math.ceil(imePx / density);
        if (top == lastTop && bottom == lastBottom && ime == lastIme) {
            return;
        }
        lastTop = top;
        lastBottom = bottom;
        lastIme = ime;
        injectInsetsJs(top, bottom, ime);
    }

    /**
     * 注入系统栏与软键盘 insets（CSS px）。
     * --window-inset-ime 由前端 style.css 自行按 --ui-zoom 换算，Java 侧不重复除缩放比。
     */
    private void injectInsetsJs(int topCssPx, int bottomCssPx, int imeCssPx) {
        evalJs("(function(){var r=document.documentElement.style;"
                + "r.setProperty('--window-inset-top','" + topCssPx + "px');"
                + "r.setProperty('--window-inset-bottom','" + bottomCssPx + "px');"
                + "r.setProperty('--window-inset-ime','" + imeCssPx + "px');"
                + "})();");
    }

    private void injectHostFontScaleJs() {
        String s = String.format(Locale.US, "%.3f", getHostFontScale());
        evalJs("(function(){window.__MHT_HOST_FONT_SCALE__=" + s + ";"
                + "if(typeof window.__onHostFontScaleChange==='function'){"
                + "window.__onHostFontScaleChange(" + s + ");}})();");
    }

    // ==================== 状态界面 ====================

    private void showLoading() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setGravity(Gravity.CENTER);
        box.setLayoutParams(new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        box.addView(new ProgressBar(this));

        TextView tv = new TextView(this);
        tv.setText("正在启动「萤律」…");
        tv.setTextColor(isNightMode() ? Color.parseColor("#B8CDF0") : Color.parseColor("#3E5D70"));
        tv.setTextSize(14f);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        tlp.topMargin = dp(16);
        box.addView(tv, tlp);

        root.removeAllViews();
        root.addView(box);
    }

    private void showError(String message) {
        if (isFinishing() || isDestroyed()) {
            return;
        }
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setGravity(Gravity.CENTER);
        box.setPadding(dp(32), dp(32), dp(32), dp(32));
        box.setLayoutParams(new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        TextView title = new TextView(this);
        title.setText("无法启动「萤律」");
        title.setTextSize(20f);
        title.setTextColor(isNightMode() ? Color.WHITE : Color.parseColor("#1F1F22"));
        box.addView(title);

        TextView body = new TextView(this);
        body.setText(message);
        body.setTextSize(14f);
        body.setTextColor(isNightMode() ? Color.parseColor("#B0B3B8") : Color.parseColor("#6B6B70"));
        body.setLineSpacing(dp(4), 1f);
        LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        blp.topMargin = dp(16);
        box.addView(body, blp);

        TextView btn = new TextView(this);
        btn.setText("重试");
        btn.setTextSize(15f);
        btn.setTextColor(Color.WHITE);
        btn.setGravity(Gravity.CENTER);
        btn.setBackgroundColor(Color.parseColor("#0EA8A6"));
        btn.setPadding(dp(28), dp(12), dp(28), dp(12));
        btn.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                showLoading();
                prepareAsync();
            }
        });
        LinearLayout.LayoutParams btnLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        btnLp.topMargin = dp(28);
        box.addView(btn, btnLp);

        root.removeAllViews();
        root.addView(box);
    }

    private int dp(int v) {
        return (int) (getResources().getDisplayMetrics().density * v + 0.5f);
    }

    // ==================== 生命周期与通知权限 ====================

    void requestNotificationPermission() {
        requestNotificationPermission(PERM_TARGET_LIVE_NOTIFY);
    }

    /**
     * 按请求来源申请通知权限：仅「实时通知」或「拔线小结」其中之一被用户显式开启时才会触发，
     * 授权结果只回写对应的偏好，避免仅开启拔线小结时无条件强开 KEY_LIVE_NOTIFY。
     */
    void requestNotificationPermission(final int target) {
        final int t = (target == PERM_TARGET_PLUG_SUMMARY)
                ? PERM_TARGET_PLUG_SUMMARY : PERM_TARGET_LIVE_NOTIFY;
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (Build.VERSION.SDK_INT < 33) {
                    return;
                }
                try {
                    pendingNotifPermTarget = t;
                    requestPermissions(
                            new String[] { "android.permission.POST_NOTIFICATIONS" },
                            REQ_POST_NOTIFICATIONS);
                } catch (Throwable ignored) {
                    pendingNotifPermTarget = PERM_TARGET_NONE;
                }
            }
        });
    }

    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions,
                                           int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        if (requestCode != REQ_POST_NOTIFICATIONS) {
            return;
        }
        int target = pendingNotifPermTarget;
        pendingNotifPermTarget = PERM_TARGET_NONE;
        boolean granted = ShellState.hasNotifPermission(this);
        if (granted) {
            try {
                if (target == PERM_TARGET_PLUG_SUMMARY) {
                    ShellState.prefs(this).edit()
                            .putBoolean(ShellState.KEY_PLUG_SUMMARY, true).commit();
                } else if (target == PERM_TARGET_LIVE_NOTIFY) {
                    ShellState.prefs(this).edit()
                            .putBoolean(ShellState.KEY_LIVE_NOTIFY, true).commit();
                }
            } catch (Throwable ignored) {
            }
            if (target == PERM_TARGET_LIVE_NOTIFY && ShellState.isPlugged(this)) {
                ShellState.startChargingService(this);
            }
        }
        evalJs("window.__menghuaShellNotifyPerm && window.__menghuaShellNotifyPerm("
                + (granted ? "true" : "false") + ");");
    }

    @Override
    protected void onResume() {
        super.onResume();
        registerHostPowerReceiver();
        try {
            if (ShellState.isLiveNotifyEnabled(this)
                    && ShellState.isPlugged(this)
                    && ShellState.hasNotifPermission(this)) {
                ShellState.startChargingService(this);
            }
        } catch (Throwable ignored) {
        }
        injectHostFontScaleJs();
        evalJs("window.__menghuaShellSync && window.__menghuaShellSync();");
        dispatchPendingNavTargetJs();
        TempoWidgetProvider.requestAsyncUpdate(this, false);
    }

    @Override
    protected void onPause() {
        unregisterHostPowerReceiver();
        super.onPause();
    }

    /**
     * 前台动态接收插拔电广播：Android 8+ 起 ACTION_POWER_CONNECTED/DISCONNECTED 属被拦截的
     * 静态隐式广播，这里由活跃 Activity 注册的合法动态接收器兜底刷新通知服务与桌面小组件。
     */
    private void registerHostPowerReceiver() {
        try {
            if (hostPowerReceiver != null) {
                return;
            }
            hostPowerReceiver = new BroadcastReceiver() {
                @Override
                public void onReceive(Context context, Intent intent) {
                    if (intent == null || intent.getAction() == null) {
                        return;
                    }
                    String a = intent.getAction();
                    if (Intent.ACTION_POWER_CONNECTED.equals(a)) {
                        try {
                            if (ShellState.isLiveNotifyEnabled(MainActivity.this)
                                    && ShellState.hasNotifPermission(MainActivity.this)
                                    && ShellState.isPlugged(MainActivity.this)) {
                                ShellState.startChargingService(MainActivity.this);
                            }
                        } catch (Throwable ignored) {
                        }
                        TempoWidgetProvider.requestAsyncUpdate(getApplicationContext(), false);
                    } else if (Intent.ACTION_POWER_DISCONNECTED.equals(a)) {
                        ShellState.stopChargingService(MainActivity.this);
                        TempoWidgetProvider.requestAsyncUpdate(getApplicationContext(), false);
                    }
                }
            };
            IntentFilter f = new IntentFilter();
            f.addAction(Intent.ACTION_POWER_CONNECTED);
            f.addAction(Intent.ACTION_POWER_DISCONNECTED);
            if (Build.VERSION.SDK_INT >= 33) {
                registerReceiver(hostPowerReceiver, f, Context.RECEIVER_NOT_EXPORTED);
            } else {
                registerReceiver(hostPowerReceiver, f);
            }
        } catch (Throwable ignored) {
            hostPowerReceiver = null;
        }
    }

    private void unregisterHostPowerReceiver() {
        try {
            if (hostPowerReceiver != null) {
                unregisterReceiver(hostPowerReceiver);
            }
        } catch (Throwable ignored) {
        }
        hostPowerReceiver = null;
    }

    void evalJs(String js) {
        if (isFinishing() || isDestroyed()) {
            return;
        }
        if (webView == null) {
            return;
        }
        try {
            webView.evaluateJavascript(js, null);
        } catch (Exception ignored) {
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode != REQ_FILE_CHOOSER) {
            return;
        }
        ValueCallback<Uri[]> cb = filePathCallback;
        filePathCallback = null;
        if (cb == null) {
            return;
        }
        Uri[] results = null;
        try {
            if (resultCode == Activity.RESULT_OK && data != null) {
                results = WebChromeClient.FileChooserParams.parseResult(resultCode, data);
                if ((results == null || results.length == 0) && data.getData() != null) {
                    results = new Uri[] { data.getData() };
                }
            }
        } catch (Throwable ignored) {
            results = null;
        }
        try {
            cb.onReceiveValue(results);
        } catch (Throwable ignored) {
        }
    }

    /**
     * 更新 Android 13/14+ 原生预测性返回调度器注册状态（严格匿名内部类，零 Lambda）：
     * - 顶层无弹层/二级页且开启预测性返回：不注册拦截回调，系统直接接管窗口缩小回桌面预测动画；
     * - 处于二级页/弹层且开启预测性返回（API 34+）：通过 OnBackAnimationCallback 将侧滑进度实时推给 WebUI；
     * - 关闭预测性返回或 API 33：注册普通 OnBackInvokedCallback 执行无预览瞬时返回。
     */
    void updateBackInterceptState(boolean intercept, boolean predictive) {
        if (this.backInterceptActive == intercept && this.predictiveBackEnabled == predictive
                && (registeredBackCallback != null || (!intercept && predictive))) {
            return;
        }
        this.backInterceptActive = intercept;
        this.predictiveBackEnabled = predictive;
        refreshNativeBackCallback();
    }

    private void unregisterNativeBackCallback() {
        if (Build.VERSION.SDK_INT >= 33 && registeredBackCallback != null) {
            try {
                getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(
                        (OnBackInvokedCallback) registeredBackCallback);
            } catch (Throwable ignored) {
            }
            registeredBackCallback = null;
        }
    }

    private void refreshNativeBackCallback() {
        if (Build.VERSION.SDK_INT < 33) {
            return;
        }
        unregisterNativeBackCallback();
        // 顶层且启用预测性返回：完全交还系统以展示原生回桌面缩小预览动画
        if (!backInterceptActive && predictiveBackEnabled) {
            return;
        }
        try {
            OnBackInvokedCallback cb;
            if (Build.VERSION.SDK_INT >= 34 && predictiveBackEnabled && backInterceptActive) {
                cb = new OnBackAnimationCallback() {
                    @Override
                    public void onBackStarted(BackEvent backEvent) {
                        if (backEvent == null) {
                            return;
                        }
                        String p = String.format(Locale.US, "%.4f", backEvent.getProgress());
                        int edge = backEvent.getSwipeEdge();
                        evalJs("window.__onPredictiveBackProgress&&window.__onPredictiveBackProgress("
                                + p + "," + edge + ");");
                    }

                    @Override
                    public void onBackProgressed(BackEvent backEvent) {
                        if (backEvent == null) {
                            return;
                        }
                        String p = String.format(Locale.US, "%.4f", backEvent.getProgress());
                        int edge = backEvent.getSwipeEdge();
                        evalJs("window.__onPredictiveBackProgress&&window.__onPredictiveBackProgress("
                                + p + "," + edge + ");");
                    }

                    @Override
                    public void onBackCancelled() {
                        evalJs("window.__onPredictiveBackCancel&&window.__onPredictiveBackCancel();");
                    }

                    @Override
                    public void onBackInvoked() {
                        evalJs("window.__onPredictiveBackReset&&window.__onPredictiveBackReset();");
                        onBackPressed();
                    }
                };
            } else {
                cb = new OnBackInvokedCallback() {
                    @Override
                    public void onBackInvoked() {
                        evalJs("window.__onPredictiveBackReset&&window.__onPredictiveBackReset();");
                        onBackPressed();
                    }
                };
            }
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    OnBackInvokedDispatcher.PRIORITY_DEFAULT, cb);
            registeredBackCallback = cb;
        } catch (Throwable ignored) {
        }
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (webView == null) {
            super.onBackPressed();
            return;
        }
        String probe = "(function(){"
                + "var w=document.getElementById('wizardLayer');"
                + "if(w && !w.hidden){var wp=document.getElementById('wizardPrev');"
                + "if(wp && !wp.hidden && !wp.disabled){wp.click();return 'back';}"
                + "var ws=document.getElementById('wizardSkip');if(ws){ws.click();return 'closed';}}"
                + "if(typeof window.__menghuaHandleBack==='function'&&window.__menghuaHandleBack()){return 'back';}"
                + "var g=document.querySelector('.modal-backdrop:not(.csv-modal-backdrop):not([hidden])');"
                + "if(g){var gb=g.querySelector('#modalCancel,[data-close]');"
                + "if(gb){gb.click();return 'closed';}}"
                + "var cr=document.getElementById('cropModal');"
                + "if(cr && !cr.hidden){var cb=cr.querySelector('#cropCancelBtn,[data-close]');"
                + "if(cb){cb.click();return 'closed';}}"
                + "var l=document.querySelector('.mx-sheet-layer.is-open');"
                + "if(l){var d=l.querySelector('[data-close]');if(d){d.click();return 'closed';}}"
                + "var m=document.querySelector('.csv-modal-backdrop:not([hidden])');"
                + "if(m){var c=document.getElementById('csvModalClose');if(c){c.click();return 'closed';}}"
                + "var sb=document.getElementById('topbarSubpage');"
                + "if(sb && !sb.hidden){var bk=document.getElementById('subpageBackBtn');if(bk){bk.click();return 'back';}}"
                + "if(history.state&&history.state.mhtLayer){history.back();return 'back';}"
                + "if(history.length>1&&document.querySelector('#app.is-subpage')){history.back();return 'back';}"
                + "return 'exit';"
                + "})()";
        try {
            webView.evaluateJavascript(probe, new ValueCallback<String>() {
                @Override
                public void onReceiveValue(String value) {
                    if (value != null && (value.contains("closed") || value.contains("back"))) {
                        return;
                    }
                    finish();
                }
            });
        } catch (Exception e) {
            finish();
        }
    }

    @Override
    protected void onDestroy() {
        unregisterHostPowerReceiver();
        unregisterNativeBackCallback();
        if (filePathCallback != null) {
            try {
                filePathCallback.onReceiveValue(null);
            } catch (Throwable ignored) {
            }
            filePathCallback = null;
        }
        if (bridge != null) {
            bridge.shutdown();
        }
        if (webView != null) {
            try {
                root.removeView(webView);
                webView.removeJavascriptInterface("ksu");
                webView.stopLoading();
                webView.destroy();
            } catch (Exception ignored) {
            }
            webView = null;
        }
        shell.destroy();
        super.onDestroy();
    }

    // ==================== 工具 ====================

    private static void deleteRecursive(File f) {
        if (f == null || !f.exists()) {
            return;
        }
        File[] children = f.listFiles();
        if (children != null) {
            for (File c : children) {
                deleteRecursive(c);
            }
        }
        //noinspection ResultOfMethodCallIgnored
        f.delete();
    }
}
