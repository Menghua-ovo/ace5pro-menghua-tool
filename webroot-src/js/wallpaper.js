/* 梦华 Ace 5 Pro 工具箱 WebUI —— wallpaper & 主题中心模块（V3.2.0 方案 B）
 * 功能：
 *   - 独立「外观与主题」二级页：顶部迷你手机实时预览 + 3 分类胶囊（颜色 / 背景 / 状态卡）；
 *   - 交互式 Canvas 裁剪弹窗：选图后锁定屏幕或首页状态卡精确比例，支持单指拖动、双指捏合与胶囊滑条缩放，防留黑边；
 *   - 双图槽原子落盘：全局壁纸 webroot/custom_wallpaper.jpg 与首页状态卡背景 webroot/custom_hero_bg.jpg（绝不存图进持久化键值）；
 *   - 纯黑深色模式（AMOLED）、渐进式顶底栏模糊、卡片不透明度与毛玻璃开关、首页状态卡经典/沉浸模式与粗轨道胶囊滑条填充联动。
 */
import { $, execAsync, formatCmdError, isCmdOk, onEl, parseKV, sh, shQuote } from "./bridge.js";
import { hooks, readUiPref, setBusy, writeUiPref } from "./state.js";
import { applyAmoledDark, layerBackPush, layerBackRequestClose, popModalFocus, pushModalFocus, scheduleUiPrefsSync, setSwitch, syncNativeSystemBars, syncScrollLock, toast } from "./ui-core.js";

var WP_BLUR_KEY = "mht_wp_blur";
var WP_SCRIM_KEY = "mht_wp_scrim";
var WP_CARD_ALPHA_KEY = "mht_wp_card_alpha";
var WP_GLASS_KEY = "mht_wp_glass";
var WP_AMOLED_KEY = "mht_amoled_dark";
var WP_PROG_BLUR_KEY = "mht_prog_blur";
var WP_HI_CONTRAST_KEY = "mht_wp_hi_contrast";
var HERO_STYLE_KEY = "mht_hero_style";
var HERO_SCRIM_KEY = "mht_hero_scrim";

var MAX_SIDE = 1440;
var HERO_MAX_SIDE = 1080;
var TARGET_B64_MAX = 690 * 1024; // ~512 KiB raw image
var CHUNK_LEN = 48 * 1024;

var wpState = {
  exists: false,
  mtime: 0,
  heroExists: false,
  heroMtime: 0,
  blur: 4,
  scrim: 28,
  cardAlpha: 62,
  glass: true,
  amoled: false,
  progBlur: true,
  highContrast: false,
  heroStyle: "classic",
  heroScrim: 42,
  section: "color",
  uploading: false
};

function cropUiZoom() {
  var z = parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom"));
  return (isFinite(z) && z > 0) ? z : 1;
}

var cropState = {
  open: false,
  slot: "bg", // "bg" | "hero"
  img: null,
  ratio: 9 / 19.5,
  frameW: 220,
  frameH: 460,
  baseScale: 1,
  zoom: 1,
  offsetX: 0,
  offsetY: 0,
  dragging: false,
  pinching: false,
  lastX: 0,
  lastY: 0,
  pinchDist: 0,
  pinchZoom: 1
};

function clampInt(v, lo, hi, def) {
  var n = parseInt(v, 10);
  if (!isFinite(n)) return def;
  return Math.max(lo, Math.min(hi, n));
}

function syncRangeFill(input) {
  if (!input) return;
  var mn = Number(input.min || 0);
  var mx = Number(input.max || 100);
  var val = Number(input.value || 0);
  var ratio = mx > mn ? ((val - mn) / (mx - mn)) : 0;
  ratio = Math.max(0, Math.min(1, ratio));
  var ratioStr = ratio.toFixed(4);
  input.style.setProperty("--range-ratio", ratioStr);
  if (input.parentElement && input.parentElement.classList && input.parentElement.classList.contains("wp-range-wrap")) {
    input.parentElement.style.setProperty("--range-ratio", ratioStr);
  }
}

function setBgUrl(elId, url) {
  var el = $(elId);
  if (!el) return;
  el.style.backgroundImage = url ? ("url(\"" + url + "\")") : "";
}

