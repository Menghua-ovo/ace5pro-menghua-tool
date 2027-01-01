/* 梦华萤律（Menghua Tempo）WebUI —— diag 模块（由 webroot-src 构建为 webroot/app.js） */
import { UI_CONFLICT_LAST_SCAN_KEY, UPDATE_ERR, UPDATE_HOSTS, UPDATE_URLS } from "./constants.js";
import { $, execAsync, formatCmdError, getShellFeatures, hasKsu, isCmdOk, moduleDir, onEl, openExternal, parseKV, sh, shArgs, shQuote, shareShellLocalFile } from "./bridge.js";
import { detectDeviceTier } from "./registry.js";
import { hooks, readUiPref, setBusy, state, writeUiPref } from "./state.js";
import { applySubcardStyle, applyThemeMode, applyThemePreset, applyUiDensity, applyUiStyle, createInlineNotice, openModal, layerBackPush, layerBackRequestClose, popModalFocus, pushModalFocus, syncScrollLock, toast } from "./ui-core.js";
import { loadCsvData, renderCsvSelectFromLines } from "./sessions.js";
import { loadStorageStats } from "./storage.js";
import { getBundleExportArgs, isBundleReproTruncated } from "./bundle-preview.js";
import { PRESET_FIELDS, presetById } from "./presets.js";
import { VOTABLE_QUICK_NODES, formatClockHm, formatVoterConclusion, formatVotersSnapshot, isVotableNodeName, isValidConfPair, parseNodeVotersKv, summarizeWriteOutcome } from "./strategy.js";

var voterState = {
  node: "",
  parsed: null,
  reqGen: 0
};

function renderVoterQuickBar(activeNode) {
  var bar = $("voterQuickBar");
  if (!bar) return;
  bar.textContent = "";
  var list = VOTABLE_QUICK_NODES.slice();
  if (activeNode && list.indexOf(activeNode) < 0 && isVotableNodeName(activeNode)) {
    list.unshift(activeNode);
  }
  for (var i = 0; i < list.length; i++) {
    var name = list[i];
    var btn = document.createElement("button");
    btn.type = "button";
    btn.className = "voter-quick-chip" + (name === activeNode ? " is-active" : "");
    btn.setAttribute("role", "tab");
    btn.setAttribute("aria-selected", name === activeNode ? "true" : "false");
    btn.textContent = name;
    btn.addEventListener("click", (function (targetName) {
      return function () { loadNodeVoters(targetName); };
    })(name));
    bar.appendChild(btn);
  }
}

function renderVoterEmpty(msg, isWarn) {
  var list = $("voterList");
  var sum = $("voterSummaryCard");
  var fb = $("voterForceBanner");
  var concl = $("voterConclusionBanner");
  if (sum) sum.hidden = true;
  if (fb) fb.hidden = true;
  if (concl) concl.hidden = true;
  if (!list) return;
  list.textContent = "";
  var tip = document.createElement("div");
  tip.className = isWarn ? "voter-empty-msg is-warn" : "voter-empty-msg";
  tip.textContent = msg;
  list.appendChild(tip);
}

function renderVoterResult(parsed) {
  voterState.parsed = parsed;
  var totalN = typeof parsed.totalCount === "number" ? parsed.totalCount : parsed.voters.length;
  var activeN = typeof parsed.activeCount === "number" ? parsed.activeCount : parsed.voters.length;
  if ($("voterSheetTitle")) $("voterSheetTitle").textContent = (parsed.node || "节点") + " 实时选票";
  var conclData = formatVoterConclusion(parsed);
  if ($("voterSheetSub")) {
    $("voterSheetSub").textContent = conclData.subline || (parsed.voteTypeText + " · " + activeN + " 条有效 / 共 " + totalN + " 条");
  }
  var concl = $("voterConclusionBanner");
  if (concl) {
    concl.hidden = false;
    concl.className = "voter-conclusion-banner tone-" + (conclData.tone || "ok");
    concl.textContent = conclData.headline;
  }
  var sum = $("voterSummaryCard");
  if (sum) {
    sum.hidden = false;
    if ($("voterEffVal")) $("voterEffVal").textContent = parsed.effectiveValText || "—";
    if ($("voterWinnerText")) {
      if (parsed.forceActive) {
        $("voterWinnerText").textContent = "强制覆盖 · " + (parsed.forceValText || "—");
      } else if (parsed.isTied && parsed.winners && parsed.winners.length > 1) {
        var preview = parsed.winners.slice(0, 2).map(function (w) { return w.label; }).join(" / ");
        $("voterWinnerText").textContent = "并列胜出（" + parsed.winners.length + " 项）：" + preview + (parsed.winners.length > 2 ? "…" : "");
      } else if (parsed.effectiveClient) {
        $("voterWinnerText").textContent = parsed.effectiveClientLabel + " (" + parsed.effectiveClient + ")";
      } else if (parsed.winners && parsed.winners.length === 1) {
        $("voterWinnerText").textContent = parsed.winners[0].label + " (" + parsed.winners[0].client + ")";
      } else {
        $("voterWinnerText").textContent = activeN > 0 ? ("共 " + activeN + " 条激活票（无单一胜出）") : "无活跃投票";
      }
    }
  }
  var fb = $("voterForceBanner");
  if (fb) {
    if (parsed.forceActive) {
      fb.hidden = false;
      fb.textContent = "当前节点处于强制覆盖态（DEBUG_FORCE_CLIENT = " +
        (parsed.forceValText || parsed.forceVal || "—") + "），下方普通内核选票已暂被旁路。";
    } else {
      fb.hidden = true;
      fb.textContent = "";
    }
  }
  var list = $("voterList");
  if (!list) return;
  list.textContent = "";
  if (!parsed.voters.length) {
    var empty = document.createElement("div");
    empty.className = "voter-empty-msg";
    empty.textContent = "当前没有活跃的投票者（节点处于默认放行/空闲态）。";
    list.appendChild(empty);
    return;
  }
  for (var i = 0; i < parsed.voters.length; i++) {
    var v = parsed.voters[i];
    var row = document.createElement("div");
    row.className = "voter-row" + (v.isWinner ? " is-winner" : "") + (!v.enabled ? " is-disabled" : "");
    var left = document.createElement("div");
    left.className = "voter-row-main";
    var titleLine = document.createElement("div");
    titleLine.className = "voter-row-title";
    var labelEl = document.createElement("span");
    labelEl.className = "voter-row-label";
    labelEl.textContent = v.label;
    titleLine.appendChild(labelEl);
    if (v.isWinner) {
      var badge = document.createElement("span");
      badge.className = "voter-win-tag";
      badge.textContent = parsed.isTied ? "并列胜出" : "当前胜出";
      titleLine.appendChild(badge);
    }
    var codeEl = document.createElement("span");
    codeEl.className = "voter-row-client";
    codeEl.textContent = v.client + (v.enabled ? "" : " · 未激活");
    left.appendChild(titleLine);
    left.appendChild(codeEl);

    var valEl = document.createElement("b");
    valEl.className = "voter-row-val";
    valEl.textContent = v.valText;

    row.appendChild(left);
    row.appendChild(valEl);
    list.appendChild(row);
  }
}

async function loadNodeVoters(nodeName) {
  var target = String(nodeName || "").trim();
  if (!isVotableNodeName(target)) {
    target = "UFCS_CURR";
  }
  voterState.node = target;
  voterState.parsed = null;
  var gen = ++voterState.reqGen;
  renderVoterQuickBar(target);
  if ($("voterSheetTitle")) $("voterSheetTitle").textContent = target + " 实时选票";
  if ($("voterSheetSub")) $("voterSheetSub").textContent = "正在只读采集内核选票…";
  renderVoterEmpty("正在读取 " + target + " 的实时投票者…", false);
  if (!hasKsu()) {
    if ($("voterSheetSub")) $("voterSheetSub").textContent = "离线预览模式";
    renderVoterEmpty("当前处于无 KernelSU 离线预览环境，实机打开后可按需读取内核实时选票。", false);
    return false;
  }
  var res = await execAsync(sh("node_voters " + shQuote(target)), 12000);
  if (gen !== voterState.reqGen) return false;
  var kv = parseKV(res.out);
  if (!isCmdOk(res, kv)) {
    var code = String((kv && kv.CODE) || "").trim();
    if (code === "unknown_cmd") {
      if ($("voterSheetSub")) $("voterSheetSub").textContent = "等待后端升级至 V3.3.0";
      renderVoterEmpty("当前运行的模块后端尚未包含 node_voters 子命令；刷入 V3.3.0 主控后端后即可一键透视全部实时选票。", true);
    } else if (code === "node_not_found") {
      if ($("voterSheetSub")) $("voterSheetSub").textContent = "节点不可用";
      renderVoterEmpty("当前内核未暴露 " + target + " 投票节点，可点击上方快捷标签查看其他核心节点。", true);
    } else {
      if ($("voterSheetSub")) $("voterSheetSub").textContent = "读取失败";
      renderVoterEmpty(formatCmdError(res, kv, "读取实时选票失败"), true);
    }
    return false;
  }
  var parsed = parseNodeVotersKv(kv);
  if (!parsed.node) parsed.node = target;
  renderVoterResult(parsed);
  return true;
}

export function openVoterSheet(nodeName) {
  var layer = $("voterSheet");
  if (!layer) return;
  var sheet = layer.querySelector(".mx-sheet");
  if (!sheet) return;
  var wasHidden = layer.hidden;
  layer.classList.remove("is-open");
  sheet.classList.remove("is-in", "is-out");
  layer.hidden = false;
  if (wasHidden) layerBackPush("voterSheet");
  syncScrollLock();
  pushModalFocus(layer);
  var started = false;
  function startAnim() {
    if (started) return;
    started = true;
    layer.classList.add("is-open");
    sheet.classList.add("is-in");
  }
  requestAnimationFrame(function () { requestAnimationFrame(startAnim); });
  setTimeout(startAnim, 32);
  loadNodeVoters(nodeName || voterState.node || "UFCS_CURR").catch(function () {});
}

export function closeVoterSheet() {
  var layer = $("voterSheet");
  if (!layer || layer.hidden) return;
  if (layerBackRequestClose("voterSheet")) return;
  voterState.reqGen++;
  var sheet = layer.querySelector(".mx-sheet");
  if (sheet) {
    sheet.classList.remove("is-in");
    sheet.classList.add("is-out");
  }
  layer.classList.remove("is-open");
  setTimeout(function () {
    layer.hidden = true;
    if (sheet) sheet.classList.remove("is-out");
    popModalFocus(layer);
    syncScrollLock();
  }, 240);
}

export function refreshVoterSheet() {
  if (!voterState.node) return;
  loadNodeVoters(voterState.node).then(function (ok) {
    if (ok) toast("实时选票已刷新");
  }).catch(function () {});
}

export function copyVoterSnapshot() {
  if (!voterState.parsed) {
    toast("暂无可复制的选票快照");
    return;
  }
  var text = formatVotersSnapshot(voterState.parsed);
  if (!text) {
    toast("暂无可复制的选票快照");
    return;
  }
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
      toast(ok ? "已复制选票排障快照" : "复制失败，请手动截图");
    } catch (e) {
      toast("复制失败，请手动截图");
    }
  };
  try {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(function () { toast("已复制选票排障快照"); }, fallback);
      return;
    }
  } catch (e) {}
  fallback();
}

