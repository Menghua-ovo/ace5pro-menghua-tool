/* 梦华萤律（Menghua Tempo）WebUI —— csv-compare 模块（V3.6.0 W1-B / F05）
 * 多会话同屏重叠 SOC 区间对比：勾选 2–3 份有效历史会话，按公共重叠 SOC 区间 [maxStart, minEnd]
 * 在同一 <svg> 画布叠加绘制功率 / 温度 / 电压折线。
 * 约束：零 HTML 字符串注入、零可见原生下拉、<svg> 显隐一律 setAttribute/removeAttribute("hidden")。
 */
import { $, execAsync, formatCmdError, isCmdOk, parseKV, sh, shQuote } from "./bridge.js";
import {
  appendCsvOptionContent,
  bindCsvFilterEvents,
  createCsvFilterEmptyButton,
  parseCsvPoints,
  renderCsvFilterControls,
  resolveCsvSeries,
  syncCsvFilterInput
} from "./sessions.js";
import { state } from "./state.js";
import { layerBackDropQuiet, layerBackPush, layerBackRequestClose, popModalFocus, pushModalFocus, syncScrollLock, toast } from "./ui-core.js";
import { defaultCsvFilter, filterCsvSessions, resetCsvFilter } from "./v353-w4-pure.js";
import {
  COMPARE_MAX_PICK,
  clipPointsToSoc,
  compareMetricValue,
  computeOverlapRange,
  isComparableSession,
  sessionSocRange
} from "./v360-pure.js";

export { COMPARE_MAX_PICK, clipPointsToSoc, compareMetricValue, computeOverlapRange, isComparableSession, sessionSocRange };

var SVG_NS = "http://www.w3.org/2000/svg";
var COMPARE_COLORS = ["var(--mx-primary)", "var(--mx-amber)", "var(--mx-green)"];
var COMPARE_METRIC_META = {
  power: { label: "功率", unit: "W", dec: 1 },
  temp: { label: "温度", unit: "°C", dec: 1 },
  vbat: { label: "电压", unit: "V", dec: 3 }
};
var COMPARE_MIN_ROWS = 20;

var cmpSelected = [];
var cmpMetric = "power";
var cmpSessions = [];
var cmpBusy = false;
var cmpFilter = defaultCsvFilter();

function svgNode(name, attrs, text) {
  var el = document.createElementNS(SVG_NS, name);
  if (attrs) {
    for (var k in attrs) {
      if (Object.prototype.hasOwnProperty.call(attrs, k)) el.setAttribute(k, String(attrs[k]));
    }
  }
  if (text !== undefined && text !== null) el.textContent = String(text);
  return el;
}

function svgClear(el) {
  while (el.firstChild) el.removeChild(el.firstChild);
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
    "stroke-linejoin": "round"
  }));
  span.appendChild(svg);
  return span;
}

/* ---------------- 选择弹层 ---------------- */
function renderCompareOptions() {
  var box = $("csvCompareOptions");
  if (!box) return;
  box.textContent = "";
  var all = Array.isArray(state.csvSessionsCache) ? state.csvSessionsCache : [];
  var comparable = all.filter(isComparableSession);
  var filtered = filterCsvSessions(comparable, cmpFilter, Date.now());
  renderCsvFilterControls("csvCompare", comparable, cmpFilter, filtered.length);
  if (!comparable.length) {
    var empty = document.createElement("div");
    empty.className = "empty-tip";
    empty.textContent = "暂无可对比的会话（需采样 ≥" + COMPARE_MIN_ROWS + " 条）";
    box.appendChild(empty);
    return;
  }
  if (!filtered.length) {
    box.appendChild(createCsvFilterEmptyButton(function () {
      resetCsvFilter(cmpFilter);
      syncCsvFilterInput("csvCompare", cmpFilter);
      renderCompareOptions();
    }));
    return;
  }
  var list = [];
  for (var i = 0; i < filtered.length && list.length < 30; i++) list.push(filtered[i]);
  for (var j = 0; j < list.length; j++) {
    var it = list[j];
    var picked = cmpSelected.indexOf(it.name) >= 0;
    var row = document.createElement("div");
    row.className = "mx-opt-row";
    var btn = document.createElement("button");
    btn.type = "button";
    btn.className = "mx-opt";
    btn.setAttribute("role", "checkbox");
    btn.setAttribute("aria-checked", picked ? "true" : "false");
    btn.setAttribute("data-cmp-file", it.name);

    btn.appendChild(svgCheckIcon());
    appendCsvOptionContent(btn, it);

    btn.addEventListener("click", function () {
      var nm = this.getAttribute("data-cmp-file");
      if (!nm) return;
      var idx = cmpSelected.indexOf(nm);
      if (idx >= 0) {
        cmpSelected.splice(idx, 1);
      } else {
        if (cmpSelected.length >= COMPARE_MAX_PICK) {
          toast("最多同时对比 " + COMPARE_MAX_PICK + " 份会话");
          return;
        }
        cmpSelected.push(nm);
      }
      this.setAttribute("aria-checked", cmpSelected.indexOf(nm) >= 0 ? "true" : "false");
    });
    row.appendChild(btn);
    box.appendChild(row);
  }
}

