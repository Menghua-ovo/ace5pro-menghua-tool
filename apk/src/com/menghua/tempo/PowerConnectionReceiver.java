package com.menghua.tempo;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/**
 * 插拔电广播（「萤律」APK V2.5.3）。
 *
 * 插电：开关开启 + 已授通知权限 + 当前插电时拉起充电实时通知服务，并按需刷新桌面小组件；
 * 拔线：立即停止服务（由服务在退出前按需推送拔线小结战报），并通知小组件归回待机视图。
 */
public final class PowerConnectionReceiver extends BroadcastReceiver {

    @Override
    public void onReceive(Context context, Intent intent) {
        PendingResult pr = null;
        try {
            if (context == null || intent == null) {
                return;
            }
            String action = intent.getAction();
            if (Intent.ACTION_POWER_CONNECTED.equals(action)) {
                if (ShellState.isLiveNotifyEnabled(context)
                        && ShellState.hasNotifPermission(context)
                        && ShellState.isPlugged(context)) {
                    ShellState.startChargingService(context);
                }
                // goAsync() 延长广播生命周期，避免异步刷新小组件被系统提前回收
                pr = goAsync();
                TempoWidgetProvider.requestAsyncUpdate(context, false, pr);
                pr = null;
            } else if (Intent.ACTION_POWER_DISCONNECTED.equals(action)) {
                ShellState.stopChargingService(context);
                pr = goAsync();
                TempoWidgetProvider.requestAsyncUpdate(context, false, pr);
                pr = null;
            }
        } catch (Throwable ignored) {
        } finally {
            if (pr != null) {
                try {
                    pr.finish();
                } catch (Throwable ignored) {
                }
            }
        }
    }
}
