/* 梦华萤律（Menghua Tempo）WebUI —— overview 模块（由 webroot-src 构建为 webroot/app.js） */
import { DTBO_REPO_URL, DTBO_TOOL_PKG, HOOK_FAIL_SHORT, HOOK_FAIL_TEXT, KMI_STATUS_TEXT, LIVE_MAX, PHASE_MAP, PROTO_MAP, SHELL_INJECT_STATE_TEXT } from "./constants.js";
import { $, execAsync, formatCmdError, hasKsu, isCmdOk, num, openExternal, parseKV, sh, shQuote } from "./bridge.js";
import { isPkr110Device } from "./registry.js";
import { hooks, runtime, setBusy, state } from "./state.js";
import { createInlineNotice, layerBackPush, layerBackRequestClose, popModalFocus, pushModalFocus, setSwitch, syncScrollLock, toast } from "./ui-core.js";
import { fillTuningForm, fmtZramSize, jierongAdviceText, ppsUnlockStatText, renderAppChargeControls, renderBrightCap, renderBypassBuckControls, renderChargeLimitControls, renderDisplayOc, renderNightModeControls, renderPdWiredBoost, renderPresets, renderPps55w, renderProtoPreset, renderShellInjectControls, renderVolumeControls, renderZramControls } from "./tuning.js";
import { appLabel, renderTouchAuto, renderTouchRate } from "./touch.js";
import { appChargeProfileLabel, buildReasonItems, chargeOffTileStates, formatClockHm, formatMiB, formatTrueHealthSummary, formatZramRatio, pdWiredBoostViewState, pps55wViewState, protoPresetLabel, resolveHeroPrimaryReason, resolveOverviewScenario, resolveShutdownView, volumePendingState, zramLz4kdsState } from "./strategy.js";
import { openSubpage, renderSubpageSummaries } from "./subpages.js";
import { maybeRefreshReasonTimeline } from "./timeline.js";
import { renderTempSessionCard } from "./temp-session.js";
import { parseSvoocStat, parseTfgState } from "./v360-pure.js";

var polling = false;
var statusGen = 0;

var lastNoticeKey = null;

function touchXmlText(d) {
  var modelKnown = !!(d && (d.DEVICE_MODEL || d.DEVICE_TIER));
  var xmlCapable = modelKnown && isPkr110Device(d);
  return xmlCapable
    ? "触控 XML 在开机时按开关状态挂载。"
    : "当前机型不挂载 24811 静态触控 XML（仅 PKR110 适配）。";
}

function syncStatusErrorNotice(msg) {
  var host = $("notices");
  if (!host) return;
  var old = host.querySelector('[data-load-err-for="status"]');
  if (old && old.parentNode) old.parentNode.removeChild(old);
  if (!msg) return;
  var n = createInlineNotice("danger", "状态读取失败：" + msg + "（旧数值已隐藏）", {
    label: "重试",
    onClick: function () { loadStatus(true); }
  });
  n.setAttribute("data-load-err-for", "status");
  host.appendChild(n);
}

function markSubpageSummariesFailed() {
  var els = document.querySelectorAll('[id^="dir"][id$="Val"]');
  for (var i = 0; i < els.length; i++) {
    els[i].textContent = "读取失败";
    els[i].classList.remove("is-ok", "is-warn", "is-muted");
    els[i].classList.add("is-warn");
    var sub = $(els[i].id + "Sub");
    if (sub) { sub.textContent = ""; sub.hidden = true; }
  }
}

function updateProtoRowNodeState(pillId, enabled, disActive, disVal, isHt) {
  var el = $(pillId);
  if (!el) return;
  var forcedOff = (disActive === "1" && disVal === "1");
  el.className = "node-pill";
  if (forcedOff) {
    el.classList.add("warn");
    el.textContent = enabled ? "节点仍禁用(待同步)" : "节点已禁用";
  } else if (!enabled && isHt) {
    el.classList.add("warn");
    el.textContent = "高温放行(延迟生效)";
  } else if (!enabled) {
    el.classList.add("offline");
    el.textContent = "节点未禁用(待同步)";
  } else {
    el.classList.add("ok");
    el.textContent = "节点已放行";
  }
}

function updateHookNodePill(pillId, cfgOn, kernelOn, hookLoaded, isHt, koDegraded) {
  var el = $(pillId);
  if (!el) return;
  el.className = "node-pill";
  if (!hookLoaded) {
    el.classList.add("offline");
    el.textContent = "模块未加载";
  } else if (koDegraded) {
    el.classList.add("offline");
    el.textContent = "钩子已降级";
  } else if (kernelOn) {
    if (cfgOn) {
      el.classList.add("ok");
      el.textContent = "内核生效中";
    } else {
      el.classList.add("warn");
      el.textContent = "待释放关闭";
    }
  } else if (cfgOn && isHt) {
    el.classList.add("warn");
    el.textContent = "高温已暂关";
  } else if (cfgOn) {
    el.classList.add("offline");
    el.textContent = "待接管启用";
  } else {
    el.classList.add("offline");
    el.textContent = "未启用";
  }
}

function addNotice(kind, text, onClick) {
  var host = $("notices");
  if (!host) return;
  var box = document.createElement("div");
  box.className = "notice " + kind;
  var ico = document.createElement("div");
  ico.className = "notice-ico";
  var sp = document.createElement("span");
  sp.textContent = kind === "ok" ? "✓" : (kind === "danger" ? "!" : "i");
  ico.appendChild(sp);
  var msg = document.createElement("div");
  msg.textContent = text;
  box.appendChild(ico);
  box.appendChild(msg);
  if (typeof onClick === "function") {
    box.classList.add("is-clickable");
    box.setAttribute("role", "button");
    box.tabIndex = 0;
    box.addEventListener("click", onClick);
    box.addEventListener("keydown", function (ev) {
      if (ev.key === "Enter" || ev.key === " ") {
        ev.preventDefault();
        onClick();
      }
    });
  }
  host.appendChild(box);
}

// full_stat = "seen blocked kprobe_ok"
function parseFullStat(d) {
  var p = String((d && d.FULL_STAT) || "").trim().split(/\s+/);
  return {
    seen: p.length >= 1 ? num(p[0], 0) : 0,
    blocked: p.length >= 2 ? num(p[1], 0) : 0,
    kprobeOk: p.length >= 3 ? p[2] !== "0" : true
  };
}
function fullBlocked(d) {
  return String(parseFullStat(d).blocked);
}

// warm_stat = "u_ok u_cap u_act u_orig p_ok p_cap p_act p_orig calls patched skipped"
function parseWarmStat(d) {
  var p = String((d && d.WARM_STAT) || "").trim().split(/\s+/);
  if (p.length < 11) {
    return { valid: false, uOk: false, uCap: false, uAct: false, uOrig: 0, pOk: false, pCap: false, pAct: false, pOrig: 0, calls: 0, patched: 0, skipped: 0 };
  }
  return {
    valid: true,
    uOk: p[0] === "1", uCap: p[1] === "1", uAct: p[2] === "1", uOrig: num(p[3], 0),
    pOk: p[4] === "1", pCap: p[5] === "1", pAct: p[6] === "1", pOrig: num(p[7], 0),
    calls: num(p[8], 0), patched: num(p[9], 0), skipped: num(p[10], 0)
  };
}

function updateWarmNodePill(pillId, d, isHt) {
  var el = $(pillId);
  if (!el) return;
  el.className = "node-pill";
  if (!d || d.HOOK_LOADED !== "1") {
    el.classList.add("offline");
    el.textContent = "模块未加载";
    return;
  }
  if (d.KO_FALLBACK === "1") {
    el.classList.add("offline");
    el.textContent = "钩子已降级";
    return;
  }
  var ws = parseWarmStat(d);
  if (ws.valid && !ws.uOk && !ws.pOk) {
    el.classList.add("warn");
    el.textContent = "探针未注册";
  } else if (d.WARM_HOOK === "1") {
    el.classList.add("ok");
    el.textContent = (ws.uAct || ws.pAct) ? "已升至 49.5°C" : "已开启待捕获";
  } else if (isHt) {
    el.classList.add("warn");
    el.textContent = "高温已恢复";
  } else {
    el.classList.add("offline");
    el.textContent = "待插电自动启用";
  }
}

function renderKvTwoLine(el, mainText, subText) {
  if (!el) return;
  el.textContent = "";
  el.appendChild(document.createTextNode(mainText || "—"));
  if (subText) {
    var sub = document.createElement("small");
    sub.className = "kv-sub";
    sub.textContent = subText;
    el.appendChild(sub);
  }
}

function hookFailReasonText(reason) {
  var k = String(reason || "none");
  if (k === "none") return "";
  return HOOK_FAIL_TEXT[k] || HOOK_FAIL_TEXT.unknown;
}

function kmiStatusReasonText(status) {
  var k = String(status || "");
  if (k === "uname_spoof_suspect") return HOOK_FAIL_TEXT.susfs_uname_spoof;
  if (k === "nonstandard_kmi") return HOOK_FAIL_TEXT.nonstandard_kmi;
  if (k === "unknown") return "无法识别内核 KMI：uname -r 与 /proc/version 均无法解析出标准 GKI KMI。当前模块内置多 KMI 内核模块（GKI 6.6 / 6.12，实验性 6.1 / 6.18），请确认运行官方 GKI 内核；模块已 fail-closed 降级用户态控流，不会盲插 KO。";
  return "";
}

function isTfgDeratingActive(tfgInfo) {
  if (!tfgInfo || !tfgInfo.sampled || !tfgInfo.fresh) return false;
  if (tfgInfo.deratingKnown) return tfgInfo.derating;
  return tfgInfo.temp >= 720;
}

