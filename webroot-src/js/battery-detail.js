/* 梦华萤律（Menghua Tempo）WebUI —— battery-detail 模块（V3.4.0 阶段 5B：第 20 独立二级页）
 * 仅使用安全 DOM API 构建视图与 SVG，纯只读展示电池健康度、容量对比、交叉参考、双电芯与历史趋势。
 */
import { $, execAsync, isCmdOk, num, onEl, parseKV, sh } from "./bridge.js";
import { hooks, state } from "./state.js";
import { buildBatteryHistorySeries, formatClockHm, formatHealthTextReport, formatTrueHealthSummary, parseCsvSessionLines, resolveShutdownView } from "./strategy.js";
import { openSubpage } from "./subpages.js";
import { createInlineNotice, toast } from "./ui-core.js";
import { renderHealthBasis, renderHealthShareArea } from "./health-card.js";

var SVG_NS = "http://www.w3.org/2000/svg";
var bdCsvLoadPromise = null;
var bdCsvListSynced = false;

function svgEl(tag, attrs, text) {
  var el = document.createElementNS(SVG_NS, tag);
  if (attrs) {
    for (var k in attrs) {
      if (Object.prototype.hasOwnProperty.call(attrs, k)) el.setAttribute(k, String(attrs[k]));
    }
  }
  if (text !== undefined && text !== null) el.textContent = String(text);
  return el;
}

function setText(id, val) {
  var el = $(id);
  if (!el) return;
  el.textContent = (val === "" || val === undefined || val === null) ? "—" : String(val);
}

function copyPlainText(text, okMsg) {
  if (!text) return;
  var fallback = function () {
    try {
      var ta = document.createElement("textarea");
      ta.value = text;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      var ok = document.execCommand("copy");
      document.body.removeChild(ta);
      toast(ok ? (okMsg || "已复制") : "复制失败，请手动长按复制");
    } catch (e) {
      toast("复制失败，请手动长按复制");
    }
  };
  try {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(function () { toast(okMsg || "已复制"); }, fallback);
      return;
    }
  } catch (e) {}
  fallback();
}

function renderTrendChart() {
  var svg = $("bdTrendSvg");
  var emptyEl = $("bdTrendEmpty");
  var metaEl = $("bdTrendMeta");
  if (!svg) return;
  while (svg.firstChild) svg.removeChild(svg.firstChild);

  var range = state.batteryTrendRange || "30d";
  var metric = state.batteryTrendMetric || "cap";
  var sessions = Array.isArray(state.csvSessionsCache) ? state.csvSessionsCache : [];
  var pts = buildBatteryHistorySeries(sessions, range, metric);

  var rangeLabel = range === "30d" ? "近 30 天" : (range === "90d" ? "近 90 天" : "全部记录");
  var unit = metric === "temp" ? "°C" : (metric === "vbat" ? "V" : "mAh");
  var metricLabel = metric === "temp" ? "峰值温度" : (metric === "vbat" ? "峰值电压" : "估算容量");

  if (!pts.length) {
    svg.setAttribute("hidden", "");
    if (emptyEl) {
      emptyEl.hidden = false;
      emptyEl.textContent = "暂无可比较的记录（" + rangeLabel + " · " + metricLabel + "）";
    }
    if (metaEl) metaEl.textContent = "完成有效完整充电会话后，将自动沉淀可对比的历史样本。";
    return;
  }

  svg.removeAttribute("hidden");
  if (emptyEl) emptyEl.hidden = true;

  var W = 320, H = 112, padL = 38, padR = 12, padT = 14, padB = 22;
  var plotW = W - padL - padR;
  var plotH = H - padT - padB;
  var vals = pts.map(function (p) { return p.value; });
  var minV = Math.min.apply(null, vals);
  var maxV = Math.max.apply(null, vals);
  if (Math.abs(maxV - minV) < 1e-6) {
    minV = Math.max(0, minV - (metric === "vbat" ? 0.1 : (metric === "temp" ? 2 : 100)));
    maxV = maxV + (metric === "vbat" ? 0.1 : (metric === "temp" ? 2 : 100));
  }
  var span = maxV - minV;

  // 水平基准线与纵轴标尺
  var fmtTick = function (v) {
    return metric === "vbat" ? v.toFixed(2) : (metric === "temp" ? v.toFixed(1) : String(Math.round(v)));
  };
  svg.appendChild(svgEl("line", { x1: padL, y1: padT, x2: W - padR, y2: padT, stroke: "var(--mx-border)", "stroke-dasharray": "3 3" }));
  svg.appendChild(svgEl("line", { x1: padL, y1: H - padB, x2: W - padR, y2: H - padB, stroke: "var(--mx-border)" }));
  svg.appendChild(svgEl("text", { x: padL - 4, y: padT + 4, "text-anchor": "end", fill: "var(--mx-text-muted)", "font-size": 9 }, fmtTick(maxV)));
  svg.appendChild(svgEl("text", { x: padL - 4, y: H - padB, "text-anchor": "end", fill: "var(--mx-text-muted)", "font-size": 9 }, fmtTick(minV)));

  var color = metric === "temp" ? "var(--mx-amber)" : (metric === "vbat" ? "var(--mx-green)" : "var(--mx-primary)");
  var coords = [];
  for (var i = 0; i < pts.length; i++) {
    var x = pts.length === 1 ? (padL + plotW / 2) : (padL + (plotW * i) / (pts.length - 1));
    var y = padT + plotH * (1 - (pts[i].value - minV) / span);
    coords.push([x, y, pts[i]]);
  }

  if (coords.length > 1) {
    var dStr = "M " + coords.map(function (c) { return c[0].toFixed(1) + " " + c[1].toFixed(1); }).join(" L ");
    svg.appendChild(svgEl("path", { d: dStr, fill: "none", stroke: color, "stroke-width": 2.2, "stroke-linecap": "round", "stroke-linejoin": "round" }));
  }
  for (var j = 0; j < coords.length; j++) {
    svg.appendChild(svgEl("circle", { cx: coords[j][0].toFixed(1), cy: coords[j][1].toFixed(1), r: 3.2, fill: color }));
  }
  // 首末日期标签
  svg.appendChild(svgEl("text", { x: padL, y: H - 5, "text-anchor": "start", fill: "var(--mx-text-muted)", "font-size": 9 }, pts[0].label));
  if (pts.length > 1) {
    svg.appendChild(svgEl("text", { x: W - padR, y: H - 5, "text-anchor": "end", fill: "var(--mx-text-muted)", "font-size": 9 }, pts[pts.length - 1].label));
  }

  var latest = pts[pts.length - 1];
  if (metaEl) {
    metaEl.textContent = rangeLabel + "共 " + pts.length + " 份样本 · 最新 " + fmtTick(latest.value) + " " + unit +
      "（范围 " + fmtTick(Math.min.apply(null, vals)) + "–" + fmtTick(Math.max.apply(null, vals)) + " " + unit + "）";
  }
}

