/* 梦华萤律（Menghua Tempo）WebUI —— timeline 模块（V3.6.0 W1-B / F02）
 * 首页「为什么现在是这个功率」因果跳变时间线：渲染紧凑可折叠卡片。
 * 纯函数解析位于 v360-pure.js；此处仅负责 DOM 渲染与命令拉取。
 * 约束：零 HTML 字符串注入、零定时轮询（仅在状态签名变化或用户展开时拉取）、后端不可用时静默隐藏。
 */
import { execAsync, isCmdOk, parseKV, shArgs } from "./bridge.js";
import { TIMELINE_EVENT_MAP } from "./constants.js";
import { state } from "./state.js";
import {
  TIMELINE_MAX_VISIBLE,
  formatTimelineMetrics,
  parseReasonTimelineKv,
  timelinePhaseText,
  timelineProtoText,
  timelineReasonText,
  timelineSignature
} from "./v360-pure.js";

var SVG_NS = "http://www.w3.org/2000/svg";
var timelineItems = [];
var timelineExpanded = false;
var lastTimelineSig = "";
var timelineAttempted = false;
var timelineInflight = false;
var timelineRenderedKey = "";

function svgChevron() {
  var svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("class", "mx-chevron");
  svg.setAttribute("width", "10");
  svg.setAttribute("height", "16");
  svg.setAttribute("viewBox", "0 0 10 16");
  svg.setAttribute("fill", "currentColor");
  svg.setAttribute("aria-hidden", "true");
  var path = document.createElementNS(SVG_NS, "path");
  path.setAttribute("fill-rule", "evenodd");
  path.setAttribute("clip-rule", "evenodd");
  path.setAttribute("d", "M1.65 1.469C1.929 1.19 2.381 1.19 2.66 1.469L8.721 7.53C9 7.809 9 8.261 8.721 8.54L2.66 14.601C2.381 14.88 1.929 14.88 1.65 14.601C1.371 14.322 1.371 13.87 1.65 13.591L7.205 8.035L1.65 2.479C1.371 2.2 1.371 1.748 1.65 1.469Z");
  svg.appendChild(path);
  return svg;
}

function pad2(n) {
  return n < 10 ? "0" + n : String(n);
}

function fmtHm(tsSec) {
  var t = Number(tsSec);
  if (!isFinite(t) || t <= 0) return "—";
  var d = new Date(t * 1000);
  if (isNaN(d.getTime())) return "—";
  return pad2(d.getHours()) + ":" + pad2(d.getMinutes());
}

function timelineLatestSummary(it) {
  if (!it) return "";
  var ev = TIMELINE_EVENT_MAP[it.event];
  var bits = [fmtHm(it.ts), ev ? ev.text : it.event];
  var reason = timelineReasonText(it.reason);
  if (reason) bits.push(reason);
  bits.push(formatTimelineMetrics(it));
  return bits.join(" · ");
}

function buildItemNode(it) {
  var li = document.createElement("li");
  li.className = "rt-item" + (it.event === "boot" || it.event === "disconnect" ? " rt-item--sep" : "");

  var head = document.createElement("div");
  head.className = "rt-item-head";
  var timeEl = document.createElement("time");
  timeEl.className = "rt-time";
  timeEl.textContent = fmtHm(it.ts);
  head.appendChild(timeEl);

  var ev = TIMELINE_EVENT_MAP[it.event] || { text: it.event, cls: "info" };
  var badge = document.createElement("span");
  badge.className = "rt-badge rt-badge--" + ev.cls;
  badge.textContent = ev.text;
  head.appendChild(badge);

  var phaseTxt = timelinePhaseText(it.phase);
  if (phaseTxt) {
    var ph = document.createElement("span");
    ph.className = "rt-phase";
    ph.textContent = phaseTxt;
    head.appendChild(ph);
  }
  li.appendChild(head);

  var detailBits = [];
  var reasonTxt = timelineReasonText(it.reason);
  if (reasonTxt) detailBits.push("限流原因：" + reasonTxt);
  var protoTxt = timelineProtoText(it.proto);
  if (protoTxt) detailBits.push("协议：" + protoTxt);
  if (detailBits.length) {
    var meta = document.createElement("span");
    meta.className = "rt-meta";
    meta.textContent = detailBits.join(" · ");
    li.appendChild(meta);
  }

  var metrics = document.createElement("span");
  metrics.className = "rt-metrics";
  metrics.textContent = formatTimelineMetrics(it);
  li.appendChild(metrics);
  return li;
}