function renderDiagHookStates(d, hookLoaded) {
  var kmi = String(d.KMI_STATUS || "unknown");
  var kmiLabel = KMI_STATUS_TEXT[kmi] || KMI_STATUS_TEXT.unknown;
  renderKvTwoLine(
    $("kmiState"),
    kmiLabel,
    "KMI_KEY " + (d.KMI_KEY || "—") + " · HOOK_LOADED " + (hookLoaded ? "1" : "0") + " · KO_FALLBACK " + (d.KO_FALLBACK || "0")
  );
  var reason = String(d.HOOK_FAIL_REASON || "none");
  var reasonShort = reason === "none" ? "未发现钩子失败" : (HOOK_FAIL_SHORT[reason] || HOOK_FAIL_SHORT.unknown);
  var reasonLong = reason === "none" ? "HOOK_FAIL_REASON=none" : (HOOK_FAIL_TEXT[reason] || HOOK_FAIL_TEXT.unknown) + " (" + reason + ")";
  renderKvTwoLine($("hookFailState"), reasonShort, reasonLong);
  var rawAbi = String(d.KO_ABI || d.CVCHG_KO_ABI || "").trim();
  var validAbi = /^\d+$/.test(rawAbi) && Number(rawAbi) > 0;
  var targetAbi = String(d.KO_TARGET_ABI || "10").trim() || "10";
  renderKvTwoLine(
    $("hookAbiState"),
    hookLoaded ? (validAbi ? ("ko_abi=" + rawAbi) : "ko_abi=未知") : "未加载",
    hookLoaded
      ? (validAbi ? ("KMI " + (d.KMI_KEY || "—")) : ("实读无效 · 目标 ABI " + targetAbi + " · KMI " + (d.KMI_KEY || "—")))
      : ("目标 ABI " + targetAbi + " · 等待加载")
  );
  var tfgInfo = parseTfgState(d);
  var tfgMain = !tfgInfo.sampled
    ? "未采样"
    : ((tfgInfo.temp / 10).toFixed(1) + "°C" + (!tfgInfo.fresh ? "（样本陈旧 >15s）" : ""));
  var tfgSub = !tfgInfo.sampled
    ? (tfgInfo.raw ? "探针未就绪 · 无有效采样" : "探针未就绪 · TFG_STAT 为空")
    : ("探针就绪 · 采样 #" + (tfgInfo.seq > 0 ? tfgInfo.seq : "—"));
  renderKvTwoLine($("tfgState"), tfgMain, tfgSub);
  if ($("tfgState")) $("tfgState").title = tfgInfo.raw || "TFG_STAT 为空";
  var svs = parseSvoocStat(d);
  var svMain = svs.valid
    ? ("SVOOC 加速 · curr " + (svs.currOk ? "✓" : "✗") + " / full " + (svs.fullOk ? "✓" : "✗") + " / warm " + (svs.warmOk ? "✓" : "✗"))
    : "SVOOC 状态不可用";
  var svSub = "IBUS " + num(d.SVOOC_IBUS_MA, 0) + "mA · INIT " + num(d.SVOOC_INIT_CAP_MA, 0) + "mA · txbuff " +
    (svs.txbuffKnown ? (svs.txbuffOk ? "✓" : "✗") : "—") + " · " +
    (svs.warmAct ? "活跃" : "待机") + (svs.currPatched ? " · 电流已改写" : "");
  renderKvTwoLine($("svoocState"), svMain, svSub);
  if ($("svoocState")) $("svoocState").title = svs.raw || "svooc_stat 为空";
  var siState = String(d.SHELL_INJECT_STATE || "");
  var siText = SHELL_INJECT_STATE_TEXT[siState] || (siState || "—");
  renderKvTwoLine(
    $("diagShellInjectState"),
    siText,
    "ACTIVE " + (d.SHELL_INJECT_ACTIVE || "0") + " · NODE " + (d.SHELL_INJECT_NODE_OK || "0") + " · GATE " + (num(d.SHELL_INJECT_GATE_TEMP, 0) / 10).toFixed(1) + "°C"
  );
  var bbOn = d.CFG_BYPASS_FORCE_BUCK === "1";
  var bbActive = d.BYPASS_FORCE_BUCK === "1";
  var bbNode = d.PLC_FORCE_BUCK_NODE_OK === "1";
  renderKvTwoLine(
    $("diagBypassBuckState"),
    bbOn ? (bbActive ? "已开启 · 生效中" : "已开启 · 待触发") : "已关闭",
    "NODE " + (bbNode ? "可用" : "不可用") + " · ACTIVE " + (bbActive ? "1" : "0")
  );
  var koErr = String(d.KO_LAST_ERR || "").trim();
  renderKvTwoLine($("koLastErrState"), koErr || "无", koErr ? "最近一次 KO 加载/解析错误" : "KO_LAST_ERR 为空");
  var canaryTripped = d.SVOOC_CANARY === "1";
  renderKvTwoLine($("svoocCanaryState"), canaryTripped ? "已熔断" : "正常", canaryTripped ? "SVOOC 内核金丝雀已熔断，已自动回退保护" : "SVOOC_CANARY=0");
  if ($("svoocCanaryAlert")) $("svoocCanaryAlert").hidden = !canaryTripped;
  renderKvTwoLine($("ppsUnlockStatState"), ppsUnlockStatText(d.PPS_UNLOCK_STAT), "");
}

function renderModuleStatus(d) {
  renderFeatureOverview(d);
}

/* V3.2.0 3C：新版「状态」主页 6 格功能落地总览实时渲染 */
function setOvTile(id, tone, mainText, subText) {
  var el = $(id);
  if (!el) return;
  el.className = "ov-tile" + (tone ? " " + tone : "");
  var m = $(id + "Main"), s = $(id + "Sub");
  if (m) m.textContent = mainText || "—";
  if (s) s.textContent = subText || "";
}

function renderFeatureOverview(d) {
  // 头部守护运行胶囊
  var svcPill = $("ovSvcPill");
  if (svcPill) {
    var svcUp = num(d.SVC_PID, 0) > 0;
    var zwUp = num(d.ZW_PID, 0) > 0;
    svcPill.className = "badge is-tappable " + (svcUp ? "ok" : "warn");
    var chargeOnNow = d.CFG_CHARGE_ENABLE !== "0";
    svcPill.textContent = svcUp ? ((zwUp && chargeOnNow) ? "守护活跃 · 控充中 ›" : "守护运行中 ›") : "服务未运行 ›";
  }

  // 1. ZRAM / LZ4KDS 内存压缩（非 PKR110 外机自动切为通用标题「ZRAM 内存压缩」）
  var isPkr110 = isPkr110Device(d);
  var lzTitleEl = $("ovLz4kdsTitle");
  if (lzTitleEl) lzTitleEl.textContent = isPkr110 ? "LZ4KDS 内存压缩" : "ZRAM 内存压缩";
  var bState = zramLz4kdsState(d);
  var ratioTxt = formatZramRatio(d.ZRAM_MM_ORIG_BYTES, d.ZRAM_MM_COMPR_BYTES);
  var savedTxt = formatMiB(d.ZRAM_SDDC_SAVED_BYTES);
  var isSddcDefer = d.ZRAM_LZ4KDS_CONFLICT_KIND === "sddc" || d.ZRAM_LZ4KDS_DEFER_SOURCE === "sddc";
  if (d.ZRAM_LZ4KDS_CONFLICT === "1") {
    setOvTile(
      "ovLz4kds",
      "warn",
      isSddcDefer ? "SDDC 已激活 · 已让渡" : "外挂接管 · 已让渡",
      (isSddcDefer ? "当前 ZRAM 已激活 SDDC" : (d.ZRAM_LZ4KDS_EXT_ID || "独立模块")) + (ratioTxt !== "—" ? (" · " + ratioTxt) : "")
    );
  } else if (isPkr110 && bState.key === "active") {
    var sub1 = (savedTxt !== "—" ? ("省 " + savedTxt) : fmtZramSize(d.ZRAM_SIZE_ACTIVE_MB || d.CFG_ZRAM_SIZE_MB)) + (ratioTxt !== "—" ? (" (" + ratioTxt + ")") : "");
    setOvTile("ovLz4kds", "ok", "内置生效 · " + (d.ZRAM_ALGO_ACTIVE || "lz4kds"), sub1);
  } else if (isPkr110 && bState.key === "pending") {
    setOvTile("ovLz4kds", "warn", "已写入 · 待重启", "重启后生效内置 LZ4KDS");
  } else if (d.CFG_ZRAM_ENABLE === "1") {
    var algo = String(d.ZRAM_ALGO_ACTIVE || d.CFG_ZRAM_ALGO || "zstd");
    setOvTile("ovLz4kds", "ok", (isPkr110 ? "原厂 " : "") + algo + (ratioTxt !== "—" ? (" (" + ratioTxt + ")") : ""), fmtZramSize(d.ZRAM_SIZE_ACTIVE_MB || d.CFG_ZRAM_SIZE_MB));
  } else {
    var defaultAlgo = String(d.ZRAM_ALGO_ACTIVE || "").trim();
    var defaultMb = fmtZramSize(d.ZRAM_SIZE_ACTIVE_MB);
    var universalSub = (!isPkr110 && defaultAlgo && defaultMb !== "—")
      ? ("系统默认 " + defaultMb + " · " + defaultAlgo + (ratioTxt !== "—" ? (" (" + ratioTxt + ")") : ""))
      : (ratioTxt !== "—" ? ("系统默认 · " + ratioTxt) : (isPkr110 ? "点击配置 ZRAM / LZ4KDS" : "点击配置 ZRAM 容量与算法"));
    setOvTile("ovLz4kds", "offline", "未启用", universalSub);
  }

  var offTiles = chargeOffTileStates(d);
  if (offTiles) {
    for (var oti = 0; oti < offTiles.length; oti++) {
      var ot = offTiles[oti];
      setOvTile(ot.id, ot.tone, ot.mainText, ot.subText);
    }
  } else {
    // 2. 55W PPS（合并展示，不区分底层 DTBO / 内核路径）
    var p55 = pps55wViewState(d);
    setOvTile("ovPps55w", p55.tone, p55.label, p55.sub);

    // 3. 自定义停充 / 夜间慢充
    var limOn = d.CFG_CHARGE_LIMIT_ENABLE === "1";
    var nightOn = d.CFG_NIGHT_MODE_ENABLE === "1";
    if (d.TEMP_FULL_ONCE_ACTIVE === "1") {
      setOvTile("ovLimitNight", "ok", "临时充满 100%", "本次忽略停充 · 拔线还原");
    } else if (limOn || nightOn) {
      var parts = [];
      var nightEndHm = String(d.CFG_NIGHT_END_HM || "07:00").trim() || "07:00";
      var holdRaw = Number(d.CFG_NIGHT_HOLD_SOC);
      var holdSoc = (nightOn && isFinite(holdRaw) && holdRaw >= 70 && holdRaw <= 95) ? Math.round(holdRaw) : 0;
      var holdActive = d.NIGHT_HOLD_ACTIVE === "1" ||
        ((d.CTL_PHASE === "charge_limit" || d.CHARGE_LIMIT_ACT_MODE === "suspend_mmi" || d.CHARGE_LIMIT_ACT_MODE === "plc_passthrough") &&
          String(d.EFF_CHARGE_LIMIT_SOURCE || "") === "night_hold");
      if (limOn) parts.push("停充 " + Math.round(num(d.CFG_CHARGE_LIMIT_SOC, 85)) + "%");
      if (nightOn) parts.push("夜间 " + String(d.CFG_NIGHT_START_HM || "23:00"));
      if (holdSoc > 0) parts.push("夜间停充 " + holdSoc + "%（" + nightEndHm + " 放开）");
      var actSub = holdActive && holdSoc > 0 ? ("夜间暂缓停充生效中 · " + nightEndHm + " 放开充满")
        : d.CHARGE_LIMIT_ACT_MODE === "suspend_mmi" ? "停充生效中"
        : (d.CHARGE_LIMIT_ACT_MODE === "plc_passthrough" ? "PLC 旁路让渡中"
          : (d.NIGHT_MODE_ACTIVE === "1" ? ("夜间慢充生效中" + (holdSoc > 0 ? (" · " + nightEndHm + " 放开充满") : "")) : "已就绪 · 按条件触发"));
      setOvTile("ovLimitNight", "ok", parts.join(" · "), actSub);
    } else {
      setOvTile("ovLimitNight", "offline", "未开启", "按需配置停充与夜间慢充");
    }

    // 4. 前台联动 / 本次协议预设
    var preset = String(d.PROTO_PRESET_ACTIVE || "auto");
    var appOn = d.CFG_APP_CHARGE_ENABLE === "1";
    var appCnt = Math.round(num(d.APP_CHARGE_RULE_COUNT, 0));
    if (preset !== "auto") {
      setOvTile("ovAppProto", "warn", "仅本次 · " + protoPresetLabel(preset), appOn ? ("前台联动 " + appCnt + " 条规则") : "拔线 4s 自动还原");
    } else if (appOn) {
      setOvTile("ovAppProto", "ok", d.APP_CHARGE_ACTIVE === "1" ? ("命中 · " + appChargeProfileLabel(d.APP_CHARGE_PROFILE)) : ("前台联动 · " + appCnt + " 条"), "协议协商：自动");
    } else {
      setOvTile("ovAppProto", "offline", "自动协商", "前台联动未开启");
    }

    // 5. 智能温控 / 亮屏快充
    var thVal = (num(d.CFG_THERMAL_TARGET, 500) / 10).toFixed(1) + "°C";
    var brOn = d.CFG_BRIGHT_SCREEN_CAP_ENABLE === "1";
    var brMa = Math.round(num(d.CFG_BRIGHT_SCREEN_CAP_MAX, 8000));
    var brLabel = brOn ? ("亮屏 " + (brMa % 1000 === 0 ? (brMa / 1000 + "A") : (brMa + "mA"))) : "亮屏原厂";
    setOvTile("ovThermalBright", "ok", thVal + " · " + brLabel, "息屏上限 " + Math.round(num(d.CFG_SCREEN_OFF_CAP_MAX, 13700)) + " mA");
  }

  // 6. 系统增强速览
  var tOn = d.CFG_TOUCH_ENABLE !== "0";
  var tTxt = tOn ? (Math.round(num(d.CFG_TOUCH_RATE, 360)) + "Hz") : "触控关";
  var vCfg = Math.round(num(d.CFG_MEDIA_VOLUME_STEPS, 30));
  var vTxt = vCfg === 0 ? "音量原厂" : ("音量 " + vCfg + "阶");
  var jOn = d.CFG_SHUTDOWN_ENABLE !== "0";
  var jTxt = jOn ? ("解容 " + Math.round(num(d.CFG_GAUGE_SHUTDOWN_VOLTAGE, 2800)) + "mV") : "解容关";
  var pOn = d.CFG_LOW_BATT_HOLD_ENABLE === "1";
  var pTxt = pOn ? "防省电开" : "防省电关";
  var anySysOn = tOn || vCfg > 0 || jOn || pOn;
  setOvTile("ovSysQuick", anySysOn ? "ok" : "offline", tTxt + " · " + vTxt, jTxt + " · " + pTxt);
}