function syncBdErrorNotice(failed) {
  var view = document.querySelector('.subpage-view[data-subpage="overview:battery_detail"]');
  if (!view) return;
  var old = view.querySelector('[data-load-err-for="battery"]');
  if (!failed) {
    if (old && old.parentNode) old.parentNode.removeChild(old);
    return;
  }
  if (old) return;
  var notice = createInlineNotice("warn", "设备状态读取失败，电池实时详情暂不可用（旧读数已隐藏，恢复后自动刷新）", {
    label: "重试",
    onClick: function () {
      if (typeof hooks.loadStatus === "function") hooks.loadStatus(true);
    }
  });
  notice.setAttribute("data-load-err-for", "battery");
  view.insertBefore(notice, view.firstChild);
}

function ensureBdSessionsLoaded() {
  if ((Array.isArray(state.csvSessionsCache) && state.csvSessionsCache.length > 0) || bdCsvListSynced) {
    return Promise.resolve(true);
  }
  if (bdCsvLoadPromise) return bdCsvLoadPromise;
  bdCsvLoadPromise = execAsync(sh("diag"), 15000).then(function (res) {
    var kv = parseKV(res && res.out);
    if (!isCmdOk(res, kv)) return false;
    var headLines = String((res && res.out) || "").split(/\r?\n---BEGIN---(?:\r?\n|$)/)[0].split(/\r?\n/);
    state.csvSessionsCache = parseCsvSessionLines(headLines);
    bdCsvListSynced = true;
    if (state.subpage === "overview:battery_detail") {
      renderBatteryDetail(state.statusFailed ? {} : (state.status || {}));
    }
    return true;
  }, function () { return false; }).then(function (ok) {
    bdCsvLoadPromise = null;
    return ok;
  });
  return bdCsvLoadPromise;
}

