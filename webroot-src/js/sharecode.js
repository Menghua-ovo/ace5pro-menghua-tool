/* 梦华 Ace 5 Pro 工具箱 WebUI —— sharecode 模块
 * 配置分享码（MHT1:<代号直读真值，差量导出>）的白名单、编解码与严格校验。
 * 白名单与取值范围逐项对齐 lib/menhua_ace5pro_common.sh:conf_validate_vars；
 * 默认值逐项对齐 conf_set_defaults；严禁包含路径/命令/设备状态/高压保护阈值与电量计截止电压字段。
 */
export var SHARE_PREFIX = "MHT1:";
export var SHARE_MAX_LEN = 1024;

/* 允许导出/导入的安全调参字段（键名必须与 conf 完全一致；code 为分享码唯一代号） */
export var SHARE_FIELD_RULES = {
  THERMAL_TARGET:        { code: "T",  kind: "int",  min: 300,   max: 500,   label: "目标平衡温度", unit: "°C", scale: 10 },
  DERATE_FLOOR_MA:       { code: "DF", kind: "int",  min: 300,   max: 2000,  label: "温控最低电流", unit: "mA" },
  ENGAGE_MAX_TEMP:       { code: "TX", kind: "int",  min: 350,   max: 495,   label: "高温退回阈值", unit: "°C", scale: 10 },
  ENGAGE_RESUME_TEMP:    { code: "TR", kind: "int",  min: 300,   max: 494,   label: "高温恢复阈值", unit: "°C", scale: 10 },
  UFCS_CAP_MAX:          { code: "C",  kind: "int",  min: 500,   max: 13700, label: "UFCS 电流封顶", unit: "mA" },
  PPS_CAP_MAX:           { code: "P",  kind: "int",  min: 500,   max: 6000,  label: "PPS 电流封顶", unit: "mA" },
  SVOOC_CAP_MAX:         { code: "SV", kind: "int",  min: 500,   max: 12700, label: "SVOOC 电流封顶", unit: "mA" },
  SOC_CV_ONLY:           { code: "SC", kind: "int",  min: 0,     max: 100,   label: "CV_ONLY SOC 门限", unit: "%" },
  VBAT_CV_ONLY:          { code: "VC", kind: "int",  min: 4000,  max: 4600,  label: "CV_ONLY 电压门限", unit: "mV" },
  MAX_REENGAGE:          { code: "MR", kind: "int",  min: 0,     max: 10,    label: "重接管次数" },
  KP:                    { code: "KP", kind: "int",  min: 0,     max: 100,   label: "比例增益 KP" },
  KI:                    { code: "KI", kind: "int",  min: 0,     max: 100,   label: "积分增益 KI" },
  KD:                    { code: "KD", kind: "int",  min: 0,     max: 100,   label: "微分增益 KD" },
  TERM_CURR:             { code: "TI", kind: "int",  min: 100,   max: 3000,  label: "截止电流", unit: "mA" },
  TERM_SOC:              { code: "TS", kind: "int",  min: 90,    max: 100,   label: "截止 SOC", unit: "%" },
  TERM_COUNT:            { code: "TN", kind: "int",  min: 1,     max: 10,    label: "连续确认次数" },
  FULL_HOOK_MAX_TEMP:    { code: "FT", kind: "int",  min: 300,   max: 495,   label: "满充票温度阀", unit: "°C", scale: 10 },
  LADDER_MV_MARGIN:      { code: "LV", kind: "int",  min: 0,     max: 40,    label: "阶梯抬压余量", unit: "mV" },
  RAMP_COARSE_MA:        { code: "RC", kind: "int",  min: 0,     max: 2000,  label: "粗调步长", unit: "mA" },
  RAMP_COARSE_BELOW_PCT: { code: "RP", kind: "int",  min: 0,     max: 100,   label: "粗调启用阈值", unit: "%cap" },
  GAUGE_RATE:            { code: "GR", kind: "int",  min: 100,   max: 1000,  label: "电量计刷新", unit: "ms" },
  VOTABLE_DIV:           { code: "VD", kind: "int",  min: 1,     max: 10,    label: "Votable 写入分频" },
  UFCS_ENABLE:           { code: "U",  kind: "bool", label: "UFCS 协议" },
  VOOC_ENABLE:           { code: "V",  kind: "bool", label: "SVOOC/VOOC 协议" },
  PPS_ENABLE:            { code: "PP", kind: "bool", label: "PPS 协议" },
  PPS_5A_ENABLE:         { code: "PA", kind: "bool", label: "5A PPS 策略" },
  FULL_HOOK_ENABLE:      { code: "FH", kind: "bool", label: "满充票拦截" },
  LADDER_HOOK_ENABLE:    { code: "LH", kind: "bool", label: "阶梯末档改写" },
  TOUCH_ENABLE:          { code: "TC", kind: "bool", label: "触控优化" },
  TOUCH_AUTO_SWITCH:     { code: "TA", kind: "bool", label: "按应用切换采样率" },
  BRIGHT_SCREEN_CAP_ENABLE: { code: "B", kind: "bool", label: "突破亮屏限流" },
  BRIGHT_SCREEN_CAP_MAX: { code: "BM", kind: "int",  min: 500,   max: 13700, label: "亮屏上限", unit: "mA" },
  SCREEN_OFF_CAP_MAX:    { code: "BO", kind: "int",  min: 500,   max: 13700, label: "息屏上限", unit: "mA" },
  TOUCH_RATE:            { code: "TH", kind: "int",  min: 60,    max: 1000,  label: "触控采样率", unit: "Hz" },
  TOUCH_RATE_GLOBAL:     { code: "TG", kind: "int",  min: 60,    max: 1000,  label: "全局触控档位", unit: "Hz" },
  MEDIA_VOLUME_STEPS:    { code: "MV", kind: "media", label: "媒体音量总阶数" },
  ZRAM_ENABLE:           { code: "Z",  kind: "bool", label: "ZRAM" },
  ZRAM_ALGO:             { code: "ZA", kind: "algo", label: "ZRAM 压缩算法" },
  ZRAM_SIZE_MB:          { code: "ZS", kind: "int",  min: 512,   max: 32768, label: "ZRAM 容量", unit: "MB" },
  LOW_BATT_HOLD_ENABLE:  { code: "LB", kind: "bool", label: "防超级省电" },
  LOW_BATT_HOLD_MODE:    { code: "LM", kind: "enum", values: ["native", "dumpsys"], label: "防超级省电方式" }
};