function renderNodesFromLines(lines) {
  var host = $("nodesList");
  var mmiVal = null;
  var favs = [];
  var effMap = {};
  for (var i = 0; i < lines.length; i++) {
    var line = lines[i];
    if (line.indexOf("MMI=") === 0) {
      mmiVal = line.slice(4);
    } else if (line.indexOf("FAV=") === 0) {
      var p = line.slice(4).split("|");
      favs.push({ name: p[0], fa: p[1], fv: p[2] });
    } else if (line.indexOf("EFF=") === 0) {
      var ep = line.slice(4).split("|");
      effMap[ep[0]] = ep[1] || "NA";
    }
  }
  host.textContent = "";
  function appendNodeRow(name, isForced, metaPrefix, metaBold, metaSuffix, tappable) {
    var row = document.createElement(tappable ? "button" : "div");
    if (tappable) {
      row.type = "button";
      row.setAttribute("data-voter-node", name);
      row.addEventListener("click", function () { openVoterSheet(name); });
    }
    row.className = "node-item" + (isForced ? " forced" : "") + (tappable ? " is-tappable" : "");
    var nEl = document.createElement("span");
    nEl.className = "node-name";
    nEl.textContent = name;
    var mEl = document.createElement("span");
    mEl.className = "node-meta";
    mEl.appendChild(document.createTextNode(metaPrefix));
    var bEl = document.createElement("b");
    bEl.textContent = metaBold;
    mEl.appendChild(bEl);
    if (metaSuffix) mEl.appendChild(document.createTextNode(metaSuffix));
    row.appendChild(nEl);
    row.appendChild(mEl);
    if (tappable) {
      var chev = document.createElement("span");
      chev.className = "node-chev";
      chev.setAttribute("aria-hidden", "true");
      chev.textContent = "›";
      row.appendChild(chev);
    }
    host.appendChild(row);
  }
  if (mmiVal !== null) {
    appendNodeRow("mmi_charging_enable", mmiVal === "0", "当前 ", mmiVal, "", false);
  }
  for (var j = 0; j < favs.length; j++) {
    var n = favs[j];
    var eff = effMap[n.name] || "NA";
    appendNodeRow(n.name, n.fa === "1", "force=", n.fa + ":" + n.fv, " · eff=" + eff, isVotableNodeName(n.name));
  }
  var subEl = $("nodesSubtitle");
  if (subEl && favs.length > 0) {
    subEl.textContent = favs.length + " 个核心强控节点 · 点击查看实时选票";
  }
  if (!host.childNodes.length) {
    var empty = document.createElement("div");
    empty.className = "empty-tip";
    empty.textContent = "未能读取节点信息";
    host.appendChild(empty);
  }
}

export async function loadDiag(includeCsvChart) {
  var res = await execAsync(sh("diag"));
  var kv = parseKV(res.out);
  if (!isCmdOk(res, kv)) {
    if (hasKsu()) toast(formatCmdError(res, kv, "加载诊断信息失败"));
    return false;
  }
  var raw = String(res.out || "");
  var split = raw.split(/\r?\n---BEGIN---(?:\r?\n|$)/);
  var headLines = split[0].split(/\r?\n/);
  renderNodesFromLines(headLines);
  var firstCsv = renderCsvSelectFromLines(headLines);
  state.rawLogs = split.length > 1 ? split.slice(1).join("\n---BEGIN---\n") : "(暂无日志)";
  renderLogs();
  if (includeCsvChart && firstCsv) {
    await loadCsvData(firstCsv);
  }
  loadAdvInfo(false).catch(function () {});
  runConflictScan(false).catch(function () {});
  loadStorageStats().catch(function () {});
  return true;
}

/* V3.2.0 3B：冲突模块一键只读体检（结果同时附带在脱敏诊断包 02_state/conflicts.txt） */
var conflictBusy = false;
var CONFLICT_DOMAIN_LABELS = {
  charging: "充电控流",
  shell_temp: "门控壳温注入",
  zram: "ZRAM / LZ4KDS",
  touch: "触控采样率",
  jierong: "电池解容",
  volume: "媒体音量"
};

async function resolveConflict(action, id, domains) {
  var res = await execAsync(sh("conflict_resolve " + action + " " + shQuote(id) + " " + shQuote(domains)));
  var kv = parseKV(res.out);
  if (!isCmdOk(res, kv)) {
    toast(formatCmdError(res, kv, "冲突裁决失败"));
    return false;
  }
  toast(kv.REBOOT_REQUIRED === "1" ? "已保存，重启后生效" : "已生效");
  await runConflictScan(false);
  if (hooks && typeof hooks.loadStatus === "function") {
    try { await hooks.loadStatus(true); } catch (e) {}
  }
  return true;
}

function renderConflictReport(kv) {
  var badge = $("conflictBadge");
  var list = $("conflictList");
  if (!list) return;
  list.textContent = "";
  var total = Number(kv && kv.CONFLICT_COUNT) || 0;
  var high = Number(kv && kv.HIGH_COUNT) || 0;
  var scanned = Number(kv && kv.SCANNED_MODULES) || 0;
  var scanTime = formatClockHm(Date.now());
  state.lastConflictScanAt = scanTime;
  writeUiPref(UI_CONFLICT_LAST_SCAN_KEY, scanTime);
  if ($("conflictLastScanTip")) {
    $("conflictLastScanTip").textContent = "上次检查时间：" + scanTime + " · 已扫描 " + scanned + " 个模块（只读检测，绝不静默篡改配置）";
  }
  if (badge) {
    badge.className = "badge";
    if (total === 0) {
      badge.classList.add("ok");
      badge.textContent = "无冲突 · 已扫 " + scanned;
    } else if (high > 0) {
      badge.classList.add("danger");
      badge.textContent = high + " 高危 / 共 " + total;
    } else {
      badge.classList.add("warn");
      badge.textContent = total + " 项重叠";
    }
  }
  var dirConf = $("dirDiagConflictsVal");
  if (dirConf) {
    dirConf.classList.remove("is-ok", "is-warn", "is-muted");
    if (total === 0) {
      dirConf.textContent = "无冲突 · " + scanned + " 模块";
      dirConf.classList.add("is-ok");
    } else if (high > 0) {
      dirConf.textContent = high + " 高危 / 共 " + total;
      dirConf.classList.add("is-warn");
    } else {
      dirConf.textContent = total + " 项重叠";
      dirConf.classList.add("is-warn");
    }
  }
  if (total === 0) {
    var okBox = document.createElement("div");
    okBox.className = "conflict-item is-ok";
    var okHead = document.createElement("div");
    okHead.className = "conflict-item-head";
    var okTitle = document.createElement("b");
    okTitle.textContent = "未发现明显冲突模块";
    okHead.appendChild(okTitle);
    var okDesc = document.createElement("p");
    okDesc.textContent = "已只读扫描 " + scanned + " 个其他模块；导出脱敏诊断包时会自动附带完整模块清单（02_state/conflicts.txt）。";
    okBox.appendChild(okHead);
    okBox.appendChild(okDesc);
    list.appendChild(okBox);
    return;
  }
  for (var i = 1; i <= total; i++) {
    var id = String((kv && kv["CONFLICT_" + i + "_ID"]) || "").trim();
    var name = String((kv && kv["CONFLICT_" + i + "_NAME"]) || id).trim();
    var ver = String((kv && kv["CONFLICT_" + i + "_VERSION"]) || "").trim();
    var level = String((kv && kv["CONFLICT_" + i + "_LEVEL"]) || "warn").trim();
    var reason = String((kv && kv["CONFLICT_" + i + "_REASON"]) || "存在潜在功能重叠").trim();
    var domains = String((kv && kv["CONFLICT_" + i + "_DOMAINS"]) || "").trim();
    var yielded = String((kv && kv["CONFLICT_" + i + "_OUR_YIELDED"]) || "0") === "1";
    var acked = String((kv && kv["CONFLICT_" + i + "_ACKED"]) || "0") === "1";
    if (!id) continue;
    var row = document.createElement("div");
    row.className = "conflict-item" + (level === "high" ? " is-high" : "");
    var head = document.createElement("div");
    head.className = "conflict-item-head";
    var title = document.createElement("b");
    title.textContent = name + (name !== id ? (" (" + id + ")") : "") + (ver ? (" " + ver) : "");
    var pill = document.createElement("span");
    pill.className = "node-pill " + (level === "high" ? "warn" : "offline");
    if (acked) {
      pill.className = "node-pill offline";
      pill.textContent = "已确认保留对方";
    } else if (yielded) {
      pill.className = "node-pill warn";
      pill.textContent = "已自动避让";
    } else {
      pill.textContent = level === "high" ? "高危冲突" : "重叠提醒";
    }
    head.appendChild(title);
    head.appendChild(pill);
    var desc = document.createElement("p");
    desc.textContent = reason;
    row.appendChild(head);
    row.appendChild(desc);
    if (domains) {
      var domBox = document.createElement("div");
      domBox.className = "conflict-domains";
      var dl = domains.split(",");
      var domLabels = [];
      for (var di = 0; di < dl.length; di++) {
        var dk = String(dl[di] || "").trim();
        if (!dk) continue;
        var label = CONFLICT_DOMAIN_LABELS[dk] || dk;
        domLabels.push(label);
        var b = document.createElement("span");
        b.className = "conflict-domain-badge";
        b.textContent = label;
        domBox.appendChild(b);
      }
      row.appendChild(domBox);
      var actBox = document.createElement("div");
      actBox.className = "conflict-actions";
      var btnDel = document.createElement("button");
      btnDel.type = "button";
      btnDel.className = "miuix-btn primary small";
      btnDel.textContent = "标记卸载该模块并启用本功能";
      btnDel.addEventListener("click", function (idv, domv, namev) {
        return function () {
          openModal(
            "确认标记卸载冲突模块",
            "仅为该模块写入 disable + remove 标记（绝不删除其文件），重启后由管理器调用其 uninstall.sh 正规卸载；同时开启本模块对应功能：" + namev + "。",
            function () { resolveConflict("uninstall_theirs", idv, domv); }
          );
        };
      }(id, domains, domLabels.join(" / ") || domains));
      var btnKeep = document.createElement("button");
      btnKeep.type = "button";
      btnKeep.className = "miuix-btn neutral small";
      btnKeep.textContent = "保留该模块（停用本模块冲突项）";
      btnKeep.addEventListener("click", function (idv, domv) {
        return function () { resolveConflict("keep_theirs", idv, domv); };
      }(id, domains));
      actBox.appendChild(btnDel);
      actBox.appendChild(btnKeep);
      row.appendChild(actBox);
    }
    list.appendChild(row);
  }
}

export async function runConflictScan(showToast) {
  if (conflictBusy) return false;
  conflictBusy = true;
  var btn = $("conflictScanBtn");
  if (btn) { btn.disabled = true; btn.textContent = "检测中…"; }
  try {
    var res = await execAsync(sh("conflicts"));
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      if (showToast && hasKsu()) toast(formatCmdError(res, kv, "冲突检测失败"));
      return false;
    }
    renderConflictReport(kv);
    if (showToast) {
      var cnt = Number(kv.CONFLICT_COUNT) || 0;
      toast(cnt === 0 ? "冲突检测完成：未发现明显冲突模块" : ("冲突检测完成：发现 " + cnt + " 个潜在冲突模块"));
    }
    return true;
  } finally {
    conflictBusy = false;
    if (btn) { btn.disabled = false; btn.textContent = "一键检测冲突模块"; }
  }
}

