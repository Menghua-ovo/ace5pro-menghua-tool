/* 梦华萤律（Menghua Tempo）WebUI —— bridge 模块（由 webroot-src 构建为 webroot/app.js） */
import { CSV_NAME_RE, DEFAULT_MODULE_DIR, ERR_MAP, OP_TIMEOUT_MS } from "./constants.js";

/* ui-core 注入的提示函数：避免 bridge 反向依赖 ui-core */
var notifyToast = function () {};
export function setBridgeToast(fn) { notifyToast = fn; }

export function $(id) { return document.getElementById(id); }

// 安全的 addEventListener：元素缺失只告警不抛错，避免单点缺失阻断后续事件绑定
export function onEl(id, ev, fn, opts) {
  var el = typeof id === "string" ? $(id) : id;
  if (!el) { console.warn("[bind] 缺少元素 #" + id + " ,已跳过 " + ev); return null; }
  el.addEventListener(ev, fn, opts);
  return el;
}

export var moduleDir = resolveModuleDir();
var cbSeq = 0;

var mutationQueue = Promise.resolve();

export function hasKsu() {
  return !!(window.ksu && typeof window.ksu.exec === "function");
}

function isSafeDir(dir) {
  return typeof dir === "string" && dir.length > 0 && dir.length <= 200 &&
    dir.charAt(0) === "/" && dir.indexOf("..") < 0 && /^\/[A-Za-z0-9_.\/-]+$/.test(dir);
}

export function isValidCsvName(name) {
  return typeof name === "string" && CSV_NAME_RE.test(name);
}

function resolveModuleDir() {
  var dir = "";
  try {
    if (window.ksu && typeof window.ksu.moduleInfo === "function") {
      var info = window.ksu.moduleInfo();
      if (info && typeof info === "object") {
        dir = info.moduleDir || info.dir || info.path || "";
      } else if (typeof info === "string") {
        var m = info.match(/"moduleDir"\s*:\s*"([^"]+)"/);
        if (m) dir = m[1];
      }
    }
  } catch (e) { dir = ""; }
  return isSafeDir(dir) ? dir : DEFAULT_MODULE_DIR;
}

// 安全单引号转义：拼进 root shell 的外部字符串统一走这里
export function shQuote(s) {
  return "'" + String(s == null ? "" : s).replace(/'/g, "'\\''") + "'";
}

export function execAsync(cmd, timeoutMs) {
  timeoutMs = timeoutMs || OP_TIMEOUT_MS;
  return new Promise(function (resolve) {
    if (!hasKsu()) {
      resolve({ code: -1, out: "", err: "no_ksu" });
      return;
    }
    var name = "__menghua_tempo_cb_" + (++cbSeq) + "_" + Date.now();
    var done = false;
    var timer = setTimeout(function () { finish(-2, "", "timeout"); }, timeoutMs);

    function finish(code, out, err) {
      if (done) return;
      done = true;
      clearTimeout(timer);
      try { delete window[name]; } catch (e) { window[name] = undefined; }
      var numCode = (code === null || code === undefined || code === "") ? -1 : Number(code);
      if (!isFinite(numCode)) numCode = -1;
      resolve({
        code: numCode,
        out: out == null ? "" : String(out),
        err: err == null ? "" : String(err)
      });
    }

    window[name] = function (a, b, c) {
      if (a && typeof a === "object") finish(a.errno, a.stdout, a.stderr);
      else finish(a, b, c);
    };

    try {
      // APK 壳提供 execWithTimeout 时透传超时（长耗时安装/下载）；KernelSU 原生接口保持两参调用
      var ret;
      if (typeof window.ksu.execWithTimeout === "function") {
        ret = window.ksu.execWithTimeout(cmd, name, String(timeoutMs));
      } else {
        ret = window.ksu.exec(cmd, name);
      }
      if (ret && typeof ret.then === "function") {
        ret.then(function (r) {
          if (r && typeof r === "object") finish(r.errno, r.stdout, r.stderr);
          else finish(0, r, "");
        })["catch"](function (e) { finish(-1, "", String(e)); });
      }
    } catch (e) {
      finish(-1, "", String((e && e.message) || e));
    }
  });
}

export function sh(args) {
  var script = shQuote(moduleDir + "/bin/menghua_tempo_webui.sh");
  return "sh " + script + (args ? (" " + args) : "");
}

/* 统一把参数数组转成单引号转义的 shell 命令，避免手拼引号或裸空格分参 */
export function shArgs(argv) {
  var parts = [];
  var list = Array.isArray(argv) ? argv : [];
  for (var i = 0; i < list.length; i++) parts.push(shQuote(list[i]));
  return "sh " + shQuote(moduleDir + "/bin/menghua_tempo_webui.sh") + (parts.length ? (" " + parts.join(" ")) : "");
}

/* V3.4.0：跨 APK 包名 UI 偏好持久化（logs/.ui_prefs.json，上限 16KB，离线无 KSU 时静默跳过） */
export async function readModuleUiPrefs() {
  if (!hasKsu()) return { ok: false, exists: false, prefs: null };
  try {
    var res = await execAsync(sh("ui_prefs get"), 8000);
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) return { ok: false, exists: false, prefs: null };
    if (kv.EXISTS !== "1" || !kv._BODY) return { ok: true, exists: false, prefs: null };
    var parsed = JSON.parse(String(kv._BODY).trim());
    if (parsed && typeof parsed === "object") {
      return { ok: true, exists: true, prefs: parsed };
    }
  } catch (e) {}
  return { ok: false, exists: false, prefs: null };
}