/* 固定导出顺序（高频充电项在前，专家项在后），保证确定性输出 */
export var SHARE_ORDER = [
  "THERMAL_TARGET", "DERATE_FLOOR_MA", "ENGAGE_MAX_TEMP", "ENGAGE_RESUME_TEMP",
  "UFCS_CAP_MAX", "PPS_CAP_MAX", "SVOOC_CAP_MAX", "RAMP_COARSE_MA", "RAMP_COARSE_BELOW_PCT",
  "BRIGHT_SCREEN_CAP_ENABLE", "BRIGHT_SCREEN_CAP_MAX", "SCREEN_OFF_CAP_MAX",
  "UFCS_ENABLE", "VOOC_ENABLE", "PPS_ENABLE", "PPS_5A_ENABLE", "FULL_HOOK_ENABLE", "LADDER_HOOK_ENABLE",
  "TOUCH_ENABLE", "TOUCH_AUTO_SWITCH", "TOUCH_RATE", "TOUCH_RATE_GLOBAL", "MEDIA_VOLUME_STEPS",
  "ZRAM_ENABLE", "ZRAM_SIZE_MB", "ZRAM_ALGO", "LOW_BATT_HOLD_ENABLE", "LOW_BATT_HOLD_MODE",
  "SOC_CV_ONLY", "VBAT_CV_ONLY", "MAX_REENGAGE", "KP", "KI", "KD", "TERM_CURR", "TERM_SOC", "TERM_COUNT",
  "FULL_HOOK_MAX_TEMP", "LADDER_MV_MARGIN", "GAUGE_RATE", "VOTABLE_DIV"
];

/* 后端 conf_set_defaults 的真实默认值（用于差量导出，逐项一致）
 * 注：TOUCH_RATE_GLOBAL 后端默认留空（回落 TOUCH_RATE），故此处同样为空串。 */
