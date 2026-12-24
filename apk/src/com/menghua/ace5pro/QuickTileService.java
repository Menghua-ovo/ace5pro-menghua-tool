package com.menghua.ace5pro;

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
 * 下拉快捷磁贴（V2.4.2 阶段 B）。
 *
 * 绑定模式存 SharedPreferences（menghua_shell_prefs / tile_binding）：
 *   - bright_cap（默认）：短按切换亮屏快充开关；
 *   - preset:&lt;id&gt;：短按写入 4 档预设的 9 个安全字段；若当前已完全匹配
 *     非 daily 预设，则短按切回 daily 便于往返。
 * 所有 Shell 读写都在后台单线程执行，主线程只负责刷新磁贴 UI。
 */
public final class QuickTileService extends TileService {

    private static final String TAG = "MenghuaTile";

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
                Thread t = new Thread(r, "menghua-tile");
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
        String binding = ShellState.getTileBinding(this);
        Map<String, String> before = readStatus();
        if (before == null) {
            postUnavailable();
            return;
        }
        String cmd;
        if (ShellState.BINDING_BRIGHT.equals(binding)) {
            String cur = before.get("CFG_BRIGHT_SCREEN_CAP_ENABLE");
            String next = "1".equals(cur) ? "0" : "1";
            cmd = buildSetConf(new String[] {"BRIGHT_SCREEN_CAP_ENABLE=" + next});
        } else {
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
            cmd = buildSetConf(ShellState.presetArgs(target));
        }
        ShellExecutor.Result r = shell.exec(cmd, 15000L);
        if (r.code != 0 || !r.out.contains("RESULT=ok")) {
            postUnavailable();
            return;
        }
        Map<String, String> after = readStatus();
        if (after == null) {
            postUnavailable();
            return;
        }
        renderFromStatus(after);
    }

    private void refreshOnWorker() {
        Map<String, String> kv = readStatus();
        if (kv == null) {
            postUnavailable();
            return;
        }
        renderFromStatus(kv);
    }

    private Map<String, String> readStatus() {
        ShellExecutor.Result r = shell.exec(
                "sh '" + ShellState.WEBUI_SCRIPT + "' status 2>&1", 15000L);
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

    private static String buildSetConf(String[] args) {
        StringBuilder sb = new StringBuilder();
        sb.append("sh '").append(ShellState.WEBUI_SCRIPT).append("' set_conf");
        for (int i = 0; i < args.length; i++) {
            sb.append(' ').append(args[i]);
        }
        sb.append(" 2>&1");
        return sb.toString();
    }

    private void renderFromStatus(Map<String, String> kv) {
        String binding = ShellState.getTileBinding(this);
        if (ShellState.BINDING_BRIGHT.equals(binding)) {
            boolean on = "1".equals(kv.get("CFG_BRIGHT_SCREEN_CAP_ENABLE"));
            postTile(on, "亮屏快充 · " + (on ? "开" : "关"));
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
        postTile(active, active ? label + " · 当前" : label);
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
