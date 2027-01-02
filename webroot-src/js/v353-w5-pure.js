/* 梦华萤律（Menghua Tempo）WebUI — V3.6.0 Wave 5 前端纯函数模块（W5-B1 N03 / W5-B2）
 * N03：本机适配层级与 8 大能力支持证据台账（evaluateCapabilityMatrix）。
 * B2 ：「萤律」APK 下拉快捷磁贴磁贴绑定能力过滤（resolveAvailableTileBindings / tileBindingLabel）。
 * 零 DOM 依赖、零副作用：仅供 governance / shell 与 selftest.mjs 直接复用；所有函数对
 * 缺失字段、空值与异常输入静默降级，不抛出异常。
 */
import { parsePpsUnlockStat } from "./constants.js";

export var CAPABILITY_LEVEL_TEXT = {
  verified: "真机深度支持",
  probed: "通用探测可用",
  experimental: "实验/受限",
  unsupported: "本机不支持/未启用"
};

var CAPABILITY_ORDER = [
  { id: "cvchg_ko", label: "5-KMI 内核恒压控充钩子" },
  { id: "pps_55w", label: "55W PPS 满血解锁" },
  { id: "batt_health", label: "硅碳电池真健康反推" },
  { id: "shell_escort", label: "三路门控壳温智能护航" },
  { id: "zram_lz4kds", label: "ZRAM 与内置 LZ4KDS + SDDC" },
  { id: "touch_rate", label: "触控采样率与 24811 固件覆盖" },
  { id: "uv_jierong", label: "电池低压解容" },
  { id: "low_batt", label: "1% 防超级省电策略" }
];

/* ================= W5-B2：快捷磁贴绑定能力过滤 ================= */

var TILE_BINDING_META = [
  { value: "bright_cap", label: "亮屏快充开关" },
  { value: "preset:daily", label: "日常均衡" },
  { value: "preset:turbo", label: "极速快充" },
  { value: "preset:gentle", label: "低温护电池" },
  { value: "preset:gaming", label: "边玩边充" }
];

var TILE_BINDING_LABELS = {
  "bright_cap": "亮屏快充开关",
  "charge_limit": "停充保护开关",
  "preset:daily": "日常均衡",
  "preset:turbo": "极速快充",
  "preset:gentle": "低温护电池",
  "preset:gaming": "边玩边充"
};

function bindingItem(value, label) {
  return { value: value, label: label };
}

/* 始终可翻译已知绑定值（含 charge_limit），未知值返回空串以提示调用方拒绝 */
export function tileBindingLabel(mode) {
  var key = String(mode == null ? "" : mode);
  return Object.prototype.hasOwnProperty.call(TILE_BINDING_LABELS, key)
    ? TILE_BINDING_LABELS[key]
    : "";
}

/* 基础 5 项；新壳（features.tileChargeLimit === true）在第 2 位插入 charge_limit */
export function resolveAvailableTileBindings(features) {
  var out = [];
  for (var i = 0; i < TILE_BINDING_META.length; i++) {
    out.push(bindingItem(TILE_BINDING_META[i].value, TILE_BINDING_META[i].label));
    if (i === 0 && features && features.tileChargeLimit === true) {
      out.push(bindingItem("charge_limit", TILE_BINDING_LABELS["charge_limit"]));
    }
  }
  return out;
}

/* ================= W5-B1：本机适配层级与能力台账 ================= */

function kvText(v) {
  return String(v == null ? "" : v).trim();
}

function kvOn(v) {
  return kvText(v) === "1";
}

function kmiExperimental(kmi) {
  return kmi.indexOf("6.1-") >= 0 || kmi.indexOf("6.18-") >= 0;
}

function kmiProduction(kmi) {
  return kmi.indexOf("6.6-") === 0 || kmi.indexOf("6.12-") === 0;
}

function isFlagshipDevice(kv) {
  if (kvText(kv.DEVICE_TIER) === "flagship_pkr110") return true;
  return kvText(kv.DEVICE_MODEL).toUpperCase().indexOf("PKR110") >= 0;
}