function buildTimelineCard(items) {
  var card = document.createElement("section");
  card.className = "rt-card";
  card.setAttribute("aria-label", "功率变化轨迹");

  var toggle = document.createElement("button");
  toggle.type = "button";
  toggle.className = "rt-toggle";
  toggle.setAttribute("aria-expanded", timelineExpanded ? "true" : "false");
  toggle.setAttribute("aria-controls", "rtList");

  var title = document.createElement("span");
  title.className = "rt-toggle-title";
  title.textContent = "查看功率变化轨迹 (" + items.length + ")";
  toggle.appendChild(title);

  var latest = document.createElement("span");
  latest.className = "rt-toggle-latest";
  latest.textContent = timelineLatestSummary(items[0]);
  toggle.appendChild(latest);

  toggle.appendChild(svgChevron());
  toggle.addEventListener("click", function () {
    timelineExpanded = !timelineExpanded;
    renderReasonTimeline();
    if (timelineExpanded) refreshReasonTimeline(true);
  });
  card.appendChild(toggle);

  var list = document.createElement("ol");
  list.className = "rt-list";
  list.setAttribute("id", "rtList");
  if (!timelineExpanded) list.setAttribute("hidden", "");
  var limit = Math.min(items.length, TIMELINE_MAX_VISIBLE);
  for (var i = 0; i < limit; i++) list.appendChild(buildItemNode(items[i]));
  if (items.length > TIMELINE_MAX_VISIBLE) {
    var more = document.createElement("li");
    more.className = "rt-more";
    more.textContent = "仅展示最近 " + TIMELINE_MAX_VISIBLE + " 条（共 " + items.length + " 条）";
    list.appendChild(more);
  }
  card.appendChild(list);
  return card;
}

export function renderReasonTimeline() {
  var slot = document.querySelector('[data-slot="reason-timeline"]');
  if (!slot) return;
  if (!timelineItems.length) {
    timelineRenderedKey = "";
    slot.textContent = "";
    slot.hidden = true;
    return;
  }
  slot.removeAttribute("hidden");
  var key = timelineItems.map(function (it) { return it.ts + ":" + it.event + ":" + it.reason; }).join(",") +
    "|" + (timelineExpanded ? "1" : "0");
  if (key === timelineRenderedKey && slot.firstChild) return;
  timelineRenderedKey = key;
  slot.textContent = "";
  slot.appendChild(buildTimelineCard(timelineItems));
}

export async function refreshReasonTimeline(force) {
  if (timelineInflight) return false;
  var slot = document.querySelector('[data-slot="reason-timeline"]');
  if (!slot) return false;
  timelineInflight = true;
  try {
    var res = await execAsync(shArgs(["reason_timeline", "16"]), 12000);
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      timelineItems = [];
      renderReasonTimeline();
      return false;
    }
    timelineItems = parseReasonTimelineKv(kv);
    renderReasonTimeline();
    return true;
  } catch (e) {
    timelineItems = [];
    renderReasonTimeline();
    return false;
  } finally {
    timelineInflight = false;
  }
}

/* 由 renderStatus 每次调用：仅当时间线可见页（首页）且状态签名变化 / 首载时触发一次命令 */
export function maybeRefreshReasonTimeline(d) {
  if (!d || state.statusFailed) return;
  if (state.tab !== "overview") return;
  var sig = timelineSignature(d);
  if (sig === lastTimelineSig && timelineAttempted) return;
  lastTimelineSig = sig;
  timelineAttempted = true;
  refreshReasonTimeline(false);
}