export var SHARE_DEFAULTS = {
  THERMAL_TARGET: 500,
  DERATE_FLOOR_MA: 910,
  ENGAGE_MAX_TEMP: 495,
  ENGAGE_RESUME_TEMP: 480,
  UFCS_CAP_MAX: 13700,
  PPS_CAP_MAX: 5000,
  SVOOC_CAP_MAX: 9100,
  RAMP_COARSE_MA: 500,
  RAMP_COARSE_BELOW_PCT: 85,
  BRIGHT_SCREEN_CAP_ENABLE: 1,
  BRIGHT_SCREEN_CAP_MAX: 8000,
  SCREEN_OFF_CAP_MAX: 13700,
  UFCS_ENABLE: 1,
  VOOC_ENABLE: 1,
  PPS_ENABLE: 1,
  PPS_5A_ENABLE: 1,
  FULL_HOOK_ENABLE: 1,
  LADDER_HOOK_ENABLE: 1,
  TOUCH_ENABLE: 1,
  TOUCH_AUTO_SWITCH: 0,
  TOUCH_RATE: 360,
  TOUCH_RATE_GLOBAL: "",
  MEDIA_VOLUME_STEPS: 30,
  ZRAM_ENABLE: 0,
  ZRAM_SIZE_MB: 16384,
  ZRAM_ALGO: "zstd",
  LOW_BATT_HOLD_ENABLE: 0,
  LOW_BATT_HOLD_MODE: "native",
  SOC_CV_ONLY: 85,
  VBAT_CV_ONLY: 4560,
  MAX_REENGAGE: 3,
  KP: 2,
  KI: 1,
  KD: 6,
  TERM_CURR: 1100,
  TERM_SOC: 100,
  TERM_COUNT: 3,
  FULL_HOOK_MAX_TEMP: 495,
  LADDER_MV_MARGIN: 15,
  GAUGE_RATE: 1000,
  VOTABLE_DIV: 1
};

/* 明确禁止导出/导入的高危或设备专属字段（即使出现在分享码里也只会被忽略） */
export var SHARE_RESTRICTED_FIELDS = {
  CHARGE_ENABLE: 1,
  GAUGE_TERM_VOLTAGE: 1,
  SHUTDOWN_TERM_ENABLE: 1,
  GAUGE_SHUTDOWN_VOLTAGE: 1,
  SHUTDOWN_ENABLE: 1,
  SHUTDOWN_VOLTAGE: 1,
  SETPOINT: 1,
  PPS_SETPOINT: 1,
  FV_TARGET: 1,
  WARN_ZONE: 1,
  STOP_ZONE: 1,
  VOLT_MAX: 1,
  HARD_RED: 1,
  FAILSAFE: 1,
  FAILSAFE_HOLD_TICKS: 1,
  FAILSAFE_RECOVER_MV: 1,
  SHELL_TEMP_INJECT: 1,
  SHELL_TEMP_INJECT_VAL: 1,
  BYPASS_FORCE_BUCK: 1,
  TIMER_RESET_ENABLE: 1,
  TIMER_RESET_INTERVAL: 1,
  TIMER_RESET_SOC: 1,
  TIMER_RESET_MAX: 1,
  TIMER_RESET_PULSE_MS: 1,
  TIMER_RESET_VBAT_MARGIN: 1,
  /* V3.0.1 1D：实验/设备强相关开关禁止随分享码传播 */
  PPS_55W_KO_ENABLE: 1,
  PPS_55W_UNLOCK: 1,
  DISPLAY_OC_RESTORE_ENABLE: 1,
  DISPLAY_OC_TARGET_HZ: 1,
  DISPLAY_OC_STEP_HZ: 1,
  DISPLAY_OC_TRIGGER: 1,
  DISPLAY_OC_DELAY_MS: 1,
  DISPLAY_OC_STEP_GAP_MS: 1,
  /* V3.1.0 2E-2：电源策略/调度/前台联动受限，禁止随分享码传播 */
  CHARGE_LIMIT_ENABLE: 1,
  CHARGE_LIMIT_SOC: 1,
  CHARGE_LIMIT_HYST: 1,
  CHARGE_LIMIT_MODE: 1,
  NIGHT_MODE_ENABLE: 1,
  NIGHT_START_HM: 1,
  NIGHT_END_HM: 1,
  NIGHT_THERMAL_TARGET: 1,
  NIGHT_CAP_MAX: 1,
  APP_CHARGE_ENABLE: 1,
  APP_CHARGE_GENTLE_THERMAL: 1,
  APP_CHARGE_CAP_MA: 1,
  APP_CHARGE_BYPASS_MIN_SOC: 1
};

