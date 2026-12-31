package com.menghua.tempo;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.widget.RemoteViews;

import java.util.Locale;
import java.util.Map;

/**
 * 2x2「流萤青 / 琉璃宝蓝」桌面状态小组件（零后台轮询，updatePeriodMillis=0）。
 *
 * 刷新机制（严守未插电 0.00% CPU 零驻留红线）：
 *   1. 插电活跃期：由 ChargingNotifyService 每次采样顺路调用 pushLiveSnapshot() 零额外开销直推；
 *   2. 待机/单次事件：仅在用户添加小组件、点击右上角 ↻ 刷新按钮、插拔电瞬间或打开主界面时，
 *      执行一次短生命周期异步读取，更新完毕后工作线程即刻退出，平时 0 定时唤醒。
 */
public final class TempoWidgetProvider extends AppWidgetProvider {

    public static final String ACTION_WIDGET_REFRESH = "com.menghua.tempo.action.WIDGET_REFRESH";

    @Override
    public void onReceive(Context context, Intent intent) {
        super.onReceive(context, intent);
        if (context == null || intent == null) {
            return;
        }
        if (ACTION_WIDGET_REFRESH.equals(intent.getAction())) {
            requestAsyncUpdate(context, true);
        }
    }

    @Override
    public void onUpdate(Context context, AppWidgetManager appWidgetManager, int[] appWidgetIds) {
        if (context == null || appWidgetIds == null || appWidgetIds.length == 0) {
            return;
        }
        requestAsyncUpdate(context, false);
    }

    /** 检查桌面是否实际放置了本小组件（未放置时 0ms 直接短路跳过一切工作）。 */
    public static boolean hasAnyWidgets(Context ctx) {
        if (ctx == null) {
            return false;
        }
        try {
            AppWidgetManager mgr = AppWidgetManager.getInstance(ctx);
            if (mgr == null) {
                return false;
            }
            int[] ids = mgr.getAppWidgetIds(new ComponentName(ctx, TempoWidgetProvider.class));
            return ids != null && ids.length > 0;
        } catch (Throwable t) {
            return false;
        }
    }

    /** 搭便车直推：供 ChargingNotifyService 采样得到 status KV 时零成本刷新小组件。 */
    public static void pushLiveSnapshot(Context ctx, Map<String, String> kv) {
        if (ctx == null || kv == null || !hasAnyWidgets(ctx)) {
            return;
        }
        try {
            AppWidgetManager mgr = AppWidgetManager.getInstance(ctx);
            ComponentName cn = new ComponentName(ctx, TempoWidgetProvider.class);
            RemoteViews rv = buildViewsFromKv(ctx, kv);
            mgr.updateAppWidget(cn, rv);
        } catch (Throwable ignored) {
        }
    }

    /** 单次按需异步刷新（读完即退，绝不常驻）。 */
    public static void requestAsyncUpdate(Context ctx) {
        requestAsyncUpdate(ctx, false);
    }

    public static void requestAsyncUpdate(final Context ctx, final boolean showLoadingHint) {
        if (ctx == null || !hasAnyWidgets(ctx)) {
            return;
        }
        final Context appCtx = ctx.getApplicationContext();
        if (showLoadingHint) {
            try {
                AppWidgetManager mgr = AppWidgetManager.getInstance(appCtx);
                ComponentName cn = new ComponentName(appCtx, TempoWidgetProvider.class);
                RemoteViews loading = new RemoteViews(appCtx.getPackageName(), R.layout.widget_tempo);
                bindClicks(appCtx, loading);
                loading.setTextViewText(R.id.widgetBadge, "刷新中…");
                mgr.updateAppWidget(cn, loading);
            } catch (Throwable ignored) {
            }
        }
        final PendingResult pr = null;
        Thread worker = new Thread(new Runnable() {
            @Override
            public void run() {
                ShellExecutor sh = new ShellExecutor();
                try {
                    String modDir = ShellState.resolveActiveModuleDir(sh);
                    Map<String, String> kv = null;
                    if (modDir != null) {
                        ShellExecutor.Result r = sh.exec(
                                ShellState.buildWebuiCmd(modDir, "status") + " 2>&1", 12000L);
                        if (r.code == 0) {
                            kv = ShellState.parseKv(r.out);
                        }
                    }
                    AppWidgetManager mgr = AppWidgetManager.getInstance(appCtx);
                    ComponentName cn = new ComponentName(appCtx, TempoWidgetProvider.class);
                    RemoteViews rv = buildViewsFromKv(appCtx, kv);
                    mgr.updateAppWidget(cn, rv);
                } catch (Throwable ignored) {
                } finally {
                    sh.destroy();
                    if (pr != null) {
                        try {
                            pr.finish();
                        } catch (Throwable ignored) {
                        }
                    }
                }
            }
        }, "tempo-widget-once");
        worker.setDaemon(true);
        worker.start();
    }

