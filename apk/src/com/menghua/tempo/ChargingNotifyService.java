package com.menghua.tempo;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ServiceInfo;
import android.graphics.drawable.Icon;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.util.Log;
import android.widget.Toast;

import java.util.Locale;
import java.util.Map;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.ThreadFactory;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * 充电实时常驻通知 + 动态切档双交互按钮 + 停充进度条 + 拔线一行静音小战报（「萤律」APK V2.5.3）。
 *
 * 生命周期红线：
 *   - 仅在开关开启 + 已授通知权限 + 当前插电时由 ShellState.startChargingService 启动；
 *   - 拔线（广播或轮询确认）在退出前一拍按需发送一条静音无震动小战报，随即立即 stopForeground + stopSelf，
 *     未插电期间 0 常驻、0 轮询；
 *   - 插电采样期间顺路搭便车调用 TempoWidgetProvider.pushLiveSnapshot() 同步桌面 2x2 小组件。
 */
public final class ChargingNotifyService extends Service {

    public static final String ACTION_START = "com.menghua.tempo.action.CHARGING_LIVE_START";
    public static final String ACTION_STOP = "com.menghua.tempo.action.CHARGING_LIVE_STOP";
    public static final String ACTION_STOP_BUTTON = "com.menghua.tempo.action.CHARGING_LIVE_STOP_BUTTON";
    public static final String ACTION_REFRESH = "com.menghua.tempo.action.CHARGING_LIVE_REFRESH";
    public static final String ACTION_TOGGLE_TEMP_FULL = "com.menghua.tempo.action.CHARGING_TOGGLE_TEMP_FULL";
    public static final String ACTION_TOGGLE_GAMING = "com.menghua.tempo.action.CHARGING_TOGGLE_GAMING";

    public static final String CHANNEL_ID = "menghua_charging_live";
    public static final String SUMMARY_CHANNEL_ID = "menghua_charging_summary";

    private static final String TAG = "TempoChargingLive";
    private static final int NOTIF_ID = 20402;
    private static final int NOTIF_SUMMARY_ID = 20403;
    private static final long INTERVAL_SCREEN_ON_MS = 4000L;
    private static final long INTERVAL_SCREEN_OFF_MS = 20000L;
    /** 连续读取失败达到该次数后开始指数退避，避免 Root 失权时无限 4s 空转。 */
    private static final int FAIL_BACKOFF_START = 3;
    /** 连续失败上限：达到后停止服务（不发小结），等待下一次合法触发再启动。 */
    private static final int FAIL_STOP_LIMIT = 15;
    private static final long FAIL_BACKOFF_MAX_MS = 60000L;

    private final Handler main = new Handler(Looper.getMainLooper());
    private final ShellExecutor shell = new ShellExecutor();
    private final Object notifLock = new Object();
    private final AtomicBoolean actionBusy = new AtomicBoolean(false);
    private ScheduledExecutorService sched;
    private ScheduledFuture<?> pending;
    private BroadcastReceiver powerReceiver;
    private volatile boolean running = false;
    private volatile boolean screenOn = true;
    /** 用户/调用方显式停服（通知按钮、ACTION_STOP、关闭开关）时置 true，onDestroy 不再补发小结。 */
    private volatile boolean manualStopRequested = false;
    /** 仅在调度线程与主线程竞争读，全部读写都在 notifLock 内完成。 */
    private int consecutiveFailures = 0;

    // 本次插电会话轻量内存统计（供拔线瞬间推送一行小战报，不写盘、不常驻）
    private long sessionStartMs = 0L;
    private int sessionStartSoc = -1;
    private int sessionLastSoc = -1;
    private double sessionPeakW = 0.0;
    private double sessionPeakTempC = 0.0;
    private int sessionSamples = 0;
    private boolean summarySentForSession = false;