function syncAppearanceSummary() {
  var root = document.documentElement;
  var style = root.getAttribute("data-ui-style") === "material" ? "Material 3" : "MIUIX";
  var th = root.getAttribute("data-theme");
  var thText = th === "dark" ? (wpState.amoled ? "纯黑" : "暗色")
    : (th === "light" ? "亮色" : (wpState.amoled ? "跟随 · 纯黑" : "跟随系统"));
  var extras = [];
  if (wpState.exists) extras.push("壁纸");
  if (wpState.heroExists) extras.push("状态卡图");
  var summary = style + " · " + thText + (extras.length ? (" · " + extras.join("+")) : "");

  var dirVal = $("dirSettingsAppearanceVal");
  if (dirVal) {
    dirVal.textContent = summary;
    dirVal.classList.remove("is-ok", "is-warn", "is-muted");
    if (wpState.exists || wpState.heroExists) dirVal.classList.add("is-ok");
  }

  var prevTitle = $("themePreviewTitle");
  if (prevTitle) prevTitle.textContent = "预览 · " + style;
  var prevSub = $("themePreviewSub");
  if (prevSub) prevSub.textContent = thText + (wpState.exists ? (" · 卡片 " + wpState.cardAlpha + "%") : " · 默认底色");
}

function applyVisualVars() {
  var root = document.documentElement;
  var subPct = wpState.highContrast
    ? Math.max(54, Math.round(wpState.cardAlpha * 0.78))
    : Math.max(18, Math.round(wpState.cardAlpha * 0.56));
  var navPct = Math.min(88, Math.max(42, wpState.cardAlpha + 8));

  root.style.setProperty("--wp-blur", wpState.blur + "px");
  root.style.setProperty("--wp-scrim", (wpState.scrim / 100).toFixed(2));
  root.style.setProperty("--wp-card-pct", wpState.cardAlpha + "%");
  root.style.setProperty("--wp-sub-pct", subPct + "%");
  root.style.setProperty("--wp-nav-pct", navPct + "%");
  root.style.setProperty("--hero-scrim", (wpState.heroScrim / 100).toFixed(2));

  root.classList.toggle("has-wallpaper", !!wpState.exists);
  root.classList.toggle("wp-glass", !!wpState.exists && !!wpState.glass);
  syncNativeSystemBars();
  root.classList.toggle("prog-blur", !!wpState.progBlur);
  root.classList.toggle("wp-high-contrast", !!wpState.exists && !!wpState.highContrast);
  root.classList.toggle("has-hero-bg", !!wpState.heroExists);
  root.classList.toggle("hero-immersive", !!wpState.heroExists && wpState.heroStyle === "immersive");

  var layer = $("wpLayer");
  if (layer) layer.hidden = !wpState.exists;
  var heroBg = $("heroBgLayer");
  if (heroBg) heroBg.hidden = !wpState.heroExists;

  var blurIn = $("wpBlurRange");
  if (blurIn) {
    if (blurIn.value !== String(wpState.blur)) blurIn.value = String(wpState.blur);
    syncRangeFill(blurIn);
  }
  if ($("wpBlurVal")) $("wpBlurVal").textContent = wpState.blur + "px";

  var scrimIn = $("wpScrimRange");
  if (scrimIn) {
    if (scrimIn.value !== String(wpState.scrim)) scrimIn.value = String(wpState.scrim);
    syncRangeFill(scrimIn);
  }
  if ($("wpScrimVal")) $("wpScrimVal").textContent = wpState.scrim + "%";

  var alphaIn = $("wpCardAlphaRange");
  if (alphaIn) {
    if (alphaIn.value !== String(wpState.cardAlpha)) alphaIn.value = String(wpState.cardAlpha);
    syncRangeFill(alphaIn);
  }
  if ($("wpCardAlphaVal")) $("wpCardAlphaVal").textContent = wpState.cardAlpha + "%";

  var heroScrimIn = $("heroScrimRange");
  if (heroScrimIn) {
    if (heroScrimIn.value !== String(wpState.heroScrim)) heroScrimIn.value = String(wpState.heroScrim);
    syncRangeFill(heroScrimIn);
  }
  if ($("heroScrimVal")) $("heroScrimVal").textContent = wpState.heroScrim + "%";

  setSwitch("wpGlassSwitch", wpState.glass);
  setSwitch("progBlurSwitch", wpState.progBlur);
  setSwitch("wpHighContrastSwitch", wpState.highContrast);

  var clearBtn = $("wpClearBtn");
  if (clearBtn) clearBtn.disabled = !wpState.exists || wpState.uploading;
  var sysBtn = $("wpUseSysBtn");
  if (sysBtn) sysBtn.disabled = wpState.uploading;
  var optsBox = $("wpAdjustBlock");
  if (optsBox) optsBox.hidden = !wpState.exists;

  var heroClearBtn = $("heroBgClearBtn");
  if (heroClearBtn) heroClearBtn.disabled = !wpState.heroExists || wpState.uploading;
  var heroSysBtn = $("heroBgUseSysBtn");
  if (heroSysBtn) heroSysBtn.disabled = wpState.uploading;
  var heroOptsBox = $("heroBgAdjustBlock");
  if (heroOptsBox) heroOptsBox.hidden = !wpState.heroExists;

  var hBtns = document.querySelectorAll("[data-hero-style]");
  for (var i = 0; i < hBtns.length; i++) {
    var on = hBtns[i].getAttribute("data-hero-style") === wpState.heroStyle;
    hBtns[i].classList.toggle("active", on);
    hBtns[i].setAttribute("aria-pressed", on ? "true" : "false");
  }

  // 同步迷你手机预览背景
  var wpUrl = wpState.exists ? ("custom_wallpaper.jpg?v=" + wpState.mtime) : "";
  var heroUrl = wpState.heroExists ? ("custom_hero_bg.jpg?v=" + wpState.heroMtime) : "";
  setBgUrl("wpLayerImg", wpUrl);
  setBgUrl("miniPhoneBg", wpUrl);
  setBgUrl("heroBgImg", heroUrl);
  setBgUrl("miniPhoneHero", heroUrl);

  syncAppearanceSummary();
}

