/* 梦华萤律（Menghua Tempo）WebUI —— shell 模块（「萤律」App 壳集成设置，V3.4.0 阶段 5A + 6 项原生扩展）
 * 顶部常驻「桌面入口与原生扩展管理」（管理器 WebUI 与独立 App 内均可一键安装/升级/卸载桌面入口）；
 * 下半部仅当 APK 壳暴露 getShellFeaturesJson 且支持磁贴 / 实时通知时展示原生控制项，
 * KSU WebUI 或旧版壳下优雅降级为温和引导，零控制台报错。 */
import {
  $,
  enqueueMutation,
  execAsync,
  formatCmdError,
  getShellFeatures,
  hasKsu,
  isCmdOk,
  parseKV,
  setShellLiveNotify,
  setShellLiveNotifyMode,
  setShellPlugSummary,
  setShellTileBinding,
  sh
} from "./bridge.js";
import { state } from "./state.js";
import { openModal, openOptionSheet, setSwitch, syncNativeSystemBars, toast } from "./ui-core.js";
import { resolveAvailableTileBindings, tileBindingLabel } from "./v353-w5-pure.js";

// APK 壳系统状态栏/导航栏实时同步（ui-core 实现，供主题切换调用方复用）
export { syncNativeSystemBars };

var shellState = {
  features: null,
  probe: null,
  probeFailed: false,
  probeError: "",
  probeSeq: 0,
  apkBusy: false,
  tileBusy: false,
  liveBusy: false,
  summaryBusy: false,
  pendingPermTarget: "",
  permPending: false,
  pendingLiveIntent: false,
  userLiveBeforePerm: false,
  tileChargeLimit: false
};

/* 新版 APK 在原始能力 JSON 中新增 tileChargeLimit；bridge.js 的规范属性表不透传未知字段，
 * 故此处只读原始桥接 JSON 取布尔能力（纯读、零 su），失败/旧壳一律按 false 收敛。 */
function detectTileChargeLimit() {
  try {
    if (typeof window !== "undefined" && window.ksu && typeof window.ksu.getShellFeaturesJson === "function") {
      var raw = window.ksu.getShellFeaturesJson();
      var obj = typeof raw === "string" ? JSON.parse(raw) : raw;
      return !!(obj && obj.tileChargeLimit === true);
    }
  } catch (e) {}
  return false;
}

function tileFeatureFlags(f) {
  var limit = shellState.tileChargeLimit === true;
  if (f && typeof f.tileChargeLimit === "boolean") limit = f.tileChargeLimit;
  return { tileChargeLimit: limit === true };
}

function availableTileBindings(f) {
  return resolveAvailableTileBindings(tileFeatureFlags(f || shellState.features));
}

function fallbackTileBinding(mode) {
  return tileBindingLabel(mode) ? mode : "bright_cap";
}

function updateDirSummary(f, p) {
  var dirShell = $("dirSettingsShellVal");
  if (!dirShell) return;
  var supported = !!(f && (f.tile || f.liveNotify));
  dirShell.classList.remove("is-ok", "is-warn", "is-muted");
  if (supported) {
    var want = fallbackTileBinding(f.tileBinding);
    var modeTxt = f.liveNotifyMode === "compact" ? "简洁" : "详细";
    dirShell.textContent = tileBindingLabel(want) + (f.liveNotifyEnabled ? (" · 通知(" + modeTxt + ")") : "");
    dirShell.classList.add("is-ok");
    return;
  }
  if (p) {
    var installed = p.PROBE_APK_INSTALLED === "1";
    var bundled = p.PROBE_BUNDLED_APK === "1";
    var curVer = parseInt(p.PROBE_APK_VERSION, 10) || 0;
    var bunVer = parseInt(p.PROBE_BUNDLED_VER, 10) || 0;
    var isLegacyPkg = p.PROBE_APK_PKG === "com.menghua.ace5pro";
    if (installed && bundled && (bunVer > curVer || isLegacyPkg)) {
      dirShell.textContent = "可升级内置版";
      dirShell.classList.add("is-warn");
    } else if (installed) {
      var vName = p.PROBE_APK_NAME || (curVer ? String(curVer) : "");
      dirShell.textContent = "已安装" + (vName ? (" " + vName) : "");
      dirShell.classList.add("is-ok");
    } else if (bundled) {
      dirShell.textContent = "未装 · 可一键安装";
      dirShell.classList.add("is-muted");
    } else {
      dirShell.textContent = "未安装桌面入口";
      dirShell.classList.add("is-muted");
    }
    return;
  }
  dirShell.textContent = "桌面入口管理";
  dirShell.classList.add("is-muted");
}

