/* 梦华 Ace 5 Pro 工具箱 WebUI — strategy 模块：纯函数（无顶层 DOM 访问，供 overview/tuning/diag/selftest 复用） */

export var PROTO_PRESET_LABELS = {
  auto: "自动",
  ufcs: "仅 UFCS",
  pps: "仅 PPS",
  svooc: "仅 SuperVOOC"
};

export var APP_CHARGE_PROFILE_LABELS = {
  off: "未生效",
  default: "原样",
  gentle: "温和控温",
  cap: "亮屏限流",
  bypass: "优先旁路",
  bypass_low_soc: "优先旁路 · 电量不足",
  bypass_unavail: "优先旁路 · 不可用"
};

export var LZ4KDS_BLOCK_REASON_TEXT = {
  not_ksu: "未检测到 KernelSU 环境",
  ksu_late_load: "KernelSU 为 late-load 模式，不支持 preinit",
  bad_arch: "架构不是 arm64",
  bad_pagesize: "内核页大小不是 4K",
  kmi_mismatch: "内核不在 GKI 6.6-android15-8 4K 分支（需 ColorOS 15/16/17 官方内核）",
  vendor_zsmalloc_missing: "机内缺少原厂 oplus_bsp_zsmalloc.ko",
  export_crc_mismatch: "本机下游模块导出符号 CRC 与内置 KO 不匹配，已拒绝加载",
  ko_asset_missing: "模块包缺少 ZRAM KO 资产",
  metadata_low_space: "/metadata 剩余空间不足 10 MiB",
  conf_write_failed: "写入 preinit 配置失败",
  preinit_dir_failed: "创建 preinit 目录失败",
  ko_copy_failed: "拷贝 ZRAM KO 资产失败"
};

export function protoPresetLabel(v) {
  var k = String(v == null ? "" : v).trim();
  return PROTO_PRESET_LABELS[k] || PROTO_PRESET_LABELS.auto;
}

export function appChargeProfileLabel(v) {
  var k = String(v == null ? "" : v).trim();
  return APP_CHARGE_PROFILE_LABELS[k] || (k || "—");
}

/* HH:MM 严格校验：返回分钟数，非法返回 null */
export function parseHmStrict(s) {
  var m = /^([01]\d|2[0-3]):([0-5]\d)$/.exec(String(s == null ? "" : s).trim());
  if (!m) return null;
  return Number(m[1]) * 60 + Number(m[2]);
}

/* 夜间时段校验：允许跨午夜，拒绝非法格式与 start == end */
export function validateNightWindow(start, end) {
  var a = parseHmStrict(start);
  if (a === null) return { ok: false, error: "开始时间格式应为 HH:MM" };
  var b = parseHmStrict(end);
  if (b === null) return { ok: false, error: "结束时间格式应为 HH:MM" };
  if (a === b) return { ok: false, error: "开始时间与结束时间不能相同" };
  return { ok: true, error: "" };
}

export function formatMiB(bytes) {
  var n = Number(bytes);
  if (!isFinite(n) || n <= 0) return "—";
  return (n / 1048576).toFixed(1) + " MiB";
}

export function formatZramRatio(orig, compr) {
  var o = Number(orig);
  var c = Number(compr);
  if (!isFinite(o) || !isFinite(c) || o <= 0 || c <= 0) return "—";
  return (o / c).toFixed(2) + "x";
}

export function zramSelftestOk(codec, io) {
  var c = String(codec == null ? "" : codec).trim();
  var i = String(io == null ? "" : io).trim();
  return c === "0" && i === "0";
}

export function lz4kdsBlockReasonText(code) {
  var raw = String(code == null ? "" : code).trim();
  if (!raw) return "";
  if (raw.indexOf("external_conflict:") === 0) {
    return "外部独立模块 " + raw.slice("external_conflict:".length) + " 正在接管 ZRAM";
  }
  return LZ4KDS_BLOCK_REASON_TEXT[raw] || raw;
}

/* 内置 LZ4KDS 侧载状态：active / pending / disabled / unsupported */
export function zramLz4kdsState(d) {
  d = d || {};
  if (d.ZRAM_LZ4KDS_BUILTIN_SUPPORTED !== "1") {
    return {
      key: "unsupported",
      tone: "offline",
      label: "不支持",
      reason: lz4kdsBlockReasonText(d.ZRAM_LZ4KDS_BUILTIN_BLOCK_REASON)
    };
  }
  if (d.ZRAM_LZ4KDS_BUILTIN_ACTIVE === "1") {
    return { key: "active", tone: "ok", label: "已生效", reason: "" };
  }
  if (d.ZRAM_LZ4KDS_BUILTIN_ENABLED === "1") {
    return { key: "pending", tone: "warn", label: "待重启生效", reason: "" };
  }
  return { key: "disabled", tone: "offline", label: "已禁用", reason: "" };
}