var THEME_SECTIONS = ["color", "bg", "hero", "gesture", "detail", "combo"];

export function setThemeSection(sec) {
  wpState.section = THEME_SECTIONS.indexOf(sec) >= 0 ? sec : "color";
  var pills = document.querySelectorAll("[data-theme-sec]");
  for (var i = 0; i < pills.length; i++) {
    var on = pills[i].getAttribute("data-theme-sec") === wpState.section;
    pills[i].classList.toggle("active", on);
    pills[i].setAttribute("aria-selected", on ? "true" : "false");
  }
  var panes = document.querySelectorAll("[data-theme-pane]");
  for (var j = 0; j < panes.length; j++) {
    panes[j].hidden = panes[j].getAttribute("data-theme-pane") !== wpState.section;
  }
}

/* ================= 交互式按比例 Canvas 裁剪器 ================= */

function getTargetAspect(slot) {
  if (slot === "hero") {
    var card = document.querySelector(".hero-card");
    if (card && card.clientWidth > 120 && card.clientHeight > 80) {
      return Math.max(1.0, Math.min(2.2, card.clientWidth / card.clientHeight));
    }
    return 1.48;
  }
  var vw = window.innerWidth || 390;
  var vh = window.innerHeight || 850;
  return Math.max(0.36, Math.min(0.85, vw / vh));
}

function clampCropOffset() {
  if (!cropState.img) return;
  var scale = cropState.baseScale * cropState.zoom;
  var drawW = cropState.img.naturalWidth * scale;
  var drawH = cropState.img.naturalHeight * scale;
  var maxX = Math.max(0, (drawW - cropState.frameW) / 2);
  var maxY = Math.max(0, (drawH - cropState.frameH) / 2);
  cropState.offsetX = Math.max(-maxX, Math.min(maxX, cropState.offsetX));
  cropState.offsetY = Math.max(-maxY, Math.min(maxY, cropState.offsetY));
}

function renderCropCanvas() {
  var canvas = $("cropCanvas");
  if (!canvas || !cropState.img) return;
  var dpr = Math.min(2, window.devicePixelRatio || 1);
  var w = Math.round(cropState.frameW);
  var h = Math.round(cropState.frameH);
  if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
    canvas.style.width = w + "px";
    canvas.style.height = h + "px";
  }
  var ctx = canvas.getContext("2d");
  if (!ctx) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, w, h);

  clampCropOffset();
  var scale = cropState.baseScale * cropState.zoom;
  var drawW = cropState.img.naturalWidth * scale;
  var drawH = cropState.img.naturalHeight * scale;
  var x = (w - drawW) / 2 + cropState.offsetX;
  var y = (h - drawH) / 2 + cropState.offsetY;
  ctx.drawImage(cropState.img, x, y, drawW, drawH);

  // 九宫格辅助参考线
  ctx.strokeStyle = "rgba(255, 255, 255, 0.34)";
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(w / 3, 0); ctx.lineTo(w / 3, h);
  ctx.moveTo((w * 2) / 3, 0); ctx.lineTo((w * 2) / 3, h);
  ctx.moveTo(0, h / 3); ctx.lineTo(w, h / 3);
  ctx.moveTo(0, (h * 2) / 3); ctx.lineTo(w, (h * 2) / 3);
  ctx.stroke();

  var zoomIn = $("cropZoomRange");
  if (zoomIn) {
    var zVal = Math.round(cropState.zoom * 100);
    if (zoomIn.value !== String(zVal)) zoomIn.value = String(zVal);
    syncRangeFill(zoomIn);
  }
  if ($("cropZoomVal")) $("cropZoomVal").textContent = cropState.zoom.toFixed(2) + "x";
}