function renderShellDesktopEntry() {
  var badge = $("shellApkStatusBadge");
  var desc = $("shellApkStatusDesc");
  var installBtn = $("shellInstallApkBtn");
  var uninstallBtn = $("shellUninstallApkBtn");
  var f = shellState.features || getShellFeatures();
  var p = shellState.probe;
  var inApp = !!(f && f.available);

  if (!p) {
    if (badge) {
      badge.className = "badge" + (shellState.probeFailed ? " warn" : (inApp ? " ok" : ""));
      badge.textContent = shellState.probeFailed ? "检测失败" : (inApp ? "当前在 App 内运行" : (hasKsu() ? "检测中…" : "离线预览"));
    }
    if (desc) {
      desc.textContent = shellState.probeFailed
        ? (shellState.probeError + "（可点击重试或稍后再试）")
        : (inApp
          ? "当前正在「萤律」独立桌面入口内运行；已启用桌面 2×2 零耗电小组件、长按图标快捷菜单、插电通知双按钮与原生分享。"
          : "正在检测本机「萤律」桌面入口与模块内置安装包状态…");
    }
    if (installBtn) {
      installBtn.disabled = shellState.apkBusy || !hasKsu();
      installBtn.textContent = shellState.probeFailed ? "重新检测" : (inApp ? "重新安装内置版" : "一键安装桌面入口");
    }
    if (uninstallBtn) {
      uninstallBtn.hidden = !inApp;
      uninstallBtn.disabled = shellState.apkBusy || !hasKsu();
    }
    return;
  }

  var installed = p.PROBE_APK_INSTALLED === "1" || inApp;
  var bundled = p.PROBE_BUNDLED_APK === "1";
  var curVer = parseInt(p.PROBE_APK_VERSION, 10) || 0;
  var bunVer = parseInt(p.PROBE_BUNDLED_VER, 10) || 0;
  var vName = p.PROBE_APK_NAME || (curVer ? ("#" + curVer) : "");
  var isLegacyPkg = p.PROBE_APK_PKG === "com.menghua.ace5pro" && !inApp;
  var hasUpgrade = installed && bundled && (bunVer > curVer || isLegacyPkg);

  if (badge) {
    if (hasUpgrade) {
      badge.className = "badge warn";
      badge.textContent = isLegacyPkg ? "待迁移至萤律新壳" : ("可更新 #" + bunVer);
    } else if (installed) {
      badge.className = "badge ok";
      badge.textContent = "已安装" + (vName ? (" · " + vName) : "");
    } else {
      badge.className = "badge";
      badge.textContent = "未安装";
    }
  }

  if (desc) {
    if (hasUpgrade) {
      desc.textContent = isLegacyPkg
        ? "检测到旧版桌面壳（com.menghua.ace5pro），点击下方按钮可一键无损安装新版「萤律」并自动清理旧桌面图标。"
        : ("本机当前版本 " + (vName || curVer) + "，模块内置更新版本（#" + bunVer + "），可一键覆盖升级。");
    } else if (installed) {
      desc.textContent = inApp
        ? "当前正在「萤律」独立 App 内运行；您可随时将「萤律 2×2」小组件添加至桌面，或长按桌面图标秒切临时充满与游戏模式。"
        : "本机已安装「萤律」桌面入口；从桌面启动或添加桌面 2×2 小组件即可使用磁贴、快捷动作、插电通知与拔线小结。";
    } else if (bundled) {
      desc.textContent = "模块已内置「萤律」桌面入口安装包（无需联网下载），点击下方按钮即可一键安装至桌面；不需要时也可随时一键卸载。";
    } else {
      desc.textContent = "当前模块目录未检出内置 APK 包（apk/menghua_tempo.apk），可从发布页单独安装或刷入完整正式包。";
    }
  }

  if (installBtn) {
    installBtn.hidden = !bundled;
    installBtn.disabled = shellState.apkBusy || !bundled || !hasKsu();
    if (shellState.apkBusy) {
      installBtn.textContent = "正在处理…";
    } else if (hasUpgrade) {
      installBtn.textContent = isLegacyPkg ? "一键升级迁移至「萤律」" : "一键更新至内置新版";
    } else if (installed) {
      installBtn.textContent = "覆盖重装内置桌面入口";
    } else {
      installBtn.textContent = "一键安装桌面入口";
    }
  }

  if (uninstallBtn) {
    uninstallBtn.hidden = !installed;
    uninstallBtn.disabled = shellState.apkBusy || !hasKsu();
  }
  if (shellState.probeFailed) {
    if (badge) { badge.className = "badge warn"; badge.textContent = "刷新失败"; }
    if (desc) desc.textContent = shellState.probeError + "（当前显示上次探测结果）";
  }
}

