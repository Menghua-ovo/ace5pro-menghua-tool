/* 梦华萤律（Menghua Tempo）WebUI —— sessions 模块（由 webroot-src 构建为 webroot/app.js） */
import { CSV_SERIES_META, NOTE_EVENT_MAP, PROTO_MAP } from "./constants.js";
import { $, enqueueMutation, execAsync, formatCmdError, isCmdOk, isValidCsvName, num, parseKV, sh, shArgs, shQuote, valOr } from "./bridge.js";
import { hooks, runtime, setBusy, state } from "./state.js";
import { groupCsvSessionsByDate, parseCsvSessionLines } from "./strategy.js";
import {
  CSV_PROTO_PRESETS,
  CSV_RANGE_PRESETS,
  csvFilterCountText,
  csvSessionSummary,
  defaultCsvFilter,
  extractSessionMonths,
  filterCsvSessions,
  resetCsvFilter
} from "./v353-w4-pure.js";
import { dSvgRect, layerBackPush, layerBackRequestClose, openModal, popModalFocus, pushModalFocus, syncScrollLock, toast } from "./ui-core.js";
import { bookmarkKindLabel, parseBookmarks } from "./v360-pure.js";

var csvScrubEls = null;
var csvReadoutEls = null;
var csvSheetBusy = false;
var csvSheetTimer = null;

var csvLoadGen = 0;

var lastCsvListKey = null;
var csvFilter = defaultCsvFilter();
var csvFilterBound = false;

/* V3.0 阶段 E2：SVG 节点统一用 DOM API 构建，禁止 HTML 字符串注入。 */
var SVG_NS = "http://www.w3.org/2000/svg";

function svgNode(name, attrs, text) {
  var el = document.createElementNS(SVG_NS, name);
  if (attrs) {
    for (var k in attrs) {
      if (attrs.hasOwnProperty(k)) el.setAttribute(k, String(attrs[k]));
    }
  }
  if (text !== undefined && text !== null) el.textContent = String(text);
  return el;
}

function svgClear(el) {
  while (el.firstChild) el.removeChild(el.firstChild);
}

function svgEmptyText(el, x, y, msg) {
  svgClear(el);
  el.appendChild(svgNode("text", {
    x: x, y: y, "text-anchor": "middle", fill: "var(--mx-text-muted)", "font-size": 12
  }, msg));
}

function svgCheckIcon() {
  var span = document.createElement("span");
  span.className = "mx-opt__check";
  var svg = svgNode("svg", { viewBox: "0 0 26 26", "aria-hidden": "true" });
  svg.appendChild(svgNode("path", {
    d: "M5.061 13.464 L10.725 18.943 L20.429 7.429",
    fill: "none",
    stroke: "currentColor",
    "stroke-width": "3.25",
    "stroke-linecap": "round",
    "stroke-linejoin": "round",
    pathLength: "1"
  }));
  span.appendChild(svg);
  return span;
}

function svgTrashIcon() {
  var svg = svgNode("svg", {
    viewBox: "0 0 24 24",
    fill: "none",
    stroke: "currentColor",
    "stroke-width": "2",
    "stroke-linecap": "round",
    "stroke-linejoin": "round",
    "aria-hidden": "true"
  });
  svg.appendChild(svgNode("polyline", { points: "3 6 5 6 21 6" }));
  svg.appendChild(svgNode("path", { d: "M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6" }));
  svg.appendChild(svgNode("path", { d: "M10 11v6" }));
  svg.appendChild(svgNode("path", { d: "M14 11v6" }));
  svg.appendChild(svgNode("path", { d: "M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2" }));
  return svg;
}

function renderCsvStatsCells(pairs) {
  var statsHost = $("csvStats");
  if (!statsHost) return;
  statsHost.textContent = "";
  for (var i = 0; i < pairs.length; i++) {
    var cell = document.createElement("div");
    cell.className = "csv-stat-cell";
    var sp = document.createElement("span");
    sp.textContent = pairs[i][0];
    var b = document.createElement("b");
    b.textContent = pairs[i][1];
    cell.appendChild(sp);
    cell.appendChild(b);
    statsHost.appendChild(cell);
  }
}

function resetCsvUiEmpty(msg) {
  csvLoadGen++;
  state.csvDetail = null;
  state.csvPoints = [];
  renderCsvStatsCells([
    ["采样点数", "—"],
    ["峰值功率", "—"],
    ["峰值温度", "—"],
    ["协议与计时", "—"]
  ]);
  if ($("csvSvg")) {
    svgEmptyText($("csvSvg"), 170, 62, msg || "暂无充电会话记录");
  }
}

function updateCsvActionButtons(hasCsv) {
  if ($("exportCsvBtn")) $("exportCsvBtn").disabled = !hasCsv;
  if ($("deleteCsvBtn")) $("deleteCsvBtn").disabled = !hasCsv;
}

function renderCsvSelectFromLinesRaw(csvLines, key) {
  var sel = $("csvSelect");
  var prevVal = sel.value;
  if (key === lastCsvListKey && sel.options.length > 0) {
    updateCsvActionButtons(!!prevVal);
    return prevVal;
  }
  lastCsvListKey = key;

  sel.textContent = "";
  for (var j = 0; j < csvLines.length; j++) {
    var parts = csvLines[j].slice(4).split("|");
    var opt = document.createElement("option");
    opt.value = parts[0];
    opt.textContent = parts[0] + " (" + (parts[1] || 0) + " 行)";
    sel.appendChild(opt);
  }
  if (csvLines.length > 0) {
    if (prevVal) {
      for (var k = 0; k < sel.options.length; k++) {
        if (sel.options[k].value === prevVal) { sel.value = prevVal; break; }
      }
    }
    updateCsvActionButtons(true);
    return sel.value;
  }
  var emptyOpt = document.createElement("option");
  emptyOpt.value = "";
  emptyOpt.textContent = "暂无充电 CSV 记录";
  sel.appendChild(emptyOpt);
  updateCsvActionButtons(false);
  resetCsvUiEmpty();
  return "";
}

function fillCsvFilterChipGroup(host, presets, activeValue, attr) {
  if (!host) return;
  host.textContent = "";
  for (var i = 0; i < presets.length; i++) {
    var p = presets[i];
    var btn = document.createElement("button");
    btn.type = "button";
    btn.className = "chip-btn" + (p.value === activeValue ? " active" : "");
    btn.textContent = p.label;
    btn.setAttribute(attr, p.value);
    btn.setAttribute("aria-pressed", p.value === activeValue ? "true" : "false");
    host.appendChild(btn);
  }
}