/* 55W PPS 统一前端展示态（合并 DTBO 与内核路径，不区分底层实现方式） */
export function pps55wViewState(d) {
  d = d || {};
  var dtbo5a = d.DTBO_PPS_5A === "1";
  var unlockable = d.POLICY_PPS_55W_UNLOCKABLE === "1";
  var koFallback = d.KO_FALLBACK === "1";
  var canActivate = dtbo5a || (unlockable && !koFallback);
  var pps5aOn = d.CFG_PPS_5A_ENABLE !== "0";
  var koOn = d.CFG_PPS_55W_KO_ENABLE === "1";
  var enabled = pps5aOn && (dtbo5a || koOn);
  var ppsEff = Number(d.PPS_CAP_EFF);
  var activeNow = enabled && (
    d.PPS_55W_KO_ACTIVE === "1" ||
    (d.CHARGE_TYPE === "8" && isFinite(ppsEff) && ppsEff >= 4000)
  );
  if (!canActivate) {
    return {
      key: "unavailable",
      tone: "offline",
      canActivate: false,
      enabled: false,
      label: "暂不可用",
      sub: "不满足条件，自动回落 33W"
    };
  }
  if (!enabled) {
    return {
      key: "off",
      tone: "offline",
      canActivate: true,
      enabled: false,
      label: "未开启",
      sub: "可以激活 · 点击开启 55W"
    };
  }
  if (activeNow) {
    return {
      key: "active",
      tone: "ok",
      canActivate: true,
      enabled: true,
      label: "已激活",
      sub: "55W PPS 运行中"
    };
  }
  return {
    key: "ready",
    tone: "ok",
    canActivate: true,
    enabled: true,
    label: "可以激活",
    sub: "接入 5A PPS 自动触发"
  };
}

/* 总览页统一归因条：返回当前生效策略条目（无任何策略时返回空数组） */
export function buildReasonItems(d) {
  d = d || {};
  var out = [];
  if (d.TEMP_FULL_ONCE_ACTIVE === "1") {
    out.push({ key: "temp_full", tone: "ok", label: "本次临时充满 100%", detail: "拔线还原" });
  }
  var mode = String(d.CHARGE_LIMIT_ACT_MODE || "off");
  var limitSoc = Math.round(Number(d.CFG_CHARGE_LIMIT_SOC));
  if (!isFinite(limitSoc) || limitSoc <= 0) limitSoc = 85;
  if (mode === "suspend_mmi") {
    out.push({ key: "charge_limit", tone: "warn", label: "停充中", detail: "阈值 " + limitSoc + "%" });
  } else if (mode === "plc_passthrough") {
    out.push({ key: "charge_limit", tone: "info", label: "PLC 旁路让渡", detail: "阈值 " + limitSoc + "%" });
  }
  if (d.NIGHT_MODE_ACTIVE === "1") {
    var th = Number(d.NIGHT_EFF_THERMAL_TARGET);
    if (!isFinite(th) || th <= 0) th = 380;
    var cap = Number(d.NIGHT_EFF_CAP_MAX);
    if (!isFinite(cap) || cap < 0) cap = 0;
    out.push({
      key: "night",
      tone: "info",
      label: "夜间慢充",
      detail: "温控目标 " + (th / 10).toFixed(1) + "°C · " + (cap > 0 ? ("限流 " + Math.round(cap) + " mA") : "不限流")
    });
  }
  if (d.APP_CHARGE_ACTIVE === "1") {
    var pkg = String(d.APP_CHARGE_FG_PKG || "").trim();
    var prof = appChargeProfileLabel(d.APP_CHARGE_PROFILE);
    out.push({
      key: "app",
      tone: "info",
      label: "前台联动",
      detail: (pkg || "未知应用") + " · " + prof
    });
  }
  var preset = String(d.PROTO_PRESET_ACTIVE || "auto");
  if (preset !== "auto") {
    out.push({ key: "proto", tone: "warn", label: protoPresetLabel(preset), detail: "拔线还原" });
  }
  return out;
}

export function rectsIntersect(a, b, pad) {
  if (!a || !b) return false;
  var p = Number(pad) || 0;
  return a.left - p < b.right && a.right + p > b.left &&
    a.top - p < b.bottom && a.bottom + p > b.top;
}
