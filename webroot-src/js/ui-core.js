/* 梦华萤律（Menghua Tempo）WebUI —— ui-core 模块（由 webroot-src 构建为 webroot/app.js） */
import { ACCENT_DEFAULT, ACCENT_KEY, PAGE_SWIPE_LABELS, TEMPO_MINT_DARK, TEMPO_MINT_LIGHT, UI_DENSITY_KEY, UI_EDGE_BACK_KEY, UI_FAVORITES_KEY, UI_FONT_SCALE_KEY, UI_HOME_CONFIG_KEY, UI_IGNORE_WARN_KEY, UI_PAGE_SWIPE_KEY, UI_PRED_BACK_KEY, UI_PREFS_MIGRATED_KEY, UI_STYLE_KEY, UI_STYLE_LABELS, UI_STYLE_ORDER, UI_SUBCARD_STYLE_KEY, UI_THEME_COMBOS_KEY, UI_THEME_KEY, UI_THEME_PRESET_DEFAULT, UI_THEME_PRESET_KEY, UI_ZOOM_KEY } from "./constants.js";
import { $, getShellFeatures, hasKsu, onEl, readModuleUiPrefs, setBridgeToast, writeModuleUiPrefs } from "./bridge.js";
import { hooks, readUiPref, runtime, state, writeUiPref } from "./state.js";
import { computeEffectiveFontScale, rectsIntersect } from "./strategy.js";

var toastTimer = null;

var layerBackStack = [];
var layerBackPending = null;
var layerBackPendingTimer = 0;
var layerBackQuietSkip = 0;
var layerBackClosers = null;
var layerBackGuards = {};
var layerBackQuietCbs = [];

export function registerLayerBackGuard(id, fn) {
  layerBackGuards[id] = (typeof fn === "function") ? fn : null;
}

export function peekLayerBackId() {
  return layerBackStack.length ? layerBackStack[layerBackStack.length - 1].id : null;
}

function runLayerBackGuard(id) {
  var g = layerBackGuards[id];
  if (typeof g !== "function") return false;
  try { return g() === true; } catch (e) { return false; }
}

export function afterLayerBackQuiet(fn) {
  if (typeof fn !== "function") return;
  if (layerBackQuietSkip <= 0) { fn(); return; }
  layerBackQuietCbs.push(fn);
}

function flushLayerBackQuietCbs() {
  while (layerBackQuietSkip <= 0 && layerBackQuietCbs.length) {
    var cb = layerBackQuietCbs.shift();
    try { cb(); } catch (e) {}
  }
}

function clearLayerBackPending() {
  layerBackPending = null;
  if (layerBackPendingTimer) {
    clearTimeout(layerBackPendingTimer);
    layerBackPendingTimer = 0;
  }
}

export function layerBackPush(id) {
  var hasHistory = false;
  try {
    if (typeof history !== "undefined" && history && typeof history.pushState === "function") {
      history.pushState({ mhtLayer: id }, "");
      hasHistory = true;
    }
  } catch (e) {
    hasHistory = false;
  }
  layerBackStack.push({ id: id, hasHistory: hasHistory });
  syncNativeBackIntercept();
}

export function layerBackRequestClose(id) {
  if (!layerBackStack.length) return false;
  var top = layerBackStack[layerBackStack.length - 1];
  if (!top || top.id !== id) return false;
  // 若该层未压入真实浏览器历史（如 file:// 或离线 DOM 替身），直接同步弹栈交给调用方关闭 DOM
  if (!top.hasHistory) {
    layerBackStack.pop();
    syncNativeBackIntercept();
    return false;
  }
  // 同一层上一次 history.back() 尚未触发 popstate 时忽略重复点击
  if (layerBackPending === id) return true;
  if (layerBackPending) clearLayerBackPending();
  layerBackPending = id;
  layerBackPendingTimer = setTimeout(function () {
    if (layerBackPending !== id) return;
    clearLayerBackPending();
    if (layerBackStack.length && layerBackStack[layerBackStack.length - 1].id === id) {
      layerBackStack.pop();
    }
    var fn = layerBackClosers && layerBackClosers[id];
    if (typeof fn === "function") {
      try { fn(); } catch (e) {}
    }
  }, 120);
  try {
    history.back();
    return true;
  } catch (e) {
    clearLayerBackPending();
    layerBackStack.pop();
    return false;
  }
}

/* 静默移除栈顶占位（如在二级页切 Tab 或确认弹窗同步执行回调前清理历史槽位，避免 popstate 误关或 pending 阻塞） */
export function layerBackDropQuiet(id) {
  clearLayerBackPending();
  if (layerBackStack.length && layerBackStack[layerBackStack.length - 1].id === id) {
    var item = layerBackStack.pop();
    if (item && item.hasHistory) {
      layerBackQuietSkip++;
      try { history.back(); } catch (e) { layerBackQuietSkip = Math.max(0, layerBackQuietSkip - 1); }
    }
    syncNativeBackIntercept();
    return;
  }
  for (var i = layerBackStack.length - 1; i >= 0; i--) {
    if (layerBackStack[i].id === id) {
      layerBackStack.splice(i, 1);
      break;
    }
  }
  syncNativeBackIntercept();
}

export function bindLayerBack(closers) {
  layerBackClosers = closers || null;
  window.addEventListener("popstate", function () {
    clearLayerBackPending();
    if (layerBackQuietSkip > 0) {
      layerBackQuietSkip--;
      if (layerBackQuietSkip <= 0) flushLayerBackQuietCbs();
      syncNativeBackIntercept();
      return;
    }
    var item = layerBackStack.pop();
    syncNativeBackIntercept();
    if (!item || !item.id) return;
    if (runLayerBackGuard(item.id)) {
      setTimeout(syncNativeBackIntercept, 40);
      return;
    }
    var fn = layerBackClosers && layerBackClosers[item.id];
    if (typeof fn === "function") fn();
    setTimeout(syncNativeBackIntercept, 40);
  });
  /* V3.2.0 / V3.3.0 4G：供 APK 壳返回手势同步查询并消费当前弹层/二级页/非首页 Tab；按顶层优先顺序兜底可见弹层 */
  window.__menghuaHandleBack = function () {
    if (layerBackStack.length && runLayerBackGuard(layerBackStack[layerBackStack.length - 1].id)) return true;
    if (!layerBackStack.length && state.subpage && runLayerBackGuard("subpage")) return true;
    if (layerBackStack.length) {
      var top = layerBackStack[layerBackStack.length - 1];
      if (top && layerBackRequestClose(top.id)) return true;
      if (top && layerBackStack.length && layerBackStack[layerBackStack.length - 1] === top) {
        layerBackStack.pop();
      }
      var fn = top && layerBackClosers && layerBackClosers[top.id];
      if (typeof fn === "function") {
        fn();
        return true;
      }
    }
    var fallbacks = [
      ["modalBackdrop", "modal"],
      ["cropModal", "cropModal"],
      ["optionSheet", "optionSheet"],
      ["searchSheet", "searchSheet"],
      ["pendingSheet", "pendingSheet"],
      ["homeEditSheet", "homeEditSheet"],
      ["ruleEditSheet", "ruleEdit"],
      ["appPickerSheet", "appPicker"],
      ["presetSheet", "presetSheet"],
      ["shareSheet", "shareSheet"],
      ["voterSheet", "voterSheet"],
      ["healthSheet", "healthSheet"],
      ["csvSheet", "csvSheet"],
      ["csvModalBackdrop", "csvModal"]
    ];
    for (var i = 0; i < fallbacks.length; i++) {
      var el = $(fallbacks[i][0]);
      if (el && !el.hidden) {
        var cfn = layerBackClosers && layerBackClosers[fallbacks[i][1]];
        if (typeof cfn === "function") {
          cfn();
          return true;
        }
      }
    }
    if (state.subpage && layerBackClosers && typeof layerBackClosers.subpage === "function") {
      layerBackClosers.subpage();
      return true;
    }
    if (state.tab && state.tab !== "overview") {
      switchTab("overview");
      return true;
    }
    return false;
  };
}

export function dSvgRect(svg) { try { return svg.getBoundingClientRect(); } catch (e) { return { left: 0, width: 0 }; } }

export function toast(msg) {
  var el = $("toast");
  if (!el) return;
  el.textContent = msg;
  el.classList.add("show");
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(function () { el.classList.remove("show"); }, 2800);
}

/* V3.0.1 1D：统一弹层清单（滚动锁 + touchmove 防穿透共用，含通用选项弹层） */
var OVERLAY_SHEETS = {
  csvModalBackdrop: ".csv-modal-sheet",
  modalBackdrop: ".miuix-dialog",
  csvSheet: ".mx-sheet",
  healthSheet: ".mx-sheet",
  voterSheet: ".mx-sheet",
  appPickerSheet: ".mx-sheet",
  ruleEditSheet: ".mx-sheet",
  wizardLayer: ".wizard-card",
  shareSheet: ".mx-sheet",
  presetSheet: ".mx-sheet",
  searchSheet: ".mx-sheet",
  pendingSheet: ".mx-sheet",
  homeEditSheet: ".mx-sheet",
  optionSheet: ".mx-sheet",
  cropModal: ".crop-dialog"
};

/* 同步 APK 原生预测性返回拦截状态（首页顶层无弹层时释放拦截，交由系统展示缩小回桌面动画） */
export function syncNativeBackIntercept() {
  try {
    var ksu = typeof window !== "undefined" ? window.ksu : null;
    if (!ksu || typeof ksu.syncBackIntercept !== "function") return;
    var intercept = layerBackStack.length > 0
      || !!state.subpage
      || !!(state.tab && state.tab !== "overview")
      || overlayAnyOpen();
    ksu.syncBackIntercept(!!intercept, state.predBack !== false);
  } catch (e) {}
}

function overlayIsOpen(id) {
  var el = $(id);
  return !!(el && !el.hidden);
}

function overlayAnyOpen() {
  var ids = Object.keys(OVERLAY_SHEETS);
  for (var i = 0; i < ids.length; i++) {
    if (overlayIsOpen(ids[i])) return true;
  }
  return false;
}

/* ================= V3.3.0 4G U10：通用弹层焦点栈管理（inert 隔离 + 焦点移入/循环/归还） ================= */
var modalFocusStack = [];
var modalBgSaved = null;
var FOCUSABLE_SELECTOR = 'button:not([disabled]), [href], input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

