/* 梦华萤律（Menghua Tempo）WebUI —— subpages 模块（V3.4.0：五页分级目录、20 个推入式二级详情页与设置指引）
 * 约束：仅使用安全 DOM API、导入图严格无环（仅依赖 bridge / state / ui-core / presets / strategy / registry）。
 */
import { $, num } from "./bridge.js";
import { SUBPAGE_KEYS, SUBPAGE_META } from "./constants.js";
import { getPageMeta, isPkr110Device } from "./registry.js";
import { hooks, state } from "./state.js";
import { afterLayerBackQuiet, layerBackDropQuiet, layerBackPush, layerBackRequestClose, openModal, peekLayerBackId, registerLayerBackGuard, switchTab, syncNativeBackIntercept } from "./ui-core.js";
import { matchPreset } from "./presets.js";
import { pdWiredBoostViewState, pps55wViewState, protoPresetLabel, resolveShutdownView, volumePendingState, zramLz4kdsState } from "./strategy.js";

export { SUBPAGE_KEYS, SUBPAGE_META };

var TAB_INDEX_ID = {
  overview: "overviewIndex",
  charging: "chargingIndex",
  features: "featuresIndex",
  diag: "diagIndex",
  settings: "settingsIndex"
};

var TAB_STAGE_ID = {
  overview: "overviewStage",
  charging: "chargingStage",
  features: "featuresStage",
  diag: "diagStage",
  settings: "settingsStage"
};

var MANAGED_TABS = ["overview", "charging", "features", "diag", "settings"];

function fmtSizeShort(mb) {
  var v = num(mb, 0) / 1024;
  if (!isFinite(v) || v <= 0) return "—";
  return (v >= 10 ? (Math.round(v * 10) / 10).toFixed(v % 1 ? 1 : 0) : v.toFixed(1)) + "G";
}

function buildGuideCard(key, meta) {
  var details = document.createElement("details");
  details.className = "miuix-card collapsible guide-card";
  details.setAttribute("data-guide-for", key);

  var sum = document.createElement("summary");
  sum.className = "card-head accordion-head guide-head";

  var left = document.createElement("div");
  left.className = "guide-head-left";
  var titleRow = document.createElement("div");
  titleRow.className = "guide-title-row";
  var title = document.createElement("b");
  title.textContent = "💡 如何设置";
  titleRow.appendChild(title);
  if (meta.badge) {
    var pill = document.createElement("span");
    pill.className = "guide-badge";
    pill.textContent = meta.badge;
    titleRow.appendChild(pill);
  }
  left.appendChild(titleRow);
  var reg = getPageMeta(key);
  var sub = document.createElement("small");
  sub.className = "guide-head-sub";
  sub.textContent = (reg && reg.shortHint) ? reg.shortHint : "点击展开白话说明、推荐配置与生效机制";
  left.appendChild(sub);

  var chev = document.createElement("span");
  chev.className = "accordion-chev";
  chev.setAttribute("aria-hidden", "true");
  chev.textContent = "▾";

  sum.appendChild(left);
  sum.appendChild(chev);
  details.appendChild(sum);

  var body = document.createElement("div");
  body.className = "guide-body";
  var rows = [
    ["做什么用", meta.guide.what],
    ["推荐怎么配", meta.guide.recommend],
    ["生效机制", meta.guide.effect]
  ];
  for (var i = 0; i < rows.length; i++) {
    var item = document.createElement("div");
    item.className = "guide-row";
    var k = document.createElement("span");
    k.className = "guide-row-label";
    k.textContent = rows[i][0];
    var v = document.createElement("p");
    v.className = "guide-row-text";
    v.textContent = rows[i][1];
    item.appendChild(k);
    item.appendChild(v);
    body.appendChild(item);
  }
  details.appendChild(body);
  return details;
}

function mountGuideCards() {
  for (var i = 0; i < SUBPAGE_KEYS.length; i++) {
    var key = SUBPAGE_KEYS[i];
    var meta = SUBPAGE_META[key];
    var view = document.querySelector('.subpage-view[data-subpage="' + key + '"]');
    if (!view || !meta) continue;
    if (view.querySelector(".guide-card")) continue;
    view.insertBefore(buildGuideCard(key, meta), view.firstChild);
  }
}

