/* 梦华 Ace 5 Pro 工具箱 WebUI —— main 模块（由 webroot-src 构建为 webroot/app.js） */
import { CSV_SERIES_META, DISPLAY_OC_SKIP_TEXT, FORM_FIELDS, POLL_MS, ZRAM_ALGO_DESC, parseHzCsv } from "./constants.js";
import { $, enqueueMutation, execAsync, formatCmdError, isCmdOk, isValidCsvName, num, onEl, openExternal, parseKV, sh } from "./bridge.js";
import { hooks, runtime, setBusy, state } from "./state.js";
import { afterSlide, bindBackTop, bindLayerBack, bindSwipe, closeModal, closeOptionSheet, dSvgRect, initAccent, initTheme, initUiStyle, isOptionSheetOpen, openModal, openOptionSheet, setDiagActivate, setSwitch, switchTab, toast, tryFullscreen } from "./ui-core.js";
import { applyConfPairs, closeShareSheet, confirmShareImport, copyShareCode, fmtZramSize, invalidateShareParse, isFormDirty, loadAppChargeRules, openShareSheet, parseShareInput, readNumInput, readShareFromClipboard, renderBrightCap, renderDisplayOc, renderPresets, renderVolumeControls, renderZramControls, requestApplyPreset, restoreAllFieldsFromBaseline, restoreHvFieldsFromBaseline, setDirty, syncFsRecoverMax } from "./tuning.js";
import { RULE_EDIT, closeAppPicker, closeRuleEdit, doAppSearch, loadAppNames, loadTouchRules, openAppPicker, renderTouchAuto, renderTouchRate } from "./touch.js";
import { closeCsvModal, closeCsvSheet, loadCsvData, openCsvModal, openCsvSheet, renderCsvChart, renderCsvDetailChart, requestDeleteCsv, scrubCsvAtClientX, syncSeriesChipsUi, updateCsvScrubVisual } from "./sessions.js";
import { ackOta, closeHealthSheet, loadStatus, openDtboToolbox, openHealthSheet, renderStatus } from "./overview.js";
import { bindUpdate, bindWizard, exportDiagBundle, loadAdvInfo, loadDiag, loadLogs, loadNodes, maybeStartWizard, renderLogs, triggerLoadDiag } from "./diag.js";
import { bindShellIntegration } from "./shell.js";
import { appChargeProfileLabel, validateNightWindow } from "./strategy.js";

function bindAboutLinks() {
  var pairs = [
    ["openGithubBtn", "GitHub"],
    ["openCoolapkBtn", "酷安"]
  ];
  for (var i = 0; i < pairs.length; i++) {
    (function (id, label) {
      onEl(id, "click", function () {
        var scheme = this.getAttribute("data-scheme");
        var fallback = this.getAttribute("data-fallback");
        if (!scheme || !fallback) return;
        openExternal(scheme, fallback, label);
      });
    })(pairs[i][0], pairs[i][1]);
  }
}

// 状态页卡片 → 对应详情设置卡片：切页并把目标卡片滚到屏幕垂直居中
function jumpToCard(tab, cardId) {
  var scrollToCard = function () {
    var panel = $("tab-" + tab);
    var card = $(cardId);
    if (!panel || !card) return;
    // 目标卡片若被收纳在折叠的 <details> 内，先展开再滚动
    var anc = card.parentElement;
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
    switchTab(tab);
    afterSlide(scrollToCard);
  } else {
    scrollToCard();
  }
}

function bindCardJumps() {
  var tileJumps = {
    stCharge: ["tuning", "protoCard"],
    stTouch: ["tuning", "touchCard"],
    stVolume: ["tuning", "volumeCard"],
    stZram: ["tuning", "zramCard"],
    stService: ["diag", "diagHookCard"]
  };
  Object.keys(tileJumps).forEach(function (id) {
    var el = $(id);
    if (!el) return;
    el.classList.add("is-tappable");
    el.setAttribute("role", "button");
    el.setAttribute("tabindex", "0");
    el.addEventListener("click", function () {
      jumpToCard(tileJumps[id][0], tileJumps[id][1]);
    });
    el.addEventListener("keydown", function (e) {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        jumpToCard(tileJumps[id][0], tileJumps[id][1]);
      }
    });
  });

  var cardJumps = [
    ["chargeCard", "tuning", "protoCard"],
    ["thermalCard", "tuning", "thermalTargetCard"],
    ["cutoffItem", "tuning", "jierongCard"]
  ];
  cardJumps.forEach(function (item) {
    var el = $(item[0]);
    if (!el) return;
    el.classList.add("is-tappable");
    el.addEventListener("click", function () {
      jumpToCard(item[1], item[2]);
    });
  });
}