function getBackgroundRoots() {
  var out = [];
  var ids = ["app", "saveBar", "backTopBtn"];
  for (var i = 0; i < ids.length; i++) {
    var el = $(ids[i]);
    if (el) out.push(el);
  }
  if (typeof document !== "undefined" && typeof document.querySelector === "function") {
    var nav = document.querySelector(".floating-nav");
    if (nav) out.push(nav);
  }
  return out;
}

function setElemInert(el, on) {
  if (!el || typeof el.setAttribute !== "function") return;
  if (on) {
    el.setAttribute("inert", "");
    el.setAttribute("aria-hidden", "true");
    try { el.inert = true; } catch (e) {}
  } else {
    if (typeof el.removeAttribute === "function") {
      el.removeAttribute("inert");
      el.removeAttribute("aria-hidden");
    }
    try { el.inert = false; } catch (e) {}
  }
}

function lockBackgroundRoots() {
  if (modalBgSaved) return;
  var roots = getBackgroundRoots();
  modalBgSaved = [];
  for (var i = 0; i < roots.length; i++) {
    var r = roots[i];
    modalBgSaved.push({
      el: r,
      hadInert: !!(r.hasAttribute && r.hasAttribute("inert")),
      prevAria: r.getAttribute ? r.getAttribute("aria-hidden") : null
    });
    setElemInert(r, true);
  }
}

function unlockBackgroundRoots() {
  if (!modalBgSaved) return;
  for (var i = 0; i < modalBgSaved.length; i++) {
    var rec = modalBgSaved[i];
    if (!rec.el) continue;
    if (!rec.hadInert) {
      if (typeof rec.el.removeAttribute === "function") rec.el.removeAttribute("inert");
      try { rec.el.inert = false; } catch (e) {}
    }
    if (rec.prevAria === null) {
      if (typeof rec.el.removeAttribute === "function") rec.el.removeAttribute("aria-hidden");
    } else if (typeof rec.el.setAttribute === "function") {
      rec.el.setAttribute("aria-hidden", rec.prevAria);
    }
  }
  modalBgSaved = null;
}

function isVisibleFocusable(el, root) {
  if (!el || el.hidden || el.disabled) return false;
  if (el.getAttribute && (el.getAttribute("aria-hidden") === "true" || el.getAttribute("tabindex") === "-1")) return false;
  var cur = el;
  while (cur && cur !== root) {
    if (cur.hidden) return false;
    cur = cur.parentNode;
  }
  return true;
}

function getFocusableElements(overlayEl) {
  if (!overlayEl || typeof overlayEl.querySelectorAll !== "function") return [];
  var nodes = overlayEl.querySelectorAll(FOCUSABLE_SELECTOR);
  var out = [];
  for (var i = 0; i < nodes.length; i++) {
    if (isVisibleFocusable(nodes[i], overlayEl)) out.push(nodes[i]);
  }
  return out;
}

function focusIntoOverlay(overlayEl) {
  if (!overlayEl) return;
  var list = getFocusableElements(overlayEl);
  var target = null;
  if (list.length) {
    for (var i = 0; i < list.length; i++) {
      if (list[i].hasAttribute && (list[i].hasAttribute("data-close") || list[i].id === "modalCancel" || list[i].id === "csvModalClose")) {
        target = list[i];
        break;
      }
    }
    if (!target) target = list[0];
  } else if (typeof overlayEl.querySelector === "function") {
    target = overlayEl.querySelector('[role="dialog"], h2, h3') || overlayEl;
    if (target && typeof target.setAttribute === "function" && (!target.hasAttribute || !target.hasAttribute("tabindex"))) {
      target.setAttribute("tabindex", "-1");
    }
  }
  if (target && typeof target.focus === "function") {
    try { target.focus({ preventScroll: true }); } catch (e) { try { target.focus(); } catch (e2) {} }
  }
}

export function pushModalFocus(overlayEl) {
  if (!overlayEl) return;
  var existingIdx = -1;
  for (var i = 0; i < modalFocusStack.length; i++) {
    if (modalFocusStack[i].overlay === overlayEl) { existingIdx = i; break; }
  }
  if (existingIdx >= 0) {
    if (existingIdx !== modalFocusStack.length - 1) {
      var prevTop = modalFocusStack[modalFocusStack.length - 1];
      if (prevTop && prevTop.overlay) setElemInert(prevTop.overlay, true);
      var moved = modalFocusStack.splice(existingIdx, 1)[0];
      modalFocusStack.push(moved);
    }
    setElemInert(overlayEl, false);
    focusIntoOverlay(overlayEl);
    return;
  }
  if (modalFocusStack.length === 0) {
    lockBackgroundRoots();
  } else {
    var curTop = modalFocusStack[modalFocusStack.length - 1];
    if (curTop && curTop.overlay) setElemInert(curTop.overlay, true);
  }
  var opener = (typeof document !== "undefined" && document.activeElement) ? document.activeElement : null;
  modalFocusStack.push({ overlay: overlayEl, opener: opener });
  setElemInert(overlayEl, false);
  focusIntoOverlay(overlayEl);
}

export function popModalFocus(overlayEl) {
  var idx = -1;
  if (overlayEl) {
    for (var i = modalFocusStack.length - 1; i >= 0; i--) {
      if (modalFocusStack[i].overlay === overlayEl) { idx = i; break; }
    }
  } else if (modalFocusStack.length) {
    idx = modalFocusStack.length - 1;
  }
  if (idx < 0) {
    if (modalFocusStack.length === 0 && !overlayAnyOpen()) unlockBackgroundRoots();
    return;
  }
  var removed = modalFocusStack.splice(idx, 1)[0];
  if (modalFocusStack.length > 0) {
    var nextTop = modalFocusStack[modalFocusStack.length - 1];
    if (nextTop && nextTop.overlay) setElemInert(nextTop.overlay, false);
  } else {
    unlockBackgroundRoots();
  }
  var opener = removed && removed.opener;
  if (opener && typeof opener.focus === "function" && !opener.disabled && !opener.hidden) {
    var connected = opener.isConnected !== false;
    if (connected) {
      try { opener.focus({ preventScroll: true }); } catch (e) { try { opener.focus(); } catch (e2) {} }
    }
  }
}

function pruneHiddenModalFocus() {
  var changed = false;
  for (var i = modalFocusStack.length - 1; i >= 0; i--) {
    var ov = modalFocusStack[i].overlay;
    if (!ov || ov.hidden) {
      modalFocusStack.splice(i, 1);
      changed = true;
    }
  }
  if (modalFocusStack.length > 0) {
    setElemInert(modalFocusStack[modalFocusStack.length - 1].overlay, false);
  } else if (changed || !overlayAnyOpen()) {
    unlockBackgroundRoots();
  }
}

document.addEventListener("keydown", function (e) {
  if (!e || e.key !== "Tab" || !modalFocusStack.length) return;
  var top = modalFocusStack[modalFocusStack.length - 1];
  if (!top || !top.overlay || top.overlay.hidden) return;
  var list = getFocusableElements(top.overlay);
  if (!list.length) {
    e.preventDefault();
    return;
  }
  var first = list[0];
  var last = list[list.length - 1];
  var active = document.activeElement;
  var inside = top.overlay.contains ? top.overlay.contains(active) : false;
  if (e.shiftKey) {
    if (!inside || active === first) {
      e.preventDefault();
      if (typeof last.focus === "function") last.focus();
    }
  } else {
    if (!inside || active === last) {
      e.preventDefault();
      if (typeof first.focus === "function") first.focus();
    }
  }
});

export function syncScrollLock() {
  var anyOpen = overlayAnyOpen();
  if (document.documentElement && document.documentElement.classList) {
    document.documentElement.classList.toggle("modal-open", !!anyOpen);
  }
  if (document.body && document.body.classList) {
    document.body.classList.toggle("modal-open", !!anyOpen);
  }
  pruneHiddenModalFocus();
}

// touchmove guard：任一弹层打开时，起点落在弹层内容区外的拖动直接拦截，防止穿透滚动底层面板
document.addEventListener("touchmove", function (e) {
  if (!overlayAnyOpen()) return;
  var t = e.target;
  var ids = Object.keys(OVERLAY_SHEETS);
  for (var i = 0; i < ids.length; i++) {
    var el = $(ids[i]);
    if (!el || el.hidden) continue;
    var sheet = el.querySelector(OVERLAY_SHEETS[ids[i]]);
    if (sheet && sheet.contains(t)) return;
  }
  if (e.cancelable) e.preventDefault();
}, { passive: false });

/* ================= V3.0.1 1D：通用底部单选弹层 openOptionSheet ================= */
var optionSheet = {
  layer: null,
  sheet: null,
  title: null,
  subtitle: null,
  options: null,
  busy: false,
  timer: 0,
  onSelect: null,
  triggerId: ""
};

function optionCheckIcon() {
  var span = document.createElement("span");
  span.className = "mx-opt__check";
  var svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 26 26");
  svg.setAttribute("aria-hidden", "true");
  var path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("d", "M5.061 13.464 L10.725 18.943 L20.429 7.429");
  path.setAttribute("fill", "none");
  path.setAttribute("stroke", "currentColor");
  path.setAttribute("stroke-width", "3.25");
  path.setAttribute("stroke-linecap", "round");
  path.setAttribute("stroke-linejoin", "round");
  path.setAttribute("pathLength", "1");
  svg.appendChild(path);
  span.appendChild(svg);
  return span;
}