/* V3.0 阶段 E2：V2.4.2 旧全名键兼容别名（旧全名键归一化到 UFCS_CAP_MAX）。 */
export var SHARE_KEY_ALIASES = {
  CAP_MAX: "UFCS_CAP_MAX"
};

function normalizeShareKey(key) {
  var k = String(key == null ? "" : key);
  return Object.prototype.hasOwnProperty.call(SHARE_KEY_ALIASES, k) ? SHARE_KEY_ALIASES[k] : k;
}

/* 代号 → 字段名 反查表（构建期一次性生成） */
var SHARE_CODE_TO_KEY = (function () {
  var m = {};
  var ks = Object.keys(SHARE_FIELD_RULES);
  for (var i = 0; i < ks.length; i++) m[SHARE_FIELD_RULES[ks[i]].code] = ks[i];
  return m;
})();

export function isShareKey(key) {
  var k = normalizeShareKey(key);
  return typeof key === "string" && Object.prototype.hasOwnProperty.call(SHARE_FIELD_RULES, k);
}

/* 0.1 精度温度边界格式化：纯整数拆分，无浮点误差（如 300 -> 30.0） */
function formatScaledBound(v) {
  var n = Number(v);
  var ip = Math.floor(n / 10);
  var dec = n - ip * 10;
  return ip + "." + dec;
}

export function shareKeyByCode(code) {
  return (typeof code === "string" && Object.prototype.hasOwnProperty.call(SHARE_CODE_TO_KEY, code))
    ? SHARE_CODE_TO_KEY[code] : "";
}

/* 校验单个字段值：严格类型 + 合法区间，返回 { ok, value, error } */
export function validateShareValue(key, value) {
  key = normalizeShareKey(key);
  if (!isShareKey(key)) return { ok: false, error: "字段不在白名单" };
  var rule = SHARE_FIELD_RULES[key];
  if (rule.kind === "bool") {
    if (value !== 0 && value !== 1) return { ok: false, error: "需为 0 或 1" };
    return { ok: true, value: value };
  }
  if (rule.kind === "int" || rule.kind === "media") {
    if (typeof value !== "number" || !isFinite(value) || Math.floor(value) !== value) {
      return { ok: false, error: "需为整数" };
    }
    if (rule.kind === "media") {
      if (!(value === 0 || (value >= 5 && value <= 100))) {
        return { ok: false, error: "需为 0 或 5–100" };
      }
    } else if (value < rule.min || value > rule.max) {
      var rangeText = rule.scale === 10
        ? formatScaledBound(rule.min) + "–" + formatScaledBound(rule.max) + (rule.unit || "")
        : rule.min + "–" + rule.max;
      return { ok: false, error: "超出范围 " + rangeText };
    }
    return { ok: true, value: value };
  }
  if (rule.kind === "enum") {
    if (typeof value !== "string" || rule.values.indexOf(value) < 0) {
      return { ok: false, error: "需为 " + rule.values.join(" / ") };
    }
    return { ok: true, value: value };
  }
  if (rule.kind === "algo") {
    if (typeof value !== "string" || !/^[A-Za-z0-9_-]{1,24}$/.test(value)) {
      return { ok: false, error: "仅允许字母/数字/_/-，最长 24" };
    }
    return { ok: true, value: value };
  }
  return { ok: false, error: "未知字段类型" };
}

function normalizeCurrent(key, raw) {
  var rule = SHARE_FIELD_RULES[key];
  if (!rule) return undefined;
  if (raw === undefined || raw === null || raw === "") return undefined;
  if (rule.kind === "bool" || rule.kind === "int" || rule.kind === "media") {
    var n = Number(raw);
    return isFinite(n) ? n : undefined;
  }
  return String(raw);
}