export function renderCsvFilterControls(prefix, baseList, filter, matchedCount) {
  var base = Array.isArray(baseList) ? baseList : [];
  var f = filter || defaultCsvFilter();
  var months = extractSessionMonths(base, 6);
  var monthSet = {};
  for (var mi = 0; mi < months.length; mi++) monthSet[months[mi].value] = true;
  if (String(f.range || "").indexOf("month:") === 0 && !monthSet[f.range]) f.range = "all";
  var rangePresets = CSV_RANGE_PRESETS.slice();
  for (var mj = 0; mj < months.length; mj++) {
    rangePresets.push({ value: months[mj].value, label: months[mj].label });
  }
  fillCsvFilterChipGroup($(prefix + "FilterRange"), rangePresets, f.range, "data-csv-range");
  fillCsvFilterChipGroup($(prefix + "FilterProto"), CSV_PROTO_PRESETS, f.proto, "data-csv-proto");
  var countEl = $(prefix + "FilterCount");
  if (countEl) countEl.textContent = csvFilterCountText(matchedCount, base.length);
}

export function syncCsvFilterInput(prefix, filter) {
  var input = $(prefix + "FilterSearch");
  if (input) input.value = String(filter && filter.query != null ? filter.query : "");
}

export function bindCsvFilterEvents(prefix, filter, onChange) {
  var search = $(prefix + "FilterSearch");
  if (search && search.getAttribute("data-csv-filter-bound") !== "1") {
    search.setAttribute("data-csv-filter-bound", "1");
    search.addEventListener("input", function () {
      filter.query = String(this.value || "");
      if (typeof onChange === "function") onChange();
    });
  }
  var rangeHost = $(prefix + "FilterRange");
  if (rangeHost && rangeHost.getAttribute("data-csv-filter-bound") !== "1") {
    rangeHost.setAttribute("data-csv-filter-bound", "1");
    rangeHost.addEventListener("click", function (e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-csv-range]") : null;
      if (!btn || !rangeHost.contains(btn)) return;
      filter.range = btn.getAttribute("data-csv-range") || "all";
      if (typeof onChange === "function") onChange();
    });
  }
  var protoHost = $(prefix + "FilterProto");
  if (protoHost && protoHost.getAttribute("data-csv-filter-bound") !== "1") {
    protoHost.setAttribute("data-csv-filter-bound", "1");
    protoHost.addEventListener("click", function (e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-csv-proto]") : null;
      if (!btn || !protoHost.contains(btn)) return;
      filter.proto = btn.getAttribute("data-csv-proto") || "all";
      if (typeof onChange === "function") onChange();
    });
  }
}

export function createCsvFilterEmptyButton(onClear) {
  var btn = document.createElement("button");
  btn.type = "button";
  btn.className = "csv-filter-empty";
  btn.textContent = "无匹配的充电会话，点此清空筛选";
  btn.addEventListener("click", function () {
    if (typeof onClear === "function") onClear();
  });
  return btn;
}

export function appendCsvOptionContent(btn, it) {
  var optText = document.createElement("span");
  optText.className = "mx-opt__text";
  var optTitle = document.createElement("span");
  optTitle.className = "mx-opt__title";
  optTitle.textContent = it && it.name != null ? String(it.name) : "";
  var optSummary = document.createElement("span");
  optSummary.className = "mx-opt__summary";
  optSummary.textContent = csvSessionSummary(it);
  optText.appendChild(optTitle);
  optText.appendChild(optSummary);
  var note = it && it.userNote != null ? String(it.userNote).trim() : "";
  if (note) {
    var chip = document.createElement("span");
    chip.className = "csv-note-chip";
    chip.textContent = "📝 " + note;
    optText.appendChild(chip);
  }
  btn.appendChild(optText);
}

function renderCsvOptions() {
  var box = $("csvOptions");
  if (!box) return;
  box.textContent = "";
  var all = Array.isArray(state.csvSessionsCache) ? state.csvSessionsCache : [];
  var matched = filterCsvSessions(all, csvFilter, Date.now());
  renderCsvFilterControls("csv", all, csvFilter, matched.length);
  if (!all.length) return;
  if (!matched.length) {
    box.appendChild(createCsvFilterEmptyButton(function () {
      resetCsvFilter(csvFilter);
      syncCsvFilterInput("csv", csvFilter);
      renderCsvOptions();
    }));
    return;
  }
  var sel = $("csvSelect");
  var current = sel ? sel.value : "";
  var groups = groupCsvSessionsByDate(matched);
  for (var gi = 0; gi < groups.length; gi++) {
    var grp = groups[gi];
    var gHead = document.createElement("div");
    gHead.className = "csv-date-group-head";
    gHead.textContent = grp.label + "（" + grp.items.length + " 份）";
    box.appendChild(gHead);
    for (var i = 0; i < grp.items.length; i++) {
      var it = grp.items[i];
      var nm = it.name;
      var rowWrap = document.createElement("div");
      rowWrap.className = "mx-opt-row";
      var btn = document.createElement("button");
      btn.type = "button";
      btn.className = "mx-opt";
      btn.setAttribute("role", "option");
      btn.setAttribute("data-v", nm);
      btn.setAttribute("aria-selected", nm === current ? "true" : "false");
      btn.appendChild(svgCheckIcon());
      appendCsvOptionContent(btn, it);
      btn.addEventListener("click", function () {
        var v = this.getAttribute("data-v");
        var s = $("csvSelect");
        if (s) s.value = v;
        markCsvSelected();
        closeCsvSheet();
        loadCsvData(v);
      });
      var delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "mx-opt__del";
      delBtn.setAttribute("data-del", nm);
      delBtn.setAttribute("aria-label", "删除 " + nm);
      delBtn.setAttribute("title", "删除此记录");
      delBtn.appendChild(svgTrashIcon());
      delBtn.addEventListener("click", function (ev) {
        ev.stopPropagation();
        var targetFile = this.getAttribute("data-del");
        requestDeleteCsv(targetFile);
      });
      rowWrap.appendChild(btn);
      rowWrap.appendChild(delBtn);
      box.appendChild(rowWrap);
    }
  }
}

function updateCsvSessionNote(name, note) {
  var list = Array.isArray(state.csvSessionsCache) ? state.csvSessionsCache : [];
  for (var i = 0; i < list.length; i++) {
    if (list[i] && list[i].name === name) {
      list[i].userNote = String(note == null ? "" : note);
      break;
    }
  }
}

