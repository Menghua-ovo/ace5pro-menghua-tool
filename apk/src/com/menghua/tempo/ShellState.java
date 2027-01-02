package com.menghua.tempo;

import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.os.BatteryManager;
import android.os.Build;
import android.service.quicksettings.TileService;

import java.util.HashMap;
import java.util.Map;

/**
 * 「萤律」APK 壳共享状态与常量（V2.5.3 / 20503）。
 *
 * 负责：SharedPreferences 键名、磁贴绑定白名单、插电通知简洁/详细双态、
 * 4 档预设 10 字段（与 webroot-src/js/presets.js 逐项一致）、
 * 模块目录新旧 ID（menghua_tempo / menghua_ace5pro）平滑探测与旧壳偏好一次性继承、
 * 插电与通知权限判断、充电实时通知服务的安全启停与热刷、webui status 的 KV 解析。
 */
public final class ShellState {

    public static final String PREFS_NAME = "menghua_shell_prefs";
    public static final String KEY_TILE_BINDING = "tile_binding";
    public static final String KEY_LIVE_NOTIFY = "live_notify_enabled";
    public static final String KEY_LIVE_NOTIFY_MODE = "live_notify_mode";
    public static final String KEY_PLUG_SUMMARY = "plug_summary_enabled";
    public static final String KEY_SHORTCUT_TOKEN = "shortcut_sec_token";
    public static final String KEY_LEGACY_MIG_DONE = "legacy_prefs_migrated_v1";

    public static final String NOTIFY_MODE_DETAILED = "detailed";
    public static final String NOTIFY_MODE_COMPACT = "compact";

    public static final String BINDING_BRIGHT = "bright_cap";
    public static final String BINDING_CHARGE_LIMIT = "charge_limit";
    public static final String BINDING_PRESET_PREFIX = "preset:";

    /** V3.4.0 新模块 ID 目录（优先）与 V3.3.0 旧模块 ID 目录（免刷模块单装预览回退）。 */
    public static final String MODULE_DIR = "/data/adb/modules/menghua_tempo";
    public static final String LEGACY_MODULE_DIR = "/data/adb/modules/menghua_ace5pro";
    private static volatile String cachedActiveModDir = null;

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

    /**
     * 探测当前设备上活跃的主模块目录：优先 `/data/adb/modules/menghua_tempo`，
     * 若不存在但旧 `/data/adb/modules/menghua_ace5pro` 存在则平滑回退；均未命中返回 null。
     */
    public static String resolveActiveModuleDir(ShellExecutor shell) {
        String cached = cachedActiveModDir;
        if (cached != null && cached.length() > 0) {
            return cached;
        }
        if (shell == null) {
            return MODULE_DIR;
        }
        ShellExecutor.Result r = shell.exec(
                "if [ -d '" + MODULE_DIR + "/webroot' ]; then echo '__NEW__'; "
                        + "elif [ -d '" + LEGACY_MODULE_DIR + "/webroot' ]; then echo '__OLD__'; "
                        + "else echo '__NONE__'; fi",
                10000L);
        if (r.out.contains("__NEW__")) {
            cachedActiveModDir = MODULE_DIR;
            return MODULE_DIR;
        }
        if (r.out.contains("__OLD__")) {
            cachedActiveModDir = LEGACY_MODULE_DIR;
            return LEGACY_MODULE_DIR;
        }
        return null;
    }

    /** 重置模块目录缓存（供启动重试时重新探测）。 */
    public static void clearModuleDirCache() {
        cachedActiveModDir = null;
    }

    /** 构造兼容新旧双薄包装的 webui 后端执行命令。 */
    public static String buildWebuiCmd(String modDir, String subArgs) {
        String dir = (modDir != null && modDir.length() > 0) ? modDir : MODULE_DIR;
        String newScript = dir + "/bin/menghua_tempo_webui.sh";
        String oldScript = dir + "/bin/menghua_ace5pro_webui.sh";
        return "if [ -f '" + newScript + "' ]; then sh '" + newScript + "' " + subArgs
                + "; else sh '" + oldScript + "' " + subArgs + "; fi";
    }

