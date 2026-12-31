package com.menghua.tempo;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.widget.Toast;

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

    private final Handler main = new Handler(Looper.getMainLooper());

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        Intent it = getIntent();
        final String action = it != null ? it.getAction() : "";
        String token = it != null ? it.getStringExtra(EXTRA_TOKEN) : null;
        String expected = ShellState.getOrCreateShortcutToken(this);
        if (token == null || !token.equals(expected)
                || (!ACTION_SHORTCUT_TEMP_FULL.equals(action)
                && !ACTION_SHORTCUT_TOGGLE_GAMING.equals(action))) {
            Intent open = new Intent(this, MainActivity.class);
            open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP);
            startActivity(open);
            finish();
            return;
        }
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
                    }
                });
            }
        }, "tempo-shortcut");
        worker.setDaemon(true);
        worker.start();
        finish();
        overridePendingTransition(0, 0);
    }
}
