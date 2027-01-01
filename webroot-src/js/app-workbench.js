/* 梦华萤律（Menghua Tempo）WebUI —— app-workbench 模块（V3.6.0 W2-B / F09）
 * 统一应用规则工作台：按包名聚合「触控采样率（touch_rules）」与「前台充电策略（app_charge_rules）」。
 * 100% 复用既有命令与 .conf 格式，零新后端命令；「不设」= 删除该侧规则。
 */
import { $, enqueueMutation, execAsync, formatCmdError, isCmdOk, parseKV, shArgs } from "./bridge.js";
import { hooks, state } from "./state.js";
import { layerBackDropQuiet, layerBackPush, layerBackRequestClose, popModalFocus, pushModalFocus, syncScrollLock, toast } from "./ui-core.js";
import { appLabel, attachAppIconSlot, loadTouchRules, openAppPicker } from "./touch.js";
import { loadAppChargeRules } from "./tuning.js";
import {
  AW_CHARGE_OPTIONS,
  TOUCH_RATE_PRESETS,
  awChargeLabel,
  mergeAppRules,
  parseAppChargeRulesKv,
  parseTouchRulesKv,
  validateTouchRate
} from "./v360-w2-pure.js";

var aw = {
  kvTouch: null,
  kvCharge: null,
  merged: [],
  current: null,
  busy: false,
  lastFailed: false
};

function el(tag, cls, text) {
  var node = document.createElement(tag);
  if (cls) node.className = cls;
  if (text !== undefined && text !== null) node.textContent = text;
  return node;
}

export function renderAppWorkbench() {
  var host = $("appWorkbenchList");
  var countEl = $("appWorkbenchCount");
  var dirVal = $("dirFeaturesAppWorkbenchVal");
  var touchList = aw.kvTouch ? parseTouchRulesKv(aw.kvTouch) : [];
  var chargeList = aw.kvCharge ? parseAppChargeRulesKv(aw.kvCharge) : [];
  aw.merged = mergeAppRules(touchList, chargeList, state.appNames || {});
  if (countEl) countEl.textContent = aw.merged.length ? (aw.merged.length + " 个应用") : "暂无规则";
  if (dirVal) dirVal.textContent = aw.merged.length ? (aw.merged.length + " 个应用") : "—";
  if (!host) return;
  host.textContent = "";
  if (!aw.merged.length) {
    var tip = el("div", "empty-tip", aw.lastFailed
      ? "读取应用规则失败，请点「刷新列表」重试"
      : "暂无应用规则。点「新增应用规则」从本机应用中选择，一次设定触控采样率与前台充电策略。");
    host.appendChild(tip);
    return;
  }
  for (var i = 0; i < aw.merged.length; i++) {
    var item = aw.merged[i];
    var pkg = item.pkg;
    var name = item.name || appLabel(pkg) || "";
    var card = el("button", "awb-card");
    card.type = "button";
    card.setAttribute("data-aw-pkg", pkg);
    card.setAttribute("aria-label", "编辑 " + (name || pkg) + " 的统一应用规则");
    attachAppIconSlot(card, pkg, name);

    var main = el("span", "awb-main");
    main.appendChild(el("span", "awb-name", name || pkg));
    main.appendChild(el("span", "awb-pkg", pkg));
    card.appendChild(main);

    var badges = el("span", "awb-badges");
    var tb = item.touchRate ? (item.touchRate + "Hz") : "未设";
    badges.appendChild(el("span", "awb-badge " + (item.touchRate ? "is-set" : "is-unset"), "触控 " + tb));
    var cb = item.chargeProfile ? awChargeLabel(item.chargeProfile) : "未设";
    badges.appendChild(el("span", "awb-badge " + (item.chargeProfile ? "is-set" : "is-unset"), "充电 " + cb));
    card.appendChild(badges);
    host.appendChild(card);
  }
}

export async function refreshAppWorkbench() {
  var tr = await loadTouchRules();
  var cr = await loadAppChargeRules();
  if (tr) aw.kvTouch = tr;
  if (cr) aw.kvCharge = cr;
  aw.lastFailed = !tr && !cr;
  renderAppWorkbench();
  return aw.merged;
}

function findMerged(pkg) {
  for (var i = 0; i < aw.merged.length; i++) {
    if (aw.merged[i].pkg === pkg) return aw.merged[i];
  }
  return null;
}

