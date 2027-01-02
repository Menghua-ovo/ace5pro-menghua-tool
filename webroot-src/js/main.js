/* 梦华萤律（Menghua Tempo）WebUI —— main 模块（由 webroot-src 构建为 webroot/app.js） */
import { CSV_SERIES_META, DISPLAY_OC_SKIP_TEXT, FORM_FIELDS, POLL_MS, ZRAM_ALGO_DESC, parseHzCsv } from "./constants.js";
import { $, enqueueMutation, execAsync, formatCmdError, isCmdOk, isValidCsvName, num, onEl, openExternal, parseKV, sh, shArgs } from "./bridge.js";
import { isBuiltinLz4kdsAllowed, isPkr110Device } from "./registry.js";
import { hooks, runtime, setBusy, state } from "./state.js";
import { afterSlide, bindBackTop, bindBottomSafePadWatchers, bindEdgeBackSwipe, bindLayerBack, bindSwipe, closeModal, closeOptionSheet, dSvgRect, initAccent, initDensity, initFontScale, initInteractionGestures, initSubcardStyle, initTabs, initTheme, initUiStyle, isOptionSheetOpen, openModal, openOptionSheet, setDiagActivate, setFieldError, setSwitch, switchTab, syncUiPrefsFromModule, toast, tryFullscreen } from "./ui-core.js";
import { applyConfPairs, closePresetSheet, closeShareSheet, confirmShareImport, copyShareCode, fmtZramSize, invalidateShareParse, isFormDirty, loadAppChargeRules, openPresetSheet, openShareSheet, parseShareInput, readNumInput, readShareFromClipboard, renderBrightCap, renderDisplayOc, renderPresets, renderVolumeControls, renderZramControls, requestApplyPreset, restoreAllFieldsFromBaseline, restoreHvFieldsFromBaseline, setDirty, syncFormDraftHints, syncFsRecoverMax } from "./tuning.js";
import { closeSubpage, closeSubpageDom, confirmLeaveIfDirty, exitSubpageQuiet, initSubpages, isSubpageOpen, openSubpage, renderSubpageSummaries, requestSubpageBack } from "./subpages.js";
import { RULE_EDIT, clearTouchRuleDeleteError, closeAppPicker, closeRuleEdit, doAppSearch, loadAppNames, loadTouchRules, openAppPicker, renderTouchAuto, renderTouchRate, setTouchRuleDeleteError, updateTouchSelectedPreview } from "./touch.js";
import { bindCsvFilterBar, closeCsvModal, closeCsvSheet, loadCsvData, openCsvModal, openCsvSheet, renderCsvChart, renderCsvDetailChart, requestDeleteCsv, saveCsvNote, scrubCsvAtClientX, syncSeriesChipsUi, updateCsvScrubVisual } from "./sessions.js";
import { bindCsvCompare, closeCompareModal, closeCompareSheet } from "./csv-compare.js";
import { bindStorage } from "./storage.js";
import { bindGovernance, closeConfDiffSheet, refreshCompatDiff, refreshConfTxn, refreshOwnership, refreshRuntimeStats, renderCapabilityTierCard, requestConfSave, runPreflightAudit } from "./governance.js";
import { bindAppWorkbench, closeWorkbenchSheet, refreshAppWorkbench, renderAppWorkbench } from "./app-workbench.js";
import { bindBundlePreview } from "./bundle-preview.js";
import { ackOta, closeHealthSheet, loadStatus, openDtboToolbox, openHealthSheet, renderStatus } from "./overview.js";
import { bindBatteryDetail, openBatteryDetail, renderBatteryDetail } from "./battery-detail.js";
import { bindGlobalSearch, closeSearchSheet } from "./search.js";
import { applyHomeLayout, closeHomeEditSheet, closePendingSheet, initPersonalize, recordRecentChange, refreshPendingBadge, syncSubpageFavButton } from "./personalize.js";
import { bindUpdate, bindWizard, closeVoterSheet, copyVoterSnapshot, exportDiagBundle, loadAdvInfo, loadDiag, loadLogs, loadNodes, maybeStartWizard, openVoterSheet, refreshVoterSheet, renderLogs, runConflictScan, shareLastDiagBundle, triggerLoadDiag } from "./diag.js";
import { bindShellIntegration, refreshShellApkProbe } from "./shell.js";
import { closeCropModal, initWallpaper } from "./wallpaper.js";
import { appChargeProfileLabel, cellSeriesLabel, formatClockHm, normalizeHmInput, pps55wViewState, resolveLimitNodeCandidate, resolveLimitNodeName, validateNightWindow } from "./strategy.js";

function copyAboutText(val, label) {
  var tipOk = "已复制" + (label ? (label + "：") : "：") + val;
  var fallback = function () {
    try {
      var ta = document.createElement("textarea");
      ta.value = val;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      var ok = document.execCommand("copy");
      document.body.removeChild(ta);
      toast(ok ? tipOk : ((label || "内容") + "：" + val + "（请手动复制）"));
    } catch (e) {
      toast((label || "内容") + "：" + val + "（请手动复制）");
    }
  };
  try {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(val).then(function () { toast(tipOk); }, fallback);
      return;
    }
  } catch (e) {}
  fallback();
}

function bindAboutLinks() {
  var host = $("settingsIndex");
  if (host) {
    host.addEventListener("click", function (e) {
      var copyBtn = e.target && e.target.closest ? e.target.closest("[data-copy]") : null;
      if (copyBtn && host.contains(copyBtn)) {
        var val = copyBtn.getAttribute("data-copy");
        var copyLabel = copyBtn.getAttribute("data-copy-label") || "";
        if (val) copyAboutText(val, copyLabel);
        return;
      }
      var btn = e.target && e.target.closest ? e.target.closest("[data-fallback]") : null;
      if (!btn || !host.contains(btn)) return;
      var scheme = btn.getAttribute("data-scheme") || btn.getAttribute("data-fallback");
      var fallback = btn.getAttribute("data-fallback");
      var label = btn.getAttribute("data-label") || "外部链接";
      if (!fallback) return;
      openExternal(scheme, fallback, label);
    });
  }
  var apkLabel = "WebUI";
  try {
    if (window.ksu && typeof window.ksu.appVersionCode === "function") {
      var vc = Number(window.ksu.appVersionCode()) || 0;
      var vn = typeof window.ksu.appVersionName === "function" ? String(window.ksu.appVersionName() || "") : "";
      if (vc > 0) apkLabel = "APK " + (vn ? (vn + " (" + vc + ")") : vc);
    }
  } catch (e) {}
  if ($("aboutApkVer")) $("aboutApkVer").textContent = apkLabel;
  if ($("aboutApkLine")) $("aboutApkLine").textContent = apkLabel;
}

// 状态页标签/卡片 → 目标页（含自动推入二级详情页）：切页、展开并把目标卡片滚到屏幕垂直居中
function jumpToCard(tab, subpageKey, cardId) {
  var scrollToCard = function () {
    if (subpageKey) {
      openSubpage(subpageKey, { noAnim: true });
    } else if (isSubpageOpen()) {
      exitSubpageQuiet();
    }
    var panel = $("tab-" + tab);
    var card = cardId ? $(cardId) : null;
    if (!panel || !card) return;
    // 目标卡片本身或其祖先若为折叠 <details>，先展开再滚动
    var anc = card;
    while (anc) {
      if (anc.tagName === "DETAILS" && anc.open === false) anc.open = true;
      anc = anc.parentElement;
    }
    var prect = panel.getBoundingClientRect();
    var rect = card.getBoundingClientRect();
    var target = panel.scrollTop + (rect.top - prect.top) - Math.max(0, (panel.clientHeight - rect.height) / 2);
    if (!(target > 0)) target = 0;
    try {
      panel.scrollTo({ top: target, behavior: "smooth" });
    } catch (e) {
      panel.scrollTop = target;
    }
    card.classList.remove("jump-flash");
    void card.offsetWidth;
    card.classList.add("jump-flash");
    setTimeout(function () { card.classList.remove("jump-flash"); }, 1800);
  };
  if (state.tab !== tab) {
    if (!subpageKey && isSubpageOpen()) exitSubpageQuiet();
    switchTab(tab);
    afterSlide(scrollToCard);
  } else {
    scrollToCard();
  }
}

function bindTappableAction(id, handler) {
  var el = $(id);
  if (!el) return;
  el.classList.add("is-tappable");
  if (el.tagName !== "BUTTON") {
    el.setAttribute("role", "button");
    el.setAttribute("tabindex", "0");
    el.addEventListener("keydown", function (e) {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        handler(e);
      }
    });
  }
  el.addEventListener("click", handler);
}

function bindCardJumps() {
  // Hero 实时功率曲线 → 诊断页顶部铺开的充电会话曲线（记录首页滚动位置）
  bindTappableAction("liveChartWrap", function () {
    var ov = $("tab-overview");
    if (ov) state.overviewReturnScroll = ov.scrollTop || 0;
    jumpToCard("diag", null, "csvSessionsCard");
    if (!state.csvLoaded) triggerLoadDiag(true);
  });

  // Hero 电量环与功率区点击：电量环推入第 20 电池详情页，功率展示口径与采样时间
  bindTappableAction("socRing", function () { openBatteryDetail($("socRing")); });
  bindTappableAction("heroPowerBox", function () {
    var d = state.status || {};
    var at = state.lastStatusAt ? formatClockHm(state.lastStatusAt) : "—";
    var ib = d.IBAT_MA || "—";
    var cs = cellSeriesLabel(d);
    toast("采样 " + at + " · " + (cs ? (cs + " ") : "") + "整包功率 · 电池电流 " + ib + " mA（负值充入 / 正值流出）");
  });

  // Hero 4 枚状态胶囊全量跳转
  bindTappableAction("protoChip", function () {
    var d = state.status || {};
    if (d.PROTO_PRESET_ACTIVE && d.PROTO_PRESET_ACTIVE !== "auto") {
      jumpToCard("charging", null, "protoPresetCard");
    } else {
      jumpToCard("charging", "charging:proto", "protoCard");
    }
  });
  bindTappableAction("socChip", function () { openBatteryDetail($("socChip")); });
  bindTappableAction("hookChip", function () { jumpToCard("diag", "diag:hooks", "diagHookCard"); });
  bindTappableAction("svoocChip", function () { jumpToCard("diag", "diag:hooks", "diagHookCard"); });

  // Hero 2×2 实时核心 4 格跳转
  bindTappableAction("heroTempTile", function () { jumpToCard("charging", "charging:thermal", "thermalTargetCard"); });
  bindTappableAction("heroIbatTile", function () { jumpToCard("diag", "diag:adv", "advInfoCard"); });
  bindTappableAction("heroTargetTile", function () { jumpToCard("charging", "charging:expert", "expertCapsCard"); });
  bindTappableAction("heroThermalCeilTile", function () { jumpToCard("charging", "charging:thermal", "thermalTargetCard"); });

  // 功能落地总览右上角守护运行胶囊 → 诊断·日志与维护重置
  bindTappableAction("ovSvcPill", function () {
    var ov = $("tab-overview");
    if (ov) state.overviewReturnScroll = ov.scrollTop || 0;
    jumpToCard("diag", "diag:logs", "maintenanceCard");
  });

  // 电池核心 4 格跳转（保护板温度 / 健康度 / 循环次数 / 截止电压）
  bindTappableAction("tfgTile", function () { jumpToCard("diag", "diag:hooks", "diagHookCard"); });
  bindTappableAction("sohTile", function () { openBatteryDetail($("sohTile")); });
  bindTappableAction("cycleTile", function () { openBatteryDetail($("cycleTile")); });
  bindTappableAction("cutoffItem", function () { jumpToCard("features", "features:jierong", "jierongCard"); });

  // 扩展信息内卡片跳转（充电通道 / 亮屏上限 / 智能温控）
  bindTappableAction("brightFccItem", function (e) {
    if (e && typeof e.stopPropagation === "function") e.stopPropagation();
    jumpToCard("charging", "charging:thermal", "brightCapCard");
  });
  bindTappableAction("chargeCard", function () { jumpToCard("charging", "charging:proto", "protoCard"); });
  bindTappableAction("thermalCard", function () { jumpToCard("charging", "charging:thermal", "thermalTargetCard"); });

  // 诊断页铺开的迷你会话曲线预览点击直接打开多维详细分析弹窗
  bindTappableAction("csvChartPreview", function () { openCsvModal(); });

  // V3.2.0 3C：新版「状态」页 6 格功能落地总览点击直达对应二级页
  onEl("ovLz4kds", "click", function () { jumpToCard("features", "features:zram", "zramCard"); });
  onEl("ovPps55w", "click", function () { jumpToCard("charging", "charging:proto", "protoCard"); });
  onEl("ovLimitNight", "click", function () {
    var d = state.status || {};
    if (d.CFG_CHARGE_LIMIT_ENABLE !== "1" && d.CFG_NIGHT_MODE_ENABLE === "1") {
      jumpToCard("charging", "charging:night", "nightModeCard");
    } else {
      jumpToCard("charging", "charging:limit", "chargeLimitCard");
    }
  });
  onEl("ovAppProto", "click", function () {
    var d = state.status || {};
    if (d.PROTO_PRESET_ACTIVE && d.PROTO_PRESET_ACTIVE !== "auto") {
      jumpToCard("charging", null, "protoPresetCard");
    } else {
      jumpToCard("charging", "charging:app", "appChargeCard");
    }
  });
  onEl("ovThermalBright", "click", function () { jumpToCard("charging", "charging:thermal", "thermalTargetCard"); });
  onEl("ovSysQuick", "click", function () {
    if (isSubpageOpen()) exitSubpageQuiet();
    switchTab("features");
  });

  // 状态页策略归因胶囊点击直达对应充电二级页
  var reasonBar = $("strategyReasonBar");
  if (reasonBar) {
    var reasonMap = {
      pd_boost: ["charging", "charging:proto", "pdBoostCard"],
      temp_full: ["charging", "charging:limit", "chargeLimitCard"],
      charge_limit: ["charging", "charging:limit", "chargeLimitCard"],
      limit: ["charging", "charging:limit", "chargeLimitCard"],
      night: ["charging", "charging:night", "nightModeCard"],
      app: ["charging", "charging:app", "appChargeCard"],
      proto: ["charging", null, "protoPresetCard"]
    };
    reasonBar.addEventListener("click", function (e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-reason]") : null;
      if (!btn || !reasonBar.contains(btn)) return;
      var target = reasonMap[btn.getAttribute("data-reason")];
      if (target) jumpToCard(target[0], target[1], target[2]);
    });
  }
}