function layoutCropFrame() {
  var stage = $("cropStage");
  var maxW = Math.min(300, Math.max(200, ((stage && stage.clientWidth) || (window.innerWidth - 64)) - 16));
  var maxH = Math.min(390, Math.max(210, Math.round((window.innerHeight || 780) * 0.48)));
  var ratio = cropState.ratio;
  var fw = maxW;
  var fh = fw / ratio;
  if (fh > maxH) {
    fh = maxH;
    fw = fh * ratio;
  }
  cropState.frameW = Math.max(120, Math.round(fw));
  cropState.frameH = Math.max(120, Math.round(fh));
  if (cropState.img) {
    var iw = cropState.img.naturalWidth || 1;
    var ih = cropState.img.naturalHeight || 1;
    cropState.baseScale = Math.max(cropState.frameW / iw, cropState.frameH / ih);
  }
}

export function closeCropModal() {
  var layer = $("cropModal");
  if (!layer || layer.hidden) return;
  if (layerBackRequestClose("cropModal")) return;
  cropState.open = false;
  cropState.img = null;
  cropState.dragging = false;
  cropState.pinching = false;
  layer.hidden = true;
  popModalFocus(layer);
  syncScrollLock();
}

function openCropperWithImage(img, slot) {
  if (!(img && img.naturalWidth > 0 && img.naturalHeight > 0)) {
    toast("图片尺寸无效");
    return;
  }
  cropState.slot = slot === "hero" ? "hero" : "bg";
  cropState.img = img;
  cropState.ratio = getTargetAspect(cropState.slot);
  cropState.zoom = 1;
  cropState.offsetX = 0;
  cropState.offsetY = 0;

  var titleEl = $("cropModalTitle");
  if (titleEl) titleEl.textContent = cropState.slot === "hero" ? "裁剪首页状态卡背景" : "裁剪全局背景壁纸";
  var ratioEl = $("cropRatioBadge");
  if (ratioEl) {
    if (cropState.slot === "hero") {
      ratioEl.textContent = "状态卡比例 " + cropState.ratio.toFixed(2) + ":1";
    } else {
      ratioEl.textContent = "屏幕比例 9:" + (9 / cropState.ratio).toFixed(1);
    }
  }

  var layer = $("cropModal");
  if (!layer) return;
  var wasHidden = layer.hidden;
  layer.hidden = false;
  cropState.open = true;
  if (wasHidden) layerBackPush("cropModal");
  syncScrollLock();
  pushModalFocus(layer);

  requestAnimationFrame(function () {
    layoutCropFrame();
    renderCropCanvas();
  });
}

function openCropperWithFile(file, slot) {
  if (!file || wpState.uploading) return;
  var reader = new FileReader();
  reader.onerror = function () { toast("读取图片失败"); };
  reader.onload = function () {
    var img = new Image();
    img.onerror = function () { toast("图片解码失败，请选择有效 JPG / PNG / WebP"); };
    img.onload = function () { openCropperWithImage(img, slot); };
    img.src = String(reader.result || "");
  };
  reader.readAsDataURL(file);
}

function cleanupSystemStageQuiet() {
  execAsync(sh("wallpaper clear_sys_stage"), 8000).catch(function () {});
}

function mimeFromStageName(name) {
  var s = String(name || "").toLowerCase();
  if (s.endsWith(".png")) return "image/png";
  if (s.endsWith(".webp")) return "image/webp";
  return "image/jpeg";
}

function loadImageSrc(src) {
  return new Promise(function (resolve, reject) {
    var img = new Image();
    img.onload = function () { resolve(img); };
    img.onerror = function () { reject(new Error("img_decode_failed")); };
    img.src = src;
  });
}

/* 兼容旧版 / 预览 APK 壳：当直连 .sys_wp_stage.<ext> 404 时，自动通过 root 管道分片 Base64 拼装 DataURL */
async function readSystemStageViaChunks(fileName) {
  var parts = [];
  var offset = 0;
  var chunkSize = 192 * 1024; // 192 KiB（3 的倍数，base64 无中间 '=' 填充，可直接拼接）
  for (var guard = 0; guard < 160; guard++) {
    var res = await execAsync(sh("wallpaper read_sys_chunk " + shQuote(fileName) + " " + offset + " " + chunkSize), 15000);
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      throw new Error(formatCmdError(res, kv, "读取系统壁纸数据失败"));
    }
    if (kv.DATA) parts.push(kv.DATA);
    offset = parseInt(kv.NEXT_OFFSET, 10) || (offset + chunkSize);
    if (kv.EOF === "1") break;
  }
  if (!parts.length) throw new Error("系统壁纸内容为空");
  return "data:" + mimeFromStageName(fileName) + ";base64," + parts.join("");
}

