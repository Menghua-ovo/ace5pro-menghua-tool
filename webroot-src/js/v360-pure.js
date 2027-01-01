/* 梦华萤律（Menghua Tempo）WebUI —— v360-pure 模块（V3.6.0 W1-B 纯函数层）
 * 仅含纯数据解析与计算，无顶层 DOM 访问，供 timeline / health-card / csv-compare / sessions /
 * temp-session / storage 与 selftest.mjs 共用（与既有 strategy.js 同口径约定）。
 */
import { NOTE_EVENT_MAP, PHASE_MAP, PROTO_MAP, TIMELINE_EVENT_MAP, TIMELINE_REASON_MAP } from "./constants.js";
import { PROTO_PRESET_LABELS } from "./strategy.js";

/* ================= F02 功率因果跳变时间线 ================= */
export var TIMELINE_MAX_LINES = 64;
export var TIMELINE_MAX_VISIBLE = 12;

/* TL_i 单行契约：<epoch>|<event_type>|<phase>|<limit_reason>|<proto>|<power_mw>|<temp01>|<soc> */
export function parseTimelineLine(line) {
  var raw = String(line == null ? "" : line).trim();
  if (!raw) return null;
  var seg = raw.split("|");
  if (seg.length < 8) return null;
  var ts = Number(seg[0]);
  var powerMw = Number(seg[5]);
  var temp01 = Number(seg[6]);
  var soc = Number(seg[7]);
  var event = String(seg[1] || "").trim();
  if (!isFinite(ts) || ts <= 0) return null;
  if (!TIMELINE_EVENT_MAP[event]) return null;
  return {
    ts: ts,
    event: event,
    phase: String(seg[2] || "").trim(),
    reason: String(seg[3] || "").trim(),
    proto: String(seg[4] || "").trim(),
    powerW: isFinite(powerMw) ? powerMw / 1000 : NaN,
    tempC: isFinite(temp01) ? temp01 / 10 : NaN,
    soc: isFinite(soc) ? soc : NaN
  };
}

export function parseReasonTimelineKv(kv) {
  var out = [];
  if (!kv) return out;
  var n = Math.round(Number(kv.TL_COUNT));
  if (!isFinite(n) || n <= 0) return out;
  if (n > TIMELINE_MAX_LINES) n = TIMELINE_MAX_LINES;
  for (var i = 1; i <= n; i++) {
    var item = parseTimelineLine(kv["TL_" + i]);
    if (item) out.push(item);
  }
  out.sort(function (a, b) { return b.ts - a.ts; });
  return out;
}

export function timelineSignature(d) {
  d = d || {};
  return [d.CTL_PHASE || "", d.LIMIT_CODE || "", d.PROTO || "", d.WIRED_ONLINE || ""].join("|");
}

export function timelineReasonText(code) {
  var k = String(code == null ? "" : code).trim();
  if (!k) return "";
  if (Object.prototype.hasOwnProperty.call(TIMELINE_REASON_MAP, k)) return TIMELINE_REASON_MAP[k];
  if (Object.prototype.hasOwnProperty.call(NOTE_EVENT_MAP, k)) return NOTE_EVENT_MAP[k];
  if (PHASE_MAP[k]) return PHASE_MAP[k].text;
  return k;
}

export function timelinePhaseText(code) {
  var k = String(code == null ? "" : code).trim();
  if (!k) return "";
  return PHASE_MAP[k] ? PHASE_MAP[k].text : k;
}

export function timelineProtoText(code) {
  var k = String(code == null ? "" : code).trim();
  if (!k) return "";
  return PROTO_MAP[k] || k;
}

export function formatTimelinePower(w) {
  if (!isFinite(w)) return "—";
  return (w >= 0 ? "+" : "") + w.toFixed(1) + " W";
}

export function formatTimelineMetrics(it) {
  if (!it) return "";
  var bits = [];
  bits.push(formatTimelinePower(it.powerW));
  if (isFinite(it.tempC)) bits.push(it.tempC.toFixed(1) + "°C");
  if (isFinite(it.soc)) bits.push(Math.round(it.soc) + "%");
  return bits.join(" · ");
}