/* 从状态（CFG_* 字段）收集可导出的白名单值；非法/缺失值直接跳过 */
export function collectShareValues(cfg) {
  var out = {};
  var keys = Object.keys(SHARE_FIELD_RULES);
  for (var i = 0; i < keys.length; i++) {
    var key = keys[i];
    if (!cfg) continue;
    var raw = cfg["CFG_" + key];
    if ((raw === undefined || raw === null || raw === "") && key === "UFCS_CAP_MAX") {
      raw = cfg.CFG_CAP_MAX;
    }
    if (raw === undefined || raw === null || raw === "") continue;
    var rule = SHARE_FIELD_RULES[key];
    var v;
    if (rule.kind === "bool" || rule.kind === "int" || rule.kind === "media") v = Number(raw);
    else v = String(raw);
    var r = validateShareValue(key, v);
    if (r.ok) out[key] = r.value;
  }
  return out;
}

/* 单字段编码：布尔/枚举/算法/整数/0.1 精度温度（整数拆分，无浮点误差） */
function encodeFieldValue(key, value) {
  var rule = SHARE_FIELD_RULES[key];
  if (!rule) return "";
  if (rule.kind === "bool") return rule.code + (value ? "1" : "0");
  if (rule.kind === "enum") return rule.code + (value === "dumpsys" ? "2" : "1");
  if (rule.kind === "algo") return rule.code + "=" + value;
  var n = Number(value);
  if (rule.scale === 10) {
    var ip = Math.floor(n / 10);
    var dec = n - ip * 10;
    return rule.code + ip + (dec ? "." + dec : "");
  }
  return rule.code + String(n);
}

/* 收集本次实际导出的字段：仅与 SHARE_DEFAULTS 不同的项；全默认时兜底 4 项 */
function collectEncodedEntries(values) {
  var src = values || {};
  var entries = [];
  var i, k, r;
  for (i = 0; i < SHARE_ORDER.length; i++) {
    k = SHARE_ORDER[i];
    if (!Object.prototype.hasOwnProperty.call(src, k)) continue;
    r = validateShareValue(k, src[k]);
    if (!r.ok) continue;
    if (r.value === SHARE_DEFAULTS[k]) continue;
    entries.push({ key: k, value: r.value });
  }
  if (!entries.length) {
    var fb = ["THERMAL_TARGET", "UFCS_CAP_MAX", "PPS_CAP_MAX", "BRIGHT_SCREEN_CAP_ENABLE"];
    for (i = 0; i < fb.length; i++) {
      k = fb[i];
      var v = Object.prototype.hasOwnProperty.call(src, k) ? src[k] : SHARE_DEFAULTS[k];
      r = validateShareValue(k, v);
      entries.push({ key: k, value: r.ok ? r.value : SHARE_DEFAULTS[k] });
    }
  }
  return entries;
}

/* 编码：差量导出，固定顺序，逗号分隔；总长度受 SHARE_MAX_LEN 约束 */
export function encodeShareValues(values) {
  var entries = collectEncodedEntries(values);
  var parts = [];
  for (var i = 0; i < entries.length; i++) {
    parts.push(encodeFieldValue(entries[i].key, entries[i].value));
  }
  return SHARE_PREFIX + parts.join(",");
}

/* 导出摘要：供导出弹层展示「中文名(代号) = 值」与项数 */
export function summarizeShareValues(values) {
  var entries = collectEncodedEntries(values);
  var out = [];
  for (var i = 0; i < entries.length; i++) {
    var k = entries[i].key;
    var rule = SHARE_FIELD_RULES[k];
    out.push({
      key: k,
      code: rule.code,
      label: rule.label,
      value: entries[i].value,
      text: formatShareValue(k, entries[i].value)
    });
  }
  return out;
}

function effValue(cfg, values, key) {
  if (Object.prototype.hasOwnProperty.call(values, key)) return Number(values[key]);
  if (!cfg) return undefined;
  var raw = cfg["CFG_" + key];
  if (raw === undefined || raw === null || raw === "") return undefined;
  var n = Number(raw);
  return isFinite(n) ? n : undefined;
}