function ensureOptionSheetLayer() {
  if (optionSheet.layer) return optionSheet.layer;
  var layer = document.createElement("div");
  layer.className = "mx-sheet-layer";
  layer.id = "optionSheet";
  layer.hidden = true;

  var dim = document.createElement("div");
  dim.className = "mx-sheet-dim";
  dim.setAttribute("data-close", "");
  layer.appendChild(dim);

  var sheet = document.createElement("div");
  sheet.className = "mx-sheet";
  sheet.setAttribute("role", "dialog");
  sheet.setAttribute("aria-modal", "true");
  sheet.setAttribute("aria-labelledby", "optionSheetTitle");
  layer.appendChild(sheet);

  var title = document.createElement("h2");
  title.className = "mx-sheet__title";
  title.id = "optionSheetTitle";
  sheet.appendChild(title);

  var subtitle = document.createElement("p");
  subtitle.className = "mx-sheet__sub";
  subtitle.id = "optionSheetSubtitle";
  subtitle.hidden = true;
  sheet.appendChild(subtitle);

  var options = document.createElement("div");
  options.className = "mx-sheet__options";
  options.id = "optionSheetOptions";
  options.setAttribute("role", "listbox");
  sheet.appendChild(options);

  var actions = document.createElement("div");
  actions.className = "mx-sheet__actions";
  var cancel = document.createElement("button");
  cancel.type = "button";
  cancel.className = "mx-btn";
  cancel.setAttribute("data-close", "");
  cancel.textContent = "取消";
  actions.appendChild(cancel);
  sheet.appendChild(actions);

  layer.addEventListener("click", function (e) {
    if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close")) closeOptionSheet();
  });

  document.body.appendChild(layer);
  optionSheet.layer = layer;
  optionSheet.sheet = sheet;
  optionSheet.title = title;
  optionSheet.subtitle = subtitle;
  optionSheet.options = options;
  return layer;
}

export function isOptionSheetOpen() {
  return !!(optionSheet.layer && !optionSheet.layer.hidden);
}

export function openOptionSheet(opts) {
  opts = opts || {};
  if (optionSheet.busy) return;
  var layer = ensureOptionSheetLayer();
  var sheet = optionSheet.sheet;
  optionSheet.onSelect = typeof opts.onSelect === "function" ? opts.onSelect : null;
  optionSheet.triggerId = opts.triggerId ? String(opts.triggerId) : "";

  optionSheet.title.textContent = String(opts.title == null ? "" : opts.title);
  var subText = String(opts.subtitle == null ? "" : opts.subtitle);
  optionSheet.subtitle.textContent = subText;
  optionSheet.subtitle.hidden = !subText;

  var list = optionSheet.options;
  list.textContent = "";
  var items = Array.isArray(opts.options) ? opts.options : [];
  var cur = String(opts.current == null ? "" : opts.current);
  for (var i = 0; i < items.length; i++) {
    (function (item) {
      var value = String(item && item.value != null ? item.value : "");
      var btn = document.createElement("button");
      btn.type = "button";
      btn.className = "mx-opt";
      btn.setAttribute("role", "option");
      btn.setAttribute("data-v", value);
      btn.setAttribute("aria-selected", value === cur ? "true" : "false");
      if (item && item.disabled) {
        btn.disabled = true;
        btn.setAttribute("aria-disabled", "true");
      }
      btn.appendChild(optionCheckIcon());
      var text = document.createElement("span");
      text.className = "mx-opt__text";
      var titleEl = document.createElement("span");
      titleEl.className = "mx-opt__title";
      titleEl.textContent = String(item && item.label != null ? item.label : value);
      text.appendChild(titleEl);
      var desc = String(item && item.desc != null ? item.desc : "");
      if (desc) {
        var summary = document.createElement("span");
        summary.className = "mx-opt__summary";
        summary.textContent = desc;
        text.appendChild(summary);
      }
      btn.appendChild(text);
      var badge = String(item && item.badge != null ? item.badge : "");
      if (badge) {
        var b = document.createElement("span");
        b.className = "mx-opt__badge";
        b.textContent = badge;
        btn.appendChild(b);
      }
      btn.addEventListener("click", function () {
        if (btn.disabled) return;
        var chosen = value;
        closeOptionSheet();
        if (optionSheet.onSelect) {
          try { optionSheet.onSelect(chosen); } catch (e) {}
        }
      });
      list.appendChild(btn);
    })(items[i]);
  }

  if (optionSheet.timer) { clearTimeout(optionSheet.timer); optionSheet.timer = 0; }
  layer.classList.remove("is-open");
  sheet.classList.remove("is-in", "is-out");
  var wasHidden = layer.hidden;
  layer.hidden = false;
  if (wasHidden) layerBackPush("optionSheet");
  var trig = optionSheet.triggerId ? $(optionSheet.triggerId) : null;
  if (trig) trig.setAttribute("aria-expanded", "true");
  syncScrollLock();
  pushModalFocus(layer);
  var started = false;
  function startAnim() {
    if (started) return;
    started = true;
    layer.classList.add("is-open");
    sheet.classList.add("is-in");
    var sel = list.querySelector('[aria-selected="true"]');
    if (sel && sel.scrollIntoView) sel.scrollIntoView({ block: "center" });
  }
  requestAnimationFrame(function () { requestAnimationFrame(startAnim); });
  optionSheet.timer = setTimeout(startAnim, 32);
}

export function closeOptionSheet() {
  var layer = optionSheet.layer;
  if (!layer || layer.hidden || optionSheet.busy) return;
  if (layerBackRequestClose("optionSheet")) return;
  optionSheet.busy = true;
  if (optionSheet.timer) { clearTimeout(optionSheet.timer); optionSheet.timer = 0; }
  var sheet = optionSheet.sheet;
  sheet.classList.remove("is-in");
  sheet.classList.add("is-out");
  layer.classList.remove("is-open");
  var trig = optionSheet.triggerId ? $(optionSheet.triggerId) : null;
  if (trig) trig.setAttribute("aria-expanded", "false");
  setTimeout(function () {
    layer.hidden = true;
    sheet.classList.remove("is-out");
    optionSheet.busy = false;
    popModalFocus(layer);
    syncScrollLock();
  }, 270);
}

export function openModal(title, body, onConfirm, opts) {
  opts = opts || {};
  $("modalTitle").textContent = title;
  $("modalBody").textContent = body;
  var confirmBtn = $("modalConfirm");
  var cancelBtn = $("modalCancel");
  if (confirmBtn) {
    confirmBtn.textContent = opts.confirmText || "确认";
    confirmBtn.disabled = false;
    confirmBtn.classList.toggle("danger", !!opts.confirmDanger);
    confirmBtn.classList.toggle("primary", !opts.confirmDanger);
  }
  if (cancelBtn) cancelBtn.textContent = opts.cancelText || "取消";
  runtime.modalBusy = false;
  runtime.modalCallback = onConfirm || null;
  var mb = $("modalBackdrop");
  var wasHidden = mb.hidden;
  mb.hidden = false;
  if (wasHidden) layerBackPush("modal");
  syncScrollLock();
  pushModalFocus(mb);
}

export function closeModal(opts) {
  var mb = $("modalBackdrop");
  if (!mb || mb.hidden) { runtime.modalCallback = null; return; }
  if (opts && opts.immediate) {
    layerBackDropQuiet("modal");
  } else if (layerBackRequestClose("modal")) {
    return;
  }
  mb.hidden = true;
  runtime.modalCallback = null;
  popModalFocus(mb);
  syncScrollLock();
}

export function setSwitch(id, on) {
  var el = $(id);
  if (!el) return;
  el.classList.toggle("on", !!on);
  el.setAttribute("aria-checked", on ? "true" : "false");
}

var TAB_NAMES = ["overview", "charging", "features", "diag", "settings"];
var TAB_ORDER = { overview: 0, charging: 1, features: 2, diag: 3, settings: 4 };
var curIdx = 0, baseX = 0, slideTimer = 0, slideListener = null;

function clearSlideWait() {
  if (slideTimer) { clearTimeout(slideTimer); slideTimer = 0; }
  if (slideListener) {
    var track = $("mxTrack");
    if (track) track.removeEventListener("transitionend", slideListener);
    slideListener = null;
  }
}

export function afterSlide(fn) {
  clearSlideWait();
  var track = $("mxTrack");
  var done = false;
  function run(e) {
    if (e && e.target !== track) return;
    if (done) return;
    done = true;
    clearSlideWait();
    fn();
  }
  slideListener = run;
  if (track) track.addEventListener("transitionend", run);
  slideTimer = setTimeout(function () { run(); }, 460);
}

/* 诊断页激活回调：由 main.js 注入，避免 ui-core 依赖 diag/sessions */
var diagActivate = null;
export function setDiagActivate(fn) { diagActivate = fn; }

function trackBasePct(idx) {
  return -(idx * (100 / TAB_NAMES.length));
}

function applyTab(i) {
  i = Math.max(0, Math.min(TAB_NAMES.length - 1, i));
  curIdx = i;
  var tab = TAB_NAMES[i];
  var track = $("mxTrack");
  if (track) {
    baseX = trackBasePct(i);
    track.style.transform = "translate3d(" + baseX + "%,0,0)";
  }
  var panels = document.querySelectorAll(".tab-panel");
  for (var k = 0; k < panels.length; k++) {
    var on = k === i;
    panels[k].classList.toggle("active", on);
    if (on) { panels[k].removeAttribute("aria-hidden"); panels[k].removeAttribute("inert"); }
    else { panels[k].setAttribute("aria-hidden", "true"); panels[k].setAttribute("inert", ""); }
  }
  var navs = document.querySelectorAll(".nav-item");
  for (var j = 0; j < navs.length; j++) {
    navs[j].classList.toggle("active", navs[j].getAttribute("data-tab") === tab);
  }
  state.tab = tab;
  if (typeof state.syncBackTop === "function") state.syncBackTop();
  syncNativeBackIntercept();
  clearSlideWait();
  if (tab === "diag") {
    afterSlide(function () {
      if (typeof diagActivate === "function") diagActivate();
    });
  }
}

export function initTabs() {
  applyTab(TAB_ORDER[state.tab] !== undefined ? TAB_ORDER[state.tab] : 0);
}

export function switchTab(tab) {
  if (TAB_ORDER[tab] === undefined || state.tab === tab) return;
  applyTab(TAB_ORDER[tab]);
}

function recalcBase() {
  syncViewportZoomFlags();
  var track = $("mxTrack");
  if (!track) return;
  baseX = trackBasePct(curIdx);
  track.style.transform = "translate3d(" + baseX + "%,0,0)";
}
window.addEventListener("resize", recalcBase);

