/* 梦华萤律（Menghua Tempo）WebUI —— health-card 模块（V3.6.0 W1-B / F03）
 * 电池健康可信等级插槽渲染 + 纯本地离屏 <canvas> 体检分享长图（720px 逻辑宽，自适应亮/暗与萤律青渐变）。
 * 纯计算（可信等级 / 文件名）位于 v360-pure.js。
 * 约束：零 HTML 字符串注入、零网络请求、无壳/旧壳自动降级 PNG 下载。
 */
import { getShellFeatures, shareShellImageBase64 } from "./bridge.js";
import { buildBatteryHistorySeries, formatTrueHealthSummary } from "./strategy.js";
import { state } from "./state.js";
import { toast } from "./ui-core.js";
import { computeHealthCredibility, healthShareFilename } from "./v360-pure.js";

var shareDataUrl = "";
var shareBase64 = "";
var shareBuilt = false;
var latestHealthData = {};

function pad2(n) { return n < 10 ? "0" + n : String(n); }

function fmtDateCn(d) {
  d = d || new Date();
  return d.getFullYear() + "-" + pad2(d.getMonth() + 1) + "-" + pad2(d.getDate()) + " " +
    pad2(d.getHours()) + ":" + pad2(d.getMinutes());
}

/* ---------------- 插槽 1：可信等级与依据徽章 ---------------- */
export function renderHealthBasis(d, failed) {
  var slot = document.querySelector('[data-slot="health-model-basis"]');
  if (!slot) return;
  if (failed) {
    slot.textContent = "";
    slot.hidden = true;
    return;
  }
  var c = computeHealthCredibility(d);
  slot.removeAttribute("hidden");
  slot.textContent = "";

  var card = document.createElement("div");
  card.className = "hb-card hb-card--" + c.gradeCls;

  var head = document.createElement("div");
  head.className = "hb-head";
  var badge = document.createElement("span");
  badge.className = "hb-grade hb-grade--" + c.gradeCls;
  badge.textContent = c.gradeText;
  head.appendChild(badge);
  var sum = document.createElement("span");
  sum.className = "hb-summary";
  sum.textContent = c.summary;
  head.appendChild(sum);
  card.appendChild(head);

  var chips = document.createElement("div");
  chips.className = "hb-chips";
  var all = c.basis.concat(c.limits);
  for (var i = 0; i < all.length; i++) {
    var chip = document.createElement("span");
    chip.className = "hb-chip hb-chip--" + all[i].tone;
    chip.textContent = all[i].text;
    chips.appendChild(chip);
  }
  if (chips.firstChild) card.appendChild(chips);

  var note = document.createElement("p");
  note.className = "hb-note";
  note.textContent = "口径说明：只读展示，多来源单独列示、不强取均值，也不预测剩余寿命。";
  card.appendChild(note);

  slot.appendChild(card);
}

/* ---------------- Canvas 绘制 ---------------- */
function cssVar(name, fallback) {
  try {
    var v = getComputedStyle(document.documentElement).getPropertyValue(name);
    v = v ? String(v).trim() : "";
    return v || fallback;
  } catch (e) {
    return fallback;
  }
}

function isDarkTheme() {
  var root = document.documentElement;
  if (!root) return false;
  if (root.getAttribute("data-theme") === "dark") return true;
  if (root.classList && root.classList.contains("amoled-dark")) return true;
  return false;
}

function themePalette() {
  var dark = isDarkTheme();
  var preset = (document.documentElement && document.documentElement.getAttribute("data-theme-preset")) || "tempo_mint";
  var mint = preset === "tempo_mint";
  return {
    dark: dark,
    bg: cssVar("--mx-bg", dark ? "#0d1117" : "#f5f7fa"),
    surface: cssVar("--mx-surface", dark ? "#161b22" : "#ffffff"),
    text: cssVar("--mx-text", dark ? "#f2f5f8" : "#12161c"),
    textSec: cssVar("--mx-text-sec", dark ? "#a9b3bf" : "#5b6672"),
    border: cssVar("--mx-border", dark ? "#2a323c" : "#e2e7ee"),
    primary: cssVar("--mx-primary", mint ? "#0ea8a6" : "#3482ff"),
    green: cssVar("--mx-green", "#12a150"),
    amber: cssVar("--mx-amber", "#d98b00"),
    danger: cssVar("--mx-red", "#d93a3a"),
    gradFrom: mint ? (dark ? "#0b6b78" : "#0ea8a6") : (dark ? "#1b3f86" : "#2f6fd0"),
    gradTo: mint ? (dark ? "#1d4f8a" : "#37d6c4") : (dark ? "#2b5fae" : "#63a4ff")
  };
}