/* 跨键约束：与 conf_validate_vars 保持一致（导入值优先，其余回落到当前配置） */
function validateCrossKeys(cfg, values) {
  var u = effValue(cfg, values, "UFCS_ENABLE");
  var v = effValue(cfg, values, "VOOC_ENABLE");
  var p = effValue(cfg, values, "PPS_ENABLE");
  if (u === 0 && v === 0 && p === 0) return "UFCS / VOOC / PPS 不能同时关闭";
  var mx = effValue(cfg, values, "ENGAGE_MAX_TEMP");
  var rs = effValue(cfg, values, "ENGAGE_RESUME_TEMP");
  if (mx !== undefined && rs !== undefined && rs >= mx) return "恢复阈值必须小于高温退回阈值";
  var lad = effValue(cfg, values, "LADDER_HOOK_ENABLE");
  var pps = effValue(cfg, values, "PPS_SETPOINT");
  if (lad === 0 && pps !== undefined && pps > 4490) return "阶梯钩子关闭时 PPS_SETPOINT 需 ≤4490mV";
  return "";
}

function shareFieldError(key, msg) {
  var rule = SHARE_FIELD_RULES[key];
  return (rule ? rule.label + " (" + rule.code + ")" : key) + "：" + msg;
}

/* 解析数值型片段：温度（scale:10）严格 2 位整数或 1 位小数，纯整数拆分 */
function parseShareNumber(key, raw) {
  var rule = SHARE_FIELD_RULES[key];
  if (rule.scale === 10) {
    if (!/^\d{2}(?:\.\d)?$/.test(raw)) {
      return { ok: false, error: shareFieldError(key, "温度需为 2 位整数或 1 位小数（如 45 / 45.5）") };
    }
    var dot = raw.indexOf(".");
    var ip = parseInt(dot >= 0 ? raw.slice(0, dot) : raw, 10);
    var dec = dot >= 0 ? parseInt(raw.slice(dot + 1), 10) : 0;
    var val = ip * 10 + dec;
    var vr = validateShareValue(key, val);
    if (!vr.ok) return { ok: false, error: shareFieldError(key, vr.error) };
    return { ok: true, value: val };
  }
  if (!/^\d+$/.test(raw)) return { ok: false, error: shareFieldError(key, "需为整数") };
  var n = parseInt(raw, 10);
  var r = validateShareValue(key, n);
  if (!r.ok) return { ok: false, error: shareFieldError(key, r.error) };
  return { ok: true, value: n };
}

/* 解析代号值：布尔 0/1、枚举 1/2、算法字母串、整数/温度 */
function decodeCodeValue(key, raw) {
  var rule = SHARE_FIELD_RULES[key];
  if (rule.kind === "bool") {
    if (raw !== "0" && raw !== "1") return { ok: false, error: shareFieldError(key, "需为 0 或 1") };
    return { ok: true, value: raw === "1" ? 1 : 0 };
  }
  if (rule.kind === "enum") {
    if (raw === "1") return { ok: true, value: "native" };
    if (raw === "2") return { ok: true, value: "dumpsys" };
    return { ok: false, error: shareFieldError(key, "仅支持 1=原生策略 / 2=电量伪装") };
  }
  if (rule.kind === "algo") {
    var ar = validateShareValue(key, raw);
    if (!ar.ok) return { ok: false, error: shareFieldError(key, ar.error) };
    return { ok: true, value: raw };
  }
  return parseShareNumber(key, raw);
}

/* 解析单个片段：代号 / 受限全名 / 未知键 / 非法片段 */
function parseSegment(seg) {
  var m = /^([A-Z]{1,3})=?([A-Za-z0-9_.-]+)$/.exec(seg);
  if (m) {
    var ck = shareKeyByCode(m[1]);
    if (ck) {
      var dr = decodeCodeValue(ck, m[2]);
      if (!dr.ok) return { kind: "error", error: dr.error };
      return { kind: "value", key: ck, value: dr.value };
    }
  }
  m = /^([A-Z][A-Z0-9_]*)=([A-Za-z0-9_.-]+)$/.exec(seg);
  if (m) {
    var fk = normalizeShareKey(m[1]);
    if (isShareKey(fk)) {
      var fr = decodeCodeValue(fk, m[2]);
      if (!fr.ok) return { kind: "error", error: fr.error };
      return { kind: "value", key: fk, value: fr.value };
    }
    if (Object.prototype.hasOwnProperty.call(SHARE_RESTRICTED_FIELDS, fk)) {
      return { kind: "ignored", key: fk, reason: "受限字段，已忽略" };
    }
    return { kind: "ignored", key: fk, reason: "未知字段，已忽略" };
  }
  if (/^[A-Z]{1,3}[A-Za-z0-9_-]*$/.test(seg)) {
    return { kind: "ignored", key: seg, reason: "未知字段，已忽略" };
  }
  return { kind: "error", error: "分享码片段无效：" + seg };
}