export function bindCsvFilterBar() {
  if (csvFilterBound) return;
  bindCsvFilterEvents("csv", csvFilter, function () { renderCsvOptions(); });
  csvFilterBound = true;
}

function syncCsvSheet(csvLines, metaLines, current) {
  var list = parseCsvSessionLines(csvLines.concat(metaLines || []));
  var i;
  state.csvSessionsCache = list;
  renderCsvOptions();
  var lbl = $("csvSelectValue");
  if (lbl) lbl.textContent = current || "暂无会话";
  var sm = $("csvSelectSummary");
  if (sm) {
    var cur = null;
    for (i = 0; i < list.length; i++) if (list[i].name === current) cur = list[i];
    sm.textContent = cur
      ? ((cur.rows || 0) + " 条采样 · 共 " + list.length + " 份会话")
      : "暂无充电会话记录；插入充电器持续充电后自动生成首条记录";
  }
  return current || "";
}

function markCsvSelected() {
  var sel = $("csvSelect");
  var cur = sel ? sel.value : "";
  var box = $("csvOptions");
  if (!box) return;
  var opts = box.querySelectorAll(".mx-opt");
  for (var i = 0; i < opts.length; i++) {
    opts[i].setAttribute("aria-selected", opts[i].getAttribute("data-v") === cur ? "true" : "false");
  }
  if ($("csvSelectValue")) $("csvSelectValue").textContent = cur || "—";
}

export function openCsvSheet() {
  if (csvSheetBusy) return;
  var layer = $("csvSheet");
  var all = Array.isArray(state.csvSessionsCache) ? state.csvSessionsCache : [];
  if (!layer || !$("csvOptions") || !all.length) { toast("暂无充电会话记录"); return; }
  resetCsvFilter(csvFilter);
  syncCsvFilterInput("csv", csvFilter);
  renderCsvOptions();
  var sheet = layer.querySelector(".mx-sheet");
  var wasHidden = layer.hidden;
  if (csvSheetTimer) { clearTimeout(csvSheetTimer); csvSheetTimer = null; }
  layer.classList.remove("is-open");
  sheet.classList.remove("is-in", "is-out");
  markCsvSelected();
  layer.hidden = false;
  if (wasHidden) layerBackPush("csvSheet");
  $("csvSelectTrigger").setAttribute("aria-expanded", "true");
  syncScrollLock();
  pushModalFocus(layer);
  var started = false;
  function startAnim() {
    if (started) return;
    started = true;
    layer.classList.add("is-open");
    sheet.classList.add("is-in");
    var cur = $("csvOptions").querySelector('[aria-selected="true"]');
    if (cur && cur.scrollIntoView) cur.scrollIntoView({ block: "center" });
  }
  requestAnimationFrame(function () { requestAnimationFrame(startAnim); });
  csvSheetTimer = setTimeout(startAnim, 32);
}

export function closeCsvSheet() {
  var layer = $("csvSheet");
  if (!layer || layer.hidden || csvSheetBusy) return;
  if (layerBackRequestClose("csvSheet")) return;
  csvSheetBusy = true;
  if (csvSheetTimer) { clearTimeout(csvSheetTimer); csvSheetTimer = null; }
  var sheet = layer.querySelector(".mx-sheet");
  sheet.classList.remove("is-in");
  sheet.classList.add("is-out");
  layer.classList.remove("is-open");
  setTimeout(function () {
    layer.hidden = true;
    sheet.classList.remove("is-out");
    if ($("csvSelectTrigger")) $("csvSelectTrigger").setAttribute("aria-expanded", "false");
    csvSheetBusy = false;
    popModalFocus(layer);
    syncScrollLock();
  }, 270);
}

export function renderCsvSelectFromLines(lines) {
  var csvLines = [];
  var metaLines = [];
  for (var i = 0; i < lines.length; i++) {
    if (lines[i].indexOf("CSV=") === 0) csvLines.push(lines[i]);
    else if (lines[i].indexOf("CSVMETA=") === 0) metaLines.push(lines[i]);
  }
  var key = csvLines.join("\n") + "\n--\n" + metaLines.join("\n");
  var sel = $("csvSelect");
  var unchanged = (key === lastCsvListKey && sel && sel.options.length > 0);
  var v = renderCsvSelectFromLinesRaw(csvLines, key);
  if (!unchanged) {
    syncCsvSheet(csvLines, metaLines, v);
  } else {
    markCsvSelected();
  }
  return v;
}

function pad2(n) {
  return n < 10 ? "0" + n : String(n);
}

function fmtClock(tsSec, withDate) {
  var t = Number(tsSec);
  if (!isFinite(t) || t <= 0) return "—";
  if (t < 1000000000) return fmtDuration(Math.round(t));
  var d = new Date(t * 1000);
  if (isNaN(d.getTime())) return "—";
  var hm = pad2(d.getHours()) + ":" + pad2(d.getMinutes()) + ":" + pad2(d.getSeconds());
  return withDate ? (pad2(d.getMonth() + 1) + "-" + pad2(d.getDate()) + " " + hm) : hm;
}

function fmtDuration(sec) {
  var s = Math.max(0, Math.round(Number(sec) || 0));
  var h = Math.floor(s / 3600);
  var m = Math.floor((s % 3600) / 60);
  var r = s % 60;
  if (h > 0) return h + "h " + pad2(m) + "m";
  if (m > 0) return m + "m " + pad2(r) + "s";
  return r + "s";
}

/* 功率换算的电芯串联数：优先 csv_read 返回的 CELL_SERIES，其次 state.status.CELL_SERIES，缺失回退 2S */
export function resolveCsvSeries(kv) {
  var cand = kv && kv.CELL_SERIES;
  if (cand === undefined || cand === null || cand === "") {
    cand = state.status && state.status.CELL_SERIES;
  }
  var n = Number(cand);
  return (n === 1 || n === 2) ? n : 2;
}

export function parseCsvPoints(rows, series) {
  var s = (series === 1 || series === 2) ? series : 2;
  var out = [];
  for (var i = 0; i < rows.length; i++) {
    var c = rows[i].split(",");
    var s0 = String(c[0] || "").trim(), s1 = String(c[1] || "").trim(), s2 = String(c[2] || "").trim();
    if (!/^[0-9]+(\.[0-9]+)?$/.test(s0) || !/^[0-9]+$/.test(s1) || !/^[0-9]+$/.test(s2)) continue;
    if (Number(s2) <= 0) continue;
    var vb = num(c[2], 0);
    var ib = Math.abs(num(c[3], 0));
    out.push({
      ts: num(c[0], 0),
      soc: num(c[1], 0),
      vbat: vb,
      ibat: ib,
      temp: num(c[4], 0) / 10,
      vbus: num(c[5], 0),
      chgtype: String(c[6] || "").trim(),
      target: num(c[7], 0),
      note: c.length > 8 ? c.slice(8).join(",").trim() : "",
      power: (s * vb * ib) / 1000000
    });
  }
  return out;
}

