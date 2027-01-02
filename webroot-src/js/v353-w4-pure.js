/* 梦华萤律（Menghua Tempo）WebUI — V3.5.3 Wave 4 纯函数模块（F07 / F10 / F05+）
 * 零 DOM 依赖：供 governance / strategy / sessions / csv-compare 与 selftest.mjs 直接复用。
 * 所有解析与筛选函数均对缺失字段、异常输入静默降级，不抛出异常。
 */
import { PROTO_MAP } from "./constants.js";

function toFiniteNum(v) {
  var n = Number(v);
  return isFinite(n) ? n : 0;
}

function clampNum(v, lo, hi) {
  var n = toFiniteNum(v);
  if (n < lo) return lo;
  if (n > hi) return hi;
  return n;
}

function pad2(n) {
  return n < 10 ? ("0" + n) : String(n);
}

function parseNameTs(name) {
  var m = /-([0-9]{9,13})\.csv/.exec(String(name || ""));
  if (!m) return 0;
  var n = Number(m[1]);
  if (!isFinite(n) || n <= 0) return 0;
  return n < 1e12 ? n * 1000 : n;
}

/* ================= F07：后台运行与零跑电计数器 ================= */

export var RUNTIME_SUBSYSTEMS = ["service", "charging", "touch", "display_oc", "low_batt"];

export var RUNTIME_SUBSYSTEM_META = {
  service: { label: "主守护（epoll）", hint: "主守护 epoll 事件循环" },
  charging: { label: "控充引擎", hint: "控充引擎与 Votable 写节点" },
  touch: { label: "触控与前台感知循环", hint: "触控采样率与前台感知循环" },
  display_oc: { label: "高刷恢复守护", hint: "亮屏/解锁后恢复高刷新率" },
  low_batt: { label: "低电防省电守护", hint: "低电量防超级省电策略" }
};

function runtimeRow(line) {
  var seg = String(line == null ? "" : line).split("|");
  if (seg.length < 2) return null;
  var id = String(seg[0] || "").trim();
  if (!id) return null;
  var meta = Object.prototype.hasOwnProperty.call(RUNTIME_SUBSYSTEM_META, id)
    ? RUNTIME_SUBSYSTEM_META[id]
    : { label: id, hint: "" };
  return {
    id: id,
    label: meta.label,
    hint: meta.hint,
    running: String(seg[1] || "").trim() === "1",
    pid: Math.max(0, Math.round(toFiniteNum(seg[2]))),
    metricA: Math.max(0, toFiniteNum(seg[3])),
    metricB: Math.max(0, toFiniteNum(seg[4])),
    metricC: Math.max(0, toFiniteNum(seg[5])),
    note: seg.length > 6 ? seg.slice(6).join("|").trim() : ""
  };
}

export function parseRuntimeStatsKv(kv) {
  var k = kv || {};
  var uptimeSec = Math.max(0, Math.floor(toFiniteNum(k.UPTIME_SEC)));
  var count = Math.max(0, Math.floor(toFiniteNum(k.RT_COUNT)));
  var lines = [];
  var i;
  if (count > 0) {
    for (i = 1; i <= count && i <= 64; i++) {
      if (k["RT_" + i] !== undefined) lines.push(k["RT_" + i]);
    }
  } else {
    for (i = 1; i <= 64; i++) {
      if (k["RT_" + i] !== undefined) lines.push(k["RT_" + i]);
    }
  }
  var parsed = [];
  var seen = {};
  for (var li = 0; li < lines.length; li++) {
    var row = runtimeRow(lines[li]);
    if (!row || seen[row.id]) continue;
    seen[row.id] = true;
    parsed.push(row);
  }
  var ordered = [];
  for (var oi = 0; oi < RUNTIME_SUBSYSTEMS.length; oi++) {
    for (var pi = 0; pi < parsed.length; pi++) {
      if (parsed[pi].id === RUNTIME_SUBSYSTEMS[oi]) {
        ordered.push(parsed[pi]);
        break;
      }
    }
  }
  for (var ui = 0; ui < parsed.length; ui++) {
    if (RUNTIME_SUBSYSTEMS.indexOf(parsed[ui].id) < 0) ordered.push(parsed[ui]);
  }
  return {
    bootId: String(k.BOOT_ID == null ? "" : k.BOOT_ID).trim(),
    uptimeSec: uptimeSec,
    rows: ordered,
    count: ordered.length
  };
}