// puc_stat = "calls patched kprobe_ok poisoned src desc_off skipped reason"
function ladderStateText(d, compact) {
  if (!d || d.HOOK_LOADED !== "1") return compact ? "未加载" : "模块未加载";
  var p = ((d.PUC_STAT) || "").split(/\s+/);
  if (p.length >= 8) {
    if (p[3] === "1") return compact ? "已停写 (需重置)" : "已停写（校验失败，需重置）";
    if (p[2] === "0") return compact ? "未注册" : "未注册（锚点解析失败）";
  }
  if (d.LADDER_HOOK === "1") return compact ? "生效中" : "内核生效中";
  if (d.CFG_LADDER_HOOK_ENABLE !== "0") return compact ? "待接管启用" : "已配置（待接管启用）";
  return "未启用";
}

function renderNotices(d) {
  var hasK = hasKsu();
  var isHt = d.CTL_PHASE === "high_temp" || d.HT_HOLD === "1";
  var isBypass = d.CTL_PHASE === "bypass" || d.PLC_BYPASS === "1";
  var key = [
    hasK ? 1 : 0,
    d.MOD_DISABLED || "",
    d.HOOK_LOADED || "",
    d.KO_FALLBACK || "",
    d.LADDER_HOOK || "",
    d.FULL_HOOK || "",
    d.WARM_HOOK || "",
    d.CFG_FULL_HOOK_ENABLE || "",
    d.CFG_LADDER_HOOK_ENABLE || "",
    d.CTL_PHASE || "",
    d.HT_HOLD || "",
    d.PLC_BYPASS || "",
    d.ZW_PID || "",
    d.CFG_UFCS_ENABLE || "",
    d.CFG_VOOC_ENABLE || "",
    d.CFG_PPS_ENABLE || "",
    d.PROTO_PRESET_ACTIVE || "",
    d.WIRED_ONLINE || "",
    d.CHARGE_TYPE || "",
    d.CFG_THERMAL_TARGET || "",
    d.CFG_ENGAGE_MAX_TEMP || "",
    d.CFG_ENGAGE_RESUME_TEMP || "",
    d.CFG_FAILSAFE_RECOVER_MV || "",
    d.CFG_TOUCH_ENABLE || "",
    d.CFG_TOUCH_RATE || "",
    d.TOUCH_AVAILABLE || "",
    d.TOUCH_APPLIED || "",
    d.TOUCH_LOOP_PID || "",
    d.CFG_MEDIA_VOLUME_STEPS || "",
    d.MEDIA_VOLUME_ACTIVE || "",
    d.MEDIA_VOLUME_PROP_MANAGED || "",
    d.CFG_ZRAM_ENABLE || "",
    d.CFG_ZRAM_ALGO || "",
    d.ZRAM_SUPPORTED || "",
    d.ZRAM_ACTIVE || "",
    d.ZRAM_MANAGED || "",
    d.ZRAM_ALGO_ACTIVE || "",
    d.ZRAM_LZ4KDS_DETECTED || "",
    d.ZRAM_LZ4KDS_CONFLICT || "",
    d.ZRAM_LZ4KDS_CONFLICT_KIND || "",
    d.ZRAM_LZ4KDS_DEFER_SOURCE || "",
    d.ZRAM_LZ4KDS_EXT_ID || "",
    d.ZRAM_LZ4KDS_BUILTIN_ENABLED || "",
    d.ZRAM_LZ4KDS_BUILTIN_ACTIVE || "",
    d.ZRAM_LZ4KDS_BUILTIN_REBOOT_PENDING || "",
    d.ZRAM_SIZE_OUT_OF_RANGE_MB || "",
    d.RUN_MODE || "",
    d.RUN_MODE_REASON || "",
    d.WATCHDOG_ACTIVE || "",
    d.WATCHDOG_COOLDOWN_REMAIN_SEC || "",
    d.TFG_TEMP || "",
    d.TFG_STAT || "",
    d.TFG_FRESH || "",
    d.TFG_DERATING || "",
    d.KO_ABI || "",
    d.FAILSAFE_MODE || "",
    d.TOUCH_RESTORE_FAILED || "",
    d.TOUCH_NOTE || "",
    d.SVOOC_STAT || "",
    d.SHELL_INJECT_STATE || "",
    d.SHELL_INJECT_ACTIVE || "",
    d.SHELL_INJECT_NODE_OK || "",
    d.BYPASS_FORCE_BUCK || "",
    d.PLC_FORCE_BUCK_ACTIVE || "",
    d.PLC_FORCE_BUCK_NODE_OK || "",
    d.KMI_STATUS || "",
    d.HOOK_FAIL_REASON || "",
    d.CFG_CHARGE_ENABLE || "",
    d.CONFLICT_PENDING_COUNT || "",
    d.CFG_SHELL_TEMP_INJECT || "",
    d.CFG_BYPASS_FORCE_BUCK || "",
    d.MMI_BIND_MOUNTED || "",
    d.CFG_CHARGE_LIMIT_ENABLE || "",
    d.CFG_NIGHT_MODE_ENABLE || "",
    d.CFG_NIGHT_HOLD_SOC || "",
    state.ignoreHomeWarn ? "1" : "0"
  ].join("|");
  if (key === lastNoticeKey) return;
  lastNoticeKey = key;

  var host = $("notices");
  host.textContent = "";
  if (state.ignoreHomeWarn) {
    return;
  }
  if (!hasK) {
    addNotice("warn", "当前处于浏览器预览或非 KernelSU 环境，无法执行 root 读取与控制操作。");
    return;
  }
  if (d.MOD_DISABLED === "1") {
    addNotice("warn", "模块在 KernelSU 中处于禁用状态。");
  }
  var chargeOn = d.CFG_CHARGE_ENABLE !== "0";
  var fastProtoOn = d.CFG_UFCS_ENABLE === "1" || d.CFG_PPS_ENABLE === "1";
  if (d.CFG_CHARGE_ENABLE !== "0" && !isHt && fastProtoOn) {
    if (d.KO_FALLBACK === "1" || d.HOOK_LOADED !== "1") {
      var effTh = (num(d.EFF_THERMAL_TARGET, 430) / 10).toFixed(1);
      var effPps = num(d.EFF_PPS_SETPOINT, 4550);
      addNotice("warn", "已进入用户态安全降级（内核钩子不可用）：温控目标 " + effTh + "°C，PPS 目标 " + effPps + "mV，UFCS 目标 ≤4500mV；满充票拦截/阶梯改写/WARM 扩展关闭。");
    } else if (d.CFG_FULL_HOOK_ENABLE !== "1") {
      addNotice("warn", "满充票拦截未开启，PPS/UFCS 可能在原厂满充阈值附近误判满充而掉回 5V。");
    }
  }
  // V3.4.0 5C.5：关闭充电接管总开关时，主页所有充电与 cvchg.ko 相关告警 100% 免打扰（诊断页仍保留只读真实状态）
  if (chargeOn) {
    var hookReason = String(d.HOOK_FAIL_REASON || "none");
    if (hookReason !== "none") {
      addNotice("warn", hookFailReasonText(hookReason));
    } else if (d.KMI_STATUS && d.KMI_STATUS !== "ok") {
      var kmiText = kmiStatusReasonText(d.KMI_STATUS);
      if (kmiText) addNotice("warn", kmiText);
    }
    var tfgInfoN = parseTfgState(d);
    if (isTfgDeratingActive(tfgInfoN)) {
      addNotice("warn", "保护板温度 T_FG " + (tfgInfoN.temp / 10).toFixed(1) + "°C，已进入 72.0–77.5°C 软降流区间；请降低负载或暂停快充，避免接近 80.0°C 原厂硬切断。");
    }
    if (d.CFG_SHELL_TEMP_INJECT === "1" && d.SHELL_INJECT_NODE_OK !== "1") {
      addNotice("warn", "门控壳温注入已开启，但未检测到 shell_back 节点，当前不可用。");
    }
    if (d.MMI_BIND_MOUNTED === "1" && (d.CFG_CHARGE_LIMIT_ENABLE === "1" || (d.CFG_NIGHT_MODE_ENABLE === "1" && Number(d.CFG_NIGHT_HOLD_SOC) >= 70))) {
      addNotice("warn", "检测到 mmi_charging_enable 被外部模块（如 Extreme GT AB 锁频开关）只读挂载遮蔽：游戏 PLC 旁路下仍可正常让渡，日常非旁路待机将暂时无法暂停充电。");
    }
    if (d.CFG_BYPASS_FORCE_BUCK === "1" && d.PLC_FORCE_BUCK_NODE_OK !== "1") {
      addNotice("warn", "系统旁路供电增强已开启，但未检测到 PLC_FORCE_BUCK 节点，当前不可用。");
    }
    if (isHt) {
      var mxT = (num(d.CFG_ENGAGE_MAX_TEMP, 495) / 10).toFixed(1);
      var rsT = (num(d.CFG_ENGAGE_RESUME_TEMP, 480) / 10).toFixed(1);
      addNotice("warn", "当前已触发高温退回（≥" + mxT + "°C），强控节点已清零且关闭内核钩子，完全交还原厂；降温至 " + rsT + "°C 以下自动恢复。");
    }
    if (isBypass) {
      addNotice("warn", "检测到系统旁路充电（PLC）已开启，强控节点与内核钩子已自动释放交还原厂；关闭旁路供电后自动恢复接管。");
    }
  }
  if (d.CFG_TOUCH_ENABLE === "1" && d.TOUCH_AVAILABLE !== "1") {
    addNotice("warn", "未检测到 touchHidlTest，触控采样率写入不可用；" + touchXmlText(d));
  } else if (d.CFG_TOUCH_ENABLE === "1" && d.TOUCH_AVAILABLE === "1" && num(d.TOUCH_LOOP_PID, 0) === 0) {
    addNotice("warn", "触控采样服务未运行，请重启模块服务或设备后再试。");
  }
  var volCfgN = Math.round(num(d.CFG_MEDIA_VOLUME_STEPS, 30));
  var volActiveN = Math.round(num(d.MEDIA_VOLUME_ACTIVE, 0));
  if (volumePendingState(volCfgN, volActiveN, d.MEDIA_VOLUME_PROP_MANAGED === "1")) {
    addNotice("warn", volCfgN === 0
      ? ("媒体音量已保存恢复原厂，当前系统仍为 " + volActiveN + " 阶；重启后生效。")
      : ("媒体音量已保存为 " + volCfgN + " 阶，当前系统仍为 " + volActiveN + " 阶；重启后生效。"));
  }
  if (d.CFG_ZRAM_ENABLE === "1" && d.ZRAM_SUPPORTED !== "1") {
    addNotice("warn", "ZRAM 已启用但未检测到可用的 /sys/block/zram0，当前内核或设备不支持 ZRAM 接管。");
  } else if (d.CFG_ZRAM_ENABLE === "1" && d.ZRAM_SUPPORTED === "1" && d.ZRAM_ACTIVE !== "1") {
    addNotice("warn", "ZRAM 已启用但 swap 未挂载，请重启设备或重新应用配置。");
  }
  var zramOorMb = Math.round(num(d.ZRAM_SIZE_OUT_OF_RANGE_MB, 0));
  if (zramOorMb > 0) {
    addNotice("warn", "检测到旧版 ZRAM 容量配置（" + zramOorMb + " MB）低于安全下限 512 MB，已暂停自动重建；请前往「功能 → ZRAM」重新确认 512–32768 MB 容量 ›", function () {
      openSubpage("features:zram");
    });
  }
  var isSddcDeferN = d.ZRAM_LZ4KDS_CONFLICT_KIND === "sddc" || d.ZRAM_LZ4KDS_DEFER_SOURCE === "sddc";
  if (d.ZRAM_LZ4KDS_CONFLICT === "1") {
    var extId = String(d.ZRAM_LZ4KDS_EXT_ID || "").trim();
    if (isSddcDeferN) {
      addNotice("warn", "检测到当前 ZRAM 已激活 SDDC 压缩，梦华萤律已自动让渡并跳过重建；如需改由本模块管理，请先停用对应驱动或重启恢复原厂。");
    } else {
      addNotice("warn", "检测到外部独立模块 " + (extId || "lz4kds") + " 正在接管 ZRAM，梦华萤律已自动让渡（不双加载）；如需改由本模块管理，请先关闭该模块。");
    }
  } else if (d.ZRAM_LZ4KDS_BUILTIN_ENABLED === "1" && d.ZRAM_LZ4KDS_BUILTIN_REBOOT_PENDING === "1") {
    addNotice("info", "内置 LZ4KDS 侧载已写入，重启后生效。");
  } else if (d.CFG_ZRAM_ENABLE === "1" && d.ZRAM_MANAGED !== "1" && d.ZRAM_ACTIVE === "1") {
    addNotice("warn", "ZRAM 当前运行参数与配置不一致（配置 " + fmtZramSize(num(d.CFG_ZRAM_SIZE_MB, 0)) + " / " + (d.CFG_ZRAM_ALGO || "—") + "），重新应用后会重建。");
  }
  if (chargeOn) {
    var fsMode = String(d.FAILSAFE_MODE || "").trim().toLowerCase();
    if (fsMode === "latch" || (fsMode === "" && d.CTL_PHASE === "failsafe")) {
      var recMv = num(d.CFG_FAILSAFE_RECOVER_MV, 4200);
      addNotice("danger", "已触发 FAILSAFE 过压锁存停充保护（CHG_DISABLE=1），需单芯电压回落至 " + recMv + "mV 以下或物理拔线恢复。");
    } else if (fsMode === "breaker" || (fsMode === "" && d.CTL_PHASE === "failsafe_latched")) {
      addNotice("danger", "已触发 FAILSAFE 过压保护熔断并退回原厂接管（已释放 CHG_DISABLE 不再强制停充），本次插电不再重接管，拔线后重置。");
    }
  }
  var conflictPending = num(d.CONFLICT_PENDING_COUNT, 0);
  if (conflictPending > 0) {
    addNotice("warn", "检测到 " + conflictPending + " 项冲突模块已自动避让暂关对应功能，点击确认处理 ›", function () {
      openSubpage("diag:conflicts");
    });
  }
  if (chargeOn && (d.RUN_MODE === "watchdog" || d.WATCHDOG_ACTIVE === "1")) {
    var wdBase = String(d.RUN_MODE_REASON || "").trim() || "看门狗熔断：控制器连续异常退出，已回退原厂并冷却中。";
    var wdSec = Math.round(num(d.WATCHDOG_COOLDOWN_REMAIN_SEC, 0));
    if (wdSec > 0 && !/\d+\s*(秒|s\b)/i.test(wdBase)) {
      wdBase += "（剩余冷却约 " + wdSec + " 秒）";
    }
    addNotice("danger", wdBase);
  }
  var presetAct = String(d.PROTO_PRESET_ACTIVE || "auto");
  var effUfcsEn = presetAct === "auto" ? d.CFG_UFCS_ENABLE !== "0" : presetAct === "ufcs";
  var effVoocEn = presetAct === "auto" ? d.CFG_VOOC_ENABLE !== "0" : presetAct === "svooc";
  var effPpsEn  = presetAct === "auto" ? d.CFG_PPS_ENABLE  !== "0" : presetAct === "pps";
  var protoConflict = chargeOn && d.WIRED_ONLINE === "1" && (
    (d.CHARGE_TYPE === "15" && !effUfcsEn) ||
    (d.CHARGE_TYPE === "14" && !effVoocEn) ||
    (d.CHARGE_TYPE === "8"  && !effPpsEn)
  );
  if (protoConflict) {
    var curProtoName = PROTO_MAP[d.CHARGE_TYPE] || ("type=" + d.CHARGE_TYPE);
    var srcLabel = presetAct !== "auto" ? ("本次协议预设（" + protoPresetLabel(presetAct) + "）") : "配置";
    if (isHt) {
      addNotice("warn", "当前协议与" + srcLabel + "不一致，需重新拔插生效（当前 " + curProtoName + "；高温退回原厂期间配置将在降温恢复后生效）。");
    } else if (presetAct === "auto") {
      addNotice("warn", "当前协议与配置不一致（当前仍为 " + curProtoName + "）；为避免掉回 5V 涓流已暂缓禁用当前协议，重新拔插充电线后按配置切换。");
    } else {
      addNotice("warn", "当前协议与" + srcLabel + "不一致，需重新拔插生效（当前仍为 " + curProtoName + "）。");
    }
  }
}

