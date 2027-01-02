package com.menghua.tempo;

import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.service.quicksettings.Tile;
import android.service.quicksettings.TileService;
import android.util.Log;

import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.ThreadFactory;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * 下拉快捷磁贴「萤律充电」（APK V2.5.3 / 20503）。
 *
 * 绑定模式存 SharedPreferences（menghua_shell_prefs / tile_binding）：
 *   - bright_cap（默认）：短按切换亮屏快充开关；
 *   - charge_limit：短按切换停充保护开关（CHARGE_LIMIT_ENABLE 1 ↔ 0）；
 *   - preset:&lt;id&gt;：短按写入 4 档预设的 10 个安全字段；若当前已完全匹配
 *     非 daily 预设，则短按切回 daily 便于往返。
 *
 * 安全与状态真实回读原则：
 *   - 执行期间加 AtomicBoolean 防连点重入锁；
 *   - 当 CHARGE_ENABLE=0（未启用模块控充）时，不盲改底层参数，清晰提示「未启用模块控充」；
 *   - 当 set_conf 写入失败但模块仍可读时，保留原已确认真实状态并提示「未生效 · 已保留原状」。
 */
public final class QuickTileService extends TileService {

    private static final String TAG = "TempoTile";

    private final Handler main = new Handler(Looper.getMainLooper());
    private final AtomicBoolean busy = new AtomicBoolean(false);
    private final ShellExecutor shell = new ShellExecutor();
    private ExecutorService exec;

    @Override
    public void onCreate() {
        super.onCreate();
        exec = Executors.newSingleThreadExecutor(new ThreadFactory() {
            @Override
            public Thread newThread(Runnable r) {
                Thread t = new Thread(r, "tempo-tile");
                t.setDaemon(true);
                return t;
            }
        });
    }