/* 解析分享码：前缀/长度/字符集/片段/重复/白名单/类型/范围/跨键，任何一步失败都不产生可写入 pairs */
export function parseShareCode(text, cfg) {
  var s = String(text == null ? "" : text).trim();
  if (!s) return { ok: false, error: "请粘贴配置分享码" };
  if (s.length > SHARE_MAX_LEN) return { ok: false, error: "分享码过长（上限 " + SHARE_MAX_LEN + " 字符）" };
  if (s.indexOf(SHARE_PREFIX) !== 0) return { ok: false, error: "分享码前缀无效（需以 " + SHARE_PREFIX + " 开头）" };
  var body = s.slice(SHARE_PREFIX.length);
  if (!body) return { ok: false, error: "分享码内容为空" };
  if (/[\s;`$|&<>()'"\\]/.test(body)) return { ok: false, error: "分享码包含空格或非法字符" };
  if (!/^[A-Za-z0-9_,.=-]+$/.test(body)) return { ok: false, error: "分享码包含非法字符" };
  var segs = body.split(",");
  var values = {};
  var ignored = [];
  var ignoredSeen = {};
  var seen = {};
  for (var i = 0; i < segs.length; i++) {
    var seg = segs[i];
    if (!seg) return { ok: false, error: "分享码包含空片段" };
    var pr = parseSegment(seg);
    if (pr.kind === "error") return { ok: false, error: pr.error };
    if (pr.kind === "ignored") {
      if (!Object.prototype.hasOwnProperty.call(ignoredSeen, pr.key)) {
        ignoredSeen[pr.key] = 1;
        ignored.push({ key: pr.key, reason: pr.reason });
      }
      continue;
    }
    if (Object.prototype.hasOwnProperty.call(seen, pr.key)) {
      return { ok: false, error: "重复字段：" + shareFieldError(pr.key, "已出现多次") };
    }
    seen[pr.key] = 1;
    values[pr.key] = pr.value;
  }
  if (!Object.keys(values).length) return { ok: false, error: "分享码不包含可导入的白名单字段" };
  var crossErr = validateCrossKeys(cfg, values);
  if (crossErr) return { ok: false, error: crossErr };
  var changes = [];
  var vkeys = Object.keys(values).sort();
  for (var j = 0; j < vkeys.length; j++) {
    var key = vkeys[j];
    var cur = cfg ? cfg["CFG_" + key] : undefined;
    var curNorm = normalizeCurrent(key, cur);
    if (curNorm !== values[key]) {
      changes.push({ key: key, from: curNorm, to: values[key] });
    }
  }
  var pairs = [];
  for (var n = 0; n < changes.length; n++) {
    pairs.push(changes[n].key + "=" + changes[n].to);
  }
  return { ok: true, values: values, changes: changes, ignored: ignored, pairs: pairs };
}

export function formatShareValue(key, value) {
  var rule = SHARE_FIELD_RULES[key];
  if (!rule) return String(value);
  if (rule.kind === "bool") return value ? "开" : "关";
  if (rule.kind === "enum") {
    if (value === "native") return "原生策略";
    if (value === "dumpsys") return "电量伪装";
    return String(value);
  }
  if (value === undefined || value === null || value === "") return "—";
  if (rule.scale === 10) {
    var n = Number(value);
    var ip = Math.floor(n / 10);
    var dec = n - ip * 10;
    return ip + (dec ? "." + dec : ".0") + (rule.unit || "");
  }
  return String(value) + (rule.unit || "");
}