function roundRect(ctx, x, y, w, h, r) {
  var rr = Math.max(0, Math.min(r, w / 2, h / 2));
  ctx.beginPath();
  ctx.moveTo(x + rr, y);
  ctx.lineTo(x + w - rr, y);
  ctx.arcTo(x + w, y, x + w, y + rr, rr);
  ctx.lineTo(x + w, y + h - rr);
  ctx.arcTo(x + w, y + h, x + w - rr, y + h, rr);
  ctx.lineTo(x + rr, y + h);
  ctx.arcTo(x, y + h, x, y + h - rr, rr);
  ctx.lineTo(x, y + rr);
  ctx.arcTo(x, y, x + rr, y, rr);
  ctx.closePath();
}

function fontStr(size, weight) {
  return (weight || 500) + " " + size + 'px "Noto Sans SC", "HarmonyOS Sans SC", "Microsoft YaHei", "PingFang SC", sans-serif';
}

function clipText(ctx, text, maxWidth) {
  var s = String(text == null ? "" : text);
  if (ctx.measureText(s).width <= maxWidth) return s;
  var ell = "…";
  while (s.length > 1 && ctx.measureText(s + ell).width > maxWidth) s = s.slice(0, -1);
  return s + ell;
}

function buildHealthModel(d) {
  var th = formatTrueHealthSummary(d);
  var dispSohRaw = (d.HEALTH_SOH && d.HEALTH_SOH !== "0") ? d.HEALTH_SOH : ((d.BATT_SOH && d.BATT_SOH !== "0") ? d.BATT_SOH : "");
  var coeffOk = d.BATT_TERM_COEFF_OK === "1";
  var rawSohNum = Number(d.BATT_RAW_SOH);
  var capped = d.BATT_RAW_SOH_CAPPED === "1";
  var dispSohNum = Number(dispSohRaw);
  var modelSoh = "暂不能估算";
  if (coeffOk && isFinite(rawSohNum) && rawSohNum > 0) {
    modelSoh = (capped && isFinite(dispSohNum) && dispSohNum >= 100)
      ? (rawSohNum.toFixed(1) + "%–100%")
      : (rawSohNum.toFixed(1) + "%");
  }
  var cred = computeHealthCredibility(d);
  var dispFcc = d.HEALTH_FCC || d.BATT_FCC;
  return {
    th: th,
    cred: cred,
    dispSoh: dispSohRaw ? (dispSohRaw + "%") : "—",
    modelSoh: modelSoh,
    dispFcc: dispFcc ? (dispFcc + " mAh") : "—",
    rawFcc: coeffOk ? th.rawFccText : "暂不能估算",
    designCap: th.designCapText,
    cycle: String(d.BATT_CYCLE || d.HEALTH_CYCLE || "").trim(),
    cells: th.cellsText,
    fvDec: th.fvDecText,
    qmax: th.qmaxText,
    csvTrend: th.csvTrendText,
    model: String(d.DEVICE_MODEL || "").trim()
  };
}

function buildTrendPoints() {
  var sessions = Array.isArray(state.csvSessionsCache) ? state.csvSessionsCache : [];
  var pts = buildBatteryHistorySeries(sessions, "all", "cap");
  if (!pts.length) return [];
  return pts.slice(Math.max(0, pts.length - 12));
}