function syncTopbar() {
  var key = state.subpage;
  var meta = key ? SUBPAGE_META[key] : null;
  var app = $("app");
  var mainBar = $("topbarMain");
  var subBar = $("topbarSubpage");
  var titleEl = $("subpageTitle");
  if (app) app.classList.toggle("is-subpage", !!meta);
  if (mainBar) mainBar.hidden = !!meta;
  if (subBar) subBar.hidden = !meta;
  if (titleEl && meta) {
    var titleText = meta.title;
    if (key === "features:zram" && !isPkr110Device(state.status || {})) {
      titleText = "ZRAM 内存压缩";
    }
    titleEl.textContent = titleText;
  }
  if (typeof hooks.syncSubpageFav === "function") {
    try { hooks.syncSubpageFav(key); } catch (e) {}
  }
}

function hideAllStages(restoreTab) {
  for (var i = 0; i < MANAGED_TABS.length; i++) {
    var t = MANAGED_TABS[i];
    var idxEl = $(TAB_INDEX_ID[t]);
    var stageEl = $(TAB_STAGE_ID[t]);
    if (idxEl) idxEl.hidden = false;
    if (stageEl) {
      stageEl.hidden = true;
      var views = stageEl.querySelectorAll(".subpage-view");
      for (var j = 0; j < views.length; j++) {
        views[j].hidden = true;
        views[j].classList.remove("is-entering", "is-edge-swiping", "is-edge-rebound");
        views[j].style.transform = "";
        views[j].style.opacity = "";
      }
    }
    if (restoreTab && restoreTab === t) {
      var panel = $("tab-" + t);
      var savedY = (state.subpageScroll && state.subpageScroll[t]) || 0;
      if (panel) panel.scrollTop = savedY;
    }
  }
}

export function isSubpageOpen() {
  return !!(state.subpage && SUBPAGE_META[state.subpage]);
}

export function openSubpage(key, opts) {
  opts = opts || {};
  var meta = SUBPAGE_META[key];
  if (!meta) return false;
  var targetTab = meta.tab;
  var alreadyInSubpage = isSubpageOpen();

  if (state.tab !== targetTab) {
    switchTab(targetTab);
  }

  var panel = $("tab-" + targetTab);
  if (!alreadyInSubpage && panel) {
    state.subpageScroll[targetTab] = panel.scrollTop || 0;
  }

  hideAllStages(null);

  var idxEl = $(TAB_INDEX_ID[targetTab]);
  var stageEl = $(TAB_STAGE_ID[targetTab]);
  var view = stageEl ? stageEl.querySelector('.subpage-view[data-subpage="' + key + '"]') : null;
  if (!idxEl || !stageEl || !view) return false;

  idxEl.hidden = true;
  stageEl.hidden = false;
  view.hidden = false;
  view.classList.remove("is-entering");
  if (!opts.noAnim) {
    void view.offsetWidth;
    view.classList.add("is-entering");
  }
  if (panel) panel.scrollTop = 0;

  state.subpage = key;
  syncTopbar();
  if (!alreadyInSubpage) {
    layerBackPush("subpage");
  }
  if (typeof hooks.onSubpageOpen === "function") {
    try { hooks.onSubpageOpen(key); } catch (e) {}
  }
  if (typeof state.syncBackTop === "function") state.syncBackTop();
  return true;
}

/* 实际退出二级页 DOM（幂等；供 popstate closer 与静默退出共用） */
export function closeSubpageDom() {
  var prevKey = state.subpage;
  if (!prevKey) {
    syncTopbar();
    return;
  }
  var prevMeta = SUBPAGE_META[prevKey];
  state.subpage = null;
  hideAllStages(prevMeta ? prevMeta.tab : null);
  syncTopbar();
  syncNativeBackIntercept();
  if (typeof state.syncBackTop === "function") state.syncBackTop();
  var retEl = state.subpageReturnEl;
  state.subpageReturnEl = null;
  if (retEl && typeof retEl.focus === "function" && document.contains(retEl)) {
    try { retEl.focus({ preventScroll: true }); } catch (e) { try { retEl.focus(); } catch (e2) {} }
  }
}

/* 检查当前二级页是否包含未提交草稿：若是则弹窗确认，允许留在当前页继续编辑 */
export function confirmLeaveIfDirty(onProceed) {
  if (!state.dirty) {
    if (typeof onProceed === "function") onProceed();
    return;
  }
  openModal(
    "存在未应用的修改",
    "当前页面有尚未点击「应用」的参数草稿。是否放弃草稿并离开？",
    function () {
      if (typeof hooks.discardDrafts === "function") {
        try { hooks.discardDrafts(); } catch (e) {}
      }
      if (typeof onProceed === "function") afterLayerBackQuiet(onProceed);
    },
    { confirmText: "放弃并离开", cancelText: "留在此页" }
  );
}