export async function refreshShellApkProbe() {
  if (!hasKsu()) {
    renderShellDesktopEntry();
    return null;
  }
  var mySeq = ++shellState.probeSeq;
  try {
    var res = await execAsync(sh("probe"), 10000);
    if (mySeq !== shellState.probeSeq) return null;
    var kv = parseKV(res.out);
    if (isCmdOk(res, kv)) {
      shellState.probeFailed = false;
      shellState.probeError = "";
      shellState.probe = kv;
      renderShellDesktopEntry();
      updateDirSummary(shellState.features || getShellFeatures(), kv);
      return kv;
    }
    shellState.probeFailed = true;
    shellState.probeError = formatCmdError(res, kv, "检测桌面入口失败");
  } catch (e) {
    if (mySeq !== shellState.probeSeq) return null;
    shellState.probeFailed = true;
    shellState.probeError = "检测桌面入口异常";
  }
  renderShellDesktopEntry();
  var dir = $("dirSettingsShellVal");
  if (dir) {
    dir.className = "dir-val is-warn";
    dir.textContent = "检测失败，点击重试";
  }
  return null;
}

export function renderShellIntegration(features) {
  var f = features || getShellFeatures();
  shellState.features = f;
  renderShellDesktopEntry();
  updateDirSummary(f, shellState.probe);

  var nativeBox = $("shellNativeControls");
  var tip = $("shellFallbackTip");
  var supported = !!(f && (f.tile || f.liveNotify));
  if (nativeBox) nativeBox.hidden = !supported;
  if (tip) tip.hidden = supported;
  if (!supported) {
    return f;
  }

  var want = fallbackTileBinding(f.tileBinding);
  if ($("tileBindingValue")) $("tileBindingValue").textContent = tileBindingLabel(want);
  var trig = $("tileBindingTrigger");
  if (trig) trig.disabled = !f.tile;
  var sw = $("liveNotifySwitch");
  if (sw) {
    setSwitch("liveNotifySwitch", !!f.liveNotifyEnabled);
    sw.disabled = !f.liveNotify;
  }
  var sumSw = $("plugSummarySwitch");
  if (sumSw) {
    setSwitch("plugSummarySwitch", f.plugSummaryEnabled !== false);
    sumSw.disabled = !f.liveNotify;
  }
  var curMode = f.liveNotifyMode === "compact" ? "compact" : "detailed";
  var mBtns = document.querySelectorAll(".notify-mode-btn[data-notify-mode]");
  for (var mi = 0; mi < mBtns.length; mi++) {
    var mOn = mBtns[mi].getAttribute("data-notify-mode") === curMode;
    mBtns[mi].classList.toggle("active", mOn);
    mBtns[mi].setAttribute("aria-pressed", mOn ? "true" : "false");
    mBtns[mi].disabled = !f.liveNotify;
  }
  var unpluggedTip = $("liveNotifyUnpluggedTip");
  if (unpluggedTip) {
    var plugged = !state.statusFailed && !!(state.status && state.status.WIRED_ONLINE === "1");
    unpluggedTip.hidden = plugged || !f.liveNotifyEnabled;
  }
  return f;
}