// ---- 实时功率曲线（常驻前台实时采样：完全复用首页已有轮询，不新增后端请求、后台仍 0.00% CPU）----
// 插电与未插电均实时采样写入环形缓冲；插电 ↔ 拔线状态切换时自动开启新段（避免大功率充电与小功率放电混轴压缩）；
// 放电与插电净放电（IBAT_MA > 0）保留负号，按最近 10 分钟时间戳窗口裁切。
function livePush(d) {
  var online = d.WIRED_ONLINE === "1";
  if (typeof state.liveWasOnline === "boolean" && state.liveWasOnline !== online) {
    state.liveBuf.length = 0;
  }
  state.liveWasOnline = online;
  var now = Date.now();
  var mw = num(d.PACK_MW, 0);
  var ibatRaw = num(d.IBAT_MA, 0);
  if (mw === 0 && ibatRaw !== 0) {
    var vbatMv = num(d.VBAT_MV, 0);
    if (vbatMv > 0) mw = Math.abs((vbatMv * ibatRaw) / 1000);
  }
  var isDisch = (!online && mw > 0) || (ibatRaw > 0 && mw > 0);
  var signedW = isDisch ? -(mw / 1000) : (mw / 1000);
  var pt = {
    ts: now,
    power: signedW,
    discharging: isDisch,
    ibat: ibatRaw,
    temp: num(d.BATT_TEMP, 0) / 10,
    soc: num(d.UI_SOC, 0),
    online: online
  };
  var buf = state.liveBuf;
  buf.push(pt);
  var cutoff = now - 10 * 60 * 1000;
  while (buf.length > 0 && buf[0].ts < cutoff) buf.shift();
  while (buf.length > LIVE_MAX) buf.shift();
}

function liveRender() {
  var svg = $("liveSvg");
  if (!svg) return;
  var buf = state.liveBuf;
  var nowEl = $("liveChartNow");
  var rangeEl = $("liveChartRange");
  var hintEl = $("liveChartHint");
  var curOnline = !!(state.status && state.status.WIRED_ONLINE === "1");

  // 清空画布
  while (svg.firstChild) svg.removeChild(svg.firstChild);

  var wrap = $("liveChartWrap");
  if (buf.length < 1) {
    if (wrap) wrap.classList.remove("is-empty");
    if (nowEl) nowEl.textContent = "— W";
    if (rangeEl) rangeEl.textContent = curOnline ? "等待首个样本" : "实时放电 · 采集中";
    if (hintEl) hintEl.textContent = curOnline ? "实时充电 · 最近 10 分钟" : "实时放电 · 最近 10 分钟";
    return;
  }
  if (wrap) wrap.classList.remove("is-empty");

  var W = 340, H = 76, padT = 8, padB = 8;
  var vals = [];
  for (var i = 0; i < buf.length; i++) vals.push(buf[i].power);
  var hi = Math.max.apply(null, vals);
  var lo = Math.min.apply(null, vals);
  // 纵轴留余量并避免 0 跨度；纯放电段聚焦负功率实际区间避免被 0W 压扁在底部，正负混段保留 0W 虚线参考
  var span = hi - lo;
  if (span < 1) { span = 1; }
  var top, bot;
  if (hi <= 0 && lo < 0) {
    top = Math.min(0, hi + span * 0.2);
    bot = lo - span * 0.2;
    if (top - bot < 0.2) { top = hi + 0.5; bot = lo - 0.5; }
  } else {
    top = Math.max(hi + span * 0.1, (lo < 0 && hi >= 0) ? 0.5 : hi + span * 0.1);
    bot = lo < 0 ? (lo - span * 0.1) : Math.max(0, lo - span * 0.1);
  }
  var rng = top - bot || 1;

  var pts = [];
  if (buf.length === 1) {
    var y0 = padT + (1 - (buf[0].power - bot) / rng) * (H - padT - padB);
    pts.push([0, y0]);
    pts.push([W, y0]);
  } else {
    for (var j = 0; j < buf.length; j++) {
      var x = (j / (buf.length - 1)) * W;
      var y = padT + (1 - (buf[j].power - bot) / rng) * (H - padT - padB);
      pts.push([x, y]);
    }
  }

  var NS = "http://www.w3.org/2000/svg";
  function el(name, attrs) {
    var e = document.createElementNS(NS, name);
    for (var k in attrs) { if (attrs.hasOwnProperty(k)) e.setAttribute(k, attrs[k]); }
    return e;
  }

  // 渐变填充
  var defs = el("defs", {});
  var grad = el("linearGradient", { id: "liveGrad", x1: "0", y1: "0", x2: "0", y2: "1" });
  grad.appendChild(el("stop", { offset: "0%", "stop-color": "currentColor", "stop-opacity": "0.28" }));
  grad.appendChild(el("stop", { offset: "100%", "stop-color": "currentColor", "stop-opacity": "0" }));
  defs.appendChild(grad);
  svg.appendChild(defs);

  var zeroY = H;
  if (bot < 0 && top > 0) {
    zeroY = padT + (1 - (0 - bot) / rng) * (H - padT - padB);
    svg.appendChild(el("line", {
      x1: "0", y1: zeroY.toFixed(1), x2: String(W), y2: zeroY.toFixed(1),
      stroke: "var(--mx-text-muted)", "stroke-width": "1", "stroke-dasharray": "3 3", opacity: "0.7"
    }));
  }

  var line = pts.map(function (p, idx) { return (idx === 0 ? "M" : "L") + p[0].toFixed(1) + " " + p[1].toFixed(1); }).join(" ");
  svg.appendChild(el("path", {
    d: line + " L" + W + " " + zeroY.toFixed(1) + " L0 " + zeroY.toFixed(1) + " Z",
    fill: "url(#liveGrad)",
    stroke: "none"
  }));
  svg.appendChild(el("path", {
    d: line,
    fill: "none",
    stroke: "currentColor",
    "stroke-width": "1.8",
    "stroke-linejoin": "round",
    "stroke-linecap": "round",
    "vector-effect": "non-scaling-stroke"
  }));

  // 末端圆点
  var last = pts[pts.length - 1];
  svg.appendChild(el("circle", { cx: last[0].toFixed(1), cy: last[1].toFixed(1), r: "2.6", fill: "currentColor" }));

  var lastPt = buf[buf.length - 1];
  var lastDisch = !!(lastPt.discharging || lastPt.power < -0.05);
  var dischSuffix = curOnline ? " W（净放电）" : " W（放电）";
  if (nowEl) nowEl.textContent = lastPt.power.toFixed(1) + (lastDisch ? dischSuffix : " W");
  if (rangeEl) {
    var spanMin = Math.max(1, Math.round((lastPt.ts - buf[0].ts) / 60000));
    if (buf.length === 1) {
      rangeEl.textContent = curOnline ? "已采首点 · 2.5s 实时更新" : "实时放电 · 2.5s 动态更新";
    } else if (!curOnline && hi <= 0) {
      rangeEl.textContent = "放电 " + Math.abs(hi).toFixed(1) + "–" + Math.abs(lo).toFixed(1) + " W · 跨度 " + spanMin + " 分钟";
    } else {
      rangeEl.textContent = lo < 0
        ? ("峰值 " + hi.toFixed(1) + " W · 最低 " + lo.toFixed(1) + " W · 跨度 " + spanMin + " 分钟")
        : ("峰值 " + hi.toFixed(1) + " W · 跨度 " + spanMin + " 分钟");
    }
  }
  if (hintEl) {
    hintEl.textContent = curOnline ? "实时充电 · 最近 10 分钟" : "实时放电 · 最近 10 分钟";
  }
}

