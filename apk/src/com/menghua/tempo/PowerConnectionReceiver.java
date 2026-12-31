package com.menghua.tempo;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/**
 * 插拔电广播（「萤律」APK V2.5.3）。
 *
 * 插电：开关开启 + 已授通知权限 + 当前插电时拉起充电实时通知服务；
 * 拔线：立即停止服务（服务内部也会自行监听拔线广播兜底）。
 */
public final class PowerConnectionReceiver extends BroadcastReceiver {

    @Override
    public void onReceive(Context context, Intent intent) {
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
            } else if (Intent.ACTION_POWER_DISCONNECTED.equals(action)) {
                ShellState.stopChargingService(context);
            }
        } catch (Throwable ignored) {
        }
    }
}
