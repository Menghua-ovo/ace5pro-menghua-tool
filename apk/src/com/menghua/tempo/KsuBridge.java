package com.menghua.tempo;

import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.drawable.Drawable;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.util.Base64;
import android.util.LruCache;
import android.view.View;
import android.view.Window;
import android.view.WindowInsetsController;
import android.webkit.JavascriptInterface;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.ThreadFactory;
import java.util.concurrent.TimeUnit;

/**
 * 向 WebView 注入 window.ksu 的等价实现（「萤律」APK V2.5.3）。
 *
 * WebUI 前端依赖 KernelSU 提供的：
 *   window.ksu.exec(cmd, callbackName)  执行后回调 window[callbackName](errno, stdout, stderr)
 *   window.ksu.moduleInfo()             { moduleDir: "..." }
 *
 * 同时提供独立壳扩展能力：快捷磁贴绑定、插电实时通知开关与简洁/详细模式、
 * 系统字号缩放比例 hostFontScale（配合 WebSettings.setTextZoom(100) 阻断二次乘积暴涨）、
 * 系统栏图标明暗同步与原生剪贴板读取。
 */
public final class KsuBridge {

    private static final long DEFAULT_TIMEOUT_MS = 25000L;
    private static final long MAX_TIMEOUT_MS = 150000L;

    private final MainActivity activity;
    private final ShellExecutor shell;
    private final String activeModuleDir;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ExecutorService pool;
    private final LruCache<String, String> iconCache = new LruCache<String, String>(128);

    public KsuBridge(MainActivity activity, ShellExecutor shell, String activeModuleDir) {
        this.activity = activity;
        this.shell = shell;
        this.activeModuleDir = (activeModuleDir != null && activeModuleDir.length() > 0)
                ? activeModuleDir : ShellState.MODULE_DIR;
        this.pool = Executors.newFixedThreadPool(2, new ThreadFactory() {
            @Override
            public Thread newThread(Runnable r) {
                Thread t = new Thread(r, "ksu-bridge");
                t.setDaemon(true);
                return t;
            }
        });
    }

    /** 对应 window.ksu.exec(cmd, callbackName)（兼容 KernelSU 原生接口，默认 25s 超时）。 */
    @JavascriptInterface
    public void exec(final String cmd, final String callbackName) {
        execInternal(cmd, callbackName, DEFAULT_TIMEOUT_MS);
    }

    /**
     * 带超时参数的命令执行（供本 APK 壳前端 execAsync 透传长耗时操作超时）。
     * timeoutMs 为字符串形式的毫秒数，非法值回落默认 25s，上限钳位 150s。
     */
    @JavascriptInterface
    public void execWithTimeout(final String cmd, final String callbackName, final String timeoutMs) {
        long t = DEFAULT_TIMEOUT_MS;
        if (timeoutMs != null && timeoutMs.length() > 0) {
            try {
                t = Long.parseLong(timeoutMs.trim());
            } catch (NumberFormatException e) {
                t = DEFAULT_TIMEOUT_MS;
            }
        }
        if (t <= 0) {
            t = DEFAULT_TIMEOUT_MS;
        }
        if (t > MAX_TIMEOUT_MS) {
            t = MAX_TIMEOUT_MS;
        }
        execInternal(cmd, callbackName, t);
    }

    private void execInternal(final String cmd, final String callbackName, final long timeoutMs) {
        if (cmd == null || callbackName == null) {
            return;
        }
        pool.execute(new Runnable() {
            @Override
            public void run() {
                final ShellExecutor.Result r = shell.exec(cmd, timeoutMs);
                main.post(new Runnable() {
                    @Override
                    public void run() {
                        deliver(callbackName, r.code, r.out, r.err);
                    }
                });
            }
        });
    }

    /** 对应 window.ksu.moduleInfo()。 */
    @JavascriptInterface
    public String moduleInfo() {
        return "{\"moduleDir\":\"" + activeModuleDir + "\"}";
    }

