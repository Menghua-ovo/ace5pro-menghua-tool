/* 梦华 Ace 5 Pro 工具箱 WebUI —— shell 模块（APK 壳集成设置，V2.4.2 阶段 C）
 * 仅当 APK 壳暴露 getShellFeaturesJson 且支持磁贴 / 实时通知时展示原生控制项；
 * KSU WebUI 或旧版 20306 壳下优雅降级为单行只读提示，零控制台报错。 */
import { $, getShellFeatures, setShellLiveNotify, setShellTileBinding } from "./bridge.js";
import { openOptionSheet, setSwitch, syncNativeSystemBars, toast } from "./ui-core.js";

// APK 壳系统状态栏/导航栏实时同步（ui-core 实现，供主题切换调用方复用）
export { syncNativeSystemBars };

var TILE_BINDINGS = {
  "bright_cap": "亮屏快充开关",
  "preset:daily": "日常均衡",
  "preset:turbo": "极速快充",
  "preset:gentle": "低温护电池",
  "preset:gaming": "边玩边充"
};

var shellState = {
  features: null,
  tileBusy: false,
  liveBusy: false
};

export function renderShellIntegration(features) {
  var f = features || getShellFeatures();
  shellState.features = f;
  var nativeBox = $("shellNativeControls");
  var tip = $("shellFallbackTip");
  var supported = !!(f && (f.tile || f.liveNotify));
  if (nativeBox) nativeBox.hidden = !supported;
  if (tip) tip.hidden = supported;
  var dirShell = $("dirSettingsShellVal");
  if (!supported) {
    if (dirShell) {
      dirShell.textContent = "需 V2.4.2+ APK 壳";
      dirShell.classList.remove("is-ok", "is-warn", "is-muted");
      dirShell.classList.add("is-muted");
    }
    return f;
  }

  var want = TILE_BINDINGS[f.tileBinding] ? f.tileBinding : "bright_cap";
  if ($("tileBindingValue")) $("tileBindingValue").textContent = TILE_BINDINGS[want];
  if (dirShell) {
    dirShell.textContent = TILE_BINDINGS[want] + (f.liveNotifyEnabled ? " · 通知开" : "");
    dirShell.classList.remove("is-ok", "is-warn", "is-muted");
    dirShell.classList.add("is-ok");
  }
  var trig = $("tileBindingTrigger");
  if (trig) trig.disabled = !f.tile;
  var sw = $("liveNotifySwitch");
  if (sw) {
    setSwitch("liveNotifySwitch", !!f.liveNotifyEnabled);
    sw.disabled = !f.liveNotify;
  }
  return f;
}

function currentBinding() {
  var f = shellState.features;
  return (f && TILE_BINDINGS[f.tileBinding]) ? f.tileBinding : "bright_cap";
}

function bindTileSelect() {
  var trig = $("tileBindingTrigger");
  if (!trig) return;
  trig.addEventListener("click", function () {
    if (shellState.tileBusy) return;
    var f = shellState.features;
    if (!f || !f.tile) { toast("当前壳不支持快捷磁贴绑定"); return; }
    var keys = Object.keys(TILE_BINDINGS);
    var options = [];
    for (var i = 0; i < keys.length; i++) {
      options.push({ value: keys[i], label: TILE_BINDINGS[keys[i]] });
    }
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
  var prev = currentBinding();
  if (!TILE_BINDINGS[mode]) {
    toast("无效的磁贴绑定");
    return;
  }
  if (mode === prev) return;
  shellState.tileBusy = true;
  var r = "";
  try { r = setShellTileBinding(mode); } catch (e) { r = "error:exception"; }
  shellState.tileBusy = false;
  if (r === "ok") {
    if (shellState.features) shellState.features.tileBinding = mode;
    if ($("tileBindingValue")) $("tileBindingValue").textContent = TILE_BINDINGS[mode];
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
    if (shellState.liveBusy) return;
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
    setSwitch("liveNotifySwitch", false);
    var r = "";
    try { r = setShellLiveNotify(true); } catch (e) { r = "error:exception"; }
    shellState.liveBusy = false;
    if (r === "ok") {
      f.liveNotifyEnabled = true;
      setSwitch("liveNotifySwitch", true);
      renderShellIntegration(f);
      toast("充电实时通知已开启");
    } else if (r === "need_permission") {
      f.liveNotifyEnabled = false;
      setSwitch("liveNotifySwitch", false);
      toast("请在系统弹窗中授予通知权限");
    } else {
      f.liveNotifyEnabled = false;
      setSwitch("liveNotifySwitch", false);
      toast("开启失败：" + (r || "error:unknown"));
    }
  });
}

/* 系统权限弹窗结果回调（由 MainActivity.onRequestPermissionsResult 调用）
 * granted=true 时 Java 侧已持久化并按插电态启服，此处禁止再次调用 setShellLiveNotify(true)。 */
function bindPermissionCallback() {
  window.__menghuaShellNotifyPerm = function (granted) {
    try {
      if (!shellState.features) shellState.features = getShellFeatures();
      if (granted === true) {
        shellState.features.liveNotifyEnabled = true;
        shellState.features.notifPermGranted = true;
        setSwitch("liveNotifySwitch", true);
        toast("通知权限已授予，插电时将自动显示实时通知");
      } else {
        shellState.features.liveNotifyEnabled = false;
        shellState.features.notifPermGranted = false;
        setSwitch("liveNotifySwitch", false);
        toast("未授予通知权限，可在系统应用设置中开启");
      }
    } catch (e) {}
  };
}

export function bindShellIntegration() {
  renderShellIntegration();
  bindTileSelect();
  bindLiveNotifySwitch();
  bindPermissionCallback();
  window.__menghuaShellSync = function () {
    try { renderShellIntegration(); } catch (e) {}
  };
}