function bindDesktopEntryActions() {
  var installBtn = $("shellInstallApkBtn");
  if (installBtn) {
    installBtn.addEventListener("click", function () {
      if (shellState.apkBusy || !hasKsu()) return;
      if (shellState.probeFailed && !shellState.probe) {
        shellState.probeFailed = false;
        renderShellDesktopEntry();
        refreshShellApkProbe();
        return;
      }
      var inApp = !!(shellState.features && shellState.features.available);
      enqueueMutation(async function () {
        shellState.apkBusy = true;
        renderShellDesktopEntry();
        toast(inApp ? "正在覆盖安装内置版（完成后本窗口将自动关闭刷新）…" : "正在静默安装「萤律」桌面入口…");
        try {
          var res = await execAsync(sh("install_apk"), 60000);
          var kv = parseKV(res.out);
          if (isCmdOk(res, kv)) {
            toast("「萤律」桌面入口已安装完成，现在可从系统桌面启动或添加 2×2 小组件");
          } else {
            toast(formatCmdError(res, kv, "安装桌面入口失败"));
          }
        } finally {
          shellState.apkBusy = false;
          await refreshShellApkProbe();
        }
      });
    });
  }

  var uninstallBtn = $("shellUninstallApkBtn");
  if (uninstallBtn) {
    uninstallBtn.addEventListener("click", function () {
      if (shellState.apkBusy || !hasKsu()) return;
      var inApp = !!(shellState.features && shellState.features.available);
      var msg = inApp
        ? "当前正在「萤律」App 内打开：确认卸载后本窗口会立即自动关闭，桌面图标与小组件将被移除。模块本体不受任何影响，您随时可在 KernelSU / APatch / Magisk 管理器的 WebUI 中继续使用或重新一键安装。"
        : "将卸载桌面上的「萤律」App（同时移除桌面小组件、快捷磁贴与充电通知）。主模块本体与后台控流守护完全不受影响，后续随时可在此一键重装。确定卸载？";
      openModal("卸载桌面入口", msg, function () {
        enqueueMutation(async function () {
          shellState.apkBusy = true;
          renderShellDesktopEntry();
          toast("正在卸载桌面入口…");
          try {
            var res = await execAsync(sh("uninstall_apk"), 30000);
            var kv = parseKV(res.out);
            if (isCmdOk(res, kv)) {
              toast("已卸载「萤律」桌面入口（模块本体不受影响）");
            } else {
              toast(formatCmdError(res, kv, "卸载桌面入口失败"));
            }
          } finally {
            shellState.apkBusy = false;
            await refreshShellApkProbe();
          }
        });
      }, { confirmText: "确认卸载", cancelText: "取消", confirmDanger: true });
    });
  }
}

function currentBinding() {
  var f = shellState.features;
  return fallbackTileBinding(f && f.tileBinding);
}

function bindTileSelect() {
  var trig = $("tileBindingTrigger");
  if (!trig) return;
  trig.addEventListener("click", function () {
    if (shellState.tileBusy) return;
    var f = shellState.features;
    if (!f || !f.tile) { toast("当前壳不支持快捷磁贴绑定"); return; }
    var options = availableTileBindings(f);
    openOptionSheet({
      title: "快捷磁贴绑定",
      subtitle: "下拉通知栏快捷磁贴短按执行的动作",
      options: options,
      current: currentBinding(),
      triggerId: "tileBindingTrigger",
      onSelect: function (mode) { applyTileBinding(mode); }
    });
  });
}