    @Override
    public void onDestroy() {
        try {
            if (exec != null) {
                exec.shutdownNow();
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
    public void onStartListening() {
        super.onStartListening();
        submitRefresh();
    }

    @Override
    public void onClick() {
        super.onClick();
        if (isLocked()) {
            unlockAndRun(new Runnable() {
                @Override
                public void run() {
                    submitToggle();
                }
            });
        } else {
            submitToggle();
        }
    }

    private void submitRefresh() {
        if (exec == null) {
            return;
        }
        try {
            exec.execute(new Runnable() {
                @Override
                public void run() {
                    try {
                        refreshOnWorker();
                    } catch (Throwable t) {
                        Log.w(TAG, "refresh failed: " + t);
                        postUnavailable();
                    }
                }
            });
        } catch (Throwable ignored) {
        }
    }

    private void submitToggle() {
        if (exec == null) {
            return;
        }
        if (!busy.compareAndSet(false, true)) {
            return;
        }
        try {
            exec.execute(new Runnable() {
                @Override
                public void run() {
                    try {
                        toggleOnWorker();
                    } catch (Throwable t) {
                        Log.w(TAG, "toggle failed: " + t);
                        postUnavailable();
                    } finally {
                        busy.set(false);
                    }
                }
            });
        } catch (Throwable t) {
            busy.set(false);
        }
    }

    private void toggleOnWorker() {
        String modDir = ShellState.resolveActiveModuleDir(shell);
        if (modDir == null) {
            postUnavailable();
            return;
        }
        String binding = ShellState.getTileBinding(this);
        Map<String, String> before = readStatus(modDir);
        if (before == null) {
            postUnavailable();
            return;
        }
        if ("0".equals(before.get("CFG_CHARGE_ENABLE"))) {
            postTile(false, "未启用模块控充");
            return;
        }
        String cmd;
        boolean clearTempFull = false;
        if (ShellState.BINDING_BRIGHT.equals(binding)) {
            String cur = before.get("CFG_BRIGHT_SCREEN_CAP_ENABLE");
            String next = "1".equals(cur) ? "0" : "1";
            cmd = buildSetConf(modDir, new String[] {"BRIGHT_SCREEN_CAP_ENABLE=" + next});
        } else if (ShellState.BINDING_CHARGE_LIMIT.equals(binding)) {
            boolean limitOn = "1".equals(before.get("CFG_CHARGE_LIMIT_ENABLE"));
            if (limitOn) {
                cmd = buildSetConf(modDir, new String[] {"CHARGE_LIMIT_ENABLE=0"});
            } else {
                cmd = buildSetConf(modDir, new String[] {"CHARGE_LIMIT_ENABLE=1"});
                clearTempFull = "1".equals(before.get("TEMP_FULL_ONCE_ACTIVE"));
            }
        } else {
            if (!binding.startsWith(ShellState.BINDING_PRESET_PREFIX)) {
                postUnavailable();
                return;
            }
            int idx = ShellState.presetIndex(
                    binding.substring(ShellState.BINDING_PRESET_PREFIX.length()));
            if (idx < 0) {
                postUnavailable();
                return;
            }
            int target = idx;
            if (idx != 0 && ShellState.matchesPreset(idx, before)) {
                target = 0;
            }
            cmd = buildSetConf(modDir, ShellState.presetArgs(target));
        }
        ShellExecutor.Result r = shell.exec(cmd, 15000L);
        if (r.code != 0 || !r.out.contains("RESULT=ok")) {
            Map<String, String> fallback = readStatus(modDir);
            if (fallback != null) {
                renderFromStatusWithNote(fallback, "未生效 · 已保留原状");
            } else {
                renderFromStatusWithNote(before, "未生效 · 已保留原状");
            }
            return;
        }
        if (clearTempFull) {
            // 开启停充时若仍存在「本次临时充满」一次性覆盖，紧接解除，确保停充立即生效
            shell.exec(ShellState.buildWebuiCmd(modDir, "charge_limit_temp_full 0") + " 2>&1", 12000L);
        }
        Map<String, String> after = readStatus(modDir);
        if (after == null) {
            renderFromStatusWithNote(before, "回读超时 · 请核对");
            return;
        }
        renderFromStatus(after);
        // 切档成功：联动热刷实时通知与桌面小组件，避免磁贴与通知/小组件状态不一致
        ShellState.refreshChargingServiceIfRunning(this);
        TempoWidgetProvider.requestAsyncUpdate(this, false);
    }

    private void refreshOnWorker() {
        String modDir = ShellState.resolveActiveModuleDir(shell);
        if (modDir == null) {
            postUnavailable();
            return;
        }
        Map<String, String> kv = readStatus(modDir);
        if (kv == null) {
            postUnavailable();
            return;
        }
        renderFromStatus(kv);
        // 用户下拉通知栏展开磁贴时顺带同步桌面小组件（Android 8+ 静态插拔广播被拦截的兜底）
        TempoWidgetProvider.pushLiveSnapshot(this, kv);
    }

    private Map<String, String> readStatus(String modDir) {
        ShellExecutor.Result r = shell.exec(
                ShellState.buildWebuiCmd(modDir, "status") + " 2>&1", 15000L);
        if (r.code != 0) {
            return null;
        }
        Map<String, String> kv = ShellState.parseKv(r.out);
        if (!"ok".equals(kv.get("RESULT"))) {
            return null;
        }
        if ("1".equals(kv.get("MOD_DISABLED"))) {
            return null;
        }
        return kv;
    }

    private static String buildSetConf(String modDir, String[] args) {
        StringBuilder sb = new StringBuilder();
        sb.append("set_conf");
        for (int i = 0; i < args.length; i++) {
            sb.append(' ').append(args[i]);
        }
        return ShellState.buildWebuiCmd(modDir, sb.toString()) + " 2>&1";
    }

    private void renderFromStatus(Map<String, String> kv) {
        renderFromStatusWithNote(kv, null);
    }

    private void renderFromStatusWithNote(Map<String, String> kv, String noteOverride) {
        if ("0".equals(kv.get("CFG_CHARGE_ENABLE"))) {
            postTile(false, noteOverride != null ? noteOverride : "未启用模块控充");
            return;
        }
        String binding = ShellState.getTileBinding(this);
        if (ShellState.BINDING_BRIGHT.equals(binding)) {
            boolean on = "1".equals(kv.get("CFG_BRIGHT_SCREEN_CAP_ENABLE"));
            String sub = noteOverride != null
                    ? noteOverride
                    : ("亮屏快充 · " + (on ? "开" : "关"));
            postTile(on, sub);
            return;
        }
        if (ShellState.BINDING_CHARGE_LIMIT.equals(binding)) {
            boolean allDayOn = "1".equals(kv.get("CFG_CHARGE_LIMIT_ENABLE"));
            int effSoc = ShellState.resolveEffectiveStopSoc(kv);
            boolean active = allDayOn || effSoc > 0;
            String sub;
            if (noteOverride != null) {
                sub = noteOverride;
            } else if ((allDayOn || effSoc > 0) && "1".equals(kv.get("TEMP_FULL_ONCE_ACTIVE"))) {
                sub = "本次充满 100%";
            } else if (allDayOn) {
                sub = "停充保护 · " + (effSoc > 0 ? effSoc : 85) + "%";
            } else if (effSoc > 0) {
                sub = "夜间停充 · " + effSoc + "%";
            } else {
                sub = "停充保护 · 关";
            }
            postTile(active, sub);
            return;
        }
        if (!binding.startsWith(ShellState.BINDING_PRESET_PREFIX)) {
            postUnavailable();
            return;
        }
        int idx = ShellState.presetIndex(
                binding.substring(ShellState.BINDING_PRESET_PREFIX.length()));
        if (idx < 0) {
            postUnavailable();
            return;
        }
        boolean active = ShellState.matchesPreset(idx, kv);
        String label = ShellState.PRESET_LABELS[idx];
        String sub = noteOverride != null
                ? noteOverride
                : (active ? (label + " · 当前") : label);
        postTile(active, sub);
    }

    private void postTile(final boolean active, final String subtitle) {
        main.post(new Runnable() {
            @Override
            public void run() {
                try {
                    Tile tile = getQsTile();
                    if (tile == null) {
                        return;
                    }
                    tile.setState(active ? Tile.STATE_ACTIVE : Tile.STATE_INACTIVE);
                    if (Build.VERSION.SDK_INT >= 29) {
                        tile.setSubtitle(subtitle);
                    }
                    tile.updateTile();
                } catch (Throwable ignored) {
                }
            }
        });
    }

    private void postUnavailable() {
        main.post(new Runnable() {
            @Override
            public void run() {
                try {
                    Tile tile = getQsTile();
                    if (tile == null) {
                        return;
                    }
                    tile.setState(Tile.STATE_UNAVAILABLE);
                    if (Build.VERSION.SDK_INT >= 29) {
                        tile.setSubtitle("模块不可用");
                    }
                    tile.updateTile();
                } catch (Throwable ignored) {
                }
            }
        });
    }
}