export function bindSwipe() {
  var wrap = $("mxSwipe"), track = $("mxTrack");
  if (!wrap || !track) return;
  var N = TAB_NAMES.length, sx = 0, sy = 0, dx = 0, axis = null, dragging = false, raf2 = 0;
  function paint() {
    raf2 = 0;
    track.style.transform = "translate3d(calc(" + trackBasePct(curIdx) + "% + " + dx.toFixed(1) + "px),0,0)";
  }
  function sched() { if (!raf2) raf2 = requestAnimationFrame(paint); }
  wrap.addEventListener("touchstart", function (e) {
    if (state.subpage) return;
    if (state.pageSwipeMode === "off") return;
    if (e.touches.length !== 1) return;
    if (e.target && e.target.closest && e.target.closest('input[type="range"], [data-no-swipe]')) return;
    sx = e.touches[0].clientX; sy = e.touches[0].clientY;
    dx = 0; axis = null; dragging = true;
    track.classList.add("is-dragging");
    baseX = trackBasePct(curIdx);
    if (raf2) { cancelAnimationFrame(raf2); raf2 = 0; }
    track.style.transform = "translate3d(" + baseX + "%,0,0)";
  }, { passive: true });
  wrap.addEventListener("touchmove", function (e) {
    if (!dragging || e.touches.length !== 1) return;
    if (state.pageSwipeMode === "off") { dragging = false; return; }
    if (axis === "v") return;
    var z = (isFinite(state.uiZoom) && state.uiZoom > 0) ? state.uiZoom : 1;
    var mx = (e.touches[0].clientX - sx) / z, my = (e.touches[0].clientY - sy) / z;
    if (axis === null) {
      var amx = Math.abs(mx), amy = Math.abs(my);
      var crossLock = state.pageSwipeMode !== "normal";
      var minH = crossLock ? 11 : 6;
      var ratio = crossLock ? 1.32 : 1.0;
      if (amy > 6 && amy * ratio >= amx) { axis = "v"; return; }
      if (amx <= minH || amx < amy * ratio) return;
      axis = "h";
    }
    if (e.cancelable) e.preventDefault();
    var d = mx;
    if ((curIdx === 0 && d > 0) || (curIdx === N - 1 && d < 0)) d /= 3;
    dx = d; sched();
  }, { passive: false });
  function end() {
    if (!dragging) return;
    dragging = false; axis = null;
    if (raf2) { cancelAnimationFrame(raf2); raf2 = 0; }
    track.classList.remove("is-dragging");
    var activePanel = $("tab-" + TAB_NAMES[curIdx]);
    var w = (activePanel && activePanel.offsetWidth) || wrap.clientWidth || 360;
    var ratioTh = state.pageSwipeMode === "normal" ? 0.15 : 0.22;
    var capTh = state.pageSwipeMode === "normal" ? 68 : 96;
    var th = w ? Math.min(w * ratioTh, capTh) : 64;
    var next = curIdx;
    if (dx < -th && curIdx < N - 1) next = curIdx + 1;
    else if (dx > th && curIdx > 0) next = curIdx - 1;
    dx = 0;
    track.style.transform = "translate3d(" + trackBasePct(curIdx) + "%,0,0)";
    if (next !== curIdx) applyTab(next);
  }
  wrap.addEventListener("touchend", end, { passive: true });
  wrap.addEventListener("touchcancel", end, { passive: true });
}

/* 二级详情页屏幕边缘横移返回手势 + Android 14+ 原生预测性返回跟手微缩预览 */
function findActiveSubpageView() {
  if (!state.subpage) return null;
  return document.querySelector('.subpage-view[data-subpage="' + state.subpage + '"]:not([hidden])');
}

function clearSubpageInlineTransform(el) {
  if (!el) return;
  el.classList.remove("is-edge-swiping", "is-edge-rebound");
  el.style.transform = "";
  el.style.opacity = "";
}

export function bindEdgeBackSwipe() {
  var appEl = $("app");
  if (!appEl) return;
  var sx = 0, sy = 0, dx = 0, edgeSide = 0, axis = null, activeView = null;

  appEl.addEventListener("touchstart", function (e) {
    if (state.edgeBack === false || !state.subpage || overlayAnyOpen()) return;
    if (e.touches.length !== 1) return;
    if (e.target && e.target.closest && e.target.closest('input[type="range"], [data-no-swipe], .crop-canvas, #csvDetailSvg')) return;
    var x = e.touches[0].clientX;
    var vw = window.innerWidth || document.documentElement.clientWidth || 393;
    var z = (isFinite(state.uiZoom) && state.uiZoom > 0) ? state.uiZoom : 1;
    var leftZone = 44 * z;
    var rightZone = 34 * z;
    if (x <= leftZone) edgeSide = 1;
    else if (x >= vw - rightZone) edgeSide = -1;
    else return;
    var view = findActiveSubpageView();
    if (!view) { edgeSide = 0; return; }
    sx = x;
    sy = e.touches[0].clientY;
    dx = 0;
    axis = null;
    activeView = view;
  }, { passive: true });

  appEl.addEventListener("touchmove", function (e) {
    if (!activeView || !edgeSide || e.touches.length !== 1) return;
    if (axis === "v") return;
    var z = (isFinite(state.uiZoom) && state.uiZoom > 0) ? state.uiZoom : 1;
    var mx = (e.touches[0].clientX - sx) / z;
    var my = (e.touches[0].clientY - sy) / z;
    if (axis === null) {
      var amx = Math.abs(mx), amy = Math.abs(my);
      if (amy > 7 && amy >= amx) { axis = "v"; activeView = null; edgeSide = 0; return; }
      if (amx < 9 || amx < amy * 1.15) return;
      if ((edgeSide === 1 && mx < 0) || (edgeSide === -1 && mx > 0)) {
        axis = "v"; activeView = null; edgeSide = 0; return;
      }
      axis = "h";
      activeView.classList.remove("is-entering", "is-edge-rebound");
      activeView.classList.add("is-edge-swiping");
    }
    if (e.cancelable) e.preventDefault();
    var travel = edgeSide === 1 ? Math.max(0, mx) : Math.max(0, -mx);
    dx = travel;
    var w = activeView.clientWidth || 360;
    var prog = Math.min(1, travel / w);
    var shift = edgeSide === 1 ? travel : (travel * 0.55);
    var sc = state.predBack !== false ? (1 - prog * 0.05) : 1;
    activeView.style.transform = "translate3d(" + shift.toFixed(1) + "px, 0, 0) scale(" + sc.toFixed(4) + ")";
    activeView.style.opacity = String(Math.max(0.52, 1 - prog * 0.42));
  }, { passive: false });

  function finishEdgeSwipe() {
    if (!activeView) { edgeSide = 0; axis = null; return; }
    var view = activeView;
    var moved = dx;
    var wasHoriz = axis === "h";
    activeView = null;
    edgeSide = 0;
    axis = null;
    dx = 0;
    if (!wasHoriz) return;
    var w = view.clientWidth || 360;
    var th = Math.min(w * 0.21, 82);
    if (moved >= th) {
      clearSubpageInlineTransform(view);
      if (typeof hooks.requestSubpageBack === "function") {
        hooks.requestSubpageBack();
      }
    } else {
      view.classList.remove("is-edge-swiping");
      view.classList.add("is-edge-rebound");
      view.style.transform = "translate3d(0, 0, 0) scale(1)";
      view.style.opacity = "1";
      setTimeout(function () { clearSubpageInlineTransform(view); }, 230);
    }
  }

  appEl.addEventListener("touchend", finishEdgeSwipe, { passive: true });
  appEl.addEventListener("touchcancel", finishEdgeSwipe, { passive: true });
}

// Android WebView 对非 <a> 元素的 :active 不即时生效，补 is-pressed
(function bindNavPress() {
  var items = document.querySelectorAll(".nav-item");
  for (var i = 0; i < items.length; i++) {
    (function (btn) {
      function on() { btn.classList.add("is-pressed"); }
      function off() { btn.classList.remove("is-pressed"); }
      btn.addEventListener("pointerdown", on, { passive: true });
      ["pointerup", "pointercancel", "pointerleave", "blur"].forEach(function (t) {
        btn.addEventListener(t, off, { passive: true });
      });
    })(items[i]);
  }
})();

export function tryFullscreen() {
  try {
    if (document.fullscreenElement) return;
    var el = document.documentElement;
    if (!el.requestFullscreen) return;
    var pr = el.requestFullscreen({ navigationUI: "hide" });
    if (pr && pr.catch) pr.catch(function () {});
  } catch (e) {}
}

function isResolvedDarkTheme() {
  var root = document.documentElement;
  var mode = root ? (root.getAttribute("data-theme") || "auto") : "auto";
  var prefersDark = !!(typeof window !== "undefined" && window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches);
  return mode === "dark" || (mode !== "light" && prefersDark);
}

var uiPrefsSyncTimer = 0;
export function collectUiPrefsSnapshot() {
  var out = {
    v: 3,
    uiStyle: readUiPref(UI_STYLE_KEY, "miuix"),
    themeMode: readUiPref(UI_THEME_KEY, "auto"),
    amoledDark: readUiPref("mht_amoled_dark", "0"),
    accent: readUiPref(ACCENT_KEY, TEMPO_MINT_LIGHT),
    themePreset: readUiPref(UI_THEME_PRESET_KEY, UI_THEME_PRESET_DEFAULT),
    subcardStyle: readUiPref(UI_SUBCARD_STYLE_KEY, "pearl"),
    predBack: readUiPref(UI_PRED_BACK_KEY, "1"),
    edgeBack: readUiPref(UI_EDGE_BACK_KEY, "1"),
    pageSwipeMode: readUiPref(UI_PAGE_SWIPE_KEY, "cross_lock"),
    uiZoom: readUiPref(UI_ZOOM_KEY, "100"),
    ignoreHomeWarn: readUiPref(UI_IGNORE_WARN_KEY, "0"),
    fontScaleMode: readUiPref(UI_FONT_SCALE_KEY, "system"),
    uiDensity: readUiPref(UI_DENSITY_KEY, "expert")
  };
  try {
    var fRaw = readUiPref(UI_FAVORITES_KEY, "");
    if (fRaw) out.favorites = JSON.parse(fRaw);
  } catch (e) {}
  try {
    var hRaw = readUiPref(UI_HOME_CONFIG_KEY, "");
    if (hRaw) out.homeConfig = JSON.parse(hRaw);
  } catch (e) {}
  try {
    var cRaw = readUiPref(UI_THEME_COMBOS_KEY, "");
    if (cRaw) out.themeCombos = JSON.parse(cRaw);
  } catch (e) {}
  return out;
}