    /**
     * 跨包名（com.menghua.ace5pro -> com.menghua.tempo）一次性吸收旧壳磁贴/通知偏好。
     * customize.sh 刷机替换旧壳时会将旧偏好导出至 `<modDir>/logs/.shell_prefs_mig`（KEY=VALUE）。
     */
    public static void migrateLegacyPrefsIfNeeded(Context c, ShellExecutor shell, String modDir) {
        if (c == null || shell == null || modDir == null || modDir.length() == 0) {
            return;
        }
        try {
            SharedPreferences sp = prefs(c);
            if (sp.getBoolean(KEY_LEGACY_MIG_DONE, false)) {
                return;
            }
            // 迁移文件候选：活跃模块目录（可能是旧 ID）、新 ID 目录、旧 ID 目录、以及
            // 刷机后尚未重启时位于 modules_update 的待生效新模块目录。
            String[] migCandidates = {
                    modDir + "/logs/.shell_prefs_mig",
                    MODULE_DIR + "/logs/.shell_prefs_mig",
                    LEGACY_MODULE_DIR + "/logs/.shell_prefs_mig",
                    "/data/adb/modules_update/menghua_tempo/logs/.shell_prefs_mig"
            };
            StringBuilder cmd = new StringBuilder();
            cmd.append("for _f in");
            for (int i = 0; i < migCandidates.length; i++) {
                cmd.append(" '").append(migCandidates[i]).append("'");
            }
            cmd.append("; do if [ -f \"$_f\" ]; then echo '__MIG_BEGIN__'; "
                    + "cat \"$_f\"; echo '__MIG_END__'; break; fi; done; ");
            cmd.append("if [ -d '").append(MODULE_DIR).append("/webroot' ]; "
                    + "then echo '__NEW_DIR_READY__'; fi");
            ShellExecutor.Result r = shell.exec(
                    cmd.toString(), 5000L);
            String out = (r.out == null) ? "" : r.out;
            int begin = out.indexOf("__MIG_BEGIN__");
            int end = out.indexOf("__MIG_END__");
            String migBody = "";
            if (begin >= 0 && end > begin) {
                migBody = out.substring(begin + "__MIG_BEGIN__".length(), end).trim();
            }
            boolean consumed = migBody.length() > 0;
            boolean newDirReady = out.contains("__NEW_DIR_READY__");
            SharedPreferences.Editor ed = sp.edit();
            if (consumed) {
                Map<String, String> kv = parseKv(migBody);
                String tb = kv.get(KEY_TILE_BINDING);
                if (tb == null) {
                    tb = kv.get("TILE_BINDING");
                }
                if (isValidBinding(tb)) {
                    ed.putString(KEY_TILE_BINDING, tb);
                }
                String ln = kv.get(KEY_LIVE_NOTIFY);
                if (ln == null) {
                    ln = kv.get("LIVE_NOTIFY_ENABLED");
                }
                if ("true".equalsIgnoreCase(ln) || "1".equals(ln)) {
                    ed.putBoolean(KEY_LIVE_NOTIFY, true);
                } else if ("false".equalsIgnoreCase(ln) || "0".equals(ln)) {
                    ed.putBoolean(KEY_LIVE_NOTIFY, false);
                }
                String nm = kv.get(KEY_LIVE_NOTIFY_MODE);
                if (isValidNotifyMode(nm)) {
                    ed.putString(KEY_LIVE_NOTIFY_MODE, nm);
                }
            }
            // 仅当成功消费迁移文件，或确认新模块目录已就绪且无待迁文件时才锁定已完成；
            // 否则（刷完模块尚未重启、迁移文件仍在 modules_update）保持未完成，下次启动重试。
            if (consumed || newDirReady) {
                ed.putBoolean(KEY_LEGACY_MIG_DONE, true).commit();
            }
        } catch (Throwable ignored) {
        }
    }