export function computeZeroForkPct(rows) {
  var list = Array.isArray(rows) ? rows : (rows && Array.isArray(rows.rows) ? rows.rows : []);
  var total = 0;
  var skipped = 0;
  for (var i = 0; i < list.length; i++) {
    var r = list[i] || {};
    total += Math.max(0, toFiniteNum(r.metricA));
    skipped += Math.max(0, toFiniteNum(r.metricB));
  }
  if (total <= 0) return 0;
  var pct = Math.round(skipped * 100 / total);
  if (pct < 0) return 0;
  if (pct > 100) return 100;
  return pct;
}

export function formatUptimeCompact(uptimeSec) {
  var s = Math.max(0, Math.floor(toFiniteNum(uptimeSec)));
  var h = Math.floor(s / 3600);
  var m = Math.floor((s % 3600) / 60);
  if (h > 0) return h + "h " + m + "m";
  if (m > 0) return m + "m";
  if (s > 0) return s + "s";
  return "0m";
}

export function runtimeBadgeText(data) {
  var d = data || {};
  return "开机 " + formatUptimeCompact(d.uptimeSec) + " · 省开销 " + computeZeroForkPct(d.rows) + "%";
}

/* ================= F10：OTA 前后 12 维兼容差异 ================= */

export var COMPAT_DIMENSIONS = [
  { id: "rom_build", label: "系统固件版本" },
  { id: "kernel_kmi", label: "内核版本与 KMI" },
  { id: "cvchg_ko", label: "充电内核钩子 (cvchg.ko)" },
  { id: "pps_55w", label: "免 DTBO 55W PPS 能力" },
  { id: "votables_core", label: "核心充电 Votable 选票节点" },
  { id: "mmi_plc", label: "停充与系统 PLC 旁路节点" },
  { id: "shell_tzs", label: "三路壳温 emul_temp 温区" },
  { id: "dtbo_caps", label: "DTBO 硬件破限状态" },
  { id: "batt_health_dt", label: "硅碳电池真健康设备树表" },
  { id: "zram_lz4kds", label: "ZRAM 与内置 LZ4KDS 驱动" },
  { id: "touch_chan", label: "触控 HIDL 与 24811 配置" },
  { id: "super_ps_xml", label: "1% 防超级省电策略备份" }
];

var COMPAT_LABELS = {};
for (var _di = 0; _di < COMPAT_DIMENSIONS.length; _di++) {
  COMPAT_LABELS[COMPAT_DIMENSIONS[_di].id] = COMPAT_DIMENSIONS[_di].label;
}

var COMPAT_STATUS_LABELS = {
  regressed: "退化",
  improved: "改善",
  changed: "变化",
  unchanged: "一致"
};

function normalizeCompatStatus(status) {
  var v = String(status == null ? "" : status).trim().toLowerCase();
  return Object.prototype.hasOwnProperty.call(COMPAT_STATUS_LABELS, v) ? v : "changed";
}

function compatPriority(status) {
  var s = normalizeCompatStatus(status);
  if (s === "regressed") return 0;
  if (s === "improved") return 1;
  if (s === "changed") return 2;
  return 3;
}

export function sortCompatDiffItems(items) {
  var arr = Array.isArray(items) ? items : [];
  var wrapped = [];
  for (var i = 0; i < arr.length; i++) wrapped.push({ it: arr[i], idx: i });
  wrapped.sort(function (a, b) {
    var pa = compatPriority(a.it && a.it.status);
    var pb = compatPriority(b.it && b.it.status);
    if (pa !== pb) return pa - pb;
    return a.idx - b.idx;
  });
  var out = [];
  for (var j = 0; j < wrapped.length; j++) out.push(wrapped[j].it);
  return out;
}

