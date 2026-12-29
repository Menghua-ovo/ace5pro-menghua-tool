package com.menghua.ace5pro;

import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.os.Build;
import android.content.ComponentName;
import android.service.quicksettings.TileService;

import java.util.HashMap;
import java.util.Map;

/**
 * APK 壳共享状态与常量（V2.4.2 阶段 B）。
 *
 * 负责：SharedPreferences 键名、磁贴绑定白名单、4 档预设 9 字段
 * （与 webroot-src/js/presets.js 逐项一致）、插电与通知权限判断、
 * 充电实时通知服务的安全启停、webui.sh status 的 KV 解析。
 */
public final class ShellState {

    public static final String PREFS_NAME = "menghua_shell_prefs";
    public static final String KEY_TILE_BINDING = "tile_binding";
    public static final String KEY_LIVE_NOTIFY = "live_notify_enabled";

    public static final String BINDING_BRIGHT = "bright_cap";
    public static final String BINDING_PRESET_PREFIX = "preset:";

    public static final String MODULE_DIR = "/data/adb/modules/menghua_ace5pro";
    public static final String WEBUI_SCRIPT = MODULE_DIR + "/bin/menghua_ace5pro_webui.sh";

    public static final String[] PRESET_IDS = {"daily", "turbo", "gentle", "gaming"};
    public static final String[] PRESET_LABELS = {"日常均衡", "极速快充", "低温护电池", "边玩边充"};
    public static final String[] PRESET_FIELDS = {
            "THERMAL_TARGET",
            "DERATE_FLOOR_MA",
            "UFCS_CAP_MAX",
            "PPS_CAP_MAX",
            "SVOOC_CAP_MAX",
            "RAMP_COARSE_MA",
            "RAMP_COARSE_BELOW_PCT",
            "BRIGHT_SCREEN_CAP_ENABLE",
            "BRIGHT_SCREEN_CAP_MAX",
            "SCREEN_OFF_CAP_MAX"
    };
    /** 与 webroot-src/js/presets.js 逐项一致；顺序对应 PRESET_IDS。 */
    private static final int[][] PRESET_VALUES = {
            {500, 910, 13700, 5000, 9100, 500, 85, 1, 8000, 13700},
            {500, 910, 13700, 5000, 10000, 700, 90, 1, 10000, 13700},
            {410, 910, 8000, 4000, 6000, 300, 80, 1, 4500, 13700},
            {390, 910, 12000, 4500, 7000, 400, 85, 1, 3500, 13700}
    };

    private ShellState() {
    }

    public static SharedPreferences prefs(Context c) {
        return c.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
    }

    public static boolean isValidBinding(String mode) {
        if (mode == null) {
            return false;
        }
        if (BINDING_BRIGHT.equals(mode)) {
            return true;
        }
        if (!mode.startsWith(BINDING_PRESET_PREFIX)) {
            return false;
        }
        return presetIndex(mode.substring(BINDING_PRESET_PREFIX.length())) >= 0;
    }

    public static String getTileBinding(Context c) {
        try {
            String v = prefs(c).getString(KEY_TILE_BINDING, BINDING_BRIGHT);
            return isValidBinding(v) ? v : BINDING_BRIGHT;
        } catch (Throwable t) {
            return BINDING_BRIGHT;
        }
    }

    public static int presetIndex(String id) {
        if (id == null) {
            return -1;
        }
        for (int i = 0; i < PRESET_IDS.length; i++) {
            if (PRESET_IDS[i].equals(id)) {
                return i;
            }
        }
        return -1;
    }

    /** 返回 set_conf 的 KEY=VALUE 参数列表。 */
    public static String[] presetArgs(int idx) {
        if (idx < 0 || idx >= PRESET_IDS.length) {
            return new String[0];
        }
        String[] out = new String[PRESET_FIELDS.length];
        for (int i = 0; i < PRESET_FIELDS.length; i++) {
            out[i] = PRESET_FIELDS[i] + "=" + PRESET_VALUES[idx][i];
        }
        return out;
    }