function renderHealth(d) {
  var soh = d.BATT_SOH;
  if ($("healthSoh")) $("healthSoh").textContent = soh && soh !== "0" ? soh : "—";
  var cycleVal = String(d.BATT_CYCLE || d.HEALTH_CYCLE || "").trim();
  if ($("healthCycle")) $("healthCycle").textContent = cycleVal || "—";
  // 截止电压：实读优先，未强制时显示实读值或中性文案，不再硬编码原厂 3100
  if ($("healthCutoff")) {
    var _sd = resolveShutdownView(d);
    var _cutT = num(d.CFG_GAUGE_TERM_VOLTAGE, _sd.mv);
    var _cutTermEn = d.CFG_SHUTDOWN_TERM_ENABLE === "1";
    $("healthCutoff").textContent = _sd.on
      ? (_sd.mv + " / " + (_cutTermEn ? _cutT : "原厂"))
      : (_sd.real ? ("未强制 / 实读 " + _sd.mv) : "未强制");
  }
}

function renderChargeLimit(d) {
  var bar = $("chargeLimitBar");
  if (!bar) return;
  var r = resolveHeroPrimaryReason(d);
  bar.hidden = !r.visible;
  if (!r.visible) {
    bar.removeAttribute("data-primary-key");
    return;
  }
  bar.className = "charge-limit-bar level-" + r.level;
  bar.setAttribute("data-primary-key", r.targetKey || "");
  var tagEl = $("chargeLimitLabel");
  if (tagEl) tagEl.textContent = r.tag || "限流";
  var textEl = $("chargeLimitText");
  if (textEl) {
    textEl.textContent = r.extraCount > 0 ? (r.text + "（另有 " + r.extraCount + " 项策略）") : (r.text || "—");
  }
  var voterEl = $("chargeLimitVoter");
  if (voterEl) {
    voterEl.textContent = r.voterText || "";
    voterEl.hidden = !r.voterText;
  }
  var vBtn = $("chargeLimitVotersBtn");
  if (vBtn) vBtn.hidden = !r.showVotersBtn;
  var clickable = !!r.targetKey;
  bar.classList.toggle("is-tappable", clickable);
  if (clickable) {
    bar.setAttribute("role", "button");
    bar.setAttribute("tabindex", "0");
  } else {
    bar.removeAttribute("role");
    bar.removeAttribute("tabindex");
  }
}

/* V3.4.0 5A：策略归因已二合一收敛进单一主因条 #chargeLimitBar，避免首页双行重复展示 */
function renderStrategyReason(d) {
  var bar = $("strategyReasonBar");
  if (!bar) return;
  bar.textContent = "";
  var primary = resolveHeroPrimaryReason(d);
  if (primary.visible) {
    bar.hidden = true;
    return;
  }
  var items = buildReasonItems(d);
  if (!items.length) {
    bar.hidden = true;
    return;
  }
  for (var i = 0; i < items.length; i++) {
    var it = items[i];
    var pill = document.createElement("button");
    pill.type = "button";
    pill.className = "reason-pill is-tappable reason-pill--" + (it.tone || "info");
    pill.setAttribute("data-reason", it.key || "");
    var label = document.createElement("span");
    label.className = "reason-pill__label";
    label.textContent = it.label || "";
    var detail = document.createElement("span");
    detail.className = "reason-pill__detail";
    detail.textContent = it.detail || "";
    pill.appendChild(label);
    pill.appendChild(detail);
    bar.appendChild(pill);
  }
  bar.hidden = false;
}

function renderJierongDiag(d) {
  var sdView = resolveShutdownView(d);
  if ($("jierongEff")) {
    $("jierongEff").textContent = sdView.mv + " mV（" + (sdView.real ? "实读" : "配置回退") + (sdView.mismatch ? (" · 目标 " + sdView.cfgMv) : "") + "）";
  }
  var v0 = num(d.UV_ORIG_VBAT0_MV, 0);
  var v1 = num(d.UV_ORIG_VBAT1_MV, 0);
  if ($("jierongOrig")) {
    $("jierongOrig").textContent = (v0 > 0 || v1 > 0)
      ? ((v0 > 0 ? v0 : "—") + " / " + (v1 > 0 ? v1 : "—") + " mV")
      : "—";
  }
  var conflict = String(d.UV_CONFLICT || "none");
  if ($("jierongConflict")) {
    $("jierongConflict").textContent = conflict === "none"
      ? "无"
      : ("检测到 " + conflict + " 同时启用，建议仅保留一侧");
  }
  var guardOn = d.UV_LOW_VBAT_GUARD === "1";
  if ($("jierongGuard")) {
    var reason = String(d.UV_GUARD_REASON || "").trim();
    $("jierongGuard").textContent = guardOn ? ("生效中" + (reason ? ("：" + reason) : "")) : "未触发";
  }
}

function renderOtaAlert(d) {
  var card = $("otaCard");
  if (!card) return;
  var on = d.OTA_ALERT === "1";
  card.hidden = !on;
  if (!on) return;
  var compatLink = $("otaCompatLink");
  if (compatLink && compatLink.getAttribute("data-bound") !== "1") {
    compatLink.setAttribute("data-bound", "1");
    compatLink.addEventListener("click", function () {
      if (typeof hooks.jumpToCard === "function") {
        try {
          hooks.jumpToCard("settings", "settings:update", "compatDiffCard");
          return;
        } catch (e) {}
      }
      openSubpage("settings:update", { noAnim: true });
    });
  }
  var lines = $("otaLines");
  if (lines) {
    lines.textContent = "";
    var addLine = function (label, value, cls) {
      var row = document.createElement("div");
      row.className = "ota-line" + (cls ? " " + cls : "");
      var lb = document.createElement("span");
      lb.className = "ota-line-label";
      lb.textContent = label;
      var vl = document.createElement("span");
      vl.className = "ota-line-val";
      vl.textContent = value;
      row.appendChild(lb);
      row.appendChild(vl);
      lines.appendChild(row);
    };
    var prevB = String(d.OTA_PREV_BUILD || "未知");
    var curB = String(d.OTA_CUR_BUILD || "未知");
    var prevK = String(d.OTA_PREV_KERNEL || "未知");
    var curK = String(d.OTA_CUR_KERNEL || "未知");
    addLine("系统版本", prevB + " → " + curB);
    addLine("内核", prevK + " → " + curK);
    var ko = String(d.OTA_KO_STATUS || "");
    var koText = ko === "ok" ? "内核钩子正常" : (ko === "kmi_mismatch" ? "KMI 不匹配，已降级纯用户态" : "钩子探针异常，已降级纯用户态");
    addLine("内核钩子", koText, ko === "ok" ? "is-ok" : "is-warn");
    var rev = d.OTA_DTBO_REVERTED === "1";
    addLine("DTBO 解锁", rev ? "检测到解锁项被系统还原，建议补刷修改版 DTBO" : "未见回退", rev ? "is-warn" : "is-ok");
    if (d.OTA_SUPER_PS_WARN === "1") {
      addLine("防超级省电", "原生策略备份来自旧系统，建议重新应用或恢复", "is-warn");
    }
  }
  var toolBtn = $("otaToolBtn");
  if (toolBtn) {
    var reverted = d.OTA_DTBO_REVERTED === "1";
    toolBtn.hidden = !reverted;
    toolBtn.textContent = d.DTBO_TOOL_INSTALLED === "1" ? "打开萤律 DTBO 补刷" : "下载萤律 DTBO";
  }
  var badge = $("otaBadge");
  if (badge) {
    badge.className = "badge danger";
    badge.textContent = "待确认";
  }
  var sub = $("otaSub");
  if (sub) {
    var parts = [];
    if (d.OTA_PREV_BUILD !== d.OTA_CUR_BUILD) parts.push("系统版本已变化");
    if (d.OTA_PREV_KERNEL !== d.OTA_CUR_KERNEL) parts.push("内核已变化");
    sub.textContent = parts.length ? ("检测到" + parts.join("、") + "，已自动检查模块兼容性") : "检测到系统环境变化，已自动检查模块兼容性";
  }
}

export function openDtboToolbox() {
  var installed = !!(state.status && state.status.DTBO_TOOL_INSTALLED === "1");
  if (!installed) {
    toast("未安装萤律 DTBO，已打开下载页");
    openExternal(DTBO_REPO_URL, DTBO_REPO_URL, "萤律 DTBO");
    return;
  }
  var cmd = "am start -n " + shQuote(DTBO_TOOL_PKG + "/.MainActivity") +
    " --es from " + shQuote("mht_ota") + " 2>&1";
  execAsync(cmd, 8000).then(function (r) {
    var outErr = String((r && r.out) || "") + String((r && r.err) || "");
    if (r && r.code === 0 && !/Error|Exception|does not exist|Unable to find|Activity class/i.test(outErr)) {
      toast("已打开萤律 DTBO");
      return;
    }
    toast("无法拉起萤律 DTBO，已改用浏览器");
    openExternal(DTBO_REPO_URL, DTBO_REPO_URL, "萤律 DTBO");
  })["catch"](function () {
    toast("无法拉起萤律 DTBO，已改用浏览器");
    openExternal(DTBO_REPO_URL, DTBO_REPO_URL, "萤律 DTBO");
  });
}

export function ackOta() {
  if (state.busy) return;
  setBusy(true);
  execAsync(sh("ota_ack"), 15000).then(function (r) {
    var kv = parseKV(r.out);
    setBusy(false);
    if (isCmdOk(r, kv)) {
      toast("已忽略本次系统版本");
      loadStatus(true).catch(function () {});
      return;
    }
    toast("操作失败，请稍后重试");
  })["catch"](function () {
    setBusy(false);
    toast("操作失败，请稍后重试");
  });
}