/* V3.6.0 W1-B / F05：自动事件书签与用户备注（解析纯函数在 v360-pure.js；旧后端缺字段时静默为空） */
export function renderCsvBookmarks() {
  var box = $("csvBookmarks");
  if (!box) return;
  var detail = state.csvDetail;
  var list = detail && Array.isArray(detail.bookmarks) ? detail.bookmarks : [];
  box.textContent = "";
  if (!list.length) {
    box.hidden = true;
    return;
  }
  box.removeAttribute("hidden");
  var head = document.createElement("span");
  head.className = "csv-bm-head";
  head.textContent = "自动事件书签";
  box.appendChild(head);
  for (var i = 0; i < list.length; i++) {
    var bm = list[i];
    var chip = document.createElement("span");
    chip.className = "csv-bm-chip";
    var bits = [bm.ts > 0 ? fmtClock(bm.ts, false).slice(0, 5) : "—"];
    if (isFinite(bm.soc)) bits.push(Math.round(bm.soc) + "%");
    bits.push(bookmarkKindLabel(bm.kind));
    if (bm.detail) bits.push(bm.detail);
    chip.textContent = bits.join(" · ");
    box.appendChild(chip);
  }
}

export function syncCsvNoteInput() {
  var input = $("csvNoteInput");
  if (!input) return;
  if (document.activeElement === input) return;
  var detail = state.csvDetail;
  input.value = detail && detail.userNote ? detail.userNote : "";
}

export function saveCsvNote() {
  var detail = state.csvDetail;
  var input = $("csvNoteInput");
  if (!detail || !detail.file) {
    toast("暂无可保存备注的会话");
    return;
  }
  if (!isValidCsvName(detail.file)) {
    toast("无效的记录文件名");
    return;
  }
  var note = input ? String(input.value || "").replace(/[\r\n]+/g, " ").trim() : "";
  if (note.length > 80) {
    toast("备注最多 80 个字符，请精简后再保存");
    return;
  }
  enqueueMutation(async function () {
    setBusy(true);
    try {
      var res = await execAsync(shArgs(["csv_note_set", detail.file, note]), 12000);
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        toast(formatCmdError(res, kv, "保存备注失败"));
        return;
      }
      detail.userNote = kv.NOTE !== undefined ? String(kv.NOTE || "") : note;
      if (input) input.value = detail.userNote;
      updateCsvSessionNote(detail.file, detail.userNote);
      renderCsvOptions();
      toast(detail.userNote ? "备注已保存" : "备注已清空");
    } finally {
      setBusy(false);
    }
  });
}

function getSeriesVal(pt, key) {
  if (key === "power") return pt.power;
  if (key === "current") return pt.ibat;
  if (key === "temp") return pt.temp;
  if (key === "soc") return pt.soc;
  return pt.vbat / 1000;
}

function createKvCell(label, valueText, subText) {
  var cell = document.createElement("div");
  cell.className = "kv-cell";
  var sp = document.createElement("span");
  sp.textContent = label;
  var b = document.createElement("b");
  b.textContent = valueText;
  cell.appendChild(sp);
  cell.appendChild(b);
  if (subText) {
    var sm = document.createElement("small");
    sm.textContent = subText;
    cell.appendChild(sm);
  }
  return cell;
}

function renderCsvDetailKpis(kv, points) {
  var grid = $("csvDetailGrid");
  if (!grid) return;
  grid.textContent = "";
  var proto = PROTO_MAP[kv.PROTO] || (kv.PROTO || "—");
  var durS = num(kv.DURATION_S, 0);
  var startSoc = num(kv.START_SOC, points.length ? points[0].soc : 0);
  var endSoc = num(kv.END_SOC, points.length ? points[points.length - 1].soc : 0);
  var dSoc = endSoc - startSoc;
  var ah = num(kv.CHARGE_AH, 0).toFixed(3);
  var wh = num(kv.CHARGE_WH, 0).toFixed(2);
  var minV = (num(kv.MIN_VBAT_MV, 0) / 1000).toFixed(2);
  var maxV = (num(kv.MAX_VBAT_MV, 0) / 1000).toFixed(2);
  var peakVbus = (num(kv.PEAK_VBUS_MV, 0) / 1000).toFixed(1);
  var fccRaw = kv.EST_FCC_AH || "NA";
  var fccVal = fccRaw !== "NA" ? ("~" + fccRaw + " Ah") : "样本不足";
  var cvSocRaw = kv.CV_ONLY_SOC || "NA";
  var cvShort = cvSocRaw !== "NA" ? (cvSocRaw + "%") : "—";
  var badRows = num(kv.BAD_ROWS, 0);

  grid.appendChild(createKvCell("充电耗时", fmtDuration(durS), proto + " · " + valOr(kv.ROWS, points.length) + " 采样点"));
  grid.appendChild(createKvCell("电量变化", startSoc + "% → " + endSoc + "%", "净充入 " + (dSoc >= 0 ? "+" : "") + dSoc + "%"));
  grid.appendChild(createKvCell("充入容量", ah + " Ah", "能量 " + wh + " Wh"));
  grid.appendChild(createKvCell("峰值功率", valOr(kv.PEAK_W, "0.0") + " W", "峰值电流 " + valOr(kv.PEAK_MA, "0") + " mA"));
  grid.appendChild(createKvCell("温度区间", valOr(kv.MIN_T, "0.0") + " – " + valOr(kv.PEAK_T, "0.0") + " ℃", minV + "–" + maxV + "V · VBUS ≤" + peakVbus + "V"));
  grid.appendChild(createKvCell("等效满充容量", fccVal, "保护 " + valOr(kv.PROTECT_HITS, 0) + " · TR " + valOr(kv.TIMER_DONE, 0) + " · CV " + cvShort + (badRows > 0 ? " · 跳 " + badRows : "")));
}

function niceCeil(v, steps) {
  for (var i = 0; i < steps.length; i++) { if (v <= steps[i]) return steps[i]; }
  var m = steps[steps.length - 1];
  return Math.ceil(v / m) * m;
}

