package com.menghua.ace5pro;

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
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.util.Log;

import java.util.Locale;
import java.util.Map;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.ThreadFactory;
import java.util.concurrent.TimeUnit;

/**
 * 充电实时常驻通知（V2.4.2 阶段 B）。
 *
 * 生命周期红线：
 *   - 仅在开关开启 + 已授通知权限 + 当前插电时由 ShellState.startChargingService 启动；
 *   - onStartCommand 第一时间建通道并 startForeground，随后才做 Shell 读取；
 *   - 拔线（广播或轮询确认）立即 stopForeground + stopSelf，未插电零常驻、零轮询；
 *   - 亮屏每 4 秒刷新，息屏降频至 20 秒，亮屏瞬间立即刷新。
 */
public final class ChargingNotifyService extends Service {

    public static final String ACTION_START = "com.menghua.ace5pro.action.CHARGING_LIVE_START";
    public static final String ACTION_STOP = "com.menghua.ace5pro.action.CHARGING_LIVE_STOP";
    public static final String ACTION_STOP_BUTTON = "com.menghua.ace5pro.action.CHARGING_LIVE_STOP_BUTTON";
    public static final String CHANNEL_ID = "menghua_charging_live";

    private static final String TAG = "MenghuaChargingLive";
    private static final int NOTIF_ID = 20402;
    private static final long INTERVAL_SCREEN_ON_MS = 4000L;
    private static final long INTERVAL_SCREEN_OFF_MS = 20000L;

    private final Handler main = new Handler(Looper.getMainLooper());
    private final ShellExecutor shell = new ShellExecutor();
    private final Object notifLock = new Object();
    private ScheduledExecutorService sched;
    private ScheduledFuture<?> pending;
    private BroadcastReceiver powerReceiver;
    private volatile boolean running = false;
    private volatile boolean screenOn = true;

