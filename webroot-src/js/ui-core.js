/* 梦华 Ace 5 Pro 工具箱 WebUI —— ui-core 模块（由 webroot-src 构建为 webroot/app.js） */
import { ACCENT_DEFAULT, ACCENT_KEY, UI_STYLE_KEY, UI_STYLE_LABELS, UI_STYLE_ORDER, UI_THEME_KEY } from "./constants.js";
import { $, onEl, setBridgeToast } from "./bridge.js";
import { readUiPref, runtime, state, writeUiPref } from "./state.js";
import { rectsIntersect } from "./strategy.js";

var toastTimer = null;

var layerBackStack = [];
var layerBackPending = null;
var layerBackPendingTimer = 0;
var layerBackQuietSkip = 0;
var layerBackClosers = null;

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
}

export function layerBackRequestClose(id) {
  if (!layerBackStack.length) return false;
  var top = layerBackStack[layerBackStack.length - 1];
  if (!top || top.id !== id) return false;
  // 若该层未压入真实浏览器历史（如 file:// 或离线 DOM 替身），直接同步弹栈交给调用方关闭 DOM
  if (!top.hasHistory) {
    layerBackStack.pop();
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
    return;
  }
  for (var i = layerBackStack.length - 1; i >= 0; i--) {
    if (layerBackStack[i].id === id) {
      layerBackStack.splice(i, 1);
      break;
    }
  }
}