function applyTileBinding(mode) {
  if (shellState.tileBusy) return;
  var want = String(mode == null ? "" : mode);
  var prev = currentBinding();
  var allowed = availableTileBindings(shellState.features);
  var allowedOk = false;
  for (var i = 0; i < allowed.length; i++) {
    if (allowed[i].value === want) { allowedOk = true; break; }
  }
  if (!allowedOk) {
    toast("无效的磁贴绑定");
    return;
  }
  if (want === prev) return;
  shellState.tileBusy = true;
  var r = "";
  try { r = setShellTileBinding(want); } catch (e) { r = "error:exception"; }
  shellState.tileBusy = false;
  if (r === "ok") {
    if (shellState.features) shellState.features.tileBinding = want;
    if ($("tileBindingValue")) $("tileBindingValue").textContent = tileBindingLabel(want);
    renderShellIntegration(shellState.features);
    toast("磁贴绑定已更新");
  } else {
    toast("磁贴绑定更新失败：" + (r || "error:unknown"));
  }
}

function bindLiveNotifySwitch() {
  var sw = $("liveNotifySwitch");
  if (!sw) return;
  sw.addEventListener("click", function () {
    if (shellState.liveBusy || shellState.permPending) return;
    var f = shellState.features;
    if (!f || !f.liveNotify) {
      setSwitch("liveNotifySwitch", false);
      return;
    }
    if (f.liveNotifyEnabled) {
      shellState.liveBusy = true;
      var r0 = "";
      try { r0 = setShellLiveNotify(false); } catch (e) { r0 = "error:exception"; }
      shellState.liveBusy = false;
      if (r0 === "ok") {
        f.liveNotifyEnabled = false;
        setSwitch("liveNotifySwitch", false);
        renderShellIntegration(f);
        toast("充电实时通知已关闭");
      } else {
        setSwitch("liveNotifySwitch", true);
        toast("关闭失败：" + (r0 || "error:unknown"));
      }
      return;
    }
    // 开启：need_permission 时保持关闭，等待系统权限回调
    shellState.liveBusy = true;
    shellState.pendingPermTarget = "live";
    shellState.pendingLiveIntent = true;
    shellState.permPending = true;
    setSwitch("liveNotifySwitch", false);
    var r = "";
    try { r = setShellLiveNotify(true); } catch (e) { r = "error:exception"; }
    shellState.liveBusy = false;
    if (r === "ok") {
      shellState.pendingPermTarget = "";
      shellState.permPending = false;
      f.liveNotifyEnabled = true;
      setSwitch("liveNotifySwitch", true);
      renderShellIntegration(f);
      toast("充电实时通知已开启");
    } else if (r === "need_permission") {
      f.liveNotifyEnabled = false;
      setSwitch("liveNotifySwitch", false);
      toast("请在系统弹窗中授予通知权限");
      setTimeout(function () { shellState.permPending = false; }, 30000);
    } else {
      shellState.pendingPermTarget = "";
      shellState.permPending = false;
      f.liveNotifyEnabled = false;
      setSwitch("liveNotifySwitch", false);
      toast("开启失败：" + (r || "error:unknown"));
    }
  });
}

function bindPlugSummarySwitch() {
  var sw = $("plugSummarySwitch");
  if (!sw) return;
  sw.addEventListener("click", function () {
    if (shellState.summaryBusy || shellState.permPending) return;
    var f = shellState.features || getShellFeatures();
    if (!f || !f.liveNotify) {
      setSwitch("plugSummarySwitch", false);
      return;
    }
    var curOn = f.plugSummaryEnabled !== false;
    var nextOn = !curOn;
    shellState.summaryBusy = true;
    if (nextOn) {
      shellState.pendingPermTarget = "summary";
      shellState.userLiveBeforePerm = !!(f.liveNotifyEnabled);
    }
    var r = "";
    try { r = setShellPlugSummary(nextOn); } catch (e) { r = "error:exception"; }
    shellState.summaryBusy = false;
    if (r === "ok") {
      shellState.pendingPermTarget = "";
      shellState.permPending = false;
      f.plugSummaryEnabled = nextOn;
      setSwitch("plugSummarySwitch", nextOn);
      toast(nextOn ? "拔线充电小结通知已开启" : "拔线充电小结通知已关闭");
    } else if (r === "need_permission") {
      f.plugSummaryEnabled = false;
      setSwitch("plugSummarySwitch", false);
      toast("请在系统弹窗中授予通知权限");
      shellState.permPending = true;
      setTimeout(function () { shellState.permPending = false; }, 30000);
    } else if (r === "error:unsupported") {
      shellState.pendingPermTarget = "";
      shellState.permPending = false;
      toast("请更新至最新版「萤律」桌面入口以启用拔线充电小结");
    } else {
      shellState.pendingPermTarget = "";
      shellState.permPending = false;
      setSwitch("plugSummarySwitch", curOn);
      toast("设置拔线小结失败：" + (r || "error:unknown"));
    }
  });
}