function bindEvents() {
  // 充电/功能页表单输入级事件委托：实时与 formBaseline 比对更新 dirty 状态
  (function bindDirtyDelegation() {
    function syncDirty() {
      setDirty(isFormDirty());
      renderPresets(state.status || null);
      renderSubpageSummaries(state.status || null);
    }
    var panels = [$("tab-charging"), $("tab-features")];
    for (var p = 0; p < panels.length; p++) {
      if (!panels[p]) continue;
      panels[p].addEventListener("input", syncDirty, true);
      panels[p].addEventListener("change", syncDirty, true);
    }
  })();

  // 底部导航（二级页内点当前 Tab 退回一级目录；点其他 Tab 静默退出二级页并切过去）
  var navs = document.querySelectorAll(".nav-item");
  for (var i = 0; i < navs.length; i++) {
    navs[i].addEventListener("click", function () {
      var target = this.getAttribute("data-tab");
      if (!target) return;
      var doNav = function () {
        if (isSubpageOpen()) {
          if (target === state.tab) {
            closeSubpage();
            return;
          }
          exitSubpageQuiet();
        }
        switchTab(target);
        if (target === "overview" && state.overviewReturnScroll > 0) {
          var ovp = $("tab-overview");
          if (ovp) ovp.scrollTop = state.overviewReturnScroll;
          state.overviewReturnScroll = 0;
        }
      };
      if (isSubpageOpen() && state.dirty) {
        confirmLeaveIfDirty(doNav);
        return;
      }
      doNav();
    });
  }

  onEl("refreshBtn", "click", function () {
    if (state.busy) return;
    loadStatus(true);
    if (state.tab === "diag") loadDiag(true);
    toast("已刷新");
  });

  onEl("rebootBtn", "click", function () {
    openModal("重启设备", "将立即重启设备（用于使 ZRAM 侧载、媒体音量或模块更新生效），确定继续？", function () {
      enqueueMutation(async function () {
        toast("正在重启设备…");
        var res = await execAsync("svc power reboot || reboot", 10000);
        if (res && res.code !== 0) {
          toast("重启指令执行失败，请手动重启");
        }
      });
    }, { confirmText: "立即重启设备", cancelText: "取消", confirmDanger: true });
  });

  // Tab 2 协议开关（串行化 + 乐观更新 + 失败本地回滚，与表单 dirty 隔离）
  function handleProtoSwitchClick(cfgKey, switchId) {
    enqueueMutation(async function () {
      if (!state.status) return;
      var curU = state.status.CFG_UFCS_ENABLE === "0" ? "0" : "1";
      var curV = state.status.CFG_VOOC_ENABLE === "0" ? "0" : "1";
      var curP = state.status.CFG_PPS_ENABLE === "0" ? "0" : "1";
      var prevVal = state.status[cfgKey] === "0" ? "0" : "1";
      var next = prevVal === "1" ? "0" : "1";

      var nextU = cfgKey === "CFG_UFCS_ENABLE" ? next : curU;
      var nextV = cfgKey === "CFG_VOOC_ENABLE" ? next : curV;
      var nextP = cfgKey === "CFG_PPS_ENABLE" ? next : curP;

      if (nextU === "0" && nextV === "0" && nextP === "0") {
        setSwitch(switchId, prevVal === "1");
        toast("至少保留一种快充协议，不能同时关闭 UFCS / VOOC / PPS");
        return;
      }

      setSwitch(switchId, next === "1");
      state.status[cfgKey] = next;
      var confKey = cfgKey.replace(/^CFG_/, "");
      await applyConfPairs([confKey + "=" + next], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        onRollback: function () {
          if (state.status) state.status[cfgKey] = prevVal;
          setSwitch(switchId, prevVal === "1");
        }
      });
    });
  }

  onEl("ufcsSwitch", "click", function () { handleProtoSwitchClick("CFG_UFCS_ENABLE", "ufcsSwitch"); });
  onEl("voocSwitch", "click", function () { handleProtoSwitchClick("CFG_VOOC_ENABLE", "voocSwitch"); });
  onEl("ppsSwitch", "click", function () { handleProtoSwitchClick("CFG_PPS_ENABLE", "ppsSwitch"); });

  onEl("pps5aSwitch", "click", function () {
    enqueueMutation(async function () {
      if (!state.status) return;
      var cur = pps55wViewState(state.status);
      if (!cur.canActivate) return;
      var prev5a = state.status.CFG_PPS_5A_ENABLE === "0" ? "0" : "1";
      var prevKo = state.status.CFG_PPS_55W_KO_ENABLE === "1" ? "1" : "0";
      var dtbo5a = state.status.DTBO_PPS_5A === "1";
      var nextOn = !cur.enabled;
      var pairs = nextOn
        ? (dtbo5a ? ["PPS_5A_ENABLE=1"] : ["PPS_5A_ENABLE=1", "PPS_55W_KO_ENABLE=1"])
        : ["PPS_5A_ENABLE=0", "PPS_55W_KO_ENABLE=0"];
      setSwitch("pps5aSwitch", nextOn);
      state.status.CFG_PPS_5A_ENABLE = nextOn ? "1" : "0";
      if (!dtbo5a || !nextOn) state.status.CFG_PPS_55W_KO_ENABLE = nextOn ? "1" : "0";
      await applyConfPairs(pairs, {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        onRollback: function () {
          if (state.status) {
            state.status.CFG_PPS_5A_ENABLE = prev5a;
            state.status.CFG_PPS_55W_KO_ENABLE = prevKo;
          }
          setSwitch("pps5aSwitch", cur.enabled);
        }
      });
    });
  });

  // V3.3.0 阶段 4B：固定档 PD (9V) 有线提速总开关
  onEl("pdBoostSwitch", "click", function () {
    enqueueMutation(async function () {
      if (!state.status || state.status.CFG_CHARGE_ENABLE === "0") return;
      var prev = state.status.CFG_PD_WIRED_BOOST_ENABLE === "1" ? "1" : "0";
      var next = prev === "1" ? "0" : "1";
      setSwitch("pdBoostSwitch", next === "1");
      state.status.CFG_PD_WIRED_BOOST_ENABLE = next;
      await applyConfPairs(["PD_WIRED_BOOST_ENABLE=" + next], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        onRollback: function () {
          if (state.status) state.status.CFG_PD_WIRED_BOOST_ENABLE = prev;
          setSwitch("pdBoostSwitch", prev === "1");
        }
      });
    });
  });

  onEl("shutdownSwitch", "click", function () {
    enqueueMutation(async function () {
      if (!state.status) return;
      var prevVal = state.status.CFG_SHUTDOWN_ENABLE === "0" ? "0" : "1";
      var next = prevVal === "1" ? "0" : "1";
      setSwitch("shutdownSwitch", next === "1");
      state.status.CFG_SHUTDOWN_ENABLE = next;
      // 仅提交开关本身，绝不覆盖用户已保存的自定义解容电压；仅当电压非法/缺失时回退默认 2800。
      var pairs = ["SHUTDOWN_ENABLE=" + next];
      var sdRaw = Number(state.status.CFG_GAUGE_SHUTDOWN_VOLTAGE);
      var tmRaw = Number(state.status.CFG_GAUGE_TERM_VOLTAGE);
      if (!isFinite(sdRaw) || sdRaw < 2600 || sdRaw > 3100) pairs.push("GAUGE_SHUTDOWN_VOLTAGE=2800");
      if (!isFinite(tmRaw) || tmRaw < 2600 || tmRaw > 3100) pairs.push("GAUGE_TERM_VOLTAGE=2800");
      await applyConfPairs(pairs, {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        onRollback: function () {
          if (state.status) state.status.CFG_SHUTDOWN_ENABLE = prevVal;
          setSwitch("shutdownSwitch", prevVal === "1");
        }
      });
    });
  });

  // 充电接管总开关：关闭仅停用充电控流与 cvchg.ko，ZRAM / 触控 / 高刷 / 解容等独立功能不受影响。
  onEl("chargeEnableSwitch", "click", function () {
    enqueueMutation(async function () {
      if (!state.status) return;
      var prevVal = state.status.CFG_CHARGE_ENABLE === "0" ? "0" : "1";
      var next = prevVal === "1" ? "0" : "1";
      setSwitch("chargeEnableSwitch", next === "1");
      state.status.CFG_CHARGE_ENABLE = next;
      await applyConfPairs(["CHARGE_ENABLE=" + next], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        successMsg: next === "1"
          ? "已启用充电接管控制（约 3 秒内恢复接管）"
          : "已关闭充电接管控制：仅停用充电控流与 cvchg.ko，ZRAM / 触控 / 高刷 / 解容等独立功能不受影响",
        onRollback: function () {
          if (state.status) state.status.CFG_CHARGE_ENABLE = prevVal;
          setSwitch("chargeEnableSwitch", prevVal === "1");
        }
      });
    });
  });

  onEl("shutdownTermSwitch", "click", function () {
    enqueueMutation(async function () {
      if (!state.status) return;
      var prevVal = state.status.CFG_SHUTDOWN_TERM_ENABLE === "1" ? "1" : "0";
      var next = prevVal === "1" ? "0" : "1";
      setSwitch("shutdownTermSwitch", next === "1");
      state.status.CFG_SHUTDOWN_TERM_ENABLE = next;
      await applyConfPairs(["SHUTDOWN_TERM_ENABLE=" + next], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        successMsg: next === "1" ? "已开启高级：同时修改电量计截止电压" : "已关闭：电量计截止电压释放回原厂",
        onRollback: function () {
          if (state.status) state.status.CFG_SHUTDOWN_TERM_ENABLE = prevVal;
          setSwitch("shutdownTermSwitch", prevVal === "1");
        }
      });
    });
  });

  // 防超级省电开关：写入配置，后端按开关与方式自行启停
  onEl("lowBattSwitch", "click", function () {
    enqueueMutation(async function () {
      if (!state.status) return;
      var prevVal = state.status.CFG_LOW_BATT_HOLD_ENABLE === "1" ? "1" : "0";
      var next = prevVal === "1" ? "0" : "1";
      var mode = state.status.CFG_LOW_BATT_HOLD_MODE === "dumpsys" ? "dumpsys" : "native";
      setSwitch("lowBattSwitch", next === "1");
      state.status.CFG_LOW_BATT_HOLD_ENABLE = next;
      await applyConfPairs(["LOW_BATT_HOLD_ENABLE=" + next], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        successMsg: next === "1"
          ? (mode === "native" ? "已开启防超级省电（原生策略）" : "已开启防超级省电（电量伪装）")
          : "已关闭防超级省电",
        onRollback: function () {
          if (state.status) state.status.CFG_LOW_BATT_HOLD_ENABLE = prevVal;
          setSwitch("lowBattSwitch", prevVal === "1");
        }
      });
    });
  });

  (function bindSuperPsMode() {
    var group = $("superPsModeGroup");
    if (!group) return;
    group.addEventListener("click", function (e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-super-mode]") : null;
      if (!btn || !group.contains(btn)) return;
      var mode = btn.getAttribute("data-super-mode");
      if (!mode || !state.status || mode === (state.status.CFG_LOW_BATT_HOLD_MODE === "dumpsys" ? "dumpsys" : "native")) return;
      enqueueMutation(async function () {
        var prev = state.status.CFG_LOW_BATT_HOLD_MODE === "dumpsys" ? "dumpsys" : "native";
        state.status.CFG_LOW_BATT_HOLD_MODE = mode;
        renderStatus(state.status, { cached: true });
        await applyConfPairs(["LOW_BATT_HOLD_MODE=" + mode], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          successMsg: mode === "native" ? "已切换为原生策略" : "已切换为电量伪装",
          onRollback: function () {
            if (state.status) state.status.CFG_LOW_BATT_HOLD_MODE = prev;
            renderStatus(state.status, { cached: true });
          }
        });
      });
    });
  })();

  onEl("superPsBackupBtn", "click", function () {
    enqueueMutation(async function () {
      var res = await execAsync(sh("super_ps_backup"));
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) { toast(formatCmdError(res, kv, "备份策略失败")); return; }
      toast("已备份当前策略");
      loadStatus(true);
    });
  });

  onEl("superPsRestoreBtn", "click", function () {
    enqueueMutation(async function () {
      var res = await execAsync(sh("super_ps_restore"));
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) { toast(formatCmdError(res, kv, "恢复原厂策略失败")); return; }
      toast("已恢复原厂策略并关闭防超级省电");
      loadStatus(true);
    });
  });

  // Tab 2 触控优化：开关与采样率即时写入 menghua_ace5pro.conf，后端立即应用一次
  function applyTouchRate(rate) {
    if (!state.status) return;
    var prevRate = num(state.status.CFG_TOUCH_RATE, 360);
    state.status.CFG_TOUCH_RATE = String(rate);
    state.touchCustomOpen = false;
    renderTouchRate(rate, state.status.TOUCH_AVAILABLE === "1", state.status.CFG_TOUCH_ENABLE === "1", num(state.status.TOUCH_RATE, rate));
    enqueueMutation(async function () {
      await applyConfPairs(["TOUCH_RATE=" + rate], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        successMsg: "触控采样率已设置为 " + rate + "Hz",
        onRollback: function () {
          if (state.status) state.status.CFG_TOUCH_RATE = String(prevRate);
          renderTouchRate(prevRate, state.status.TOUCH_AVAILABLE === "1", state.status.CFG_TOUCH_ENABLE === "1", num(state.status.TOUCH_RATE, prevRate));
        }
      });
    });
  }

  onEl("touchSwitch", "click", function () {
    enqueueMutation(async function () {
      if (!state.status) return;
      var prevVal = state.status.CFG_TOUCH_ENABLE === "0" ? "0" : "1";
      var next = prevVal === "1" ? "0" : "1";
      setSwitch("touchSwitch", next === "1");
      state.status.CFG_TOUCH_ENABLE = next;
      var pairs = ["TOUCH_ENABLE=" + next];
      if (next === "1") pairs.push("TOUCH_RATE=" + num(state.status.CFG_TOUCH_RATE, 360));
      var touchXml = (isPkr110Device(state.status) && (state.status.DEVICE_MODEL || state.status.DEVICE_TIER))
        ? "；PKR110 静态触控 XML 需重启后生效"
        : "；当前机型不挂载 24811 静态触控 XML";
      await applyConfPairs(pairs, {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        successMsg: next === "1"
          ? (state.status.TOUCH_AVAILABLE === "1"
              ? ("触控优化已开启；采样率立即生效" + touchXml)
              : ("触控优化已开启；未检测到 touchHidlTest" + touchXml))
          : ("触控优化已关闭；已恢复原厂 120Hz" + touchXml),
        onRollback: function () {
          if (state.status) state.status.CFG_TOUCH_ENABLE = prevVal;
          setSwitch("touchSwitch", prevVal === "1");
        }
      });
    });
  });

  /* ---- 亮屏策略 ---- */
  onEl("brightCapSwitch", "click", function () {
    enqueueMutation(async function () {
      if (!state.status) return;
      var prev = state.status.CFG_BRIGHT_SCREEN_CAP_ENABLE === "1" ? "1" : "0";
      var next = prev === "1" ? "0" : "1";
      setSwitch("brightCapSwitch", next === "1");
      state.status.CFG_BRIGHT_SCREEN_CAP_ENABLE = next;
      await applyConfPairs(["BRIGHT_SCREEN_CAP_ENABLE=" + next], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        successMsg: next === "1"
          ? "亮屏限制已开启；亮屏时电流压到上限值，息屏自动恢复"
          : "亮屏限制已关闭；电流上限恢复到完整值",
        onRollback: function () {
          if (state.status) state.status.CFG_BRIGHT_SCREEN_CAP_ENABLE = prev;
          setSwitch("brightCapSwitch", prev === "1");
        }
      });
      renderBrightCap(state.status || {});
    });
  });

  /* ---- V3.0 阶段 E：门控壳温注入 / 系统旁路供电增强 ---- */
  onEl("shellInjectSwitch", "click", function () {
    enqueueMutation(async function () {
      if (!state.status) return;
      var prev = state.status.CFG_SHELL_TEMP_INJECT === "1" ? "1" : "0";
      var next = prev === "1" ? "0" : "1";
      setSwitch("shellInjectSwitch", next === "1");
      state.status.CFG_SHELL_TEMP_INJECT = next;
      await applyConfPairs(["SHELL_TEMP_INJECT=" + next], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        successMsg: next === "1"
          ? "门控壳温注入已开启；接管期按配置注入壳温"
          : "门控壳温注入已关闭；恢复原厂壳温",
        onRollback: function () {
          if (state.status) state.status.CFG_SHELL_TEMP_INJECT = prev;
          setSwitch("shellInjectSwitch", prev === "1");
        }
      });
    });
  });

  onEl("bypassForceBuckSwitch", "click", function () {
    enqueueMutation(async function () {
      if (!state.status) return;
      var prev = state.status.CFG_BYPASS_FORCE_BUCK === "1" ? "1" : "0";
      var next = prev === "1" ? "0" : "1";
      setSwitch("bypassForceBuckSwitch", next === "1");
      state.status.CFG_BYPASS_FORCE_BUCK = next;
      await applyConfPairs(["BYPASS_FORCE_BUCK=" + next], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        successMsg: next === "1"
          ? "系统旁路供电增强已开启；仅在 ColorOS 旁路充电时生效"
          : "系统旁路供电增强已关闭",
        onRollback: function () {
          if (state.status) state.status.CFG_BYPASS_FORCE_BUCK = prev;
          setSwitch("bypassForceBuckSwitch", prev === "1");
        }
      });
    });
  });


  /* ---- 按应用自动切换 ---- */
  onEl("touchAutoSwitch", "click", function () {
    enqueueMutation(async function () {
      if (!state.status) return;
      var prev = state.status.CFG_TOUCH_AUTO_SWITCH === "1" ? "1" : "0";
      var next = prev === "1" ? "0" : "1";
      setSwitch("touchAutoSwitch", next === "1");
      state.status.CFG_TOUCH_AUTO_SWITCH = next;
      var pairs = ["TOUCH_AUTO_SWITCH=" + next];
      if (next === "1") {
        pairs.push("TOUCH_RATE_GLOBAL=" + num(state.status.CFG_TOUCH_RATE_GLOBAL, num(state.status.CFG_TOUCH_RATE, 360)));
      }
      await applyConfPairs(pairs, {
        quiet: true, revertOnFail: true, keepDirty: true,
        successMsg: next === "1"
          ? "按应用切换已开启；约 2 秒内按规则生效，未命中规则用全局档"
          : "按应用切换已关闭；恢复单一固定采样率",
        onRollback: function () {
          if (state.status) state.status.CFG_TOUCH_AUTO_SWITCH = prev;
          setSwitch("touchAutoSwitch", prev === "1");
        }
      });
      renderTouchAuto(state.status);
    });
  });

  (function bindTouchGlobalGroup() {
    var group = $("touchGlobalGroup");
    if (!group) return;
    group.addEventListener("click", function (e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-touch-global]") : null;
      if (!btn || !group.contains(btn)) return;
      var v = num(btn.getAttribute("data-touch-global"), 0);
      if (!v) return;
      enqueueMutation(async function () {
        var prev = num(state.status ? state.status.CFG_TOUCH_RATE_GLOBAL : 360, 360);
        if (state.status) state.status.CFG_TOUCH_RATE_GLOBAL = String(v);
        renderTouchAuto(state.status || {});
        await applyConfPairs(["TOUCH_RATE_GLOBAL=" + v], {
          quiet: true, revertOnFail: true, keepDirty: true,
          successMsg: "全局档位已设为 " + v + "Hz",
          onRollback: function () {
            if (state.status) state.status.CFG_TOUCH_RATE_GLOBAL = String(prev);
            renderTouchAuto(state.status || {});
          }
        });
      });
    });
  })();

  /* ---- 规则增删 ---- */
  (function bindTouchRuleRate() {
    var grp = $("touchRuleRateGroup");
    if (!grp) return;
    grp.addEventListener("click", function (e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-rule-rate]") : null;
      if (!btn || !grp.contains(btn)) return;
      state.touchRuleRate = num(btn.getAttribute("data-rule-rate"), 120);
      var all = grp.querySelectorAll("[data-rule-rate]");
      for (var i = 0; i < all.length; i++) {
        all[i].classList.toggle("active", all[i] === btn);
      }
    });
  })();

  onEl("touchRuleFgBtn", "click", function () {
    openAppPicker("inTouchRulePkg");
  });

  onEl("appPickerSearch", "input", function () {
    var kw = this.value;
    if (runtime.appSearchTimer) clearTimeout(runtime.appSearchTimer);
    runtime.appSearchTimer = setTimeout(function () { doAppSearch(kw); }, 320);
  });

  onEl("appPickerSheet", "click", function (e) {
    if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close")) closeAppPicker();
  });

  onEl("ruleEditSheet", "click", function (e) {
    if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close")) closeRuleEdit();
  });

  onEl("ruleEditSave", "click", function () {
    var pkg = RULE_EDIT.pkg, rate = RULE_EDIT.rate;
    if (!pkg) return;
    enqueueMutation(async function () {
      var res = await execAsync(shArgs(["touch_rules", "add", pkg, String(rate)]));
      var kv = parseKV(res.out);
      if (isCmdOk(res, kv)) {
        toast(pkg + " \u2192 " + rate + "Hz");
        closeRuleEdit();
        await loadTouchRules();
      } else {
        toast(formatCmdError(res, kv, "保存失败"));
      }
    });
  });

  onEl("touchRuleAddBtn", "click", function () {
    enqueueMutation(async function () {
      var inp = $("inTouchRulePkg");
      var pkg = inp ? String(inp.value || "").trim() : "";
      if (!/^[A-Za-z0-9_.]+$/.test(pkg)) { toast("包名格式不对"); return; }
      var rate = state.touchRuleRate || 120;
      var res = await execAsync(shArgs(["touch_rules", "add", pkg, String(rate)]));
      var kv = parseKV(res.out);
      if (isCmdOk(res, kv)) {
        clearTouchRuleDeleteError(pkg);
        toast("已添加 " + pkg + " → " + rate + "Hz");
        if (inp) inp.value = "";
        updateTouchSelectedPreview("", "");
        await loadTouchRules();
      } else {
        toast(formatCmdError(res, kv, "添加失败"));
      }
    });
  });

  onEl("inTouchRulePkg", "input", function () {
    var val = String(this.value || "").trim();
    updateTouchSelectedPreview(val, "");
  });

  function execDeleteTouchRule(pkg) {
    if (!pkg) return;
    enqueueMutation(async function () {
      var res = await execAsync(shArgs(["touch_rules", "del", pkg]));
      var kv = parseKV(res.out);
      if (isCmdOk(res, kv)) {
        clearTouchRuleDeleteError(pkg);
        toast("已删除 " + pkg);
      } else {
        var errMsg = formatCmdError(res, kv, "删除失败");
        setTouchRuleDeleteError(pkg, errMsg);
        toast("删除失败，规则仍保留：" + errMsg);
      }
      await loadTouchRules();
    });
  }

  $("touchRulesList") && $("touchRulesList").addEventListener("click", function (e) {
    var retryBtn = e.target && e.target.closest ? e.target.closest("[data-rule-del-retry]") : null;
    if (retryBtn) {
      e.stopPropagation();
      execDeleteTouchRule(retryBtn.getAttribute("data-rule-del-retry"));
      return;
    }
    var btn = e.target && e.target.closest ? e.target.closest("[data-rule-del]") : null;
    if (!btn) return;
    e.stopPropagation();
    execDeleteTouchRule(btn.getAttribute("data-rule-del"));
  });

  onEl("touchRuleClearBtn", "click", function () {
    enqueueMutation(async function () {
      var res = await execAsync(sh("touch_rules clear"));
      var kv = parseKV(res.out);
      if (isCmdOk(res, kv)) {
        toast("规则已清空");
      } else {
        toast(formatCmdError(res, kv, "清空失败"));
      }
      await loadTouchRules();
    });
  });

  (function bindTouchRateGroup() {
    var group = $("touchRateGroup");
    if (!group) return;
    group.addEventListener("click", function (e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-touch-rate]") : null;
      if (!btn || !group.contains(btn)) return;
      var v = btn.getAttribute("data-touch-rate");
      if (v === "custom") {
        state.touchCustomOpen = true;
        if (state.status) {
          renderTouchRate(num(state.status.CFG_TOUCH_RATE, 360),
            state.status.TOUCH_AVAILABLE === "1",
            state.status.CFG_TOUCH_ENABLE === "1");
        }
        var inp = $("inTouchRate");
        if (inp) { inp.focus(); inp.select(); }
        return;
      }
      var rate = Number(v);
      if (!isFinite(rate) || rate < 60 || rate > 1000) return;
      applyTouchRate(rate);
    });
  })();

  onEl("touchRateApplyBtn", "click", function () {
    var inp = $("inTouchRate");
    if (!inp) return;
    var v = parseInt(inp.value, 10);
    if (!isFinite(v) || v < 60 || v > 1000) {
      toast("采样率需为 60–1000 的整数");
      inp.focus();
      return;
    }
    applyTouchRate(v);
  });
  onEl("inTouchRate", "keydown", function (e) {
    if (e.key === "Enter") {
      e.preventDefault();
      if ($("touchRateApplyBtn")) $("touchRateApplyBtn").click();
    }
  });

  // Tab 2 媒体音量总阶数：写配置 + 模块 system.prop，重启后由 resetprop 生效
  function applyVolumeSteps(steps) {
    if (!state.status) return;
    var prev = Math.round(num(state.status.CFG_MEDIA_VOLUME_STEPS, 30));
    if (steps === prev) {
      toast(steps === 0 ? "媒体音量已是原厂" : "媒体音量已是 " + steps + " 阶");
      return;
    }
    var isPreset = steps === 0 || steps === 30 || steps === 50;
    state.volumeCustomOpen = !isPreset;
    state.status.CFG_MEDIA_VOLUME_STEPS = String(steps);
    renderVolumeControls(state.status);
    enqueueMutation(async function () {
      var ok = await applyConfPairs(["MEDIA_VOLUME_STEPS=" + steps], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true
      });
      if (!ok && state.status) {
        state.status.CFG_MEDIA_VOLUME_STEPS = String(prev);
        renderVolumeControls(state.status);
      } else if (ok) {
        var vinp = $("inVolumeSteps");
        if (vinp && vinp.dataset) delete vinp.dataset.userEdited;
      }
    });
  }

  (function bindVolumeGroup() {
    var group = $("volumeStepsGroup");
    if (!group) return;
    group.addEventListener("click", function (e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-vol-steps]") : null;
      if (!btn || !group.contains(btn)) return;
      var v = btn.getAttribute("data-vol-steps");
      if (v === "custom") {
        state.volumeCustomOpen = true;
        if (state.status) renderVolumeControls(state.status);
        var inp = $("inVolumeSteps");
        if (inp) { inp.focus(); inp.select(); }
        return;
      }
      var steps = Number(v);
      if (!isFinite(steps) || (steps !== 0 && (steps < 5 || steps > 100))) return;
      var vinp2 = $("inVolumeSteps");
      if (vinp2 && vinp2.dataset) delete vinp2.dataset.userEdited;
      applyVolumeSteps(steps);
    });
  })();

  onEl("volumeApplyBtn", "click", function () {
    var inp = $("inVolumeSteps");
    if (!inp) return;
    var v = parseInt(inp.value, 10);
    if (!isFinite(v) || v < 5 || v > 100) {
      toast("媒体音量总档位需为 5–100 的整数");
      inp.focus();
      return;
    }
    applyVolumeSteps(v);
  });
  onEl("inVolumeSteps", "keydown", function (e) {
    if (e.key === "Enter") {
      e.preventDefault();
      if ($("volumeApplyBtn")) $("volumeApplyBtn").click();
    }
  });
  onEl("inVolumeSteps", "input", function () {
    if (this && this.dataset) this.dataset.userEdited = "1";
  });

  // Tab 2 ZRAM：开关 / 容量 / 算法；开启或变更后由后端立即重建 zram0
  onEl("zramSwitch", "click", function () {
    enqueueMutation(async function () {
      if (!state.status) return;
      var prev = state.status.CFG_ZRAM_ENABLE === "1" ? "1" : "0";
      var next = prev === "1" ? "0" : "1";
      if (next === "1" && state.status.ZRAM_SUPPORTED !== "1") {
        toast("当前内核或设备不支持 ZRAM 接管");
        renderZramControls(state.status);
        return;
      }
      setSwitch("zramSwitch", next === "1");
      state.status.CFG_ZRAM_ENABLE = next;
      renderZramControls(state.status);
      var lzDetected = state.status.ZRAM_LZ4KDS_DETECTED === "1";
      var ok = await applyConfPairs(["ZRAM_ENABLE=" + next], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        successMsg: next === "1"
          ? (lzDetected ? "已检测到独立 lz4kds 内存压缩模块，建议仅在单侧接管，避免开机双重建" : undefined)
          : "ZRAM 已关闭，重启后恢复系统默认"
      });
      if (!ok && state.status) {
        state.status.CFG_ZRAM_ENABLE = prev;
        renderZramControls(state.status);
      }
    });
  });

  function applyZramSize(mb) {
    if (!state.status) return;
    var prev = Math.round(num(state.status.CFG_ZRAM_SIZE_MB, 16384));
    if (mb === prev) {
      toast("ZRAM 容量已是 " + fmtZramSize(mb));
      return;
    }
    var enabled = state.status.CFG_ZRAM_ENABLE === "1";
    var isPreset = [10240, 12288, 16384, 20480, 24576].indexOf(mb) >= 0;
    state.zramCustomOpen = !isPreset;
    state.status.CFG_ZRAM_SIZE_MB = String(mb);
    renderZramControls(state.status);
    enqueueMutation(async function () {
      var ok = await applyConfPairs(["ZRAM_SIZE_MB=" + mb], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        successMsg: enabled ? undefined : ("ZRAM 容量已保存为 " + fmtZramSize(mb) + "，开启后应用")
      });
      if (!ok && state.status) {
        state.status.CFG_ZRAM_SIZE_MB = String(prev);
        renderZramControls(state.status);
      }
    });
  }

  (function bindZramSizeGroup() {
    var group = $("zramSizeGroup");
    if (!group) return;
    group.addEventListener("click", function (e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-zram-mb]") : null;
      if (!btn || !group.contains(btn)) return;
      var v = btn.getAttribute("data-zram-mb");
      if (v === "custom") {
        state.zramCustomOpen = true;
        if (state.status) renderZramControls(state.status);
        var inp = $("inZramSize");
        if (inp) { inp.focus(); inp.select(); }
        return;
      }
      var mb = Number(v);
      if (!isFinite(mb) || mb < 512 || mb > 32768) return;
      applyZramSize(mb);
    });
  })();

  onEl("zramSizeApplyBtn", "click", function () {
    var inp = $("inZramSize");
    if (!inp) return;
    var v = parseInt(inp.value, 10);
    if (!isFinite(v) || v < 512 || v > 32768) {
      toast("ZRAM 容量需为 512–32768 MB 的整数");
      inp.focus();
      return;
    }
    applyZramSize(v);
  });
  onEl("inZramSize", "keydown", function (e) {
    if (e.key === "Enter") {
      e.preventDefault();
      if ($("zramSizeApplyBtn")) $("zramSizeApplyBtn").click();
    }
  });

  function applyZramAlgo(val) {
    val = String(val || "");
    if (!/^[A-Za-z0-9_-]{1,24}$/.test(val)) {
      toast("无效的压缩算法名称");
      return;
    }
    if (!state.status || val === state.status.CFG_ZRAM_ALGO) return;
    var prev = state.status.CFG_ZRAM_ALGO || "zstd";
    var enabled = state.status.CFG_ZRAM_ENABLE === "1";
    state.status.CFG_ZRAM_ALGO = val;
    enqueueMutation(async function () {
      var ok = await applyConfPairs(["ZRAM_ALGO=" + val], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        successMsg: enabled ? undefined : ("压缩算法已保存为 " + val + "，开启后应用")
      });
      if (!ok && state.status) {
        state.status.CFG_ZRAM_ALGO = prev;
        state.zramAlgoSig = "";
        renderZramControls(state.status);
      }
    });
  }

  onEl("zramAlgoTrigger", "click", function () {
    if (!state.status) return;
    var raw = String(state.status.ZRAM_AVAILABLE_ALGOS || "").trim();
    var algos = raw ? raw.split(/\s+/).filter(Boolean) : [];
    var seen = {};
    var list = [];
    // V3.4.0 Wave 2：非 PKR110 外机自适应门控 —— 若本机内核本身不含 lz4kds/lz4kd，置灰不可选并说明原因
    var isPkr110 = isPkr110Device(state.status);
    var builtinOk = isBuiltinLz4kdsAllowed(state.status);
    if (builtinOk) {
      var builtinAlgos = ["lz4kds", "lz4kd"];
      for (var bi = 0; bi < builtinAlgos.length; bi++) {
        seen[builtinAlgos[bi]] = 1;
        list.push(builtinAlgos[bi]);
      }
    }
    for (var i = 0; i < algos.length; i++) {
      if (!algos[i] || seen[algos[i]]) continue;
      seen[algos[i]] = 1;
      list.push(algos[i]);
    }
    var cur = String(state.status.CFG_ZRAM_ALGO || "zstd");
    var active = String(state.status.ZRAM_ALGO_ACTIVE || "");
    var options = [];
    for (var j = 0; j < list.length; j++) {
      var nm = list[j];
      var isSidecar = nm === "lz4kds" || nm === "lz4kd";
      var badgeTxt = nm === active ? "当前"
        : (builtinOk && nm === "lz4kds" ? "内置侧载 · 推荐"
          : (builtinOk && nm === "lz4kd" ? "内置侧载" : ""));
      options.push({
        value: nm,
        label: nm,
        desc: ZRAM_ALGO_DESC[nm] || (isSidecar ? "内置内核侧载算法（需重启生效）" : "本机内核支持算法"),
        badge: badgeTxt
      });
    }
    if (!isPkr110 && !builtinOk) {
      var sidecarCandidates = ["lz4kds", "lz4kd"];
      for (var si = 0; si < sidecarCandidates.length; si++) {
        var sn = sidecarCandidates[si];
        if (!seen[sn]) {
          options.push({
            value: sn,
            label: sn,
            desc: "仅一加 Ace 5 Pro 支持内置驱动侧载",
            badge: "不可用",
            disabled: true
          });
        }
      }
    }
    if (!seen[cur] && cur !== "lz4kds" && cur !== "lz4kd") {
      options.push({
        value: cur,
        label: cur,
        desc: "配置值 · 本机不支持时自动回退",
        badge: cur === active ? "当前" : ""
      });
    }
    if (!options.length) {
      options.push({ value: cur, label: cur, desc: ZRAM_ALGO_DESC[cur] || "" });
    }
    openOptionSheet({
      title: "ZRAM 压缩算法",
      subtitle: builtinOk
        ? "选 lz4kds/lz4kd 自动启用内置侧载（需重启）；选原厂算法即时切换并自动清理侧载"
        : (!isPkr110
          ? "当前机型不支持内置 LZ4KDS 侧载，保留全部原厂内核支持算法正常切换"
          : "来自本机内核支持列表；切换后会立即尝试重建 zram0"),
      options: options,
      current: cur,
      triggerId: "zramAlgoTrigger",
      onSelect: function (v) { applyZramAlgo(v); }
    });
  });

  // V3.0.1 1D：亮屏/解锁自动恢复超频刷新率
  function setDisplayOcPair(key, val) {
    if (!state.status) return;
    enqueueMutation(async function () {
      if (!state.status) return;
      var prev = String(state.status["CFG_" + key] || "");
      state.status["CFG_" + key] = String(val);
      renderDisplayOc(state.status);
      var ok = await applyConfPairs([key + "=" + val], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true
      });
      if (!ok && state.status) {
        state.status["CFG_" + key] = prev;
        renderDisplayOc(state.status);
      }
    });
  }

  onEl("displayOcSwitch", "click", function () {
    if (!state.status) return;
    var next = state.status.CFG_DISPLAY_OC_RESTORE_ENABLE === "1" ? "0" : "1";
    setDisplayOcPair("DISPLAY_OC_RESTORE_ENABLE", next);
  });

  onEl("displayOcTargetTrigger", "click", function () {
    if (!state.status) return;
    var cur = num(state.status.CFG_DISPLAY_OC_TARGET_HZ, 0);
    var supported = parseHzCsv(state.status.DISPLAY_SUPPORTED_HZ);
    var maxHz = num(state.status.DISPLAY_MAX_HZ, 0);
    var options = [{
      value: "0",
      label: "自动最高档",
      desc: maxHz > 120 ? ("使用当前检测到的最高档 " + maxHz + "Hz") : "当前未检测到 >120Hz 档位"
    }];
    var seen = { "0": 1 };
    for (var i = 0; i < supported.length; i++) {
      if (supported[i] <= 0 || seen[String(supported[i])]) continue;
      seen[String(supported[i])] = 1;
      options.push({ value: String(supported[i]), label: supported[i] + " Hz" });
    }
    if (!seen[String(cur)]) {
      options.push({
        value: String(cur),
        label: cur + " Hz",
        desc: supported.length > 0 ? "当前配置值（本机未检测到该档位）" : "当前配置值",
        disabled: supported.length > 0
      });
    }
    openOptionSheet({
      title: "目标刷新率",
      subtitle: "0 = 自动最高档；可选本机已探测到的档位",
      options: options,
      current: cur,
      triggerId: "displayOcTargetTrigger",
      onSelect: function (v) { setDisplayOcPair("DISPLAY_OC_TARGET_HZ", v); }
    });
  });

  onEl("displayOcStepTrigger", "click", function () {
    if (!state.status) return;
    var cur = num(state.status.CFG_DISPLAY_OC_STEP_HZ, 130);
    var supported = parseHzCsv(state.status.DISPLAY_SUPPORTED_HZ);
    var hasTable = supported.length > 0;
    var cand = {};
    cand[120] = 1;
    cand[130] = 1;
    for (var i = 0; i < supported.length; i++) {
      if (supported[i] > 120) cand[supported[i]] = 1;
    }
    if (cur > 0) cand[cur] = 1;
    var keys = Object.keys(cand).map(Number).sort(function (a, b) { return a - b; });
    var options = [{ value: "0", label: "单发目标档（不跳板）" }];
    for (var j = 0; j < keys.length; j++) {
      var hz = keys[j];
      var isSupported = supported.indexOf(hz) >= 0;
      var opt = {
        value: String(hz),
        label: hz + " Hz" + (hz === 130 ? " (推荐)" : ""),
        desc: hz === 130 ? "推荐跳板档" : ""
      };
      if (hasTable && !isSupported) {
        opt.disabled = true;
        opt.desc = "本机当前未检测到该档位";
      }
      options.push(opt);
    }
    openOptionSheet({
      title: "跳板档位",
      subtitle: "先跳到中间档再切目标档；0 = 单发目标档",
      options: options,
      current: cur,
      triggerId: "displayOcStepTrigger",
      onSelect: function (v) { setDisplayOcPair("DISPLAY_OC_STEP_HZ", v); }
    });
  });

  onEl("displayOcTriggerTrigger", "click", function () {
    if (!state.status) return;
    var cur = state.status.CFG_DISPLAY_OC_TRIGGER === "wake" ? "wake" : "unlock";
    openOptionSheet({
      title: "触发时机",
      subtitle: "轻量边缘触发，不轮询",
      options: [
        { value: "unlock", label: "解锁后（推荐）", desc: "keyguard true→false 边沿触发" },
        { value: "wake", label: "亮屏即触发", desc: "screen_state=2 亮屏边沿触发" }
      ],
      current: cur,
      triggerId: "displayOcTriggerTrigger",
      onSelect: function (v) { setDisplayOcPair("DISPLAY_OC_TRIGGER", v); }
    });
  });

  onEl("displayOcKickBtn", "click", async function () {
    if (state.busy) return;
    setBusy(true);
    try {
      var res = await execAsync(sh("display_oc_kick"));
      var kv = parseKV(res.out);
      var code = String(kv.CODE || "");
      var msg = "";
      var cls = "";
      if (kv.RESULT === "ok" && code === "ok") {
        msg = "已发送刷新率重踢：目标 " + (kv.TARGET_HZ || "—") + "Hz（实际 " + (kv.ACTIVE_HZ || "—") + "Hz）";
        cls = "ok";
      } else if (code === "warn:verify_mismatch") {
        msg = "已发送重踢，但实测档位与目标不一致：" + (kv.DETAIL || ("active=" + (kv.ACTIVE_HZ || "—") + " target=" + (kv.TARGET_HZ || "—")));
        cls = "warn";
      } else if (kv.RESULT === "skip" || code.indexOf("skip:") === 0) {
        msg = "已跳过：" + (DISPLAY_OC_SKIP_TEXT[code] || code || "未知原因");
      } else {
        msg = "重踢失败：" + (code || kv.ERR || res.err || "unknown") + (kv.DETAIL ? ("（" + kv.DETAIL + "）") : "");
        cls = "danger";
      }
      toast(msg);
      if ($("displayOcKickResult")) {
        $("displayOcKickResult").textContent = msg;
        $("displayOcKickResult").className = "touch-tip" + (cls ? " " + cls : "");
      }
    } finally {
      setBusy(false);
      await loadStatus(true);
    }
  });

  onEl("displayOcProbeBtn", "click", async function () {
    if (state.busy) return;
    setBusy(true);
    try {
      var res = await execAsync(sh("display_oc_probe"));
      var kv = parseKV(res.out);
      if (kv.RESULT === "ok") toast("档位已刷新");
      else toast(DISPLAY_OC_SKIP_TEXT[kv.CODE] || "当前环境不支持档位探测");
    } finally {
      setBusy(false);
      await loadStatus(true);
    }
  });

  // Tab 2 内核钩子配置开关：写 menghua_ace5pro.conf，由运行中的 menghua_core service 热同步，不直接裸写内核节点
  function enqueueHookToggle(switchId, cfgKey, confKey, extraPairs) {
    return enqueueMutation(async function () {
      if (!state.status || state.status.HOOK_LOADED !== "1") return;
      var prevVal = state.status[cfgKey] === "1" ? "1" : "0";
      var nextVal = prevVal === "1" ? "0" : "1";
      var pairs = [confKey + "=" + nextVal];
      if (extraPairs && extraPairs.length) pairs = pairs.concat(extraPairs);
      setSwitch(switchId, nextVal === "1");
      state.status[cfgKey] = nextVal;
      await applyConfPairs(pairs, {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        onRollback: function () {
          if (state.status) state.status[cfgKey] = prevVal;
          setSwitch(switchId, prevVal === "1");
        }
      });
    });
  }
  onEl("ladderSwitch", "click", function () {
    if (!state.status || state.status.HOOK_LOADED !== "1") return;
    var curOn = state.status.CFG_LADDER_HOOK_ENABLE === "1";
    var curPpsSp = num(state.status.CFG_PPS_SETPOINT, 4550);
    if (curOn && curPpsSp > 4490) {
      openModal(
        "关闭阶梯末档改写",
        "当前 PPS 恒压目标为 " + curPpsSp + "mV（>4490mV）。关闭阶梯钩子将同步将其降至 4480mV 以避开三方 PPS 4500mV 掉压门限，是否继续？",
        function () {
          enqueueMutation(async function () {
            if (!state.status || state.status.HOOK_LOADED !== "1") return;
            var prevVal = state.status.CFG_LADDER_HOOK_ENABLE === "1" ? "1" : "0";
            if (prevVal === "0") return;
            setSwitch("ladderSwitch", false);
            state.status.CFG_LADDER_HOOK_ENABLE = "0";
            var ok = await applyConfPairs(["LADDER_HOOK_ENABLE=0", "PPS_SETPOINT=4480"], {
              quiet: true,
              revertOnFail: true,
              keepDirty: true,
              onRollback: function () {
                if (state.status) state.status.CFG_LADDER_HOOK_ENABLE = prevVal;
                setSwitch("ladderSwitch", prevVal === "1");
              }
            });
            if (ok) {
              if (state.formBaseline) state.formBaseline.PPS_SETPOINT = 4480;
              if (state.status) state.status.CFG_PPS_SETPOINT = "4480";
              if ($("inPpsSetpoint")) $("inPpsSetpoint").value = "4480";
              setDirty(isFormDirty());
            }
          });
        }
      );
      return;
    }
    enqueueHookToggle("ladderSwitch", "CFG_LADDER_HOOK_ENABLE", "LADDER_HOOK_ENABLE");
  });
  onEl("fullHookSwitch", "click", function () {
    enqueueHookToggle("fullHookSwitch", "CFG_FULL_HOOK_ENABLE", "FULL_HOOK_ENABLE");
  });

  onEl("ladderResetBtn", "click", function () {
    if (state.busy) return;
    enqueueMutation(async function () {
      setBusy(true);
      runtime.mutationGen++;
      try {
        var res = await execAsync(sh("set_hook reset 1"));
        var kv = parseKV(res.out);
        if (!isCmdOk(res, kv)) {
          toast(formatCmdError(res, kv, "重置阶梯钩子失败"));
          await loadStatus(true);
          return;
        }
        toast("已清除停写标记，拔插充电器后生效");
        await loadStatus(true);
      } finally { setBusy(false); }
    });
  });

  // Tab 1 服务与安全运维按钮
  onEl("restartSvcBtn", "click", function () {
    if (state.busy) return;
    openModal("重启控制服务", "将停止当前控制器并清理全部强控节点与内核钩子后重新拉起 service.sh（已启动系统将立即重连监听）。是否继续？", function () {
      enqueueMutation(async function () {
        setBusy(true);
        runtime.mutationGen++;
        try {
          var res = await execAsync(sh("restart_service"));
          var kv = parseKV(res.out);
          if (!isCmdOk(res, kv)) {
            toast(formatCmdError(res, kv, "重启控制服务失败"));
            return;
          }
          toast("服务已重启，正在重新接入监听");
          setTimeout(function () { loadStatus(true); }, 1500);
        } finally { setBusy(false); }
      });
    }, { confirmText: "重启控制服务", cancelText: "取消" });
  });

  onEl("stopClearBtn", "click", function () {
    if (state.busy) return;
    openModal("停用控充并释放节点", "将停止所有后台服务、清零全部强控 votable 节点与内核钩子并恢复 mmi=1，立即退回原厂充电策略（不卸载模块）。", function () {
      enqueueMutation(async function () {
        setBusy(true);
        runtime.mutationGen++;
        try {
          var res = await execAsync(sh("stop_and_clear"));
          var kv = parseKV(res.out);
          if (!isCmdOk(res, kv)) {
            toast(formatCmdError(res, kv, "停用控充失败"));
            await loadStatus(true);
            return;
          }
          toast("已停用控充并释放全部强控节点");
          await loadStatus(true);
        } finally { setBusy(false); }
      });
    }, { confirmText: "停用并释放节点", cancelText: "取消", confirmDanger: true });
  });

  onEl("clearNodesBtn", "click", function () {
    if (state.busy) return;
    if (state.status && num(state.status.ZW_PID, 0) > 0) {
      toast("充电中请先停止接管");
      return;
    }
    openModal("仅清强控节点 / MMI", "会清空 FV_MAX/CHG_DISABLE 等强制写入节点并释放控制（仅在非充电接管期可用），确定继续？", function () {
      enqueueMutation(async function () {
        setBusy(true);
        runtime.mutationGen++;
        try {
          var res = await execAsync(sh("clear_forces"));
          var kv = parseKV(res.out);
          toast(isCmdOk(res, kv) ? "已清空强控节点" : formatCmdError(res, kv, "清理失败"));
        } finally {
          setBusy(false);
          await loadStatus(true);
        }
      });
    }, { confirmText: "清空强控节点", cancelText: "取消" });
  });

  onEl("resetConfBtn", "click", function () {
    if (state.busy) return;
    openModal("恢复默认配置", "将把配置重置为默认性能档：UFCS 4560mV / PPS 4550mV / 55W PPS（5A 开关与免 DTBO 内核补丁默认开启）/ 亮屏快充 8A / 温控目标 50.0°C / 解容 2800mV / 触控 360Hz / 媒体音量 30 阶 / ZRAM 关闭；无可用 cvchg.ko（ko_abi=10）内核钩子时自动降级为 PPS 4480mV、PPS 封顶 3A、温控 43.0°C；触控 XML 与音量档位变更需重启生效。不会删除已设置的自定义壁纸，确认重置？", function () {
      enqueueMutation(async function () {
        setBusy(true);
        runtime.mutationGen++;
        try {
          var res = await execAsync(sh("reset_conf"));
          var kv = parseKV(res.out);
          if (!isCmdOk(res, kv)) {
            toast(formatCmdError(res, kv, "恢复默认配置失败"));
            await loadStatus(true);
            return;
          }
          setDirty(false);
          if (kv.VOLUME_REBOOT_REQUIRED === "1") {
            toast("已恢复默认配置；媒体音量 30 阶将在重启后生效");
          } else if (kv.DEFERRED_HIGH_TEMP === "1") {
            toast("已恢复默认配置；当前处于高温退回原厂状态，降温恢复后自动生效");
          } else if (kv.REPLUG_REQUIRED === "1") {
            toast("已恢复默认配置，请物理重新拔插充电器使其生效");
          } else {
            toast("已恢复默认配置");
          }
          await loadStatus(true);
        } finally { setBusy(false); }
      });
    }, { confirmText: "恢复默认配置", cancelText: "取消", confirmDanger: true });
  });

  onEl("inWarnZone", "input", function () {
    var w = Number(String(this.value || "").trim());
    if (isFinite(w) && w >= 4200 && w <= 4580) {
      syncFsRecoverMax(Math.round(w));
    }
  });

  onEl("discardBtn", "click", function () {
    restoreAllFieldsFromBaseline();
    setDirty(false);
    // 开关类改动即时生效，同步回填本地基线后再异步拉取后端真实状态校验
    loadStatus(true);
    toast("已撤销未保存修改（开关类改动已即时生效，不受撤销影响）");
  });

  // Tab 2 增量保存：先做完整前端范围与跨键预校验，再仅提交相对 formBaseline 变更的键
  onEl("saveConfBtn", "click", function () {
    if (!state.status || state.busy) return;
    var base = state.formBaseline || {};
    var vals = {};
    var pairs = [];

    for (var sIdx = 0; sIdx < FORM_FIELDS.length; sIdx++) {
      var f = FORM_FIELDS[sIdx];
      var key = f[0], inputId = f[1], label = f[2], scale = f[3], defVal = f[4], isHv = f[5];
      if (isHv && !state.hvUnlocked) {
        vals[key] = base[key] !== undefined ? base[key] : defVal;
        continue;
      }
      var val = readNumInput(inputId, label, scale, key);
      if (val === null) return;
      vals[key] = val;
      if (base[key] === undefined || val !== base[key]) {
        pairs.push(key + "=" + val);
      }
    }

    // 完整跨键预校验（与 src/rust/config.rs validate_for 一致）
    if (vals.ENGAGE_RESUME_TEMP >= vals.ENGAGE_MAX_TEMP) {
      toast("恢复阈值 RESUME_TEMP 必须小于退回阈值 MAX_TEMP");
      return;
    }
    if (vals.WARN_ZONE >= vals.STOP_ZONE) {
      toast("慢升区 WARN_ZONE (" + vals.WARN_ZONE + "mV) 必须小于停升区 STOP_ZONE (" + vals.STOP_ZONE + "mV)");
      return;
    }
    if (vals.STOP_ZONE >= vals.SETPOINT) {
      toast("停升区 STOP_ZONE (" + vals.STOP_ZONE + "mV) 必须小于目标 SETPOINT (" + vals.SETPOINT + "mV)");
      return;
    }
    if (vals.SETPOINT >= vals.HARD_RED) {
      toast("目标 SETPOINT (" + vals.SETPOINT + "mV) 必须小于硬红线 HARD_RED (" + vals.HARD_RED + "mV)");
      return;
    }
    if (vals.HARD_RED >= vals.FAILSAFE) {
      toast("硬红线 HARD_RED (" + vals.HARD_RED + "mV) 必须小于锁存线 FAILSAFE (" + vals.FAILSAFE + "mV)");
      return;
    }
    if (vals.VOLT_MAX < vals.SETPOINT) {
      toast("急降阈值 VOLT_MAX (" + vals.VOLT_MAX + "mV) 不能小于目标 SETPOINT (" + vals.SETPOINT + "mV)");
      return;
    }
    if (vals.FV_TARGET < vals.SETPOINT) {
      toast("FV 节点上限 FV_TARGET (" + vals.FV_TARGET + "mV) 不能小于目标 SETPOINT (" + vals.SETPOINT + "mV)");
      return;
    }
    if (vals.FAILSAFE_RECOVER_MV > vals.WARN_ZONE) {
      toast("解锁电压 FAILSAFE_RECOVER_MV (" + vals.FAILSAFE_RECOVER_MV + "mV) 不能大于慢升区 WARN_ZONE (" + vals.WARN_ZONE + "mV)");
      return;
    }
    if (vals.NIGHT_CAP_MAX !== undefined && vals.NIGHT_CAP_MAX !== 0 &&
        (vals.NIGHT_CAP_MAX < 1000 || vals.NIGHT_CAP_MAX > 9100)) {
      toast("夜间电流封顶 NIGHT_CAP_MAX 仅允许 0（不限）或 1000–9100 mA");
      return;
    }
    if (state.status.CFG_LADDER_HOOK_ENABLE === "0" && vals.PPS_SETPOINT > 4490) {
      toast("阶梯钩子关闭时 PPS 恒压目标 (" + vals.PPS_SETPOINT + "mV) 不能大于 4490mV");
      return;
    }

    if (pairs.length === 0) {
      setDirty(false);
      toast("没有需要保存的改动");
      return;
    }

    requestConfSave(pairs, function () {
      enqueueMutation(function () { return applyConfPairs(pairs); });
    });
  });

  // V2.4.1 / V3.2.0 一键场景预设弹层：点击快捷行打开 sheet，选预设确认写入
  onEl("presetSheetTrigger", "click", function () {
    if (state.busy) return;
    openPresetSheet();
  });
  onEl("presetSheet", "click", function (e) {
    if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close")) closePresetSheet();
  });
  onEl("presetGrid", "click", function (e) {
    var btn = e.target && e.target.closest ? e.target.closest("[data-preset]") : null;
    if (!btn || !this.contains(btn)) return;
    requestApplyPreset(btn.getAttribute("data-preset"));
  });
  onEl("chargingPresetGrid", "click", function (e) {
    var btn = e.target && e.target.closest ? e.target.closest("[data-preset]") : null;
    if (!btn || !this.contains(btn)) return;
    requestApplyPreset(btn.getAttribute("data-preset"));
  });

  // V2.4.1 / V3.2.0 配置分享码：快捷行打开 sheet，顶部切换导出/导入模式
  onEl("shareSheetTrigger", "click", function () {
    if (state.busy) return;
    openShareSheet("export");
  });
  onEl("shareExportBtn", "click", function () {
    if (state.busy) return;
    openShareSheet("export");
  });
  onEl("shareImportBtn", "click", function () {
    if (state.busy) return;
    openShareSheet("import");
  });
  onEl("shareCopyBtn", "click", function () { copyShareCode(); });
  onEl("shareReadClipboardBtn", "click", readShareFromClipboard);
  onEl("shareParseBtn", "click", parseShareInput);
  onEl("shareConfirmBtn", "click", confirmShareImport);
  onEl("shareCodeInput", "input", invalidateShareParse);
  onEl("shareSheet", "click", function (e) {
    if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close")) closeShareSheet();
  });

  // 高压区解锁开关：关锁时仅还原高压字段回 formBaseline，保留非高压未保存改动
  onEl("unlockHvSwitch", "click", function () {
    if (state.hvUnlocked) {
      state.hvUnlocked = false;
      setSwitch("unlockHvSwitch", false);
      var hvInputs = $("hvFields").querySelectorAll("input");
      for (var i = 0; i < hvInputs.length; i++) hvInputs[i].disabled = true;
      restoreHvFieldsFromBaseline();
      var stillDirty = isFormDirty();
      setDirty(stillDirty);
      renderSubpageSummaries(state.status);
      toast(stillDirty ? "已锁定高压参数并放弃高压改动（其他未保存改动已保留）" : "已锁定高压参数，未保存的高压改动已放弃");
      return;
    }
    openModal("解锁高压保护参数", "修改恒压目标、硬红线电压与过压锁存线直接影响电芯过压保护边界，建议保持默认基线。确认解锁编辑？", function () {
      state.hvUnlocked = true;
      setSwitch("unlockHvSwitch", true);
      var hvInputs = $("hvFields").querySelectorAll("input");
      for (var i = 0; i < hvInputs.length; i++) hvInputs[i].disabled = false;
      renderSubpageSummaries(state.status);
    });
  });

  // Tab 1 CSV 选择、详情分析、导出与删除
  onEl("csvSelect", "change", function () {
    loadCsvData(this.value);
  });
  onEl("csvSelectTrigger", "click", openCsvSheet);
  onEl("csvSelectTrigger", "keydown", function (e) {
    if (e.key === "Enter" || e.key === " ") { e.preventDefault(); openCsvSheet(); }
  });
  onEl("csvSheet", "click", function (e) {
    if (e.target.hasAttribute("data-close")) closeCsvSheet();
  });

  // 电池全部数据（第 20 独立二级页，同时兼容保留旧弹层关闭）
  onEl("healthMoreBtn", "click", function () { openBatteryDetail($("healthMoreBtn")); });
  onEl("healthSheet", "click", function (e) {
    if (e.target.hasAttribute("data-close")) closeHealthSheet();
  });
  onEl("voterSheet", "click", function (e) {
    if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close")) closeVoterSheet();
  });
  onEl("voterRefreshBtn", "click", refreshVoterSheet);
  onEl("voterCopyBtn", "click", copyVoterSnapshot);
  function triggerLimitVoters() {
    var cand = resolveLimitNodeCandidate(state.status);
    if (!cand.ambiguous && cand.node) {
      openVoterSheet(cand.node);
      return;
    }
    openOptionSheet({
      title: "选择要查看的控制节点",
      subtitle: "当前协议无法唯一映射单一限流节点，请手动选择",
      current: "",
      triggerId: "chargeLimitVotersBtn",
      options: cand.candidates.map(function (n) { return { value: n, label: n, desc: "查看该节点实时内核选票" }; }),
      onSelect: function (chosen) { openVoterSheet(chosen); }
    });
  }
  onEl("chargeLimitVotersBtn", "click", function (e) {
    if (e && typeof e.stopPropagation === "function") e.stopPropagation();
    triggerLimitVoters();
  });
  onEl("chargeLimitVotersBtn", "keydown", function (e) {
    if (e && (e.key === "Enter" || e.key === " ")) {
      e.preventDefault();
      e.stopPropagation();
      triggerLimitVoters();
    }
  });

  onEl("csvChartTrigger", "click", openCsvModal);
  onEl("csvChartTrigger", "keydown", function (e) {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      openCsvModal();
    }
  });
  onEl("csvModalClose", "click", closeCsvModal);
  onEl("csvNoteSaveBtn", "click", saveCsvNote);
  onEl("csvModalDelete", "click", function () {
    var fn = state.csvDetail ? state.csvDetail.file : $("csvSelect").value;
    requestDeleteCsv(fn);
  });
  onEl("deleteCsvBtn", "click", function () {
    var sel = $("csvSelect");
    var bn = sel ? sel.value : "";
    if (!bn) { toast("暂无可删除的 CSV 记录"); return; }
    requestDeleteCsv(bn);
  });
  onEl("csvModalBackdrop", "click", function (e) {
    if (e.target === $("csvModalBackdrop")) closeCsvModal();
  });

  var seriesBtns = $("csvSeriesBar").querySelectorAll(".series-chip");
  for (var sbi = 0; sbi < seriesBtns.length; sbi++) {
    seriesBtns[sbi].addEventListener("click", function () {
      var sk = this.getAttribute("data-series");
      if (!sk) return;
      if (state.csvSeries[sk]) {
        var cnt = 0;
        for (var x = 0; x < CSV_SERIES_META.length; x++) {
          if (state.csvSeries[CSV_SERIES_META[x].key]) cnt++;
        }
        if (cnt <= 1) {
          toast("至少保留 1 条曲线");
          return;
        }
      }
      state.csvSeries[sk] = !state.csvSeries[sk];
      syncSeriesChipsUi();
      try { renderCsvDetailChart(); } catch (e2) { runtime.csvDetailPlot = null; }
      updateCsvScrubVisual();
    });
  }

  var dSvg = $("csvDetailSvg");
  function flushScrub() { runtime.scrubPending = false; scrubCsvAtClientX(runtime.scrubX); }
  dSvg.addEventListener("pointerdown", function (e) {
    runtime.csvScrubbing = true;
    if (runtime.csvDetailPlot) runtime.csvDetailPlot.rect = dSvgRect(dSvg);
    try { dSvg.setPointerCapture(e.pointerId); } catch (_err) {}
    runtime.scrubX = e.clientX;
    runtime.scrubPending = false;
    scrubCsvAtClientX(runtime.scrubX);
  });
  dSvg.addEventListener("pointermove", function (e) {
    if (!runtime.csvScrubbing) return;
    runtime.scrubX = e.clientX;
    if (runtime.scrubPending) return;
    runtime.scrubPending = true;
    requestAnimationFrame(flushScrub);
  });
  dSvg.addEventListener("pointerup", function () {
    runtime.csvScrubbing = false;
    if (runtime.scrubPending) flushScrub();
  });
  dSvg.addEventListener("pointercancel", function () { runtime.csvScrubbing = false; runtime.scrubPending = false; });
  onEl("csvDetailReadout", "click", function () {
    if (state.csvScrubIdx !== null) {
      state.csvScrubIdx = null;
      updateCsvScrubVisual();
    }
  });

  document.addEventListener("keydown", function (e) {
    if (e.key === "Escape") {
      // 按 z-index 从顶到底依次关闭：确认弹窗 -> 裁剪弹窗 -> 通用弹层 -> 触控编辑/应用选择 -> 预设/分享/选票/电池/会话弹层 -> CSV 详情 -> 二级页
      if ($("modalBackdrop") && !$("modalBackdrop").hidden) { closeModal(); return; }
      if ($("cropModal") && !$("cropModal").hidden) { closeCropModal(); return; }
      if (isOptionSheetOpen()) { closeOptionSheet(); return; }
      if ($("searchSheet") && !$("searchSheet").hidden) { closeSearchSheet(); return; }
      if ($("pendingSheet") && !$("pendingSheet").hidden) { closePendingSheet(); return; }
      if ($("homeEditSheet") && !$("homeEditSheet").hidden) { closeHomeEditSheet(); return; }
      if ($("ruleEditSheet") && !$("ruleEditSheet").hidden) { closeRuleEdit(); return; }
      if ($("appPickerSheet") && !$("appPickerSheet").hidden) { closeAppPicker(); return; }
      if ($("presetSheet") && !$("presetSheet").hidden) { closePresetSheet(); return; }
      if ($("shareSheet") && !$("shareSheet").hidden) { closeShareSheet(); return; }
      if ($("voterSheet") && !$("voterSheet").hidden) { closeVoterSheet(); return; }
      if ($("healthSheet") && !$("healthSheet").hidden) { closeHealthSheet(); return; }
      if ($("csvSheet") && !$("csvSheet").hidden) { closeCsvSheet(); return; }
      if ($("csvModalBackdrop") && !$("csvModalBackdrop").hidden) { closeCsvModal(); return; }
      if (isSubpageOpen()) requestSubpageBack();
    }
  });

  onEl("exportCsvBtn", "click", async function () {
    if (state.busy) return;
    var sel = $("csvSelect");
    var bn = sel ? sel.value : "";
    if (!bn) { toast("暂无可导出的 CSV"); return; }
    if (!isValidCsvName(bn)) { toast("无效的记录文件名"); return; }
    setBusy(true);
    try {
      var res = await execAsync(shArgs(["export", "csv", bn]));
      var kv = parseKV(res.out);
      toast(isCmdOk(res, kv) ? ("已导出: " + kv.PATH) : formatCmdError(res, kv, "导出失败"));
    } finally { setBusy(false); }
  });

  // Tab 3 诊断与日志事件
  onEl("reloadNodesBtn", "click", async function () {
    if (await loadNodes()) toast("节点已刷新");
  });

  onEl("reloadLogBtn", "click", async function () {
    if (await loadLogs()) toast("日志已刷新");
  });

  onEl("exportLogBtn", "click", async function () {
    if (state.busy) return;
    setBusy(true);
    try {
      var res2 = await execAsync(sh("export log"));
      var kv2 = parseKV(res2.out);
      toast(isCmdOk(res2, kv2) ? ("已导出: " + kv2.PATH) : formatCmdError(res2, kv2, "导出失败"));
    } finally { setBusy(false); }
  });

  onEl("exportSnapshotBtn", "click", async function () {
    if (state.busy) return;
    setBusy(true);
    try {
      var res3 = await execAsync(sh("snapshot"));
      var kv3 = parseKV(res3.out);
      toast(isCmdOk(res3, kv3) ? ("已导出诊断快照: " + kv3.PATH) : formatCmdError(res3, kv3, "导出快照失败"));
    } finally { setBusy(false); }
  });

  // V2.4.2 一键脱敏诊断包 & 原生系统分享直传 & V3.2.0 冲突模块一键体检
  onEl("exportDiagBundleBtn", "click", function () { exportDiagBundle(); });
  onEl("shareDiagBundleBtn", "click", function () { shareLastDiagBundle(); });
  onEl("conflictScanBtn", "click", function () { runConflictScan(true); });

  var fBtns = $("logFilters").querySelectorAll(".chip-btn");
  for (var fi = 0; fi < fBtns.length; fi++) {
    fBtns[fi].addEventListener("click", function () {
      for (var x = 0; x < fBtns.length; x++) fBtns[x].classList.remove("active");
      this.classList.add("active");
      state.logFilter = this.getAttribute("data-filter");
      renderLogs();
    });
  }

  // 确认弹窗事件（防抖单次执行 + 仅由 confirm 处理器调用一次 closeModal）
  onEl("modalCancel", "click", closeModal);
  onEl("modalBackdrop", "click", function (e) {
    if (e.target === $("modalBackdrop")) closeModal();
  });
  onEl("modalConfirm", "click", function () {
    if (runtime.modalBusy) return;
    runtime.modalBusy = true;
    var cb = runtime.modalCallback;
    closeModal({ immediate: true });
    if (cb) {
      try { cb(); } catch (e) { console.error(e); }
    }
    setTimeout(function () { runtime.modalBusy = false; }, 200);
  });

  // 日志区支持自动换行切换与一键复制，关于页版本号点击一键复制
  onEl("logWrapBtn", "click", function () {
    var pre = $("logPre");
    if (!pre) return;
    var wrapped = pre.classList.toggle("is-wrapped");
    this.classList.toggle("active", wrapped);
    this.textContent = wrapped ? "取消换行" : "自动换行";
  });
  onEl("copyLogBtn", "click", function () {
    var txt = state.rawLogs || ($("logPre") ? $("logPre").textContent : "");
    if (!txt || txt === "加载中…") { toast("暂无可复制的日志"); return; }
    copyAboutText(txt, "运行日志");
  });
  onEl("aboutVersion", "click", function () {
    var v = String(this.textContent || "").trim();
    if (v && v !== "—") copyAboutText(v, "版本号");
  });

  // UI-1 / V3.4.0 5A：单一主因条全码点击跳转（同时兼容策略 key 与限流 code）
  onEl("chargeLimitBar", "click", function (e) {
    var pKey = this.getAttribute("data-primary-key") || "";
    var code = pKey || String((state.status && state.status.LIMIT_CODE) || "");
    if (!code || code === "unplugged") return;
    if (e && typeof e.stopPropagation === "function") e.stopPropagation();
    if (code === "bright_fcc" || code === "screen_on") {
      jumpToCard("charging", "charging:thermal", "brightCapCard");
    } else if (/pd_boost/i.test(code)) {
      jumpToCard("charging", "charging:proto", "pdBoostCard");
    } else if (code === "dtbo_3a" || code === "proto") {
      jumpToCard("charging", "charging:proto", "protoCard");
    } else if (/thermal|temp|tfg|cool/i.test(code)) {
      jumpToCard("charging", "charging:thermal", "thermalTargetCard");
    } else if (code === "app_bypass" || code === "app_charge" || code === "app") {
      jumpToCard("charging", "charging:app", "appChargeCard");
    } else if (/limit|bypass|plc|suspend|temp_full/i.test(code)) {
      jumpToCard("charging", "charging:limit", "chargeLimitCard");
    } else if (/night/i.test(code)) {
      jumpToCard("charging", "charging:night", "nightModeCard");
    } else if (/failsafe|volt|cv|drop|hard_red|emerg|ko_fallback/i.test(code)) {
      jumpToCard("diag", "diag:hooks", "diagHookCard");
    } else {
      jumpToCard("charging", "charging:proto", "protoCard");
    }
  });
  onEl("chargeLimitBar", "keydown", function (e) {
    if (e.key !== "Enter" && e.key !== " ") return;
    var pKey = this.getAttribute("data-primary-key") || "";
    var code = pKey || (state.status && state.status.LIMIT_CODE);
    if (code && code !== "unplugged") {
      e.preventDefault();
      this.click();
    }
  });

  // UI-2：OTA 自检卡片操作
  onEl("otaToolBtn", "click", openDtboToolbox);
  onEl("otaAckBtn", "click", ackOta);

  /* ================= V3.1.0 2E-2：电源策略 WebUI 一体化 ================= */

  // 2E 协议互斥运行态预设（仅本次生效，拔线自动还原）
  onEl("protoPresetTrigger", "click", function () {
    if (!state.status) return;
    var cur = String(state.status.PROTO_PRESET_ACTIVE || "auto");
    openOptionSheet({
      title: "本次协议互斥预设",
      subtitle: "仅本次生效 · 拔线 4s 自动还原 · 不写入配置",
      current: cur,
      triggerId: "protoPresetTrigger",
      options: [
        { value: "auto", label: "自动", desc: "按已启用协议正常协商" },
        { value: "ufcs", label: "仅 UFCS", desc: "本次仅允许 UFCS 握手" },
        { value: "pps", label: "仅 PPS", desc: "本次仅允许 PPS 握手" },
        { value: "svooc", label: "仅 SuperVOOC", desc: "本次仅允许 SuperVOOC 握手" }
      ],
      onSelect: function (v) {
        enqueueMutation(async function () {
          if (["auto", "ufcs", "pps", "svooc"].indexOf(v) < 0) { toast("无效的协议预设"); return; }
          var res = await execAsync(shArgs(["proto_preset", "set", v]));
          var kv = parseKV(res.out);
          if (!isCmdOk(res, kv)) { toast(formatCmdError(res, kv, "设置协议预设失败")); return; }
          if (kv.DEFERRED_HIGH_TEMP === "1") toast("已记录；高温退回原厂期间暂不同步硬件节点");
          else if (kv.ONLINE === "1") toast("已生效，请重新插拔充电线触发新协议握手");
          else toast("已记录，插入充电线后生效；拔线 4s 自动还原");
          loadStatus(true);
        });
      }
    });
  });

  // 2B 自定义停充
  onEl("chargeLimitSwitch", "click", function () {
    enqueueMutation(async function () {
      if (!state.status) return;
      var prev = state.status.CFG_CHARGE_LIMIT_ENABLE === "1" ? "1" : "0";
      var next = prev === "1" ? "0" : "1";
      setSwitch("chargeLimitSwitch", next === "1");
      state.status.CFG_CHARGE_LIMIT_ENABLE = next;
      await applyConfPairs(["CHARGE_LIMIT_ENABLE=" + next], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        onRollback: function () {
          if (state.status) state.status.CFG_CHARGE_LIMIT_ENABLE = prev;
          setSwitch("chargeLimitSwitch", prev === "1");
        }
      });
    });
  });
  onEl("chargeLimitModeTrigger", "click", function () {
    if (!state.status) return;
    var cur = state.status.CFG_CHARGE_LIMIT_MODE === "suspend" ? "suspend" : "plc_or_suspend";
    openOptionSheet({
      title: "停充模式",
      subtitle: "到达阈值后的处理方式",
      current: cur,
      triggerId: "chargeLimitModeTrigger",
      options: [
        { value: "plc_or_suspend", label: "优先 PLC 旁路", desc: "系统旁路供电可用时让渡，否则安全停充" },
        { value: "suspend", label: "直接安全停充", desc: "写入 mmi_charging_enable=0" }
      ],
      onSelect: function (v) {
        enqueueMutation(async function () {
          if (!state.status) return;
          var prev = state.status.CFG_CHARGE_LIMIT_MODE === "suspend" ? "suspend" : "plc_or_suspend";
          state.status.CFG_CHARGE_LIMIT_MODE = v;
          await applyConfPairs(["CHARGE_LIMIT_MODE=" + v], {
            quiet: true,
            revertOnFail: true,
            keepDirty: true,
            onRollback: function () { if (state.status) state.status.CFG_CHARGE_LIMIT_MODE = prev; }
          });
        });
      }
    });
  });
  onEl("tempFullBtn", "click", function () {
    enqueueMutation(async function () {
      if (!state.status) return;
      var cur = state.status.TEMP_FULL_ONCE_ACTIVE === "1";
      var res = await execAsync(sh("charge_limit_temp_full " + (cur ? "0" : "1")));
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) { toast(formatCmdError(res, kv, "切换临时充满失败")); return; }
      toast(cur ? "已取消本次临时充满" : "本次临时充满已开启，拔线自动还原");
      loadStatus(true);
    });
  });

  // 2C 分时段 / 夜间慢充
  onEl("nightModeSwitch", "click", function () {
    enqueueMutation(async function () {
      if (!state.status) return;
      var prev = state.status.CFG_NIGHT_MODE_ENABLE === "1" ? "1" : "0";
      var next = prev === "1" ? "0" : "1";
      setSwitch("nightModeSwitch", next === "1");
      state.status.CFG_NIGHT_MODE_ENABLE = next;
      await applyConfPairs(["NIGHT_MODE_ENABLE=" + next], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        onRollback: function () {
          if (state.status) state.status.CFG_NIGHT_MODE_ENABLE = prev;
          setSwitch("nightModeSwitch", prev === "1");
        }
      });
    });
  });
  function bindNightTime(inputId, confKey) {
    onEl(inputId, "keydown", function (ev) {
      if (ev && ev.key === "Enter") {
        ev.preventDefault();
        this.blur();
      }
    });
    onEl(inputId, "input", function () {
      setFieldError(this, "");
    });
    onEl(inputId, "change", function () {
      if (!state.status) return;
      var sEl = $("inNightStart");
      var eEl = $("inNightEnd");
      var s = normalizeHmInput(sEl ? sEl.value : "");
      var e = normalizeHmInput(eEl ? eEl.value : "");
      var vr = validateNightWindow(s, e);
      if (!vr.ok) {
        setFieldError(this, vr.error);
        toast(vr.error);
        this.value = confKey === "NIGHT_START_HM"
          ? (state.status.CFG_NIGHT_START_HM || "23:00")
          : (state.status.CFG_NIGHT_END_HM || "07:00");
        return;
      }
      setFieldError(sEl, "");
      setFieldError(eEl, "");
      var val = confKey === "NIGHT_START_HM" ? s : e;
      this.value = val;
      enqueueMutation(async function () {
        await applyConfPairs([confKey + "=" + val], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          onRollback: function () { loadStatus(true); }
        });
      });
    });
  }
  bindNightTime("inNightStart", "NIGHT_START_HM");
  bindNightTime("inNightEnd", "NIGHT_END_HM");

  // 2D 前台应用联动充电策略
  onEl("appChargeSwitch", "click", function () {
    enqueueMutation(async function () {
      if (!state.status) return;
      var prev = state.status.CFG_APP_CHARGE_ENABLE === "1" ? "1" : "0";
      var next = prev === "1" ? "0" : "1";
      setSwitch("appChargeSwitch", next === "1");
      state.status.CFG_APP_CHARGE_ENABLE = next;
      await applyConfPairs(["APP_CHARGE_ENABLE=" + next], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        onRollback: function () {
          if (state.status) state.status.CFG_APP_CHARGE_ENABLE = prev;
          setSwitch("appChargeSwitch", prev === "1");
        }
      });
    });
  });
  onEl("appChargeRulePickBtn", "click", function () {
    openAppPicker("inAppChargeRulePkg");
  });
  onEl("appChargeProfileTrigger", "click", function () {
    var cur = state.appChargeProfile || "gentle";
    openOptionSheet({
      title: "前台应用充电档位",
      subtitle: "命中后仅在前台且亮屏时生效",
      current: cur,
      triggerId: "appChargeProfileTrigger",
      options: [
        { value: "default", label: "原样", desc: "不改动充电策略" },
        { value: "gentle", label: "温和控温", desc: "降低温控目标" },
        { value: "cap", label: "亮屏限流", desc: "限制充电电流上限" },
        { value: "bypass", label: "优先旁路", desc: "电量达标时优先旁路供电" }
      ],
      onSelect: function (v) {
        state.appChargeProfile = v;
        if ($("appChargeProfileValue")) $("appChargeProfileValue").textContent = appChargeProfileLabel(v);
      }
    });
  });
  onEl("appChargeRuleAddBtn", "click", function () {
    enqueueMutation(async function () {
      var inp = $("inAppChargeRulePkg");
      var pkg = inp ? String(inp.value || "").trim() : "";
      if (!/^[A-Za-z0-9_.]{1,128}$/.test(pkg)) { toast("请输入合法包名（字母/数字/_/.)"); return; }
      var prof = state.appChargeProfile || "gentle";
      var res = await execAsync(shArgs(["app_charge_rules", "add", pkg, prof]));
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) { toast(formatCmdError(res, kv, "保存规则失败")); return; }
      toast("规则已保存：" + pkg + " · " + appChargeProfileLabel(prof));
      if (inp) inp.value = "";
      loadAppChargeRules().catch(function () {});
      loadStatus(true);
    });
  });
  onEl("appChargeRuleClearBtn", "click", function () {
    openModal("清空应用规则", "将删除全部前台应用充电规则，确定继续？", function () {
      enqueueMutation(async function () {
        var res = await execAsync(sh("app_charge_rules clear"));
        var kv = parseKV(res.out);
        if (!isCmdOk(res, kv)) { toast(formatCmdError(res, kv, "清空规则失败")); return; }
        toast("已清空应用规则");
        loadAppChargeRules().catch(function () {});
        loadStatus(true);
      });
    });
  });
  onEl("appChargeRulesList", "click", function (e) {
    var btn = e.target && e.target.closest ? e.target.closest("[data-del-pkg]") : null;
    if (!btn) return;
    var pkg = btn.getAttribute("data-del-pkg");
    if (!pkg) return;
    if (!/^[A-Za-z0-9_.]{1,128}$/.test(pkg)) { toast("包名格式无效"); return; }
    enqueueMutation(async function () {
      var res = await execAsync(shArgs(["app_charge_rules", "del", pkg]));
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) { toast(formatCmdError(res, kv, "删除规则失败")); return; }
      toast("已删除规则：" + pkg);
      loadAppChargeRules().catch(function () {});
      loadStatus(true);
    });
  });

  // 外部独立 lz4kds 冲突时一键关闭工具箱 ZRAM 接管
  onEl("zramDisableToolBtn", "click", function () {
    enqueueMutation(async function () {
      await applyConfPairs(["ZRAM_ENABLE=0"], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        successMsg: "已关闭本模块 ZRAM 接管"
      });
      loadStatus(true);
    });
  });

  // 2A adv_info 按需刷新
  onEl("advRefreshBtn", "click", function () {
    loadAdvInfo(true).catch(function () {});
  });
}