function syncWorkbenchChips() {
  var cur = aw.current;
  if (!cur) return;
  var tgroup = $("awTouchRates");
  if (tgroup) {
    var tbtns = tgroup.querySelectorAll("[data-aw-touch]");
    for (var i = 0; i < tbtns.length; i++) {
      tbtns[i].classList.toggle("active", tbtns[i].getAttribute("data-aw-touch") === cur.touchChoice);
    }
  }
  var cgroup = $("awChargeProfiles");
  if (cgroup) {
    var cbtns = cgroup.querySelectorAll("[data-aw-charge]");
    for (var j = 0; j < cbtns.length; j++) {
      cbtns[j].classList.toggle("active", cbtns[j].getAttribute("data-aw-charge") === cur.chargeChoice);
    }
  }
  var wrap = $("awTouchCustomWrap");
  if (wrap) {
    if (cur.touchChoice === "custom") wrap.removeAttribute("hidden");
    else wrap.setAttribute("hidden", "");
  }
}

function setSheetOpen(layer, id, open) {
  if (!layer) return;
  var sheet = layer.querySelector(".mx-sheet");
  if (open) {
    var wasHidden = layer.hidden;
    layer.hidden = false;
    if (wasHidden) layerBackPush(id);
    layer.classList.remove("is-open");
    if (sheet) sheet.classList.remove("is-in", "is-out");
    layer.classList.add("is-open");
    if (sheet) sheet.classList.add("is-in");
    syncScrollLock();
    pushModalFocus(layer);
  } else {
    layer.hidden = true;
    layer.classList.remove("is-open");
    if (sheet) sheet.classList.remove("is-in", "is-out");
    popModalFocus(layer);
    syncScrollLock();
  }
}

export function openWorkbenchSheet(pkg) {
  pkg = String(pkg || "").trim();
  if (!pkg) return;
  var layer = $("appWorkbenchSheet");
  if (!layer) return;
  var existing = findMerged(pkg);
  var touchRate = existing ? existing.touchRate : null;
  var chargeProfile = existing ? existing.chargeProfile : null;
  var touchChoice = "none";
  if (touchRate !== null && touchRate !== undefined) {
    touchChoice = TOUCH_RATE_PRESETS.indexOf(touchRate) >= 0 ? String(touchRate) : "custom";
  }
  var chargeChoice = (chargeProfile && AW_CHARGE_OPTIONS.indexOf(chargeProfile) >= 0) ? chargeProfile : "none";
  aw.current = {
    pkg: pkg,
    origTouchRate: touchRate,
    origChargeProfile: chargeProfile,
    touchChoice: touchChoice,
    chargeChoice: chargeChoice
  };
  var name = existing && existing.name ? existing.name : appLabel(pkg);
  var title = $("awSheetTitle");
  if (title) title.textContent = existing ? "编辑应用规则" : "新增应用规则";
  var pkgEl = $("awSheetPkg");
  if (pkgEl) pkgEl.textContent = (name ? (name + " · ") : "") + pkg;
  var custom = $("awTouchCustom");
  if (custom) {
    custom.value = touchChoice === "custom" && touchRate ? String(touchRate) : "";
    custom.disabled = touchChoice !== "custom";
  }
  syncWorkbenchChips();
  setSheetOpen(layer, "appWorkbenchSheet", true);
}

function hideWorkbenchSheetQuiet() {
  var layer = $("appWorkbenchSheet");
  if (!layer || layer.hidden) return;
  layerBackDropQuiet("appWorkbenchSheet");
  var sheet = layer.querySelector(".mx-sheet");
  layer.hidden = true;
  layer.classList.remove("is-open");
  if (sheet) sheet.classList.remove("is-in", "is-out");
  popModalFocus(layer);
  syncScrollLock();
}

export function closeWorkbenchSheet() {
  var layer = $("appWorkbenchSheet");
  if (!layer || layer.hidden) return;
  if (layerBackRequestClose("appWorkbenchSheet")) return;
  aw.current = null;
  setSheetOpen(layer, "appWorkbenchSheet", false);
}

function selectedTouchRate() {
  var cur = aw.current;
  if (!cur || cur.touchChoice === "none") return { ok: true, value: null };
  if (cur.touchChoice === "custom") {
    var inp = $("awTouchCustom");
    var v = validateTouchRate(inp ? inp.value : "");
    if (v === null) return { ok: false, value: null };
    return { ok: true, value: v };
  }
  var preset = Number(cur.touchChoice);
  if (!isFinite(preset) || preset < 60 || preset > 1000) return { ok: false, value: null };
  return { ok: true, value: Math.round(preset) };
}