function hasStatusSnapshot(kv) {
  if (!kv || typeof kv !== "object") return false;
  return kvText(kv.DEVICE_MODEL) !== "" ||
    kvText(kv.DEVICE_TIER) !== "" ||
    kvText(kv.KMI_KEY) !== "" ||
    kvText(kv.HOOK_LOADED) !== "";
}

function resultItem(def, level, evidence) {
  return {
    id: def.id,
    label: def.label,
    level: level,
    levelText: CAPABILITY_LEVEL_TEXT[level] || CAPABILITY_LEVEL_TEXT.unsupported,
    evidence: evidence
  };
}

function evalCvchgKo(kv, flagship) {
  var kmi = kvText(kv.KMI_KEY);
  var loaded = kvOn(kv.HOOK_LOADED);
  var abi = kvText(kv.KO_ABI);
  var reason = kvText(kv.HOOK_FAIL_REASON);
  var chargeOn = kvText(kv.CFG_CHARGE_ENABLE) !== "0";
  var evidence;
  var level;
  if (loaded) {
    if (kmiExperimental(kmi)) {
      level = "experimental";
    } else if (kmiProduction(kmi)) {
      level = flagship ? "verified" : "probed";
    } else {
      level = "experimental";
    }
    evidence = "KMI " + (kmi || "未上报") + " · HOOK_LOADED=1 · ko_abi=" + (abi || "未上报");
    if (kmiExperimental(kmi)) evidence += " · 实验 KMI 档";
    else if (!kmiProduction(kmi)) evidence += " · KMI 未列入生产矩阵";
  } else if (chargeOn) {
    level = "experimental";
    evidence = "KMI " + (kmi || "未上报") + " · HOOK_LOADED=0" +
      (reason && reason !== "none" ? ("（" + reason + "）") : "") +
      " · 充控已开，降级用户态控流";
  } else {
    level = "unsupported";
    evidence = "KMI " + (kmi || "未上报") + " · HOOK_LOADED=0 · 充电接管已关闭（CFG_CHARGE_ENABLE=0）";
  }
  return { level: level, evidence: evidence };
}

function evalPps55w(kv, flagship) {
  var dtbo = kvText(kv.DTBO_PPS_5A);
  var unlockable = kvOn(kv.POLICY_PPS_55W_UNLOCKABLE);
  var stat = parsePpsUnlockStat(kv.PPS_UNLOCK_STAT);
  var scanOk = !!(stat && stat.scanOk);
  if (dtbo === "1") {
    return { level: "verified", evidence: "DTBO_PPS_5A=1 · 修改版 DTBO 原生 5A PPS" };
  }
  if (unlockable) {
    if (scanOk) {
      return {
        level: flagship ? "verified" : "probed",
        evidence: "POLICY_PPS_55W_UNLOCKABLE=1 · Hook G scan_ok=1（免改 DTBO）" +
          (flagship ? "" : " · 通用机型按探测支持")
      };
    }
    return {
      level: "experimental",
      evidence: "POLICY_PPS_55W_UNLOCKABLE=1 · Hook G scan_ok=0（未扫描通过，暂按 3A 上限）"
    };
  }
  return {
    level: "unsupported",
    evidence: "POLICY_PPS_55W_UNLOCKABLE=0 · 受限于机型/固件 3A 上限（DTBO_PPS_5A=" + (dtbo || "unknown") + "）"
  };
}