// 多量纲策略：左轴为 2S 包功率(W)；其余指标归一化显示（电流 0~峰值档、温度 20℃ 档、SOC 0~100%、单芯电压 2.8~5.0V）
function buildScrubOverlay(svg) {
  var g = document.createElementNS("http://www.w3.org/2000/svg", "g");
  g.setAttribute("id", "csvScrubGroup");
  var line = document.createElementNS("http://www.w3.org/2000/svg", "line");
  line.setAttribute("stroke", "var(--mx-text-muted)");
  line.setAttribute("stroke-width", "1.2");
  line.setAttribute("stroke-dasharray", "3 2");
  line.style.display = "none";
  g.appendChild(line);
  var dots = {};
  for (var i = 0; i < CSV_SERIES_META.length; i++) {
    var k = CSV_SERIES_META[i].key;
    var cir = document.createElementNS("http://www.w3.org/2000/svg", "circle");
    cir.setAttribute("r", "3.6");
    cir.setAttribute("fill", CSV_SERIES_META[i].color);
    cir.setAttribute("stroke", "var(--mx-surface)");
    cir.setAttribute("stroke-width", "1.5");
    cir.style.display = "none";
    g.appendChild(cir);
    dots[k] = cir;
  }
  svg.appendChild(g);
  csvScrubEls = { g: g, line: line, dots: dots };
}

export function syncSeriesChipsUi() {
  var bar = $("csvSeriesBar");
  if (!bar) return;
  var btns = bar.querySelectorAll(".series-chip");
  for (var i = 0; i < btns.length; i++) {
    var k = btns[i].getAttribute("data-series");
    btns[i].classList.toggle("active", !!state.csvSeries[k]);
  }
}

function buildReadoutDom() {
  var box = $("csvDetailReadout");
  if (!box) return;
  box.textContent = "";
  var top = document.createElement("div");
  top.className = "readout-top";
  var timeEl = document.createElement("span");
  var noteEl = document.createElement("span");
  noteEl.className = "readout-note";
  noteEl.hidden = true;
  top.appendChild(timeEl);
  top.appendChild(noteEl);
  var metrics = document.createElement("div");
  metrics.className = "readout-metrics";
  var vals = {};
  var spec = [["power", "功率(包)", "W"], ["ibat", "电流", "mA"], ["vbat", "单芯电压", "V"], ["temp", "温度", "°C"], ["vbus", "VBUS", "V"], ["target", "目标电流", "mA"]];
  for (var i = 0; i < spec.length; i++) {
    var wrap = document.createElement("span");
    var em = document.createElement("span");
    em.className = "ro-k";
    em.textContent = spec[i][1] + " ";
    var b = document.createElement("b");
    wrap.appendChild(em);
    wrap.appendChild(b);
    metrics.appendChild(wrap);
    vals[spec[i][0]] = b;
  }
  box.appendChild(top);
  box.appendChild(metrics);
  csvReadoutEls = { box: box, timeEl: timeEl, noteEl: noteEl, vals: vals };
}

// 温度轴按 20℃ 档位吸附，避免小幅温升被拉满整个高度
function tempBucketDomain(points) {
  var lo = Infinity, hi = -Infinity;
  for (var i = 0; i < points.length; i++) {
    var v = points[i].temp;
    if (v < lo) lo = v;
    if (v > hi) hi = v;
  }
  if (!isFinite(lo) || !isFinite(hi)) return { lo: 20, hi: 60 };
  var a2 = Math.floor(lo / 20) * 20, b2 = Math.ceil(hi / 20) * 20;
  if (b2 - a2 < 20) b2 = a2 + 20;
  return { lo: a2, hi: b2 };
}