export function renderStatus(d, opts) {
  opts = opts || {};
  d.CFG_UFCS_ENABLE = d.CFG_UFCS_ENABLE === "0" ? "0" : "1";
  d.CFG_VOOC_ENABLE = d.CFG_VOOC_ENABLE === "0" ? "0" : "1";
  d.CFG_PPS_ENABLE  = d.CFG_PPS_ENABLE  === "0" ? "0" : "1";
  d.CFG_FULL_HOOK_ENABLE   = d.CFG_FULL_HOOK_ENABLE   === "1" ? "1" : "0";
  d.CFG_LADDER_HOOK_ENABLE = d.CFG_LADDER_HOOK_ENABLE === "1" ? "1" : "0";
  d.CFG_PPS_5A_ENABLE     = d.CFG_PPS_5A_ENABLE     === "0" ? "0" : "1";
  d.CFG_SHUTDOWN_ENABLE    = d.CFG_SHUTDOWN_ENABLE    === "0" ? "0" : "1";
  d.CFG_SHUTDOWN_TERM_ENABLE = d.CFG_SHUTDOWN_TERM_ENABLE === "1" ? "1" : "0";
  d.CFG_CHARGE_ENABLE      = d.CFG_CHARGE_ENABLE      === "0" ? "0" : "1";
  d.CFG_LOW_BATT_HOLD_MODE = d.CFG_LOW_BATT_HOLD_MODE === "dumpsys" ? "dumpsys" : "native";
  d.CFG_TOUCH_ENABLE       = d.CFG_TOUCH_ENABLE       === "0" ? "0" : "1";
  var isHt = d.CTL_PHASE === "high_temp" || d.HT_HOLD === "1";
  var isBypass = d.CTL_PHASE === "bypass" || d.PLC_BYPASS === "1";
  var tfgInfo = parseTfgState(d);
  var tfgT = tfgInfo.sampled ? tfgInfo.temp : -1;
  var svs = parseSvoocStat(d);

  if (!opts.cached) {
    state.status = d;
    state.statusFailed = false;
    state.statusErrorText = "";
    state.lastStatusAt = Date.now();
    if (!state.statusLoadedOnce) {
      state.statusLoadedOnce = true;
      if (document.documentElement && document.documentElement.classList) {
        document.documentElement.classList.remove("is-initial-loading");
      }
    }
  }
  if ($("aboutVersion")) $("aboutVersion").textContent = d.MOD_VERSION || "—";

  var fgAppName = d.APP_CHARGE_ACTIVE === "1" && d.APP_CHARGE_FG_PKG ? (appLabel(d.APP_CHARGE_FG_PKG) || d.APP_CHARGE_FG_PKG) : "";
  var sc = resolveOverviewScenario(d, { fgAppName: fgAppName, lastProtection: state.lastProtection });
  if (sc.isProtection && sc.protectionLabel) {
    state.lastProtection = { label: sc.protectionLabel, timeText: formatClockHm(state.lastStatusAt) };
  }

  var ph = PHASE_MAP[d.CTL_PHASE] || { text: d.CTL_PHASE || "未知", cls: "offline" };
  var pill = $("phasePill");
  pill.className = "status-pill " + (sc.pillCls || ph.cls || "");
  $("phaseText").textContent = sc.pillText || ph.text;

  renderNotices(d);
  renderChargeLimit(d);
  renderStrategyReason(d);
  renderOtaAlert(d);

  // 5B.1：功率等宽数字统一显示绝对值，充/放方向由状态胶囊与副标直白表达
  $("heroPower").textContent = sc.powerText;
  $("heroKicker").textContent = sc.kicker;

  // 关联生态卡本机接管状态直显 + 诊断主页顶部体检总结论同步
  var ecoDtboSt = $("ecoDtboStatus");
  if (ecoDtboSt) {
    ecoDtboSt.textContent = d.DTBO_PPS_5A === "1" ? "已刷 5A DTBO" : "未刷入（日常免装）";
  }
  var ecoLzSt = $("ecoLz4kdsStatus");
  if (ecoLzSt) {
    ecoLzSt.textContent = d.ZRAM_LZ4KDS_CONFLICT === "1"
      ? ("外挂接管中（" + (d.ZRAM_LZ4KDS_EXT_ID || "独立仓") + "）")
      : (d.ZRAM_LZ4KDS_BUILTIN_ACTIVE === "1" ? "已启用内置方案" : (isPkr110Device(d) ? "与内置二选一" : "仅限 PKR110"));
  }
  var diagSumTitle = $("diagSummaryTitle");
  var diagSumDesc = $("diagSummaryDesc");
  var diagSumBadge = $("diagSummaryBadge");
  if (diagSumTitle && diagSumDesc && diagSumBadge) {
    var svcUpD = num(d.SVC_PID, 0) > 0;
    var confCntD = Math.round(num(d.CONFLICT_PENDING_COUNT, 0));
    var chargeOnD = d.CFG_CHARGE_ENABLE !== "0";
    if (!svcUpD) {
      diagSumBadge.className = "badge warn";
      diagSumBadge.textContent = "服务未运行";
      diagSumTitle.textContent = "后台服务未在运行";
      diagSumDesc.textContent = "点击下方「日志、诊断包与维护重置」检查日志或重启控制服务。";
    } else if (confCntD > 0) {
      diagSumBadge.className = "badge warn";
      diagSumBadge.textContent = confCntD + " 项冲突";
      diagSumTitle.textContent = "发现 " + confCntD + " 项模块冲突待裁决";
      diagSumDesc.textContent = "本模块已自动避让冲突域，前往「冲突模块一键体检」确认保留方案。";
    } else if (chargeOnD && (d.KO_FALLBACK === "1" || d.HOOK_LOADED !== "1")) {
      diagSumBadge.className = "badge warn";
      diagSumBadge.textContent = "用户态降级";
      diagSumTitle.textContent = "充电内核钩子未加载，已安全降级用户态";
      diagSumDesc.textContent = "可在「进程、内核钩子与控制节点」查看 KMI 核验与钩子归因。";
    } else {
      diagSumBadge.className = "badge ok";
      diagSumBadge.textContent = "状态良好";
      diagSumTitle.textContent = chargeOnD ? "守护进程与控充引擎运行正常" : "独立功能守护运行正常（模块控充已关闭）";
      diagSumDesc.textContent = "随时可查看下方历史充电曲线，或按需导出脱敏诊断包排查细节。";
    }
  }

  // 充电主页总开关关闭态柔灰联动
  var chgIdx = $("chargingIndex");
  if (chgIdx) chgIdx.classList.toggle("is-master-off", d.CFG_CHARGE_ENABLE === "0");
  var chgOwner = $("chargeControlOwner");
  if (chgOwner) {
    chgOwner.textContent = d.CFG_CHARGE_ENABLE === "0" ? "当前控制方：系统原厂充电管理" : "当前控制方：梦华萤律控充引擎";
  }

  var protoName = d.CHARGE_TYPE === "6"
    ? pdWiredBoostViewState(d).protoLabel
    : (PROTO_MAP[d.CHARGE_TYPE] || ("协议 " + d.CHARGE_TYPE));
  $("protoChip").textContent = "协议 " + protoName;
  $("socChip").textContent = "真实电量 " + (d.BATT_SOC || "—") + "%";
  var svoocActive = d.CHARGE_TYPE === "14" || d.SVOOC_WARM_HOOK === "1" || d.SVOOC_FULL_HOOK === "1";
  var svoocIbus = num(d.SVOOC_IBUS_MA, 0);
  if ($("svoocChip")) {
    var scEl = $("svoocChip");
    // V3.4.0 5A：非 SVOOC 连接时自动隐藏废占位胶囊，严锁单行 <= 3 个有效胶囊
    scEl.hidden = !svoocActive;
    scEl.className = "chip is-tappable" + (svoocActive ? " accent" : "");
    scEl.textContent = svoocActive
      ? ("SVOOC " + (svoocIbus > 0 ? svoocIbus + "mA" : "加速"))
      : "SVOOC —";
    scEl.title = svs.raw || "SVOOC 状态为空";
  }
  var hookLoaded0 = d.HOOK_LOADED === "1";
  var koFb0 = d.KO_FALLBACK === "1";
  if (!hookLoaded0) {
    $("hookChip").textContent = "钩子 未加载";
  } else if (isHt) {
    $("hookChip").textContent = "钩子 高温退回";
  } else if (isBypass) {
    $("hookChip").textContent = "钩子 旁路让渡";
  } else if (koFb0) {
    $("hookChip").textContent = "钩子 已降级";
  } else {
    var activeHooks = [];
    if (d.WARM_HOOK === "1") activeHooks.push("WARM");
    if (d.SVOOC_WARM_HOOK === "1") activeHooks.push("SVOOC温控");
    if (d.SVOOC_FULL_HOOK === "1") activeHooks.push("SVOOC满充");
    if (d.LADDER_HOOK === "1") activeHooks.push("阶梯");
    if (d.FULL_HOOK === "1") activeHooks.push("满充(" + fullBlocked(d) + ")");
    if (isTfgDeratingActive(tfgInfo)) activeHooks.push("T_FG降流");
    if (activeHooks.length === 1 && d.WARM_HOOK === "1") {
      $("hookChip").textContent = "WARM 49.5°C";
    } else if (activeHooks.length > 0) {
      $("hookChip").textContent = "钩子 " + activeHooks.join("·");
    } else if (d.CFG_FULL_HOOK_ENABLE === "1" || d.CFG_LADDER_HOOK_ENABLE === "1") {
      $("hookChip").textContent = "钩子 待接管";
    } else {
      $("hookChip").textContent = "钩子 自动待机";
    }
  }

  var uiSoc = Math.max(0, Math.min(100, num(d.UI_SOC, 0)));
  $("socRing").style.setProperty("--soc", String(uiSoc));
  $("socRingVal").textContent = d.UI_SOC || "—";

  $("ibatVal").textContent = d.IBAT_MA || "—";
  var bt = (num(d.BATT_TEMP, 0) / 10).toFixed(1);
  var st = (num(d.SHELL_TEMP, 0) / 10).toFixed(1);
  $("tempVal").textContent = bt + "/" + st;
  if ($("tfgVal")) $("tfgVal").textContent = tfgInfo.sampled ? (tfgInfo.temp / 10).toFixed(1) : "—";
  if ($("tfgTile")) $("tfgTile").classList.toggle("is-warn", isTfgDeratingActive(tfgInfo));
  var adpMw = num(d.ADAPTER_POWER, 0);
  var adpW = adpMw > 0 ? (adpMw / 1000).toFixed(1) : "—";
  $("vbusVal").textContent = d.VBUS_MV || "—";
  if ($("vbusUnit")) $("vbusUnit").textContent = "mV";
  if ($("adpPowerVal")) $("adpPowerVal").textContent = adpW;

  var hasDynCeil = d.DYN_CEILING && num(d.DYN_CEILING, 0) > 0;
  var effCeil = hasDynCeil ? d.DYN_CEILING : "—";
  $("capVal").textContent = d.DYN_CAP || "—";
  $("targetVal").textContent = d.LAST_TARGET_MA || "0";
  $("targetUnit").textContent = " mA";

  // 智能温控（闭环）状态
  $("curveCeilBadge").textContent = hasDynCeil ? ("温限 " + effCeil + " mA") : "温限 —";
  if ($("thermalTemp")) $("thermalTemp").textContent = bt;
  if ($("thermalTargetVal")) $("thermalTargetVal").textContent = (num(d.CFG_THERMAL_TARGET, 450) / 10).toFixed(1);
  if ($("thermalCeil")) $("thermalCeil").textContent = effCeil;

  /* 亮屏上限：关闭显示原厂 7~9W，开启显示接管值 */
  var _bfOn = d.CFG_BRIGHT_SCREEN_CAP_ENABLE === "1";
  var _bfMax = num(d.CFG_BRIGHT_SCREEN_CAP_MAX, 8000);
  var _bfVal = $("brightFccVal");
  var _bfUnit = $("brightFccUnit");
  if (_bfVal) _bfVal.textContent = _bfOn ? String(_bfMax) : "原厂";
  if (_bfUnit) _bfUnit.textContent = _bfOn ? "mA · 已接管" : "7~9W 限流中";
  if ($("thermalEngage")) {
    $("thermalEngage").textContent = (num(d.CFG_ENGAGE_MAX_TEMP, 495) / 10).toFixed(1);
  }
  var thermalActive = hasDynCeil || d.CTL_PHASE === "engaged" || d.CTL_PHASE === "cv_only" || d.CTL_PHASE === "hard_red" || d.CTL_PHASE === "emerg";
  var hasThermalPred = d.THERMAL_PRED !== undefined && d.THERMAL_PRED !== "" && isFinite(Number(d.THERMAL_PRED)) && (thermalActive || num(d.THERMAL_PRED, 0) !== 0);
  if ($("thermalPred")) $("thermalPred").textContent = hasThermalPred ? (num(d.THERMAL_PRED, 0) / 10).toFixed(1) : "—";

  // Tab 2 协议与实验策略开关（即时生效）
  var ufcsOn = d.CFG_UFCS_ENABLE === "1";
  var voocOn = d.CFG_VOOC_ENABLE === "1";
  var ppsOn  = d.CFG_PPS_ENABLE === "1";
  setSwitch("ufcsSwitch", ufcsOn);
  setSwitch("voocSwitch", voocOn);
  setSwitch("ppsSwitch", ppsOn);
  $("ufcsSwitch").disabled = false;
  $("voocSwitch").disabled = false;
  $("ppsSwitch").disabled = false;
  updateProtoRowNodeState("ufcsNodePill", ufcsOn, d.UFCS_DIS_ACTIVE, d.UFCS_DIS_VAL, isHt);
  updateProtoRowNodeState("voocNodePill", voocOn, d.VOOC_DIS_ACTIVE, d.VOOC_DIS_VAL, isHt);
  updateProtoRowNodeState("ppsNodePill",  ppsOn,  d.PPS_DIS_ACTIVE,  d.PPS_DIS_VAL,  isHt);
  setSwitch("shutdownSwitch", d.CFG_SHUTDOWN_ENABLE === "1");
  // 充电接管总开关（关闭仅停用充电控流与 cvchg.ko，独立功能不受影响）
  setSwitch("chargeEnableSwitch", d.CFG_CHARGE_ENABLE !== "0");
  if ($("chargeEnablePill")) {
    var ceEl = $("chargeEnablePill");
    ceEl.className = "node-pill";
    if (d.CFG_CHARGE_ENABLE === "0") {
      ceEl.classList.add("offline");
      ceEl.textContent = "已停用";
    } else if (d.RUN_MODE === "disabled") {
      ceEl.classList.add("offline");
      ceEl.textContent = "已停用";
    } else {
      ceEl.classList.add("ok");
      ceEl.textContent = "接管中";
    }
  }
  if ($("chargeEnableHint")) {
    $("chargeEnableHint").textContent = d.CFG_CHARGE_ENABLE === "0"
      ? "当前仅运行独立功能（ZRAM / 触控 / 高刷 / 解容），充电节点已释放"
      : "关闭后自动释放充电节点并停止 cvchg.ko，可随时重新开启";
  }
  var _sdView = resolveShutdownView(d);
  if ($("shutdownPill")) {
    var sdEl = $("shutdownPill");
    sdEl.className = "node-pill";
    if (_sdView.on) {
      sdEl.classList.add((_sdView.real && !_sdView.mismatch) ? "ok" : "warn");
      sdEl.textContent = _sdView.mv + " mV" + (_sdView.real ? "" : " · 实读回退") + (_sdView.mismatch ? ("（目标 " + _sdView.cfgMv + "）") : "");
    } else {
      sdEl.classList.add("offline");
      sdEl.textContent = _sdView.real ? ("未强制 · 实读 " + _sdView.mv + " mV") : "未强制（原厂）";
    }
  }
  var _termEn = d.CFG_SHUTDOWN_TERM_ENABLE === "1";
  setSwitch("shutdownTermSwitch", _termEn);
  if ($("shutdownTermPill")) {
    var stEl = $("shutdownTermPill");
    stEl.className = "node-pill";
    if (_termEn && d.CFG_SHUTDOWN_ENABLE === "1") {
      stEl.classList.add("ok");
      stEl.textContent = num(d.CFG_GAUGE_TERM_VOLTAGE, 2800) + " mV";
    } else if (_termEn) {
      stEl.classList.add("offline");
      stEl.textContent = "解容未启用";
    } else {
      stEl.classList.add("offline");
      stEl.textContent = "未强制（原厂）";
    }
  }
  if ($("jierongAdvice")) $("jierongAdvice").textContent = jierongAdviceText(d);
  renderJierongDiag(d);

  // 防超级省电（原生策略 / 电量伪装）
  var lowBattOn = d.CFG_LOW_BATT_HOLD_ENABLE === "1";
  var lowBattPid = num(d.LOW_BATT_PID, 0);
  var superMode = d.CFG_LOW_BATT_HOLD_MODE === "dumpsys" ? "dumpsys" : "native";
  var nativeApplied = d.SUPER_PS_NATIVE_APPLIED === "1";
  var backupExists = d.SUPER_PS_BACKUP_EXISTS === "1";
  setSwitch("lowBattSwitch", lowBattOn);
  if ($("superPsModeHint")) {
    $("superPsModeHint").textContent = superMode === "native" ? "原生策略" : "电量伪装";
  }
  var smBtns = $("superPsModeGroup") ? $("superPsModeGroup").querySelectorAll(".chip-btn") : [];
  for (var _si = 0; _si < smBtns.length; _si++) {
    smBtns[_si].classList.toggle("active", smBtns[_si].getAttribute("data-super-mode") === superMode);
  }
  if ($("lowBattPill")) {
    var lbEl = $("lowBattPill");
    lbEl.className = "node-pill";
    if (!lowBattOn) {
      lbEl.classList.add("offline");
      lbEl.textContent = "已关闭";
    } else if (superMode === "native") {
      if (nativeApplied) { lbEl.classList.add("ok"); lbEl.textContent = "原生策略已生效"; }
      else { lbEl.classList.add("warn"); lbEl.textContent = "原生策略待生效"; }
    } else if (lowBattPid > 1) {
      lbEl.classList.add("ok");
      lbEl.textContent = "伪装守护运行中";
    } else {
      lbEl.classList.add("warn");
      lbEl.textContent = "待重启生效";
    }
  }
  if ($("superPsBackupPill")) {
    var sbEl = $("superPsBackupPill");
    sbEl.className = "node-pill";
    if (backupExists) { sbEl.classList.add("ok"); sbEl.textContent = "已备份"; }
    else { sbEl.classList.add("offline"); sbEl.textContent = "未备份"; }
  }

  // Tab 2 触控优化
  var touchOn = d.CFG_TOUCH_ENABLE === "1";
  var touchAvail = d.TOUCH_AVAILABLE === "1";
  var touchApplied = d.TOUCH_APPLIED === "1";
  var touchLoop = num(d.TOUCH_LOOP_PID, 0) > 0;
  var touchCfgRate = num(d.CFG_TOUCH_RATE, 360);
  var touchEffRate = num(d.TOUCH_RATE, touchCfgRate);
  setSwitch("touchSwitch", touchOn);
  renderBrightCap(d);
  renderShellInjectControls(d);
  renderBypassBuckControls(d);
  renderTouchAuto(d);
  renderTouchRate(touchCfgRate, touchAvail, touchOn, touchEffRate);
  var touchRestoreFail = !touchOn && (d.TOUCH_RESTORE_FAILED === "1" || d.TOUCH_NOTE === "restore_failed");
  if ($("touchNodePill")) {
    var tpEl = $("touchNodePill");
    tpEl.className = "node-pill";
    if (!touchAvail) {
      tpEl.classList.add("offline");
      tpEl.textContent = "缺少 touchHidlTest";
    } else if (touchRestoreFail) {
      tpEl.classList.add("warn");
      tpEl.textContent = "恢复 120Hz 失败 · 待重试";
    } else if (!touchOn) {
      tpEl.classList.add("offline");
      tpEl.textContent = "已关闭 · 原厂 120Hz";
    } else if (touchApplied && touchLoop) {
      tpEl.classList.add("ok");
      tpEl.textContent = "写入中 · " + touchEffRate + "Hz";
    } else if (touchLoop) {
      tpEl.classList.add("warn");
      tpEl.textContent = "写入异常";
    } else {
      tpEl.classList.add("warn");
      tpEl.textContent = "采样服务未运行";
    }
  }
  if ($("touchPill")) {
    var tpill = $("touchPill");
    tpill.className = "badge";
    if (!touchAvail) tpill.textContent = "不可用";
    else if (touchRestoreFail) tpill.textContent = "恢复失败";
    else if (!touchOn) tpill.textContent = "已关闭";
    else tpill.textContent = touchEffRate + " Hz";
  }
  if ($("touchTip")) {
    var touchXml = touchXmlText(d);
    var touchMismatch = touchEffRate !== touchCfgRate;
    if (!touchAvail) {
      $("touchTip").textContent = "未检测到 touchHidlTest，采样率写入不可用；" + touchXml;
    } else if (touchRestoreFail) {
      $("touchTip").textContent = "触控优化已关闭，但立即恢复原厂 120Hz 失败；请重新切换开关重试或重启手机恢复。";
    } else if (!touchOn) {
      $("touchTip").textContent = "已关闭采样率写入，恢复原厂 120Hz 并关闭游戏增强位；" + touchXml;
    } else {
      $("touchTip").textContent = "当前下发 " + touchEffRate + "Hz；" + touchXml + (touchMismatch ? " 当前下发与全局目标不一致（可能命中应用规则或等待写入）。" : "");
    }
  }

  // Tab 2 内核钩子开关：绑定配置意图 + 独立徽标显示内核实时状态
  var hookLoaded = d.HOOK_LOADED === "1";
  var koDegraded = d.KO_FALLBACK === "1";
  var hookUsable = hookLoaded && !koDegraded;
  var cfgLadderOn = d.CFG_LADDER_HOOK_ENABLE === "1";
  var cfgFullOn   = d.CFG_FULL_HOOK_ENABLE === "1";
  setSwitch("ladderSwitch", cfgLadderOn);
  setSwitch("fullHookSwitch", cfgFullOn);
  $("ladderSwitch").disabled = !hookUsable;
  $("fullHookSwitch").disabled = !hookUsable;
  if ($("ladderResetBtn")) $("ladderResetBtn").disabled = !hookUsable;
  updateHookNodePill("ladderNodePill", cfgLadderOn, d.LADDER_HOOK === "1", hookLoaded, isHt, koDegraded);
  updateHookNodePill("fullHookNodePill", cfgFullOn, d.FULL_HOOK === "1", hookLoaded, isHt, koDegraded);
  updateWarmNodePill("warmNodePill", d, isHt);
  if ($("ladderResetHint")) $("ladderResetHint").textContent = ladderStateText(d, false);

  // Tab 1 服务状态 & 清节点按钮运行态禁用
  var svcUp = num(d.SVC_PID, 0) > 0;
  var zwUp = num(d.ZW_PID, 0) > 0;
  var cwUp = num(d.CW_PID, 0) > 0;
  $("svcSummary").textContent =
    (svcUp ? "守护运行中" : "守护未运行") + " · " +
    (zwUp ? "控制器接管线程活跃" : (cwUp ? "Netlink 等待插电" : "控制器空闲"));

  var clearBtn = $("clearNodesBtn");
  var clearHint = $("clearNodesHint");
  if (clearBtn) {
    clearBtn.disabled = zwUp;
    clearBtn.title = zwUp ? "充电中请先停止接管" : "";
  }
  if (clearHint) clearHint.hidden = !zwUp;

  // Tab 3 诊断指标（8 格：3 进程 + 电池 + 3 内核钩子 + 掉压保护）
  var runMode = d.RUN_MODE || (koDegraded ? "user_fallback" : (hookLoaded ? "ko_ready" : "user_fallback"));
  var isFsBreaker = d.FAILSAFE_MODE === "breaker" || d.CTL_PHASE === "failsafe_latched" || d.LIMIT_CODE === "failsafe_breaker";
  var runModeText = (runMode === "failsafe" && isFsBreaker)
    ? "FAILSAFE 熔断交还"
    : (({
      ko_ready: "内核钩子 (KO)",
      ko: "内核钩子 (KO)",
      user_fallback: "用户态降级",
      failsafe: "FAILSAFE 锁存",
      watchdog: "看门狗熔断",
      disabled: "充电接管已停用"
    })[runMode] || runMode);
  var protSub = String(d.RUN_MODE_REASON || "").trim();
  if (isFsBreaker && (!protSub || protSub.indexOf("CHG_DISABLE=1") >= 0)) {
    protSub = "已触发过压熔断并交还原厂接管（本次插电不再重接管，拔线重置）";
  }
  var pfCnt = num(d.PROT_FAILSAFE_COUNT, 0);
  var pdCnt = num(d.PROT_DROP_COUNT, 0);
  if (!protSub && (pfCnt > 0 || pdCnt > 0)) protSub = "保护触发 FAILSAFE " + pfCnt + " · 掉压 " + pdCnt;
  renderKvTwoLine($("runModeState"), runModeText, protSub);
  $("pidSvc").textContent = svcUp ? d.SVC_PID : "未运行";
  $("pidZw").textContent = zwUp ? d.ZW_PID : "未运行";
  $("pidCw").textContent = cwUp ? d.CW_PID : "空闲";

  var soh = String(d.BATT_SOH || "").trim();
  var hasRm = d.BATT_RM !== undefined && d.BATT_RM !== "" && isFinite(Number(d.BATT_RM)) && Number(d.BATT_RM) >= 0;
  var rm = hasRm ? Math.round(Number(d.BATT_RM)) : -1;
  var fcc = num(d.BATT_FCC, 0);
  var capText = fcc > 0 ? (rm >= 0 ? (rm + " / " + fcc + " mAh") : (fcc + " mAh")) : "";
  if (soh && soh !== "0") {
    renderKvTwoLine($("battSoh"), soh + "%", capText);
  } else {
    renderKvTwoLine($("battSoh"), capText || "—", "");
  }

  var ws = parseWarmStat(d);
  if (!hookLoaded) {
    renderKvTwoLine($("warmState"), "未加载", "");
  } else if (koDegraded) {
    renderKvTwoLine($("warmState"), "钩子已降级", "用户态控充");
  } else if (ws.valid && !ws.uOk && !ws.pOk) {
    renderKvTwoLine($("warmState"), "探针未注册", "见 dmesg");
  } else if (d.WARM_HOOK === "1") {
    var wMain = (ws.uAct || ws.pAct) ? "生效中 (49.5°C)" : "已开启 · 待捕获";
    var wSub = "";
    if (ws.uAct && ws.pAct) {
      wSub = "UFCS/PPS · 改写 " + ws.patched;
    } else if (ws.uAct) {
      wSub = "UFCS" + (ws.uOrig > 0 ? (" 原" + (ws.uOrig / 10).toFixed(1) + "°C") : "") + " · " + ws.patched + "次";
    } else if (ws.pAct) {
      wSub = "PPS" + (ws.pOrig > 0 ? (" 原" + (ws.pOrig / 10).toFixed(1) + "°C") : "") + " · " + ws.patched + "次";
    } else {
      wSub = (ws.uOk && ws.pOk ? "UFCS/PPS 就绪" : (ws.uOk ? "UFCS 就绪" : "PPS 就绪"));
    }
    renderKvTwoLine($("warmState"), wMain, wSub);
  } else {
    var wIdleMain = isHt ? "高温恢复原厂" : "待机 (原厂)";
    var origT = ws.uOrig || ws.pOrig;
    var wIdleSub = origT > 0
      ? ("原值 " + (origT / 10).toFixed(1) + "°C · 改写 " + ws.patched)
      : ((ws.uOk && ws.pOk ? "UFCS/PPS 就绪" : (ws.uOk ? "UFCS 就绪" : (ws.pOk ? "PPS 就绪" : "就绪"))) + (ws.patched > 0 ? (" · 改写 " + ws.patched) : ""));
    renderKvTwoLine($("warmState"), wIdleMain, wIdleSub);
  }

  var fs = parseFullStat(d);
  if (!hookLoaded) {
    renderKvTwoLine($("fullHookState"), "未加载", "");
  } else if (koDegraded) {
    renderKvTwoLine($("fullHookState"), "钩子已降级", "用户态控充");
  } else if (!fs.kprobeOk) {
    renderKvTwoLine($("fullHookState"), "未注册", "");
  } else {
    var fMain = d.FULL_HOOK === "1" ? "生效中" : (isHt ? "高温暂关" : (cfgFullOn ? "待接管启用" : "未启用"));
    renderKvTwoLine($("fullHookState"), fMain, "已拦截 " + fs.blocked + " 次");
  }

  renderKvTwoLine(
    $("ladderState"),
    koDegraded ? "钩子已降级" : ladderStateText(d, true),
    koDegraded ? "用户态控充 · 阶梯改写不可用" : (hookLoaded ? ("改写 " + (d.PUC_PATCHED || "0") + " · 跳过 " + (d.PUC_SKIPPED || "0")) : "")
  );

  var dropCnt = num(d.DROP_COUNT, 0);
  var maxRe = num(d.CFG_MAX_REENGAGE, 3);
  var dropSub = d.CTL_PHASE === "drop_latched" ? "已熔断（降温/5min 恢复）"
    : (d.CTL_PHASE === "bus_drop" ? "掉 5V 释放中"
    : (dropCnt > 0 ? "已触发重接管保护" : (zwUp ? "本次会话正常" : "待机")));
  renderKvTwoLine($("dropState"), dropCnt + " / " + maxRe + " 次", dropSub);
  renderDiagHookStates(d, hookLoaded);

  renderModuleStatus(d);
  renderProtoPreset(d);
  renderChargeLimitControls(d);
  renderTempSessionCard(d);
  renderNightModeControls(d);
  renderAppChargeControls(d);
  renderVolumeControls(d);
  renderZramControls(d);
  renderPps55w(d);
  renderPdWiredBoost(d);
  renderDisplayOc(d);
  livePush(d);
  liveRender();
  renderHealth(d);
  maybeRefreshReasonTimeline(d);

  var activeEl = document.activeElement;
  var chgPanel = $("tab-charging");
  var featPanel = $("tab-features");
  var editingTuning = !!(activeEl && activeEl.tagName === "INPUT" &&
    ((chgPanel && chgPanel.contains(activeEl)) || (featPanel && featPanel.contains(activeEl))));
  if (!state.dirty && !editingTuning) {
    fillTuningForm(d);
  }
  renderPresets(d);
  renderSubpageSummaries(d);
  if (typeof hooks.refreshPending === "function") {
    try { hooks.refreshPending(d); } catch (e) {}
  }
  if (typeof hooks.applyHomeLayout === "function") {
    try { hooks.applyHomeLayout(d); } catch (e) {}
  }
  if (state.subpage === "overview:battery_detail" && typeof hooks.renderBatteryDetail === "function") {
    try { hooks.renderBatteryDetail(d); } catch (e) {}
  }
  if (typeof window !== "undefined" && typeof window.__menghuaShellSync === "function") {
    try { window.__menghuaShellSync(); } catch (e) {}
  }
}

