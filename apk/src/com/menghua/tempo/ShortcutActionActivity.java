package com.menghua.tempo;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.widget.Toast;

import java.util.concurrent.atomic.AtomicBoolean;

/**
 * 桌面长按图标快捷菜单（App Shortcuts）免开主界面瞬时执行器。
 *
 * 安全守卫：仅接受携带本应用私有随机 shortcut_token 的系统 ShortcutManager Intent；
 * 外部无 token 调用不会静默写配置，直接转跳前台主界面。
 */
public final class ShortcutActionActivity extends Activity {

    public static final String ACTION_SHORTCUT_TEMP_FULL = "com.menghua.tempo.action.SHORTCUT_TEMP_FULL";
    public static final String ACTION_SHORTCUT_TOGGLE_GAMING = "com.menghua.tempo.action.SHORTCUT_TOGGLE_GAMING";
    public static final String EXTRA_TOKEN = "shortcut_token";

    /** 进程级单飞锁：避免连续点击桌面快捷方式并发起多个 root shell。 */
    private static final AtomicBoolean ACTION_IN_FLIGHT = new AtomicBoolean(false);
    private final Handler main = new Handler(Looper.getMainLooper());
    private volatile boolean holdingLock = false;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        Intent it = getIntent();
        final String action = it != null ? it.getAction() : "";
        String token = it != null ? it.getStringExtra(EXTRA_TOKEN) : null;
        String expected = ShellState.getOrCreateShortcutToken(this);
        if (expected == null || token == null || !token.equals(expected)
                || (!ACTION_SHORTCUT_TEMP_FULL.equals(action)
                && !ACTION_SHORTCUT_TOGGLE_GAMING.equals(action))) {
            Intent open = new Intent(this, MainActivity.class);
            open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP);
            startActivity(open);
            finish();
            return;
        }
        if (!ACTION_IN_FLIGHT.compareAndSet(false, true)) {
            Toast.makeText(this, "上一次操作仍在执行，请稍候", Toast.LENGTH_SHORT).show();
            finish();
            return;
        }
        holdingLock = true;
        final android.content.Context appCtx = getApplicationContext();
        Thread worker = new Thread(new Runnable() {
            @Override
            public void run() {
                ShellExecutor sh = new ShellExecutor();
                String toastMsg;
                try {
                    if (ACTION_SHORTCUT_TEMP_FULL.equals(action)) {
                        toastMsg = ShellState.toggleTempFullOnWorker(sh);
                    } else {
                        toastMsg = ShellState.toggleGamingPresetOnWorker(sh);
                    }
                    ShellState.refreshChargingServiceIfRunning(appCtx);
                    ShellState.requestTileRefresh(appCtx);
                    TempoWidgetProvider.requestAsyncUpdate(appCtx, false);
                } catch (Throwable t) {
                    toastMsg = "执行失败，请打开「萤律」检查 Root 授权";
                } finally {
                    sh.destroy();
                }
                final String finalMsg = toastMsg;
                main.post(new Runnable() {
                    @Override
                    public void run() {
                        Toast.makeText(appCtx, finalMsg, Toast.LENGTH_SHORT).show();
                        releaseAndFinish();
                    }
                });
            }
        }, "tempo-shortcut");
        worker.setDaemon(true);
        worker.start();
    }

    /** 等异步动作完成并回主线程提示后再收尾，避免被系统冷杀导致动作与提示丢失。 */
    private void releaseAndFinish() {
        if (holdingLock) {
            holdingLock = false;
            ACTION_IN_FLIGHT.set(false);
        }
        if (!isFinishing()) {
            finish();
            try {
                overridePendingTransition(0, 0);
            } catch (Throwable ignored) {
            }
        }
    }

    @Override
    protected void onDestroy() {
        if (holdingLock) {
            holdingLock = false;
            ACTION_IN_FLIGHT.set(false);
        }
        super.onDestroy();
    }
}