export function openCompareSheet() {
  var layer = $("csvCompareSheet");
  if (!layer) return;
  var all = Array.isArray(state.csvSessionsCache) ? state.csvSessionsCache : [];
  var valid = all.filter(isComparableSession);
  if (valid.length < 2) {
    toast("至少需要 2 份有效会话（采样 ≥" + COMPARE_MIN_ROWS + " 条）才能对比");
    return;
  }
  // 只保留仍存在的已选会话
  cmpSelected = cmpSelected.filter(function (nm) {
    for (var i = 0; i < valid.length; i++) if (valid[i].name === nm) return true;
    return false;
  });
  resetCsvFilter(cmpFilter);
  syncCsvFilterInput("csvCompare", cmpFilter);
  renderCompareOptions();
  var sheet = layer.querySelector(".mx-sheet");
  layer.hidden = false;
  layerBackPush("csvCompareSheet");
  layer.classList.add("is-open");
  if (sheet) sheet.classList.add("is-in");
  syncScrollLock();
  pushModalFocus(layer);
}

function hideCompareSheetDom() {
  var layer = $("csvCompareSheet");
  if (!layer) return;
  var sheet = layer.querySelector(".mx-sheet");
  layer.hidden = true;
  layer.classList.remove("is-open");
  if (sheet) sheet.classList.remove("is-in");
}

export function closeCompareSheet() {
  var layer = $("csvCompareSheet");
  if (!layer || layer.hidden) return;
  if (layerBackRequestClose("csvCompareSheet")) return;
  hideCompareSheetDom();
  popModalFocus(layer);
  syncScrollLock();
}

/* 同步切换到对比弹窗时静默收掉选择弹层（避免 history.back() 的 popstate 把刚打开的弹窗也关掉） */
function hideCompareSheetQuiet() {
  var layer = $("csvCompareSheet");
  if (!layer || layer.hidden) return;
  layerBackDropQuiet("csvCompareSheet");
  hideCompareSheetDom();
  popModalFocus(layer);
}

/* ---------------- 对比弹窗与 SVG 叠加绘制 ---------------- */
export function openCompareModal() {
  var bd = $("csvCompareModal");
  if (!bd) return;
  bd.hidden = false;
  layerBackPush("csvCompareModal");
  syncScrollLock();
  pushModalFocus(bd);
  renderCompareChart();
}

export function closeCompareModal() {
  var bd = $("csvCompareModal");
  if (!bd || bd.hidden) return;
  if (layerBackRequestClose("csvCompareModal")) return;
  bd.hidden = true;
  popModalFocus(bd);
  syncScrollLock();
}

function renderCompareLegend(lo, hi) {
  var box = $("csvCompareLegend");
  if (!box) return;
  box.textContent = "";
  for (var i = 0; i < cmpSessions.length; i++) {
    var s = cmpSessions[i];
    var item = document.createElement("span");
    item.className = "cc-legend-item";
    var dot = document.createElement("i");
    dot.className = "cc-legend-dot";
    dot.style.background = COMPARE_COLORS[i % COMPARE_COLORS.length];
    item.appendChild(dot);
    var txt = document.createElement("span");
    txt.textContent = s.name + "（SOC " + Math.round(s.startSoc) + "–" + Math.round(s.endSoc) + "%）";
    item.appendChild(txt);
    box.appendChild(item);
  }
  if (isFinite(lo) && isFinite(hi)) {
    var note = document.createElement("span");
    note.className = "cc-legend-range";
    note.textContent = "重叠区间 " + Math.round(lo) + "–" + Math.round(hi) + "%";
    box.appendChild(note);
  }
}