function selectedChargeProfile() {
  var cur = aw.current;
  if (!cur || cur.chargeChoice === "none") return null;
  return cur.chargeChoice;
}

function saveWorkbench() {
  var cur = aw.current;
  if (!cur || aw.busy) return;
  var pkg = cur.pkg;
  var t = selectedTouchRate();
  if (!t.ok) { toast("自定义采样率需为 60–1000 的整数"); return; }
  var newTouch = t.value;
  var newCharge = selectedChargeProfile();
  var cmds = [];
  if (newTouch !== cur.origTouchRate) {
    if (newTouch === null) cmds.push({ argv: ["touch_rules", "del", pkg], label: "清除触控规则" });
    else cmds.push({ argv: ["touch_rules", "add", pkg, String(newTouch)], label: "触控 " + newTouch + "Hz" });
  }
  if (newCharge !== cur.origChargeProfile) {
    if (newCharge === null) cmds.push({ argv: ["app_charge_rules", "del", pkg], label: "清除充电规则" });
    else cmds.push({ argv: ["app_charge_rules", "add", pkg, newCharge], label: "充电 " + awChargeLabel(newCharge) });
  }
  if (!cmds.length) { toast("没有需要保存的改动"); return; }
  aw.busy = true;
  enqueueMutation(async function () {
    try {
      for (var i = 0; i < cmds.length; i++) {
        var res = await execAsync(shArgs(cmds[i].argv), 12000);
        var kv = parseKV(res.out);
        if (!isCmdOk(res, kv)) {
          toast(formatCmdError(res, kv, "保存失败"));
          return;
        }
      }
      var labels = [];
      for (var j = 0; j < cmds.length; j++) labels.push(cmds[j].label);
      toast("已保存：" + labels.join("；"));
      hideWorkbenchSheetQuiet();
      aw.current = null;
      await refreshAppWorkbench();
      if (typeof hooks.loadStatus === "function") {
        try { await hooks.loadStatus(true); } catch (e2) {}
      }
    } finally {
      aw.busy = false;
    }
  });
}

export function bindAppWorkbench() {
  var refreshBtn = $("appWorkbenchRefreshBtn");
  if (refreshBtn) refreshBtn.addEventListener("click", function () { refreshAppWorkbench(); });
  var addBtn = $("appWorkbenchAddBtn");
  if (addBtn) {
    addBtn.addEventListener("click", function () {
      if (aw.busy) return;
      openAppPicker("inAppWorkbenchPkg", function (pkg) { openWorkbenchSheet(pkg); });
    });
  }
  var list = $("appWorkbenchList");
  if (list) {
    list.addEventListener("click", function (e) {
      var card = e.target && e.target.closest ? e.target.closest("[data-aw-pkg]") : null;
      if (!card || !list.contains(card)) return;
      openWorkbenchSheet(card.getAttribute("data-aw-pkg"));
    });
  }
  var tgroup = $("awTouchRates");
  if (tgroup) {
    tgroup.addEventListener("click", function (e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-aw-touch]") : null;
      if (!btn || !tgroup.contains(btn) || !aw.current) return;
      aw.current.touchChoice = btn.getAttribute("data-aw-touch") || "none";
      var custom = $("awTouchCustom");
      if (custom) custom.disabled = aw.current.touchChoice !== "custom";
      syncWorkbenchChips();
      if (aw.current.touchChoice === "custom" && custom && custom.focus) {
        try { custom.focus(); } catch (err) {}
      }
    });
  }
  var cgroup = $("awChargeProfiles");
  if (cgroup) {
    cgroup.addEventListener("click", function (e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-aw-charge]") : null;
      if (!btn || !cgroup.contains(btn) || !aw.current) return;
      aw.current.chargeChoice = btn.getAttribute("data-aw-charge") || "none";
      syncWorkbenchChips();
    });
  }
  var saveBtn = $("awSaveBtn");
  if (saveBtn) saveBtn.addEventListener("click", saveWorkbench);
  var sheet = $("appWorkbenchSheet");
  if (sheet) {
    sheet.addEventListener("click", function (e) {
      if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close")) closeWorkbenchSheet();
    });
  }
}