    @Override
    public void onCreate() {
        super.onCreate();
        createChannels();
        sched = Executors.newSingleThreadScheduledExecutor(new ThreadFactory() {
            @Override
            public Thread newThread(Runnable r) {
                Thread t = new Thread(r, "tempo-live");
                t.setDaemon(true);
                return t;
            }
        });
        try {
            PowerManager pm = (PowerManager) getSystemService(POWER_SERVICE);
            screenOn = pm != null && pm.isInteractive();
        } catch (Throwable ignored) {
            screenOn = true;
        }
        registerPowerReceiver();
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        String action = intent == null ? ACTION_START : intent.getAction();
        if (ACTION_REFRESH.equals(action) && running) {
            scheduleNext(0L);
            return START_NOT_STICKY;
        }
        if ((ACTION_TOGGLE_TEMP_FULL.equals(action) || ACTION_TOGGLE_GAMING.equals(action)) && running) {
            handleQuickActionAsync(action);
            return START_NOT_STICKY;
        }

        // 第一时间：建通道 + 前台化（在任何 su 耗时之前）
        createChannels();
        if (!running) {
            resetSessionStats();
            Notification initial = buildNotification("正在读取充电状态", "等待充电数据…", false,
                    -1, 100, null);
            try {
                if (Build.VERSION.SDK_INT >= 34) {
                    startForeground(NOTIF_ID, initial, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
                } else {
                    startForeground(NOTIF_ID, initial);
                }
            } catch (Throwable t) {
                Log.w(TAG, "startForeground failed: " + t);
                try {
                    stopSelf();
                } catch (Throwable ignored) {
                }
                return START_NOT_STICKY;
            }
        }

        if (ACTION_STOP_BUTTON.equals(action)) {
            manualStopRequested = true;
            try {
                ShellState.prefs(this).edit()
                        .putBoolean(ShellState.KEY_LIVE_NOTIFY, false).commit();
            } catch (Throwable ignored) {
            }
            stopLive(false);
            return START_NOT_STICKY;
        }
        if (ACTION_STOP.equals(action)) {
            manualStopRequested = true;
            stopLive(true);
            return START_NOT_STICKY;
        }
        if (!ShellState.isLiveNotifyEnabled(this) || !ShellState.isPlugged(this)) {
            if (!ShellState.isLiveNotifyEnabled(this)) {
                manualStopRequested = true;
            }
            stopLive(false);
            return START_NOT_STICKY;
        }
        running = true;
        if (ACTION_TOGGLE_TEMP_FULL.equals(action) || ACTION_TOGGLE_GAMING.equals(action)) {
            handleQuickActionAsync(action);
        } else {
            scheduleNext(0L);
        }
        return START_NOT_STICKY;
    }

    private void resetSessionStats() {
        synchronized (notifLock) {
            sessionStartMs = System.currentTimeMillis();
            sessionStartSoc = -1;
            sessionLastSoc = -1;
            sessionPeakW = 0.0;
            sessionPeakTempC = 0.0;
            sessionSamples = 0;
            summarySentForSession = false;
        }
    }

    private void handleQuickActionAsync(final String action) {
        if (sched == null || !actionBusy.compareAndSet(false, true)) {
            return;
        }
        try {
            sched.execute(new Runnable() {
                @Override
                public void run() {
                    String msg;
                    try {
                        if (ACTION_TOGGLE_TEMP_FULL.equals(action)) {
                            msg = ShellState.toggleTempFullOnWorker(shell);
                        } else {
                            msg = ShellState.toggleGamingPresetOnWorker(shell);
                        }
                        ShellState.requestTileRefresh(ChargingNotifyService.this);
                    } catch (Throwable t) {
                        msg = "操作失败，请打开应用检查";
                    } finally {
                        actionBusy.set(false);
                    }
                    final String toastText = msg;
                    main.post(new Runnable() {
                        @Override
                        public void run() {
                            Toast.makeText(getApplicationContext(), toastText, Toast.LENGTH_SHORT).show();
                        }
                    });
                    scheduleNext(0L);
                }
            });
        } catch (Throwable t) {
            actionBusy.set(false);
        }
    }

    @Override
    public void onDestroy() {
        boolean needFallbackSummary = false;
        synchronized (notifLock) {
            boolean wasRunning = running;
            if (wasRunning && !manualStopRequested && !summarySentForSession
                    && !ShellState.isPlugged(this)) {
                summarySentForSession = true;
                needFallbackSummary = true;
            }
            running = false;
            try {
                NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
                if (nm != null) {
                    nm.cancel(NOTIF_ID);
                }
            } catch (Throwable ignored) {
            }
        }
        if (needFallbackSummary) {
            // stopService / am stopservice 直达 onDestroy 会跳过 stopLive()，
            // 非手动停服且确认已拔线时兜底补发一次拔线小结并刷新桌面小组件。
            maybePostUnplugSummary();
            TempoWidgetProvider.requestAsyncUpdate(getApplicationContext(), false);
        }
        synchronized (this) {
            if (pending != null) {
                try {
                    pending.cancel(false);
                } catch (Throwable ignored) {
                }
                pending = null;
            }
        }
        try {
            if (powerReceiver != null) {
                unregisterReceiver(powerReceiver);
            }
        } catch (Throwable ignored) {
        }
        powerReceiver = null;
        try {
            if (sched != null) {
                sched.shutdownNow();
            }
        } catch (Throwable ignored) {
        }
        try {
            shell.destroy();
        } catch (Throwable ignored) {
        }
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    private void createChannels() {
        try {
            if (Build.VERSION.SDK_INT < 26) {
                return;
            }
            NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
            if (nm == null) {
                return;
            }
            if (nm.getNotificationChannel(CHANNEL_ID) == null) {
                NotificationChannel ch = new NotificationChannel(
                        CHANNEL_ID,
                        getString(R.string.charging_live_channel_name),
                        NotificationManager.IMPORTANCE_LOW);
                ch.setDescription(getString(R.string.charging_live_channel_desc));
                ch.setSound(null, null);
                ch.enableVibration(false);
                ch.enableLights(false);
                ch.setShowBadge(false);
                ch.setLockscreenVisibility(Notification.VISIBILITY_PUBLIC);
                nm.createNotificationChannel(ch);
            }
            if (nm.getNotificationChannel(SUMMARY_CHANNEL_ID) == null) {
                NotificationChannel sumCh = new NotificationChannel(
                        SUMMARY_CHANNEL_ID,
                        getString(R.string.charging_summary_channel_name),
                        NotificationManager.IMPORTANCE_LOW);
                sumCh.setDescription(getString(R.string.charging_summary_channel_desc));
                sumCh.setSound(null, null);
                sumCh.enableVibration(false);
                sumCh.enableLights(false);
                sumCh.setShowBadge(false);
                sumCh.setLockscreenVisibility(Notification.VISIBILITY_PUBLIC);
                nm.createNotificationChannel(sumCh);
            }
        } catch (Throwable ignored) {
        }
    }

    private void registerPowerReceiver() {
        try {
            if (powerReceiver != null) {
                return;
            }
            powerReceiver = new BroadcastReceiver() {
                @Override
                public void onReceive(Context context, Intent intent) {
                    if (intent == null) {
                        return;
                    }
                    String a = intent.getAction();
                    if (Intent.ACTION_POWER_DISCONNECTED.equals(a)) {
                        stopLive(true);
                        TempoWidgetProvider.requestAsyncUpdate(getApplicationContext(), false);
                    } else if (Intent.ACTION_POWER_CONNECTED.equals(a)) {
                        TempoWidgetProvider.requestAsyncUpdate(getApplicationContext(), false);
                    } else if (Intent.ACTION_SCREEN_ON.equals(a)) {
                        screenOn = true;
                        scheduleNext(0L);
                    } else if (Intent.ACTION_SCREEN_OFF.equals(a)) {
                        screenOn = false;
                        scheduleNext(INTERVAL_SCREEN_OFF_MS);
                    }
                }
            };
            IntentFilter f = new IntentFilter();
            f.addAction(Intent.ACTION_POWER_DISCONNECTED);
            f.addAction(Intent.ACTION_POWER_CONNECTED);
            f.addAction(Intent.ACTION_SCREEN_ON);
            f.addAction(Intent.ACTION_SCREEN_OFF);
            if (Build.VERSION.SDK_INT >= 33) {
                registerReceiver(powerReceiver, f, Context.RECEIVER_NOT_EXPORTED);
            } else {
                registerReceiver(powerReceiver, f);
            }
        } catch (Throwable ignored) {
        }
    }

    private synchronized void scheduleNext(long delayMs) {
        if (!running || sched == null) {
            return;
        }
        if (pending != null) {
            try {
                pending.cancel(false);
            } catch (Throwable ignored) {
            }
            pending = null;
        }
        try {
            pending = sched.schedule(new Runnable() {
                @Override
                public void run() {
                    try {
                        refreshOnce();
                    } catch (Throwable t) {
                        Log.w(TAG, "refresh failed: " + t);
                    }
                    scheduleNext(intervalMs());
                }
            }, delayMs, TimeUnit.MILLISECONDS);
        } catch (Throwable ignored) {
        }
    }

    private long intervalMs() {
        long base = screenOn ? INTERVAL_SCREEN_ON_MS : INTERVAL_SCREEN_OFF_MS;
        int failures;
        synchronized (notifLock) {
            failures = consecutiveFailures;
        }
        if (failures < FAIL_BACKOFF_START) {
            return base;
        }
        int shift = Math.min(failures - FAIL_BACKOFF_START + 1, 4);
        long backoff = base << shift;
        return backoff > FAIL_BACKOFF_MAX_MS ? FAIL_BACKOFF_MAX_MS : backoff;
    }

    /** 记录一次 status 读取失败；达到上限后停止服务，杜绝 Root 失权时无限空转。 */
    private void onSampleFailed() {
        int failures;
        synchronized (notifLock) {
            consecutiveFailures++;
            failures = consecutiveFailures;
        }
        if (failures >= FAIL_STOP_LIMIT) {
            Log.w(TAG, "status 连续读取失败 " + failures + " 次，停止实时通知服务");
            postStop(false);
        }
    }

    private void refreshOnce() {
        if (!running) {
            return;
        }
        if (!ShellState.isPlugged(this)) {
            postStop(true);
            return;
        }
        String modDir = ShellState.resolveActiveModuleDir(shell);
        if (modDir == null) {
            postStop(false);
            return;
        }
        ShellExecutor.Result r = shell.exec(
                ShellState.buildWebuiCmd(modDir, "status") + " 2>&1", 15000L);
        Map<String, String> kv = r.code == 0 ? ShellState.parseKv(r.out) : null;
        if (kv == null || !"ok".equals(kv.get("RESULT"))) {
            onSampleFailed();
            return;
        }
        synchronized (notifLock) {
            consecutiveFailures = 0;
        }
        if ("0".equals(kv.get("WIRED_ONLINE"))) {
            postStop(true);
            return;
        }
        if ("1".equals(kv.get("MOD_DISABLED"))) {
            postStop(false);
            return;
        }
        updateNotification(kv);
        TempoWidgetProvider.pushLiveSnapshot(this, kv);
    }

    private void postStop(final boolean allowSummary) {
        main.post(new Runnable() {
            @Override
            public void run() {
                stopLive(allowSummary);
            }
        });
    }

    private void stopLive(boolean allowSummary) {
        boolean shouldSendSummary = false;
        synchronized (notifLock) {
            if (allowSummary && !summarySentForSession) {
                shouldSendSummary = true;
                summarySentForSession = true;
            }
            running = false;
            try {
                NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
                if (nm != null) {
                    nm.cancel(NOTIF_ID);
                }
            } catch (Throwable ignored) {
            }
        }
        if (shouldSendSummary) {
            maybePostUnplugSummary();
            TempoWidgetProvider.requestAsyncUpdate(getApplicationContext(), false);
        }
        synchronized (this) {
            if (pending != null) {
                try {
                    pending.cancel(false);
                } catch (Throwable ignored) {
                }
                pending = null;
            }
        }
        try {
            stopForeground(true);
        } catch (Throwable ignored) {
        }
        try {
            stopSelf();
        } catch (Throwable ignored) {
        }
    }

    /** 拔线瞬间发送一行静音充电小结通知（发完服务立即销毁，0 后台驻留）。 */
    private void maybePostUnplugSummary() {
        try {
            if (!ShellState.isPlugSummaryEnabled(this) || !ShellState.hasNotifPermission(this)) {
                return;
            }
            long startMs;
            int startSoc;
            int lastSoc;
            double peakW;
            double peakTempC;
            int samples;
            synchronized (notifLock) {
                startMs = sessionStartMs;
                startSoc = sessionStartSoc;
                lastSoc = sessionLastSoc;
                peakW = sessionPeakW;
                peakTempC = sessionPeakTempC;
                samples = sessionSamples;
            }
            long elapsedSec = (System.currentTimeMillis() - startMs) / 1000L;
            if (samples < 3 || elapsedSec < 30L) {
                return;
            }
            String durText;
            if (elapsedSec >= 3600L) {
                durText = (elapsedSec / 3600L) + "小时" + ((elapsedSec % 3600L) / 60L) + "分";
            } else if (elapsedSec >= 60L) {
                durText = (elapsedSec / 60L) + "分" + (elapsedSec % 60L) + "秒";
            } else {
                durText = elapsedSec + "秒";
            }
            String socRange = (startSoc >= 0 && lastSoc >= 0)
                    ? (startSoc + "% → " + lastSoc + "%")
                    : (lastSoc >= 0 ? ("至 " + lastSoc + "%") : "已拔线");
            String title = "本次充电结束：" + socRange + "（" + durText + "）";
            String body = String.format(Locale.US,
                    "峰值 %.1f W · 最高温 %.1f°C · 点击查看会话曲线",
                    peakW, peakTempC);

            Intent open = new Intent(this, MainActivity.class);
            open.setAction("com.menghua.tempo.action.OPEN_TARGET");
            open.putExtra("tempo_target", "diag_sessions");
            open.setFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP);
            PendingIntent pi = PendingIntent.getActivity(this, 203, open,
                    PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);

            Notification n = new Notification.Builder(this, SUMMARY_CHANNEL_ID)
                    .setSmallIcon(R.drawable.ic_tile_charge)
                    .setContentTitle(title)
                    .setContentText(body)
                    .setStyle(new Notification.BigTextStyle().bigText(body))
                    .setAutoCancel(true)
                    .setOngoing(false)
                    .setContentIntent(pi)
                    .build();

            NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
            if (nm != null) {
                nm.notify(NOTIF_SUMMARY_ID, n);
            }
        } catch (Throwable ignored) {
        }
    }

    private void updateNotification(Map<String, String> kv) {
        try {
            if (!running) {
                return;
            }
            double packMw = Math.abs(parseDouble(kv.get("PACK_MW")));
            double powerW = packMw / 1000.0;
            double ibatMa = parseDouble(kv.get("IBAT_MA"));
            boolean netDischarging = ibatMa > 0.0 && packMw >= 50.0;
            double tempC = parseDouble(kv.get("BATT_TEMP")) / 10.0;
            int soc = parseSoc(kv);
            String socPart = soc >= 0 ? (" · " + soc + "%") : "";
            boolean chargeDisabled = "0".equals(kv.get("CFG_CHARGE_ENABLE"));
            boolean compact = ShellState.NOTIFY_MODE_COMPACT.equals(
                    ShellState.getLiveNotifyMode(this));

            // 累加本次会话峰值统计（与 stopLive/onDestroy/maybePostUnplugSummary 共享 notifLock）
            synchronized (notifLock) {
                if (soc >= 0) {
                    if (sessionStartSoc < 0) {
                        sessionStartSoc = soc;
                    }
                    sessionLastSoc = soc;
                }
                if (!netDischarging && powerW > sessionPeakW) {
                    sessionPeakW = powerW;
                }
                if (tempC > sessionPeakTempC) {
                    sessionPeakTempC = tempC;
                }
                sessionSamples++;
            }

            String rawPhase = kv.get("CTL_PHASE");
            boolean nightHoldPhase = "charge_limit".equals(rawPhase)
                    && ShellState.isNightHoldSource(kv);
            String phase = chargeDisabled ? "未启用模块控充"
                    : (nightHoldPhase ? "夜间暂缓停充" : phaseLabel(rawPhase));
            String limit = chargeDisabled ? "" : safeStr(kv.get("LIMIT_TEXT"));

            // 计算停充进度条目标（V3.6.0 F13：对齐 EFF_CHARGE_LIMIT_SOC，与夜间暂缓停充同源）
            int progressMax = 100;
            int progressCur = (!netDischarging && soc >= 0) ? soc : -1;
            if (!"1".equals(kv.get("TEMP_FULL_ONCE_ACTIVE"))) {
                int stopVal = ShellState.resolveEffectiveStopSoc(kv);
                if (stopVal >= 40 && stopVal <= 100) {
                    progressMax = stopVal;
                }
            }

            String title;
            String text;
            if (compact) {
                String lead;
                if (netDischarging) {
                    lead = "已接电，仍在放电";
                } else if (chargeDisabled) {
                    lead = "未启用模块控充";
                } else {
                    lead = nightHoldPhase ? "夜间暂缓停充" : compactPhaseLead(rawPhase);
                }
                title = String.format(Locale.US, "%s · %.1f W%s", lead, powerW, socPart);
                text = "";
            } else {
                if (netDischarging) {
                    title = String.format(Locale.US, "已接电，仍在放电 · %.1f W%s · %.1f°C",
                            powerW, socPart, tempC);
                } else {
                    title = String.format(Locale.US, "%.1f W%s · %.1f°C",
                            powerW, socPart, tempC);
                }
                if (chargeDisabled) {
                    text = "未启用模块控充 · 当前由系统原厂管理";
                } else {
                    text = limit.length() > 0 ? (phase + " · " + limit) : phase;
                }
            }

            Notification n = buildNotification(title, text, !compact, progressCur, progressMax, kv);
            NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
            if (nm != null) {
                synchronized (notifLock) {
                    if (!running) {
                        return;
                    }
                    nm.notify(NOTIF_ID, n);
                }
            }
        } catch (Throwable t) {
            Log.w(TAG, "notify failed: " + t);
        }
    }

    private int parseSoc(Map<String, String> kv) {
        String[] keys = {"SOC", "BATT_SOC", "UI_SOC", "CAPACITY"};
        for (int i = 0; i < keys.length; i++) {
            String raw = kv.get(keys[i]);
            if (raw != null && raw.trim().length() > 0) {
                try {
                    int v = (int) Math.round(Double.parseDouble(raw.trim()));
                    if (v >= 0 && v <= 100) {
                        return v;
                    }
                } catch (Throwable ignored) {
                }
            }
        }
        return ShellState.readBatterySocFallback(this);
    }

    private static String safeStr(String s) {
        return s == null ? "" : s.trim();
    }

    private static double parseDouble(String s) {
        if (s == null) {
            return 0.0;
        }
        try {
            return Double.parseDouble(s.trim());
        } catch (Throwable t) {
            return 0.0;
        }
    }

    /** 简洁模式首词：统一走 ShellState 共享相位映射（N02），与桌面小组件同源。 */
    private static String compactPhaseLead(String phase) {
        return ShellState.phaseLeadCompact(phase);
    }

    /** 详细模式相位文案：统一走 ShellState 共享相位映射（N02）。 */
    private static String phaseLabel(String phase) {
        return ShellState.phaseLabel(phase);
    }

    private Notification buildNotification(String title, String text, boolean useBigText,
                                           int progressCur, int progressMax,
                                           Map<String, String> kv) {
        Intent open = new Intent(this, MainActivity.class);
        open.setFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        PendingIntent contentIntent = PendingIntent.getActivity(this, 1, open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);

        Icon smallIc = Icon.createWithResource(this, R.drawable.ic_tile_charge);
        Bundle extras = new Bundle();
        extras.putBoolean("android.requestPromotedOngoing", true);

        Notification.Builder b = new Notification.Builder(this, CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_tile_charge)
                .setContentTitle(title)
                .setOnlyAlertOnce(true)
                .setOngoing(true)
                .setAutoCancel(false)
                .setExtras(extras)
                .setContentIntent(contentIntent);

        if (progressCur >= 0 && progressMax > 0) {
            b.setProgress(progressMax, Math.min(progressCur, progressMax), false);
        }

        // 动态快捷切档双按钮（仅在控充已启用且非高温/过压保护期展示）
        if (kv != null && !"0".equals(kv.get("CFG_CHARGE_ENABLE"))) {
            String ph = kv.get("CTL_PHASE");
            boolean inProt = ShellState.isProtectPhase(ph);
            if (!inProt) {
                boolean tempFullOn = "1".equals(kv.get("TEMP_FULL_ONCE_ACTIVE"));
                boolean limitPaused = "charge_limit".equals(ph);
                String btn1Label;
                if (limitPaused) {
                    btn1Label = "立即充满";
                } else if (tempFullOn) {
                    btn1Label = "恢复停充";
                } else {
                    btn1Label = "本次充满";
                }
                Intent tfIt = new Intent(this, ChargingNotifyService.class);
                tfIt.setAction(ACTION_TOGGLE_TEMP_FULL);
                PendingIntent tfPi = PendingIntent.getService(this, 11, tfIt,
                        PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
                b.addAction(new Notification.Action.Builder(smallIc, btn1Label, tfPi).build());

                int gamingIdx = ShellState.presetIndex("gaming");
                boolean isGaming = ShellState.matchesPreset(gamingIdx, kv);
                String btn2Label = isGaming ? "切回日常" : "边玩边充";
                Intent gmIt = new Intent(this, ChargingNotifyService.class);
                gmIt.setAction(ACTION_TOGGLE_GAMING);
                PendingIntent gmPi = PendingIntent.getService(this, 12, gmIt,
                        PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
                b.addAction(new Notification.Action.Builder(smallIc, btn2Label, gmPi).build());
            }
        }

        Intent stop = new Intent(this, ChargingNotifyService.class);
        stop.setAction(ACTION_STOP_BUTTON);
        PendingIntent stopIntent = PendingIntent.getService(this, 2, stop,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        b.addAction(new Notification.Action.Builder(
                smallIc, getString(R.string.charging_live_stop), stopIntent).build());

        if (text != null && text.length() > 0) {
            b.setContentText(text);
            if (useBigText) {
                b.setStyle(new Notification.BigTextStyle().bigText(text));
            }
        }
        return b.build();
    }
}