export function scheduleUiPrefsSync() {
  if (!hasKsu()) return;
  if (uiPrefsSyncTimer) clearTimeout(uiPrefsSyncTimer);
  uiPrefsSyncTimer = setTimeout(function () {
    uiPrefsSyncTimer = 0;
    writeModuleUiPrefs(collectUiPrefsSnapshot()).catch(function () {});
  }, 350);
}

export function applyThemeMode(mode, notify, skipSync) {
  var next = (mode === "light" || mode === "dark") ? mode : "auto";
  if (next === "auto") document.documentElement.removeAttribute("data-theme");
  else document.documentElement.setAttribute("data-theme", next);
  writeUiPref(UI_THEME_KEY, next);

  var segs = document.querySelectorAll(".theme-seg-btn");
  for (var i = 0; i < segs.length; i++) {
    var on = segs[i].getAttribute("data-theme-mode") === next;
    segs[i].classList.toggle("active", on);
    segs[i].setAttribute("aria-pressed", on ? "true" : "false");
  }
  if (notify) {
    toast(next === "auto" ? "已跟随系统外观" : (next === "dark" ? "已切换到暗色主题" : "已切换到亮色主题"));
  }
  refreshAccentForTheme();
  syncNativeSystemBars();
  if (!skipSync) scheduleUiPrefsSync();
  try { window.dispatchEvent(new CustomEvent("mht:appearance-change")); } catch (e) {}
}

/* AMOLED 状态唯一入口：键、DOM 类、开关、壁纸缓存与系统栏同步一次完成 */
export function applyAmoledDark(on, opts) {
  opts = opts || {};
  var isOn = !!on;
  writeUiPref("mht_amoled_dark", isOn ? "1" : "0");
  var root = document.documentElement;
  if (root) root.classList.toggle("amoled-dark", isOn);
  setSwitch("amoledDarkSwitch", isOn);
  if (typeof hooks.onAmoledApplied === "function") {
    try { hooks.onAmoledApplied(isOn); } catch (e) {}
  }
  syncNativeSystemBars();
  if (!opts.skipSync) scheduleUiPrefsSync();
}

/* APK 壳系统状态栏/导航栏底色与亮暗图标实时同步（特性探测；KSU 原生 WebUI 无此接口时静默跳过） */
export function syncNativeSystemBars() {
  try {
    var ksu = window.ksu;
    if (!ksu || typeof ksu.syncSystemBars !== "function") return;
    var root = document.documentElement;
    var isDark = isResolvedDarkTheme();
    var isAmoled = root.classList.contains("amoled-dark");
    ksu.syncSystemBars(!!isDark, !!isAmoled);
  } catch (e) {}
}

export function initTheme() {
  var saved = "auto";
  saved = readUiPref(UI_THEME_KEY, "auto");
  applyThemeMode(saved, false, true);
  try {
    if (window.matchMedia) {
      var mq = window.matchMedia("(prefers-color-scheme: dark)");
      var onScheme = function () {
        refreshAccentForTheme();
        syncNativeSystemBars();
      };
      if (mq.addEventListener) mq.addEventListener("change", onScheme);
      else if (mq.addListener) mq.addListener(onScheme);
    }
    window.addEventListener("mht:appearance-change", function () { syncNativeSystemBars(); });
  } catch (e) {}

  var segs = document.querySelectorAll(".theme-seg-btn");
  for (var i = 0; i < segs.length; i++) {
    segs[i].addEventListener("click", function () {
      applyThemeMode(this.getAttribute("data-theme-mode"), true);
    });
  }

  // 顶栏已移除快速切换按钮，亮暗仅由设置页分段控件控制
}

function getUiStyle() {
  var s = document.documentElement.getAttribute("data-ui-style");
  return UI_STYLE_ORDER.indexOf(s) >= 0 ? s : "miuix";
}

export function applyUiStyle(style, notify, skipSync) {
  var next = UI_STYLE_ORDER.indexOf(style) >= 0 ? style : "miuix";
  document.documentElement.setAttribute("data-ui-style", next);
  writeUiPref(UI_STYLE_KEY, next);
  try { window.dispatchEvent(new Event("resize")); } catch (e) {}

  var segs = document.querySelectorAll(".style-seg-btn[data-ui-style]");
  for (var i = 0; i < segs.length; i++) {
    var on = segs[i].getAttribute("data-ui-style") === next;
    segs[i].classList.toggle("active", on);
    segs[i].setAttribute("aria-pressed", on ? "true" : "false");
  }

  if (notify) toast("界面风格：" + UI_STYLE_LABELS[next]);
  syncNativeSystemBars();
  syncBottomSafePad();
  if (!skipSync) scheduleUiPrefsSync();
  try { window.dispatchEvent(new CustomEvent("mht:appearance-change")); } catch (e) {}
}

export function initUiStyle() {
  var segs = document.querySelectorAll(".style-seg-btn[data-ui-style]");
  for (var i = 0; i < segs.length; i++) {
    segs[i].addEventListener("click", function () {
      applyUiStyle(this.getAttribute("data-ui-style"), true);
    });
  }
  // 顶栏已移除快速切换按钮，风格仅由设置页分段控件控制
  applyUiStyle(getUiStyle(), false, true);
}

// ---- 强调色与 2A「萤律青」招牌主题方案 ----
// 双风格共用同一强调色偏好，写入 CSS 变量 --mx-primary 系列；深色亮底按钮强制配深色字。
function isHexColor(v) {
  return typeof v === "string" && /^#[0-9a-fA-F]{6}$/.test(v);
}

function hexToRgb(hex) {
  return {
    r: parseInt(hex.slice(1, 3), 16),
    g: parseInt(hex.slice(3, 5), 16),
    b: parseInt(hex.slice(5, 7), 16)
  };
}

// 按 WCAG 相对亮度选择白字或深色字，保证按钮文字对比度 >= 4.5:1
function readableOn(hex) {
  var c = hexToRgb(hex);
  var lum = (0.299 * c.r + 0.587 * c.g + 0.114 * c.b) / 255;
  return lum > 0.56 ? "#0b1a1e" : "#ffffff";
}

function mixRgbWithWhite(hex, ratio) {
  var c = hexToRgb(hex);
  var r = Math.round(c.r * ratio + 255 * (1 - ratio));
  var g = Math.round(c.g * ratio + 255 * (1 - ratio));
  var b = Math.round(c.b * ratio + 255 * (1 - ratio));
  var toHex = function (n) { var s = Math.max(0, Math.min(255, n)).toString(16); return s.length === 1 ? "0" + s : s; };
  return "#" + toHex(r) + toHex(g) + toHex(b);
}

function syncPresetButtons(presetId) {
  var pBtns = document.querySelectorAll(".theme-preset-btn[data-theme-preset]");
  for (var i = 0; i < pBtns.length; i++) {
    var on = pBtns[i].getAttribute("data-theme-preset") === presetId;
    pBtns[i].classList.toggle("active", on);
    pBtns[i].setAttribute("aria-pressed", on ? "true" : "false");
  }
}

function isTempoMintHex(hex) {
  var h = String(hex || "").toLowerCase();
  return h === TEMPO_MINT_LIGHT || h === TEMPO_MINT_DARK || h === "#0b6b68" || h === "#5ce6cc";
}

function resolveSavedThemePreset() {
  var rawPreset = "";
  try { rawPreset = localStorage.getItem(UI_THEME_PRESET_KEY) || ""; } catch (e) {}
  if (rawPreset === "tempo_mint") return "tempo_mint";
  if (rawPreset === "default") return "default";
  var rawAccent = "";
  try { rawAccent = (localStorage.getItem(ACCENT_KEY) || "").toLowerCase(); } catch (e) {}
  if (rawAccent && isHexColor(rawAccent) && !isTempoMintHex(rawAccent)) {
    return "default";
  }
  return UI_THEME_PRESET_DEFAULT;
}

function refreshAccentForTheme() {
  var preset = resolveSavedThemePreset();
  if (preset === "tempo_mint") {
    applyThemePreset("tempo_mint", false, true);
  } else {
    applyAccent(getAccent(), false, true);
  }
}

export function applyThemePreset(presetId, notify, skipSync) {
  var pid = presetId === "default" ? "default" : "tempo_mint";
  state.themePreset = pid;
  writeUiPref(UI_THEME_PRESET_KEY, pid);
  var root = document.documentElement;
  if (pid === "tempo_mint") {
    root.setAttribute("data-theme-preset", "tempo_mint");
    var dark = isResolvedDarkTheme();
    var effHex = dark ? TEMPO_MINT_DARK : TEMPO_MINT_LIGHT;
    var c = hexToRgb(effHex);
    root.style.setProperty("--accent-base", effHex);
    root.style.setProperty("--accent-rgb", c.r + "," + c.g + "," + c.b);
    root.style.setProperty("--md-primary", effHex);
    root.style.setProperty("--md-on-primary", dark ? "#061830" : "#ffffff");
    root.style.setProperty("--mx-on-primary", dark ? "#061830" : "#ffffff");
    writeUiPref(ACCENT_KEY, TEMPO_MINT_LIGHT);
    syncPresetButtons("tempo_mint");
    var sws = document.querySelectorAll(".accent-swatch[data-accent]");
    for (var i = 0; i < sws.length; i++) {
      var isMint = isTempoMintHex(sws[i].getAttribute("data-accent"));
      sws[i].classList.toggle("active", isMint);
      sws[i].setAttribute("aria-pressed", isMint ? "true" : "false");
    }
    var picker = $("accentColor");
    if (picker) picker.value = effHex;
    var hexIn = $("accentHex");
    if (hexIn && document.activeElement !== hexIn) hexIn.value = effHex.toUpperCase();
    var tip = $("accentTip");
    if (tip) {
      tip.textContent = "已启用默认招牌主题「萤律青」：亮色流萤晴空翡翠金（#0EA8A6）/ 深色琉璃宝蓝蝶翼（#4AE6FF），不覆盖保护语义色。";
    }
    if (notify) toast("已切换主题方案：萤律青");
    if (!skipSync) scheduleUiPrefsSync();
    try { window.dispatchEvent(new CustomEvent("mht:appearance-change")); } catch (e) {}
    return;
  }
  root.removeAttribute("data-theme-preset");
  syncPresetButtons("default");
  applyAccent(ACCENT_DEFAULT, notify, skipSync);
}

