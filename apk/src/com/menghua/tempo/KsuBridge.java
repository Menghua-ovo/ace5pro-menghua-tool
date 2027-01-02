package com.menghua.tempo;

import android.app.Activity;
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
import java.io.FileOutputStream;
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
    private static final long SHARE_CACHE_TTL_MS = 24L * 60L * 60L * 1000L;
    private static final int SHARE_CACHE_KEEP = 8;
    private static final int SHARE_IMAGE_B64_MAX_CHARS = 6 * 1024 * 1024;
    private static final int SHARE_IMAGE_MAX_BYTES = 4 * 1024 * 1024;
    private static final String PNG_DATA_URI_PREFIX = "data:image/png;base64,";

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
            o.put("tileChargeLimit", true);
            o.put("liveNotify", true);
            o.put("clipboardRead", true);
            o.put("consoleLogcat", true);
            o.put("shareFile", true);
            o.put("shareImage", true);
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
            return "{\"tile\":false,\"tileChargeLimit\":false,\"liveNotify\":false,\"clipboardRead\":false,"
                    + "\"consoleLogcat\":false,\"shareImage\":false,\"tileBinding\":\"bright_cap\","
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
                activity.requestNotificationPermission(MainActivity.PERM_TARGET_LIVE_NOTIFY);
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
                activity.requestNotificationPermission(MainActivity.PERM_TARGET_PLUG_SUMMARY);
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
     * targetSdk=34 分区存储下普通 UID 直读 Root 写出的 /sdcard/Download 文件会被 FUSE 拦截，
     * 因此先做纯词法白名单校验（不做普通 UID 的 isFile() 探测），再由 Root 拷贝到
     * getCacheDir()/share/ 并把属主改回本应用 UID，最后经 provider 授权分享。
     */
    @JavascriptInterface
    public String shareLocalFile(final String absPath, final String mimeType, final String title) {
        try {
            if (absPath == null || absPath.trim().length() == 0) {
                return "error:empty_path";
            }
            String raw = absPath.trim();
            // 纯词法/白名单校验（不触碰文件系统元数据）：Android 14 targetSdk=34 分区存储下，
            // 普通 UID 对 Root 写出的 /sdcard/Download 或模块 exports/logs 文件调 isFile() 可能误判 false。
            if (!isShareableLexicalPath(raw)) {
                return "error:not_allowed";
            }
            final File src = new File(normalizeLexicalPath(raw));
            ShareStageResult stage = stageShareCopy(src);
            if (stage == null || stage.file == null) {
                return "error:" + ((stage == null || stage.error == null)
                        ? "copy_failed" : stage.error);
            }
            final File staged = stage.file;
            final Uri uri = TempoShareProvider.buildUriForFile(activity, staged);
            if (uri == null) {
                return "error:not_allowed";
            }
            final String mime = (mimeType != null && mimeType.trim().length() > 0)
                    ? mimeType.trim() : "application/gzip";
            final String chooserTitle = (title != null && title.trim().length() > 0)
                    ? title.trim() : "分享诊断文件";
            final String clipLabel = staged.getName();
            main.post(new Runnable() {
                @Override
                public void run() {
                    try {
                        Intent send = new Intent(Intent.ACTION_SEND);
                        send.setType(mime);
                        send.putExtra(Intent.EXTRA_STREAM, uri);
                        send.setClipData(ClipData.newUri(
                                activity.getContentResolver(), clipLabel, uri));
                        send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                        Intent chooser = Intent.createChooser(send, chooserTitle);
                        chooser.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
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
     * 分享内存生成的 PNG 图片（如 F03 电池健康 Canvas 体检长图）到 Android 原生系统分享面板。
     * 文件名做纯词法白名单校验（menghua-tempo-*.png），载荷做长度/大小护栏与 PNG 魔数校验，
     * 写入应用私有缓存 getCacheDir()/share/ 后经 TempoShareProvider 授权分享。
     * 返回 "ok" 或 "error:<bad_name|bad_data|too_large|write_failed|share_failed>"。
     */
    @JavascriptInterface
    public String shareImageBase64(final String base64Png, final String filename, final String title) {
        try {
            if (!isValidShareImageName(filename)) {
                return "error:bad_name";
            }
            if (base64Png == null) {
                return "error:bad_data";
            }
            // 入口先按原始长度粗拦截，避免超大字符串先被 trim 复制一份再判超限
            if (base64Png.length() > SHARE_IMAGE_B64_MAX_CHARS + 64) {
                return "error:too_large";
            }
            String data = base64Png.trim();
            if (data.startsWith(PNG_DATA_URI_PREFIX)) {
                data = data.substring(PNG_DATA_URI_PREFIX.length());
            }
            if (data.length() == 0) {
                return "error:bad_data";
            }
            // 解码前按字符串长度粗拦截，避免超大载荷解码时 OOM
            if (data.length() > SHARE_IMAGE_B64_MAX_CHARS) {
                return "error:too_large";
            }
            byte[] bytes;
            try {
                bytes = Base64.decode(data, Base64.DEFAULT);
            } catch (Throwable t) {
                return "error:bad_data";
            }
            if (bytes == null || bytes.length < 32) {
                return "error:bad_data";
            }
            if (bytes.length > SHARE_IMAGE_MAX_BYTES) {
                return "error:too_large";
            }
            if (!hasPngMagic(bytes)) {
                return "error:bad_data";
            }
            File shareDir = new File(activity.getCacheDir(), "share");
            if (!shareDir.isDirectory() && !shareDir.mkdirs()) {
                return "error:write_failed";
            }
            File dst = new File(shareDir, filename);
            String dirCanon;
            String dstCanon;
            try {
                dirCanon = shareDir.getCanonicalPath() + File.separator;
                dstCanon = dst.getCanonicalPath();
            } catch (Throwable t) {
                return "error:write_failed";
            }
            // 二次兜底：词法白名单已拒绝分隔符与 ".."，此处再确认规范路径仍落在私有 share/ 内
            if (!dstCanon.startsWith(dirCanon)) {
                return "error:bad_name";
            }
            FileOutputStream fos = null;
            boolean writeOk = false;
            try {
                fos = new FileOutputStream(dst, false);
                fos.write(bytes);
                fos.flush();
                writeOk = true;
            } catch (Throwable t) {
                writeOk = false;
            } finally {
                if (fos != null) {
                    try {
                        fos.close();
                    } catch (Throwable t) {
                        writeOk = false;
                    }
                }
            }
            if (!writeOk) {
                //noinspection ResultOfMethodCallIgnored
                dst.delete();
                return "error:write_failed";
            }
            // 仅本应用可读写（等价 chmod 600），阻断其他应用直读缓存
            //noinspection ResultOfMethodCallIgnored
            dst.setReadable(false, false);
            //noinspection ResultOfMethodCallIgnored
            dst.setReadable(true, true);
            //noinspection ResultOfMethodCallIgnored
            dst.setWritable(false, false);
            //noinspection ResultOfMethodCallIgnored
            dst.setWritable(true, true);
            pruneShareCache(shareDir, dst);
            final Uri uri = TempoShareProvider.buildUriForFile(activity, dst);
            if (uri == null) {
                return "error:share_failed";
            }
            String safeTitle = (title == null) ? "" : title.trim();
            if (safeTitle.length() > 64) {
                safeTitle = safeTitle.substring(0, 64);
            }
            if (safeTitle.length() == 0) {
                safeTitle = "分享体检长图";
            }
            if (!launchImageShare(uri, safeTitle)) {
                return "error:share_failed";
            }
            return "ok";
        } catch (Throwable t) {
            return "error:share_failed";
        }
    }

    /** 分享图片文件名纯词法白名单：menghua-tempo-*.png，仅 [A-Za-z0-9._-]，禁 ".."、分隔符与控制字符。 */
    private static boolean isValidShareImageName(String name) {
        if (name == null || name.length() == 0 || name.length() > 128) {
            return false;
        }
        if (!name.startsWith("menghua-tempo-") || !name.endsWith(".png")) {
            return false;
        }
        if (name.indexOf("..") >= 0) {
            return false;
        }
        for (int i = 0; i < name.length(); i++) {
            char c = name.charAt(i);
            boolean ok = (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z')
                    || (c >= '0' && c <= '9') || c == '.' || c == '_' || c == '-';
            if (!ok) {
                return false;
            }
        }
        return true;
    }

    /** PNG 8 字节魔数校验：89 50 4E 47 0D 0A 1A 0A。 */
    private static boolean hasPngMagic(byte[] b) {
        if (b == null || b.length < 8) {
            return false;
        }
        int[] magic = {0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A};
        for (int i = 0; i < magic.length; i++) {
            if ((b[i] & 0xFF) != magic[i]) {
                return false;
            }
        }
        return true;
    }

    /** 在主线程拉起系统图片分享面板，返回是否成功 startActivity。 */
    private boolean launchImageShare(final Uri uri, final String chooserTitle) {
        if (uri == null) {
            return false;
        }
        final boolean[] launched = new boolean[] { false };
        if (Looper.myLooper() == Looper.getMainLooper()) {
            doLaunchImageShare(uri, chooserTitle, launched);
            return launched[0];
        }
        final CountDownLatch latch = new CountDownLatch(1);
        boolean posted = main.post(new Runnable() {
            @Override
            public void run() {
                try {
                    doLaunchImageShare(uri, chooserTitle, launched);
                } finally {
                    latch.countDown();
                }
            }
        });
        if (!posted) {
            return false;
        }
        try {
            if (!latch.await(3000L, TimeUnit.MILLISECONDS)) {
                return false;
            }
        } catch (InterruptedException ie) {
            Thread.currentThread().interrupt();
            return false;
        }
        return launched[0];
    }

    private void doLaunchImageShare(Uri uri, String chooserTitle, boolean[] launched) {
        if (activity == null || activity.isFinishing() || activity.isDestroyed()) {
            return;
        }
        try {
            Intent send = new Intent(Intent.ACTION_SEND);
            send.setType("image/png");
            send.putExtra(Intent.EXTRA_STREAM, uri);
            send.setClipData(ClipData.newRawUri("image", uri));
            send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            Intent chooser = Intent.createChooser(send, chooserTitle);
            chooser.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            if (!(activity instanceof Activity)) {
                chooser.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            }
            activity.startActivity(chooser);
            launched[0] = true;
        } catch (Throwable ignored) {
        }
    }

    /** 分享暂存结果：成功给出缓存文件，失败给出明确错误码（not_allowed / file_not_found / copy_failed）。 */
    private static final class ShareStageResult {
        final File file;
        final String error;

        ShareStageResult(File file, String error) {
            this.file = file;
            this.error = error;
        }
    }

    /**
     * 把白名单内的导出文件经 Root 复制进应用私有缓存 share/ 目录并转属主为当前 UID。
     * Root 侧先做 [ ! -L ] 与 [ -f ] 校验：软链一律拒绝（杜绝越权读取），非普通文件给出明确状态。
     */
    private ShareStageResult stageShareCopy(File src) {
        try {
            File shareDir = new File(activity.getCacheDir(), "share");
            if (!shareDir.isDirectory() && !shareDir.mkdirs()) {
                return new ShareStageResult(null, "copy_failed");
            }
            File dst = new File(shareDir, sanitizeShareName(src.getName()));
            int uid = android.os.Process.myUid();
            String s = shQuote(src.getAbsolutePath());
            String d = shQuote(dst.getAbsolutePath());
            ShellExecutor.Result r = shell.exec(
                    "if [ -L " + s + " ]; then echo __SHARE_SYMLINK__; "
                            + "elif [ ! -f " + s + " ]; then echo __SHARE_NOFILE__; "
                            + "else cp -f " + s + " " + d
                            + " && chown " + uid + ":" + uid + " " + d
                            + " && chmod 600 " + d
                            + " && echo __SHARE_COPY_OK__; fi", 15000L);
            String out = (r.out == null) ? "" : r.out;
            if (r.code == 0 && out.contains("__SHARE_COPY_OK__")
                    && dst.isFile() && dst.length() > 0) {
                pruneShareCache(shareDir, dst);
                return new ShareStageResult(dst, null);
            }
            if (out.contains("__SHARE_SYMLINK__")) {
                return new ShareStageResult(null, "not_allowed");
            }
            if (out.contains("__SHARE_NOFILE__")) {
                return new ShareStageResult(null, "file_not_found");
            }
            pruneShareCache(shareDir, null);
            return new ShareStageResult(null, "copy_failed");
        } catch (Throwable t) {
            return new ShareStageResult(null, "copy_failed");
        }
    }

    /**
     * 纯词法路径白名单校验（不访问文件系统）：
     * 拒绝 ".."、控制字符/NUL，要求导出文件名前缀合法且父目录属于
     * Download 三入口 / 应用缓存 share/ / 新旧模块 exports 与 logs 目录。
     */
    private boolean isShareableLexicalPath(String rawPath) {
        if (rawPath == null) {
            return false;
        }
        String p = rawPath.trim();
        if (p.length() == 0 || p.length() > 1024 || !p.startsWith("/")) {
            return false;
        }
        for (int i = 0; i < p.length(); i++) {
            char c = p.charAt(i);
            if (c < 0x20 || c == 0x7f) {
                return false;
            }
        }
        String norm = normalizeLexicalPath(p);
        if (norm == null) {
            return false;
        }
        int slash = norm.lastIndexOf('/');
        if (slash <= 0) {
            return false;
        }
        String parent = norm.substring(0, slash);
        String name = norm.substring(slash + 1);
        boolean prefixOk = name.startsWith("menghua-tempo-")
                || name.startsWith("menghua_tempo-")
                || name.startsWith("menghua-ace5pro-");
        if (!prefixOk) {
            return false;
        }
        String[] parents = allowedShareParents();
        for (int i = 0; i < parents.length; i++) {
            if (parents[i] != null && parents[i].length() > 0 && parents[i].equals(parent)) {
                return true;
            }
        }
        return false;
    }

    /** 允许作为导出文件父目录的白名单（全部为词法路径，不含任何文件系统探测）。 */
    private String[] allowedShareParents() {
        String cacheShare = "";
        try {
            cacheShare = normalizeLexicalPath(
                    new File(activity.getCacheDir(), "share").getAbsolutePath());
        } catch (Throwable ignored) {
            cacheShare = "";
        }
        return new String[] {
                "/sdcard/Download",
                "/storage/emulated/0/Download",
                "/data/media/0/Download",
                cacheShare,
                ShellState.MODULE_DIR + "/exports",
                ShellState.MODULE_DIR + "/logs",
                ShellState.LEGACY_MODULE_DIR + "/exports",
                ShellState.LEGACY_MODULE_DIR + "/logs"
        };
    }

    /** 纯词法规范化：合并重复斜杠、消去 "."，遇 ".." 直接判非法返回 null（不做任何 I/O）。 */
    private static String normalizeLexicalPath(String p) {
        if (p == null) {
            return null;
        }
        String[] parts = p.split("/");
        StringBuilder sb = new StringBuilder(p.length());
        for (int i = 0; i < parts.length; i++) {
            String seg = parts[i];
            if (seg == null || seg.length() == 0 || ".".equals(seg)) {
                continue;
            }
            if ("..".equals(seg)) {
                return null;
            }
            sb.append('/').append(seg);
        }
        return sb.length() == 0 ? "/" : sb.toString();
    }

    /** 清理过期与超额分享缓存（保留本次目标文件），避免应用缓存无限增长。 */
    private static void pruneShareCache(File shareDir, File keep) {
        try {
            File[] list = shareDir.listFiles();
            if (list == null || list.length == 0) {
                return;
            }
            long now = System.currentTimeMillis();
            java.util.ArrayList<File> alive = new java.util.ArrayList<File>();
            for (int i = 0; i < list.length; i++) {
                File f = list[i];
                if (f == null || !f.isFile()) {
                    continue;
                }
                boolean isKeep = keep != null
                        && keep.getAbsolutePath().equals(f.getAbsolutePath());
                if (!isKeep && (now - f.lastModified()) > SHARE_CACHE_TTL_MS) {
                    //noinspection ResultOfMethodCallIgnored
                    f.delete();
                    continue;
                }
                alive.add(f);
            }
            if (alive.size() <= SHARE_CACHE_KEEP) {
                return;
            }
            java.util.Collections.sort(alive, new java.util.Comparator<File>() {
                @Override
                public int compare(File a, File b) {
                    long ta = a.lastModified();
                    long tb = b.lastModified();
                    if (ta == tb) {
                        return 0;
                    }
                    return ta < tb ? 1 : -1;
                }
            });
            for (int i = SHARE_CACHE_KEEP; i < alive.size(); i++) {
                File f = alive.get(i);
                if (keep != null && keep.getAbsolutePath().equals(f.getAbsolutePath())) {
                    continue;
                }
                //noinspection ResultOfMethodCallIgnored
                f.delete();
            }
        } catch (Throwable ignored) {
        }
    }

    /** 分享缓存文件名白名单化：仅保留 [A-Za-z0-9._-]，去前导点并限制长度。 */
    private static String sanitizeShareName(String raw) {
        String s = (raw == null) ? "" : raw;
        StringBuilder sb = new StringBuilder(s.length());
        for (int i = 0; i < s.length() && sb.length() < 96; i++) {
            char c = s.charAt(i);
            boolean ok = (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z')
                    || (c >= '0' && c <= '9') || c == '.' || c == '_' || c == '-';
            sb.append(ok ? c : '_');
        }
        int start = 0;
        while (start < sb.length() && sb.charAt(start) == '.') {
            start++;
        }
        String out = sb.substring(start);
        return out.length() == 0 ? "export.bin" : out;
    }

    /** 单引号安全转义，避免路径中的空格/引号破坏 su -c 命令行。 */
    private static String shQuote(String s) {
        if (s == null) {
            return "''";
        }
        return "'" + s.replace("'", "'\\''") + "'";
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