function bindEvents() {
  // Tab 2 表单输入级事件委托：实时与 formBaseline 比对更新 dirty 状态
  (function bindDirtyDelegation() {
    var panel = $("tab-tuning");
    if (!panel) return;
    function syncDirty() { setDirty(isFormDirty()); renderPresets(state.status || null); }
    panel.addEventListener("input", syncDirty, true);
    panel.addEventListener("change", syncDirty, true);
  })();

  // 底部导航
  var navs = document.querySelectorAll(".nav-item");
  for (var i = 0; i < navs.length; i++) {
    navs[i].addEventListener("click", function () {
      switchTab(this.getAttribute("data-tab"));
    });
  }

  onEl("refreshBtn", "click", function () {
    if (state.busy) return;
    loadStatus(true);
    if (state.tab === "diag") loadDiag(true);
    toast("已刷新");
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
      if (!state.status || state.status.KO_FALLBACK === "1") return;
      var prevVal = state.status.CFG_PPS_5A_ENABLE === "0" ? "0" : "1";
      var next = prevVal === "1" ? "0" : "1";
      setSwitch("pps5aSwitch", next === "1");
      state.status.CFG_PPS_5A_ENABLE = next;
      await applyConfPairs(["PPS_5A_ENABLE=" + next], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        onRollback: function () {
          if (state.status) state.status.CFG_PPS_5A_ENABLE = prevVal;
          setSwitch("pps5aSwitch", prevVal === "1");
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
      await applyConfPairs(["SHUTDOWN_ENABLE=" + next, "GAUGE_SHUTDOWN_VOLTAGE=2800", "GAUGE_TERM_VOLTAGE=2800"], {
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

  onEl("shutdownTermSwitch", "click", function () {
    enqueueMutation(async function () {
      if (!state.status) return;
      var prevVal = state.status.CFG_SHUTDOWN_TERM_ENABLE === "1" ? "1" : "0";
      var next = prevVal === "1" ? "0" : "1";
      setSwitch("shutdownTermSwitch", next === "1");
      state.status.CFG_SHUTDOWN_TERM_ENABLE = next;
      var ok = await applyConfPairs(["SHUTDOWN_TERM_ENABLE=" + next], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        onRollback: function () {
          if (state.status) state.status.CFG_SHUTDOWN_TERM_ENABLE = prevVal;
          setSwitch("shutdownTermSwitch", prevVal === "1");
        }
      });
      if (ok) toast(next === "1" ? "已开启高级：同时修改电量计截止电压" : "已关闭：电量计截止电压释放回原厂");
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
      var ok = await applyConfPairs(["LOW_BATT_HOLD_ENABLE=" + next], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        onRollback: function () {
          if (state.status) state.status.CFG_LOW_BATT_HOLD_ENABLE = prevVal;
          setSwitch("lowBattSwitch", prevVal === "1");
        }
      });
      if (ok) toast(next === "1" ? (mode === "native" ? "已开启防超级省电（原生策略）" : "已开启防超级省电（电量伪装）") : "已关闭防超级省电");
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
        renderStatus(state.status);
        var ok = await applyConfPairs(["LOW_BATT_HOLD_MODE=" + mode], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          onRollback: function () {
            if (state.status) state.status.CFG_LOW_BATT_HOLD_MODE = prev;
            renderStatus(state.status);
          }
        });
        if (ok) toast(mode === "native" ? "已切换为原生策略" : "已切换为电量伪装");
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
    renderTouchRate(rate, state.status.TOUCH_AVAILABLE === "1", state.status.CFG_TOUCH_ENABLE === "1");
    enqueueMutation(async function () {
      await applyConfPairs(["TOUCH_RATE=" + rate], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        successMsg: "触控采样率已设置为 " + rate + "Hz",
        onRollback: function () {
          if (state.status) state.status.CFG_TOUCH_RATE = String(prevRate);
          renderTouchRate(prevRate, state.status.TOUCH_AVAILABLE === "1", state.status.CFG_TOUCH_ENABLE === "1");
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
      await applyConfPairs(pairs, {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        successMsg: next === "1"
          ? (state.status.TOUCH_AVAILABLE === "1"
              ? "触控优化已开启；采样率立即生效，XML 触控参数需重启后生效"
              : "触控优化已开启；未检测到 touchHidlTest，仅 XML 触控参数会在重启后尝试挂载")
          : "触控优化已关闭；已恢复原厂 120Hz，XML 挂载将在下次开机时跳过",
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

  onEl("touchRuleFgBtn", "click", openAppPicker);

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
      var res = await execAsync(sh("touch_rules add '" + pkg + "' " + rate));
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
      var res = await execAsync(sh("touch_rules add '" + pkg + "' " + rate));
      var kv = parseKV(res.out);
      if (isCmdOk(res, kv)) {
        toast("已添加 " + pkg + " → " + rate + "Hz");
        if (inp) inp.value = "";
        await loadTouchRules();
      } else {
        toast("添加失败");
      }
    });
  });

  $("touchRulesList") && $("touchRulesList").addEventListener("click", function (e) {
    var btn = e.target && e.target.closest ? e.target.closest("[data-rule-del]") : null;
    if (!btn) return;
    var pkg = btn.getAttribute("data-rule-del");
    enqueueMutation(async function () {
      await execAsync(sh("touch_rules del '" + pkg + "'"));
      toast("已删除 " + pkg);
      await loadTouchRules();
    });
  });

  onEl("touchRuleClearBtn", "click", function () {
    enqueueMutation(async function () {
      await execAsync(sh("touch_rules clear"));
      toast("规则已清空");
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
      if (!isFinite(mb) || mb < 256 || mb > 32768) return;
      applyZramSize(mb);
    });
  })();

  onEl("zramSizeApplyBtn", "click", function () {
    var inp = $("inZramSize");
    if (!inp) return;
    var v = parseInt(inp.value, 10);
    if (!isFinite(v) || v < 256 || v > 32768) {
      toast("ZRAM 容量需为 256–32768 MB 的整数");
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
    for (var i = 0; i < algos.length; i++) {
      if (!algos[i] || seen[algos[i]]) continue;
      seen[algos[i]] = 1;
      list.push(algos[i]);
    }
    var cur = String(state.status.CFG_ZRAM_ALGO || "zstd");
    var active = String(state.status.ZRAM_ALGO_ACTIVE || "");
    var options = [];
    for (var j = 0; j < list.length; j++) {
      options.push({
        value: list[j],
        label: list[j],
        desc: ZRAM_ALGO_DESC[list[j]] || "",
        badge: list[j] === active ? "当前" : ""
      });
    }
    if (!seen[cur]) {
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
      subtitle: "来自本机内核支持列表；切换后会立即尝试重建 zram0",
      options: options,
      current: cur,
      triggerId: "zramAlgoTrigger",
      onSelect: function (v) { applyZramAlgo(v); }
    });
  });

  // V3.0.1 1D：免改 DTBO 5A PPS（Hook G）开关
  onEl("pps55wSwitch", "click", function () {
    if (!state.status) return;
    var dtbo5a = state.status.DTBO_PPS_5A === "1";
    var unlockable = state.status.POLICY_PPS_55W_UNLOCKABLE === "1";
    if (dtbo5a || !unlockable) return;
    enqueueMutation(async function () {
      if (!state.status) return;
      var prev = state.status.CFG_PPS_55W_KO_ENABLE === "1" ? "1" : "0";
      var next = prev === "1" ? "0" : "1";
      setSwitch("pps55wSwitch", next === "1");
      state.status.CFG_PPS_55W_KO_ENABLE = next;
      var ok = await applyConfPairs(["PPS_55W_KO_ENABLE=" + next], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true
      });
      if (!ok && state.status) {
        state.status.CFG_PPS_55W_KO_ENABLE = prev;
        setSwitch("pps55wSwitch", prev === "1");
      }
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
        "当前 PPS_SETPOINT 为 " + curPpsSp + "mV（>4490mV）。关闭阶梯钩子将同步把 PPS_SETPOINT 降至 4480mV 以避开三方 PPS 4500mV 掉压门限，是否继续？",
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
    });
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
    });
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
    });
  });

  onEl("resetConfBtn", "click", function () {
    if (state.busy) return;
    openModal("恢复默认配置", "将把 menghua_ace5pro.conf 重置为默认参数（一加 Ace 5 Pro 性能档：UFCS 4560mV / PPS 4550mV / 5A PPS 开关开启 / 2.8V 关机 / 温控目标 50.0°C（THERMAL_TARGET）/ 触控 360Hz / 媒体音量 30 阶 / ZRAM 关闭；55W 可由修改版 DTBO 或免 DTBO 内核 55W 补丁实现（后者默认关闭）；无可用 cvchg.ko（ko_abi=10）内核钩子时自动降级为 PPS 4480mV、PPS 封顶 3A、温控 43.0°C；触控 XML 与音量档位变更需重启生效）。确认重置？", function () {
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
    });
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
      toast("阶梯钩子关闭时 PPS_SETPOINT (" + vals.PPS_SETPOINT + "mV) 不能大于 4490mV");
      return;
    }

    if (pairs.length === 0) {
      setDirty(false);
      toast("没有需要保存的改动");
      return;
    }

    enqueueMutation(function () { return applyConfPairs(pairs); });
  });

  // V2.4.1 一键场景预设：点击卡片 → 变更摘要确认 → 一次性 set_conf 原子写入
  onEl("presetGrid", "click", function (e) {
    var btn = e.target && e.target.closest ? e.target.closest("[data-preset]") : null;
    if (!btn || !this.contains(btn)) return;
    requestApplyPreset(btn.getAttribute("data-preset"));
  });

  // V2.4.1 配置分享码：导出复制 / 导入预览 / 确认原子写入
  onEl("shareExportBtn", "click", function () {
    if (state.busy) return;
    openShareSheet("export");
    copyShareCode();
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
      toast(stillDirty ? "已锁定高压参数并放弃高压改动（其他未保存改动已保留）" : "已锁定高压参数，未保存的高压改动已放弃");
      return;
    }
    openModal("解锁高压保护参数", "修改 SETPOINT / PPS_SETPOINT / HARD_RED / FAILSAFE 直接影响电芯过压保护边界，建议保持默认基线。确认解锁编辑？", function () {
      state.hvUnlocked = true;
      setSwitch("unlockHvSwitch", true);
      var hvInputs = $("hvFields").querySelectorAll("input");
      for (var i = 0; i < hvInputs.length; i++) hvInputs[i].disabled = false;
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

  // 电池全部数据弹层
  onEl("healthMoreBtn", "click", openHealthSheet);
  onEl("healthSheet", "click", function (e) {
    if (e.target.hasAttribute("data-close")) closeHealthSheet();
  });

  onEl("csvChartTrigger", "click", openCsvModal);
  onEl("csvChartTrigger", "keydown", function (e) {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      openCsvModal();
    }
  });
  onEl("csvModalClose", "click", closeCsvModal);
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
      // 按 z-index 从顶到底依次关闭：确认弹窗 -> 电池详情 -> 会话选择器 -> CSV 详情弹窗
      if (!$("modalBackdrop").hidden) { closeModal(); return; }
      if (isOptionSheetOpen()) { closeOptionSheet(); return; }
      if ($("shareSheet") && !$("shareSheet").hidden) { closeShareSheet(); return; }
      if ($("healthSheet") && !$("healthSheet").hidden) { closeHealthSheet(); return; }
      if ($("csvSheet") && !$("csvSheet").hidden) { closeCsvSheet(); return; }
      if (!$("csvModalBackdrop").hidden) closeCsvModal();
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
      var res = await execAsync(sh("export csv '" + bn + "'"));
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

  // V2.4.2 一键脱敏诊断包
  onEl("exportDiagBundleBtn", "click", function () { exportDiagBundle(); });

  var fBtns = $("logFilters").querySelectorAll(".chip-btn");
  for (var fi = 0; fi < fBtns.length; fi++) {
    fBtns[fi].addEventListener("click", function () {
      for (var x = 0; x < fBtns.length; x++) fBtns[x].classList.remove("active");
      this.classList.add("active");
      state.logFilter = this.getAttribute("data-filter");
      renderLogs();
    });
  }

  // 确认弹窗事件（仅由 confirm 处理器调用一次 closeModal）
  onEl("modalCancel", "click", closeModal);
  onEl("modalBackdrop", "click", function (e) {
    if (e.target === $("modalBackdrop")) closeModal();
  });
  onEl("modalConfirm", "click", function () {
    var cb = runtime.modalCallback;
    closeModal();
    if (cb) {
      try { cb(); } catch (e) { console.error(e); }
    }
  });

  // UI-1：限流原因条点击跳转 / 唤起 DTBO 工具箱
  onEl("chargeLimitBar", "click", function (e) {
    var code = state.status && state.status.LIMIT_CODE;
    if (code === "screen_on") {
      if (e && typeof e.stopPropagation === "function") e.stopPropagation();
      jumpToCard("tuning", "brightCapCard");
    } else if (code === "dtbo_3a") {
      if (e && typeof e.stopPropagation === "function") e.stopPropagation();
      openDtboToolbox();
    }
  });
  onEl("chargeLimitBar", "keydown", function (e) {
    if (e.key !== "Enter" && e.key !== " ") return;
    var code = state.status && state.status.LIMIT_CODE;
    if (code === "screen_on" || code === "dtbo_3a") {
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
          var res = await execAsync(sh("proto_preset set " + v));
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
    onEl(inputId, "change", function () {
      if (!state.status) return;
      var s = $("inNightStart") ? $("inNightStart").value : "";
      var e = $("inNightEnd") ? $("inNightEnd").value : "";
      var vr = validateNightWindow(s, e);
      if (!vr.ok) {
        toast(vr.error);
        this.value = confKey === "NIGHT_START_HM"
          ? (state.status.CFG_NIGHT_START_HM || "23:00")
          : (state.status.CFG_NIGHT_END_HM || "07:00");
        return;
      }
      var val = confKey === "NIGHT_START_HM" ? String(s).trim() : String(e).trim();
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
      var res = await execAsync(sh("app_charge_rules add " + pkg + " " + prof));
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
    enqueueMutation(async function () {
      var res = await execAsync(sh("app_charge_rules del " + pkg));
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) { toast(formatCmdError(res, kv, "删除规则失败")); return; }
      toast("已删除规则：" + pkg);
      loadAppChargeRules().catch(function () {});
      loadStatus(true);
    });
  });

  // ZRAM 内置 LZ4KDS 侧载（参数遵循后端 1:1 运存对齐语义）
  onEl("zramBuiltinSwitch", "click", function () {
    if (!state.status) return;
    var curOn = state.status.ZRAM_LZ4KDS_BUILTIN_ENABLED === "1";
    if (!curOn) {
      openModal(
        "启用 LZ4KDS 内核侧载",
        "将写入模块 preinit/ 并在重启后生效（不修改原厂 zram 模块）。确定继续？",
        function () {
          enqueueMutation(async function () {
            if (!state.status) return;
            var cmd = "zram_lz4kds_enable algo=lz4kds";
            var cfgOn = state.status.CFG_ZRAM_ENABLE === "1";
            var sz = Math.round(num(state.status.CFG_ZRAM_SIZE_MB, 0));
            if (cfgOn && sz >= 256 && sz <= 32768) cmd += " size_mb=" + sz;
            var res = await execAsync(sh(cmd));
            var kv = parseKV(res.out);
            if (!isCmdOk(res, kv)) { toast(formatCmdError(res, kv, "启用内置 LZ4KDS 失败")); return; }
            toast("已写入内置 LZ4KDS 侧载，重启后生效");
            loadStatus(true);
          });
        }
      );
    } else {
      openModal(
        "关闭 LZ4KDS 内核侧载",
        "将移除 preinit 配置，重启后还原原厂 zram 模块。确定继续？",
        function () {
          enqueueMutation(async function () {
            var res = await execAsync(sh("zram_lz4kds_disable"));
            var kv = parseKV(res.out);
            if (!isCmdOk(res, kv)) { toast(formatCmdError(res, kv, "关闭内置 LZ4KDS 失败")); return; }
            toast("已关闭内置 LZ4KDS 侧载，重启后还原");
            loadStatus(true);
          });
        }
      );
    }
  });
  onEl("zramDisableToolBtn", "click", function () {
    enqueueMutation(async function () {
      await applyConfPairs(["ZRAM_ENABLE=0"], {
        quiet: true,
        revertOnFail: true,
        keepDirty: true,
        successMsg: "已关闭工具箱 ZRAM 接管"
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

// 跨模块回调接线：hooks 供 tuning/diag 触发状态刷新，closers 供返回键栈分发
hooks.loadStatus = loadStatus;
hooks.loadDiag = loadDiag;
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
bindEvents();
bindSwipe();
bindBackTop();
bindAboutLinks();
bindUpdate();
bindCardJumps();
bindLayerBack({
  healthSheet: closeHealthSheet,
  csvSheet: closeCsvSheet,
  csvModal: closeCsvModal,
  modal: closeModal,
  appPicker: closeAppPicker,
  ruleEdit: closeRuleEdit,
  shareSheet: closeShareSheet,
  optionSheet: closeOptionSheet
});
bindWizard();
bindShellIntegration();
loadStatus(true).catch(function () {});
maybeStartWizard();
loadTouchRules().catch(function () {});
loadAppChargeRules().catch(function () {});
loadAppNames().then(function () { loadTouchRules().catch(function () {}); }).catch(function () {});

setInterval(function () {
  if (!document.hidden) loadStatus(false);
}, POLL_MS);