async function importSystemWallpaper(slot) {
  if (wpState.uploading) return;
  wpState.uploading = true;
  setBusy(true);
  applyVisualVars();
  try {
    var res = await execAsync(sh("wallpaper stage_sys"), 15000);
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv) || !kv.SYS_WP_PATH) {
      toast(formatCmdError(res, kv, "未检测到系统静态桌面壁纸（动态壁纸暂不支持直接读取），请手动选图"));
      return;
    }
    var fileName = String(kv.SYS_WP_PATH);
    var stageUrl = fileName + "?v=" + (kv.SYS_WP_MTIME || Date.now());
    var isLiveFallback = kv.SYS_WP_MODE === "live_fallback";
    var img = null;
    try {
      img = await loadImageSrc(stageUrl);
    } catch (_directErr) {
      try {
        var dataUrl = await readSystemStageViaChunks(fileName);
        img = await loadImageSrc(dataUrl);
      } catch (_chunkErr) {
        img = null;
      }
    } finally {
      cleanupSystemStageQuiet();
    }
    if (!img) {
      toast("系统壁纸解码失败，请点击「选择并裁剪」手动选图");
      return;
    }
    openCropperWithImage(img, slot);
    if (isLiveFallback) {
      toast("当前桌面为动态壁纸，已提取静态画面供裁剪");
    }
  } finally {
    wpState.uploading = false;
    setBusy(false);
    applyVisualVars();
  }
}

function exportCroppedJpegBase64() {
  if (!cropState.img) throw new Error("未加载待裁剪图片");
  clampCropOffset();
  var scale = cropState.baseScale * cropState.zoom;
  var drawW = cropState.img.naturalWidth * scale;
  var drawH = cropState.img.naturalHeight * scale;
  var originX = (cropState.frameW - drawW) / 2 + cropState.offsetX;
  var originY = (cropState.frameH - drawH) / 2 + cropState.offsetY;

  // 反向精确映射到原图像素区域
  var sx = Math.max(0, -originX / scale);
  var sy = Math.max(0, -originY / scale);
  var sw = Math.min(cropState.img.naturalWidth - sx, cropState.frameW / scale);
  var sh = Math.min(cropState.img.naturalHeight - sy, cropState.frameH / scale);

  var maxSide = cropState.slot === "hero" ? HERO_MAX_SIDE : MAX_SIDE;
  var outW = cropState.ratio >= 1 ? maxSide : Math.round(maxSide * cropState.ratio);
  var outH = cropState.ratio >= 1 ? Math.round(maxSide / cropState.ratio) : maxSide;
  // 不盲目放大低分辨率原图
  var capScale = Math.min(1, sw / Math.max(1, outW), sh / Math.max(1, outH));
  if (capScale < 1 && capScale > 0.25) {
    outW = Math.max(240, Math.round(outW * capScale));
    outH = Math.max(240, Math.round(outH * capScale));
  }

  var outCanvas = document.createElement("canvas");
  outCanvas.width = outW;
  outCanvas.height = outH;
  var ctx = outCanvas.getContext("2d");
  if (!ctx) throw new Error("浏览器不支持 Canvas 裁剪");
  ctx.drawImage(cropState.img, sx, sy, sw, sh, 0, 0, outW, outH);

  var qualities = [0.88, 0.80, 0.72, 0.62, 0.52];
  var dataUrl = "";
  for (var i = 0; i < qualities.length; i++) {
    dataUrl = outCanvas.toDataURL("image/jpeg", qualities[i]);
    if (dataUrl.length <= TARGET_B64_MAX) break;
  }
  var idx = dataUrl.indexOf(";base64,");
  if (idx < 0) throw new Error("裁剪编码失败");
  var b64 = dataUrl.slice(idx + 8);
  if (b64.length > 980 * 1024) {
    throw new Error("裁剪后图片体积仍超过限制，请换一张分辨率更适中的图片");
  }
  return { b64: b64, width: outW, height: outH };
}