/* V3.1.0 2A/2E-2：多协议握手与链路阻抗只读展示（按需调用，不进 2s 轮询） */
function setAdvText(id, text) {
  var el = $(id);
  if (!el) return;
  var s = String(text == null ? "" : text).trim();
  el.textContent = s || "—";
}

export function renderAdvInfo(kv) {
  kv = kv || {};
  var proto = String(kv.PROTOCOL_TYPE || "").trim();
  var fast = String(kv.FAST_CHG_TYPE || "").trim();
  var protoBits = [];
  if (proto) {
    if (proto === "0") protoBits.push("未握手 / 5V");
    else protoBits.push(proto);
  }
  if (fast && fast !== proto && fast !== "0") protoBits.push("fast=" + fast);
  if (!protoBits.length && kv.CHARGE_TYPE) protoBits.push("type=" + kv.CHARGE_TYPE);
  setAdvText("advProto", protoBits.join(" · "));
  var dirAdv = $("dirDiagAdvVal");
  if (dirAdv) {
    dirAdv.classList.remove("is-ok", "is-warn", "is-muted");
    if (protoBits.length && proto !== "0") {
      dirAdv.textContent = protoBits[0];
      dirAdv.classList.add("is-ok");
    } else {
      dirAdv.textContent = "待插电 / 点击查看";
      dirAdv.classList.add("is-muted");
    }
  }

  var adapterBits = [];
  if (String(kv.ADAPTER_T || "").trim()) adapterBits.push("适配器 " + String(kv.ADAPTER_T).trim());
  var ap = Number(kv.ADAPTER_POWER_MW);
  if (isFinite(ap) && ap > 0) adapterBits.push((ap / 1000).toFixed(1) + "W");
  if (String(kv.EMARK_CABLE_TYPE || "").trim()) adapterBits.push("线材 " + String(kv.EMARK_CABLE_TYPE).trim());
  var ep = Number(kv.EMARK_POWER_MW);
  if (isFinite(ep) && ep > 0) adapterBits.push("eMark " + (ep / 1000).toFixed(1) + "W");
  setAdvText("advAdapter", adapterBits.join(" · "));

  /* 优先消费真实握手 PDO/APDO 键；为空时才回退内核投票者列表 */
  var pdBits = [];
  if (String(kv.PPS_PDO_ACTIVE || "").trim()) pdBits.push("PPS " + String(kv.PPS_PDO_ACTIVE).trim());
  if (String(kv.UFCS_PDOS || "").trim()) pdBits.push("UFCS " + String(kv.UFCS_PDOS).trim());
  if (String(kv.PPS_PDOS || "").trim()) pdBits.push("PPS组 " + String(kv.PPS_PDOS).trim());
  if (String(kv.PD_SOURCE_CAPS || "").trim()) pdBits.push("PD " + String(kv.PD_SOURCE_CAPS).trim());
  if (!pdBits.length) {
    if (String(kv.UFCS_VOTERS || "").trim()) pdBits.push("UFCS voters " + String(kv.UFCS_VOTERS).trim());
    if (String(kv.PPS_VOTERS || "").trim()) pdBits.push("PPS voters " + String(kv.PPS_VOTERS).trim());
  }
  setAdvText("advPdSummary", pdBits.join(" · "));

  var busBits = [];
  if (String(kv.VBUS_MV || "").trim()) busBits.push(String(kv.VBUS_MV).trim() + " mV");
  if (String(kv.IBAT_RAW_MA || "").trim()) busBits.push(String(kv.IBAT_RAW_MA).trim() + " mA");
  setAdvText("advBus", busBits.join(" / "));

  var impBits = [];
  if (String(kv.INPUT_R_MOHM || "").trim()) impBits.push("输入 " + String(kv.INPUT_R_MOHM).trim() + " mΩ");
  if (String(kv.MOS_R_MOHM || "").trim()) impBits.push("MOS " + String(kv.MOS_R_MOHM).trim() + " mΩ");
  setAdvText("advImpedance", impBits.join(" · "));
}

export async function loadAdvInfo(refresh) {
  function noticeInCard(key, level, msg, retry) {
    var card = $("advInfoCard");
    if (!card) return;
    var old = card.querySelector('[data-load-err-for="' + key + '"]');
    if (old && old.parentNode) old.parentNode.removeChild(old);
    if (!msg) return;
    var n = createInlineNotice(level || "warn", msg, { label: "重试", onClick: retry || function () {} });
    n.setAttribute("data-load-err-for", key);
    var grid = card.querySelector(".kv-grid");
    if (grid && grid.parentNode) grid.parentNode.insertBefore(n, grid);
    else card.appendChild(n);
  }
  try {
    var res = await execAsync(sh(refresh ? "adv_info refresh" : "adv_info"));
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      var msg = formatCmdError(res, kv, "读取握手信息失败");
      noticeInCard("advInfo", "warn", "握手信息读取失败：" + msg + "（显示为上次读数）", function () { loadAdvInfo(refresh); });
      if (hasKsu() && refresh) toast(msg);
      return false;
    }
    noticeInCard("advInfo", "", "");
    renderAdvInfo(kv);
    if (kv.ADV_REFRESH_MISS === "1") {
      noticeInCard("advInfoMiss", "warn", "本次实时抓取未命中，显示的是上次握手缓存", function () { loadAdvInfo(true); });
      var dirAdv = $("dirDiagAdvVal");
      if (dirAdv) {
        dirAdv.classList.remove("is-ok", "is-muted");
        dirAdv.classList.add("is-warn");
        dirAdv.textContent = "上次握手缓存";
      }
    } else {
      noticeInCard("advInfoMiss", "", "");
    }
    return true;
  } catch (e) {
    noticeInCard("advInfo", "warn", "握手信息读取异常（显示为上次读数）", function () { loadAdvInfo(refresh); });
    return false;
  }
}

export function triggerLoadDiag(includeCsvChart) {
  if (state.csvLoading) return;
  state.csvLoading = true;
  loadDiag(includeCsvChart).then(function (ok) {
    if (ok && includeCsvChart) state.csvLoaded = true;
    state.csvLoading = false;
  }, function () {
    state.csvLoading = false;
  });
}

export async function loadNodes() {
  var res = await execAsync(sh("nodes"));
  var kv = parseKV(res.out);
  if (!isCmdOk(res, kv)) {
    if (hasKsu()) toast(formatCmdError(res, kv, "读取节点失败"));
    return false;
  }
  renderNodesFromLines(String(res.out || "").split(/\r?\n/));
  return true;
}

export async function loadLogs() {
  var res = await execAsync(sh("logs 120"));
  var kv = parseKV(res.out);
  if (!isCmdOk(res, kv)) {
    if (hasKsu()) toast(formatCmdError(res, kv, "读取日志失败"));
    return false;
  }
  state.rawLogs = kv._BODY || "(暂无日志)";
  renderLogs();
  return true;
}

export function renderLogs() {
  var lines = String(state.rawLogs || "").split(/\r?\n/);
  var f = state.logFilter;
  var filtered = [];
  for (var i = 0; i < lines.length; i++) {
    var l = lines[i];
    if (!l) continue;
    if (f === "events") {
      if (/ENGAGE|RE-ENGAGE|CAP |CV_ONLY|CV_UNLATCH|HIGH_TEMP_RELEASE|HIGH_TEMP_HOLD|HIGH_TEMP_BOOT_HOLD|HIGH_TEMP_RESUME|TIMER_RESET|TERMINATE|DONE_FULL_RESUME|WARM_HOOK|FULL_HOOK|LADDER_HOOK|LADDER_MV|BUS_DROP|DROP_RESET|DROP_DECAY|FAILSAFE|HARD_RED|EMERG|PROTO_SWITCH|PROTO_LOST|UFCS_ENABLE|VOOC_ENABLE|PPS_ENABLE|ALL_PROTOCOLS_DISABLED|STOP_AND_CLEAR|TFG_PROTECT|TFG_DERATE|PPS_FLOOR_RELIEF|TR_GRACE_EXIT|SVOOC_TR_LATCH|SVOOC_TR_VERIFY|SVOOC_INIT_CAP|SHELL_INJECT|PLC_BYPASS|PLC_RESUME|SOFT_CAP_LOCK|FAILSAFE_BREAKER|HIGH_R_MODE|IR_DROP_HOLD|LOW_TEMP_HOLD|LOW_TEMP_RELEASE|LOW_TEMP_RESUME|start /.test(l)) filtered.push(l);
    } else if (f === "warn") {
      if (/FAILSAFE|HARD_RED|EMERG|BUS_DROP|DROP_GATE|drop limit|HIGH_TEMP_RELEASE|HIGH_TEMP_HOLD|HIGH_TEMP_BOOT_HOLD|LADDER_HOOK_DEAD|ALL_PROTOCOLS_DISABLED|STOP_AND_CLEAR|FAIL|ERROR|MISSING|REPLUG|RELEASE_ALL|CLEANUP|PROTO_LOST|TFG_PROTECT|TFG_DERATE|PPS_FLOOR_RELIEF|TR_GRACE_EXIT|SVOOC_TR_LATCH|SHELL_INJECT|FAILSAFE_BREAKER|IR_DROP_HOLD|LOW_TEMP_HOLD/.test(l)) filtered.push(l);
    } else {
      filtered.push(l);
    }
  }
  $("logPre").textContent = filtered.length ? filtered.join("\n") : "(当前过滤条件下无日志)";
}

var updateInfo = {
  localVersion: "", localCode: 0, remote: null, busy: false, cancelled: false,
  apkUrl: "", apkSha256: "", apkCode: 0, dlGen: 0
};

function updateErrText(e) {
  var msg = (e && e.message) || String(e || "");
  return UPDATE_ERR[msg] || msg;
}

function parseModulePropText(t) {
  var out = { version: "", versionCode: 0, updateJson: "" };
  var lines = String(t || "").split(/\r?\n/);
  for (var i = 0; i < lines.length; i++) {
    var m = /^([A-Za-z0-9_]+)=(.*)$/.exec(lines[i].trim());
    if (!m) continue;
    if (m[1] === "version") out.version = m[2].trim();
    else if (m[1] === "versionCode") out.versionCode = parseInt(m[2], 10) || 0;
    else if (m[1] === "updateJson") out.updateJson = m[2].trim();
  }
  return out;
}

function readLocalModuleProp() {
  return execAsync("cat " + shQuote(moduleDir + "/module.prop"), 8000).then(function (r) {
    if (r.code !== 0) return null;
    return parseModulePropText(r.out);
  });
}

function setUpdateStatus(text, isErr) {
  var el = $("updateStatus");
  if (!el) return;
  el.textContent = text;
  if (isErr) el.classList.add("err"); else el.classList.remove("err");
}

function isSha256Hex(s) { return /^[a-fA-F0-9]{64}$/.test(String(s || "")); }