    private static void bindClicks(Context ctx, RemoteViews rv) {
        Intent open = new Intent(ctx, MainActivity.class);
        open.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        PendingIntent openPi = PendingIntent.getActivity(ctx, 301, open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        rv.setOnClickPendingIntent(R.id.widgetRoot, openPi);

        Intent ref = new Intent(ctx, TempoWidgetProvider.class);
        ref.setAction(ACTION_WIDGET_REFRESH);
        PendingIntent refPi = PendingIntent.getBroadcast(ctx, 302, ref,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        rv.setOnClickPendingIntent(R.id.widgetRefreshBtn, refPi);
    }

    private static RemoteViews buildViewsFromKv(Context ctx, Map<String, String> kv) {
        RemoteViews rv = new RemoteViews(ctx.getPackageName(), R.layout.widget_tempo);
        bindClicks(ctx, rv);

        int fallbackSoc = ShellState.readBatterySocFallback(ctx);
        boolean sysPlugged = ShellState.isPlugged(ctx);

        if (kv == null || !"ok".equals(kv.get("RESULT"))) {
            String socStr = fallbackSoc >= 0 ? (fallbackSoc + "%") : "—%";
            rv.setTextViewText(R.id.widgetBadge, sysPlugged ? "已接电" : "待机");
            rv.setTextViewText(R.id.widgetPrimary, socStr + (sysPlugged ? " · 充电中" : " · 待机"));
            rv.setTextViewText(R.id.widgetSub1, "点击进入「萤律」同步状态");
            rv.setTextViewText(R.id.widgetSub2, "零后台轮询 · 按需刷新");
            return rv;
        }

        int soc = parseSoc(kv, fallbackSoc);
        String socPart = soc >= 0 ? (soc + "%") : "—%";
        boolean wired = "1".equals(kv.get("WIRED_ONLINE")) || sysPlugged;
        boolean chgEnabled = !"0".equals(kv.get("CFG_CHARGE_ENABLE"));
        double packMw = Math.abs(parseDouble(kv.get("PACK_MW")));
        double powerW = packMw / 1000.0;
        double ibatMa = parseDouble(kv.get("IBAT_MA"));
        boolean netDisch = ibatMa > 0.0 && packMw >= 50.0;
        double tempC = parseDouble(kv.get("BATT_TEMP")) / 10.0;

        if (wired) {
            String phase = kv.get("CTL_PHASE");
            String badge;
            if (!chgEnabled) {
                badge = "原厂接管";
            } else if (netDisch) {
                badge = "净放电";
            } else if ("charge_limit".equals(phase)) {
                badge = "停充保持";
            } else if ("high_temp".equals(phase) || "failsafe".equals(phase)) {
                badge = "保护退回";
            } else {
                badge = "控充中";
            }
            rv.setTextViewText(R.id.widgetBadge, badge);
            rv.setTextViewText(R.id.widgetPrimary,
                    String.format(Locale.US, "%.1f W · %s", powerW, socPart));
            String proto = protoShort(kv.get("CHARGE_TYPE"));
            String tempStr = tempC > 1.0 ? String.format(Locale.US, "%.1f°C", tempC) : "—°C";
            rv.setTextViewText(R.id.widgetSub1, proto + " · 温度 " + tempStr);
            String limit = kv.get("LIMIT_TEXT");
            if (!chgEnabled) {
                rv.setTextViewText(R.id.widgetSub2, "未启用模块控充 · 系统管理");
            } else if ("1".equals(kv.get("TEMP_FULL_ONCE_ACTIVE"))) {
                rv.setTextViewText(R.id.widgetSub2, "本次临时充满生效中");
            } else if (limit != null && limit.trim().length() > 0) {
                rv.setTextViewText(R.id.widgetSub2, limit.trim());
            } else {
                rv.setTextViewText(R.id.widgetSub2, "恒压闭环运行正常");
            }
        } else {
            rv.setTextViewText(R.id.widgetBadge, chgEnabled ? "待机" : "原厂态");
            rv.setTextViewText(R.id.widgetPrimary, "电量 " + socPart);

            String sohPart;
            String rawSoh = kv.get("BATT_RAW_SOH");
            if ("1".equals(kv.get("BATT_TERM_COEFF_OK")) && rawSoh != null && rawSoh.length() > 0) {
                sohPart = "真健康 " + rawSoh + "%";
            } else {
                String sysSoh = kv.get("HEALTH_SOH");
                sohPart = (sysSoh != null && sysSoh.length() > 0) ? ("健康 " + sysSoh + "%") : "健康就绪";
            }
            String stopPart;
            if ("1".equals(kv.get("CFG_CHARGE_LIMIT_ENABLE"))) {
                String stopSoc = kv.get("CFG_CHARGE_LIMIT_SOC");
                stopPart = "停充 " + ((stopSoc != null && stopSoc.length() > 0) ? stopSoc : "85") + "%";
            } else {
                stopPart = "停充未开";
            }
            rv.setTextViewText(R.id.widgetSub1, sohPart + " · " + stopPart);

            String zramAlgo = kv.get("ZRAM_ALGO_ACTIVE");
            String zramPart = ("1".equals(kv.get("ZRAM_ACTIVE")) && zramAlgo != null && zramAlgo.length() > 0)
                    ? ("ZRAM " + zramAlgo)
                    : "ZRAM 原厂";
            String presetPart = matchPresetName(kv);
            rv.setTextViewText(R.id.widgetSub2, presetPart + " · " + zramPart);
        }
        return rv;
    }

    private static String matchPresetName(Map<String, String> kv) {
        if ("0".equals(kv.get("CFG_CHARGE_ENABLE"))) {
            return "控充已关";
        }
        for (int i = 0; i < ShellState.PRESET_IDS.length; i++) {
            if (ShellState.matchesPreset(i, kv)) {
                return ShellState.PRESET_LABELS[i];
            }
        }
        return "自定义策略";
    }

    private static String protoShort(String ct) {
        if ("15".equals(ct)) return "UFCS";
        if ("14".equals(ct)) return "SVOOC";
        if ("13".equals(ct)) return "VOOC";
        if ("8".equals(ct)) return "PPS";
        if ("6".equals(ct) || "7".equals(ct)) return "PD";
        if ("1".equals(ct) || "3".equals(ct) || "9".equals(ct)) return "USB";
        return "有线快充";
    }

    private static int parseSoc(Map<String, String> kv, int fallback) {
        String[] keys = {"UI_SOC", "BATT_SOC", "SOC"};
        for (int i = 0; i < keys.length; i++) {
            String r = kv.get(keys[i]);
            if (r != null && r.trim().length() > 0) {
                try {
                    int v = (int) Math.round(Double.parseDouble(r.trim()));
                    if (v >= 0 && v <= 100) {
                        return v;
                    }
                } catch (Throwable ignored) {
                }
            }
        }
        return fallback;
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
}