export function applyAccent(hex, notify, skipSync) {
  var next = isHexColor(hex) ? hex.toLowerCase() : ACCENT_DEFAULT;
  var isMintHex = isTempoMintHex(next);
  if (isMintHex && !skipSync) {
    applyThemePreset("tempo_mint", notify, skipSync);
    return;
  }
  var root = document.documentElement;
  if (!isMintHex) {
    root.removeAttribute("data-theme-preset");
    state.themePreset = "default";
    writeUiPref(UI_THEME_PRESET_KEY, "default");
    syncPresetButtons(next === ACCENT_DEFAULT ? "default" : "");
  }
  var c = hexToRgb(next);
  var dark = isResolvedDarkTheme();
  var btnBgForContrast = dark ? mixRgbWithWhite(next, 0.72) : next;
  var onPrimary = readableOn(btnBgForContrast);

  root.style.setProperty("--accent-base", next);
  root.style.setProperty("--accent-rgb", c.r + "," + c.g + "," + c.b);
  root.style.setProperty("--md-primary", dark ? btnBgForContrast : next);
  root.style.setProperty("--md-on-primary", onPrimary);
  root.style.setProperty("--mx-on-primary", onPrimary);

  writeUiPref(ACCENT_KEY, next);

  var sws = document.querySelectorAll(".accent-swatch[data-accent]");
  for (var i = 0; i < sws.length; i++) {
    var on = String(sws[i].getAttribute("data-accent")).toLowerCase() === next;
    sws[i].classList.toggle("active", on);
    sws[i].setAttribute("aria-pressed", on ? "true" : "false");
  }
  var picker = $("accentColor");
  if (picker && picker.value.toLowerCase() !== next) picker.value = next;
  var hexIn = $("accentHex");
  if (hexIn && document.activeElement !== hexIn) hexIn.value = next.toUpperCase();
  var tip = $("accentTip");
  if (tip) {
    tip.textContent = next === ACCENT_DEFAULT
      ? "点击色块快速切换，也可用取色器或输入 #RRGGBB 自定义；当前使用默认蓝。"
      : "点击色块快速切换，也可用取色器或输入 #RRGGBB 自定义；当前 " + next.toUpperCase() + "。";
  }

  if (notify) toast("强调色已更新：" + next.toUpperCase());
  if (!skipSync) scheduleUiPrefsSync();
  try { window.dispatchEvent(new CustomEvent("mht:appearance-change")); } catch (e) {}
}

function getAccent() {
  var v = "";
  v = readUiPref(ACCENT_KEY, "");
  return isHexColor(v) ? v.toLowerCase() : ACCENT_DEFAULT;
}

export function initAccent() {
  var sws = document.querySelectorAll(".accent-swatch[data-accent]");
  for (var i = 0; i < sws.length; i++) {
    sws[i].addEventListener("click", function () {
      var val = this.getAttribute("data-accent");
      if (isTempoMintHex(val)) {
        applyThemePreset("tempo_mint", true);
      } else {
        applyAccent(val, true);
      }
    });
  }

  var presetBtns = document.querySelectorAll(".theme-preset-btn[data-theme-preset]");
  for (var pi = 0; pi < presetBtns.length; pi++) {
    presetBtns[pi].addEventListener("click", function () {
      applyThemePreset(this.getAttribute("data-theme-preset"), true);
    });
  }

  onEl("accentApplyBtn", "click", function () {
    var hexIn = $("accentHex");
    var raw = hexIn ? String(hexIn.value || "").trim() : "";
    if (raw && raw.charAt(0) !== "#") raw = "#" + raw;
    if (!isHexColor(raw)) {
      toast("请输入有效的 #RRGGBB 颜色值");
      if (hexIn) hexIn.focus();
      return;
    }
    applyAccent(raw, true);
  });

  onEl("accentResetBtn", "click", function () { applyThemePreset("tempo_mint", true); });

  onEl("accentColor", "input", function () { applyAccent(this.value, false); });

  var hexIn = $("accentHex");
  if (hexIn) {
    hexIn.addEventListener("keydown", function (e) {
      if (e.key === "Enter") { e.preventDefault(); if ($("accentApplyBtn")) $("accentApplyBtn").click(); }
    });
  }

  var savedPreset = resolveSavedThemePreset();
  if (savedPreset === "tempo_mint") {
    applyThemePreset("tempo_mint", false, true);
  } else {
    syncPresetButtons(getAccent() === ACCENT_DEFAULT ? "default" : "");
    applyAccent(getAccent(), false, true);
  }
}

export function syncViewportZoomFlags() {
  var root = typeof document !== "undefined" ? document.documentElement : null;
  if (!root || typeof root.setAttribute !== "function") return;
  var z = (state.uiZoom && isFinite(state.uiZoom) && state.uiZoom > 0) ? state.uiZoom : 1;
  var effFont = computeEffectiveFontScale(state.fontScaleMode || "system", state.hostFontScale);
  var rawW = (typeof window !== "undefined" && window.innerWidth > 0)
    ? window.innerWidth
    : (root.clientWidth > 0 ? root.clientWidth : 393);
  var effW = rawW / z;
  if (effW <= 390) root.setAttribute("data-compact-390", "1");
  else if (typeof root.removeAttribute === "function") root.removeAttribute("data-compact-390");
  if (effW <= 360) root.setAttribute("data-compact-360", "1");
  else if (typeof root.removeAttribute === "function") root.removeAttribute("data-compact-360");
  root.setAttribute("data-font-scale-large", effFont >= 1.15 ? "1" : "0");
}

/* ================= V3.4.0 F11：四档字号缩放与双密度控制 ================= */
export function applyFontScaleMode(mode, notify, skipSync) {
  var next = (mode === "100" || mode === "115" || mode === "130") ? mode : "system";
  state.fontScaleMode = next;
  writeUiPref(UI_FONT_SCALE_KEY, next);
  var eff = computeEffectiveFontScale(next, state.hostFontScale);
  var root = document.documentElement;
  if (root) {
    root.setAttribute("data-font-scale-mode", next);
    if (root.style && typeof root.style.setProperty === "function") {
      root.style.setProperty("--ui-font-scale", String(eff));
    }
  }
  syncViewportZoomFlags();
  var btns = document.querySelectorAll(".font-scale-btn[data-font-scale]");
  for (var i = 0; i < btns.length; i++) {
    var on = btns[i].getAttribute("data-font-scale") === next;
    btns[i].classList.toggle("active", on);
    btns[i].setAttribute("aria-pressed", on ? "true" : "false");
  }
  var tip = $("fontScaleTip");
  if (tip) {
    var pct = Math.round(eff * 100);
    tip.textContent = next === "system"
      ? ("当前跟随系统字号（实测比例 " + pct + "%，已防止 WebView 二次叠加放大）。")
      : ("当前固定字号比例 " + pct + "%；窄屏大字下自动折行并切换单列防裁切。");
  }
  syncBottomSafePad();
  if (notify) {
    toast(next === "system" ? "字号已设为跟随系统" : ("字号已设为 " + next + "%"));
  }
  if (!skipSync) scheduleUiPrefsSync();
}

export function initFontScale() {
  var f = getShellFeatures();
  state.hostFontScale = (f && isFinite(f.hostFontScale) && f.hostFontScale > 0) ? f.hostFontScale : 1.0;
  var saved = readUiPref(UI_FONT_SCALE_KEY, "system");
  applyFontScaleMode(saved, false, true);

  var btns = document.querySelectorAll(".font-scale-btn[data-font-scale]");
  for (var i = 0; i < btns.length; i++) {
    btns[i].addEventListener("click", function () {
      applyFontScaleMode(this.getAttribute("data-font-scale"), true);
    });
  }

  /* APK V2.5.3 系统字号变更回调（实时刷新「跟随系统」缩放因子） */
  window.__onHostFontScaleChange = function (scale) {
    var n = Number(scale);
    if (!isFinite(n) || n <= 0) return;
    state.hostFontScale = n;
    if (state.fontScaleMode === "system") {
      applyFontScaleMode("system", false, true);
    }
  };
}

export function applyUiDensity(mode, notify, skipSync) {
  var next = mode === "simple" ? "simple" : "expert";
  state.uiDensity = next;
  writeUiPref(UI_DENSITY_KEY, next);
  if (document.documentElement) {
    document.documentElement.setAttribute("data-density", next);
  }
  var btns = document.querySelectorAll(".density-seg-btn[data-density]");
  for (var i = 0; i < btns.length; i++) {
    var on = btns[i].getAttribute("data-density") === next;
    btns[i].classList.toggle("active", on);
    btns[i].setAttribute("aria-pressed", on ? "true" : "false");
  }
  var tip = $("densityTip");
  if (tip) {
    tip.textContent = next === "simple"
      ? "简洁模式：收敛纯技术细节与长段指引，保护告警与失败回执始终保持可见。"
      : "专家模式（默认）：完整呈现首页四宫格遥测、功能落地总览与详细技术参数。";
  }
  if (notify) {
    toast(next === "simple" ? "已切换为简洁模式" : "已切换为专家模式");
  }
  if (!skipSync) scheduleUiPrefsSync();
  try { window.dispatchEvent(new CustomEvent("mht:density-change", { detail: { density: next } })); } catch (e) {}
}

export function initDensity() {
  var saved = readUiPref(UI_DENSITY_KEY, "expert");
  applyUiDensity(saved, false, true);
  var btns = document.querySelectorAll(".density-seg-btn[data-density]");
  for (var i = 0; i < btns.length; i++) {
    btns[i].addEventListener("click", function () {
      applyUiDensity(this.getAttribute("data-density"), true);
    });
  }
}

export function applySubcardStyle(mode, notify, skipSync) {
  var next = mode === "immersive" ? "immersive" : "pearl";
  state.subcardStyle = next;
  writeUiPref(UI_SUBCARD_STYLE_KEY, next);
  var root = document.documentElement;
  if (root) {
    if (next === "immersive") root.setAttribute("data-subcard-style", "immersive");
    else root.removeAttribute("data-subcard-style");
  }
  var btns = document.querySelectorAll(".subcard-style-btn[data-subcard-style]");
  for (var i = 0; i < btns.length; i++) {
    var on = btns[i].getAttribute("data-subcard-style") === next;
    btns[i].classList.toggle("active", on);
    btns[i].setAttribute("aria-pressed", on ? "true" : "false");
  }
  if (notify) {
    toast(next === "immersive" ? "小卡风格：沉浸融合（融入大卡渐变）" : "小卡风格：白底描边（默认）");
  }
  if (!skipSync) scheduleUiPrefsSync();
  try { window.dispatchEvent(new CustomEvent("mht:appearance-change")); } catch (e) {}
}