/* 系统权限弹窗结果回调（由 MainActivity.onRequestPermissionsResult 调用）
 * granted=true 时 Java 侧已持久化 liveNotify 并按插电态启服，此处同步开关状态。 */
function bindPermissionCallback() {
  window.__menghuaShellNotifyPerm = function (granted) {
    try {
      var target = shellState.pendingPermTarget;
      var liveBefore = !!shellState.userLiveBeforePerm;
      shellState.pendingPermTarget = "";
      shellState.permPending = false;
      var f = getShellFeatures();
      shellState.features = f;
      if (granted === true) {
        f.notifPermGranted = true;
        if (target === "summary") {
          // 新版 APK 不再强写 liveNotify；仅旧壳意外打开且用户原本未开时静默纠偏
          if (f.liveNotifyEnabled === true && !liveBefore) {
            var rlOff = setShellLiveNotify(false);
            if (rlOff === "ok") f.liveNotifyEnabled = false;
          }
          var rsOn = setShellPlugSummary(true);
          f.plugSummaryEnabled = (rsOn === "ok");
          toast(rsOn === "ok" ? "通知权限已授予，拔线小结已开启" : "拔线小结开启失败");
        } else if (target === "live") {
          var rlOn = setShellLiveNotify(shellState.pendingLiveIntent !== false);
          f.liveNotifyEnabled = (rlOn === "ok" && shellState.pendingLiveIntent !== false);
          toast("通知权限已授予，插电时将自动显示实时通知");
        } else {
          // 迟到/重复回调：不改写任何原生偏好，仅按真实状态同步 UI
        }
        shellState.features = getShellFeatures();
        renderShellIntegration(shellState.features);
      } else {
        if (target === "summary") {
          setShellPlugSummary(false);
          f.plugSummaryEnabled = false;
        } else if (target === "live") {
          setShellLiveNotify(false);
          f.liveNotifyEnabled = false;
        }
        f.notifPermGranted = false;
        shellState.features = getShellFeatures();
        renderShellIntegration(shellState.features);
        toast("未授予通知权限，可在系统应用设置中开启");
      }
      shellState.pendingLiveIntent = false;
      shellState.userLiveBeforePerm = false;
    } catch (e) {}
  };
}

function bindLiveNotifyMode() {
  var btns = document.querySelectorAll(".notify-mode-btn[data-notify-mode]");
  for (var i = 0; i < btns.length; i++) {
    btns[i].addEventListener("click", function () {
      var mode = this.getAttribute("data-notify-mode") === "compact" ? "compact" : "detailed";
      var f = shellState.features || getShellFeatures();
      if (!f || !f.liveNotify) {
        toast("当前外壳版本暂不支持通知模式切换");
        return;
      }
      var prev = f.liveNotifyMode || "detailed";
      if (mode === prev) return;
      var r = setShellLiveNotifyMode(mode);
      if (r === "ok") {
        f.liveNotifyMode = mode;
        renderShellIntegration(f);
        toast(mode === "compact" ? "实时通知已切换为简洁模式" : "实时通知已切换为详细模式");
      } else if (r === "error:unsupported") {
        toast("请升级至「萤律」V2.5.3+ 以支持简洁/详细双态通知");
      } else {
        toast("切换通知模式失败：" + (r || "error:unknown"));
      }
    });
  }
}

export function bindShellIntegration() {
  shellState.tileChargeLimit = detectTileChargeLimit();
  renderShellIntegration();
  bindDesktopEntryActions();
  bindTileSelect();
  bindLiveNotifySwitch();
  bindPlugSummarySwitch();
  bindLiveNotifyMode();
  bindPermissionCallback();
  window.__menghuaShellSync = function () {
    try { renderShellIntegration(); } catch (e) {}
  };
}
