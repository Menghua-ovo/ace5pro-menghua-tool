/* 梦华萤律（Menghua Tempo）WebUI —— governance 模块（V3.6.0 W2-B / F01 / F04 / F06）
 * F01：保存前 old → new Diff 预览确认弹层 + 服务维护区单步安全撤销
 * F04：diag:hooks「全端接管归属总表」8 子系统矩阵
 * F06：settings:update「升级前资产自检」折叠盘点卡
 * 约束：全部走 DOM API 构建节点；后端缺命令时温和空态；所有写入走既有命令与返回栈静默收层。
 */
import { $, execAsync, formatCmdError, isCmdOk, num, parseKV, sh } from "./bridge.js";
import { FORM_FIELDS } from "./constants.js";
import { getSettingMeta } from "./registry.js";
import { hooks, setBusy, state } from "./state.js";
import { layerBackDropQuiet, layerBackPush, layerBackRequestClose, openModal, popModalFocus, pushModalFocus, syncScrollLock, toast } from "./ui-core.js";
import {
  OWNERSHIP_IDS,
  OWNERSHIP_NAMES,
  OWNERSHIP_TARGETS,
  buildConfDiffItems,
  ownershipOwnerLabel,
  ownershipState,
  ownershipWarnings,
  parseConfTxnInfo,
  parseOwnershipKv,
  parsePreflightKv,
  preflightStatusTone,
  preflightSummary
} from "./v360-w2-pure.js";
import {
  compatDiffBadge,
  compatDiffShouldExpand,
  compatStatusLabel,
  compatVersionLine,
  parseCompatDiffKv,
  parseRuntimeStatsKv,
  runtimeBadgeText
} from "./v353-w4-pure.js";
import { evaluateCapabilityMatrix } from "./v353-w5-pure.js";

var govNav = null;
var confDiffPending = null;
var confDiffSkipSession = false;
var txnBusy = false;
var txnInfo = null;
var txnSupported = null;
var ownershipBusy = false;
var preflightBusy = false;
var preflightLoaded = false;
var runtimeStatsBusy = false;
var compatDiffBusy = false;
var compatAckBusy = false;
var compatDiffLoaded = false;

function el(tag, cls, text) {
  var node = document.createElement(tag);
  if (cls) node.className = cls;
  if (text !== undefined && text !== null) node.textContent = text;
  return node;
}

/* ================= F01 保存前 Diff 预览 ================= */

export function isConfDiffSkipSession() {
  return confDiffSkipSession;
}

function setSheetOpen(layer, id, open) {
  if (!layer) return;
  var sheet = layer.querySelector(".mx-sheet");
  if (open) {
    var wasHidden = layer.hidden;
    layer.hidden = false;
    if (wasHidden) layerBackPush(id);
    layer.classList.add("is-open");
    if (sheet) sheet.classList.add("is-in");
    syncScrollLock();
    pushModalFocus(layer);
  } else {
    layer.hidden = true;
    layer.classList.remove("is-open");
    if (sheet) sheet.classList.remove("is-in");
    popModalFocus(layer);
    syncScrollLock();
  }
}

function renderConfDiffItems(items) {
  var host = $("confDiffList");
  if (!host) return;
  host.textContent = "";
  for (var i = 0; i < items.length; i++) {
    var it = items[i];
    var row = el("div", "conf-diff-row");
    row.appendChild(el("span", "conf-diff-key", it.label + "（" + it.key + "）"));
    var val = el("span", "conf-diff-val");
    val.appendChild(el("span", "conf-diff-old", it.oldText));
    var arrow = el("span", "conf-diff-arrow", " → ");
    arrow.setAttribute("aria-hidden", "true");
    val.appendChild(arrow);
    val.appendChild(el("span", "conf-diff-new", it.newText));
    row.appendChild(val);
    host.appendChild(row);
  }
}

export function requestConfSave(pairs, run) {
  if (typeof run !== "function") return;
  if (confDiffSkipSession) { run(); return; }
  var layer = $("confDiffSheet");
  if (!layer) { run(); return; }
  var items = buildConfDiffItems(pairs, state.formBaseline || {}, FORM_FIELDS, getSettingMeta);
  if (!items.length) { run(); return; }
  renderConfDiffItems(items);
  var skip = $("confDiffSkip");
  if (skip) skip.checked = false;
  confDiffPending = run;
  setSheetOpen(layer, "confDiffSheet", true);
}