/* ================= F03 电池健康可信等级 ================= */
export function computeHealthCredibility(d) {
  d = d || {};
  var coeffOk = d.BATT_TERM_COEFF_OK === "1";
  var tableMatch = String(d.BATT_TERM_TABLE_MATCH || "").trim();
  var vbatSrc = String(d.BATT_TERM_VBAT_SRC || "").trim();
  var rawSoh = Number(d.BATT_RAW_SOH);
  var capped = d.BATT_RAW_SOH_CAPPED === "1";
  var qmax = Number(d.BATT_QMAX_MAH);
  var csvSamples = Number(d.CSV_EST_SAMPLES);
  var hasRaw = isFinite(rawSoh) && rawSoh > 0;
  var estimatedSrc = vbatSrc === "config" || vbatSrc === "default_3100";

  var basis = [];
  var limits = [];

  if (coeffOk) {
    if (tableMatch === "exact_model") basis.push({ tone: "ok", text: "设备树补偿表精确匹配" });
    else if (tableMatch === "single_fallback") basis.push({ tone: "warn", text: "单表回退匹配（未精确命中机型）" });
    else if (tableMatch === "consensus_fallback") basis.push({ tone: "warn", text: "多机型共识回退匹配" });
    else if (tableMatch === "none") limits.push({ tone: "danger", text: "未匹配设备树补偿表" });
    else limits.push({ tone: "warn", text: "补偿表匹配方式未知（旧后端）" });
  } else {
    limits.push({ tone: "danger", text: "未读取到设备树补偿表，无法反推原始值" });
  }
  if (capped) limits.push({ tone: "warn", text: "表显封顶 100% 呈下界区间" });
  if (estimatedSrc) {
    limits.push({ tone: "warn", text: vbatSrc === "default_3100" ? "按默认 3100mV 估算档位" : "按配置截止电压估算档位" });
  } else if (vbatSrc === "votable") {
    basis.push({ tone: "ok", text: "截止电压取自实时选票" });
  } else if (vbatSrc === "sysfs") {
    basis.push({ tone: "ok", text: "截止电压取自 sysfs 实读" });
  }
  if (!(qmax > 0)) limits.push({ tone: "muted", text: "缺少 Qmax" });
  else basis.push({ tone: "ok", text: "Qmax 独立口径可用" });
  if (!(csvSamples > 0)) limits.push({ tone: "muted", text: "缺少有效 CSV 样本" });
  else basis.push({ tone: "ok", text: "CSV 库仑积分样本 " + Math.round(csvSamples) + " 份" });

  var grade = "C";
  if (coeffOk && hasRaw && tableMatch !== "none") {
    grade = (tableMatch === "exact_model" && !capped && !estimatedSrc) ? "A" : "B";
  }
  var gradeText = grade === "A" ? "A 级 · 高可信" : (grade === "B" ? "B 级 · 参考级" : "C 级 · 受限");
  var summary = grade === "A"
    ? "补偿表精确命中且读数完整，模型反推值可直接参考。"
    : (grade === "B"
      ? "反推口径成立，但存在回退匹配 / 估算档位 / 表显封顶限制，仅作参考区间。"
      : "缺少补偿表或原始读数不足，仅展示系统表显值，不做反推。");
  return {
    grade: grade,
    gradeText: gradeText,
    gradeCls: grade.toLowerCase(),
    summary: summary,
    basis: basis,
    limits: limits,
    capped: capped,
    coeffOk: coeffOk
  };
}

export function healthShareFilename(now) {
  var d = now ? new Date(now) : new Date();
  function p2(n) { return n < 10 ? "0" + n : String(n); }
  return "menghua-tempo-health-" + d.getFullYear() + p2(d.getMonth() + 1) + p2(d.getDate()) +
    "-" + p2(d.getHours()) + p2(d.getMinutes()) + ".png";
}

/* ================= F05 多会话重叠 SOC 对比 ================= */
export var COMPARE_MIN_ROWS = 20;
export var COMPARE_MAX_PICK = 3;