export function initSubcardStyle() {
  var saved = readUiPref(UI_SUBCARD_STYLE_KEY, "pearl");
  applySubcardStyle(saved, false, true);
  var btns = document.querySelectorAll(".subcard-style-btn[data-subcard-style]");
  for (var i = 0; i < btns.length; i++) {
    btns[i].addEventListener("click", function () {
      applySubcardStyle(this.getAttribute("data-subcard-style"), true);
    });
  }
}

/* ================= 交互与手势 + 全局界面缩放 + 无视主页警告 ================= */
function syncZoomSliderRatio(pct) {
  var inp = $("uiZoomRange");
  if (!inp) return;
  if (String(inp.value) !== String(pct)) inp.value = String(pct);
  var ratio = Math.max(0, Math.min(1, (pct - 75) / 50)).toFixed(4);
  inp.style.setProperty("--range-ratio", ratio);
  if (inp.parentElement && inp.parentElement.style) {
    inp.parentElement.style.setProperty("--range-ratio", ratio);
  }
}

export function applyPredBack(on, notify, skipSync) {
  var flag = on !== false && on !== "0" && on !== 0;
  state.predBack = flag;
  writeUiPref(UI_PRED_BACK_KEY, flag ? "1" : "0");
  setSwitch("predBackSwitch", flag);
  syncNativeBackIntercept();
  if (notify) toast(flag ? "已开启预测性返回手势" : "已关闭预测性返回手势");
  if (!skipSync) scheduleUiPrefsSync();
}

export function applyEdgeBack(on, notify, skipSync) {
  var flag = on !== false && on !== "0" && on !== 0;
  state.edgeBack = flag;
  writeUiPref(UI_EDGE_BACK_KEY, flag ? "1" : "0");
  setSwitch("edgeBackSwitch", flag);
  if (notify) toast(flag ? "已开启边缘横移返回手势" : "已关闭边缘横移返回手势");
  if (!skipSync) scheduleUiPrefsSync();
}

export function applyPageSwipeMode(mode, notify, skipSync) {
  var next = (mode === "normal" || mode === "off") ? mode : "cross_lock";
  state.pageSwipeMode = next;
  writeUiPref(UI_PAGE_SWIPE_KEY, next);
  var labelEl = $("pageSwipeModeVal");
  if (labelEl) labelEl.textContent = PAGE_SWIPE_LABELS[next] || "跨轴拦截";
  if (notify) toast("页面切换手势：" + (PAGE_SWIPE_LABELS[next] || "跨轴拦截"));
  if (!skipSync) scheduleUiPrefsSync();
}

export function applyUiZoom(pctRaw, notify, skipSync) {
  var n = Math.round(Number(pctRaw) / 5) * 5;
  if (!isFinite(n) || n < 75 || n > 125) n = 100;
  var z = n / 100;
  state.uiZoom = z;
  writeUiPref(UI_ZOOM_KEY, String(n));
  var root = document.documentElement;
  if (root && root.style) {
    root.style.setProperty("--ui-zoom", String(z));
    root.style.zoom = n === 100 ? "" : String(z);
  }
  var valEl = $("uiZoomVal");
  if (valEl) valEl.textContent = n + "%";
  syncZoomSliderRatio(n);
  recalcBase();
  syncBottomSafePad();
  if (notify) toast("界面缩放已设为 " + n + "%");
  if (!skipSync) scheduleUiPrefsSync();
}

export function applyIgnoreHomeWarn(on, notify, skipSync) {
  var flag = on === true || on === "1" || on === 1;
  state.ignoreHomeWarn = flag;
  writeUiPref(UI_IGNORE_WARN_KEY, flag ? "1" : "0");
  var root = document.documentElement;
  if (root) {
    if (flag) root.setAttribute("data-ignore-home-warn", "1");
    else root.removeAttribute("data-ignore-home-warn");
  }
  setSwitch("ignoreHomeWarnSwitch", flag);
  if (notify) {
    toast(flag ? "已隐藏主页警告横幅（诊断页仍可查看）" : "已恢复显示主页警告提示");
  }
  if (!skipSync) scheduleUiPrefsSync();
  try { window.dispatchEvent(new CustomEvent("mht:home-warn-change", { detail: { ignore: flag } })); } catch (e) {}
}

export function initInteractionGestures() {
  applyPredBack(readUiPref(UI_PRED_BACK_KEY, "1") !== "0", false, true);
  applyEdgeBack(readUiPref(UI_EDGE_BACK_KEY, "1") !== "0", false, true);
  applyPageSwipeMode(readUiPref(UI_PAGE_SWIPE_KEY, "cross_lock"), false, true);
  applyUiZoom(readUiPref(UI_ZOOM_KEY, "100"), false, true);
  applyIgnoreHomeWarn(readUiPref(UI_IGNORE_WARN_KEY, "0") === "1", false, true);

  onEl("predBackSwitch", "click", function () {
    applyPredBack(!state.predBack, true);
  });
  onEl("edgeBackSwitch", "click", function () {
    applyEdgeBack(!state.edgeBack, true);
  });
  onEl("ignoreHomeWarnSwitch", "click", function () {
    applyIgnoreHomeWarn(!state.ignoreHomeWarn, true);
  });
  onEl("pageSwipeModeBtn", "click", function () {
    openOptionSheet({
      title: "页面切换手势",
      subtitle: "设置底部 5 个主页之间的左右滑动翻页方式",
      triggerId: "pageSwipeModeBtn",
      current: state.pageSwipeMode || "cross_lock",
      options: [
        { value: "cross_lock", label: "跨轴拦截", badge: "推荐", desc: "严格区分上下滚动与左右滑页，刷列表不误切页" },
        { value: "normal", label: "灵敏滑动", desc: "降低触发阈值与横向角度限制，单手轻拨即可翻页" },
        { value: "off", label: "关闭手势", desc: "禁用左右滑动翻页，仅点击底部导航栏切换" }
      ],
      onSelect: function (val) { applyPageSwipeMode(val, true); }
    });
  });
  onEl("uiZoomQuickBtn", "click", function () {
    openOptionSheet({
      title: "界面缩放",
      subtitle: "调整全局显示比例（卡片、图标与排版同步等比缩放）",
      triggerId: "uiZoomQuickBtn",
      current: String(Math.round((state.uiZoom || 1) * 100)),
      options: [
        { value: "80", label: "80%", desc: "紧凑高密度视野，一屏呈现更多卡片" },
        { value: "85", label: "85%", desc: "偏紧凑显示比例" },
        { value: "90", label: "90%", desc: "适度微缩显示比例" },
        { value: "95", label: "95%", desc: "轻微紧凑比例" },
        { value: "100", label: "100%", badge: "默认", desc: "标准原始界面比例" },
        { value: "110", label: "110%", desc: "适度放大全局界面与控件" },
        { value: "120", label: "120%", desc: "大尺寸全局界面与触控热区" }
      ],
      onSelect: function (val) { applyUiZoom(val, true); }
    });
  });
  var zoomRange = $("uiZoomRange");
  if (zoomRange) {
    zoomRange.addEventListener("input", function () {
      applyUiZoom(this.value, false, true);
    });
    zoomRange.addEventListener("change", function () {
      applyUiZoom(this.value, true, false);
    });
  }

  /* Android 14+ 原生 OnBackAnimationCallback 侧滑跟手预览回调 */
  function findPredictiveTarget() {
    var openSheet = document.querySelector(".mx-sheet-layer.is-open .mx-sheet.is-in");
    if (openSheet) return openSheet;
    var openDlg = document.querySelector(".modal-backdrop:not([hidden]) .miuix-dialog, .modal-backdrop:not([hidden]) .csv-modal-sheet");
    if (openDlg) return openDlg;
    return findActiveSubpageView();
  }
  window.__menghuaSyncBackState = syncNativeBackIntercept;
  window.__onPredictiveBackProgress = function (progress, edge) {
    if (state.predBack === false) return;
    var el = findPredictiveTarget();
    if (!el) return;
    var p = Math.max(0, Math.min(1, Number(progress) || 0));
    var sign = Number(edge) === 1 ? -1 : 1;
    var tx = sign * p * 26;
    var sc = 1 - p * 0.055;
    el.classList.add("is-edge-swiping");
    el.style.transform = "translate3d(" + tx.toFixed(1) + "px, 0, 0) scale(" + sc.toFixed(4) + ")";
  };
  window.__onPredictiveBackCancel = function () {
    var el = findPredictiveTarget();
    if (!el) return;
    el.classList.remove("is-edge-swiping");
    el.classList.add("is-edge-rebound");
    el.style.transform = "";
    el.style.opacity = "";
    setTimeout(function () { el.classList.remove("is-edge-rebound"); }, 220);
  };
  window.__onPredictiveBackReset = function () {
    var el = findPredictiveTarget();
    if (!el) return;
    clearSubpageInlineTransform(el);
  };
}