export async function writeModuleUiPrefs(prefsObj) {
  if (!hasKsu() || !prefsObj || typeof prefsObj !== "object") return false;
  try {
    var json = JSON.stringify(prefsObj);
    if (!json || json.length > 15360) return false;
    var res = await execAsync(sh("ui_prefs set " + shQuote(json)), 8000);
    var kv = parseKV(res.out);
    return isCmdOk(res, kv);
  } catch (e) {
    return false;
  }
}

// 串行化所有写配置/节点/删除类操作，避免快速连点导致并发写竞争
export function enqueueMutation(fn) {
  var next = mutationQueue.then(fn, fn).then(undefined, function (err) {
    console.error("[mutation]", err);
  });
  mutationQueue = next;
  return next;
}

export function parseKV(text) {
  var out = {};
  var bodySplit = String(text || "").split(/\r?\n---BEGIN---(?:\r?\n|$)/);
  var head = bodySplit[0];
  var lines = head.split(/\r?\n/);
  for (var i = 0; i < lines.length; i++) {
    var line = lines[i];
    var eq = line.indexOf("=");
    if (eq <= 0) continue;
    var k = line.slice(0, eq).trim();
    if (!/^[A-Z][A-Z0-9_]*$/.test(k)) continue;
    out[k] = line.slice(eq + 1).trim();
  }
  if (bodySplit.length > 1) out._BODY = bodySplit.slice(1).join("\n---BEGIN---\n");
  return out;
}

export function isCmdOk(res, kv) {
  return !!(res && res.code === 0 && kv && kv.RESULT === "ok");
}

export function num(v, fallback) {
  if (v === "" || v === null || v === undefined) return fallback !== undefined ? fallback : 0;
  var n = Number(v);
  return isFinite(n) ? n : (fallback !== undefined ? fallback : 0);
}

export function valOr(v, fallback) {
  return (v !== undefined && v !== null && v !== "") ? v : fallback;
}

export function formatCmdError(res, kv, fallbackMsg) {
  var code = (kv && (kv.CODE || kv.ERR)) || (res && res.err) || "";
  var base = ERR_MAP[code] || (fallbackMsg + (code ? (": " + code) : (res && res.code !== 0 ? (" (exit=" + res.code + ")") : "")));
  var detailMap = {
    restore_first: "请先恢复原厂策略",
    shutdown_voltage_rollback_unconfirmed: "回滚结果待确认，请重新读取状态"
  };
  if (kv && kv.DETAIL) return base + " (" + (detailMap[kv.DETAIL] || kv.DETAIL) + ")";
  return base;
}