export function isComparableSession(s) {
  return !!s && Number(s.rows) >= COMPARE_MIN_ROWS;
}

export function sessionSocRange(points) {
  var lo = Infinity, hi = -Infinity;
  var list = Array.isArray(points) ? points : [];
  for (var i = 0; i < list.length; i++) {
    var soc = Number(list[i].soc);
    if (!isFinite(soc)) continue;
    if (soc < lo) lo = soc;
    if (soc > hi) hi = soc;
  }
  if (!isFinite(lo) || !isFinite(hi)) return { startSoc: NaN, endSoc: NaN };
  return { startSoc: lo, endSoc: hi };
}

export function computeOverlapRange(sessions) {
  var list = Array.isArray(sessions) ? sessions : [];
  var lo = -Infinity, hi = Infinity;
  var count = 0;
  for (var i = 0; i < list.length; i++) {
    var s = list[i];
    if (!s) continue;
    var a = Number(s.startSoc), b = Number(s.endSoc);
    if (!isFinite(a) || !isFinite(b)) continue;
    count++;
    if (a > lo) lo = a;
    if (b < hi) hi = b;
  }
  if (count < 2 || !isFinite(lo) || !isFinite(hi) || hi <= lo) {
    return { ok: false, startSoc: NaN, endSoc: NaN };
  }
  return { ok: true, startSoc: lo, endSoc: hi };
}

export function compareMetricValue(pt, metric) {
  if (!pt) return NaN;
  if (metric === "temp") return Number(pt.temp);
  if (metric === "vbat") return Number(pt.vbat) / 1000;
  return Number(pt.power);
}

export function clipPointsToSoc(points, lo, hi) {
  var out = [];
  var list = Array.isArray(points) ? points : [];
  for (var i = 0; i < list.length; i++) {
    var soc = Number(list[i].soc);
    if (!isFinite(soc)) continue;
    if (soc < lo || soc > hi) continue;
    out.push(list[i]);
  }
  return out;
}

var BOOKMARK_KIND_MAP = {
  proto_switch: "协议切换",
  thermal_derate: "温控降流",
  cv_taper: "CV 拐点",
  charge_limit: "停充"
};

export function bookmarkKindLabel(kind) {
  var k = String(kind == null ? "" : kind).trim();
  return BOOKMARK_KIND_MAP[k] || k || "事件";
}

export function parseBookmarks(kv) {
  var out = [];
  if (!kv) return out;
  var n = Math.round(Number(kv.BOOKMARK_COUNT));
  if (!isFinite(n) || n <= 0) return out;
  if (n > 12) n = 12;
  for (var i = 1; i <= n; i++) {
    var raw = String(kv["BOOKMARK_" + i] || "").trim();
    if (!raw) continue;
    var seg = raw.split("|");
    if (seg.length < 4) continue;
    var soc = Number(seg[1]);
    out.push({
      ts: Number(seg[0]) || 0,
      soc: isFinite(soc) ? soc : NaN,
      kind: String(seg[2] || "").trim(),
      detail: seg.slice(3).join("|").trim()
    });
  }
  return out;
}

/* ================= F08 本次充电临时策略 ================= */
export function tempSessionItemLabel(key) {
  var k = String(key == null ? "" : key).trim();
  if (!k) return "";
  if (k === "temp_full") return "临时充满";
  if (k === "charge_limit_hold") return "停充保持";
  if (k === "night_hold") return "夜间暂缓停充保持";
  if (k === "app_charge_bypass") return "应用旁路";
  if (k.indexOf("proto_") === 0) {
    var preset = k.slice(6);
    var label = PROTO_PRESET_LABELS[preset] || preset;
    return "临时协议 · " + label;
  }
  return k;
}

export function parseTempSessionItems(raw) {
  var arr = String(raw == null ? "" : raw).split(",");
  var out = [];
  for (var i = 0; i < arr.length; i++) {
    var k = arr[i].trim();
    if (k && out.indexOf(k) < 0) out.push(k);
  }
  return out;
}

