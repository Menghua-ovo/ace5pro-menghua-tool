/* 梦华 Ace 5 Pro 工具箱 WebUI —— sharecode 模块
 * 配置分享码（MHT1:<base64url(compact-json)>）的白名单、编解码与严格校验。
 * 白名单与取值范围逐项对齐 lib/menhua_ace5pro_common.sh:conf_validate_vars；
 * 严禁包含路径/命令/设备状态/高压保护阈值与电量计截止电压字段。
 */
export var SHARE_PREFIX = "MHT1:";
export var SHARE_MAX_LEN = 4096;

/* 允许导出/导入的安全调参字段（键名必须与 conf 完全一致） */
export var SHARE_FIELD_RULES = {
  THERMAL_TARGET:        { kind: "int",  min: 300,   max: 500,   label: "目标平衡温度", unit: "°C", scale: 10 },
  DERATE_FLOOR_MA:       { kind: "int",  min: 300,   max: 2000,  label: "温控最低电流", unit: "mA" },
  ENGAGE_MAX_TEMP:       { kind: "int",  min: 350,   max: 500,   label: "高温退回阈值", unit: "°C", scale: 10 },
  ENGAGE_RESUME_TEMP:    { kind: "int",  min: 300,   max: 499,   label: "高温恢复阈值", unit: "°C", scale: 10 },
  CAP_MAX:               { kind: "int",  min: 500,   max: 13700, label: "全局封顶", unit: "mA" },
  PPS_CAP_MAX:           { kind: "int",  min: 500,   max: 5000,  label: "PPS 电流封顶", unit: "mA" },
  SOC_CV_ONLY:           { kind: "int",  min: 0,     max: 100,   label: "CV_ONLY SOC 门限", unit: "%" },
  VBAT_CV_ONLY:          { kind: "int",  min: 4000,  max: 4600,  label: "CV_ONLY 电压门限", unit: "mV" },
  MAX_REENGAGE:          { kind: "int",  min: 0,     max: 10,    label: "重接管次数" },
  KP:                    { kind: "int",  min: 0,     max: 100,   label: "比例增益 KP" },
  KI:                    { kind: "int",  min: 0,     max: 100,   label: "积分增益 KI" },
  KD:                    { kind: "int",  min: 0,     max: 100,   label: "微分增益 KD" },
  TERM_CURR:             { kind: "int",  min: 100,   max: 3000,  label: "截止电流", unit: "mA" },
  TERM_SOC:              { kind: "int",  min: 90,    max: 100,   label: "截止 SOC", unit: "%" },
  TERM_COUNT:            { kind: "int",  min: 1,     max: 10,    label: "连续确认次数" },
  FULL_HOOK_MAX_TEMP:    { kind: "int",  min: 300,   max: 500,   label: "满充票温度阀", unit: "°C", scale: 10 },
  LADDER_MV_MARGIN:      { kind: "int",  min: 0,     max: 40,    label: "阶梯抬压余量", unit: "mV" },
  RAMP_COARSE_MA:        { kind: "int",  min: 0,     max: 2000,  label: "粗调步长", unit: "mA" },
  RAMP_COARSE_BELOW_PCT: { kind: "int",  min: 0,     max: 100,   label: "粗调启用阈值", unit: "%cap" },
  GAUGE_RATE:            { kind: "int",  min: 100,   max: 1000,  label: "电量计刷新", unit: "ms" },
  VOTABLE_DIV:           { kind: "int",  min: 1,     max: 10,    label: "Votable 写入分频" },
  UFCS_ENABLE:           { kind: "bool", label: "UFCS 协议" },
  VOOC_ENABLE:           { kind: "bool", label: "SVOOC/VOOC 协议" },
  PPS_ENABLE:            { kind: "bool", label: "PPS 协议" },
  PPS_5A_ENABLE:         { kind: "bool", label: "5A PPS 策略" },
  FULL_HOOK_ENABLE:      { kind: "bool", label: "满充票拦截" },
  LADDER_HOOK_ENABLE:    { kind: "bool", label: "阶梯末档改写" },
  TOUCH_ENABLE:          { kind: "bool", label: "触控优化" },
  TOUCH_AUTO_SWITCH:     { kind: "bool", label: "按应用切换采样率" },
  BRIGHT_SCREEN_CAP_ENABLE: { kind: "bool", label: "突破亮屏限流" },
  BRIGHT_SCREEN_CAP_MAX: { kind: "int",  min: 500,   max: 13700, label: "亮屏上限", unit: "mA" },
  SCREEN_OFF_CAP_MAX:    { kind: "int",  min: 500,   max: 13700, label: "息屏上限", unit: "mA" },
  TOUCH_RATE:            { kind: "int",  min: 60,    max: 1000,  label: "触控采样率", unit: "Hz" },
  TOUCH_RATE_GLOBAL:     { kind: "int",  min: 60,    max: 1000,  label: "全局触控档位", unit: "Hz" },
  MEDIA_VOLUME_STEPS:    { kind: "media", label: "媒体音量总阶数" },
  ZRAM_ENABLE:           { kind: "bool", label: "ZRAM" },
  ZRAM_ALGO:             { kind: "algo", label: "ZRAM 压缩算法" },
  ZRAM_SIZE_MB:          { kind: "int",  min: 256,   max: 32768, label: "ZRAM 容量", unit: "MB" },
  LOW_BATT_HOLD_ENABLE:  { kind: "bool", label: "防超级省电" },
  LOW_BATT_HOLD_MODE:    { kind: "enum", values: ["native", "dumpsys"], label: "防超级省电方式" }
};