/* 用户点击返回按钮或按系统返回键退出二级页 */
export function closeSubpage() {
  if (!isSubpageOpen()) return;
  if (layerBackRequestClose("subpage")) return;
  closeSubpageDom();
}

/* 用户显式点顶栏「返回」按钮或触发边缘横移返回手势时先做未保存草稿保护 */
export function requestSubpageBack() {
  if (!isSubpageOpen()) return;
  confirmLeaveIfDirty(function () {
    closeSubpage();
  });
}

/* 系统返回 / Esc / 顶栏返回统一守卫：脏草稿先确认，绝不留下悬空 #saveBar */
export function guardSubpageLeave() {
  if (!isSubpageOpen() || !state.dirty) return false;
  if (peekLayerBackId() !== "subpage") layerBackPush("subpage");
  confirmLeaveIfDirty(function () {
    closeSubpage();
  });
  return true;
}

function handleSubpageBackClick() {
  requestSubpageBack();
}

/* 切 Tab 时静默退出当前二级页并清理返回栈，不产生历史栈错位 */
export function exitSubpageQuiet() {
  if (!isSubpageOpen()) return;
  closeSubpageDom();
  layerBackDropQuiet("subpage");
}

/* 顶栏「指南」按钮：切换当前二级页的「如何设置」折叠态并滚到顶部 */
export function toggleSubpageGuide() {
  if (!isSubpageOpen()) return;
  var key = state.subpage;
  var meta = SUBPAGE_META[key];
  var guide = document.querySelector('.guide-card[data-guide-for="' + key + '"]');
  if (!guide) return;
  guide.open = !guide.open;
  if (guide.open && meta) {
    var panel = $("tab-" + meta.tab);
    if (panel) {
      try { panel.scrollTo({ top: 0, behavior: "smooth" }); } catch (e) { panel.scrollTop = 0; }
    }
  }
}

function setDirVal(id, text, tone, subText) {
  var el = $(id);
  if (!el) return;
  el.textContent = text || "—";
  el.classList.remove("is-ok", "is-warn", "is-muted");
  if (tone === "ok") el.classList.add("is-ok");
  else if (tone === "warn") el.classList.add("is-warn");
  else if (tone === "muted") el.classList.add("is-muted");
  var subEl = $(id + "Sub");
  if (subEl) {
    subEl.textContent = subText || "";
    subEl.hidden = !subText;
  }
}

