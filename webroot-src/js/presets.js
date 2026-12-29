/* 梦华 Ace 5 Pro 工具箱 WebUI —— presets 模块
 * 4 档开箱即用场景预设。所有字段/取值都必须在 sharecode.js 的白名单规则内，
 * 且与 lib/menhua_ace5pro_common.sh:conf_validate_vars 的合法区间一致；
 * 预设不触碰 FAILSAFE / 高温退回阈值 / 过压保护 / 协议开关。
 */
import { validateShareValue } from "./sharecode.js";

export var PRESET_FIELDS = [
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
];

export var PRESETS = [
  {
    id: "daily",
    name: "日常均衡",
    tag: "默认",
    desc: "平衡充电速度与机身温度，常规温控目标与平滑斜坡",
    values: {
      THERMAL_TARGET: 500,
      DERATE_FLOOR_MA: 910,
      UFCS_CAP_MAX: 13700,
      PPS_CAP_MAX: 5000,
      SVOOC_CAP_MAX: 9100,
      RAMP_COARSE_MA: 500,
      RAMP_COARSE_BELOW_PCT: 85,
      BRIGHT_SCREEN_CAP_ENABLE: 1,
      BRIGHT_SCREEN_CAP_MAX: 8000,
      SCREEN_OFF_CAP_MAX: 13700
    }
  },
  {
    id: "turbo",
    name: "极速快充",
    tag: "应急",
    desc: "在安全红线内适度放宽温控目标与电流上限，缩短 0–80% 时间",
    values: {
      THERMAL_TARGET: 500,
      DERATE_FLOOR_MA: 910,
      UFCS_CAP_MAX: 13700,
      PPS_CAP_MAX: 5000,
      SVOOC_CAP_MAX: 10000,
      RAMP_COARSE_MA: 700,
      RAMP_COARSE_BELOW_PCT: 90,
      BRIGHT_SCREEN_CAP_ENABLE: 1,
      BRIGHT_SCREEN_CAP_MAX: 10000,
      SCREEN_OFF_CAP_MAX: 13700
    }
  },
  {
    id: "gentle",
    name: "低温护电池",
    tag: "护电池",
    desc: "收紧温控目标与最大充电电流，降低电芯高热损耗",
    values: {
      THERMAL_TARGET: 410,
      DERATE_FLOOR_MA: 910,
      UFCS_CAP_MAX: 8000,
      PPS_CAP_MAX: 4000,
      SVOOC_CAP_MAX: 6000,
      RAMP_COARSE_MA: 300,
      RAMP_COARSE_BELOW_PCT: 80,
      BRIGHT_SCREEN_CAP_ENABLE: 1,
      BRIGHT_SCREEN_CAP_MAX: 4500,
      SCREEN_OFF_CAP_MAX: 13700
    }
  },
  {
    id: "gaming",
    name: "边玩边充",
    tag: "游戏",
    desc: "开启温和亮屏快充上限并配合偏低温控目标，兼顾控温与保电",
    values: {
      THERMAL_TARGET: 390,
      DERATE_FLOOR_MA: 910,
      UFCS_CAP_MAX: 12000,
      PPS_CAP_MAX: 4500,
      SVOOC_CAP_MAX: 7000,
      RAMP_COARSE_MA: 400,
      RAMP_COARSE_BELOW_PCT: 85,
      BRIGHT_SCREEN_CAP_ENABLE: 1,
      BRIGHT_SCREEN_CAP_MAX: 3500,
      SCREEN_OFF_CAP_MAX: 13700
    }
  }
];

export function presetById(id) {
  for (var i = 0; i < PRESETS.length; i++) {
    if (PRESETS[i].id === id) return PRESETS[i];
  }
  return null;
}

/* V3.0 阶段 E2：新键 CFG_UFCS_CAP_MAX 优先，旧后端缺失时回退 CFG_CAP_MAX。 */
function presetCfgRaw(cfg, key) {
  var raw = cfg ? cfg["CFG_" + key] : undefined;
  if ((raw === undefined || raw === null || raw === "") && key === "UFCS_CAP_MAX" && cfg) {
    raw = cfg.CFG_CAP_MAX;
  }
  return raw;
}

/* 当前配置与某预设全部关键字段完全一致时返回该预设，否则返回 null（自定义） */
export function matchPreset(cfg) {
  if (!cfg) return null;
  for (var i = 0; i < PRESETS.length; i++) {
    var p = PRESETS[i];
    var ok = true;
    for (var j = 0; j < PRESET_FIELDS.length; j++) {
      var key = PRESET_FIELDS[j];
      var raw = presetCfgRaw(cfg, key);
      if (raw === undefined || raw === null || raw === "") { ok = false; break; }
      if (Number(raw) !== p.values[key]) { ok = false; break; }
    }
    if (ok) return p;
  }
  return null;
}

/* 计算应用预设需要变更的字段与 set_conf 参数（仅差异项） */
export function buildPresetChanges(preset, cfg) {
  var changes = [];
  if (!preset || !cfg) return { changes: changes, pairs: [] };
  for (var i = 0; i < PRESET_FIELDS.length; i++) {
    var key = PRESET_FIELDS[i];
    var raw = presetCfgRaw(cfg, key);
    var cur = (raw === undefined || raw === null || raw === "") ? undefined : Number(raw);
    if (cur !== preset.values[key]) {
      changes.push({ key: key, from: cur, to: preset.values[key] });
    }
  }
  var pairs = [];
  for (var j = 0; j < changes.length; j++) {
    pairs.push(changes[j].key + "=" + changes[j].to);
  }
  return { changes: changes, pairs: pairs };
}

/* 预设定义自检：所有字段都必须在分享码白名单与合法区间内 */
export function validatePreset(preset) {
  if (!preset || !preset.values) return { ok: false, error: "预设定义缺失" };
  for (var i = 0; i < PRESET_FIELDS.length; i++) {
    var key = PRESET_FIELDS[i];
    if (!Object.prototype.hasOwnProperty.call(preset.values, key)) {
      return { ok: false, error: "缺少字段 " + key };
    }
    var r = validateShareValue(key, preset.values[key]);
    if (!r.ok) return { ok: false, error: key + ": " + r.error };
  }
  return { ok: true, error: "" };
}