document.addEventListener("pointerdown", function once() {
  document.removeEventListener("pointerdown", once);
  tryFullscreen();
}, { passive: true });

// 跨模块回调接线：hooks 供 tuning/diag/subpages/personalize 触发状态刷新与联动
function syncCapabilityTierCard() {
  try { renderCapabilityTierCard(state.statusFailed ? null : state.status); } catch (e) {}
}

hooks.loadStatus = loadStatus;
hooks.loadDiag = loadDiag;
hooks.refreshPending = refreshPendingBadge;
hooks.applyHomeLayout = applyHomeLayout;
hooks.renderBatteryDetail = renderBatteryDetail;
hooks.syncSubpageFav = syncSubpageFavButton;
hooks.recordRecentChange = recordRecentChange;
hooks.openPresetSheet = openPresetSheet;
hooks.openBatteryDetail = openBatteryDetail;
hooks.requestSubpageBack = requestSubpageBack;
window.addEventListener("mht:home-warn-change", function () {
  if (state.status) renderStatus(state.status, { cached: true });
  refreshPendingBadge(state.status || {});
});
hooks.discardDrafts = function () {
  restoreAllFieldsFromBaseline();
  setDirty(false);
  syncFormDraftHints();
  renderPresets(state.status || null);
  renderSubpageSummaries(state.status || null);
};
hooks.onSubpageOpen = function (key) {
  if (key === "overview:battery_detail") {
    renderBatteryDetail(state.statusFailed ? {} : (state.status || {}));
  } else if (key === "diag:adv") {
    loadAdvInfo(false).catch(function () {});
  } else if (key === "diag:hooks") {
    loadNodes().catch(function () {});
    refreshOwnership();
    refreshRuntimeStats();
  } else if (key === "diag:conflicts") {
    runConflictScan(false).catch(function () {});
  } else if (key === "diag:logs") {
    loadLogs().catch(function () {});
    refreshConfTxn();
  } else if (key === "settings:update") {
    runPreflightAudit();
    refreshCompatDiff();
    syncCapabilityTierCard();
  } else if (key === "features:app_workbench") {
    refreshAppWorkbench().catch(function () {});
  } else if (key === "settings:shell") {
    refreshShellApkProbe();
  }
};
hooks.refreshConfTxn = refreshConfTxn;
hooks.jumpToCard = jumpToCard;