function hideConfDiffSheetQuiet() {
  var layer = $("confDiffSheet");
  if (!layer || layer.hidden) return;
  layerBackDropQuiet("confDiffSheet");
  var sheet = layer.querySelector(".mx-sheet");
  layer.hidden = true;
  layer.classList.remove("is-open");
  if (sheet) sheet.classList.remove("is-in");
  popModalFocus(layer);
  syncScrollLock();
}

export function closeConfDiffSheet() {
  var layer = $("confDiffSheet");
  if (!layer || layer.hidden) return;
  if (layerBackRequestClose("confDiffSheet")) return;
  confDiffPending = null;
  setSheetOpen(layer, "confDiffSheet", false);
}

function confirmConfDiff() {
  var run = confDiffPending;
  var skip = $("confDiffSkip");
  var skipNow = !!(skip && skip.checked);
  confDiffPending = null;
  hideConfDiffSheetQuiet();
  if (skipNow) confDiffSkipSession = true;
  if (typeof run === "function") run();
}

/* ================= F01 单步安全撤销 ================= */

function renderConfTxn(info) {
  var row = $("confUndoRow");
  var infoEl = $("confUndoInfo");
  var btn = $("confUndoBtn");
  if (!row) return;
  if (!info || !info.hasTxn) {
    row.hidden = true;
    return;
  }
  row.hidden = false;
  if (infoEl) {
    infoEl.textContent = "最近一次保存事务：" + info.count + " 项" +
      (info.conflict ? "（磁盘值已被外部修改，撤销前会自动校验）" : "");
  }
  if (btn) {
    btn.disabled = false;
    btn.textContent = "撤销上次保存（" + info.count + " 项）";
  }
}

function renderConfTxnUnsupported() {
  var row = $("confUndoRow");
  var infoEl = $("confUndoInfo");
  var btn = $("confUndoBtn");
  if (!row) return;
  row.hidden = false;
  if (infoEl) infoEl.textContent = "当前后端尚未提供保存事务撤销（需升级带 conf_txn_info / conf_undo 的主控）";
  if (btn) {
    btn.disabled = true;
    btn.textContent = "撤销上次保存";
  }
}

export async function refreshConfTxn() {
  if (txnBusy) return false;
  txnBusy = true;
  try {
    var res = await execAsync(sh("conf_txn_info"), 10000);
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      txnSupported = false;
      txnInfo = null;
      renderConfTxnUnsupported();
      return false;
    }
    txnSupported = true;
    txnInfo = parseConfTxnInfo(kv);
    renderConfTxn(txnInfo);
    return true;
  } catch (e) {
    txnSupported = false;
    txnInfo = null;
    renderConfTxnUnsupported();
    return false;
  } finally {
    txnBusy = false;
  }
}

async function doConfUndo() {
  if (txnBusy) { toast("事务撤销正在执行，请稍候再试"); return; }
  txnBusy = true;
  setBusy(true);
  try {
    var res = await execAsync(sh("conf_undo"), 15000);
    var kv = parseKV(res.out);
    if (isCmdOk(res, kv)) {
      var undone = num(kv.UNDONE_COUNT, 0);
      var msg = "已撤销上次保存（" + undone + " 项）";
      if (kv.NEED_REBOOT === "1") msg += "；部分项需重启后生效";
      toast(msg);
      if (typeof hooks.loadStatus === "function") {
        try { await hooks.loadStatus(true); } catch (e2) {}
      }
      txnBusy = false;
      await refreshConfTxn();
      return;
    }
    var code = String((kv && (kv.CODE || kv.ERR)) || "");
    if (code === "undo_conflict") {
      var keys = String((kv && kv.CONFLICT_KEYS) || "").split(/[,\s]+/).filter(function (k) { return !!k; });
      toast(keys.length
        ? ("撤销已中止：以下键已被外部修改，未做任何改动：" + keys.join("、"))
        : "撤销已中止：配置已被外部修改，未做任何改动");
    } else if (code === "no_txn") {
      toast("没有可撤销的保存事务");
    } else {
      toast(formatCmdError(res, kv, "撤销保存失败"));
    }
    txnBusy = false;
    await refreshConfTxn();
  } catch (e) {
    txnBusy = false;
    toast("撤销保存失败：" + ((e && e.message) || e));
  } finally {
    setBusy(false);
  }
}