/* 跨 APK 包名（com.menghua.ace5pro -> com.menghua.tempo）首次启动自动从模块 logs/.ui_prefs.json 回填偏好 */
export async function syncUiPrefsFromModule() {
  if (!hasKsu()) return false;
  if (readUiPref(UI_PREFS_MIGRATED_KEY, "") === "1") return false;
  var res = await readModuleUiPrefs();
  if (!res || !res.ok) return false;
  writeUiPref(UI_PREFS_MIGRATED_KEY, "1");
  if (!res.exists || !res.prefs) {
    scheduleUiPrefsSync();
    return false;
  }
  var p = res.prefs;
  if (p.uiStyle === "miuix" || p.uiStyle === "material") applyUiStyle(p.uiStyle, false, true);
  if (p.themeMode === "auto" || p.themeMode === "light" || p.themeMode === "dark") applyThemeMode(p.themeMode, false, true);
  if (p.amoledDark === "1" || p.amoledDark === "0") applyAmoledDark(p.amoledDark === "1", { skipSync: true });
  var isLegacyDefaultOnly = (!p.v || Number(p.v) < 3) && p.themePreset === "default" && String(p.accent || "").toLowerCase() === ACCENT_DEFAULT;
  if (p.themePreset === "tempo_mint" || isLegacyDefaultOnly || isTempoMintHex(p.accent)) {
    applyThemePreset("tempo_mint", false, true);
  } else if (typeof p.accent === "string" && isHexColor(p.accent)) {
    applyAccent(p.accent, false, true);
  }
  if (p.fontScaleMode === "system" || p.fontScaleMode === "100" || p.fontScaleMode === "115" || p.fontScaleMode === "130") {
    applyFontScaleMode(p.fontScaleMode, false, true);
  }
  if (p.uiDensity === "simple" || p.uiDensity === "expert") {
    applyUiDensity(p.uiDensity, false, true);
  }
  if (p.subcardStyle === "pearl" || p.subcardStyle === "immersive") {
    applySubcardStyle(p.subcardStyle, false, true);
  }
  if (p.predBack === "1" || p.predBack === "0") {
    applyPredBack(p.predBack === "1", false, true);
  }
  if (p.edgeBack === "1" || p.edgeBack === "0") {
    applyEdgeBack(p.edgeBack === "1", false, true);
  }
  if (p.pageSwipeMode === "cross_lock" || p.pageSwipeMode === "normal" || p.pageSwipeMode === "off") {
    applyPageSwipeMode(p.pageSwipeMode, false, true);
  }
  if (p.uiZoom) {
    applyUiZoom(p.uiZoom, false, true);
  }
  if (p.ignoreHomeWarn === "1" || p.ignoreHomeWarn === "0") {
    applyIgnoreHomeWarn(p.ignoreHomeWarn === "1", false, true);
  }
  if (Array.isArray(p.favorites)) {
    writeUiPref(UI_FAVORITES_KEY, JSON.stringify(p.favorites));
    state.favorites = p.favorites;
  }
  if (p.homeConfig && typeof p.homeConfig === "object") {
    writeUiPref(UI_HOME_CONFIG_KEY, JSON.stringify(p.homeConfig));
    state.homeConfig = p.homeConfig;
  }
  if (Array.isArray(p.themeCombos)) {
    writeUiPref(UI_THEME_COMBOS_KEY, JSON.stringify(p.themeCombos));
    state.themeCombos = p.themeCombos;
  }
  return true;
}

/* ================= V3.4.0 5A U12：动态保存栏高度 + 软键盘可见区留白追踪 ================= */
export function syncBottomSafePad() {
  var root = document.documentElement;
  if (!root || !root.style || typeof root.style.setProperty !== "function") return;
  var sb = $("saveBar");
  var sbH = 0;
  var z = (state.uiZoom && isFinite(state.uiZoom) && state.uiZoom > 0) ? state.uiZoom : 1;
  if (sb && root.classList && root.classList.contains("has-save-bar")) {
    var rect = typeof sb.getBoundingClientRect === "function" ? sb.getBoundingClientRect() : null;
    var measured = (rect && rect.height) ? Math.ceil(rect.height) : (sb.offsetHeight || 68);
    sbH = Math.max(60, Math.ceil(measured / z));
  }
  root.style.setProperty("--save-bar-h", sbH + "px");

  var kbInset = 0;
  try {
    if (typeof window !== "undefined" && window.visualViewport) {
      var vv = window.visualViewport;
      var diff = Math.round((window.innerHeight || 0) - (vv.height || 0) - (vv.offsetTop || 0));
      if (diff > 60) kbInset = Math.round(diff / z);
    }
  } catch (e) {}
  root.style.setProperty("--kb-inset", kbInset + "px");
}

export function bindBottomSafePadWatchers() {
  syncBottomSafePad();
  window.addEventListener("resize", syncBottomSafePad, { passive: true });
  try {
    if (window.visualViewport) {
      window.visualViewport.addEventListener("resize", syncBottomSafePad, { passive: true });
      window.visualViewport.addEventListener("scroll", syncBottomSafePad, { passive: true });
    }
  } catch (e) {}
  document.addEventListener("focusin", function (e) {
    var t = e && e.target;
    if (!t || (t.tagName !== "INPUT" && t.tagName !== "TEXTAREA")) return;
    setTimeout(function () {
      syncBottomSafePad();
      if (typeof t.scrollIntoView === "function") {
        try { t.scrollIntoView({ block: "nearest", behavior: "smooth" }); } catch (err) {}
      }
    }, 180);
  });
}

/* ================= V3.4.0 5A：四态原子组件与就近字段提示辅助器（仅使用安全 DOM API） ================= */
export function createInlineNotice(level, text, action) {
  var wrap = document.createElement("div");
  wrap.className = "inline-notice inline-notice--" + (level || "info");
  wrap.setAttribute("role", (level === "danger" || level === "warn") ? "alert" : "status");
  var icon = document.createElement("span");
  icon.className = "inline-notice__ico";
  icon.setAttribute("aria-hidden", "true");
  icon.textContent = level === "danger" ? "!" : (level === "warn" ? "⚠" : (level === "ok" ? "✓" : "i"));
  var body = document.createElement("span");
  body.className = "inline-notice__text";
  body.textContent = String(text || "");
  wrap.appendChild(icon);
  wrap.appendChild(body);
  if (action && action.label && typeof action.onClick === "function") {
    var btn = document.createElement("button");
    btn.type = "button";
    btn.className = "inline-notice__btn";
    btn.textContent = action.label;
    btn.addEventListener("click", function (ev) {
      ev.stopPropagation();
      action.onClick();
    });
    wrap.appendChild(btn);
  }
  return wrap;
}

export function setFieldError(inputOrId, msg) {
  var inp = typeof inputOrId === "string" ? $(inputOrId) : inputOrId;
  if (!inp) return;
  var field = inp.closest ? inp.closest(".field") : inp.parentNode;
  if (!field) return;
  var errEl = field.querySelector ? field.querySelector(".field-error") : null;
  var text = String(msg || "").trim();
  if (!text) {
    if (errEl) errEl.hidden = true;
    inp.classList && inp.classList.remove("is-invalid");
    if (typeof inp.removeAttribute === "function") inp.removeAttribute("aria-invalid");
    return;
  }
  if (!errEl) {
    errEl = document.createElement("small");
    errEl.className = "field-error";
    errEl.setAttribute("role", "alert");
    field.appendChild(errEl);
  }
  errEl.textContent = "!" + " " + text;
  errEl.hidden = false;
  inp.classList && inp.classList.add("is-invalid");
  if (typeof inp.setAttribute === "function") inp.setAttribute("aria-invalid", "true");
}

export function setFieldDraftDiff(inputOrId, text) {
  var inp = typeof inputOrId === "string" ? $(inputOrId) : inputOrId;
  if (!inp) return;
  var field = inp.closest ? inp.closest(".field") : inp.parentNode;
  if (!field) return;
  var diffEl = field.querySelector ? field.querySelector(".field-draft-diff") : null;
  var clean = String(text || "").trim();
  if (!clean) {
    if (diffEl) diffEl.hidden = true;
    return;
  }
  if (!diffEl) {
    diffEl = document.createElement("small");
    diffEl.className = "field-draft-diff";
    field.appendChild(diffEl);
  }
  diffEl.textContent = clean;
  diffEl.hidden = false;
}

// 返回顶部：仅当前 tab 面板滚动超过阈值时显示
export function bindBackTop() {
  var btn = $("backTopBtn");
  if (!btn) return;
  var THRESHOLD = 200;
  var ticking = false;
  var idleTimer = null;

  function armIdle() {
    if (idleTimer) clearTimeout(idleTimer);
    btn.classList.remove("is-idle");
    if (btn.classList.contains("is-visible")) {
      idleTimer = setTimeout(function () {
        btn.classList.add("is-idle");
      }, 1600);
    }
  }

  function currentPanel() {
    return $("tab-" + state.tab);
  }

  function badgeShift(p) {
    var vw = window.innerWidth || 0;
    var vh = window.innerHeight || 0;
    if (!vw || !vh || !p) return 0;
    // 按钮固定于右下（right 12 + 宽 36；bottom 78 + 高 36），命中徽章时左移避让
    var btnRect = { left: vw - 12 - 36, right: vw - 12, top: vh - 78 - 36, bottom: vh - 78 };
    var badges = p.querySelectorAll(".badge");
    for (var i = 0; i < badges.length; i++) {
      var el = badges[i];
      if (el.hidden) continue;
      var r = el.getBoundingClientRect();
      if (r.width <= 0 || r.height <= 0) continue;
      if (rectsIntersect(btnRect, { left: r.left, right: r.right, top: r.top, bottom: r.bottom }, 6)) {
        return 52;
      }
    }
    return 0;
  }

  function sync() {
    ticking = false;
    var p = currentPanel();
    var scrollTop = p ? (p.scrollTop || 0) : 0;
    var maxScroll = p ? Math.max(0, (p.scrollHeight || 0) - (p.clientHeight || 0)) : 0;
    document.documentElement.classList.toggle("is-scrolled", scrollTop > 8);
    var nearBottom = maxScroll >= 110 && scrollTop >= Math.min(THRESHOLD, Math.max(76, maxScroll - 28));
    var show = scrollTop > THRESHOLD || nearBottom;
    btn.hidden = false; // 先解除 hidden，交给 class 控制可见性
    btn.classList.toggle("is-visible", show);
    btn.style.setProperty("--back-top-shift", (show ? badgeShift(p) : 0) + "px");
    if (show) armIdle();
    else {
      if (idleTimer) { clearTimeout(idleTimer); idleTimer = null; }
      btn.classList.remove("is-idle");
    }
  }

  function onScroll() {
    if (ticking) return;
    ticking = true;
    requestAnimationFrame(sync);
  }

  // 每个面板独立滚动，需分别监听
  var panels = document.querySelectorAll(".tab-panel");
  for (var i = 0; i < panels.length; i++) {
    panels[i].addEventListener("scroll", onScroll, { passive: true });
  }

  btn.addEventListener("click", function () {
    var p = currentPanel();
    if (!p) return;
    try {
      p.scrollTo({ top: 0, behavior: "smooth" });
    } catch (e) {
      p.scrollTop = 0;
    }
  });

  // tab 切换后重新评估（不同面板滚动位置不同）
  state.syncBackTop = sync;
  sync();
}

/* bridge.openExternal 的 toast 回调（ui-core 为 toast 的唯一定义处） */
setBridgeToast(toast);