    /** 当前配置的 10 个 CFG_* 字段是否与该预设完全一致（UFCS_CAP_MAX 兼容回退 CFG_CAP_MAX）。 */
    public static boolean matchesPreset(int idx, Map<String, String> cfg) {
        if (idx < 0 || idx >= PRESET_IDS.length || cfg == null) {
            return false;
        }
        for (int i = 0; i < PRESET_FIELDS.length; i++) {
            String raw = cfg.get("CFG_" + PRESET_FIELDS[i]);
            if ((raw == null || raw.length() == 0) && "UFCS_CAP_MAX".equals(PRESET_FIELDS[i])) {
                raw = cfg.get("CFG_CAP_MAX");
            }
            if (raw == null || raw.length() == 0) {
                return false;
            }
            try {
                if (Integer.parseInt(raw.trim()) != PRESET_VALUES[idx][i]) {
                    return false;
                }
            } catch (Throwable t) {
                return false;
            }
        }
        return true;
    }

    public static boolean isLiveNotifyEnabled(Context c) {
        try {
            return prefs(c).getBoolean(KEY_LIVE_NOTIFY, false);
        } catch (Throwable t) {
            return false;
        }
    }

    /** 读取粘性 BATTERY_CHANGED 判断当前是否插电。 */
    public static boolean isPlugged(Context c) {
        try {
            Intent it = c.registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
            if (it == null) {
                return false;
            }
            return it.getIntExtra("plugged", 0) != 0;
        } catch (Throwable t) {
            return false;
        }
    }

    public static boolean hasNotifPermission(Context c) {
        try {
            if (Build.VERSION.SDK_INT < 33) {
                return true;
            }
            return c.checkSelfPermission("android.permission.POST_NOTIFICATIONS")
                    == PackageManager.PERMISSION_GRANTED;
        } catch (Throwable t) {
            return false;
        }
    }

    /** 请求系统刷新磁贴状态（主线程或后台线程均可调用）。 */
    public static void requestTileRefresh(Context c) {
        try {
            if (Build.VERSION.SDK_INT >= 24) {
                TileService.requestListeningState(c,
                        new ComponentName(c.getApplicationContext(), QuickTileService.class));
            }
        } catch (Throwable ignored) {
        }
    }

    /**
     * 统一的安全启服入口：仅当开关已开、已授通知权限且当前插电时
     * 才 startForegroundService，并吞掉 Android 14+ 后台启服限制等异常。
     */
    public static boolean startChargingService(Context c) {
        try {
            if (!isLiveNotifyEnabled(c)) {
                return false;
            }
            if (!hasNotifPermission(c)) {
                return false;
            }
            if (!isPlugged(c)) {
                return false;
            }
            Intent i = new Intent(c, ChargingNotifyService.class);
            i.setAction(ChargingNotifyService.ACTION_START);
            if (Build.VERSION.SDK_INT >= 26) {
                c.startForegroundService(i);
            } else {
                c.startService(i);
            }
            return true;
        } catch (Throwable t) {
            return false;
        }
    }

    public static void stopChargingService(Context c) {
        try {
            c.stopService(new Intent(c, ChargingNotifyService.class));
        } catch (Throwable ignored) {
        }
    }

    /** 解析 webui.sh status 的 KEY=VALUE 输出（首个键生效）。 */
    public static Map<String, String> parseKv(String out) {
        Map<String, String> m = new HashMap<String, String>();
        if (out == null) {
            return m;
        }
        String[] lines = out.split("\n");
        for (int i = 0; i < lines.length; i++) {
            String line = lines[i].trim();
            int eq = line.indexOf('=');
            if (eq <= 0) {
                continue;
            }
            String k = line.substring(0, eq);
            if (k.indexOf(' ') >= 0 || k.indexOf('|') >= 0) {
                continue;
            }
            if (!m.containsKey(k)) {
                m.put(k, line.substring(eq + 1));
            }
        }
        return m;
    }
}