function evalBattHealth(kv) {
  var coeffOk = kvOn(kv.BATT_TERM_COEFF_OK);
  var match = kvText(kv.BATT_TERM_TABLE_MATCH);
  if (!coeffOk) {
    return {
      level: "unsupported",
      evidence: "BATT_TERM_COEFF_OK=0" + (match ? (" · 匹配=" + match) : "") + " · 仅基础表显"
    };
  }
  if (match === "exact_model") {
    return { level: "verified", evidence: "BATT_TERM_TABLE_MATCH=exact_model · BATT_TERM_COEFF_OK=1" };
  }
  if (match === "single_fallback" || match === "consensus_fallback") {
    return {
      level: "probed",
      evidence: "BATT_TERM_TABLE_MATCH=" + match + " · BATT_TERM_COEFF_OK=1（兜底系数）"
    };
  }
  return {
    level: "unsupported",
    evidence: "BATT_TERM_TABLE_MATCH=" + (match || "未上报") + " · 无可用 DT 截止系数表，仅基础表显"
  };
}

function evalShellEscort(kv) {
  var n = Number(kvText(kv.SHELL_INJECT_TZ_COUNT));
  if (!isFinite(n) || n < 0) n = 0;
  n = Math.floor(n);
  var nodeOk = kvOn(kv.SHELL_INJECT_NODE_OK);
  var level = n >= 3 ? "verified" : (n >= 1 ? "probed" : "unsupported");
  var evidence = "已识别 " + n + " 路门控温区 · SHELL_INJECT_NODE_OK=" + (nodeOk ? "1" : "0") +
    (n === 0 && nodeOk ? "（节点可用但未检出温控区）" : "");
  return { level: level, evidence: evidence };
}

function evalZramLz4kds(kv, flagship) {
  var algo = kvText(kv.ZRAM_ALGO_ACTIVE) || "未启用";
  var detected = kvOn(kv.ZRAM_LZ4KDS_DETECTED);
  if (flagship) {
    return {
      level: "verified",
      evidence: "当前算法 " + algo + " · 内置 c17/c16 双变体 LZ4KDS+SDDC 侧载通道" +
        (detected ? " · 已检出内置 LZ4KDS" : "")
    };
  }
  return {
    level: "probed",
    evidence: "当前算法 " + algo + " · 内置 LZ4KDS 硬锁仅 PKR110，通用系统 ZRAM 容量/算法管理可用" +
      (detected ? " · 已检出 LZ4KDS" : "")
  };
}

function evalTouchRate(kv, flagship) {
  var avail = kvOn(kv.TOUCH_AVAILABLE);
  if (flagship) {
    return { level: "verified", evidence: "touchHidlTest + 24811 固件 XML 双通道（PKR110）" };
  }
  if (avail) {
    return { level: "probed", evidence: "TOUCH_AVAILABLE=1 · 通用 HIDL 通道（默认关闭防误触）" };
  }
  return {
    level: "unsupported",
    evidence: "TOUCH_AVAILABLE=" + (kvText(kv.TOUCH_AVAILABLE) || "0") + " · 未检测到可用触控采样率通道"
  };
}

function evalUvJierong(kv, flagship) {
  var cells = kvText(kv.CELL_SERIES);
  var effMv = kvText(kv.EFF_SHUTDOWN_VOLTAGE);
  var src = kvText(kv.EFF_SHUTDOWN_VOLTAGE_SRC);
  var enabled = kvText(kv.EFF_SHUTDOWN_ENABLE);
  var verified = flagship && cells === "2";
  var evidence = "CELL_SERIES=" + (cells || "未上报") +
    " · EFF_SHUTDOWN_VOLTAGE=" + (effMv ? (effMv + " mV") : "未上报") +
    (src ? ("（" + src + "）") : "") +
    (verified ? " · 2S 双电芯可解容" : " · 按 1S/2S 探测，默认安全关闭");
  if (enabled === "0") evidence += " · 当前关闭（EFF_SHUTDOWN_ENABLE=0）";
  return { level: verified ? "verified" : "probed", evidence: evidence };
}