export function parseCompatDiffKv(kv) {
  var k = kv || {};
  var hasBaseline = String(k.HAS_BASELINE == null ? "0" : k.HAS_BASELINE) === "1";
  var hasDiff = String(k.HAS_DIFF == null ? "0" : k.HAS_DIFF) === "1";
  var otaPendingAck = String(k.OTA_PENDING_ACK == null ? "0" : k.OTA_PENDING_ACK) === "1";
  var prevBuild = String(k.PREV_BUILD == null ? "" : k.PREV_BUILD).trim();
  var curBuild = String(k.CUR_BUILD == null ? "" : k.CUR_BUILD).trim();
  var prevKernel = String(k.PREV_KERNEL == null ? "" : k.PREV_KERNEL).trim();
  var curKernel = String(k.CUR_KERNEL == null ? "" : k.CUR_KERNEL).trim();
  var count = Math.max(0, Math.floor(toFiniteNum(k.DIFF_COUNT)));
  var lines = [];
  var i;
  if (count > 0) {
    for (i = 1; i <= count && i <= 64; i++) {
      if (k["DIFF_" + i] !== undefined) lines.push(k["DIFF_" + i]);
    }
  } else {
    for (i = 1; i <= 64; i++) {
      if (k["DIFF_" + i] !== undefined) lines.push(k["DIFF_" + i]);
    }
  }
  var items = [];
  var counted = { regressed: 0, improved: 0, changed: 0, unchanged: 0 };
  var seen = {};
  for (var li = 0; li < lines.length; li++) {
    var seg = String(lines[li] == null ? "" : lines[li]).split("|");
    if (seg.length < 4) continue;
    var id = String(seg[0] || "").trim();
    if (!id || seen[id]) continue;
    seen[id] = true;
    var status = normalizeCompatStatus(seg[1]);
    counted[status]++;
    items.push({
      id: id,
      label: Object.prototype.hasOwnProperty.call(COMPAT_LABELS, id) ? COMPAT_LABELS[id] : id,
      status: status,
      prevVal: String(seg[2] == null ? "" : seg[2]).trim(),
      curVal: String(seg[3] == null ? "" : seg[3]).trim(),
      note: seg.length > 4 ? seg.slice(4).join("|").trim() : ""
    });
  }
  var regressedCount = k.REGRESSED_COUNT !== undefined && k.REGRESSED_COUNT !== ""
    ? Math.max(0, Math.floor(toFiniteNum(k.REGRESSED_COUNT)))
    : counted.regressed;
  var improvedCount = k.IMPROVED_COUNT !== undefined && k.IMPROVED_COUNT !== ""
    ? Math.max(0, Math.floor(toFiniteNum(k.IMPROVED_COUNT)))
    : counted.improved;
  var changedCount = k.CHANGED_COUNT !== undefined && k.CHANGED_COUNT !== ""
    ? Math.max(0, Math.floor(toFiniteNum(k.CHANGED_COUNT)))
    : counted.changed;
  var unchangedCount = k.UNCHANGED_COUNT !== undefined && k.UNCHANGED_COUNT !== ""
    ? Math.max(0, Math.floor(toFiniteNum(k.UNCHANGED_COUNT)))
    : counted.unchanged;
  return {
    hasBaseline: hasBaseline,
    hasDiff: hasDiff,
    otaPendingAck: otaPendingAck,
    prevBuild: prevBuild,
    curBuild: curBuild,
    prevKernel: prevKernel,
    curKernel: curKernel,
    regressedCount: regressedCount,
    improvedCount: improvedCount,
    changedCount: changedCount,
    unchangedCount: unchangedCount,
    items: sortCompatDiffItems(items)
  };
}

export function compatDiffShouldExpand(data) {
  var d = data || {};
  return d.hasDiff === true || d.otaPendingAck === true || Math.max(0, toFiniteNum(d.regressedCount)) > 0;
}

export function compatDiffBadge(data) {
  var d = data || {};
  var reg = Math.max(0, Math.floor(toFiniteNum(d.regressedCount)));
  if (reg > 0) return { tone: "danger", text: "发现 " + reg + " 项退化需留意" };
  if (d.hasBaseline === false) return { tone: "info", text: "已记录当前兼容基线（12 项）" };
  if (d.hasDiff) {
    var total = Math.max(0, Math.floor(toFiniteNum(d.improvedCount))) +
      Math.max(0, Math.floor(toFiniteNum(d.changedCount)));
    return { tone: "ok", text: "OTA 升级兼容无退化（变更 " + total + " 项）" };
  }
  return { tone: "info", text: "基线一致（12 项正常）" };
}