/* 根据最新状态刷新「充电」「功能」两页共 12 条目录项 + 快捷行实时摘要 */
export function renderSubpageSummaries(d) {
  if (!d) return;

  // 顶部快捷：一键场景预设
  var matched = matchPreset(d);
  if (state.dirty) setDirVal("dirPresetVal", "有未保存更改", "warn");
  else if (matched) setDirVal("dirPresetVal", matched.name, "ok");
  else setDirVal("dirPresetVal", "自定义", "muted");

  // 1. 智能温控与亮屏快充
  var th = (num(d.CFG_THERMAL_TARGET, 500) / 10).toFixed(1) + "°C";
  var brightOn = d.CFG_BRIGHT_SCREEN_CAP_ENABLE === "1";
  var brightMa = Math.round(num(d.CFG_BRIGHT_SCREEN_CAP_MAX, 8000));
  var brightTxt = brightMa % 1000 === 0 ? (brightMa / 1000 + "A") : (brightMa + "mA");
  setDirVal("dirChargingThermalVal",
    th + " · " + (brightOn ? ("亮屏 " + brightTxt) : "亮屏原厂"),
    brightOn ? "ok" : "");

  // 2. 协议开关与 55W PPS
  var protos = [];
  if (d.CFG_UFCS_ENABLE !== "0") protos.push("UFCS");
  if (d.CFG_VOOC_ENABLE !== "0") protos.push("SVOOC");
  if (d.CFG_PPS_ENABLE !== "0") protos.push("PPS");
  var protoShort = protos.length === 3 ? "三协议" : (protos.length ? protos.join("/") : "无");
  var p55 = pps55wViewState(d);
  var ppsTag = p55.key === "master_off" ? "未接管"
    : (p55.key === "limited" ? "受限"
      : (p55.key === "active" ? "55W 已激活"
        : (p55.key === "ready" ? "55W 可激活"
          : (p55.key === "off" ? "55W 未开启" : "33W"))));
  var pdSt = pdWiredBoostViewState(d);
  setDirVal("dirChargingProtoVal",
    protoShort + " · " + ppsTag + (pdSt.dirTag ? (" · " + pdSt.dirTag) : ""),
    p55.key === "master_off" ? "muted"
      : (p55.key === "limited" ? "warn"
        : ((p55.tone === "ok" || pdSt.active) ? "ok" : "")));

  // 3. 自定义停充与临时充满
  if (d.TEMP_FULL_ONCE_ACTIVE === "1") {
    setDirVal("dirChargingLimitVal", "临时充满 100%", "ok");
  } else if (d.CFG_CHARGE_LIMIT_ENABLE === "1") {
    var limSoc = Math.round(num(d.CFG_CHARGE_LIMIT_SOC, 85));
    var limMode = d.CFG_CHARGE_LIMIT_MODE === "suspend" ? "安全停充" : "优先旁路";
    var actTag = d.CHARGE_LIMIT_ACT_MODE === "suspend_mmi" ? "停充中 · "
      : (d.CHARGE_LIMIT_ACT_MODE === "plc_passthrough" ? "旁路中 · " : "");
    setDirVal("dirChargingLimitVal", actTag + limSoc + "% · " + limMode, "ok");
  } else {
    setDirVal("dirChargingLimitVal", "已关闭", "muted");
  }

  // 4. 分时段 / 夜间慢充
  if (d.CFG_NIGHT_MODE_ENABLE === "1") {
    var ns = String(d.CFG_NIGHT_START_HM || "23:00");
    var ne = String(d.CFG_NIGHT_END_HM || "07:00");
    var nt = (num(d.CFG_NIGHT_THERMAL_TARGET, 380) / 10).toFixed(1) + "°C";
    setDirVal("dirChargingNightVal",
      (d.NIGHT_MODE_ACTIVE === "1" ? "生效中 · " : "") + ns + "–" + ne + " · " + nt,
      "ok");
  } else {
    setDirVal("dirChargingNightVal", "已关闭", "muted");
  }

  // 5. 前台应用联动充电
  if (d.CFG_APP_CHARGE_ENABLE === "1") {
    var cnt = Math.round(num(d.APP_CHARGE_RULE_COUNT, 0));
    setDirVal("dirChargingAppVal",
      d.APP_CHARGE_ACTIVE === "1" ? "前台命中中" : ("已开启 · " + cnt + " 条规则"),
      "ok");
  } else {
    setDirVal("dirChargingAppVal", "已关闭", "muted");
  }

  // 6. 高级调参（专家模式）
  var uCap = Math.round(num(d.CFG_UFCS_CAP_MAX || d.CFG_CAP_MAX, 13700));
  var hookTxt = d.HOOK_LOADED === "1" ? "KO 钩子就绪" : "用户态降级";
  setDirVal("dirChargingExpertVal",
    (state.hvUnlocked ? "高压已解锁 · " : "") + hookTxt + " · " + (uCap / 1000).toFixed(1) + "A",
    state.hvUnlocked ? "warn" : "");

  // 7. ZRAM 与 LZ4KDS 内存压缩（非 PKR110 外机自动收敛标题为「ZRAM 内存压缩」）
  var isPkr110 = isPkr110Device(d);
  var zramDirTitle = $("dirFeaturesZramTitle");
  if (zramDirTitle) zramDirTitle.textContent = isPkr110 ? "ZRAM 与 LZ4KDS 内存压缩" : "ZRAM 内存压缩";
  var zramDirSummary = $("dirFeaturesZramSummary");
  if (zramDirSummary) {
    zramDirSummary.textContent = isPkr110
      ? "内存压缩容量、算法与内置 LZ4KDS 侧载"
      : "内存压缩容量与本机内核支持算法";
  }
  var bState = zramLz4kdsState(d);
  var isSddcDefer = d.ZRAM_LZ4KDS_CONFLICT_KIND === "sddc" || d.ZRAM_LZ4KDS_DEFER_SOURCE === "sddc";
  if (d.ZRAM_LZ4KDS_CONFLICT === "1") {
    setDirVal("dirFeaturesZramVal", isSddcDefer ? "SDDC 已激活 · 已让渡" : "外挂接管 · 已让渡", "warn", "");
  } else if (bState.key === "active") {
    setDirVal("dirFeaturesZramVal", fmtSizeShort(d.ZRAM_SIZE_ACTIVE_MB || d.CFG_ZRAM_SIZE_MB) + " · 内置 LZ4KDS", "ok", "");
  } else if (bState.key === "pending") {
    setDirVal("dirFeaturesZramVal", "待重启生效", "warn", "已写入内置 LZ4KDS，重启后加载");
  } else if (d.CFG_ZRAM_ENABLE === "1") {
    var zMb = d.ZRAM_ACTIVE === "1" ? d.ZRAM_SIZE_ACTIVE_MB : d.CFG_ZRAM_SIZE_MB;
    var zAl = String(d.ZRAM_ALGO_ACTIVE || d.CFG_ZRAM_ALGO || "zstd");
    var zSub = (d.ZRAM_ACTIVE === "1" && d.ZRAM_MANAGED !== "1")
      ? ("目标 " + fmtSizeShort(d.CFG_ZRAM_SIZE_MB) + " / " + (d.CFG_ZRAM_ALGO || "—") + "，重新应用后重建")
      : "";
    setDirVal("dirFeaturesZramVal", fmtSizeShort(zMb) + " · " + zAl, zSub ? "warn" : "ok", zSub);
  } else {
    setDirVal("dirFeaturesZramVal", "已关闭", "muted", "");
  }

  // 8. 亮屏 / 解锁恢复超频高刷
  var maxHz = num(d.DISPLAY_MAX_HZ, 0);
  var ocOn = d.CFG_DISPLAY_OC_RESTORE_ENABLE === "1";
  var ocTgt = num(d.CFG_DISPLAY_OC_TARGET_HZ, 0);
  if (ocOn) {
    var hzLabel = ocTgt > 0 ? (ocTgt + "Hz") : (maxHz > 120 ? (maxHz + "Hz") : "自动");
    setDirVal("dirFeaturesDisplayOcVal", "已开启 · " + hzLabel, "ok");
  } else if (maxHz > 120) {
    setDirVal("dirFeaturesDisplayOcVal", maxHz + "Hz · 未开启", "muted");
  } else {
    setDirVal("dirFeaturesDisplayOcVal", "未开启", "muted");
  }

  // 9. 触控采样率优化
  if (d.CFG_TOUCH_ENABLE !== "0") {
    var tr = Math.round(num(d.CFG_TOUCH_RATE, 360));
    var autoTxt = d.CFG_TOUCH_AUTO_SWITCH === "1" ? " · 按应用" : "";
    setDirVal("dirFeaturesTouchVal", tr + "Hz" + autoTxt, "ok");
  } else {
    setDirVal("dirFeaturesTouchVal", "已关闭", "muted");
  }

  // 10. 媒体音量总阶数（目标与实测不一致时用次行副文本说明，绝不把待重启值写成已生效）
  var volCfg = Math.round(num(d.CFG_MEDIA_VOLUME_STEPS, 30));
  var volAct = Math.round(num(d.MEDIA_VOLUME_ACTIVE, 0));
  var volPending = volumePendingState(volCfg, volAct, d.MEDIA_VOLUME_PROP_MANAGED === "1");
  if (volCfg === 0) {
    if (volPending) setDirVal("dirFeaturesVolumeVal", "待重启恢复原厂", "warn", "当前 " + volAct + " 阶，重启后恢复原厂");
    else setDirVal("dirFeaturesVolumeVal", "原厂", "muted", "");
  } else if (!volPending) {
    setDirVal("dirFeaturesVolumeVal", volCfg + " 阶 · 已生效", "ok", "");
  } else {
    setDirVal(
      "dirFeaturesVolumeVal",
      volAct > 0 ? ("当前 " + volAct + " 阶") : (volCfg + " 阶 · 待重启"),
      "warn",
      volAct > 0 ? ("当前 " + volAct + " 阶，重启后目标 " + volCfg + " 阶") : ("已保存 " + volCfg + " 阶，重启后生效")
    );
  }

  // 11. 电池解容（底压校准）
  var sd = resolveShutdownView(d);
  if (sd.on) {
    var termTag = d.CFG_SHUTDOWN_TERM_ENABLE === "1" ? " · 含截止" : "";
    var sdTxt = sd.mv + "mV" + (sd.real ? " · 实读" : "") + (sd.mismatch ? ("（目标 " + sd.cfgMv + "）") : "") + termTag;
    setDirVal("dirFeaturesJierongVal", sdTxt, (sd.real && !sd.mismatch) ? "ok" : "warn");
  } else if (sd.real) {
    setDirVal("dirFeaturesJierongVal", "未强制 · 实读 " + sd.mv + "mV", "muted");
  } else {
    setDirVal("dirFeaturesJierongVal", "已关闭", "muted");
  }

  // 12. 防超级省电
  if (d.CFG_LOW_BATT_HOLD_ENABLE === "1") {
    var psMode = d.CFG_LOW_BATT_HOLD_MODE === "dumpsys" ? "电量伪装" : "原生策略";
    setDirVal("dirFeaturesSuperPsVal", psMode + " · 已开启", "ok");
  } else {
    setDirVal("dirFeaturesSuperPsVal", "已关闭", "muted");
  }

  // 同步本次协议互斥快捷值
  var curPreset = String(d.PROTO_PRESET_ACTIVE || "auto");
  if ($("protoPresetValue")) $("protoPresetValue").textContent = protoPresetLabel(curPreset);

  // 诊断页：进程与内核钩子实时摘要
  // 严格优先级：disabled → failsafe → watchdog → user_fallback → ko_ready / ko → 兜底 HOOK_LOADED
  if (d.RUN_MODE === "disabled") {
    setDirVal("dirDiagHooksVal", "充电接管已停用", "muted");
  } else if (d.RUN_MODE === "failsafe") {
    var isFsBreaker = d.FAILSAFE_MODE === "breaker" || d.CTL_PHASE === "failsafe_latched" || d.LIMIT_CODE === "failsafe_breaker";
    setDirVal("dirDiagHooksVal", isFsBreaker ? "过压熔断交还" : "过压锁存", "warn");
  } else if (d.RUN_MODE === "watchdog") {
    setDirVal("dirDiagHooksVal", "看门狗熔断", "warn");
  } else if (d.RUN_MODE === "user_fallback") {
    setDirVal("dirDiagHooksVal", "用户态降级", "warn");
  } else if (d.RUN_MODE === "ko_ready" || d.RUN_MODE === "ko") {
    setDirVal("dirDiagHooksVal", "KO 钩子就绪", "ok");
  } else if (d.HOOK_LOADED === "1") {
    setDirVal("dirDiagHooksVal", "KO 钩子就绪", "ok");
  } else if (d.RUN_MODE) {
    setDirVal("dirDiagHooksVal", String(d.RUN_MODE), "");
  }

  // 诊断页：日志、诊断包与维护重置（显示实时守护服务运行态）
  var svcRunning = num(d.SVC_PID, 0) > 0;
  var zwRunning = num(d.ZW_PID, 0) > 0;
  if (zwRunning) {
    setDirVal("dirDiagLogsVal", "控充活跃中", "ok");
  } else if (svcRunning) {
    setDirVal("dirDiagLogsVal", "守护运行中", "ok");
  } else if (d.PHASE === "stopped" || d.CTL_PHASE === "stopped") {
    setDirVal("dirDiagLogsVal", "服务已停用", "warn");
  } else {
    setDirVal("dirDiagLogsVal", "守护未运行", "muted");
  }
}

export function initSubpages() {
  mountGuideCards();
  syncTopbar();
  registerLayerBackGuard("subpage", guardSubpageLeave);

  // 委托监听「充电」「功能」「诊断」「设置」四页全部目录入口按钮
  for (var i = 0; i < MANAGED_TABS.length; i++) {
    var idxEl = $(TAB_INDEX_ID[MANAGED_TABS[i]]);
    if (!idxEl) continue;
    idxEl.addEventListener("click", function (e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-open-subpage]") : null;
      if (!btn) return;
      var key = btn.getAttribute("data-open-subpage");
      if (key) openSubpage(key);
    });
  }

  var backBtn = $("subpageBackBtn");
  if (backBtn) backBtn.addEventListener("click", handleSubpageBackClick);

  var guideBtn = $("subpageGuideBtn");
  if (guideBtn) guideBtn.addEventListener("click", toggleSubpageGuide);
}