export function renderBatteryDetail(d) {
  var failed = !!state.statusFailed;
  d = failed ? {} : (d || state.status || {});
  syncBdErrorNotice(failed);
  var th = formatTrueHealthSummary(d);
  var dispSohRaw = (d.HEALTH_SOH && d.HEALTH_SOH !== "0") ? d.HEALTH_SOH : ((d.BATT_SOH && d.BATT_SOH !== "0") ? d.BATT_SOH : "");
  var dispSohNum = Number(dispSohRaw);
  var coeffOk = d.BATT_TERM_COEFF_OK === "1";
  var rawSohNum = Number(d.BATT_RAW_SOH);
  var capped = d.BATT_RAW_SOH_CAPPED === "1";

  // 第 1 屏：系统表显 vs 模型反推双大卡
  setText("bdDispSoh", dispSohRaw ? (dispSohRaw + "%") : "—");
  var cycleTxt = String(d.BATT_CYCLE || d.HEALTH_CYCLE || "").trim();
  setText("bdDispSohSub", cycleTxt ? ("已完成 " + cycleTxt + " 次循环") : "系统电量计表显值");

  if (coeffOk && isFinite(rawSohNum) && rawSohNum > 0) {
    if (capped && isFinite(dispSohNum) && dispSohNum >= 100) {
      setText("bdModelSoh", rawSohNum.toFixed(1) + "%–100%");
      setText("bdModelSohSub", "系统表显已封顶 100%，呈下界估算区间");
    } else {
      setText("bdModelSoh", rawSohNum.toFixed(1) + "%");
      var sohOff = Number(d.BATT_TERM_SOH_OFFSET);
      setText("bdModelSohSub", (isFinite(sohOff) && sohOff !== 0)
        ? ("已扣除表显正向补偿 " + (sohOff > 0 ? "+" : "") + Math.round(sohOff) + "%")
        : "当前档位无补偿偏移，与表显一致");
    }
  } else {
    setText("bdModelSoh", "暂不能估算");
    setText("bdModelSohSub", "当前设备未匹配设备树补偿表或读数不完整");
  }

  // 第 2 屏 ①：容量对比（设计、表显满充、模型反推、本次实际差额 + 折叠估算依据）
  setText("bdDesignCap", th.designCapText);
  var dispFcc = d.HEALTH_FCC || d.BATT_FCC || "";
  setText("bdDispFcc", dispFcc ? (dispFcc + " mAh") : "—");
  setText("bdRawFcc", coeffOk ? th.rawFccText : "暂不能估算");

  var deltaTxt = "—";
  var dispFccNum = Number(dispFcc);
  var rawFccNum = Number(d.BATT_RAW_FCC);
  if (coeffOk && d.BATT_FCC_ACTUAL_DELTA !== undefined && d.BATT_FCC_ACTUAL_DELTA !== "" && isFinite(Number(d.BATT_FCC_ACTUAL_DELTA))) {
    var dn = Math.round(Number(d.BATT_FCC_ACTUAL_DELTA));
    deltaTxt = (dn > 0 ? "+" : "") + dn + " mAh";
  } else if (coeffOk && isFinite(dispFccNum) && dispFccNum > 0 && isFinite(rawFccNum) && rawFccNum > 0) {
    var diffFcc = Math.round(dispFccNum - rawFccNum);
    deltaTxt = (diffFcc > 0 ? "+" : "") + diffFcc + " mAh";
  }
  setText("bdActualDelta", deltaTxt);
  setText("bdModelBasisText", th.explainText);
  var coeffStr = [];
  if (d.BATT_TERM_SOH_OFFSET !== undefined && d.BATT_TERM_SOH_OFFSET !== "") coeffStr.push("SOH 静态系数 " + d.BATT_TERM_SOH_OFFSET + "%");
  if (d.BATT_TERM_FCC_OFFSET !== undefined && d.BATT_TERM_FCC_OFFSET !== "") coeffStr.push("FCC 静态系数 " + d.BATT_TERM_FCC_OFFSET + " mAh");
  if (d.BATT_TERM_VBAT_UV && num(d.BATT_TERM_VBAT_UV, 0) > 0) coeffStr.push("对应截止电压 " + Math.round(num(d.BATT_TERM_VBAT_UV, 0) / 1000) + " mV");
  setText("bdStaticCoeffLine", coeffStr.length ? coeffStr.join(" · ") : "未读取到设备树静态系数档位");

  // 第 2 屏 ②：交叉参考（Qmax 与 CSV 库仑积分分行并列，绝不强取均值）
  var sampleTime = state.lastStatusAt ? formatClockHm(state.lastStatusAt) : "—";
  setText("bdQmaxVal", th.qmaxText);
  setText("bdQmaxMeta", th.qmaxText !== "—" ? ("电量计化学容量 · 采样 " + sampleTime) : "当前内核未暴露 Qmax 节点");
  setText("bdCsvRefVal", th.csvTrendText);
  var estSamples = Math.round(num(d.CSV_EST_SAMPLES, 0));
  setText("bdCsvRefMeta", estSamples > 0
    ? ("基于近 " + estSamples + " 份有效满充会话库仑积分（与 Qmax 独立参考，不强取均值）")
    : "暂无满足 ΔSOC ≥ 20% 的有效历史充电会话");

  // 第 2 屏 ③：电芯电压、FV_DEC 与解容出厂信息
  var isSingle = Number(d.CELL_SERIES) === 1;
  setText("bdCellsTitle", isSingle ? "电池电压与浮充下调" : "双电芯电压与浮充下调");
  setText("bdCell1Label", isSingle ? "电芯电压" : "电芯一电压");
  var cell2Box = $("bdCell2Cell");
  var cellDiffBox = $("bdCellDiffCell");
  if (cell2Box) cell2Box.hidden = isSingle;
  if (cellDiffBox) cellDiffBox.hidden = isSingle;
  var c1 = Number(d.CELL1_MV);
  var c2 = Number(d.CELL2_MV);
  var hasC1 = d.CELL1_MV !== undefined && d.CELL1_MV !== "" && isFinite(c1) && c1 > 0;
  var hasC2 = d.CELL2_MV !== undefined && d.CELL2_MV !== "" && isFinite(c2) && c2 > 0;
  setText("bdCell1", hasC1 ? (Math.round(c1) + " mV") : "—");
  setText("bdCell2", hasC2 ? (Math.round(c2) + " mV") : "—");
  if (hasC1 && hasC2) {
    var diffMv = (d.CELL_DIFF_MV !== undefined && d.CELL_DIFF_MV !== "" && isFinite(Number(d.CELL_DIFF_MV)))
      ? Math.round(Number(d.CELL_DIFF_MV))
      : Math.abs(Math.round(c1 - c2));
    setText("bdCellDiff", diffMv + " mV（实时读数）");
  } else {
    setText("bdCellDiff", "暂无压差");
  }
  setText("bdFvDec", th.fvDecText);
  setText("bdRmVal", d.HEALTH_RM ? (d.HEALTH_RM + " mAh") : (d.BATT_RM ? (d.BATT_RM + " mAh") : "—"));
  var cutView = resolveShutdownView(d);
  setText("bdCutoffVal", cutView.on
    ? (cutView.mv + " mV（" + (cutView.real ? "实读" : "配置目标") + (cutView.mismatch ? (" · 目标 " + cutView.cfgMv) : "") + "）")
    : (cutView.real ? ("未强制（实读 " + cutView.mv + " mV）") : "未强制"));
  setText("bdManuVal", d.HEALTH_MANU || "—");

  // 第 3 屏：历史趋势 + 本地纯文本健康摘要
  renderTrendChart();
  var report = formatHealthTextReport(d, state.csvSessionsCache, state.lastStatusAt);
  setText("bdSummaryPreview", report.text);
  var copyBtn = $("bdCopySummaryBtn");
  if (copyBtn) copyBtn.disabled = failed || !report.ready;

  // V3.6.0 W1-B / F03：健康可信等级与本地 Canvas 体检分享长图
  renderHealthBasis(d, failed);
  renderHealthShareArea(d, failed);
}