export function drawHealthShareCanvas(d, opts) {
  opts = opts || {};
  var model = buildHealthModel(d || {});
  var trend = buildTrendPoints();
  var pal = themePalette();
  var W = 720;
  var pad = 40;
  var innerW = W - pad * 2;

  var headerH = 132;
  var metaH = 54;
  var secA = 168;
  var secB = 150;
  var secC = 140;
  var secD = 150;
  var trendH = trend.length > 1 ? 176 : 96;
  var footH = 72;
  var gap = 16;
  var H = headerH + metaH + secA + secB + secC + secD + trendH + footH + gap * 6 + 24;

  var dpr = Math.min(2, Math.max(1, Number(window.devicePixelRatio) || 1));
  var canvas = document.createElement("canvas");
  canvas.width = Math.round(W * dpr);
  canvas.height = Math.round(H * dpr);
  canvas.style.width = W + "px";
  canvas.style.height = H + "px";
  var ctx = canvas.getContext("2d");
  if (!ctx) return canvas;
  ctx.scale(dpr, dpr);

  ctx.fillStyle = pal.bg;
  ctx.fillRect(0, 0, W, H);

  /* 标题头：萤律青 / 主题主色渐变 */
  var grad = ctx.createLinearGradient(0, 0, W, headerH);
  grad.addColorStop(0, pal.gradFrom);
  grad.addColorStop(1, pal.gradTo);
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, W, headerH);
  ctx.fillStyle = "#ffffff";
  ctx.font = fontStr(34, 700);
  ctx.fillText("梦华萤律 · 电池体检", pad, 62);
  ctx.font = fontStr(17, 400);
  ctx.fillText("纯本机离线生成 · 只读数据", pad, 94);
  ctx.textAlign = "right";
  ctx.font = fontStr(15, 500);
  ctx.fillText(fmtDateCn(new Date()), W - pad, 62);
  ctx.font = fontStr(15, 600);
  ctx.fillText(model.cred.gradeText, W - pad, 94);
  ctx.textAlign = "left";

  var y = headerH + 14;
  ctx.fillStyle = pal.textSec;
  ctx.font = fontStr(15, 500);
  var metaLine = (model.model ? ("机型 " + model.model) : "机型 —") + (model.cycle ? (" · 循环 " + model.cycle + " 次") : "");
  ctx.fillText(clipText(ctx, metaLine, innerW), pad, y + 22);
  y += metaH + gap;

  function sectionBox(h, title) {
    roundRect(ctx, pad, y, innerW, h, 18);
    ctx.fillStyle = pal.surface;
    ctx.fill();
    ctx.lineWidth = 1;
    ctx.strokeStyle = pal.border;
    ctx.stroke();
    ctx.fillStyle = pal.text;
    ctx.font = fontStr(18, 700);
    ctx.fillText(title, pad + 20, y + 32);
  }

  function statPair(x, label, value, sub, accent) {
    ctx.fillStyle = pal.textSec;
    ctx.font = fontStr(14, 500);
    ctx.fillText(label, x, y + 66);
    ctx.fillStyle = accent || pal.text;
    ctx.font = fontStr(28, 700);
    ctx.fillText(clipText(ctx, value, innerW / 2 - 40), x, y + 104);
    if (sub) {
      ctx.fillStyle = pal.textSec;
      ctx.font = fontStr(13, 400);
      ctx.fillText(clipText(ctx, sub, innerW / 2 - 40), x, y + 128);
    }
  }

  /* ① 健康度对照 */
  sectionBox(secA, "健康度对照（表显 vs 模型反推）");
  statPair(pad + 20, "系统表显 SOH", model.dispSoh, model.cycle ? ("已完成 " + model.cycle + " 次循环") : "系统电量计表显", pal.text);
  statPair(pad + innerW / 2 + 8, "模型反推 SOH", model.modelSoh, model.cred.capped ? "表显封顶 100% 呈下界区间" : "扣除设备树正向补偿", pal.primary);
  y += secA + gap;

  /* ② 容量对照 */
  sectionBox(secB, "容量对照（设计 / 表显 FCC / 模型反推）");
  ctx.fillStyle = pal.textSec;
  ctx.font = fontStr(14, 500);
  ctx.fillText("设计容量", pad + 20, y + 66);
  ctx.fillText("表显满充 FCC", pad + 20, y + 96);
  ctx.fillText("模型反推 FCC", pad + 20, y + 126);
  ctx.fillStyle = pal.text;
  ctx.font = fontStr(15, 600);
  ctx.fillText(clipText(ctx, model.designCap, innerW - 200), pad + 150, y + 66);
  ctx.fillText(clipText(ctx, model.dispFcc, innerW - 200), pad + 150, y + 96);
  ctx.fillStyle = pal.primary;
  ctx.fillText(clipText(ctx, model.rawFcc, innerW - 200), pad + 150, y + 126);
  y += secB + gap;

  /* ③ 双电芯与 FV_DEC */
  sectionBox(secC, "双电芯与浮充下调");
  ctx.fillStyle = pal.textSec;
  ctx.font = fontStr(14, 500);
  ctx.fillText("电芯电压", pad + 20, y + 66);
  ctx.fillText("浮充下调量 (FV_DEC)", pad + 20, y + 100);
  ctx.fillStyle = pal.text;
  ctx.font = fontStr(15, 600);
  ctx.fillText(clipText(ctx, model.cells, innerW - 220), pad + 190, y + 66);
  ctx.fillText(clipText(ctx, model.fvDec, innerW - 220), pad + 190, y + 100);
  y += secC + gap;

  /* ④ 交叉参考（独立口径，不合并） */
  sectionBox(secD, "交叉参考（独立口径，不取均值）");
  ctx.fillStyle = pal.textSec;
  ctx.font = fontStr(14, 500);
  ctx.fillText("电池化学容量 Qmax", pad + 20, y + 66);
  ctx.fillText("CSV 库仑积分", pad + 20, y + 102);
  ctx.fillStyle = pal.text;
  ctx.font = fontStr(15, 600);
  ctx.fillText(clipText(ctx, model.qmax, innerW - 220), pad + 200, y + 66);
  ctx.fillText(clipText(ctx, model.csvTrend, innerW - 220), pad + 200, y + 102);
  y += secD + gap;

  /* ⑤ 趋势迷你折线 */
  sectionBox(trendH, "历史趋势（有效会话估算容量）");
  if (trend.length > 1) {
    var chartX = pad + 24, chartY = y + 50, chartW = innerW - 48, chartH = trendH - 78;
    var vals = trend.map(function (p) { return p.value; });
    var mn = Math.min.apply(null, vals), mx = Math.max.apply(null, vals);
    if (mx - mn < 1) { mn -= 100; mx += 100; }
    ctx.strokeStyle = pal.border;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(chartX, chartY + chartH);
    ctx.lineTo(chartX + chartW, chartY + chartH);
    ctx.stroke();
    ctx.beginPath();
    for (var i = 0; i < trend.length; i++) {
      var px = chartX + (chartW * i) / (trend.length - 1);
      var py = chartY + chartH * (1 - (vals[i] - mn) / (mx - mn));
      if (i === 0) ctx.moveTo(px, py); else ctx.lineTo(px, py);
    }
    ctx.strokeStyle = pal.primary;
    ctx.lineWidth = 2.5;
    ctx.stroke();
    ctx.fillStyle = pal.textSec;
    ctx.font = fontStr(12, 500);
    ctx.fillText(trend[0].label, chartX, y + trendH - 12);
    ctx.textAlign = "right";
    ctx.fillText(trend[trend.length - 1].label, chartX + chartW, y + trendH - 12);
    ctx.textAlign = "left";
    ctx.fillText(Math.round(mn) + "–" + Math.round(mx) + " mAh", chartX, chartY - 6);
  } else {
    ctx.fillStyle = pal.textSec;
    ctx.font = fontStr(14, 500);
    ctx.fillText("暂无满足条件的有效会话样本", pad + 20, y + 66);
  }
  y += trendH + gap;

  /* 底部只读声明水印 */
  ctx.fillStyle = pal.textSec;
  ctx.font = fontStr(13, 400);
  ctx.fillText("本图由梦华萤律在本机离线生成，仅作只读体检记录，不含序列号等隐私信息。", pad, y + 26);
  ctx.fillText("模型反推与 Qmax / CSV 库仑积分分列展示，不代表剩余寿命预测。", pad, y + 48);

  return canvas;
}