function requestConfUndo() {
  if (txnBusy) { toast("事务撤销正在执行，请稍候再试"); return; }
  var count = txnInfo && txnInfo.count ? txnInfo.count : 0;
  openModal(
    "撤销上次保存",
    "将把最近一次配置保存涉及的 " + count + " 个键恢复为保存前的值；若磁盘值已被外部修改，本次撤销会自动中止，不会盲覆。是否继续？",
    function () { doConfUndo(); },
    { confirmText: "撤销保存", cancelText: "取消", confirmDanger: true }
  );
}

/* 归属文案：外部守护用通用友好中文，不暴露任何未开源模块内部 ID */
function ownerLabelText(owner) {
  var o = String(owner == null ? "" : owner).trim();
  if (o === "external:oc_daemon") return "外部高刷守护";
  return ownershipOwnerLabel(owner);
}

/* ================= F04 全端接管归属总表 ================= */

function ownershipOrder(items) {
  var out = [];
  var used = {};
  for (var i = 0; i < OWNERSHIP_IDS.length; i++) {
    var id = OWNERSHIP_IDS[i];
    for (var j = 0; j < items.length; j++) {
      if (items[j].id === id) { out.push(items[j]); used[id] = 1; break; }
    }
  }
  for (var k = 0; k < items.length; k++) {
    if (!used[items[k].id]) out.push(items[k]);
  }
  return out;
}

function renderOwnership(data) {
  var badge = $("ownershipBadge");
  var host = $("ownershipList");
  if (badge) {
    badge.className = "badge";
    badge.textContent = data.count + " 个子系统";
  }
  if (!host) return;
  host.textContent = "";
  var rows = ownershipOrder(data.items || []);
  if (!rows.length) {
    host.appendChild(el("div", "empty-tip", "当前后端未返回接管归属数据"));
    return;
  }
  for (var i = 0; i < rows.length; i++) {
    var rec = rows[i];
    var name = OWNERSHIP_NAMES[rec.id] || rec.id;
    var ownerText = ownerLabelText(rec.owner);
    var st = ownershipState(rec);
    var warns = ownershipWarnings(rec);
    var btn = el("button", "own-row");
    btn.type = "button";
    btn.setAttribute("data-own-id", rec.id);
    var aria = name + "，归属 " + ownerText + "，状态 " + st.text + (warns.length ? ("，" + warns.join("、")) : "") + "，点击前往对应设置";
    btn.setAttribute("aria-label", aria);
    if (rec.note) btn.setAttribute("title", rec.note);

    var main = el("span", "own-main");
    main.appendChild(el("span", "own-name", name));
    main.appendChild(el("span", "own-owner", ownerText));
    btn.appendChild(main);

    var end = el("span", "own-end");
    end.appendChild(el("span", "own-pill is-" + st.tone, st.text));
    if (warns.length) {
      var warnBox = el("span", "own-warns");
      for (var w = 0; w < warns.length; w++) warnBox.appendChild(el("span", "own-warn", warns[w]));
      end.appendChild(warnBox);
    }
    btn.appendChild(end);
    host.appendChild(btn);
  }
}

function renderOwnershipUnsupported() {
  var badge = $("ownershipBadge");
  var host = $("ownershipList");
  if (badge) {
    badge.className = "badge";
    badge.textContent = "当前后端不支持";
  }
  if (!host) return;
  host.textContent = "";
  host.appendChild(el("div", "empty-tip", "当前后端尚未提供接管归属总表（需升级带 ownership 命令的主控）"));
}

export async function refreshOwnership() {
  if (ownershipBusy) return false;
  ownershipBusy = true;
  var btn = $("ownershipRefreshBtn");
  if (btn) btn.disabled = true;
  try {
    var res = await execAsync(sh("ownership"), 12000);
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      renderOwnershipUnsupported();
      return false;
    }
    var data = parseOwnershipKv(kv);
    renderOwnership(data);
    return true;
  } catch (e) {
    renderOwnershipUnsupported();
    return false;
  } finally {
    ownershipBusy = false;
    if (btn) btn.disabled = false;
  }
}

/* ================= F06 升级前资产自检 ================= */