function isAllowedUpdateUrl(u) {
  var s = String(u || "");
  // 字符白名单：拒绝引号、反斜杠、反引号、$、命令分隔符、重定向、括号及空白
  if (!s || /[\s'"\\`$;&|<>()]/.test(s)) return false;
  try {
    var url = new URL(s);
    if (url.protocol !== "https:") return false;
    if (url.username || url.password) return false;
    if (url.port && url.port !== "443") return false;
    return UPDATE_HOSTS.indexOf(url.hostname.toLowerCase()) >= 0;
  } catch (e) {
    return false;
  }
}

function fmtBytes(n) {
  n = Number(n) || 0;
  if (n >= 1048576) return (n / 1048576).toFixed(1) + " MB";
  if (n >= 1024) return Math.round(n / 1024) + " KB";
  return n + " B";
}

function copyText(text) {
  function fallback() {
    try {
      var ta = document.createElement("textarea");
      ta.value = text;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      var ok = document.execCommand("copy");
      document.body.removeChild(ta);
      toast(ok ? "已复制" : "复制失败，请手动选择");
    } catch (e) {
      toast("复制失败，请手动选择");
    }
  }
  try {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(function () { toast("已复制"); }, fallback);
      return;
    }
  } catch (e) {}
  fallback();
}

function fetchWithTimeout(url, ms) {
  if (typeof AbortController === "function") {
    var ctrl = new AbortController();
    var timer = setTimeout(function () { ctrl.abort(); }, ms);
    return fetch(url, { cache: "no-store", signal: ctrl.signal }).then(function (r) {
      clearTimeout(timer);
      return r;
    }, function (e) {
      clearTimeout(timer);
      throw e;
    });
  }
  return Promise.race([
    fetch(url, { cache: "no-store" }),
    new Promise(function (_, reject) { setTimeout(function () { reject(new Error("timeout")); }, ms); })
  ]);
}

function fetchUpdateJson(urls) {
  var i = 0;
  function next() {
    if (i >= urls.length) return Promise.reject(new Error("fetch_failed"));
    var u = urls[i++];
    return fetchWithTimeout(u, 15000).then(function (r) {
      if (!r.ok) throw new Error("HTTP " + r.status);
      return r.json();
    }).catch(function () { return next(); });
  }
  return next();
}

function hideUpdateChangelog() {
  var box = $("updateChangelog");
  if (box) { box.hidden = true; box.textContent = ""; }
}

function loadUpdateChangelog(remote) {
  var box = $("updateChangelog");
  if (!box) return;
  var u = remote && remote.changelog ? String(remote.changelog) : "";
  if (!u) { hideUpdateChangelog(); return; }
  box.hidden = false;
  if (!isAllowedUpdateUrl(u)) { box.textContent = "更新说明：" + u; return; }
  box.textContent = "正在读取更新说明…";
  fetchWithTimeout(u, 10000).then(function (r) {
    if (!r.ok) throw new Error("HTTP " + r.status);
    return r.text();
  }).then(function (t) {
    t = String(t || "").trim();
    if (t.length > 3000) t = t.slice(0, 3000) + "\n…";
    box.textContent = t || ("更新说明：" + u);
  }).catch(function () {
    box.textContent = "更新说明：" + u;
  });
}

// 下载文件统一放在模块 logs 下的 0700 root 私有目录，避免 /data/local/tmp TOCTOU。
var dlPathCache = {};
function dlPaths(gen) {
  if (dlPathCache[gen]) return dlPathCache[gen];
  var rnd = Math.floor(Math.random() * 0x7fffffff).toString(36);
  var dir = moduleDir + "/logs/.dl_" + gen + "_" + rnd;
  var p = {
    dir: dir,
    bin: dir + "/menghua_dl_" + gen + ".bin",
    rc: dir + "/menghua_dl_" + gen + ".rc",
    pid: dir + "/menghua_dl_" + gen + ".pid",
    job: dir + "/menghua_dl_" + gen + ".job",
    total: dir + "/menghua_dl_" + gen + ".total"
  };
  dlPathCache[gen] = p;
  return p;
}

function buildDownloadScript(url, p) {
  var q = shQuote(url);
  var dir = shQuote(p.dir);
  return [
    "rm -rf " + dir + "; ",
    "mkdir -p " + dir + " && chmod 700 " + dir + " || exit 1; ",
    "( DL=''; ",
    "if command -v curl >/dev/null 2>&1; then DL=curl; ",
    "elif command -v busybox >/dev/null 2>&1; then DL=busybox; ",
    "elif [ -x /data/adb/ksu/bin/busybox ]; then DL=/data/adb/ksu/bin/busybox; ",
    "elif [ -x /data/adb/magisk/busybox ]; then DL=/data/adb/magisk/busybox; fi; ",
    "if [ \"$DL\" = curl ]; then ",
    "TOT=$(curl -fsIL --proto '=https' --proto-redir '=https' --max-redirs 5 --connect-timeout 20 --max-time 30 " + q + " 2>/dev/null | tr 'A-Z' 'a-z' | awk '/^content-length:/{v=$2} END{gsub(/\\r/,\"\",v);print v}'); ",
    "echo \"$TOT\" > " + shQuote(p.total) + "; ",
    "curl -fL --proto '=https' --proto-redir '=https' --max-redirs 5 --connect-timeout 20 --max-time 600 -o " + shQuote(p.bin) + " " + q + " & CPID=$!; ",
    "elif [ -n \"$DL\" ]; then ",
    "\"$DL\" wget -O " + shQuote(p.bin) + " " + q + " & CPID=$!; ",
    "else echo 127 > " + shQuote(p.rc) + "; exit 127; fi; ",
    "echo \"$CPID\" > " + shQuote(p.pid) + "; ",
    "wait \"$CPID\"; echo $? > " + shQuote(p.rc) + " ) >/dev/null 2>&1 & ",
    "echo $! > " + shQuote(p.job)
  ].join("");
}

function killDownloadProcess(gen) {
  var p = dlPaths(gen);
  return execAsync(
    "J=$(cat " + shQuote(p.job) + " 2>/dev/null); P=$(cat " + shQuote(p.pid) + " 2>/dev/null); " +
    "for X in \"$P\" \"$J\"; do [ -n \"$X\" ] && kill \"$X\" 2>/dev/null; done; " +
    "sleep 0.2 2>/dev/null || sleep 1; " +
    "for X in \"$P\" \"$J\"; do [ -n \"$X\" ] && kill -9 \"$X\" 2>/dev/null; done; " +
    "pkill -f \"menghua_dl_" + gen + "\\.bin\" 2>/dev/null; " +
    "rm -rf " + shQuote(p.dir) + "; true", 8000);
}

function checkApkUpdate(remote) {
  var btn = $("updateApkBtn");
  var hashEl = $("updateApkHash");
  var appCode = 0;
  try {
    if (window.ksu && typeof window.ksu.appVersionCode === "function") {
      appCode = Number(window.ksu.appVersionCode()) || 0;
    }
  } catch (e) { appCode = 0; }
  updateInfo.apkUrl = "";
  updateInfo.apkSha256 = "";
  updateInfo.apkCode = 0;
  if (btn) { btn.hidden = true; btn.title = ""; }
  if (hashEl) { hashEl.hidden = true; hashEl.textContent = ""; }
  if (!appCode || !remote || !remote.apkUrl || !remote.apkSha256) return false;
  if (!isSha256Hex(remote.apkSha256) || !isAllowedUpdateUrl(remote.apkUrl)) return false;
  var apkCode = Number(remote.apkVersionCode) || Number(remote.versionCode) || 0;
  if (!(apkCode > appCode)) return false;
  updateInfo.apkUrl = String(remote.apkUrl);
  updateInfo.apkSha256 = String(remote.apkSha256).toLowerCase();
  updateInfo.apkCode = apkCode;
  if (btn) {
    btn.hidden = false;
    btn.title = "APK SHA-256: " + updateInfo.apkSha256;
  }
  if (hashEl) {
    hashEl.hidden = false;
    hashEl.textContent = "APK SHA-256: " + updateInfo.apkSha256 + "（点击复制）";
  }
  return true;
}

function checkForUpdates() {
  if (updateInfo.busy) return;
  updateInfo.busy = true;
  updateInfo.cancelled = false;
  var checkBtn = $("updateCheckBtn");
  if (checkBtn) checkBtn.disabled = true;
  setUpdateStatus("正在检查更新…", false);
  readLocalModuleProp().then(function (local) {
    if (!local) throw new Error("read_prop_failed");
    updateInfo.localVersion = local.version || "";
    updateInfo.localCode = local.versionCode || 0;
    if ($("updateCurrent")) {
      $("updateCurrent").textContent = local.version + "（" + local.versionCode + "）";
    }
    if ($("dirSettingsUpdateVal")) {
      $("dirSettingsUpdateVal").textContent = local.version || "—";
    }
    if ($("aboutVersion") && local.version) {
      $("aboutVersion").textContent = local.version + (local.versionCode ? ("（" + local.versionCode + "）") : "");
    }
    return fetchUpdateJson(UPDATE_URLS);
  }).then(function (remote) {
    if (!remote || typeof remote.versionCode !== "number" || !remote.version) {
      throw new Error("bad_manifest");
    }
    if (!isSha256Hex(remote.sha256)) throw new Error("manifest_no_sha256");
    if (!isAllowedUpdateUrl(remote.zipUrl)) throw new Error("manifest_bad_url");
    updateInfo.remote = remote;
    var hasNew = remote.versionCode > updateInfo.localCode;
    if ($("updateInstallBtn")) $("updateInstallBtn").hidden = !hasNew;
    var apkNew = checkApkUpdate(remote);
    if (hasNew) {
      if ($("dirSettingsUpdateVal")) $("dirSettingsUpdateVal").textContent = "有新版本 " + remote.version;
      setUpdateStatus("发现新版本 " + remote.version + "（" + remote.versionCode + "）", false);
      loadUpdateChangelog(remote);
      if ($("updateTip")) {
        $("updateTip").textContent = "更新会下载官方 Release ZIP 并校验 SHA-256，安装后需重启生效。";
      }
    } else if (apkNew) {
      setUpdateStatus("模块已是最新 " + updateInfo.localVersion + "（" + updateInfo.localCode + "），APK 可更新", false);
      loadUpdateChangelog(remote);
      if ($("updateTip")) {
        $("updateTip").textContent = "APK 版本落后于模块，可点「下载 APK」更新外壳；不影响模块功能。";
      }
    } else {
      setUpdateStatus("已是最新版本 " + updateInfo.localVersion + "（" + updateInfo.localCode + "）", false);
      hideUpdateChangelog();
    }
  }).catch(function (e) {
    setUpdateStatus(updateErrText(e), true);
  }).then(function () {
    updateInfo.busy = false;
    if (checkBtn) checkBtn.disabled = false;
  });
}

function beginUpdateOp() {
  updateInfo.busy = true;
  updateInfo.cancelled = false;
  updateInfo.dlGen = (updateInfo.dlGen || 0) + 1;
  var cancelBtn = $("updateCancelBtn");
  if (cancelBtn) { cancelBtn.hidden = false; cancelBtn.disabled = false; }
  return updateInfo.dlGen;
}

function endUpdateOp(gen, btn) {
  if (updateInfo.dlGen !== gen) return;
  updateInfo.busy = false;
  updateInfo.cancelled = false;
  if (btn) btn.disabled = false;
  var cancelBtn = $("updateCancelBtn");
  if (cancelBtn) { cancelBtn.hidden = true; cancelBtn.disabled = false; }
}

function installUpdate() {
  var remote = updateInfo.remote;
  if (updateInfo.busy || !remote || !remote.zipUrl) return;
  if (!isSha256Hex(remote.sha256)) {
    setUpdateStatus(updateErrText(new Error("manifest_no_sha256")), true);
    return;
  }
  if (!isAllowedUpdateUrl(remote.zipUrl)) {
    setUpdateStatus(updateErrText(new Error("manifest_bad_url")), true);
    return;
  }
  var gen = beginUpdateOp();
  var btn = $("updateInstallBtn");
  var cancelBtn = $("updateCancelBtn");
  if (btn) btn.disabled = true;
  setUpdateStatus("正在下载 " + remote.version + "…", false);
  var p = dlPaths(gen);
  execAsync(buildDownloadScript(String(remote.zipUrl), p), 15000).then(function () {
    return waitForDownload(600000, gen, remote.version);
  }).then(function () {
    if (cancelBtn) cancelBtn.hidden = true;
    setUpdateStatus("下载完成，正在校验…", false);
    return execAsync("sha256sum " + shQuote(p.bin), 15000);
  }).then(function (r) {
    if (r.code !== 0) throw new Error("sha_failed");
    var actual = String(r.out || "").trim().split(/\s+/)[0].toLowerCase();
    if (actual !== String(remote.sha256).toLowerCase()) throw new Error("sha_mismatch");
    setUpdateStatus("校验通过，正在安装…", false);
    return execAsync(
      "if [ -x /data/adb/ksu/bin/ksud ]; then /data/adb/ksu/bin/ksud module install " + shQuote(p.bin) + "; " +
      "elif command -v ksud >/dev/null 2>&1; then ksud module install " + shQuote(p.bin) + "; " +
      "elif [ -x /data/adb/magisk/magisk ]; then /data/adb/magisk/magisk --install-module " + shQuote(p.bin) + "; " +
      "elif command -v magisk >/dev/null 2>&1; then magisk --install-module " + shQuote(p.bin) + "; " +
      "else echo NO_INSTALLER; exit 3; fi", 120000);
  }).then(function (r) {
    if (r.code !== 0) throw new Error("install_failed");
    setUpdateStatus("安装完成，重启手机后生效", false);
    if ($("updateTip")) $("updateTip").textContent = "已安装 " + remote.version + "，请重启手机生效。";
    if (btn) btn.hidden = true;
  }).catch(function (e) {
    if (updateInfo.dlGen !== gen) return;
    setUpdateStatus(updateErrText(e), true);
  }).then(function () {
    return execAsync("rm -rf " + shQuote(p.dir), 8000).catch(function () {});
  }).then(function () {
    endUpdateOp(gen, btn);
  });
}

function installApkUpdate() {
  if (updateInfo.busy) return;
  var url = updateInfo.apkUrl;
  var sha = updateInfo.apkSha256;
  if (!url || !isSha256Hex(sha) || !isAllowedUpdateUrl(url)) {
    setUpdateStatus("APK 更新信息无效", true);
    return;
  }
  if (!hasKsu()) {
    openExternal(url, url, "APK");
    return;
  }
  var gen = beginUpdateOp();
  var btn = $("updateApkBtn");
  if (btn) btn.disabled = true;
  setUpdateStatus("正在下载 APK…", false);
  var p = dlPaths(gen);
  execAsync(buildDownloadScript(url, p), 15000).then(function () {
    return waitForDownload(600000, gen, "APK");
  }).then(function () {
    setUpdateStatus("APK 下载完成，正在校验…", false);
    return execAsync("sha256sum " + shQuote(p.bin), 15000);
  }).then(function (r) {
    if (r.code !== 0) throw new Error("apk_sha_failed");
    var actual = String(r.out || "").trim().split(/\s+/)[0].toLowerCase();
    if (actual !== sha.toLowerCase()) throw new Error("apk_sha_mismatch");
    setUpdateStatus("APK 校验通过，正在安装…", false);
    // 流式安装（pm 从 stdin 读 APK），安装会结束本应用进程，清理放在同一条 root 命令里
    return execAsync(
      "SZ=$(wc -c < " + shQuote(p.bin) + " 2>/dev/null | tr -d ' \\t\\r\\n'); " +
      "case \"$SZ\" in ''|*[!0-9]*) exit 2 ;; esac; " +
      "pm install -r -S \"$SZ\" < " + shQuote(p.bin) + "; RC=$?; " +
      "rm -rf " + shQuote(p.dir) + "; exit $RC", 120000);
  }).then(function (r) {
    if (r.code !== 0) throw new Error("apk_install_failed");
    setUpdateStatus("APK 安装完成，重新打开即可生效", false);
    if (btn) btn.hidden = true;
  }).catch(function (e) {
    if (updateInfo.dlGen !== gen) return;
    setUpdateStatus(updateErrText(e), true);
  }).then(function () {
    return execAsync("rm -rf " + shQuote(p.dir), 8000).catch(function () {});
  }).then(function () {
    endUpdateOp(gen, btn);
  });
}

function cancelUpdate() {
  if (!updateInfo.busy) return;
  var gen = updateInfo.dlGen;
  updateInfo.cancelled = true;
  var cancelBtn = $("updateCancelBtn");
  if (cancelBtn) cancelBtn.disabled = true;
  setUpdateStatus("正在取消…", false);
  killDownloadProcess(gen);
}

function waitForDownload(maxMs, gen, label) {
  var start = Date.now();
  var p = dlPaths(gen);
  return new Promise(function (resolve, reject) {
    function stopped() { return updateInfo.cancelled || gen !== updateInfo.dlGen; }
    function failStopped() { reject(new Error("cancelled")); }
    function poll() {
      if (stopped()) { failStopped(); return; }
      execAsync(
        "R=''; [ -f " + shQuote(p.rc) + " ] && R=$(cat " + shQuote(p.rc) + " 2>/dev/null); " +
        "S=0; [ -f " + shQuote(p.bin) + " ] && S=$(wc -c < " + shQuote(p.bin) + " 2>/dev/null); " +
        "T=''; [ -f " + shQuote(p.total) + " ] && T=$(cat " + shQuote(p.total) + " 2>/dev/null); " +
        "printf '%s|%s|%s\\n' \"$R\" \"$S\" \"$T\"",
        5000).then(function (r) {
        if (stopped()) { failStopped(); return; }
        var parts = String(r.out || "").trim().split("|");
        var rc = parts[0] ? parts[0].trim() : "";
        var done = parseInt(parts[1], 10) || 0;
        var total = parseInt(parts[2], 10) || 0;
        if (rc !== "") {
          if (rc === "0") resolve();
          else if (rc === "127") reject(new Error("no_downloader"));
          else reject(new Error("download_failed"));
          return;
        }
        if (done > 0) {
          var text = "正在下载 " + (label || "") + "… " + fmtBytes(done);
          if (total > 0) text += " / " + fmtBytes(total) + "（" + Math.min(100, Math.round(done * 100 / total)) + "%）";
          setUpdateStatus(text, false);
        }
        if (Date.now() - start > maxMs) {
          killDownloadProcess(gen).then(function () { reject(new Error("download_timeout")); });
          return;
        }
        setTimeout(poll, 1500);
      }).catch(function () {
        if (stopped()) { failStopped(); return; }
        if (Date.now() - start > maxMs) {
          killDownloadProcess(gen).then(function () { reject(new Error("download_timeout")); });
          return;
        }
        setTimeout(poll, 1500);
      });
    }
    setTimeout(poll, 1000);
  });
}

export function bindUpdate() {
  onEl("updateCheckBtn", "click", checkForUpdates);
  onEl("updateInstallBtn", "click", installUpdate);
  onEl("updateCancelBtn", "click", cancelUpdate);
  onEl("updateApkBtn", "click", installApkUpdate);
  onEl("updateApkHash", "click", function () {
    if (updateInfo.apkSha256) copyText(updateInfo.apkSha256);
  });
  readLocalModuleProp().then(function (local) {
    if (!local) return;
    updateInfo.localVersion = local.version || "";
    updateInfo.localCode = local.versionCode || 0;
    if ($("updateCurrent")) {
      $("updateCurrent").textContent = local.version + "（" + local.versionCode + "）";
    }
    if ($("dirSettingsUpdateVal")) {
      $("dirSettingsUpdateVal").textContent = local.version || "—";
    }
    if ($("aboutVersion") && local.version) {
      $("aboutVersion").textContent = local.version + (local.versionCode ? ("（" + local.versionCode + "）") : "");
    }
  }).catch(function () {});
}

/* ================= V2.4.2 阶段 C：一键脱敏诊断包 ================= */
var DIAG_BUNDLE_ERR = {
  out_dir_not_found: "导出目录不存在（/sdcard/Download）",
  out_dir_not_writable: "导出目录不可写，请检查存储空间或权限",
  archive_failed: "打包失败（tar 返回错误）",
  archive_empty: "打包结果为空",
  log_dir_unavailable: "模块日志目录不可用",
  tmp_dir_unavailable: "临时目录创建失败",
  mkdir_failed: "创建 Download 导出目录失败",
  rename_failed: "诊断包生成后重命名失败，请检查存储空间或挂载状态",
  redact_failed: "脱敏过滤失败，已中止导出",
  invalid_repro_note: "问题复现说明超出长度上限或编码无效，请精简后重试"
};

var diagBundleBusy = false;
var lastExportedBundlePath = "";

function syncShareDiagBundleBtn() {
  var row = $("diagShareRow");
  var btn = $("shareDiagBundleBtn");
  if (!row || !btn) return;
  var f = getShellFeatures();
  var canShare = !!(lastExportedBundlePath && f && f.shareFile);
  row.hidden = !canShare;
}

export function shareLastDiagBundle() {
  if (!lastExportedBundlePath) {
    toast("请先点击「一键导出脱敏诊断包」生成文件");
    return false;
  }
  var r = shareShellLocalFile(lastExportedBundlePath, "application/gzip", "分享梦华萤律脱敏诊断包");
  if (r === "ok") {
    toast("正在唤起系统分享面板…");
    return true;
  }
  if (r === "error:file_not_found") {
    toast("导出的诊断包已被移动或清理，请重新导出");
  } else if (r === "error:unsupported") {
    toast("原生系统分享仅在独立「萤律」App 内可用，管理器下请前往 /sdcard/Download 发送");
  } else {
    toast("拉起系统分享失败：" + (r || "error:unknown"));
  }
  return false;
}

function fmtBundleSize(n) {
  n = Number(n);
  if (!isFinite(n) || n < 0) return "未知大小";
  if (n >= 1048576) return (n / 1048576).toFixed(1) + " MB";
  if (n >= 1024) return (n / 1024).toFixed(1) + " KB";
  return n + " B";
}

function setDiagBundleResult(text, isErr) {
  var box = $("diagBundleResult");
  if (!box) return;
  box.textContent = text || "";
  box.hidden = !text;
  if (isErr) box.classList.add("err"); else box.classList.remove("err");
}

function setDiagBundleBusy(on) {
  var btn = $("exportDiagBundleBtn");
  if (!btn) return;
  btn.disabled = !!on;
  btn.textContent = on ? "正在打包…" : "导出脱敏诊断包";
}

export function isDiagBundleBusy() { return diagBundleBusy; }

export async function exportDiagBundle() {
  if (diagBundleBusy) return false;
  diagBundleBusy = true;
  lastExportedBundlePath = "";
  syncShareDiagBundleBtn();
  setDiagBundleBusy(true);
  setDiagBundleResult("正在打包脱敏诊断包…", false);
  try {
    var exportArgs = getBundleExportArgs();
    if (isBundleReproTruncated()) toast("复现说明超出长度上限，已自动截断后导出");
    var res = await execAsync(shArgs(["diag_bundle"].concat(exportArgs)), 30000);
    var kv = parseKV(res.out);
    if (isCmdOk(res, kv)) {
      var p = kv.PATH || "";
      lastExportedBundlePath = p;
      setDiagBundleResult("已导出：" + p + "\n体积：" + fmtBundleSize(kv.SIZE), false);
      syncShareDiagBundleBtn();
      toast("脱敏诊断包已导出");
      return true;
    }
    var code = String((kv && (kv.ERR || kv.CODE)) || "");
    var msg = DIAG_BUNDLE_ERR[code]
      ? DIAG_BUNDLE_ERR[code] + "（" + code + "）"
      : formatCmdError(res, kv, "导出脱敏诊断包失败");
    setDiagBundleResult(msg, true);
    toast("脱敏诊断包导出失败");
    return false;
  } catch (e) {
    setDiagBundleResult("导出失败：" + ((e && e.message) || e), true);
    toast("脱敏诊断包导出失败");
    return false;
  } finally {
    diagBundleBusy = false;
    setDiagBundleBusy(false);
  }
}

/* ================= V3.5.0 焕新版 5 步设置向导（全量对齐多机型 5-KMI、性能调校、萤律桌面套件与萤律青双态沉浸主题） ================= */
var wizard = {
  probe: null,
  page: 0,
  total: 5,
  values: {
    chargePreset: "daily",
    pps55wKoOptIn: false,
    pdBoostOptIn: false,
    zramChoice: "keep",
    touchChoice: "keep",
    volumeChoice: "keep",
    uvChoice: "keep",
    apk: "0",
    themePreset: "tempo_mint",
    subcardStyle: "pearl",
    uiStyle: "miuix",
    themeMode: "auto",
    uiDensity: "expert"
  }
};

function wizApkAction(p) {
  if (!p || p.PROBE_BUNDLED_APK !== "1") return "none";
  var bundled = parseInt(p.PROBE_BUNDLED_VER, 10) || 0;
  if (p.PROBE_APK_INSTALLED !== "1") return "install";
  var cur = parseInt(p.PROBE_APK_VERSION, 10) || 0;
  return bundled > cur ? "update" : "current";
}

function wizDefaults(p) {
  var action = wizApkAction(p);
  var root = document.documentElement;
  var curStyle = root.getAttribute("data-ui-style") === "material" ? "material" : "miuix";
  var curTheme = root.getAttribute("data-theme") || "auto";
  var curPreset = root.getAttribute("data-theme-preset") === "default" ? "default" : "tempo_mint";
  var curSubcard = root.getAttribute("data-subcard-style") === "immersive" ? "immersive" : "pearl";
  var curDensity = root.getAttribute("data-density") === "simple" ? "simple" : "expert";
  var isFirstRun = !p || p.PROBE_FIRST_RUN_DONE !== "1";
  var st = state.status || {};
  var zDefault = "keep";
  if (isFirstRun && st.CFG_ZRAM_ENABLE !== "1") {
    zDefault = "off";
  }
  wizard.values = {
    chargePreset: "daily",
    pps55wKoOptIn: false,
    pdBoostOptIn: false,
    zramChoice: zDefault,
    touchChoice: "keep",
    volumeChoice: "keep",
    uvChoice: "keep",
    apk: (action === "install" || action === "update") ? "1" : "0",
    themePreset: curPreset,
    subcardStyle: curSubcard,
    uiStyle: curStyle,
    themeMode: (curTheme === "light" || curTheme === "dark") ? curTheme : "auto",
    uiDensity: curDensity
  };
}

function wizConclusion(p, st) {
  st = st || {};
  var tier = detectDeviceTier((p && p.PROBE_MODEL) ? p : st);
  var tierLabel = tier === "flagship_pkr110" ? "一加 Ace 5 Pro 深度定制" : "欧加通用适配（内置 LZ4KDS 仅限 PKR110）";
  var kmiOk = p.PROBE_KO_KMI_OK === "1" || (!p.PROBE_KO_KMI_OK && (st.RUN_MODE === "ko_ready" || st.HOOK_LOADED === "1"));
  var koLoaded = p.PROBE_KO_LOADED === "1" || (!p.PROBE_KO_LOADED && st.HOOK_LOADED === "1");
  var hookOk = p.PROBE_HOOK_OK === "1" || (!p.PROBE_HOOK_OK && st.HOOK_LOADED === "1" && st.KO_FALLBACK !== "1");
  if (!kmiOk) return tierLabel + " · 用户态安全降级（未匹配内置 KMI，KO 不加载）";
  if (koLoaded && !hookOk) return tierLabel + " · 用户态降级（KO 探针异常）";
  if (koLoaded) return tierLabel + " · 全功能就绪（cvchg.ko 已加载，钩子正常）";
  return tierLabel + " · 全功能就绪（cvchg.ko 可加载，重启后生效）";
}

function wizClose() {
  var layer = $("wizardLayer");
  if (layer) {
    layer.hidden = true;
    popModalFocus(layer);
    syncScrollLock();
  }
}

function wizMarkDone() {
  return execAsync(sh("first_run_done"), 8000).then(function (r) {
    return isCmdOk(r, parseKV(r.out));
  }, function () { return false; });
}

function wizItem(parent, title, desc) {
  var item = document.createElement("div");
  item.className = "wizard-item";
  var t = document.createElement("div");
  t.className = "wizard-item-title";
  t.textContent = title;
  item.appendChild(t);
  if (desc) {
    var d = document.createElement("div");
    d.className = "wizard-item-desc";
    d.textContent = desc;
    item.appendChild(d);
  }
  parent.appendChild(item);
  return item;
}

function wizOpts(item, options, key, onChange) {
  var grp = document.createElement("div");
  grp.className = "wizard-opts";
  options.forEach(function (o) {
    var b = document.createElement("button");
    b.type = "button";
    b.className = "wizard-opt" + (wizard.values[key] === o.value ? " on" : "");
    b.textContent = o.label;
    b.addEventListener("click", function () {
      wizard.values[key] = o.value;
      var all = grp.querySelectorAll(".wizard-opt");
      for (var i = 0; i < all.length; i++) all[i].classList.toggle("on", all[i] === b);
      if (onChange) onChange(o.value);
    });
    grp.appendChild(b);
  });
  item.appendChild(grp);
}

function wizRender() {
  var body = $("wizardBody");
  if (!body) return;
  body.textContent = "";
  var p = wizard.probe || {};
  var st = state.status || {};
  var page = wizard.page;
  var titles = [
    "欢迎使用梦华萤律 · 环境自检",
    "风险与安全红线告知",
    "充电与护电体系导览",
    "性能调校与「萤律」桌面套件",
    "招牌主题、外观风格与社区"
  ];
  if ($("wizardTitle")) $("wizardTitle").textContent = titles[page] || "首次设置";
  if ($("wizardStep")) $("wizardStep").textContent = (page + 1) + " / " + wizard.total;
  if ($("wizardPrev")) $("wizardPrev").hidden = page <= 0;
  if ($("wizardNext")) $("wizardNext").textContent = page >= wizard.total - 1 ? "完成并进入" : "下一步";
  if ($("wizardSkip")) $("wizardSkip").hidden = page >= wizard.total - 1;

  if (page === 0) {
    var tier = detectDeviceTier((p && p.PROBE_MODEL) ? p : st);
    var tierShort = tier === "flagship_pkr110" ? "PKR110 旗舰深度定制" : "欧加通用设备树自动标定";
    var lzSupported = st.ZRAM_LZ4KDS_BUILTIN_SUPPORTED === "1";
    var lzConflict = st.ZRAM_LZ4KDS_CONFLICT === "1";
    var lzActive = st.ZRAM_ACTIVE === "1" && /^lz4kd/i.test(String(st.ZRAM_ALGO_ACTIVE || ""));
    var lzTxt = lzActive
      ? ("运行中 · " + (Math.round((parseInt(st.ZRAM_SIZE_ACTIVE_MB, 10) || 16384) / 1024)) + "G " + (st.ZRAM_ALGO_ACTIVE || "lz4kds"))
      : (lzConflict ? ("检测到外部 " + (st.ZRAM_LZ4KDS_EXT_ID || "lz4kds") + "（自动让渡）")
      : (tier !== "flagship_pkr110" ? "仅限 PKR110（当前可用原厂算法）"
      : (lzSupported ? "支持双变体侧载（含跨 OTA 自愈）" : "未满足软门禁，可用原厂算法")));
    var p55Ok = p.PROBE_DTBO_5A === "1" || (st.POLICY_PPS_55W_UNLOCKABLE === "1" && st.KO_FALLBACK !== "1");
    var sohUi = p.PROBE_SOH ? (p.PROBE_SOH + "%") : (st.HEALTH_SOH ? (st.HEALTH_SOH + "%") : (st.BATT_SOH ? (st.BATT_SOH + "%") : "—"));
    var rawSoh = (st.BATT_TERM_COEFF_OK === "1" && st.BATT_RAW_SOH) ? (" · 真健康反推 " + st.BATT_RAW_SOH + "%") : (st.BATT_QMAX_MAH ? (" · Qmax " + st.BATT_QMAX_MAH + "mAh") : "");
    var hostApkVer = "";
    try {
      if (window.ksu && typeof window.ksu.appVersionCode === "function" && Number(window.ksu.appVersionCode()) > 0) {
        hostApkVer = (typeof window.ksu.appVersionName === "function" && window.ksu.appVersionName()) ? String(window.ksu.appVersionName()) : ("(" + window.ksu.appVersionCode() + ")");
      }
    } catch (e) {}
    var apkStatusTxt = p.PROBE_APK_INSTALLED === "1"
      ? ("已安装「萤律」" + (p.PROBE_APK_NAME || ("v" + (p.PROBE_APK_VERSION || ""))))
      : (hostApkVer ? ("当前运行「萤律」" + hostApkVer)
      : (p.PROBE_BUNDLED_APK === "1" ? "未安装（支持一键安装桌面入口）" : "管理器 WebUI 模式"));
    var dispHz = st.DISPLAY_MAX_HZ ? ("最高 " + st.DISPLAY_MAX_HZ + "Hz") : "标准自适应";
    var touchCh = st.TOUCH_AVAILABLE === "1" ? ("就绪（当前 " + (st.CFG_TOUCH_RATE || "240") + "Hz）") : "按需探测";
    var kmiOk = p.PROBE_KO_KMI_OK === "1" || (!p.PROBE_KO_KMI_OK && (st.RUN_MODE === "ko_ready" || st.HOOK_LOADED === "1"));
    var koLoaded = p.PROBE_KO_LOADED === "1" || (!p.PROBE_KO_LOADED && st.HOOK_LOADED === "1");
    var hookOk = p.PROBE_HOOK_OK === "1" || (!p.PROBE_HOOK_OK && st.HOOK_LOADED === "1" && st.KO_FALLBACK !== "1");

    var intro = document.createElement("div");
    intro.className = "wizard-concl wizard-intro-banner";
    intro.textContent = "原「梦华 Ace 5 Pro 工具箱」已全面升级为「梦华萤律 · Menghua Tempo」：内置 5-KMI 内核矩阵、真健康透视、选票归因抽屉与萤律青双态主题。";
    body.appendChild(intro);

    var rows = [
      ["机型与适配", (p.PROBE_MODEL || st.DEVICE_MODEL || "—") + " · " + tierShort],
      ["系统与 Root", (p.PROBE_BUILD || (p.PROBE_ANDROID ? ("Android " + p.PROBE_ANDROID) : "Android Root")) + " · " + (p.PROBE_ROOT || "KernelSU")],
      ["内核 / KMI", (p.PROBE_KMI || st.KMI_KEY || "未识别") + (st.KO_ABI ? (" (ko_abi=" + st.KO_ABI + ")") : "")],
      ["cvchg.ko 七钩子", (kmiOk ? "KMI 匹配" : "用户态包络") + " · " + (koLoaded ? "已加载" : "待加载") + " · 探针" + (hookOk ? "正常" : "待就绪")],
      ["55W PPS 路线", p.PROBE_DTBO_5A === "1" ? "修改版 5A DTBO 原生解锁" : (p55Ok ? "免改 DTBO Hook G 可激活" : "暂不可用（回落 33W）")],
      ["电池健康透视", "表显 " + sohUi + rawSoh],
      ["内置 LZ4KDS", lzTxt],
      ["高刷与触控", dispHz + " · 触控 " + touchCh],
      ["「萤律」桌面壳", apkStatusTxt]
    ];
    var box = document.createElement("div");
    box.className = "wizard-probe";
    rows.forEach(function (r) {
      var d = document.createElement("div");
      var sp = document.createElement("span"); sp.textContent = r[0];
      var b = document.createElement("b"); b.textContent = r[1];
      d.appendChild(sp); d.appendChild(b); box.appendChild(d);
    });
    body.appendChild(box);
    var c = document.createElement("div");
    c.className = "wizard-concl";
    c.textContent = "自检结论：" + wizConclusion(p, st);
    body.appendChild(c);
  } else if (page === 1) {
    var warns = [
      ["修改版 DTBO 严禁回锁 BL", "如配合「萤律 DTBO」刷入过修改版 DTBO，切勿回锁 Bootloader，否则 AVB 哈希校验失败会直接变砖。"],
      ["切勿随意抬高专家模式高压与温度红线", "默认安全包络支持一加 Ace 5 Pro 深度定制及其他欧加机型运行时标定；无可用 cvchg.ko 时自动降级纯用户态安全包络，严格保留 50°C 高温退回与 FAILSAFE 锁存。"],
      ["零改系统分区，关充控 100% 免打扰", "全部功能仅在运行期生效，卸载即还原；若关闭「充电接管总开关」，主页所有充电与 KO 告警将 100% 静默免打扰，其余独立功能各管各的。"],
      ["内置 LZ4KDS 跨 OTA 自愈与三重熔断", "PKR110 启用内置 lz4kds 时按 CRC 自动选包并在跨 ColorOS 大版本升级后开机自动替换自愈；异常连续 3 次自动熔断回退原厂。"]
    ];
    var list = document.createElement("div");
    list.className = "wizard-risk-list";
    warns.forEach(function (w) {
      var card = document.createElement("div");
      card.className = "wizard-risk-item";
      var h = document.createElement("b"); h.textContent = "⚠️ " + w[0];
      var t = document.createElement("p"); t.textContent = w[1];
      card.appendChild(h); card.appendChild(t);
      list.appendChild(card);
    });
    body.appendChild(list);
  } else if (page === 2) {
    var itChg = wizItem(body, "选择起步充电温控场景", "与底栏「充电 → 场景预设」、桌面长按快捷方式及下拉「萤律充电」磁贴完全同源，默认「日常均衡」（50.0°C 温控 + 亮屏 8A 快充）：");
    var summaryEl = document.createElement("div");
    summaryEl.className = "wizard-concl";
    var updatePresetPreview = function () {
      var pid = wizard.values.chargePreset === "full" ? "daily" : (wizard.values.chargePreset || "daily");
      var pr = presetById(pid) || presetById("daily");
      if (!pr || !pr.values) return;
      var pv = pr.values;
      summaryEl.textContent = "将写入「" + pr.name + "」参数：温控目标 " + (pv.THERMAL_TARGET / 10).toFixed(1) +
        "°C · 亮屏上限 " + (pv.BRIGHT_SCREEN_CAP_ENABLE ? (pv.BRIGHT_SCREEN_CAP_MAX + " mA") : "原厂") +
        " · 息屏上限 " + pv.SCREEN_OFF_CAP_MAX + " mA · UFCS " + pv.UFCS_CAP_MAX + " / PPS " + pv.PPS_CAP_MAX + " / SVOOC " + pv.SVOOC_CAP_MAX + " mA" +
        (wizard.values.pps55wKoOptIn === true ? " · 开启免 DTBO 55W PPS" : "") +
        (wizard.values.pdBoostOptIn === true ? " · 开启 9V PD 有线提速" : "") + "。";
    };
    wizOpts(itChg, [
      { label: "日常均衡（默认 · 50°C / 亮屏 8A）", value: "daily" },
      { label: "极速快充（50°C / 亮屏 10A）", value: "turbo" },
      { label: "低温护电池（41°C / 亮屏 4.5A）", value: "gentle" },
      { label: "边玩边充（39°C / 亮屏 3.5A）", value: "gaming" }
    ], "chargePreset", updatePresetPreview);
    var itPps = wizItem(body, "免改 DTBO 55W PPS（Hook G 独立选项）", "原厂 3A DTBO 下运行期安全对齐电芯 OCP 解锁 5A PPS；默认保持当前设置，仅显式选择开启时写入。");
    wizOpts(itPps, [
      { label: "保持当前设置（默认）", value: false },
      { label: "开启免 DTBO 55W PPS", value: true }
    ], "pps55wKoOptIn", updatePresetPreview);
    var itPd = wizItem(body, "固定档 9V PD 有线充电提速（独立选项）", "针对充电宝与普通 9V PD 充电器适度抬升输入/电池电流（≥8V 施密特门控，5V 电脑口绝不介入）：");
    wizOpts(itPd, [
      { label: "保持当前设置（默认）", value: false },
      { label: "开启 9V PD 提速（2200 mA）", value: true }
    ], "pdBoostOptIn", updatePresetPreview);
    updatePresetPreview();
    body.appendChild(summaryEl);
    var tipChg = document.createElement("div");
    tipChg.className = "wizard-concl";
    tipChg.textContent = "导览：自定义停充与旁路、跨午夜夜间慢充、前台应用联动均位于「充电」页；首页点击限流条右侧「选票 ›」可透视实时 Votable 胜出选票，点击电量环可进入独立「电池全部数据」真健康体检页。";
    body.appendChild(tipChg);
  } else if (page === 3) {
    var lzOk = st.ZRAM_LZ4KDS_BUILTIN_SUPPORTED === "1" && st.ZRAM_LZ4KDS_CONFLICT !== "1";
    var curZramDesc = st.ZRAM_ACTIVE === "1"
      ? ("当前生效：" + (Math.round((parseInt(st.ZRAM_SIZE_ACTIVE_MB, 10) || 16384) / 1024)) + "G · " + (st.ZRAM_ALGO_ACTIVE || "原厂"))
      : "当前未接管（保持系统原厂 ZRAM）";
    var itZ = wizItem(body, "ZRAM 与 LZ4KDS 内存压缩", curZramDesc + "；如需显著提升后台留存可一键开启 16G 压缩：");
    var zOpts = st.CFG_ZRAM_ENABLE === "1"
      ? [{ label: "保持当前 ZRAM 配置（默认）", value: "keep" }, { label: "关闭 ZRAM 接管", value: "off" }]
      : [{ label: "暂不接管（保持默认）", value: "off" }];
    zOpts.push({ label: "开启 16G · 原厂算法", value: "stock" });
    if (lzOk) zOpts.push({ label: "开启 16G · 内置 LZ4KDS（PKR110 推荐）", value: "lz4kds" });
    wizOpts(itZ, zOpts, "zramChoice");

    var curTouchHz = st.CFG_TOUCH_ENABLE === "0" ? "未开启" : ((st.CFG_TOUCH_RATE || "240") + "Hz");
    var itTouch = wizItem(body, "全局触控采样率优化", "当前配置：" + curTouchHz + "（后续还可在「功能 → 触控采样率」按应用单独绑定采样率）：");
    wizOpts(itTouch, [
      { label: "保持当前（" + curTouchHz + "）", value: "keep" },
      { label: "360Hz（电竞跟手）", value: "360" },
      { label: "240Hz（日常均衡）", value: "240" },
      { label: "120Hz（原厂省电）", value: "120" }
    ], "touchChoice");

    var curVol = st.CFG_MEDIA_VOLUME_STEPS && st.CFG_MEDIA_VOLUME_STEPS !== "0" ? (st.CFG_MEDIA_VOLUME_STEPS + " 阶") : "原厂阶数";
    var itVol = wizItem(body, "媒体音量细腻度（重启生效）", "当前配置：" + curVol + "；增加阶数可让夜间低音量调节更平滑：");
    wizOpts(itVol, [
      { label: "保持当前（" + curVol + "）", value: "keep" },
      { label: "30 阶（适中推荐）", value: "30" },
      { label: "50 阶（精细微调）", value: "50" },
      { label: "原厂默认", value: "0" }
    ], "volumeChoice");

    var curUv = st.CFG_SHUTDOWN_ENABLE === "0" ? "已关闭" : ((st.CFG_GAUGE_SHUTDOWN_VOLTAGE || "2800") + "mV");
    var itUv = wizItem(body, "硅碳电池底压解容", "当前配置：" + curUv + "；适度下探软件关机电压可释放硅碳负极低电量余量：");
    wizOpts(itUv, [
      { label: "保持当前（" + curUv + "）", value: "keep" },
      { label: "开启 2800mV（推荐）", value: "2800" },
      { label: "关闭解容（恢复原厂）", value: "off" }
    ], "uvChoice");

    var action = wizApkAction(p);
    if (action === "install" || action === "update") {
      var itApk = wizItem(
        body,
        action === "update" ? "升级「萤律」App 桌面入口" : "安装「萤律」App 桌面入口",
        action === "update"
          ? ("当前已装 " + (p.PROBE_APK_NAME || p.PROBE_APK_VERSION || "?") + "，内置新版 V2.5.3（" + (p.PROBE_BUNDLED_VER || "20503") + "）支持桌面 2×2 零耗电小组件、长按快捷菜单、插电双按钮通知、拔线小结与预测性返回。")
          : "一键安装桌面「萤律」App（解锁 2×2 状态小组件、长按图标切档、「萤律充电」磁贴、插电进度通知、拔线战报与诊断包系统分享）；纯管理器用户也可暂不安装。"
      );
      wizOpts(itApk, [{ label: action === "update" ? "一并升级（推荐）" : "一并安装（推荐）", value: "1" }, { label: "暂不安装", value: "0" }], "apk");
    } else if (action === "current") {
      var apkOk = document.createElement("div");
      apkOk.className = "wizard-concl";
      apkOk.textContent = "✓ 「萤律」App 桌面入口（" + (p.PROBE_APK_NAME || "V2.5.3") + "）已就绪：桌面 2×2 小组件、快捷磁贴与实时通知可在「设置 → 『萤律』App 桌面入口」细调。";
      body.appendChild(apkOk);
    }

    var tipFeat = document.createElement("div");
    tipFeat.className = "wizard-concl";
    tipFeat.textContent = "更多性能项：「亮屏/解锁恢复超频高刷」（支持外部超频守护自动让渡与屏下指纹 LHBM 避让）及「1% 防超级省电」均可在底栏「功能」页按需开启。";
    body.appendChild(tipFeat);
  } else {
    var itPreset = wizItem(body, "招牌配色方案（实时预览）", "出厂默认启用专属「萤律青」（亮色流萤晴空翡翠金 × 深色琉璃宝蓝蝶翼），也可切换经典科技蓝：");
    wizOpts(itPreset, [
      { label: "萤律青（默认招牌）", value: "tempo_mint" },
      { label: "默认蓝（经典高对比）", value: "default" }
    ], "themePreset", function (v) {
      applyThemePreset(v, false);
    });

    var itSubcard = wizItem(body, "亮色小卡片底色风格（实时预览）", "白底描边层次清爽分明；沉浸融合让全站小卡、弹层与提醒框晶透融入大卡渐变：");
    wizOpts(itSubcard, [
      { label: "白底描边（默认）", value: "pearl" },
      { label: "沉浸融合（全站通透）", value: "immersive" }
    ], "subcardStyle", function (v) {
      applySubcardStyle(v, false);
    });

    var itStyle = wizItem(body, "界面设计语言", "支持 MIUIX（悬浮毛玻璃）与 Material 3（高对比色阶）实时互切：");
    wizOpts(itStyle, [
      { label: "MIUIX（默认毛玻璃）", value: "miuix" },
      { label: "Material 3", value: "material" }
    ], "uiStyle", function (v) {
      applyUiStyle(v, false);
    });

    var itTheme = wizItem(body, "明暗主题模式", "默认跟随系统日夜切换，也可固定为亮色或暗色：");
    wizOpts(itTheme, [
      { label: "跟随系统", value: "auto" },
      { label: "固定亮色", value: "light" },
      { label: "固定暗色", value: "dark" }
    ], "themeMode", function (v) {
      applyThemeMode(v, false);
    });

    var itDensity = wizItem(body, "信息显示密度", "老玩家推荐默认「专家模式」呈现完整四宫格遥测；偏爱极简可选「简洁模式」（保护告警恒可见）：");
    wizOpts(itDensity, [
      { label: "专家完整仪表（默认）", value: "expert" },
      { label: "简洁清爽模式", value: "simple" }
    ], "uiDensity", function (v) {
      applyUiDensity(v, false);
    });

    var comm = document.createElement("div");
    comm.className = "wizard-concl";
    comm.textContent = "更多个性化：全局壁纸裁剪、首页状态卡背景图、预测性/横移返回手势、75%–125% 全局界面缩放与无视主页警告，均已归入「设置 → 外观与主题」六宫格中心。";
    body.appendChild(comm);

    var qqBtn = document.createElement("button");
    qqBtn.type = "button";
    qqBtn.className = "miuix-btn tinted small";
    qqBtn.style.marginTop = "10px";
    qqBtn.style.width = "100%";
    qqBtn.textContent = "复制 Project MHT QQ 群号（1139289736）";
    qqBtn.addEventListener("click", function () {
      var cBtn = $("copyQqGroupBtn");
      if (cBtn) cBtn.click();
      else toast("QQ 群号：1139289736");
    });
    body.appendChild(qqBtn);
  }
}

var wizSaving = false;

function wizSyncButtons(saving) {
  var prev = $("wizardPrev"), next = $("wizardNext"), skip = $("wizardSkip");
  if (prev) prev.disabled = !!saving;
  if (next) {
    next.disabled = !!saving;
    next.textContent = saving ? "正在保存…" : (wizard.page >= wizard.total - 1 ? "完成并进入" : "下一步");
  }
  if (skip) skip.disabled = !!saving;
}

function wizPrev() {
  if (wizSaving || wizard.page <= 0) return;
  wizard.page -= 1;
  wizRender();
}

function wizNext() {
  if (wizSaving) return;
  if (wizard.page >= wizard.total - 1) { wizFinish(); return; }
  wizard.page += 1;
  wizRender();
}

function wizBuildPairs() {
  var v = wizard.values;
  var p = wizard.probe || {};
  var pairs = [];
  var presetId = v.chargePreset === "full" ? "daily" : (v.chargePreset || "daily");
  var preset = presetById(presetId) || presetById("daily");
  if (preset && preset.values) {
    for (var i = 0; i < PRESET_FIELDS.length; i++) {
      var key = PRESET_FIELDS[i];
      if (Object.prototype.hasOwnProperty.call(preset.values, key)) {
        pairs.push(key + "=" + preset.values[key]);
      }
    }
  }
  if (v.pps55wKoOptIn === true) {
    pairs.push("PPS_5A_ENABLE=1", "PPS_55W_KO_ENABLE=1");
  }
  if (v.pdBoostOptIn === true) {
    pairs.push("PD_WIRED_BOOST_ENABLE=1");
  }
  if (v.zramChoice === "lz4kds") {
    pairs.push("ZRAM_ENABLE=1", "ZRAM_SIZE_MB=16384", "ZRAM_ALGO=lz4kds");
  } else if (v.zramChoice === "stock") {
    var algos = String(p.PROBE_ZRAM_ALGOS || "").split(/\s+/).filter(Boolean);
    var defAlgoRaw = String(p.PROBE_ZRAM_DEFAULT_ALGO || "").trim() || (algos.indexOf("zstd") >= 0 ? "zstd" : (algos[0] || "lz4"));
    var defAlgo = String(defAlgoRaw).replace(/[^A-Za-z0-9_-]/g, "") || "lz4";
    pairs.push("ZRAM_ENABLE=1", "ZRAM_SIZE_MB=16384", "ZRAM_ALGO=" + defAlgo);
  } else if (v.zramChoice === "off") {
    pairs.push("ZRAM_ENABLE=0");
  }
  if (v.touchChoice === "120" || v.touchChoice === "240" || v.touchChoice === "360") {
    pairs.push("TOUCH_ENABLE=1", "TOUCH_RATE=" + v.touchChoice);
  }
  if (v.volumeChoice === "0" || v.volumeChoice === "30" || v.volumeChoice === "50") {
    pairs.push("MEDIA_VOLUME_STEPS=" + v.volumeChoice);
  }
  if (v.uvChoice === "2800") {
    pairs.push("SHUTDOWN_ENABLE=1", "GAUGE_SHUTDOWN_VOLTAGE=2800");
  } else if (v.uvChoice === "off") {
    pairs.push("SHUTDOWN_ENABLE=0");
  }
  return pairs;
}

async function wizFinish() {
  if (wizSaving) return;
  wizSaving = true;
  wizSyncButtons(true);
  var pairs = wizBuildPairs();
  var quotedParts = [];
  for (var qi = 0; qi < pairs.length; qi++) {
    if (!isValidConfPair(pairs[qi])) {
      toast("无效的配置项，已取消保存：" + pairs[qi]);
      wizSaving = false;
      if ($("wizardLayer") && !$("wizardLayer").hidden) wizSyncButtons(false);
      return;
    }
    quotedParts.push(shQuote(pairs[qi]));
  }
  var quoted = quotedParts.join(" ");
  setBusy(true);
  try {
    var res = await execAsync(sh("set_conf " + quoted), 60000);
    var kv = parseKV(res.out);
    var ok = isCmdOk(res, kv);
    if (!ok) {
      toast(formatCmdError(res, kv, "保存设置失败（草稿已保留，可重试）"));
      return;
    }
    var action = wizApkAction(wizard.probe || {});
    var marked = await wizMarkDone();
    var apkNote = "";
    if (wizard.values.apk === "1" && (action === "install" || action === "update")) {
      var r2 = await execAsync(sh("install_apk"), 120000);
      var kv2 = parseKV(r2.out);
      if (isCmdOk(r2, kv2)) apkNote = action === "update" ? "；壳子已更新" : "；壳子已安装";
      else apkNote = "；壳子安装失败：" + (kv2.DETAIL || kv2.ERR || "未知");
    }
    var statusOk = await hooks.loadStatus(true);
    var outcome = summarizeWriteOutcome(kv, state.status, { successMsg: "首次设置已应用" });
    var groups = [];
    if (outcome.stage === "saved_and_applied") groups.push("已立即生效");
    if (outcome.needReplug) groups.push("待重新拔插生效");
    if (outcome.needReboot) groups.push("待重启生效");
    if (outcome.hasPartialFail) groups.push("存在部分失败项");
    if (typeof hooks.recordRecentChange === "function") {
      hooks.recordRecentChange({
        label: "设置向导",
        stage: outcome.stage,
        summary: outcome.message,
        pageId: "charging:thermal",
        domain: "charging"
      });
    }
    var finalMsg = (groups.length ? ("[" + groups.join(" / ") + "] ") : "") + outcome.message + apkNote;
    if (!marked) finalMsg += "；首启标记写入失败，下次可能再次弹出向导";
    if (statusOk === false) finalMsg += "；最新状态读取失败，请手动刷新";
    toast(finalMsg);
    if (!outcome.hasPartialFail) wizClose();
  } catch (e) {
    toast("保存失败（草稿已保留）：" + ((e && e.message) || e));
  } finally {
    setBusy(false);
    wizSaving = false;
    if ($("wizardLayer") && !$("wizardLayer").hidden) wizSyncButtons(false);
  }
}

function wizSkip() {
  if (wizSaving) return;
  var skipBtn = $("wizardSkip");
  if (skipBtn && (skipBtn.hidden || skipBtn.disabled)) return;
  wizMarkDone().then(function (marked) {
    if (!marked) {
      toast("跳过标记写入失败，请稍后重试");
      return;
    }
    wizClose();
    toast("已跳过向导，可随时在「诊断 → 日志、诊断包与维护重置」里重新运行");
  });
}

function wizStart(p) {
  wizard.probe = p || {};
  wizDefaults(wizard.probe);
  wizard.page = 0;
  var layer = $("wizardLayer");
  if (!layer) return;
  layer.hidden = false;
  syncScrollLock();
  pushModalFocus(layer);
  wizRender();
}

function wizProbeAndStart() {
  if (!hasKsu()) return;
  execAsync(sh("probe"), 15000).then(function (r) {
    var kv = parseKV(r.out);
    if (!isCmdOk(r, kv)) { toast("兼容性检测失败"); return; }
    wizStart(kv);
  }).catch(function () {});
}

export function maybeStartWizard() {
  if (!hasKsu()) return;
  execAsync(sh("probe"), 15000).then(function (r) {
    var kv = parseKV(r.out);
    if (!isCmdOk(r, kv)) return;
    if (kv.PROBE_FIRST_RUN_DONE === "1") return;
    wizStart(kv);
  }).catch(function () {});
}

function requestRerunWizard() {
  openModal(
    "重新运行设置向导",
    "重新运行并完成向导将覆盖当前场景预设对应的 10 项温控与电流上限参数（不会删除壁纸与自定义应用规则）。确定继续？",
    function () { wizProbeAndStart(); },
    { confirmText: "开始向导", cancelText: "取消" }
  );
}

export function bindWizard() {
  onEl("wizardPrev", "click", wizPrev);
  onEl("wizardNext", "click", wizNext);
  onEl("wizardSkip", "click", wizSkip);
  onEl("runWizardBtn", "click", requestRerunWizard);
  onEl("settingsRunWizardBtn", "click", requestRerunWizard);
  var lastScan = readUiPref(UI_CONFLICT_LAST_SCAN_KEY, "");
  if (lastScan && $("conflictLastScanTip")) {
    $("conflictLastScanTip").textContent = "上次检查时间：" + lastScan + "（点下方按钮可重新扫描）";
  }
}