export function openBatteryDetail(triggerEl) {
  state.subpageReturnEl = triggerEl || document.activeElement || null;
  renderBatteryDetail(state.statusFailed ? {} : (state.status || {}));
  openSubpage("overview:battery_detail");
  ensureBdSessionsLoaded();
}

export function bindBatteryDetail() {
  var rangeBtns = document.querySelectorAll("[data-bd-range]");
  for (var i = 0; i < rangeBtns.length; i++) {
    rangeBtns[i].addEventListener("click", function () {
      var r = this.getAttribute("data-bd-range") || "30d";
      state.batteryTrendRange = r;
      for (var k = 0; k < rangeBtns.length; k++) {
        var on = rangeBtns[k].getAttribute("data-bd-range") === r;
        rangeBtns[k].classList.toggle("active", on);
        rangeBtns[k].setAttribute("aria-pressed", on ? "true" : "false");
      }
      renderTrendChart();
    });
  }
  var metricBtns = document.querySelectorAll("[data-bd-metric]");
  for (var j = 0; j < metricBtns.length; j++) {
    metricBtns[j].addEventListener("click", function () {
      var m = this.getAttribute("data-bd-metric") || "cap";
      state.batteryTrendMetric = m;
      for (var k2 = 0; k2 < metricBtns.length; k2++) {
        var on2 = metricBtns[k2].getAttribute("data-bd-metric") === m;
        metricBtns[k2].classList.toggle("active", on2);
        metricBtns[k2].setAttribute("aria-pressed", on2 ? "true" : "false");
      }
      renderTrendChart();
    });
  }
  onEl("bdCopySummaryBtn", "click", function () {
    if (state.statusFailed) {
      toast("状态读取失败，请先刷新后再生成摘要");
      return;
    }
    var report = formatHealthTextReport(state.status || {}, state.csvSessionsCache, state.lastStatusAt);
    if (!report.ready) {
      toast("缺少必要读数，暂不复制估算摘要");
      return;
    }
    copyPlainText(report.text, "已复制本地电池健康摘要");
  });
}