// ---- 外链跳转：优先唤起本机 App（方案三：三级降级） ----
//
// 背景：KernelSU WebUI 跑在 WebView 内，iframe 触发自定义 scheme 在
// 现代 WebView 中会被静默拦截，window.open 也常被禁用。
// 因此按可靠性从高到低分三级：
//   ① ksu.exec 调 `am start`（root shell，KernelSU 环境下确定可用）
//   ② 顶层 location.href 跳 scheme（WebView 通常允许顶层导航）
//   ③ 回退浏览器打开 https 链接
export function openExternal(scheme, fallback, label) {
  var s = String(scheme || "");
  var fb = String(fallback || "");
  // 协议白名单：仅允许本机 App scheme 与 https，其余一律拒绝
  if (!/^(github|coolmarket|https):\/\//i.test(s) || !/^https:\/\//i.test(fb)) {
    notifyToast("不支持的外部链接");
    return;
  }
  var settled = false;
  var timers = [];
  var amFailRe = /Error|Exception|does not exist|Unable to find|Activity class|not found/i;

  function done() {
    settled = true;
    for (var i = 0; i < timers.length; i++) clearTimeout(timers[i]);
    timers.length = 0;
  }

  function navFallbackWindow() {
    var w = null;
    try {
      w = window.open(fb, "_blank", "noopener");
    } catch (e) {}
    if (!w) {
      try { location.href = fb; } catch (e2) {}
    }
  }

  function openBrowserOnly() {
    if (hasKsu()) {
      execAsync("am start -a android.intent.action.VIEW -d " + shQuote(fb) + " 2>&1", 8000).then(function (r) {
        var outErr = String((r && r.out) || "") + String((r && r.err) || "");
        if (r && r.code === 0 && !amFailRe.test(outErr)) return;
        navFallbackWindow();
      }, navFallbackWindow);
    } else {
      navFallbackWindow();
    }
  }

  function toFallback() {
    if (settled) return;
    done();
    openBrowserOnly();
    notifyToast("未能唤起 App，已尝试改用浏览器打开" + (label ? "（" + label + "）" : ""));
  }

  function tryTopNavigation() {
    try {
      location.href = s;
    } catch (e) {
      toFallback();
      return;
    }
    // 若页面仍在前台（没被切走），1.5s 后回退浏览器
    timers.push(setTimeout(function () {
      if (document.hidden) { done(); return; }
      toFallback();
    }, 1500));
  }

  // scheme 本身就是 https 链接时只打开浏览器一次，不重复跳转也不误报
  if (/^https:\/\//i.test(s)) {
    openBrowserOnly();
    return;
  }

  // ① 通过 root shell 调 am start（参数统一单引号转义）
  if (hasKsu()) {
    execAsync("am start -a android.intent.action.VIEW -d " + shQuote(s) + " 2>&1", 8000).then(function (r) {
      var outErr = String((r && r.out) || "") + String((r && r.err) || "");
      if (r && r.code === 0 && !amFailRe.test(outErr)) { done(); return; }
      tryTopNavigation();
    })["catch"](tryTopNavigation);
    return;
  }

  // ② 顶层导航到 scheme
  tryTopNavigation();
}

/* ================= V2.4.2 阶段 C / V3.4.0 扩展：APK 壳能力封装 ================= */

var appIconCache = {};
var appIconCacheCount = 0;

function shellFallbackFeatures() {
  return {
    available: false,
    tile: false,
    liveNotify: false,
    clipboardRead: false,
    consoleLogcat: false,
    shareFile: false,
    shareImage: false,
    appIcons: false,
    shortcuts: false,
    widget: false,
    tileBinding: "bright_cap",
    liveNotifyEnabled: false,
    liveNotifyMode: "detailed",
    plugSummaryEnabled: true,
    notifPermGranted: false,
    hostFontScale: 1.0,
    sdkInt: 0
  };
}

/* 探测 APK 壳能力；旧壳 / KSU WebUI 无桥接时返回降级对象，绝不抛错 */
export function getShellFeatures() {
  try {
    if (window.ksu && typeof window.ksu.getShellFeaturesJson === "function") {
      var raw = window.ksu.getShellFeaturesJson();
      var obj = typeof raw === "string" ? JSON.parse(raw) : raw;
      if (obj && typeof obj === "object") {
        var f = shellFallbackFeatures();
        f.available = true;
        f.tile = !!obj.tile;
        f.liveNotify = !!obj.liveNotify;
        f.clipboardRead = !!obj.clipboardRead;
        f.consoleLogcat = !!obj.consoleLogcat;
        f.shareFile = !!obj.shareFile;
        f.shareImage = !!obj.shareImage;
        f.appIcons = !!obj.appIcons;
        f.shortcuts = !!obj.shortcuts;
        f.widget = !!obj.widget;
        f.tileBinding = typeof obj.tileBinding === "string" && obj.tileBinding ? obj.tileBinding : "bright_cap";
        f.liveNotifyEnabled = !!obj.liveNotifyEnabled;
        f.liveNotifyMode = obj.liveNotifyMode === "compact" ? "compact" : "detailed";
        f.plugSummaryEnabled = obj.plugSummaryEnabled === undefined ? true : !!obj.plugSummaryEnabled;
        f.notifPermGranted = !!obj.notifPermGranted;
        var hfs = Number(obj.hostFontScale);
        f.hostFontScale = (isFinite(hfs) && hfs > 0.5 && hfs < 3.0) ? hfs : 1.0;
        f.sdkInt = Number(obj.sdkInt) || 0;
        return f;
      }
    }
  } catch (e) {}
  return shellFallbackFeatures();
}