function renderStatusFailure(msg) {
  state.statusFailed = true;
  state.statusErrorText = msg || "读取设备状态失败";
  state.statusLoadedOnce = true;
  if (document.documentElement && document.documentElement.classList) {
    document.documentElement.classList.remove("is-initial-loading");
  }
  var failSc = resolveOverviewScenario(null, { readFailed: true, lastProtection: state.lastProtection });
  var pill = $("phasePill");
  if (pill) pill.className = "status-pill " + (hasKsu() ? failSc.pillCls : "offline");
  var ptext = $("phaseText");
  if (ptext) ptext.textContent = hasKsu() ? failSc.pillText : "预览模式";
  if (hasKsu()) {
    if ($("heroPower")) $("heroPower").textContent = "—";
    if ($("heroKicker")) $("heroKicker").textContent = failSc.kicker;
    var clearIds = ["ibatVal", "tempVal", "targetVal", "thermalCeil", "socRingVal", "socChip", "protoChip", "hookChip", "svoocChip", "healthSoh", "healthCycle", "healthCutoff", "battSoh"];
    for (var ci = 0; ci < clearIds.length; ci++) {
      if ($(clearIds[ci])) $(clearIds[ci]).textContent = "—";
    }
  }
  var limitBar = $("chargeLimitBar");
  if (limitBar) limitBar.hidden = true;
  renderOtaAlert({});
  renderNotices({});
  markSubpageSummariesFailed();
  syncStatusErrorNotice(state.statusErrorText);
  return false;
}