    @Override
    public void onCreate() {
        super.onCreate();
        createChannel();
        sched = Executors.newSingleThreadScheduledExecutor(new ThreadFactory() {
            @Override
            public Thread newThread(Runnable r) {
                Thread t = new Thread(r, "menghua-live");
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
        // 第一时间：建通道 + 前台化（在任何 su 耗时之前）
        createChannel();
        Notification initial = buildNotification("正在读取充电状态", "等待充电数据…");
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

        String action = intent == null ? ACTION_START : intent.getAction();
        if (ACTION_STOP_BUTTON.equals(action)) {
            try {
                ShellState.prefs(this).edit()
                        .putBoolean(ShellState.KEY_LIVE_NOTIFY, false).commit();
            } catch (Throwable ignored) {
            }
            stopLive();
            return START_NOT_STICKY;
        }
        if (ACTION_STOP.equals(action)) {
            stopLive();
            return START_NOT_STICKY;
        }
        if (!ShellState.isLiveNotifyEnabled(this) || !ShellState.isPlugged(this)) {
            stopLive();
            return START_NOT_STICKY;
        }
        running = true;
        scheduleNext(0L);
        return START_NOT_STICKY;
    }

    @Override
    public void onDestroy() {
        synchronized (notifLock) {
            running = false;
            try {
                NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
                if (nm != null) {
                    nm.cancel(NOTIF_ID);
                }
            } catch (Throwable ignored) {
            }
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

    private void createChannel() {
        try {
            if (Build.VERSION.SDK_INT < 26) {
                return;
            }
            NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
            if (nm == null || nm.getNotificationChannel(CHANNEL_ID) != null) {
                return;
            }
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
                        stopLive();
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
        return screenOn ? INTERVAL_SCREEN_ON_MS : INTERVAL_SCREEN_OFF_MS;
    }

    private void refreshOnce() {
        if (!running) {
            return;
        }
        if (!ShellState.isPlugged(this)) {
            postStop();
            return;
        }
        ShellExecutor.Result r = shell.exec(
                "sh '" + ShellState.WEBUI_SCRIPT + "' status 2>&1", 15000L);
        Map<String, String> kv = r.code == 0 ? ShellState.parseKv(r.out) : null;
        if (kv == null || !"ok".equals(kv.get("RESULT"))) {
            return;
        }
        if ("0".equals(kv.get("WIRED_ONLINE")) || "1".equals(kv.get("MOD_DISABLED"))) {
            postStop();
            return;
        }
        updateNotification(kv);
    }

    private void postStop() {
        main.post(new Runnable() {
            @Override
            public void run() {
                stopLive();
            }
        });
    }

    private void stopLive() {
        synchronized (notifLock) {
            running = false;
            try {
                NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
                if (nm != null) {
                    nm.cancel(NOTIF_ID);
                }
            } catch (Throwable ignored) {
            }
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

    private void updateNotification(Map<String, String> kv) {
        try {
            if (!running) {
                return;
            }
            double packMw = parseDouble(kv.get("PACK_MW"));
            double powerW = packMw / 1000.0;
            double ibatMa = parseDouble(kv.get("IBAT_MA"));
            boolean netDischarging = ibatMa > 0.0 && packMw >= 50.0;
            double tempC = parseDouble(kv.get("BATT_TEMP")) / 10.0;
            String phase = phaseLabel(kv.get("CTL_PHASE"));
            String limit = kv.get("LIMIT_TEXT");
            if (limit == null) {
                limit = "";
            }
            String title = netDischarging
                    ? String.format(Locale.US, "净放电 -%.1f W · %.1f°C", powerW, tempC)
                    : String.format(Locale.US, "%.1f W · %.1f°C", powerW, tempC);
            String text = limit.length() > 0 ? phase + " · " + limit : phase;
            Notification n = buildNotification(title, text);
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

    private static String phaseLabel(String phase) {
        if (phase == null) {
            return "充电中";
        }
        if ("engaged".equals(phase)) return "恒压控制中";
        if ("cv_only".equals(phase)) return "恒压收尾";
        if ("high_temp".equals(phase)) return "高温退回";
        if ("bypass".equals(phase)) return "旁路供电";
        if ("failsafe".equals(phase)) return "过压锁存停充";
        if ("terminated".equals(phase)) return "已充满/终止";
        if ("stopped".equals(phase)) return "模块未接管";
        if ("waiting_plug".equals(phase)) return "等待插电";
        if ("boot_delay".equals(phase)) return "开机延迟";
        if ("drop_latched".equals(phase)) return "掉电锁存";
        if ("no_cap".equals(phase)) return "无可用上限";
        if ("unsupported".equals(phase)) return "协议不支持";
        if ("hard_red".equals(phase)) return "硬红线保护";
        if ("emerg".equals(phase)) return "紧急限流";
        if ("bus_drop".equals(phase)) return "总线掉压";
        if ("charge_limit".equals(phase)) return "已达停充上限";
        if ("app_bypass".equals(phase)) return "应用联动旁路";
        if ("failsafe_latched".equals(phase)) return "过压熔断退回";
        if ("low_temp".equals(phase)) return "低温保护";
        if ("adsp_assist".equals(phase)) return "温控加速";
        if ("pd_boost".equals(phase)) return "PD 提速控充";
        if ("waiting_hv".equals(phase)) return "5V 涓流未升压";
        if ("idle".equals(phase)) return "待机";
        return "充电中";
    }

    private Notification buildNotification(String title, String text) {
        Intent open = new Intent(this, MainActivity.class);
        open.setFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        PendingIntent contentIntent = PendingIntent.getActivity(this, 1, open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);

        Intent stop = new Intent(this, ChargingNotifyService.class);
        stop.setAction(ACTION_STOP_BUTTON);
        PendingIntent stopIntent = PendingIntent.getService(this, 2, stop,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);

        Notification.Action action = new Notification.Action.Builder(
                Icon.createWithResource(this, R.drawable.ic_tile_charge),
                getString(R.string.charging_live_stop),
                stopIntent).build();

        Notification.Builder b = new Notification.Builder(this, CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_tile_charge)
                .setContentTitle(title)
                .setContentText(text)
                .setStyle(new Notification.BigTextStyle().bigText(text))
                .setOnlyAlertOnce(true)
                .setOngoing(true)
                .setAutoCancel(false)
                .setContentIntent(contentIntent)
                .addAction(action);
        return b.build();
    }
}