export function renderCsvDetailChart() {
  var svg = $("csvDetailSvg");
  if (!svg) return;
  var detail = state.csvDetail;
  var points = detail ? detail.points : [];
  var kv = detail ? detail.kv : {};
  if (!points.length) {
    runtime.csvDetailPlot = null;
    csvScrubEls = null;
    svgEmptyText(svg, 180, 102, "该会话暂无有效采样点");
    updateCsvScrubVisual();
    return;
  }
  var active = [];
  for (var si = 0; si < CSV_SERIES_META.length; si++) {
    if (state.csvSeries[CSV_SERIES_META[si].key]) active.push(CSV_SERIES_META[si]);
  }
  if (!active.length) active.push(CSV_SERIES_META[0]);

  var W = 360, H = 198, padL = 21, padR = 10, padT = 27, padB = 20;
  var plotW = W - padL - padR, plotH = H - padT - padB;

  var maxP = 0, maxI = 0;
  for (var k = 0; k < points.length; k++) {
    if (points[k].power > maxP) maxP = points[k].power;
    if (points[k].ibat > maxI) maxI = points[k].ibat;
  }
  maxP = Math.max(maxP, num(kv.PEAK_W, 0));
  var axP = niceCeil(maxP * 1.06, [20, 30, 40, 60, 80, 100, 120, 140, 160, 200]);
  // SOC 固定 0~100%、单芯电压固定 2.8~5.0V、温度按 20℃ 档位、电流 0~niceCeil(峰值)
  var domains = {
    temp: tempBucketDomain(points),
    soc: { lo: 0, hi: 100 },
    vbat: { lo: 2.8, hi: 5.0 },
    current: { lo: 0, hi: niceCeil(Math.max(1000, maxI * 1.05), [2000, 4000, 6000, 8000, 10000, 12000, 14000]) }
  };

  var t0 = points[0].ts, t1 = points[points.length - 1].ts;
  var useTs = points.length > 1 && t1 > t0 && t0 > 0;
  var px = [], ysArr = {};
  for (var aj = 0; aj < active.length; aj++) ysArr[active[aj].key] = [];
  for (var p2 = 0; p2 < points.length; p2++) {
    var pt = points[p2];
    var rx = points.length === 1 ? 0.5 : (useTs ? ((pt.ts - t0) / (t1 - t0)) : (p2 / (points.length - 1)));
    rx = Math.max(0, Math.min(1, rx));
    var x = padL + rx * plotW;
    px.push(x);
    for (var aj2 = 0; aj2 < active.length; aj2++) {
      var mm = active[aj2], val, ry;
      if (mm.key === "power") { val = pt.power; ry = val / axP; }
      else { var d = domains[mm.key] || { lo: 0, hi: 1 }; val = getSeriesVal(pt, mm.key); ry = (val - d.lo) / (d.hi - d.lo || 1); }
      ry = Math.max(0, Math.min(1, ry));
      // 功率用整轴；其余系列在绘图区上方 92% 高度内展开（底部留 8% 缓冲）
      var yy2 = (mm.key === "power") ? (H - padB - ry * plotH) : (padT + (1 - ry) * plotH * 0.92);
      ysArr[mm.key].push(yy2);
    }
  }
  runtime.csvDetailPlot = { W: W, H: H, padL: padL, padR: padR, padT: padT, padB: padB, active: active, px: px, ys: ysArr, rect: null };

  svgClear(svg);
  for (var g2 = 0; g2 <= 4; g2++) {
    var gy = padT + (g2 / 4) * plotH;
    svg.appendChild(svgNode("line", {
      x1: padL, y1: gy.toFixed(1), x2: W - padR, y2: gy.toFixed(1),
      stroke: "var(--mx-border)", "stroke-width": 1
    }));
  }
  if (state.csvSeries.power) {
    for (var gl = 0; gl <= 4; gl++) {
      var lv = axP * (4 - gl) / 4;
      svg.appendChild(svgNode("text", {
        x: padL - 4, y: (padT + (gl / 4) * plotH + 3).toFixed(1),
        "text-anchor": "end", fill: "var(--mx-text-muted)", "font-size": 9
      }, Math.round(lv)));
    }
    svg.appendChild(svgNode("text", {
      x: 2, y: 9, "text-anchor": "start", fill: "var(--mx-text-muted)",
      "font-size": 9, "font-weight": 600
    }, "功率 W"));
  }

  // 后端已按极值+事件保真降采样（<=160 点）。
  // 用 Catmull-Rom 转三次贝塞尔，避免扎眼的折线；点数多时张力取 1.0 足够顺滑又不过冲。
  for (var ci = 0; ci < active.length; ci++) {
    var m2 = active[ci];
    var xs2 = px, ys2 = ysArr[m2.key];
    var n2 = xs2.length;
    if (n2 === 0) continue;
    if (n2 === 1) {
      svg.appendChild(svgNode("circle", {
        cx: xs2[0].toFixed(1), cy: ys2[0].toFixed(1), r: 2, fill: m2.color
      }));
      continue;
    }
    var dpath = "M" + xs2[0].toFixed(1) + "," + ys2[0].toFixed(1);
    for (var ii = 0; ii < n2 - 1; ii++) {
      var p0x = (ii > 0) ? xs2[ii - 1] : xs2[ii];
      var p0y = (ii > 0) ? ys2[ii - 1] : ys2[ii];
      var p1x = xs2[ii], p1y = ys2[ii];
      var p2x = xs2[ii + 1], p2y = ys2[ii + 1];
      var p3x = (ii + 2 < n2) ? xs2[ii + 2] : p2x;
      var p3y = (ii + 2 < n2) ? ys2[ii + 2] : p2y;
      var c1x = p1x + (p2x - p0x) / 6;
      var c1y = p1y + (p2y - p0y) / 6;
      var c2x = p2x - (p3x - p1x) / 6;
      var c2y = p2y - (p3y - p1y) / 6;
      dpath += " C" + c1x.toFixed(1) + "," + c1y.toFixed(1) +
               " " + c2x.toFixed(1) + "," + c2y.toFixed(1) +
               " " + p2x.toFixed(1) + "," + p2y.toFixed(1);
    }
    svg.appendChild(svgNode("path", {
      d: dpath, fill: "none", stroke: m2.color,
      "stroke-width": m2.key === "power" ? 1.7 : 1.2,
      "stroke-linejoin": "round", "stroke-linecap": "round"
    }));
  }

  // 各系列最高/最低点标注（带简易碰撞检测顺移，避免文字重叠）
  var placed = [];
  for (var ti = 0; ti < active.length; ti++) {
    var mm2 = active[ti];
    var hiIdx = -1, loIdx = -1, hiV = -Infinity, loV = Infinity;
    for (var qi = 0; qi < points.length; qi++) {
      var qv = getSeriesVal(points[qi], mm2.key);
      if (qv > hiV) { hiV = qv; hiIdx = qi; }
      if (qv < loV) { loV = qv; loIdx = qi; }
    }
    var tagAt = function (idx2, isMax) {
      if (idx2 < 0 || ysArr[mm2.key][idx2] === undefined) return;
      var yy = ysArr[mm2.key][idx2];
      var v = getSeriesVal(points[idx2], mm2.key);
      var txt = mm2.key === "power" ? v.toFixed(1) + "W"
        : mm2.key === "current" ? Math.round(v) + "mA"
        : mm2.key === "temp" ? v.toFixed(1) + "℃"
        : mm2.key === "soc" ? Math.round(v) + "%"
        : v.toFixed(3) + "V";
      svg.appendChild(svgNode("circle", {
        cx: px[idx2].toFixed(1), cy: yy.toFixed(1), r: 2.4, fill: mm2.color
      }));
      var tx = Math.max(padL + 20, Math.min(W - padR - 18, px[idx2]));
      var topL = padT + 4, botL = H - padB + 2;
      var ty = isMax ? (yy - 5) : (yy + 9);
      for (var attempt = 0; attempt < 4; attempt++) {
        var clash = false;
        for (var qq = 0; qq < placed.length; qq++) {
          if (Math.abs(placed[qq].y - ty) < 8 && Math.abs(placed[qq].x - tx) < 46) { clash = true; break; }
        }
        if (!clash) break;
        ty += isMax ? -9 : 9;
      }
      if (ty > botL) ty = yy - 5;
      if (ty < topL) ty = yy + 9;
      ty = Math.max(topL, Math.min(botL, ty));
      placed.push({ x: tx, y: ty });
      svg.appendChild(svgNode("text", {
        x: tx.toFixed(1), y: ty.toFixed(1), "text-anchor": "middle",
        fill: mm2.color, "font-size": 8, "font-weight": 700
      }, txt));
    };
    tagAt(hiIdx, true);
    if (loIdx !== hiIdx) tagAt(loIdx, false);
  }

  var xShort = (t1 - t0) < 120;
  var fmtX = function (ts) { var s = fmtClock(ts, false); return xShort ? s : s.slice(0, 5); };
  svg.appendChild(svgNode("text", {
    x: padL, y: H - 5, "text-anchor": "start",
    fill: "var(--mx-text-muted)", "font-size": 9.5
  }, fmtX(t0)));
  if (points.length > 2) {
    var midTs = useTs ? (t0 + (t1 - t0) * 0.5) : points[Math.floor(points.length / 2)].ts;
    svg.appendChild(svgNode("text", {
      x: (padL + plotW / 2).toFixed(1), y: H - 5, "text-anchor": "middle",
      fill: "var(--mx-text-muted)", "font-size": 9.5
    }, fmtX(midTs)));
  }
  svg.appendChild(svgNode("text", {
    x: W - padR, y: H - 5, "text-anchor": "end",
    fill: "var(--mx-text-muted)", "font-size": 9.5
  }, fmtX(t1)));

  if ($("csvAxisNote")) {
    var parts = [];
    if (state.csvSeries.power) parts.push("功率 0–" + axP + "W");
    if (state.csvSeries.current) {
      var hiI = Math.round(domains.current.hi);
      var iTxt = hiI >= 1000 ? ((hiI / 1000).toFixed(hiI % 1000 === 0 ? 0 : 1) + "A") : (hiI + "mA");
      parts.push("电流 0–" + iTxt);
    }
    if (state.csvSeries.temp) parts.push("温度 " + domains.temp.lo + "–" + domains.temp.hi + "℃");
    if (state.csvSeries.soc) parts.push("SOC 0–100%");
    if (state.csvSeries.vbat) parts.push("单芯 2.8–5.0V");
    $("csvAxisNote").textContent = "量程：" + parts.join(" · ");
  }

  buildScrubOverlay(svg);
}