export async function loadStatus(force) {
  if (runtime.csvScrubbing) return;
  if (polling && !force) return;
  polling = true;
  var myStatusGen = ++statusGen;
  var startMutGen = runtime.mutationGen;
  try {
    var res = await execAsync(sh("status"));
    if (myStatusGen !== statusGen || startMutGen !== runtime.mutationGen) return;
    var kv = parseKV(res.out);
    if (isCmdOk(res, kv)) {
      renderStatus(kv);
      return true;
    } else {
      return renderStatusFailure(formatCmdError(res, kv, "读取设备状态失败"));
    }
  } catch (e) {
    return renderStatusFailure("状态读取异常");
  } finally {
    if (myStatusGen === statusGen) polling = false;
  }
}

// ---- 电池全部数据弹层 ----
function fillHealthSheet(d) {
  function setv(id, v) { if ($(id)) $(id).textContent = (v === "" || v === undefined || v === null) ? "—" : v; }

  setv("hsSoh", (d.HEALTH_SOH && d.HEALTH_SOH !== "0") ? d.HEALTH_SOH + " %" : ((d.BATT_SOH && d.BATT_SOH !== "0") ? d.BATT_SOH + " %" : "—"));
  var th = formatTrueHealthSummary(d);
  setv("hsDesignCap", th.designCapText);
  setv("hsRawSoh", th.rawSohText);
  setv("hsRawFcc", th.rawFccText);
  setv("hsQmax", th.qmaxText);
  setv("hsCellsMv", th.cellsText);
  if ($("hsCellsLabel")) $("hsCellsLabel").textContent = Number(d.CELL_SERIES) === 1 ? "电芯独立电压" : "双电芯独立电压";
  setv("hsFvDec", th.fvDecText);
  setv("hsCsvTrend", th.csvTrendText);
  if ($("hsExplain")) $("hsExplain").textContent = th.explainText;
  var hsCycle = String(d.BATT_CYCLE || d.HEALTH_CYCLE || "").trim();
  setv("hsCycle", hsCycle ? hsCycle + " 次" : "—");
  setv("hsRm", d.HEALTH_RM ? d.HEALTH_RM + " mAh" : (d.BATT_RM ? d.BATT_RM + " mAh" : "—"));
  setv("hsFcc", d.HEALTH_FCC ? d.HEALTH_FCC + " mAh" : (d.BATT_FCC ? d.BATT_FCC + " mAh" : "—"));

  var sdH = resolveShutdownView(d);
  var cutSrc = String(d.EFF_SHUTDOWN_VOLTAGE_SRC || "").trim();
  var effTerm = Math.round(num(d.EFF_GAUGE_TERM_VOLTAGE, 0));
  var effTermSrc = String(d.EFF_GAUGE_TERM_VOLTAGE_SRC || "").trim();
  var cutEn = sdH.on || d.EFF_SHUTDOWN_ENABLE === "1";
  var cutT = (effTermSrc === "votable" && effTerm > 0) ? effTerm : num(d.CFG_GAUGE_TERM_VOLTAGE, sdH.mv);
  var cutTermEn = d.CFG_SHUTDOWN_TERM_ENABLE === "1";
  setv("hsCutoff", cutEn
    ? (sdH.mv + " mV" + (sdH.real ? "（实读）" : "") + (sdH.mismatch ? ("（目标 " + sdH.cfgMv + "）") : ""))
    : (sdH.real ? (sdH.mv + " mV（未强制 · 实读）") : "未强制"));
  setv("hsTerm", (cutEn && cutTermEn)
    ? (cutT + " mV")
    : ((effTermSrc === "votable" && effTerm > 0) ? (effTerm + " mV（未强制 · 实读）") : "未强制"));
  setv("hsUvGuard", d.UV_LOW_VBAT_GUARD === "1" ? ("生效中" + (d.UV_GUARD_REASON ? "：" + d.UV_GUARD_REASON : "")) : "未触发");
  setv("hsManu", d.HEALTH_MANU || "—");
}

export function openHealthSheet() {
  var layer = $("healthSheet");
  if (!layer) return;
  if (state.statusFailed) {
    fillHealthSheet({});
    toast("状态读取失败，暂不展示上次缓存");
  } else if (state.status) {
    fillHealthSheet(state.status);
  }
  var sheet = layer.querySelector(".mx-sheet");
  if (!sheet) return;
  var wasHidden = layer.hidden;
  layer.classList.remove("is-open");
  sheet.classList.remove("is-in", "is-out");
  layer.hidden = false;
  if (wasHidden) layerBackPush("healthSheet");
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
}

export function closeHealthSheet() {
  var layer = $("healthSheet");
  if (!layer || layer.hidden) return;
  if (layerBackRequestClose("healthSheet")) return;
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