export function compatStatusLabel(status) {
  return COMPAT_STATUS_LABELS[normalizeCompatStatus(status)] || "变化";
}

export function shortKernelLabel(raw) {
  var s = String(raw == null ? "" : raw).trim();
  if (!s) return "未知";
  var m = /\(([^()]+)\)\s*$/.exec(s);
  var v = m && m[1].trim() ? m[1].trim() : s.replace(/\s+/g, " ");
  return v.length > 28 ? (v.slice(0, 27) + "…") : v;
}

export function compatVersionLine(data) {
  var d = data || {};
  var prevBuild = String(d.prevBuild == null ? "" : d.prevBuild).trim();
  var curBuild = String(d.curBuild == null ? "" : d.curBuild).trim();
  var curText = (curBuild || "未知") + "（" + shortKernelLabel(d.curKernel) + "）";
  if (!d.hasBaseline || !prevBuild) return "当前基线：" + curText;
  var prevText = prevBuild + "（" + shortKernelLabel(d.prevKernel) + "）";
  return "旧基线：" + prevText + " → 当前：" + curText;
}

/* ================= F05+：历史充电会话多维秒筛 ================= */

export var CSV_RANGE_PRESETS = [
  { value: "all", label: "全部" },
  { value: "7d", label: "近7天" },
  { value: "30d", label: "近30天" }
];

export var CSV_PROTO_PRESETS = [
  { value: "all", label: "全部协议" },
  { value: "ufcs", label: "UFCS" },
  { value: "pps", label: "PPS" },
  { value: "svooc", label: "SVOOC" },
  { value: "pd", label: "PD" }
];

var CSV_PROTO_CODES = {
  ufcs: [15],
  pps: [8],
  svooc: [14, 13],
  pd: [6, 7]
};

export function defaultCsvFilter() {
  return { range: "all", proto: "all", query: "" };
}

export function resetCsvFilter(filter) {
  var f = filter || {};
  f.range = "all";
  f.proto = "all";
  f.query = "";
  return f;
}

export function parseCsvMetaLines(lines) {
  var arr = Array.isArray(lines) ? lines : String(lines == null ? "" : lines).split(/\r?\n/);
  var map = {};
  for (var i = 0; i < arr.length; i++) {
    var line = String(arr[i] == null ? "" : arr[i]).trim();
    if (line.indexOf("CSVMETA=") !== 0) continue;
    var seg = line.slice(8).split("|");
    var name = String(seg[0] || "").trim();
    if (!name) continue;
    var code = Math.max(0, Math.floor(toFiniteNum(seg[1])));
    var note = seg.length > 5 ? seg.slice(5).join("|").trim() : "";
    map[name] = {
      name: name,
      protoCode: code,
      protoLabel: PROTO_MAP[String(code)] || "",
      startSoc: clampNum(seg[2], 0, 100),
      endSoc: clampNum(seg[3], 0, 100),
      peakW: Math.max(0, toFiniteNum(seg[4])),
      userNote: note
    };
  }
  return map;
}

export function mergeCsvMetaLines(list, lines) {
  var src = Array.isArray(list) ? list : [];
  var meta = parseCsvMetaLines(lines);
  var out = [];
  for (var i = 0; i < src.length; i++) {
    var item = src[i];
    if (!item) continue;
    var copy = {};
    for (var k in item) {
      if (Object.prototype.hasOwnProperty.call(item, k)) copy[k] = item[k];
    }
    var m = meta[item.name];
    copy.hasMeta = !!m;
    if (m) {
      copy.protoCode = m.protoCode;
      copy.protoLabel = m.protoLabel;
      copy.startSoc = m.startSoc;
      copy.endSoc = m.endSoc;
      copy.peakW = m.peakW;
      copy.userNote = m.userNote;
    } else {
      copy.protoCode = 0;
      copy.protoLabel = "";
      copy.startSoc = 0;
      copy.endSoc = 0;
      copy.peakW = 0;
      copy.userNote = item.userNote !== undefined ? String(item.userNote || "") : "";
    }
    out.push(copy);
  }
  return out;
}