/* ---------------- 插槽 2：分享操作区 ---------------- */
function downloadPng(dataUrl, filename) {
  try {
    var a = document.createElement("a");
    a.href = dataUrl;
    a.download = filename;
    a.rel = "noopener";
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    return true;
  } catch (e) {
    return false;
  }
}

function refreshShareButtons() {
  var dl = document.getElementById("healthShareDownloadBtn");
  if (dl) dl.disabled = !shareDataUrl;
  var nb = document.getElementById("healthShareNativeBtn");
  if (nb) nb.hidden = !getShellFeatures().shareImage;
}

function ensureShareBuilt() {
  var slot = document.querySelector('[data-slot="health-share-image"]');
  if (!slot) return null;
  slot.removeAttribute("hidden");
  if (shareBuilt && slot.firstChild) return slot;
  shareBuilt = true;
  slot.textContent = "";

  var card = document.createElement("div");
  card.className = "hs-card";

  var head = document.createElement("div");
  head.className = "hs-head";
  var title = document.createElement("b");
  title.textContent = "电池体检长图";
  head.appendChild(title);
  var sub = document.createElement("span");
  sub.className = "hs-sub";
  sub.textContent = "纯本机离屏绘制 720px 长图，可预览 / 下载 / 调起系统分享";
  head.appendChild(sub);
  card.appendChild(head);

  var row = document.createElement("div");
  row.className = "hs-actions";

  function mkBtn(id, label, cls) {
    var b = document.createElement("button");
    b.type = "button";
    b.id = id;
    b.className = "miuix-btn " + cls;
    b.textContent = label;
    row.appendChild(b);
    return b;
  }

  var genBtn = mkBtn("healthShareGenBtn", "生成并分享电池体检长图", "primary small");
  mkBtn("healthSharePreviewBtn", "轻预览", "neutral small");
  var dlBtn = mkBtn("healthShareDownloadBtn", "下载 PNG", "neutral small");
  dlBtn.disabled = true;
  var nativeBtn = mkBtn("healthShareNativeBtn", "系统分享", "tinted small");
  nativeBtn.hidden = true;
  card.appendChild(row);

  var tip = document.createElement("p");
  tip.className = "touch-tip";
  tip.id = "healthShareTip";
  tip.textContent = "尚未生成长图；生成后可在此预览或保存。";
  card.appendChild(tip);

  var prevWrap = document.createElement("div");
  prevWrap.className = "hs-preview";
  prevWrap.id = "healthSharePreview";
  prevWrap.hidden = true;
  var img = document.createElement("img");
  img.id = "healthShareImg";
  img.alt = "电池体检长图预览";
  prevWrap.appendChild(img);
  card.appendChild(prevWrap);

  slot.appendChild(card);

  function generate() {
    if (state.statusFailed) {
      toast("状态读取失败，请先刷新后再生成体检长图");
      return null;
    }
    var data = state.status || latestHealthData || {};
    var canvas = drawHealthShareCanvas(data, {});
    try {
      shareDataUrl = canvas.toDataURL("image/png");
      shareBase64 = shareDataUrl.replace(/^data:image\/png;base64,/, "");
    } catch (e) {
      shareDataUrl = "";
      shareBase64 = "";
      toast("本机 WebView 不支持导出 PNG，无法生成长图");
      return null;
    }
    if (img) img.src = shareDataUrl;
    prevWrap.hidden = false;
    refreshShareButtons();
    tip.textContent = "长图已生成（" + healthShareFilename() + "）";
    return { dataUrl: shareDataUrl, b64: shareBase64, filename: healthShareFilename() };
  }

  function doShare(gen) {
    if (!gen) return;
    if (getShellFeatures().shareImage) {
      var r = shareShellImageBase64(gen.b64, gen.filename, "梦华萤律 · 电池体检");
      if (r === "ok") {
        toast("已唤起系统分享面板");
        return;
      }
      toast("系统分享不可用，已改为下载 PNG");
      downloadPng(gen.dataUrl, gen.filename);
      return;
    }
    if (downloadPng(gen.dataUrl, gen.filename)) toast("已保存体检长图到下载目录");
    else toast("当前环境不支持保存图片，请长按预览图另存");
  }

  genBtn.addEventListener("click", function () {
    var gen = generate();
    if (gen) doShare(gen);
  });
  var prevBtn = document.getElementById("healthSharePreviewBtn");
  if (prevBtn) prevBtn.addEventListener("click", function () { generate(); });
  dlBtn.addEventListener("click", function () {
    if (!shareDataUrl) return;
    if (downloadPng(shareDataUrl, healthShareFilename())) toast("已保存体检长图到下载目录");
    else toast("当前环境不支持保存图片，请长按预览图另存");
  });
  nativeBtn.addEventListener("click", function () {
    if (!shareBase64) return;
    var r = shareShellImageBase64(shareBase64, healthShareFilename(), "梦华萤律 · 电池体检");
    if (r === "ok") toast("已唤起系统分享面板");
    else {
      toast("系统分享不可用，已改为下载 PNG");
      downloadPng(shareDataUrl, healthShareFilename());
    }
  });

  refreshShareButtons();
  return slot;
}

export function renderHealthShareArea(d, failed) {
  var slot = document.querySelector('[data-slot="health-share-image"]');
  if (!slot) return;
  if (failed) {
    slot.textContent = "";
    slot.hidden = true;
    shareBuilt = false;
    shareDataUrl = "";
    shareBase64 = "";
    return;
  }
  latestHealthData = d || {};
  ensureShareBuilt();
  refreshShareButtons();
}