function renderPreflightBadge(sum) {
  var badge = $("preflightBadge");
  if (!badge) return;
  badge.className = "badge" + (sum && sum.tone ? (" " + sum.tone) : "");
  badge.textContent = sum ? sum.text : "未检测";
}

function renderPreflight(data, sum) {
  renderPreflightBadge(sum);
  var host = $("preflightList");
  if (!host) return;
  host.textContent = "";
  var items = data.items || [];
  if (!items.length) {
    host.appendChild(el("div", "empty-tip", "当前后端未返回资产盘点明细"));
    return;
  }
  for (var i = 0; i < items.length; i++) {
    var it = items[i];
    var tone = preflightStatusTone(it.status);
    var row = el("div", "pf-row");
    row.setAttribute("data-pf-id", it.id);
    row.appendChild(el("span", "pf-dot is-" + tone));
    var text = el("span", "pf-text");
    text.appendChild(el("span", "pf-label", it.label));
    if (it.detail) text.appendChild(el("span", "pf-detail", it.detail));
    row.appendChild(text);
    host.appendChild(row);
  }
}

function renderPreflightUnsupported() {
  renderPreflightBadge({ text: "未检测", tone: "" });
  var host = $("preflightList");
  if (!host) return;
  host.textContent = "";
  host.appendChild(el("div", "empty-tip", "当前后端尚未提供升级前资产自检（需升级带 preflight_audit 命令的主控）"));
}

export async function runPreflightAudit() {
  if (preflightBusy) return false;
  preflightBusy = true;
  var btn = $("preflightRefreshBtn");
  if (btn) btn.disabled = true;
  try {
    var res = await execAsync(sh("preflight_audit"), 12000);
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      preflightLoaded = true;
      renderPreflightUnsupported();
      return false;
    }
    preflightLoaded = true;
    var data = parsePreflightKv(kv);
    renderPreflight(data, preflightSummary(kv));
    return true;
  } catch (e) {
    preflightLoaded = true;
    renderPreflightUnsupported();
    return false;
  } finally {
    preflightBusy = false;
    if (btn) btn.disabled = false;
  }
}

export function isPreflightLoaded() {
  return preflightLoaded;
}

/* ================= F07 后台运行与零跑电计数器 ================= */

function hideRuntimeStatsCard() {
  var card = $("runtimeStatsCard");
  if (card) card.hidden = true;
}

function rtMetric(label, value) {
  var sp = el("span", "rt-metric");
  sp.appendChild(document.createTextNode(label + " "));
  sp.appendChild(el("b", "", String(value == null ? 0 : value)));
  return sp;
}

function renderRuntimeStats(data) {
  var card = $("runtimeStatsCard");
  var host = $("runtimeStatsList");
  if (!card || !host) return;
  var rows = data && Array.isArray(data.rows) ? data.rows : [];
  if (!rows.length) { hideRuntimeStatsCard(); return; }
  var badge = $("runtimeStatsBadge");
  if (badge) {
    badge.className = "badge rt-badge";
    badge.textContent = runtimeBadgeText(data);
  }
  host.textContent = "";
  for (var i = 0; i < rows.length; i++) {
    var rec = rows[i];
    var row = el("div", "rt-row");
    var head = el("div", "rt-head");
    head.appendChild(el("span", "rt-name", rec.label || rec.id));
    head.appendChild(el("span", "rt-pill " + (rec.running ? "is-run" : "is-idle"),
      rec.running ? ("运行中 PID " + (rec.pid || "—")) : "待机零进程"));
    row.appendChild(head);
    var metrics = el("div", "rt-metrics");
    metrics.appendChild(rtMetric("唤醒/巡检", rec.metricA));
    metrics.appendChild(rtMetric("零 fork/幂等跳过", rec.metricB));
    metrics.appendChild(rtMetric("写节点/动作", rec.metricC));
    row.appendChild(metrics);
    if (rec.note) row.appendChild(el("div", "rt-note", rec.note));
    host.appendChild(row);
  }
  card.hidden = false;
}

export async function refreshRuntimeStats() {
  if (runtimeStatsBusy) return false;
  runtimeStatsBusy = true;
  var btn = $("runtimeStatsRefreshBtn");
  if (btn) btn.disabled = true;
  try {
    var res = await execAsync(sh("runtime_stats"), 10000);
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      hideRuntimeStatsCard();
      return false;
    }
    var data = parseRuntimeStatsKv(kv);
    if (!data.rows.length) {
      hideRuntimeStatsCard();
      return false;
    }
    renderRuntimeStats(data);
    return true;
  } catch (e) {
    hideRuntimeStatsCard();
    return false;
  } finally {
    runtimeStatsBusy = false;
    if (btn) btn.disabled = false;
  }
}