export function updateCsvScrubVisual() {
  var els = csvScrubEls;
  if (!els) { renderCsvDetailReadout(); return; }
  var plot = runtime.csvDetailPlot;
  var idx = state.csvScrubIdx;
  if (!plot || idx === null || idx < 0 || idx >= plot.px.length) {
    els.line.style.display = "none";
    for (var dk in els.dots) if (els.dots.hasOwnProperty(dk)) els.dots[dk].style.display = "none";
    renderCsvDetailReadout();
    return;
  }
  var xv = plot.px[idx];
  els.line.setAttribute("x1", xv.toFixed(1));
  els.line.setAttribute("x2", xv.toFixed(1));
  els.line.setAttribute("y1", plot.padT);
  els.line.setAttribute("y2", plot.H - plot.padB);
  els.line.style.display = "";
  var act = {};
  for (var i = 0; i < plot.active.length; i++) act[plot.active[i].key] = 1;
  for (var k2 in els.dots) {
    if (!els.dots.hasOwnProperty(k2)) continue;
    if (act[k2] && plot.ys[k2] && plot.ys[k2][idx] !== undefined) {
      els.dots[k2].setAttribute("cx", xv.toFixed(1));
      els.dots[k2].setAttribute("cy", plot.ys[k2][idx].toFixed(1));
      els.dots[k2].style.display = "";
    } else {
      els.dots[k2].style.display = "none";
    }
  }
  renderCsvDetailReadout();
}