/* ================= N06 存储占用 ================= */
export function formatStorageBytes(n) {
  var v = Number(n);
  if (!isFinite(v) || v < 0) return "—";
  if (v < 1024) return Math.round(v) + " B";
  if (v < 1024 * 1024) return (v / 1024).toFixed(1) + " KB";
  if (v < 1024 * 1024 * 1024) return (v / (1024 * 1024)).toFixed(1) + " MB";
  return (v / (1024 * 1024 * 1024)).toFixed(2) + " GB";
}

export function storageBudgetPercent(totalBytes, budgetMb) {
  var t = Number(totalBytes);
  var mb = Number(budgetMb);
  if (!isFinite(t) || t <= 0 || !isFinite(mb) || mb <= 0) return 0;
  var pct = (t / (mb * 1024 * 1024)) * 100;
  if (!isFinite(pct) || pct < 0) return 0;
  return Math.min(100, Math.round(pct));
}

/* ================= U02 诊断页遥测副行解析 ================= */
function numOr(v, fb) {
  if (v === "" || v === null || v === undefined) return fb;
  var n = Number(v);
  return isFinite(n) ? n : fb;
}

/* SVOOC_STAT：前 3 列（curr_ok/full_ok/warm_ok）用于主行；warm_act(索引 9)、curr_patched(索引 6) 用于可读副行；
 * txbuff 列位置随 ko_abi 变化（≥19 列在索引 16、18 列在索引 15、≤16 列不可判定），与内核 thresholds.rs 解析口径一致。 */
export function parseSvoocStat(d) {
  var raw = String((d && d.SVOOC_STAT) || "").trim();
  var parts = raw ? raw.split(/\s+/) : [];
  if (parts.length < 3) {
    return { valid: false, currOk: false, fullOk: false, warmOk: false, raw: raw, txbuffKnown: false, txbuffOk: false, warmAct: false, currPatched: false };
  }
  var txIdx = parts.length >= 19 ? 16 : (parts.length === 18 ? 15 : -1);
  var txKnown = txIdx >= 0 && /^[01]$/.test(parts[txIdx] || "");
  return {
    valid: true,
    currOk: parts[0] === "1",
    fullOk: parts[1] === "1",
    warmOk: parts[2] === "1",
    raw: raw,
    txbuffKnown: txKnown,
    txbuffOk: txKnown && parts[txIdx] === "1",
    warmAct: parts.length > 9 && parts[9] === "1",
    currPatched: parts.length > 6 && parts[6] === "1"
  };
}

/* 解析 TFG_STAT（格式：ok temp01 seq），识别未采样、样本陈旧（TFG_FRESH=0）与实际降流（TFG_DERATING） */
export function parseTfgState(d) {
  var raw = String((d && d.TFG_STAT) || "").trim();
  var tfgT = numOr(d && d.TFG_TEMP, -1);
  var fresh = !(d && d.TFG_FRESH === "0");
  var derating = !!(d && d.TFG_DERATING === "1");
  var deratingKnown = !!(d && (d.TFG_DERATING === "0" || d.TFG_DERATING === "1"));
  if (raw) {
    var parts = raw.split(/\s+/);
    if (parts.length >= 3) {
      var ok = parts[0] === "1";
      var temp01 = Number(parts[1]);
      var seq = Number(parts[2]);
      if (!ok || !isFinite(seq) || seq <= 0 || !isFinite(temp01) || temp01 < 0) {
        return { sampled: false, fresh: false, derating: false, deratingKnown: deratingKnown, temp: -1, seq: 0, raw: raw };
      }
      return { sampled: true, fresh: fresh, derating: derating, deratingKnown: deratingKnown, temp: temp01, seq: seq, raw: raw };
    }
  }
  if (tfgT > 0) return { sampled: true, fresh: fresh, derating: derating, deratingKnown: deratingKnown, temp: tfgT, seq: 0, raw: raw };
  return { sampled: false, fresh: false, derating: false, deratingKnown: deratingKnown, temp: -1, seq: 0, raw: raw };
}