async function uploadSlotBase64(b64, slot) {
  var prefix = slot === "hero" ? "hero_" : "";
  var first = b64.slice(0, CHUNK_LEN);
  var res = await execAsync(sh("wallpaper " + prefix + "chunk_begin " + shQuote(first)), 15000);
  var kv = parseKV(res.out);
  if (!isCmdOk(res, kv)) throw new Error(formatCmdError(res, kv, "上传图片初始化失败"));

  for (var pos = CHUNK_LEN; pos < b64.length; pos += CHUNK_LEN) {
    var piece = b64.slice(pos, pos + CHUNK_LEN);
    res = await execAsync(sh("wallpaper " + prefix + "chunk_append " + shQuote(piece)), 15000);
    kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) throw new Error(formatCmdError(res, kv, "上传图片分片失败"));
  }

  res = await execAsync(sh("wallpaper " + prefix + "chunk_commit"), 15000);
  kv = parseKV(res.out);
  if (!isCmdOk(res, kv)) throw new Error(formatCmdError(res, kv, "保存图片失败"));
  return kv;
}

async function commitCropSelection() {
  if (!cropState.open || !cropState.img || wpState.uploading) return;
  var slot = cropState.slot;
  wpState.uploading = true;
  setBusy(true);
  var btn = $("cropApplyBtn");
  if (btn) { btn.disabled = true; btn.textContent = "保存中…"; }
  try {
    var comp = exportCroppedJpegBase64();
    var kv = await uploadSlotBase64(comp.b64, slot);
    if (slot === "hero") {
      wpState.heroExists = true;
      wpState.heroMtime = parseInt(kv.HERO_BG_MTIME, 10) || Date.now();
      var hkb = Math.max(1, Math.round((parseInt(kv.HERO_BG_SIZE, 10) || 0) / 1024));
      if ($("heroBgStatusTip")) {
        $("heroBgStatusTip").textContent = "已应用状态卡背景（" + comp.width + "×" + comp.height + " · 约 " + hkb + " KB，覆盖升级自动保留）。";
      }
      toast("首页状态卡背景已应用");
    } else {
      wpState.exists = true;
      wpState.mtime = parseInt(kv.WALLPAPER_MTIME, 10) || Date.now();
      var kb = Math.max(1, Math.round((parseInt(kv.WALLPAPER_SIZE, 10) || 0) / 1024));
      if ($("wpStatusTip")) {
        $("wpStatusTip").textContent = "已应用壁纸（" + comp.width + "×" + comp.height + " · 约 " + kb + " KB，覆盖升级自动保留）。";
      }
      toast("自定义壁纸已裁剪并应用");
    }
    closeCropModal();
    applyVisualVars();
  } catch (e) {
    toast((e && e.message) ? e.message : "裁剪保存失败");
  } finally {
    wpState.uploading = false;
    setBusy(false);
    if (btn) { btn.disabled = false; btn.textContent = "确认裁剪并应用"; }
    applyVisualVars();
  }
}

function bindCropCanvasGestures() {
  var canvas = $("cropCanvas");
  if (!canvas) return;

  function dist2(t1, t2) {
    var dx = t1.clientX - t2.clientX;
    var dy = t1.clientY - t2.clientY;
    return Math.sqrt(dx * dx + dy * dy);
  }

  canvas.addEventListener("touchstart", function (e) {
    if (!cropState.open || !cropState.img) return;
    if (e.touches.length === 1) {
      cropState.dragging = true;
      cropState.pinching = false;
      cropState.lastX = e.touches[0].clientX;
      cropState.lastY = e.touches[0].clientY;
    } else if (e.touches.length === 2) {
      cropState.dragging = false;
      cropState.pinching = true;
      cropState.pinchDist = dist2(e.touches[0], e.touches[1]) || 1;
      cropState.pinchZoom = cropState.zoom;
    }
  }, { passive: true });

  canvas.addEventListener("touchmove", function (e) {
    if (!cropState.open || !cropState.img) return;
    if (e.cancelable) e.preventDefault();
    if (cropState.dragging && e.touches.length === 1) {
      var nx = e.touches[0].clientX;
      var ny = e.touches[0].clientY;
      var z = cropUiZoom();
      cropState.offsetX += (nx - cropState.lastX) / z;
      cropState.offsetY += (ny - cropState.lastY) / z;
      cropState.lastX = nx;
      cropState.lastY = ny;
      renderCropCanvas();
    } else if (cropState.pinching && e.touches.length === 2) {
      var d = dist2(e.touches[0], e.touches[1]);
      var nextZoom = cropState.pinchZoom * (d / cropState.pinchDist);
      cropState.zoom = Math.max(1, Math.min(3, nextZoom));
      renderCropCanvas();
    }
  }, { passive: false });

  function endTouch() {
    cropState.dragging = false;
    cropState.pinching = false;
  }
  canvas.addEventListener("touchend", endTouch, { passive: true });
  canvas.addEventListener("touchcancel", endTouch, { passive: true });

  // 桌面调试鼠标拖动兼容
  canvas.addEventListener("mousedown", function (e) {
    if (!cropState.open || !cropState.img) return;
    cropState.dragging = true;
    cropState.lastX = e.clientX;
    cropState.lastY = e.clientY;
  });
  window.addEventListener("mousemove", function (e) {
    if (!cropState.dragging || !cropState.open) return;
    var z = cropUiZoom();
    cropState.offsetX += (e.clientX - cropState.lastX) / z;
    cropState.offsetY += (e.clientY - cropState.lastY) / z;
    cropState.lastX = e.clientX;
    cropState.lastY = e.clientY;
    renderCropCanvas();
  });
  window.addEventListener("mouseup", function () { cropState.dragging = false; });
}