/* 明确禁止导出/导入的高危或设备专属字段（即使出现在分享码里也只会被忽略） */
export var SHARE_RESTRICTED_FIELDS = {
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
  TIMER_RESET_VBAT_MARGIN: 1
};

export function isShareKey(key) {
  return typeof key === "string" && Object.prototype.hasOwnProperty.call(SHARE_FIELD_RULES, key);
}

/* 校验单个字段值：严格类型 + 合法区间，返回 { ok, value, error } */
export function validateShareValue(key, value) {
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
      return { ok: false, error: "超出范围 " + rule.min + "–" + rule.max };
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

function base64UrlEncode(text) {
  var bin = btoa(text);
  return bin.replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function base64UrlDecode(body) {
  var b = body.replace(/-/g, "+").replace(/_/g, "/");
  while (b.length % 4) b += "=";
  return atob(b);
}

/* 编码：键名排序保证确定性输出 */
export function encodeShareValues(values) {
  var keys = Object.keys(values || {}).sort();
  var obj = {};
  for (var i = 0; i < keys.length; i++) {
    if (!isShareKey(keys[i])) continue;
    var r = validateShareValue(keys[i], values[keys[i]]);
    if (r.ok) obj[keys[i]] = r.value;
  }
  return SHARE_PREFIX + base64UrlEncode(JSON.stringify(obj));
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

/* 解析分享码：前缀/长度/字符集/JSON/白名单/类型/范围/跨键，任何一步失败都不产生可写入 pairs */
export function parseShareCode(text, cfg) {
  var s = String(text == null ? "" : text).trim();
  if (!s) return { ok: false, error: "请粘贴配置分享码" };
  if (s.length > SHARE_MAX_LEN) return { ok: false, error: "分享码过长（上限 " + SHARE_MAX_LEN + " 字符）" };
  if (s.indexOf(SHARE_PREFIX) !== 0) return { ok: false, error: "分享码前缀无效（需以 " + SHARE_PREFIX + " 开头）" };
  var body = s.slice(SHARE_PREFIX.length);
  if (!body || !/^[A-Za-z0-9_-]+$/.test(body)) return { ok: false, error: "分享码字符不合法或已截断" };
  var json;
  try {
    json = base64UrlDecode(body);
  } catch (e) {
    return { ok: false, error: "分享码解码失败（内容损坏或已截断）" };
  }
  var raw;
  try {
    raw = JSON.parse(json);
  } catch (e) {
    return { ok: false, error: "分享码内容不是合法 JSON" };
  }
  if (!raw || typeof raw !== "object" || Object.prototype.toString.call(raw) !== "[object Object]") {
    return { ok: false, error: "分享码内容格式无效" };
  }
  var values = {};
  var ignored = [];
  var keys = Object.keys(raw);
  for (var i = 0; i < keys.length; i++) {
    var k = keys[i];
    var v = raw[k];
    if (isShareKey(k)) {
      var r = validateShareValue(k, v);
      if (!r.ok) return { ok: false, error: "字段 " + k + " 无效：" + r.error };
      values[k] = r.value;
    } else if (Object.prototype.hasOwnProperty.call(SHARE_RESTRICTED_FIELDS, k)) {
      ignored.push({ key: k, reason: "受限字段，已忽略" });
    } else {
      ignored.push({ key: k, reason: "未知字段，已忽略" });
    }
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
  if (rule.scale === 10) return (Number(value) / 10).toFixed(1) + (rule.unit || "");
  return String(value) + (rule.unit || "");
}