function evalLowBatt(kv) {
  var nativeApplied = kvOn(kv.SUPER_PS_NATIVE_APPLIED);
  var legacyApplied = kvOn(kv.LOW_BATT_APPLIED);
  var applied = nativeApplied || legacyApplied;
  var enabled = kvOn(kv.CFG_LOW_BATT_HOLD_ENABLE);
  var mode = kvText(kv.CFG_LOW_BATT_HOLD_MODE) === "dumpsys" ? "dumpsys" : "native";
  var pid = Number(kvText(kv.LOW_BATT_PID));
  if (!isFinite(pid) || pid < 0) pid = 0;
  pid = Math.floor(pid);
  var level;
  if (applied) level = "verified";
  else if (enabled && mode === "native") level = "probed";
  else if (enabled && mode === "dumpsys" && pid > 1) level = "probed";
  else if (enabled) level = "experimental";
  else level = "unsupported";
  var evidence = "CFG_LOW_BATT_HOLD_MODE=" + mode +
    " · CFG_LOW_BATT_HOLD_ENABLE=" + (enabled ? "1" : "0") +
    " · SUPER_PS_NATIVE_APPLIED=" + (nativeApplied ? "1" : "0");
  if (kv.LOW_BATT_APPLIED !== undefined) evidence += " · LOW_BATT_APPLIED=" + (legacyApplied ? "1" : "0");
  evidence += " · LOW_BATT_PID=" + (pid > 1 ? String(pid) : "—");
  return { level: level, evidence: evidence };
}

function deviceLineText(kv, flagship) {
  var modelRaw = kvText(kv.DEVICE_MODEL);
  var model = flagship ? "一加 Ace 5 Pro（PKR110）" : (modelRaw || "欧加通用机型");
  var kmi = kvText(kv.KMI_KEY) || "未上报";
  var cells = kvText(kv.CELL_SERIES);
  var cellTxt = cells === "1" ? "1S 单电芯" : (cells === "2" ? "2S 双电芯" : "拓扑未上报");
  return "机型 " + model + " · 内核 " + kmi + " · 电芯 " + cellTxt;
}

/* 机型适配层级：flagship / experimental / generic（与 status.rs DEVICE_TIER 对齐） */
function evaluateTier(kv, flagship) {
  if (flagship) {
    return { tier: "flagship", tierText: "旗舰深度定制 · PKR110", tierBadge: "ok" };
  }
  var kmi = kvText(kv.KMI_KEY);
  var hookDown = kvText(kv.HOOK_LOADED) !== "1" && kvText(kv.CFG_CHARGE_ENABLE) !== "0";
  if (kmiExperimental(kmi) || kvOn(kv.KO_FALLBACK) || hookDown) {
    return { tier: "experimental", tierText: "实验 KMI / 用户态降级", tierBadge: "warn" };
  }
  return { tier: "generic", tierText: "欧加通用 · DT 自动标定", tierBadge: "info" };
}

export function evaluateCapabilityMatrix(statusKv) {
  if (!hasStatusSnapshot(statusKv)) {
    return {
      ready: false,
      tier: "",
      tierText: "等待状态同步…",
      tierBadge: "",
      deviceLine: "等待状态同步…",
      items: []
    };
  }
  var kv = statusKv;
  var flagship = isFlagshipDevice(kv);
  var tierInfo = evaluateTier(kv, flagship);
  var evals = {
    cvchg_ko: evalCvchgKo(kv, flagship),
    pps_55w: evalPps55w(kv, flagship),
    batt_health: evalBattHealth(kv),
    shell_escort: evalShellEscort(kv),
    zram_lz4kds: evalZramLz4kds(kv, flagship),
    touch_rate: evalTouchRate(kv, flagship),
    uv_jierong: evalUvJierong(kv, flagship),
    low_batt: evalLowBatt(kv)
  };
  var items = [];
  for (var i = 0; i < CAPABILITY_ORDER.length; i++) {
    var def = CAPABILITY_ORDER[i];
    var res = evals[def.id] || { level: "unsupported", evidence: "未上报" };
    items.push(resultItem(def, res.level, res.evidence));
  }
  return {
    ready: true,
    tier: tierInfo.tier,
    tierText: tierInfo.tierText,
    tierBadge: tierInfo.tierBadge,
    deviceLine: deviceLineText(kv, flagship),
    items: items
  };
}