function friendlyNote(note) {
  var raw = String(note || "").trim();
  if (!raw) return "";
  var out = [];
  if (NOTE_EVENT_MAP[raw]) {
    return NOTE_EVENT_MAP[raw];
  }
  for (var k in NOTE_EVENT_MAP) {
    if (NOTE_EVENT_MAP.hasOwnProperty(k) && raw.indexOf(k) === 0 && (raw.length === k.length || /[\s:(]/.test(raw.charAt(k.length)))) {
      out.push(NOTE_EVENT_MAP[k]);
      break;
    }
  }
  var mAdj = /adj=(-?\d+)/.exec(raw);
  var mErr = /err=(-?\d+)/.exec(raw);
  if (mAdj) out.push("每拍调整 " + (Number(mAdj[1]) > 0 ? "+" : "") + mAdj[1] + "%");
  if (mErr) out.push("电压误差 " + mErr[1] + " mV");
  if (out.length) return out.join(" · ");
  return raw;
}

function renderCsvDetailReadout() {
  if (!csvReadoutEls) buildReadoutDom();
  var R = csvReadoutEls;
  if (!R) return;
  var detail = state.csvDetail;
  var idx = state.csvScrubIdx;
  if (!detail || !detail.points.length || idx === null || idx < 0 || idx >= detail.points.length) {
    R.box.classList.remove("active");
    R.timeEl.textContent = "触摸图表查看详细数据";
    R.noteEl.hidden = true;
    for (var z in R.vals) if (R.vals.hasOwnProperty(z)) R.vals[z].textContent = "—";
    return;
  }
  var pt = detail.points[idx];
  R.box.classList.add("active");
  R.timeEl.textContent = fmtClock(pt.ts, false) + " · SOC " + pt.soc + "% · " + (PROTO_MAP[pt.chgtype] || (pt.chgtype || "—"));
  if (pt._nf === undefined) pt._nf = friendlyNote(pt.note);
  R.noteEl.textContent = pt._nf;
  R.noteEl.hidden = !pt._nf;
  R.vals.power.textContent = pt.power.toFixed(1);
  R.vals.ibat.textContent = pt.ibat;
  R.vals.vbat.textContent = (pt.vbat / 1000).toFixed(3);
  R.vals.temp.textContent = pt.temp.toFixed(1);
  R.vals.vbus.textContent = (pt.vbus / 1000).toFixed(2);
  R.vals.target.textContent = pt.target;
}

export function openCsvModal() {
  var detail = state.csvDetail;
  if (!detail) {
    toast("暂无可分析的 CSV 会话");
    return;
  }
  var kv = detail.kv || {};
  var proto = PROTO_MAP[kv.PROTO] || (kv.PROTO || "—");
  var sClock = fmtClock(kv.START_TS, true);
  var eClock = fmtClock(kv.END_TS, false);
  $("csvModalKicker").textContent = "会话分析 · " + proto;
  if (sClock !== "—") {
    $("csvModalTitle").textContent = sClock + " – " + eClock;
    $("csvModalSub").textContent = detail.file;
  } else {
    $("csvModalTitle").textContent = detail.file;
    $("csvModalSub").textContent = fmtDuration(num(kv.DURATION_S, 0)) + " · " + valOr(kv.ROWS, detail.points.length) + " 采样点";
  }
  state.csvScrubIdx = null;
  syncSeriesChipsUi();
  renderCsvDetailKpis(kv, detail.points);
  renderCsvBookmarks();
  syncCsvNoteInput();
  try { renderCsvDetailChart(); } catch (e) { runtime.csvDetailPlot = null; }
  var bd = $("csvModalBackdrop");
  var wasHidden = bd.hidden;
  bd.hidden = false;
  if (wasHidden) layerBackPush("csvModal");
  syncScrollLock();
  pushModalFocus(bd);
}

export function closeCsvModal() {
  var bd = $("csvModalBackdrop");
  if (!bd || bd.hidden) return;
  if (layerBackRequestClose("csvModal")) return;
  if (bd) bd.hidden = true;
  runtime.csvScrubbing = false;
  runtime.scrubPending = false;
  if (runtime.csvDetailPlot) runtime.csvDetailPlot.rect = null;
  popModalFocus(bd);
  syncScrollLock();
}

export function scrubCsvAtClientX(clientX) {
  if (!runtime.csvDetailPlot || !runtime.csvDetailPlot.px || !runtime.csvDetailPlot.px.length) return;
  var svg = $("csvDetailSvg");
  if (!svg) return;
  var rect = runtime.csvDetailPlot.rect;
  if (!rect || !rect.width) { rect = dSvgRect(svg); runtime.csvDetailPlot.rect = rect; }
  if (!rect.width) return;
  var svgX = ((clientX - rect.left) / rect.width) * runtime.csvDetailPlot.W;
  var bestIdx = 0;
  var bestDist = Infinity;
  var pxs = runtime.csvDetailPlot.px;
  for (var i = 0; i < pxs.length; i++) {
    var d = Math.abs(pxs[i] - svgX);
    if (d < bestDist) {
      bestDist = d;
      bestIdx = i;
    }
  }
  if (state.csvScrubIdx !== bestIdx) {
    state.csvScrubIdx = bestIdx;
    updateCsvScrubVisual();
  }
}

export async function loadCsvData(filename) {
  if (!filename) return false;
  if (!isValidCsvName(filename)) {
    toast("无效的记录文件名");
    return false;
  }
  var myGen = ++csvLoadGen;
  var res = await execAsync(sh("csv_read " + shQuote(filename)));
  if (myGen !== csvLoadGen) return false;
  var kv = parseKV(res.out);
  if (!isCmdOk(res, kv)) {
    resetCsvUiEmpty("读取充电记录失败");
    toast(formatCmdError(res, kv, "读取充电记录失败"));
    return false;
  }

  var protoLabel = PROTO_MAP[kv.PROTO] || (kv.PROTO || "—");
  renderCsvStatsCells([
    ["采样点数", String(kv.ROWS || 0) + " 点"],
    ["峰值功率", String(kv.PEAK_W || "0.0") + " W"],
    ["峰值温度", String(kv.PEAK_T || "0.0") + " °C"],
    ["协议与计时", protoLabel + " · 重置 " + String(kv.TIMER_DONE || 0)]
  ]);

  var rows = String(kv._BODY || "").trim().split(/\r?\n/).filter(Boolean);
  var points = parseCsvPoints(rows, resolveCsvSeries(kv));
  state.csvDetail = {
    file: filename,
    kv: kv,
    points: points,
    bookmarks: parseBookmarks(kv),
    userNote: String(kv.USER_NOTE || "").trim()
  };
  state.csvPoints = points;
  renderCsvChart(points);
  var modal = $("csvModalBackdrop");
  if (modal && !modal.hidden) {
    openCsvModal();
  }
  return true;
}

export function requestDeleteCsv(filename) {
  if (state.busy) return;
  if (!filename || !isValidCsvName(filename)) {
    toast("暂无可删除的 CSV 记录");
    return;
  }
  openModal("删除充电记录", "确认永久删除 " + filename + "？此操作不可撤销。", function () {
    enqueueMutation(async function () {
      setBusy(true);
      try {
        var res = await execAsync(sh("csv_delete " + shQuote(filename)));
        var kv = parseKV(res.out);
        if (!isCmdOk(res, kv)) {
          toast(formatCmdError(res, kv, "删除记录失败"));
          return;
        }
        var sel = $("csvSelect");
        var curSelected = (sel && sel.value) || (state.csvDetail ? state.csvDetail.file : "");
        var isCurrent = (filename === curSelected) || !!(state.csvDetail && state.csvDetail.file === filename);
        lastCsvListKey = null;
        if (isCurrent) {
          closeCsvModal();
          closeCsvSheet();
          if (sel) sel.value = "";
          resetCsvUiEmpty();
          updateCsvActionButtons(false);
          if ($("csvSelectValue")) $("csvSelectValue").textContent = "—";
          if ($("csvSelectSummary")) $("csvSelectSummary").textContent = "暂无充电会话记录";
          await hooks.loadDiag(true);
        } else {
          var ok = await hooks.loadDiag(false);
          if (ok) {
            var nowSel = sel ? sel.value : "";
            if (!nowSel) {
              closeCsvModal();
              closeCsvSheet();
            } else if (nowSel !== curSelected) {
              await loadCsvData(nowSel);
            }
          }
        }
        toast("已删除记录: " + filename);
      } finally {
        setBusy(false);
      }
    });
  });
}

/* ---------------- 充电会话列表（迷你折线）---------------- */
export function renderCsvChart(points) {
  var svg = $("csvSvg");
  if (!svg) return;
  if (!points.length) {
    svgEmptyText(svg, 170, 62, "该会话暂无有效采样点");
    return;
  }
  var W = 340, H = 120, padL = 8, padR = 8, padT = 10, padB = 12;
  var pwrs = [], vbats = [], temps = [];
  for (var i = 0; i < points.length; i++) {
    pwrs.push(points[i].power);
    vbats.push(points[i].vbat / 1000);
    temps.push(points[i].temp);
  }
  var maxP = Math.max(10, Math.max.apply(null, pwrs) * 1.1);
  var minV = 3.2, maxV = 4.65;
  var minT = 20, maxT = 60;

  function mkLine(arr, lo, hi, color) {
    var pts = [];
    for (var j = 0; j < arr.length; j++) {
      var x = padL + (arr.length === 1 ? 0.5 : j / (arr.length - 1)) * (W - padL - padR);
      var ratio = (arr[j] - lo) / (hi - lo || 1);
      ratio = Math.max(0, Math.min(1, ratio));
      var y = H - padB - ratio * (H - padT - padB);
      pts.push(x.toFixed(1) + "," + y.toFixed(1));
    }
    return svgNode("polyline", {
      points: pts.join(" "), fill: "none", stroke: color,
      "stroke-width": 2, "stroke-linejoin": "round", "stroke-linecap": "round"
    });
  }

  svgClear(svg);
  svg.appendChild(svgNode("line", {
    x1: padL, y1: H - padB, x2: W - padR, y2: H - padB,
    stroke: "var(--mx-divider)", "stroke-width": 1
  }));
  svg.appendChild(mkLine(vbats, minV, maxV, "var(--mx-green)"));
  svg.appendChild(mkLine(temps, minT, maxT, "var(--mx-amber)"));
  svg.appendChild(mkLine(pwrs, 0, maxP, "var(--mx-primary)"));
}