// 桌面长按快捷方式 / 拔线快充小战报通知 / 桌面 2×2 小组件点击直达深层路由
window.__menghuaNavigateTarget = function (target) {
  try {
    if (target === "battery_detail") {
      if (isSubpageOpen()) exitSubpageQuiet();
      if (state.tab !== "overview") {
        switchTab("overview");
        afterSlide(function () { openBatteryDetail($("socRing")); });
      } else {
        openBatteryDetail($("socRing"));
      }
    } else if (target === "diag_sessions") {
      jumpToCard("diag", null, "csvSessionsCard");
      if (!state.csvLoaded) triggerLoadDiag(true);
    }
  } catch (e) {}
};
setDiagActivate(function () {
  if (state.tab !== "diag") return;
  if (state.csvLoaded) {
    try { renderCsvChart(state.csvPoints || []); } catch (e) {}
    loadNodes();
    loadLogs();
  } else {
    triggerLoadDiag(true);
  }
});

initUiStyle();
initTheme();
initAccent();
initSubcardStyle();
initFontScale();
initDensity();
initInteractionGestures();
initWallpaper();
initTabs();
initSubpages();
initPersonalize();
bindBatteryDetail();
bindCsvCompare();
bindCsvFilterBar();
bindStorage();
bindGovernance({ jumpToCard: jumpToCard });
bindAppWorkbench();
bindBundlePreview();
bindGlobalSearch();
bindEvents();
bindSwipe();
bindEdgeBackSwipe();
bindBackTop();
bindBottomSafePadWatchers();
bindAboutLinks();
bindUpdate();
bindCardJumps();
bindLayerBack({
  healthSheet: closeHealthSheet,
  voterSheet: closeVoterSheet,
  searchSheet: closeSearchSheet,
  pendingSheet: closePendingSheet,
  homeEditSheet: closeHomeEditSheet,
  csvSheet: closeCsvSheet,
  csvModal: closeCsvModal,
  csvCompareSheet: closeCompareSheet,
  csvCompareModal: closeCompareModal,
  confDiffSheet: closeConfDiffSheet,
  appWorkbenchSheet: closeWorkbenchSheet,
  modal: closeModal,
  appPicker: closeAppPicker,
  ruleEdit: closeRuleEdit,
  shareSheet: closeShareSheet,
  presetSheet: closePresetSheet,
  optionSheet: closeOptionSheet,
  cropModal: closeCropModal,
  subpage: closeSubpageDom
});
bindWizard();
bindShellIntegration();
// overview.renderStatus 末尾固定调用 __menghuaShellSync：链式挂上能力台账零 su 重绘
var prevShellSyncHook = window.__menghuaShellSync;
window.__menghuaShellSync = function () {
  try {
    if (typeof prevShellSyncHook === "function") prevShellSyncHook();
  } catch (e) {}
  syncCapabilityTierCard();
};
syncUiPrefsFromModule().then(function (migrated) {
  if (migrated) applyHomeLayout(state.status || {});
}).catch(function () {});
loadStatus(true).catch(function () {});
setTimeout(function () { refreshShellApkProbe(); }, 600);
maybeStartWizard();
loadAppNames()
  .then(function () {
    return refreshAppWorkbench();
  })
  .catch(function () {
    renderAppWorkbench();
  });

setInterval(function () {
  if (!document.hidden) loadStatus(false);
}, POLL_MS);