/* 设置插电实时通知展示模式（detailed | compact）；无桥接返回 error:unsupported */
export function setShellLiveNotifyMode(mode) {
  try {
    if (window.ksu && typeof window.ksu.setLiveNotifyMode === "function") {
      var next = mode === "compact" ? "compact" : "detailed";
      var r = window.ksu.setLiveNotifyMode(next);
      return String(r == null ? "" : r);
    }
  } catch (e) {}
  return "error:unsupported";
}

/* 设置快捷磁贴绑定模式；无桥接返回 error:unsupported */
export function setShellTileBinding(mode) {
  try {
    if (window.ksu && typeof window.ksu.setTileBinding === "function") {
      var r = window.ksu.setTileBinding(String(mode == null ? "" : mode));
      return String(r == null ? "" : r);
    }
  } catch (e) {}
  return "error:unsupported";
}

/* 开关充电实时常驻通知；显式传布尔值，无桥接返回 error:unsupported */
export function setShellLiveNotify(enable) {
  try {
    if (window.ksu && typeof window.ksu.setLiveNotifyEnabled === "function") {
      var r = window.ksu.setLiveNotifyEnabled(!!enable);
      return String(r == null ? "" : r);
    }
  } catch (e) {}
  return "error:unsupported";
}

/* 开关拔线瞬间一行静音快充小战报通知；无桥接返回 error:unsupported */
export function setShellPlugSummary(enable) {
  try {
    if (window.ksu && typeof window.ksu.setPlugSummaryEnabled === "function") {
      var r = window.ksu.setPlugSummaryEnabled(!!enable);
      return String(r == null ? "" : r);
    }
  } catch (e) {}
  return "error:unsupported";
}

/* 调用 Android 原生系统分享面板直传模块导出的本地文件（经 TempoShareProvider 白名单校验） */
export function shareShellLocalFile(absPath, mimeType, title) {
  try {
    if (window.ksu && typeof window.ksu.shareLocalFile === "function") {
      var r = window.ksu.shareLocalFile(
        String(absPath == null ? "" : absPath),
        String(mimeType == null ? "application/gzip" : mimeType),
        String(title == null ? "分享诊断文件" : title)
      );
      return String(r == null ? "" : r);
    }
  } catch (e) {}
  return "error:unsupported";
}

/* V3.6.0 F03：调用 APK 壳原生系统分享面板直传本地 Canvas PNG（纯基名白名单 + 长度预校验） */
export function shareShellImageBase64(b64, filename, title) {
  var name = String(filename == null ? "" : filename);
  var data = String(b64 == null ? "" : b64);
  if (!/^menghua-tempo-[A-Za-z0-9._-]+\.png$/.test(name)) return "error:bad_name";
  if (data.indexOf("data:image/png;base64,") === 0) data = data.slice("data:image/png;base64,".length);
  if (!data) return "error:bad_data";
  if (data.length > 5600000) return "error:too_large";
  try {
    if (window.ksu && typeof window.ksu.shareImageBase64 === "function") {
      var r = window.ksu.shareImageBase64(
        data,
        name,
        String(title == null ? "梦华萤律 · 电池体检" : title)
      );
      return String(r == null ? "" : r);
    }
  } catch (e) {}
  return "error:unsupported";
}

/* 按包名读取本机已安装应用真实彩色图标（64x64 PNG Data URI，前端 + Java 双层缓存） */
export function getShellAppIcon(pkg) {
  var clean = String(pkg == null ? "" : pkg).trim();
  if (!clean || clean.length > 128) return "";
  if (Object.prototype.hasOwnProperty.call(appIconCache, clean)) {
    return appIconCache[clean];
  }
  try {
    if (window.ksu && typeof window.ksu.getAppIconBase64 === "function") {
      var uri = String(window.ksu.getAppIconBase64(clean) || "");
      var valid = uri.indexOf("data:image/") === 0 ? uri : "";
      if (valid) {
        if (appIconCacheCount >= 256) {
          appIconCache = {};
          appIconCacheCount = 0;
        }
        appIconCache[clean] = valid;
        appIconCacheCount++;
      }
      return valid;
    }
  } catch (e) {}
  return "";
}

/* 原生读取主剪贴板纯文本；无桥接返回 { supported: false, text: "" } */
export function readShellClipboard() {
  try {
    if (window.ksu && typeof window.ksu.readClipboardText === "function") {
      var t = window.ksu.readClipboardText();
      return { supported: true, text: String(t == null ? "" : t) };
    }
  } catch (e) {}
  return { supported: false, text: "" };
}