export function sessionDateKey(item) {
  if (!item) return "";
  var ts = toFiniteNum(item.tsMs) || parseNameTs(item.name);
  if (ts <= 0) return "";
  var d = new Date(ts);
  if (isNaN(d.getTime())) return "";
  return d.getFullYear() + "-" + pad2(d.getMonth() + 1) + "-" + pad2(d.getDate());
}

export function extractSessionMonths(list, maxMonths) {
  var limit = Math.floor(toFiniteNum(maxMonths));
  if (!(limit > 0)) limit = 6;
  var arr = Array.isArray(list) ? list : [];
  var counts = {};
  var keys = [];
  for (var i = 0; i < arr.length; i++) {
    var dk = sessionDateKey(arr[i]);
    if (!dk) continue;
    var month = dk.slice(0, 7);
    if (!Object.prototype.hasOwnProperty.call(counts, month)) {
      counts[month] = 0;
      keys.push(month);
    }
    counts[month]++;
  }
  keys.sort(function (a, b) {
    if (a === b) return 0;
    return a < b ? 1 : -1;
  });
  var out = [];
  for (var j = 0; j < keys.length && j < limit; j++) {
    var m = keys[j];
    out.push({ value: "month:" + m, month: m, label: m, count: counts[m] });
  }
  return out;
}

export function filterCsvSessions(list, filter, nowMs) {
  var arr = Array.isArray(list) ? list : [];
  var f = filter || {};
  var range = String(f.range == null ? "all" : f.range).trim() || "all";
  var proto = String(f.proto == null ? "all" : f.proto).trim().toLowerCase();
  var q = String(f.query == null ? "" : f.query).trim().toLowerCase();
  var now = toFiniteNum(nowMs);
  if (now <= 0 && (range === "7d" || range === "30d")) now = Date.now();
  var cutoff = 0;
  if (range === "7d") cutoff = now - 7 * 86400000;
  else if (range === "30d") cutoff = now - 30 * 86400000;
  var monthMatch = /^month:(\d{4}-\d{2})$/.exec(range);
  var monthKey = monthMatch ? monthMatch[1] : "";
  var codes = null;
  if (proto && proto !== "all") codes = CSV_PROTO_CODES[proto] || [];
  var out = [];
  for (var i = 0; i < arr.length; i++) {
    var it = arr[i];
    if (!it) continue;
    var ts = toFiniteNum(it.tsMs) || parseNameTs(it.name);
    if (cutoff > 0 && (ts <= 0 || ts < cutoff)) continue;
    if (monthKey) {
      var dk = sessionDateKey(it);
      if (dk.slice(0, 7) !== monthKey) continue;
    }
    if (codes) {
      if (!it.hasMeta) continue;
      var pc = Math.floor(toFiniteNum(it.protoCode));
      if (codes.indexOf(pc) < 0) continue;
    }
    if (q) {
      var hay = [
        String(it.name == null ? "" : it.name),
        sessionDateKey(it),
        String(it.protoLabel == null ? "" : it.protoLabel),
        String(it.userNote == null ? "" : it.userNote)
      ].join("\n").toLowerCase();
      if (hay.indexOf(q) < 0) continue;
    }
    out.push(it);
  }
  return out;
}

export function csvSessionSummary(item) {
  var it = item || {};
  var rows = Math.max(0, Math.floor(toFiniteNum(it.rows)));
  if (it.hasMeta && rows > 0) {
    var bits = [];
    bits.push(Math.round(toFiniteNum(it.startSoc)) + "% → " + Math.round(toFiniteNum(it.endSoc)) + "%");
    bits.push("峰值 " + toFiniteNum(it.peakW).toFixed(1) + "W");
    bits.push(toFiniteNum(it.peakTempC).toFixed(1) + "°C");
    var pl = String(it.protoLabel == null ? "" : it.protoLabel).trim();
    if (pl) bits.push(pl);
    return bits.join(" · ");
  }
  return rows + " 条采样";
}

export function csvFilterCountText(matched, total) {
  var m = Math.max(0, Math.floor(toFiniteNum(matched)));
  var t = Math.max(0, Math.floor(toFiniteNum(total)));
  return "匹配 " + m + " / 共 " + t + " 份";
}