export async function refreshWallpaperStatus() {
  var res = await execAsync(sh("wallpaper status"), 10000);
  var kv = parseKV(res.out);
  if (!isCmdOk(res, kv)) return false;

  wpState.exists = kv.WALLPAPER_EXISTS === "1";
  wpState.mtime = parseInt(kv.WALLPAPER_MTIME, 10) || Date.now();
  if ($("wpStatusTip")) {
    if (wpState.exists) {
      var kb = Math.max(1, Math.round((parseInt(kv.WALLPAPER_SIZE, 10) || 0) / 1024));
      $("wpStatusTip").textContent = "当前已启用全局壁纸（约 " + kb + " KB，覆盖升级自动保留）。";
    } else {
      $("wpStatusTip").textContent = "未设置全局壁纸；选图后可按屏幕比例精准裁剪并保存到模块目录。";
    }
  }

  wpState.heroExists = kv.HERO_BG_EXISTS === "1";
  wpState.heroMtime = parseInt(kv.HERO_BG_MTIME, 10) || Date.now();
  if ($("heroBgStatusTip")) {
    if (wpState.heroExists) {
      var hkb = Math.max(1, Math.round((parseInt(kv.HERO_BG_SIZE, 10) || 0) / 1024));
      $("heroBgStatusTip").textContent = "当前已启用状态卡独立背景（约 " + hkb + " KB，覆盖升级自动保留）。";
    } else {
      $("heroBgStatusTip").textContent = "未设置首页状态卡背景图；可单独选图裁剪装点充放电主卡片。";
    }
  }

  applyVisualVars();
  return true;
}

async function clearSlot(slot) {
  var isHero = slot === "hero";
  if ((isHero ? !wpState.heroExists : !wpState.exists) || wpState.uploading) return;
  wpState.uploading = true;
  setBusy(true);
  try {
    var cmd = isHero ? "wallpaper hero_clear" : "wallpaper clear";
    var res = await execAsync(sh(cmd), 10000);
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      toast(formatCmdError(res, kv, "清除图片失败"));
      return;
    }
    if (isHero) {
      wpState.heroExists = false;
      wpState.heroMtime = 0;
      if ($("heroBgStatusTip")) $("heroBgStatusTip").textContent = "已清除首页状态卡背景图，恢复主题默认卡片。";
      toast("状态卡背景图已清除");
    } else {
      wpState.exists = false;
      wpState.mtime = 0;
      if ($("wpStatusTip")) $("wpStatusTip").textContent = "已清除全局壁纸，恢复主题默认背景。";
      toast("自定义壁纸已清除");
    }
    applyVisualVars();
  } finally {
    wpState.uploading = false;
    setBusy(false);
    applyVisualVars();
  }
}