export function renderCompareChart() {
  var svg = $("csvCompareSvg");
  var emptyEl = $("csvCompareEmpty");
  var subEl = $("csvCompareSub");
  if (!svg) return;
  svgClear(svg);
  if (!cmpSessions.length) {
    svg.setAttribute("hidden", "");
    if (emptyEl) {
      emptyEl.hidden = false;
      emptyEl.textContent = "请先勾选 2–3 份会话";
    }
    renderCompareLegend(NaN, NaN);
    return;
  }
  var ov = computeOverlapRange(cmpSessions);
  if (!ov.ok) {
    svg.setAttribute("hidden", "");
    if (emptyEl) {
      emptyEl.hidden = false;
      var parts = [];
      for (var i = 0; i < cmpSessions.length; i++) {
        parts.push(cmpSessions[i].name + "（" + Math.round(cmpSessions[i].startSoc) + "–" + Math.round(cmpSessions[i].endSoc) + "%）");
      }
      emptyEl.textContent = "所选会话 SOC 区间没有公共重叠，无法同轴对比：" + parts.join("；");
    }
    if (subEl) subEl.textContent = "所选会话无公共重叠 SOC 区间";
    renderCompareLegend(NaN, NaN);
    return;
  }

  var metric = COMPARE_METRIC_META[cmpMetric] ? cmpMetric : "power";
  var meta = COMPARE_METRIC_META[metric];
  var W = 360, H = 198, padL = 34, padR = 10, padT = 16, padB = 24;
  var plotW = W - padL - padR, plotH = H - padT - padB;

  var series = [];
  var lo = Infinity, hi = -Infinity;
  for (var si = 0; si < cmpSessions.length; si++) {
    var pts = clipPointsToSoc(cmpSessions[si].points, ov.startSoc, ov.endSoc);
    if (pts.length < 2) continue;
    var vals = [];
    for (var pi = 0; pi < pts.length; pi++) {
      var v = compareMetricValue(pts[pi], metric);
      if (!isFinite(v)) continue;
      vals.push({ soc: Number(pts[pi].soc), value: v });
      if (v < lo) lo = v;
      if (v > hi) hi = v;
    }
    if (vals.length >= 2) series.push({ name: cmpSessions[si].name, vals: vals, color: COMPARE_COLORS[si % COMPARE_COLORS.length] });
  }

  if (!series.length) {
    svg.setAttribute("hidden", "");
    if (emptyEl) {
      emptyEl.hidden = false;
      emptyEl.textContent = "重叠区间内有效采样点不足，无法绘制曲线";
    }
    renderCompareLegend(ov.startSoc, ov.endSoc);
    return;
  }
  svg.removeAttribute("hidden");
  if (emptyEl) emptyEl.hidden = true;

  if (Math.abs(hi - lo) < 1e-6) { hi = lo + (metric === "vbat" ? 0.1 : (metric === "temp" ? 2 : 5)); }
  var span = hi - lo;
  var socSpan = ov.endSoc - ov.startSoc || 1;

  // 背景网格与纵轴刻度
  for (var g = 0; g <= 4; g++) {
    var gy = padT + (g / 4) * plotH;
    svg.appendChild(svgNode("line", {
      x1: padL, y1: gy.toFixed(1), x2: W - padR, y2: gy.toFixed(1),
      stroke: "var(--mx-border)", "stroke-width": 1
    }));
    svg.appendChild(svgNode("text", {
      x: padL - 4, y: (gy + 3).toFixed(1), "text-anchor": "end",
      fill: "var(--mx-text-muted)", "font-size": 8
    }, (lo + span * (4 - g) / 4).toFixed(meta.dec)));
  }

  // 多条折线：横轴 SOC% 对齐
  for (var li = 0; li < series.length; li++) {
    var s = series[li];
    var dpath = "";
    for (var k = 0; k < s.vals.length; k++) {
      var x = padL + ((s.vals[k].soc - ov.startSoc) / socSpan) * plotW;
      var y = padT + plotH * (1 - (s.vals[k].value - lo) / span);
      dpath += (k === 0 ? "M" : " L") + x.toFixed(1) + "," + y.toFixed(1);
    }
    svg.appendChild(svgNode("path", {
      d: dpath, fill: "none", stroke: s.color,
      "stroke-width": 1.9, "stroke-linejoin": "round", "stroke-linecap": "round"
    }));
  }

  // 横轴标签
  svg.appendChild(svgNode("text", {
    x: padL, y: H - 6, "text-anchor": "start", fill: "var(--mx-text-muted)", "font-size": 9
  }, Math.round(ov.startSoc) + "%"));
  svg.appendChild(svgNode("text", {
    x: padL + plotW / 2, y: H - 6, "text-anchor": "middle", fill: "var(--mx-text-muted)", "font-size": 9
  }, Math.round((ov.startSoc + ov.endSoc) / 2) + "%"));
  svg.appendChild(svgNode("text", {
    x: W - padR, y: H - 6, "text-anchor": "end", fill: "var(--mx-text-muted)", "font-size": 9
  }, Math.round(ov.endSoc) + "%"));

  if (subEl) {
    subEl.textContent = "重叠 SOC 区间 " + Math.round(ov.startSoc) + "–" + Math.round(ov.endSoc) +
      "% · 指标 " + meta.label + "（" + meta.unit + "）· " + series.length + " 份会话";
  }
  renderCompareLegend(ov.startSoc, ov.endSoc);
}