    public static boolean isValidBinding(String mode) {
        if (mode == null) {
            return false;
        }
        if (BINDING_BRIGHT.equals(mode)) {
            return true;
        }
        if (BINDING_CHARGE_LIMIT.equals(mode)) {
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

    public static boolean isValidNotifyMode(String mode) {
        return NOTIFY_MODE_COMPACT.equals(mode) || NOTIFY_MODE_DETAILED.equals(mode);
    }

    public static String getLiveNotifyMode(Context c) {
        try {
            String v = prefs(c).getString(KEY_LIVE_NOTIFY_MODE, NOTIFY_MODE_DETAILED);
            return isValidNotifyMode(v) ? v : NOTIFY_MODE_DETAILED;
        } catch (Throwable t) {
            return NOTIFY_MODE_DETAILED;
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

    /** 拔线瞬间一行静音快充小战报开关（默认开启）。 */
    public static boolean isPlugSummaryEnabled(Context c) {
        try {
            return prefs(c).getBoolean(KEY_PLUG_SUMMARY, true);
        } catch (Throwable t) {
            return true;
        }
    }

    /** 生成或读取本机私有 128-bit 快捷方式令牌，防止外部无权限 App 伪造 Intent 静默改配置。 */
    public static synchronized String getOrCreateShortcutToken(Context c) {
        try {
            SharedPreferences sp = prefs(c);
            String cur = sp.getString(KEY_SHORTCUT_TOKEN, null);
            if (cur != null && cur.length() >= 24) {
                return cur;
            }
            String gen = java.util.UUID.randomUUID().toString().replace("-", "");
            if (!sp.edit().putString(KEY_SHORTCUT_TOKEN, gen).commit()) {
                return null;
            }
            return gen;
        } catch (Throwable t) {
            // Fail-Closed：令牌不可用时不回退任何硬编码值，调用方必须拒绝执行。
            return null;
        }
    }

    /** 注册带私有令牌的桌面长按动态快捷菜单（本次临时充满 + 边玩边充/日常往返切换）。 */
    public static void registerDynamicShortcuts(Context c) {
        if (c == null || Build.VERSION.SDK_INT < 25) {
            return;
        }
        try {
            android.content.pm.ShortcutManager sm = c.getSystemService(
                    android.content.pm.ShortcutManager.class);
            if (sm == null) {
                return;
            }
            String tok = getOrCreateShortcutToken(c);
            if (tok == null) {
                return;
            }
            android.graphics.drawable.Icon ic = android.graphics.drawable.Icon
                    .createWithResource(c, R.mipmap.ic_launcher);

            Intent itFull = new Intent(c, ShortcutActionActivity.class);
            itFull.setAction(ShortcutActionActivity.ACTION_SHORTCUT_TEMP_FULL);
            itFull.putExtra(ShortcutActionActivity.EXTRA_TOKEN, tok);
            android.content.pm.ShortcutInfo sFull = new android.content.pm.ShortcutInfo.Builder(
                    c, "dyn_temp_full")
                    .setShortLabel(c.getString(R.string.shortcut_temp_full_short))
                    .setLongLabel(c.getString(R.string.shortcut_temp_full_long))
                    .setIcon(ic)
                    .setRank(0)
                    .setIntent(itFull)
                    .build();

            Intent itGame = new Intent(c, ShortcutActionActivity.class);
            itGame.setAction(ShortcutActionActivity.ACTION_SHORTCUT_TOGGLE_GAMING);
            itGame.putExtra(ShortcutActionActivity.EXTRA_TOKEN, tok);
            android.content.pm.ShortcutInfo sGame = new android.content.pm.ShortcutInfo.Builder(
                    c, "dyn_gaming_preset")
                    .setShortLabel(c.getString(R.string.shortcut_gaming_short))
                    .setLongLabel(c.getString(R.string.shortcut_gaming_long))
                    .setIcon(ic)
                    .setRank(1)
                    .setIntent(itGame)
                    .build();

            java.util.ArrayList<android.content.pm.ShortcutInfo> list =
                    new java.util.ArrayList<android.content.pm.ShortcutInfo>(2);
            list.add(sFull);
            list.add(sGame);
            sm.setDynamicShortcuts(list);
        } catch (Throwable ignored) {
        }
    }

    /** 后台线程安全切换「本次临时充满」（供长按快捷方式与通知栏按钮共用）。 */
    public static String toggleTempFullOnWorker(ShellExecutor sh) {
        String modDir = resolveActiveModuleDir(sh);
        if (modDir == null) {
            return "未检测到「梦华萤律」模块";
        }
        ShellExecutor.Result stRes = sh.exec(buildWebuiCmd(modDir, "status") + " 2>&1", 12000L);
        Map<String, String> kv = stRes.code == 0 ? parseKv(stRes.out) : null;
        if (kv == null || !"ok".equals(kv.get("RESULT"))) {
            return "读取模块状态失败";
        }
        if ("0".equals(kv.get("CFG_CHARGE_ENABLE"))) {
            return "未启用模块控充，无法开启本次充满";
        }
        String phase = kv.get("CTL_PHASE");
        if (isProtectPhase(phase)) {
            return "当前处于高温/过压保护期，已拒绝提速操作";
        }
        boolean curOn = "1".equals(kv.get("TEMP_FULL_ONCE_ACTIVE"));
        String nextArg = curOn ? "0" : "1";
        ShellExecutor.Result r = sh.exec(
                buildWebuiCmd(modDir, "charge_limit_temp_full " + nextArg) + " 2>&1", 12000L);
        Map<String, String> outKv = parseKv(r.out);
        if (r.code == 0 && "ok".equals(outKv.get("RESULT"))) {
            if (!curOn) {
                String stopSoc = kv.get("CFG_CHARGE_LIMIT_SOC");
                String tip = (stopSoc != null && stopSoc.length() > 0) ? ("（拔线恢复 " + stopSoc + "%）") : "";
                return "已开启本次临时充满 100%" + tip;
            }
            return "已取消本次临时充满，恢复长期停充策略";
        }
        return "操作未生效，已保持原状";
    }

    /** 后台线程安全往返切换「边玩边充 / 日常均衡」（高温/过压保护态拒绝切高档）。 */
    public static String toggleGamingPresetOnWorker(ShellExecutor sh) {
        String modDir = resolveActiveModuleDir(sh);
        if (modDir == null) {
            return "未检测到「梦华萤律」模块";
        }
        ShellExecutor.Result stRes = sh.exec(buildWebuiCmd(modDir, "status") + " 2>&1", 12000L);
        Map<String, String> kv = stRes.code == 0 ? parseKv(stRes.out) : null;
        if (kv == null || !"ok".equals(kv.get("RESULT"))) {
            return "读取模块状态失败";
        }
        if ("0".equals(kv.get("CFG_CHARGE_ENABLE"))) {
            return "未启用模块控充，无法切换场景预设";
        }
        int gamingIdx = presetIndex("gaming");
        int dailyIdx = presetIndex("daily");
        boolean isGamingNow = matchesPreset(gamingIdx, kv);
        int targetIdx = isGamingNow ? dailyIdx : gamingIdx;
        String phase = kv.get("CTL_PHASE");
        if (isGamingNow && isProtectPhase(phase)) {
            return "当前处于高温/过压保护期，暂不切高功率档位";
        }
        String[] pairs = presetArgs(targetIdx);
        StringBuilder sb = new StringBuilder("set_conf");
        for (int i = 0; i < pairs.length; i++) {
            sb.append(" '").append(pairs[i]).append("'");
        }
        ShellExecutor.Result r = sh.exec(buildWebuiCmd(modDir, sb.toString()) + " 2>&1", 15000L);
        if (r.code == 0 && r.out.contains("RESULT=ok")) {
            return "已切换场景预设：" + PRESET_LABELS[targetIdx];
        }
        return "场景切换未生效，已保留原状";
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

    /** 读取系统粘性电量百分比作为通知 SOC 兜底（失败返回 -1）。 */
    public static int readBatterySocFallback(Context c) {
        try {
            Intent it = c.registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
            if (it == null) {
                return -1;
            }
            int level = it.getIntExtra(BatteryManager.EXTRA_LEVEL, -1);
            int scale = it.getIntExtra(BatteryManager.EXTRA_SCALE, 100);
            if (level < 0 || scale <= 0) {
                return -1;
            }
            int pct = Math.round((level * 100f) / scale);
            if (pct < 0) return 0;
            if (pct > 100) return 100;
            return pct;
        } catch (Throwable t) {
            return -1;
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

    /** 当通知正在插电运行时，热刷新简洁/详细展示模式。 */
    public static void refreshChargingServiceIfRunning(Context c) {
        try {
            if (!isLiveNotifyEnabled(c) || !hasNotifPermission(c) || !isPlugged(c)) {
                return;
            }
            Intent i = new Intent(c, ChargingNotifyService.class);
            i.setAction(ChargingNotifyService.ACTION_REFRESH);
            if (Build.VERSION.SDK_INT >= 26) {
                c.startForegroundService(i);
            } else {
                c.startService(i);
            }
        } catch (Throwable ignored) {
        }
    }

    public static void stopChargingService(Context c) {
        try {
            c.stopService(new Intent(c, ChargingNotifyService.class));
        } catch (Throwable ignored) {
        }
    }

    // ==================== 统一充电相位映射（N02：通知与桌面小组件共用） ====================

    /** 是否处于高温退回 / 过压保护 / 过压熔断（failsafe_latched）等保护态。 */
    public static boolean isProtectPhase(String phase) {
        return "high_temp".equals(phase)
                || "failsafe".equals(phase)
                || "failsafe_latched".equals(phase);
    }

    /** 简洁通知首词：常规控充态统一为「充电中」，保护/暂停/旁路保留直观状态名。 */
    public static String phaseLeadCompact(String phase) {
        if (phase == null) return "充电中";
        if ("charge_limit".equals(phase)) return "已达停充上限";
        if ("terminated".equals(phase)) return "已充满";
        if ("bypass".equals(phase) || "app_bypass".equals(phase)) return "旁路供电";
        if ("high_temp".equals(phase)) return "高温退回";
        if ("failsafe".equals(phase) || "failsafe_latched".equals(phase)) return "过压保护停充";
        if ("stopped".equals(phase)) return "未启用模块控充";
        if ("low_temp".equals(phase)) return "低温保护";
        return "充电中";
    }

    /** 详细通知相位文案。 */
    public static String phaseLabel(String phase) {
        if (phase == null) {
            return "充电中";
        }
        if ("engaged".equals(phase)) return "恒压控制中";
        if ("cv_only".equals(phase)) return "恒压收尾";
        if ("high_temp".equals(phase)) return "高温退回";
        if ("bypass".equals(phase)) return "旁路供电";
        if ("failsafe".equals(phase)) return "过压锁存停充";
        if ("terminated".equals(phase)) return "已充满/终止";
        if ("stopped".equals(phase)) return "未启用模块控充";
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

    /** 桌面小组件徽章文案（含 failsafe_latched 过压熔断告警态）。 */
    public static String phaseBadge(String phase) {
        if ("failsafe_latched".equals(phase)) return "过压熔断";
        if ("failsafe".equals(phase)) return "过压保护";
        if ("high_temp".equals(phase)) return "高温退回";
        if ("low_temp".equals(phase)) return "低温保护";
        if ("charge_limit".equals(phase)) return "停充保持";
        if ("bypass".equals(phase) || "app_bypass".equals(phase)) return "旁路供电";
        return "控充中";
    }

    // ==================== V3.6.0 F13 夜间暂缓停充同源口径（N02 单一事实源） ====================

    /** 解析 40..99 的停充百分比；缺失或非法返回 0。 */
    private static int parseStopSoc(String raw) {
        if (raw == null) {
            return 0;
        }
        try {
            int v = Integer.parseInt(raw.trim());
            if (v >= 40 && v <= 99) {
                return v;
            }
        } catch (Throwable ignored) {
        }
        return 0;
    }

    /** 当前生效停充阈值来源是否为夜间暂缓停充；旧后端回退 NIGHT_HOLD_ACTIVE。 */
    public static boolean isNightHoldSource(Map<String, String> kv) {
        if (kv == null) {
            return false;
        }
        String src = kv.get("EFF_CHARGE_LIMIT_SOURCE");
        if (src != null && src.length() > 0) {
            return "night_hold".equals(src);
        }
        return "1".equals(kv.get("NIGHT_HOLD_ACTIVE"))
                && !"1".equals(kv.get("CFG_CHARGE_LIMIT_ENABLE"));
    }

    /** 当前生效停充阈值（0 = 无生效停充）；优先 EFF_CHARGE_LIMIT_SOC，旧后端回退 CFG_*。 */
    public static int resolveEffectiveStopSoc(Map<String, String> kv) {
        if (kv == null) {
            return 0;
        }
        int eff = parseStopSoc(kv.get("EFF_CHARGE_LIMIT_SOC"));
        if (eff > 0) {
            return eff;
        }
        if ("1".equals(kv.get("NIGHT_HOLD_ACTIVE"))) {
            int night = parseStopSoc(kv.get("CFG_NIGHT_HOLD_SOC"));
            if ("1".equals(kv.get("CFG_CHARGE_LIMIT_ENABLE"))) {
                int day = parseStopSoc(kv.get("CFG_CHARGE_LIMIT_SOC"));
                if (day <= 0) {
                    day = 85;
                }
                if (night <= 0 || day < night) {
                    night = day;
                }
            }
            return night;
        }
        if ("1".equals(kv.get("CFG_CHARGE_LIMIT_ENABLE"))) {
            int day = parseStopSoc(kv.get("CFG_CHARGE_LIMIT_SOC"));
            return day > 0 ? day : 85;
        }
        return 0;
    }

    /** 停充摘要：停充 X% / 夜间停充 X% / 夜间停充 X%(待命) / 停充未开。 */
    public static String formatIdleStopSummary(Map<String, String> kv) {
        int effSoc = resolveEffectiveStopSoc(kv);
        if (effSoc > 0) {
            if (isNightHoldSource(kv)) {
                return "夜间停充 " + effSoc + "%";
            }
            return "停充 " + effSoc + "%";
        }
        if (kv != null && "1".equals(kv.get("CFG_NIGHT_MODE_ENABLE"))) {
            int nightSoc = parseStopSoc(kv.get("CFG_NIGHT_HOLD_SOC"));
            if (nightSoc >= 70) {
                return "夜间停充 " + nightSoc + "%(待命)";
            }
        }
        return "停充未开";
    }

    /** 桌面小组件徽章：charge_limit 且来源为夜间暂缓停充时显示「夜间停充」。 */
    public static String phaseBadgeForKv(String phase, Map<String, String> kv) {
        if ("charge_limit".equals(phase) && kv != null && isNightHoldSource(kv)) {
            return "夜间停充";
        }
        return phaseBadge(phase);
    }

    /** 解析 webui status 的 KEY=VALUE 输出（首个键生效）。 */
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
            String k = line.substring(0, eq).trim();
            if (k.length() == 0 || k.indexOf(' ') >= 0 || k.indexOf('|') >= 0) {
                continue;
            }
            if (!m.containsKey(k)) {
                m.put(k, line.substring(eq + 1).trim());
            }
        }
        return m;
    }
}
