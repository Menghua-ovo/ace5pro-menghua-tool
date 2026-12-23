/* 梦华 Ace 5 Pro 工具箱 WebUI —— ui-core 模块（由 webroot-src 构建为 webroot/app.js） */
import { ACCENT_DEFAULT, ACCENT_KEY, UI_STYLE_KEY, UI_STYLE_LABELS, UI_STYLE_ORDER, UI_THEME_KEY } from "./constants.js";
import { $, onEl, setBridgeToast } from "./bridge.js";
import { readUiPref, runtime, state, writeUiPref } from "./state.js";

var toastTimer = null;

var layerBackStack = [];
var layerBackPending = null;
export function layerBackPush(id) {
  layerBackStack.push(id);
  try { history.pushState({ mhtLayer: id }, ""); } catch (e) {}
}
export function layerBackRequestClose(id) {
  // 上一次 history.back() 尚未触发 popstate 时，忽略重复关闭请求，避免连续 back 误关下层弹层
  if (layerBackPending) return true;
  if (layerBackStack.length && layerBackStack[layerBackStack.length - 1] === id) {
    layerBackPending = id;
    try { history.back(); return true; } catch (e) { layerBackPending = null; }
  }
  return false;
}
export function bindLayerBack(closers) {
  window.addEventListener("popstate", function () {
    layerBackPending = null;
    var id = layerBackStack.pop();
    if (!id) return;
    var fn = closers && closers[id];
    if (typeof fn === "function") fn();
  });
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

export function syncScrollLock() {
  var bd = $("csvModalBackdrop");
  var mb = $("modalBackdrop");
  var shLayer = $("csvSheet");
  var hs = $("healthSheet");
  var ap = $("appPickerSheet");
  var re = $("ruleEditSheet");
  var wz = $("wizardLayer");
  var ss = $("shareSheet");
  var anyOpen = (bd && !bd.hidden) || (mb && !mb.hidden) || (shLayer && !shLayer.hidden) ||
    (hs && !hs.hidden) || (ap && !ap.hidden) || (re && !re.hidden) || (wz && !wz.hidden) ||
    (ss && !ss.hidden);
  document.documentElement.classList.toggle("modal-open", !!anyOpen);
  document.body.classList.toggle("modal-open", !!anyOpen);
}

// touchmove guard：任一弹层打开时，起点落在弹层内容区外的拖动直接拦截，防止穿透滚动底层面板
document.addEventListener("touchmove", function (e) {
  var bd = $("csvModalBackdrop");
  var mb = $("modalBackdrop");
  var shLayer = $("csvSheet");
  var open = (bd && !bd.hidden) || (mb && !mb.hidden) || (shLayer && !shLayer.hidden);
  if (!open) return;
  var csvSheetEl = bd && !bd.hidden ? bd.querySelector(".csv-modal-sheet") : null;
  var dlgEl = mb && !mb.hidden ? mb.querySelector(".miuix-dialog") : null;
  var pickSheetEl = shLayer && !shLayer.hidden ? shLayer.querySelector(".mx-sheet") : null;
  var t = e.target;
  var inside = (csvSheetEl && csvSheetEl.contains(t)) ||
    (dlgEl && dlgEl.contains(t)) ||
    (pickSheetEl && pickSheetEl.contains(t));
  if (!inside && e.cancelable) e.preventDefault();
}, { passive: false });

export function openModal(title, body, onConfirm) {
  $("modalTitle").textContent = title;
  $("modalBody").textContent = body;
  runtime.modalCallback = onConfirm || null;
  var wasHidden = $("modalBackdrop").hidden;
  $("modalBackdrop").hidden = false;
  if (wasHidden) layerBackPush("modal");
  syncScrollLock();
}

export function closeModal() {
  var mb = $("modalBackdrop");
  if (!mb || mb.hidden) { runtime.modalCallback = null; return; }
  if (layerBackRequestClose("modal")) return;
  $("modalBackdrop").hidden = true;
  runtime.modalCallback = null;
  syncScrollLock();
}

export function setSwitch(id, on) {
  var el = $(id);
  if (!el) return;
  el.classList.toggle("on", !!on);
  el.setAttribute("aria-checked", on ? "true" : "false");
}

var TAB_NAMES = ["overview", "tuning", "diag", "settings"];
var TAB_ORDER = { overview: 0, tuning: 1, diag: 2, settings: 3 };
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
    if (e.touches.length !== 1) return;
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
}

export function initTheme() {
  var saved = "auto";
  saved = readUiPref(UI_THEME_KEY, "auto");
  applyThemeMode(saved, false);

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
  var THRESHOLD = 320;
  var ticking = false;

  function currentPanel() {
    return $("tab-" + state.tab);
  }

  function sync() {
    ticking = false;
    var p = currentPanel();
    var show = !!(p && p.scrollTop > THRESHOLD);
    btn.hidden = false; // 先解除 hidden，交给 class 控制可见性
    btn.classList.toggle("is-visible", show);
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