/* ================= F10 OTA 前后底层兼容差异 ================= */

function hideCompatDiffCard() {
  var card = $("compatDiffCard");
  if (card) card.hidden = true;
}

function renderCompatBadge(badge) {
  var node = $("compatDiffBadge");
  if (!node) return;
  node.className = "badge compat-badge" + (badge && badge.tone ? (" " + badge.tone) : "");
  node.textContent = badge && badge.text ? badge.text : "待比对";
}

function createCompatRow(it) {
  var status = it && it.status ? it.status : "changed";
  var row = el("div", "compat-row is-" + status);
  var head = el("div", "compat-row-head");
  head.appendChild(el("span", "compat-name", it.label || it.id));
  if (status !== "unchanged") {
    head.appendChild(el("span", "compat-pill is-" + status, compatStatusLabel(status)));
  }
  row.appendChild(head);
  if (status === "unchanged") {
    row.appendChild(el("div", "compat-same", "✓ 与基线一致（" + (it.curVal || "—") + "）"));
    return row;
  }
  var vals = el("div", "compat-vals");
  vals.appendChild(el("span", "compat-vals-old", it.prevVal || "—"));
  vals.appendChild(document.createTextNode(" → "));
  vals.appendChild(el("span", "compat-vals-cur", it.curVal || "—"));
  row.appendChild(vals);
  if (it.note) row.appendChild(el("div", "compat-note", "恢复建议：" + it.note));
  return row;
}

function renderCompatDiff(data) {
  var card = $("compatDiffCard");
  var host = $("compatDiffList");
  if (!card || !host) return;
  card.hidden = false;
  renderCompatBadge(compatDiffBadge(data));
  var ver = $("compatVersionBar");
  if (ver) ver.textContent = compatVersionLine(data);
  var ack = $("compatDiffAckBtn");
  if (ack) ack.hidden = !(data && data.otaPendingAck === true);
  card.classList.toggle("is-regressed", !!(data && data.regressedCount > 0));
  host.textContent = "";
  var items = data && Array.isArray(data.items) ? data.items : [];
  if (!items.length) {
    host.appendChild(el("div", "empty-tip", "当前后端尚未提供兼容差异明细"));
  } else {
    for (var i = 0; i < items.length; i++) host.appendChild(createCompatRow(items[i]));
  }
  card.open = compatDiffShouldExpand(data);
}

export async function refreshCompatDiff() {
  if (compatDiffBusy) return false;
  compatDiffBusy = true;
  var btn = $("compatDiffRefreshBtn");
  if (btn) btn.disabled = true;
  try {
    var res = await execAsync(sh("compat_diff"), 12000);
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      hideCompatDiffCard();
      return false;
    }
    if (kv.DIFF_COUNT === undefined && kv.HAS_BASELINE === undefined) {
      hideCompatDiffCard();
      return false;
    }
    var data = parseCompatDiffKv(kv);
    compatDiffLoaded = true;
    renderCompatDiff(data);
    return true;
  } catch (e) {
    hideCompatDiffCard();
    return false;
  } finally {
    compatDiffBusy = false;
    if (btn) btn.disabled = false;
  }
}

export async function ackCompatBaseline() {
  if (compatAckBusy) return;
  compatAckBusy = true;
  var btn = $("compatDiffAckBtn");
  if (btn) btn.disabled = true;
  try {
    var res = await execAsync(sh("ota_ack"), 15000);
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      toast(formatCmdError(res, kv, "确认新系统基线失败"));
      return;
    }
    toast("已确认新系统基线");
    await refreshCompatDiff();
    if (typeof hooks.loadStatus === "function") {
      try { await hooks.loadStatus(true); } catch (e2) {}
    }
  } catch (e) {
    toast("确认新系统基线失败，请稍后重试");
  } finally {
    compatAckBusy = false;
    if (btn) btn.disabled = false;
  }
}

/* ================= W5-B1 N03：本机适配层级与能力台账 ================= */

var CAPABILITY_LEVEL_SET = {
  verified: "verified",
  probed: "probed",
  experimental: "experimental",
  unsupported: "unsupported"
};