export async function runCompare() {
  if (cmpBusy) return;
  if (cmpSelected.length < 2) {
    toast("请至少勾选 2 份会话");
    return;
  }
  if (cmpSelected.length > COMPARE_MAX_PICK) {
    toast("最多同时对比 " + COMPARE_MAX_PICK + " 份会话");
    return;
  }
  cmpBusy = true;
  try {
    var loaded = [];
    for (var i = 0; i < cmpSelected.length; i++) {
      var bn = cmpSelected[i];
      var res = await execAsync(sh("csv_read " + shQuote(bn)), 15000);
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        toast(formatCmdError(res, kv, "读取会话失败"));
        return;
      }
      var rows = String(kv._BODY || "").trim().split(/\r?\n/).filter(Boolean);
      var pts = parseCsvPoints(rows, resolveCsvSeries(kv));
      if (pts.length < 2) {
        toast("会话 " + bn + " 有效采样不足，无法对比");
        return;
      }
      var rg = sessionSocRange(pts);
      loaded.push({
        name: bn,
        points: pts,
        startSoc: rg.startSoc,
        endSoc: rg.endSoc
      });
    }
    cmpSessions = loaded;
    hideCompareSheetQuiet();
    openCompareModal();
  } finally {
    cmpBusy = false;
  }
}

export function bindCsvCompare() {
  bindCsvFilterEvents("csvCompare", cmpFilter, function () { renderCompareOptions(); });
  var openBtn = $("csvCompareOpenBtn");
  if (openBtn) openBtn.addEventListener("click", openCompareSheet);
  var runBtn = $("csvCompareRunBtn");
  if (runBtn) runBtn.addEventListener("click", function () { runCompare(); });
  var sheet = $("csvCompareSheet");
  if (sheet) {
    sheet.addEventListener("click", function (e) {
      var t = e.target;
      if (t && t.hasAttribute && t.hasAttribute("data-close")) closeCompareSheet();
    });
  }
  var closeBtn = $("csvCompareClose");
  if (closeBtn) closeBtn.addEventListener("click", closeCompareModal);
  var modal = $("csvCompareModal");
  if (modal) {
    modal.addEventListener("click", function (e) {
      if (e.target === modal) closeCompareModal();
    });
  }
  var metricBtns = document.querySelectorAll("[data-cmp-metric]");
  for (var i = 0; i < metricBtns.length; i++) {
    metricBtns[i].addEventListener("click", function () {
      var m = this.getAttribute("data-cmp-metric");
      if (!COMPARE_METRIC_META[m]) return;
      cmpMetric = m;
      for (var k = 0; k < metricBtns.length; k++) {
        var on = metricBtns[k].getAttribute("data-cmp-metric") === m;
        metricBtns[k].classList.toggle("active", on);
        metricBtns[k].setAttribute("aria-pressed", on ? "true" : "false");
      }
      renderCompareChart();
    });
  }
}

export function resetCompareSelection() {
  cmpSelected = [];
  cmpSessions = [];
}