export function initWallpaper() {
  wpState.blur = clampInt(readUiPref(WP_BLUR_KEY, "4"), 0, 24, 4);
  wpState.scrim = clampInt(readUiPref(WP_SCRIM_KEY, "28"), 0, 85, 28);
  wpState.cardAlpha = clampInt(readUiPref(WP_CARD_ALPHA_KEY, "62"), 25, 95, 62);
  wpState.glass = readUiPref(WP_GLASS_KEY, "1") !== "0";
  wpState.amoled = readUiPref(WP_AMOLED_KEY, "0") === "1";
  hooks.onAmoledApplied = function (on) {
    wpState.amoled = !!on;
    syncAppearanceSummary();
  };
  applyAmoledDark(wpState.amoled, { skipSync: true });
  wpState.progBlur = readUiPref(WP_PROG_BLUR_KEY, "1") !== "0";
  wpState.highContrast = readUiPref(WP_HI_CONTRAST_KEY, "0") === "1";
  wpState.heroStyle = readUiPref(HERO_STYLE_KEY, "classic") === "immersive" ? "immersive" : "classic";
  wpState.heroScrim = clampInt(readUiPref(HERO_SCRIM_KEY, "42"), 15, 80, 42);

  setThemeSection("color");
  applyVisualVars();

  // 主题中心 3 分类胶囊切换
  var pills = document.querySelectorAll("[data-theme-sec]");
  for (var i = 0; i < pills.length; i++) {
    pills[i].addEventListener("click", function () {
      setThemeSection(this.getAttribute("data-theme-sec"));
    });
  }

  // 全局壁纸选图 → 弹裁剪器
  onEl("wpPickBtn", "click", function () {
    var inp = $("wpFileInput");
    if (!inp || wpState.uploading) return;
    inp.value = "";
    inp.click();
  });
  onEl("wpFileInput", "change", function () {
    var f = this.files && this.files[0];
    if (f) openCropperWithFile(f, "bg");
  });
  onEl("wpUseSysBtn", "click", function () { importSystemWallpaper("bg"); });
  onEl("wpClearBtn", "click", function () { clearSlot("bg"); });

  // 首页状态卡背景选图 → 弹裁剪器
  onEl("heroBgPickBtn", "click", function () {
    var inp = $("heroBgFileInput");
    if (!inp || wpState.uploading) return;
    inp.value = "";
    inp.click();
  });
  onEl("heroBgFileInput", "change", function () {
    var f = this.files && this.files[0];
    if (f) openCropperWithFile(f, "hero");
  });
  onEl("heroBgUseSysBtn", "click", function () { importSystemWallpaper("hero"); });
  onEl("heroBgClearBtn", "click", function () { clearSlot("hero"); });

  // 状态卡风格切换（经典 / 沉浸）
  var hBtns = document.querySelectorAll("[data-hero-style]");
  for (var j = 0; j < hBtns.length; j++) {
    hBtns[j].addEventListener("click", function () {
      wpState.heroStyle = this.getAttribute("data-hero-style") === "immersive" ? "immersive" : "classic";
      writeUiPref(HERO_STYLE_KEY, wpState.heroStyle);
      applyVisualVars();
    });
  }

  // 粗轨道胶囊滑条绑定
  onEl("wpBlurRange", "input", function () {
    wpState.blur = clampInt(this.value, 0, 24, 4);
    writeUiPref(WP_BLUR_KEY, String(wpState.blur));
    applyVisualVars();
  });
  onEl("wpScrimRange", "input", function () {
    wpState.scrim = clampInt(this.value, 0, 85, 28);
    writeUiPref(WP_SCRIM_KEY, String(wpState.scrim));
    applyVisualVars();
  });
  onEl("wpCardAlphaRange", "input", function () {
    wpState.cardAlpha = clampInt(this.value, 25, 95, 62);
    writeUiPref(WP_CARD_ALPHA_KEY, String(wpState.cardAlpha));
    applyVisualVars();
  });
  onEl("heroScrimRange", "input", function () {
    wpState.heroScrim = clampInt(this.value, 15, 80, 42);
    writeUiPref(HERO_SCRIM_KEY, String(wpState.heroScrim));
    applyVisualVars();
  });

  // 开关绑定
  onEl("wpGlassSwitch", "click", function () {
    wpState.glass = !wpState.glass;
    writeUiPref(WP_GLASS_KEY, wpState.glass ? "1" : "0");
    applyVisualVars();
  });
  onEl("amoledDarkSwitch", "click", function () {
    applyAmoledDark(!wpState.amoled);
  });
  onEl("progBlurSwitch", "click", function () {
    wpState.progBlur = !wpState.progBlur;
    writeUiPref(WP_PROG_BLUR_KEY, wpState.progBlur ? "1" : "0");
    applyVisualVars();
  });
  onEl("wpHighContrastSwitch", "click", function () {
    wpState.highContrast = !wpState.highContrast;
    writeUiPref(WP_HI_CONTRAST_KEY, wpState.highContrast ? "1" : "0");
    applyVisualVars();
  });

  // 裁剪器控制绑定
  onEl("cropZoomRange", "input", function () {
    cropState.zoom = Math.max(1, Math.min(3, Number(this.value || 100) / 100));
    renderCropCanvas();
  });
  onEl("cropResetBtn", "click", function () {
    cropState.zoom = 1;
    cropState.offsetX = 0;
    cropState.offsetY = 0;
    renderCropCanvas();
  });
  onEl("cropCancelBtn", "click", closeCropModal);
  onEl("cropApplyBtn", "click", commitCropSelection);
  onEl("cropModal", "click", function (e) {
    if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close")) closeCropModal();
  });
  bindCropCanvasGestures();

  window.addEventListener("mht:appearance-change", syncAppearanceSummary);
  refreshWallpaperStatus().catch(function () {});
}