function capabilityLevelTone(level) {
  return CAPABILITY_LEVEL_SET[level] || "unsupported";
}

function renderCapabilityRow(it) {
  var row = el("div", "cap-row");
  row.setAttribute("data-cap-id", it.id);
  var head = el("div", "cap-head");
  head.appendChild(el("span", "cap-name", it.label));
  head.appendChild(el("span", "cap-pill is-" + capabilityLevelTone(it.level), it.levelText));
  row.appendChild(head);
  row.appendChild(el("div", "cap-evidence", it.evidence));
  return row;
}

/* 纯前端台账：只读既有 state.status 快照，零 su / 零新增后端命令；
 * 子页打开、卡片展开或状态刷新时由既有渲染钩子调用（未就绪温和显示等待同步）。 */
export function renderCapabilityTierCard(statusKv) {
  var card = $("capabilityTierCard");
  if (!card) return;
  if (!card.open && state.subpage !== "settings:update") return;
  var data = evaluateCapabilityMatrix(statusKv);
  var badge = $("capabilityTierBadge");
  if (badge) {
    badge.className = "badge cap-badge" + (data.ready && data.tierBadge ? (" " + data.tierBadge) : "");
    badge.textContent = data.ready ? data.tierText : "等待状态同步…";
  }
  var bar = $("capabilityDeviceBar");
  if (bar) bar.textContent = data.ready ? data.deviceLine : "等待状态同步…";
  var host = $("capabilityTierList");
  if (!host) return;
  host.textContent = "";
  if (!data.ready) {
    host.appendChild(el("div", "empty-tip", "等待状态同步…"));
    return;
  }
  for (var i = 0; i < data.items.length; i++) host.appendChild(renderCapabilityRow(data.items[i]));
}

/* ================= 绑定 ================= */

export function bindGovernance(opts) {
  opts = opts || {};
  govNav = (typeof opts.jumpToCard === "function") ? opts.jumpToCard : null;

  var confirmBtn = $("confDiffConfirm");
  if (confirmBtn) confirmBtn.addEventListener("click", confirmConfDiff);
  var diffLayer = $("confDiffSheet");
  if (diffLayer) {
    diffLayer.addEventListener("click", function (e) {
      if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close")) closeConfDiffSheet();
    });
  }
  var undoBtn = $("confUndoBtn");
  if (undoBtn) undoBtn.addEventListener("click", requestConfUndo);

  var ownRefresh = $("ownershipRefreshBtn");
  if (ownRefresh) ownRefresh.addEventListener("click", function () { refreshOwnership(); });
  var ownList = $("ownershipList");
  if (ownList) {
    ownList.addEventListener("click", function (e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-own-id]") : null;
      if (!btn || !ownList.contains(btn)) return;
      var id = btn.getAttribute("data-own-id") || "";
      var target = OWNERSHIP_TARGETS[id];
      if (target && govNav) {
        try { govNav(target.tab, target.subpage, target.card); } catch (err) {}
      }
    });
  }

  var pfRefresh = $("preflightRefreshBtn");
  if (pfRefresh) pfRefresh.addEventListener("click", function () { runPreflightAudit(); });
  var pfCard = $("preflightCard");
  if (pfCard) {
    pfCard.addEventListener("toggle", function () {
      if (pfCard.open && !preflightLoaded) runPreflightAudit();
    });
  }

  var rtRefresh = $("runtimeStatsRefreshBtn");
  if (rtRefresh) rtRefresh.addEventListener("click", function () { refreshRuntimeStats(); });
  var cdRefresh = $("compatDiffRefreshBtn");
  if (cdRefresh) cdRefresh.addEventListener("click", function () { refreshCompatDiff(); });
  var cdAck = $("compatDiffAckBtn");
  if (cdAck) cdAck.addEventListener("click", function () { ackCompatBaseline(); });
  var cdCard = $("compatDiffCard");
  if (cdCard) {
    cdCard.addEventListener("toggle", function () {
      if (cdCard.open && !compatDiffLoaded) refreshCompatDiff();
    });
  }
  var capCard = $("capabilityTierCard");
  if (capCard) {
    capCard.addEventListener("toggle", function () {
      if (capCard.open) renderCapabilityTierCard(state.statusFailed ? null : state.status);
    });
  }
}