export function bindLayerBack(closers) {
  layerBackClosers = closers || null;
  window.addEventListener("popstate", function () {
    clearLayerBackPending();
    if (layerBackQuietSkip > 0) {
      layerBackQuietSkip--;
      return;
    }
    var item = layerBackStack.pop();
    if (!item || !item.id) return;
    var fn = layerBackClosers && layerBackClosers[item.id];
    if (typeof fn === "function") fn();
  });
  /* V3.2.0 / V3.3.0 4G：供 APK 壳返回手势同步查询并消费当前弹层/二级页/非首页 Tab；按顶层优先顺序兜底可见弹层 */
  window.__menghuaHandleBack = function () {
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
  optionSheet: ".mx-sheet",
  cropModal: ".crop-dialog"
};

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

export function openModal(title, body, onConfirm) {
  $("modalTitle").textContent = title;
  $("modalBody").textContent = body;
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

function applyTab(i) {
  i = Math.max(0, Math.min(TAB_NAMES.length - 1, i));
  curIdx = i;
  var tab = TAB_NAMES[i];
  var track = $("mxTrack"), wrapEl = $("mxSwipe");
  if (track) {
    baseX = -(i * (wrapEl ? wrapEl.clientWidth : 0));
    track.style.transform = "translate3d(" + baseX + "px,0,0)";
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
  var track = $("mxTrack"), wrapEl = $("mxSwipe");
  if (!track || !wrapEl) return;
  baseX = -(curIdx * wrapEl.clientWidth);
  track.style.transform = "translate3d(" + baseX + "px,0,0)";
}
window.addEventListener("resize", recalcBase);

export function bindSwipe() {
  var wrap = $("mxSwipe"), track = $("mxTrack");
  if (!wrap || !track) return;
  var N = TAB_NAMES.length, sx = 0, sy = 0, dx = 0, axis = null, dragging = false, raf2 = 0;
  function paint() { raf2 = 0; track.style.transform = "translate3d(" + (baseX + dx) + "px,0,0)"; }
  function sched() { if (!raf2) raf2 = requestAnimationFrame(paint); }
  wrap.addEventListener("touchstart", function (e) {
    if (state.subpage) return;
    if (e.touches.length !== 1) return;
    if (e.target && e.target.closest && e.target.closest('input[type="range"], [data-no-swipe]')) return;
    sx = e.touches[0].clientX; sy = e.touches[0].clientY;
    dx = 0; axis = null; dragging = true;
    track.classList.add("is-dragging");
    baseX = -(curIdx * (wrap.clientWidth || 0));
    if (raf2) { cancelAnimationFrame(raf2); raf2 = 0; }
    track.style.transform = "translate3d(" + baseX + "px,0,0)";
  }, { passive: true });
  wrap.addEventListener("touchmove", function (e) {
    if (!dragging || e.touches.length !== 1) return;
    if (axis === "v") return;
    var mx = e.touches[0].clientX - sx, my = e.touches[0].clientY - sy;
    if (axis === null) {
      var amx = Math.abs(mx), amy = Math.abs(my);
      if (amy > 6 && amy > amx) { axis = "v"; return; }
      if (amx <= 6 || amx <= amy) return;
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
    var w = wrap.clientWidth || 0;
    var th = w ? Math.min(w * 0.22, 96) : 64;
    var next = curIdx;
    if (dx < -th && curIdx < N - 1) next = curIdx + 1;
    else if (dx > th && curIdx > 0) next = curIdx - 1;
    dx = 0;
    track.style.transform = "translate3d(" + baseX + "px,0,0)";
    if (next !== curIdx) applyTab(next);
  }
  wrap.addEventListener("touchend", end, { passive: true });
  wrap.addEventListener("touchcancel", end, { passive: true });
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

function applyThemeMode(mode, notify) {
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
  syncNativeSystemBars();
  try { window.dispatchEvent(new CustomEvent("mht:appearance-change")); } catch (e) {}
}

/* APK 壳系统状态栏/导航栏底色与亮暗图标实时同步（特性探测；KSU 原生 WebUI 无此接口时静默跳过） */
export function syncNativeSystemBars() {
  try {
    var ksu = window.ksu;
    if (!ksu || typeof ksu.syncSystemBars !== "function") return;
    var root = document.documentElement;
    var mode = root.getAttribute("data-theme") || "auto";
    var prefersDark = !!(window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches);
    var isDark = mode === "dark" || (mode !== "light" && prefersDark);
    var isAmoled = root.classList.contains("amoled-dark");
    ksu.syncSystemBars(!!isDark, !!isAmoled);
  } catch (e) {}
}

export function initTheme() {
  var saved = "auto";
  saved = readUiPref(UI_THEME_KEY, "auto");
  applyThemeMode(saved, false);
  try {
    if (window.matchMedia) {
      var mq = window.matchMedia("(prefers-color-scheme: dark)");
      var onScheme = function () { syncNativeSystemBars(); };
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

function applyUiStyle(style, notify) {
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
  applyUiStyle(getUiStyle(), false);
}

// ---- 强调色 ----
// 双风格共用同一强调色偏好，写入 CSS 变量 --mx-primary 系列。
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

// 按亮度选择白字或黑字，保证按钮文字对比度
function readableOn(hex) {
  var c = hexToRgb(hex);
  var lum = (0.299 * c.r + 0.587 * c.g + 0.114 * c.b) / 255;
  return lum > 0.62 ? "#16181d" : "#ffffff";
}

function applyAccent(hex, notify) {
  var next = isHexColor(hex) ? hex.toLowerCase() : ACCENT_DEFAULT;
  var root = document.documentElement;
  var c = hexToRgb(next);

  // 只注入"原始强调色"；所有派生色（按下态/浅底/暗色版）交给各风格 CSS
  // 用 color-mix 按当前主题计算，避免内联值把暗色主题和 Material 容器色锁死。
  root.style.setProperty("--accent-base", next);
  root.style.setProperty("--accent-rgb", c.r + "," + c.g + "," + c.b);
  root.style.setProperty("--md-primary", next);
  root.style.setProperty("--md-on-primary", readableOn(next));
  root.style.setProperty("--mx-on-primary", readableOn(next));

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
      applyAccent(this.getAttribute("data-accent"), true);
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

  onEl("accentResetBtn", "click", function () { applyAccent(ACCENT_DEFAULT, true); });

  onEl("accentColor", "input", function () { applyAccent(this.value, false); });

  var hexIn = $("accentHex");
  if (hexIn) {
    hexIn.addEventListener("keydown", function (e) {
      if (e.key === "Enter") { e.preventDefault(); if ($("accentApplyBtn")) $("accentApplyBtn").click(); }
    });
  }

  applyAccent(getAccent(), false);
}

// 返回顶部：仅当前 tab 面板滚动超过阈值时显示
export function bindBackTop() {
  var btn = $("backTopBtn");
  if (!btn) return;
  var THRESHOLD = 360;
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
    document.documentElement.classList.toggle("is-scrolled", scrollTop > 8);
    var show = scrollTop > THRESHOLD;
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