    /**
     * 同步系统状态栏 / 导航栏图标明暗色（Edge-to-Edge 真沉浸模式：栏底恒透明，仅切图标色）。
     * 严格 Java 8 匿名内部类（无 lambda / 方法引用）。
     */
    @JavascriptInterface
    @SuppressWarnings("deprecation")
    public void syncSystemBars(final boolean isDark, final boolean isAmoled) {
        main.post(new Runnable() {
            @Override
            public void run() {
                try {
                    Window window = activity.getWindow();
                    if (window == null) {
                        return;
                    }
                    activity.applyHostBackdrop(isDark, isAmoled);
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
                            if (isDark) {
                                c.setSystemBarsAppearance(0, mask);
                            } else {
                                c.setSystemBarsAppearance(mask, mask);
                            }
                        }
                    } else {
                        int flags = View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                                | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION;
                        if (!isDark) {
                            flags = flags | View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR
                                    | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
                        }
                        window.getDecorView().setSystemUiVisibility(flags);
                    }
                } catch (Exception e) {
                    // 旧版或特殊 ROM 可能不支持动态改色，静默降级
                }
            }
        });
    }

    /** APK 自身版本号（供前端判断是否需要提示更新 APK）。 */
    @JavascriptInterface
    public int appVersionCode() {
        try {
            return activity.getPackageManager()
                    .getPackageInfo(activity.getPackageName(), 0).versionCode;
        } catch (Exception e) {
            return 0;
        }
    }

    /** APK 自身版本名。 */
    @JavascriptInterface
    public String appVersionName() {
        try {
            return activity.getPackageManager()
                    .getPackageInfo(activity.getPackageName(), 0).versionName;
        } catch (Exception e) {
            return "";
        }
    }

    /** 系统字体缩放比例（0.85 ~ 1.60），供前端「跟随系统」字号模式使用。 */
    @JavascriptInterface
    public float hostFontScale() {
        return activity.getHostFontScale();
    }

    /**
     * 同步当前前端是否处于需拦截返回的层级（二级页/弹层）以及用户是否启用预测性返回手势。
     * 当处于顶层首页且启用预测性返回时，注销 Activity 拦截回调以交还 Android 14+ 原生桌面缩小预览动画。
     */
    @JavascriptInterface
    public void syncBackIntercept(final boolean intercept, final boolean predictive) {
        main.post(new Runnable() {
            @Override
            public void run() {
                activity.updateBackInterceptState(intercept, predictive);
            }
        });
    }

    // ==================== 壳能力探测与偏好桥接 ====================

    /** 壳能力探测（前端启动及回前台时调用）。 */
    @JavascriptInterface
    public String getShellFeaturesJson() {
        try {
            JSONObject o = new JSONObject();
            o.put("tile", true);
            o.put("liveNotify", true);
            o.put("clipboardRead", true);
            o.put("consoleLogcat", true);
            o.put("shareFile", true);
            o.put("appIcons", true);
            o.put("shortcuts", true);
            o.put("widget", true);
            o.put("predictiveBack", Build.VERSION.SDK_INT >= 33);
            o.put("tileBinding", ShellState.getTileBinding(activity));
            o.put("liveNotifyEnabled", ShellState.isLiveNotifyEnabled(activity));
            o.put("liveNotifyMode", ShellState.getLiveNotifyMode(activity));
            o.put("plugSummaryEnabled", ShellState.isPlugSummaryEnabled(activity));
            o.put("notifPermGranted", ShellState.hasNotifPermission(activity));
            o.put("plugged", ShellState.isPlugged(activity));
            o.put("hostFontScale", (double) activity.getHostFontScale());
            o.put("sdkInt", Build.VERSION.SDK_INT);
            o.put("appName", "萤律");
            o.put("packageName", activity.getPackageName());
            return o.toString();
        } catch (Throwable t) {
            return "{\"tile\":false,\"liveNotify\":false,\"clipboardRead\":false,"
                    + "\"consoleLogcat\":false,\"tileBinding\":\"bright_cap\","
                    + "\"liveNotifyEnabled\":false,\"liveNotifyMode\":\"detailed\","
                    + "\"notifPermGranted\":false,\"plugged\":false,"
                    + "\"hostFontScale\":1.0,\"sdkInt\":0}";
        }
    }

    /** 原生读取主剪贴板纯文本（最大 2048 字符，空/异常返回空串）。 */
    @JavascriptInterface
    public String readClipboardText() {
        try {
            if (Looper.myLooper() == Looper.getMainLooper()) {
                return readClipboardOnMain();
            }
            final String[] holder = new String[] { "" };
            final CountDownLatch latch = new CountDownLatch(1);
            boolean posted = main.post(new Runnable() {
                @Override
                public void run() {
                    try {
                        holder[0] = readClipboardOnMain();
                    } catch (Throwable t) {
                        holder[0] = "";
                    } finally {
                        latch.countDown();
                    }
                }
            });
            if (!posted) {
                return "";
            }
            if (!latch.await(500L, TimeUnit.MILLISECONDS)) {
                return "";
            }
            return holder[0] == null ? "" : holder[0];
        } catch (Throwable t) {
            return "";
        }
    }

    private String readClipboardOnMain() {
        try {
            ClipboardManager cm = (ClipboardManager) activity
                    .getSystemService(Context.CLIPBOARD_SERVICE);
            if (cm == null || !cm.hasPrimaryClip()) {
                return "";
            }
            ClipData clip = cm.getPrimaryClip();
            if (clip == null || clip.getItemCount() == 0) {
                return "";
            }
            ClipData.Item item = clip.getItemAt(0);
            if (item == null) {
                return "";
            }
            CharSequence text = item.coerceToText(activity);
            if (text == null) {
                return "";
            }
            String s = text.toString();
            if (s.length() > 2048) {
                s = s.substring(0, 2048);
            }
            return s;
        } catch (Throwable t) {
            return "";
        }
    }

    /** 设置快捷磁贴绑定模式（严格白名单）。 */
    @JavascriptInterface
    public String setTileBinding(String mode) {
        try {
            if (!ShellState.isValidBinding(mode)) {
                return "error:invalid_mode";
            }
            boolean ok = ShellState.prefs(activity).edit()
                    .putString(ShellState.KEY_TILE_BINDING, mode).commit();
            if (!ok) {
                return "error:save_failed";
            }
            ShellState.requestTileRefresh(activity);
            return "ok";
        } catch (Throwable t) {
            return "error:" + t.getClass().getSimpleName();
        }
    }

    /** 开关充电实时常驻通知。 */
    @JavascriptInterface
    public String setLiveNotifyEnabled(boolean enable) {
        try {
            if (!enable) {
                ShellState.prefs(activity).edit()
                        .putBoolean(ShellState.KEY_LIVE_NOTIFY, false).commit();
                ShellState.stopChargingService(activity);
                return "ok";
            }
            if (Build.VERSION.SDK_INT >= 33 && !ShellState.hasNotifPermission(activity)) {
                activity.requestNotificationPermission();
                return "need_permission";
            }
            ShellState.prefs(activity).edit()
                    .putBoolean(ShellState.KEY_LIVE_NOTIFY, true).commit();
            if (ShellState.isPlugged(activity)) {
                ShellState.startChargingService(activity);
            }
            return "ok";
        } catch (Throwable t) {
            return "error:" + t.getClass().getSimpleName();
        }
    }

    /** 设置插电实时通知展示模式（"compact" 简洁一行 / "detailed" 详细含温度与限流主因）。 */
    @JavascriptInterface
    public String setLiveNotifyMode(String mode) {
        try {
            String m = mode == null ? "" : mode.trim();
            if (!ShellState.isValidNotifyMode(m)) {
                return "error:invalid_mode";
            }
            boolean ok = ShellState.prefs(activity).edit()
                    .putString(ShellState.KEY_LIVE_NOTIFY_MODE, m).commit();
            if (!ok) {
                return "error:save_failed";
            }
            ShellState.refreshChargingServiceIfRunning(activity);
            return "ok";
        } catch (Throwable t) {
            return "error:" + t.getClass().getSimpleName();
        }
    }

    /** 开关拔线瞬间一行静音快充小战报通知。 */
    @JavascriptInterface
    public String setPlugSummaryEnabled(boolean enable) {
        try {
            if (enable && Build.VERSION.SDK_INT >= 33 && !ShellState.hasNotifPermission(activity)) {
                activity.requestNotificationPermission();
                return "need_permission";
            }
            boolean ok = ShellState.prefs(activity).edit()
                    .putBoolean(ShellState.KEY_PLUG_SUMMARY, enable).commit();
            return ok ? "ok" : "error:save_failed";
        } catch (Throwable t) {
            return "error:" + t.getClass().getSimpleName();
        }
    }

    /**
     * 拉起 Android 原生系统分享面板直传本地导出文件（如脱敏诊断包 .tar.gz）。
     * 严格经过 TempoShareProvider 白名单校验，禁止分享非本模块导出文件。
     */
    @JavascriptInterface
    public String shareLocalFile(final String absPath, final String mimeType, final String title) {
        try {
            if (absPath == null || absPath.trim().length() == 0) {
                return "error:empty_path";
            }
            final File f = new File(absPath.trim());
            if (!f.isFile()) {
                return "error:file_not_found";
            }
            final Uri uri = TempoShareProvider.buildUriForFile(activity, f);
            if (uri == null) {
                return "error:not_allowed";
            }
            final String mime = (mimeType != null && mimeType.trim().length() > 0)
                    ? mimeType.trim() : "application/gzip";
            final String chooserTitle = (title != null && title.trim().length() > 0)
                    ? title.trim() : "分享诊断文件";
            main.post(new Runnable() {
                @Override
                public void run() {
                    try {
                        Intent send = new Intent(Intent.ACTION_SEND);
                        send.setType(mime);
                        send.putExtra(Intent.EXTRA_STREAM, uri);
                        send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                        Intent chooser = Intent.createChooser(send, chooserTitle);
                        activity.startActivity(chooser);
                    } catch (Throwable ignored) {
                    }
                }
            });
            return "ok";
        } catch (Throwable t) {
            return "error:" + t.getClass().getSimpleName();
        }
    }

    /**
     * 按包名读取本机已安装应用的真实彩色图标（48x48 PNG Base64 Data URI，带内存缓存）。
     * 供 WebUI「前台应用联动 / 触控按应用规则」列表展示直观彩色图标。
     */
    @JavascriptInterface
    public String getAppIconBase64(String pkg) {
        if (pkg == null) {
            return "";
        }
        String clean = pkg.trim();
        if (clean.length() == 0 || clean.length() > 128) {
            return "";
        }
        String cached = iconCache.get(clean);
        if (cached != null) {
            return cached;
        }
        try {
            PackageManager pm = activity.getPackageManager();
            ApplicationInfo ai = pm.getApplicationInfo(clean, 0);
            Drawable dr = pm.getApplicationIcon(ai);
            if (dr == null) {
                iconCache.put(clean, "");
                return "";
            }
            int size = 64;
            Bitmap bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888);
            Canvas canvas = new Canvas(bmp);
            dr.setBounds(0, 0, size, size);
            dr.draw(canvas);
            ByteArrayOutputStream bos = new ByteArrayOutputStream(2048);
            bmp.compress(Bitmap.CompressFormat.PNG, 90, bos);
            bmp.recycle();
            String dataUri = "data:image/png;base64,"
                    + Base64.encodeToString(bos.toByteArray(), Base64.NO_WRAP);
            iconCache.put(clean, dataUri);
            return dataUri;
        } catch (Throwable t) {
            iconCache.put(clean, "");
            return "";
        }
    }

    private void deliver(String callbackName, int code, String out, String err) {
        String js = "try{"
                + "var f=window[" + jsStr(callbackName) + "];"
                + "if(typeof f==='function'){f(" + code + "," + jsStr(out) + "," + jsStr(err) + ");}"
                + "}catch(e){}";
        activity.evalJs(js);
    }

    /** 把 Java 字符串安全转成 JS 字面量。 */
    static String jsStr(String s) {
        if (s == null || s.isEmpty()) {
            return "\"\"";
        }
        StringBuilder sb = new StringBuilder(s.length() + 16);
        sb.append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"':
                    sb.append("\\\"");
                    break;
                case '\\':
                    sb.append("\\\\");
                    break;
                case '\n':
                    sb.append("\\n");
                    break;
                case '\r':
                    sb.append("\\r");
                    break;
                case '\t':
                    sb.append("\\t");
                    break;
                case '\u2028':
                    sb.append("\\u2028");
                    break;
                case '\u2029':
                    sb.append("\\u2029");
                    break;
                case '<':
                    sb.append("\\u003c");
                    break;
                case '>':
                    sb.append("\\u003e");
                    break;
                case '&':
                    sb.append("\\u0026");
                    break;
                default:
                    if (c < 0x20) {
                        sb.append(String.format("\\u%04x", (int) c));
                    } else {
                        sb.append(c);
                    }
            }
        }
        sb.append('"');
        return sb.toString();
    }

    public void shutdown() {
        try {
            pool.shutdownNow();
        } catch (Exception ignored) {
        }
    }
}
