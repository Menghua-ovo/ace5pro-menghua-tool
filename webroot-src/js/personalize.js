/* 梦华萤律（Menghua Tempo）WebUI —— personalize 模块（V3.4.0 阶段 5D）
 * 统一承载：
 *   1. 首页「待处理中心」+「本次会话最近变更」抽屉（严格继承 5C.5 关充控免打扰）
 *   2. 二级页一键收藏（与业务开关彻底隔离）
 *   3. 「编辑首页」：可选轻磨砂 3 枚快捷胶囊 + 摘要卡排序/显隐（严禁隐藏保护告警）
 *   4. 外观页本地主题组合预设（绝不触碰 menghua_tempo.conf）
 */
import { UI_FAVORITES_KEY, UI_HOME_CONFIG_KEY, UI_THEME_COMBOS_KEY } from "./constants.js";
import { $, onEl } from "./bridge.js";
import { getPageMeta } from "./registry.js";
import { hooks, readUiPref, state, writeUiPref } from "./state.js";
import { buildPendingItems, formatClockHm } from "./strategy.js";
import { openSubpage } from "./subpages.js";
import {
  applyAccent,
  applyFontScaleMode,
  applySubcardStyle,
  applyThemeMode,
  applyThemePreset,
  applyUiDensity,
  applyUiStyle,
  applyUiZoom,
  layerBackPush,
  layerBackRequestClose,
  popModalFocus,
  pushModalFocus,
  scheduleUiPrefsSync,
  switchTab,
  syncScrollLock,
  toast
} from "./ui-core.js";

/* ================= 默认首页配置（保极客仪表盘皮相，严禁隐藏保护告警） ================= */
export var HOME_CARD_CATALOG = [
  { id: "featureOverviewCard", label: "功能落地总览（6 宫格）" },
  { id: "healthCard",          label: "电池核心" },
  { id: "chargeCard",          label: "充电通道" },
  { id: "thermalCard",         label: "智能温控" }
];

export var HOME_QUICK_ACTION_POOL = [
  { id: "preset",       label: "切换场景",     isBoost: true,  desc: "打开一键场景预设" },
  { id: "temp_full",    label: "临时充满",     isBoost: true,  desc: "前往本次临时充满 100% 设置" },
  { id: "limit",        label: "停充设置",     isBoost: false, desc: "调整停充阈值与旁路" },
  { id: "night",        label: "夜间慢充",     isBoost: false, desc: "配置分时段慢充窗口" },
  { id: "battery",      label: "电池详情",     isBoost: false, desc: "查看真健康度与历史趋势" },
  { id: "display_oc",   label: "高刷恢复",     isBoost: false, desc: "管理与测试超频高刷恢复" },
  { id: "diag_logs",    label: "日志与诊断",   isBoost: false, desc: "导出脱敏诊断包与服务维护" }
];

export function defaultHomeConfig() {
  return {
    showQuickActions: false,
    quickActions: ["preset", "temp_full", "limit"],
    cards: HOME_CARD_CATALOG.map(function (c) { return { id: c.id, visible: true }; })
  };
}

function normalizeHomeConfig(raw) {
  var def = defaultHomeConfig();
  if (!raw || typeof raw !== "object") return def;
  var showQuick = !!raw.showQuickActions;
  var qa = Array.isArray(raw.quickActions) ? raw.quickActions.filter(function (id) {
    return HOME_QUICK_ACTION_POOL.some(function (a) { return a.id === id; });
  }).slice(0, 3) : def.quickActions.slice();
  if (!qa.length) qa = def.quickActions.slice();

  var seen = {};
  var cards = [];
  if (Array.isArray(raw.cards)) {
    for (var i = 0; i < raw.cards.length; i++) {
      var item = raw.cards[i];
      if (!item || !item.id || seen[item.id]) continue;
      if (!HOME_CARD_CATALOG.some(function (c) { return c.id === item.id; })) continue;
      seen[item.id] = 1;
      cards.push({ id: item.id, visible: item.visible !== false });
    }
  }
  for (var j = 0; j < HOME_CARD_CATALOG.length; j++) {
    var cid = HOME_CARD_CATALOG[j].id;
    if (!seen[cid]) cards.push({ id: cid, visible: true });
  }
  return { showQuickActions: showQuick, quickActions: qa, cards: cards };
}

function loadJsonPref(key, fallback) {
  try {
    var raw = readUiPref(key, "");
    if (!raw) return fallback;
    var parsed = JSON.parse(raw);
    return parsed !== null && parsed !== undefined ? parsed : fallback;
  } catch (e) {
    return fallback;
  }
}

function saveJsonPref(key, val) {
  try { writeUiPref(key, JSON.stringify(val)); } catch (e) {}
  scheduleUiPrefsSync();
}

/* ================= 1. 最近变更记录 & 待处理中心 ================= */
export function recordRecentChange(entry) {
  if (!entry) return;
  var list = Array.isArray(state.recentChanges) ? state.recentChanges : [];
  list.unshift({
    ts: formatClockHm(Date.now()),
    label: String(entry.label || "参数变更"),
    stage: String(entry.stage || "saved_and_applied"),
    summary: String(entry.summary || ""),
    pageId: String(entry.pageId || ""),
    domain: String(entry.domain || "general")
  });
  if (list.length > 20) list.length = 20;
  state.recentChanges = list;
  refreshPendingBadge(state.status || {});
}

export function refreshPendingBadge(d) {
  var items = buildPendingItems(d || state.status || {}, state.recentChanges || []);
  state.pendingItems = items;
  var btn = $("btnPendingCenter");
  if (btn) {
    btn.hidden = !!state.ignoreHomeWarn || items.length === 0;
    var txt = $("pendingCenterText");
    if (txt) txt.textContent = "待处理 " + items.length + " 项";
    var hasDanger = items.some(function (x) { return x.level === "danger"; });
    btn.classList.toggle("is-danger", hasDanger);
  }
  return items;
}

function renderPendingSheetBody() {
  var listEl = $("pendingList");
  var recEl = $("recentChangesList");
  var items = refreshPendingBadge(state.status || {});
  if (listEl) {
    listEl.textContent = "";
    if (!items.length) {
      var ok = document.createElement("div");
      ok.className = "empty-tip";
      ok.textContent = "当前没有待处理事项，系统运行状态良好。";
      listEl.appendChild(ok);
    } else {
      for (var i = 0; i < items.length; i++) {
        var it = items[i];
        var row = document.createElement("div");
        row.className = "pending-item pending-item--" + (it.level || "warn");
        var info = document.createElement("div");
        info.className = "pending-item__info";
        var b = document.createElement("b");
        b.textContent = it.title;
        var p = document.createElement("small");
        p.textContent = it.detail;
        info.appendChild(b);
        info.appendChild(p);
        var act = document.createElement("button");
        act.type = "button";
        act.className = "miuix-btn neutral small";
        act.textContent = it.actionLabel || "去处理";
        act.addEventListener("click", (function (targetPage) {
          return function () {
            closePendingSheet();
            if (targetPage === "overview") {
              switchTab("overview");
            } else if (targetPage) {
              openSubpage(targetPage);
            }
          };
        })(it.pageId));
        row.appendChild(info);
        row.appendChild(act);
        listEl.appendChild(row);
      }
    }
  }

  if (recEl) {
    recEl.textContent = "";
    var changes = Array.isArray(state.recentChanges) ? state.recentChanges : [];
    if (!changes.length) {
      var empty = document.createElement("div");
      empty.className = "empty-tip";
      empty.textContent = "本次打开期间尚未提交配置修改。";
      recEl.appendChild(empty);
    } else {
      var stageLabel = {
        saved_and_applied: "已立即应用",
        saved_pending_replug: "待重插",
        saved_pending_reboot: "待重启",
        saved_apply_failed: "应用失败",
        write_failed: "保存失败"
      };
      for (var j = 0; j < changes.length; j++) {
        var c = changes[j];
        var cRow = document.createElement("div");
        cRow.className = "recent-change-row";
        var left = document.createElement("div");
        left.className = "recent-change-main";
        var cTitle = document.createElement("b");
        cTitle.textContent = c.label + " · " + c.ts;
        var cDesc = document.createElement("small");
        cDesc.textContent = c.summary || (stageLabel[c.stage] || c.stage);
        left.appendChild(cTitle);
        left.appendChild(cDesc);
        var badge = document.createElement("span");
        var isBad = c.stage === "write_failed" || c.stage === "saved_apply_failed";
        var isPend = c.stage === "saved_pending_reboot" || c.stage === "saved_pending_replug";
        badge.className = "node-pill " + (isBad ? "danger" : (isPend ? "warn" : "ok"));
        badge.textContent = stageLabel[c.stage] || "已记录";
        cRow.appendChild(left);
        cRow.appendChild(badge);
        recEl.appendChild(cRow);
      }
    }
  }
}

var pendingBusy = false;
var pendingTimer = null;

export function openPendingSheet() {
  var layer = $("pendingSheet");
  if (!layer || pendingBusy) return;
  var sheet = layer.querySelector(".mx-sheet");
  if (!sheet) return;
  if (pendingTimer) { clearTimeout(pendingTimer); pendingTimer = null; }
  renderPendingSheetBody();
  var wasHidden = layer.hidden;
  layer.classList.remove("is-open");
  sheet.classList.remove("is-in", "is-out");
  layer.hidden = false;
  if (wasHidden) layerBackPush("pendingSheet");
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
  pendingTimer = setTimeout(startAnim, 32);
}

export function closePendingSheet() {
  var layer = $("pendingSheet");
  if (!layer || layer.hidden || pendingBusy) return;
  if (layerBackRequestClose("pendingSheet")) return;
  pendingBusy = true;
  if (pendingTimer) { clearTimeout(pendingTimer); pendingTimer = null; }
  var sheet = layer.querySelector(".mx-sheet");
  if (sheet) {
    sheet.classList.remove("is-in");
    sheet.classList.add("is-out");
  }
  layer.classList.remove("is-open");
  setTimeout(function () {
    layer.hidden = true;
    if (sheet) sheet.classList.remove("is-out");
    pendingBusy = false;
    popModalFocus(layer);
    syncScrollLock();
  }, 240);
}

/* ================= 2. 二级页一键收藏（与业务开关零耦合） ================= */
export function isPageFavorited(pageId) {
  return Array.isArray(state.favorites) && state.favorites.indexOf(pageId) >= 0;
}

export function syncSubpageFavButton(pageId) {
  var btn = $("subpageFavBtn");
  if (!btn) return;
  var key = pageId || state.subpage;
  var fav = !!(key && isPageFavorited(key));
  btn.classList.toggle("is-fav", fav);
  btn.setAttribute("aria-pressed", fav ? "true" : "false");
  btn.setAttribute("aria-label", fav ? "取消收藏此页面" : "收藏此页面");
  btn.title = fav ? "取消收藏（不影响业务开关）" : "收藏此页面以便搜索置顶";
}

export function toggleCurrentPageFavorite() {
  var key = state.subpage;
  if (!key) return;
  var list = Array.isArray(state.favorites) ? state.favorites.slice() : [];
  var idx = list.indexOf(key);
  var meta = getPageMeta(key);
  var name = meta ? meta.title : key;
  if (idx >= 0) {
    list.splice(idx, 1);
    toast("已取消收藏「" + name + "」（业务开关未变更）");
  } else {
    list.unshift(key);
    if (list.length > 12) list.length = 12;
    toast("已收藏「" + name + "」，可在全局搜索首屏快速直达");
  }
  state.favorites = list;
  saveJsonPref(UI_FAVORITES_KEY, list);
  syncSubpageFavButton(key);
}

/* ================= 3. 首页轻磨砂快捷胶囊 + 摘要卡排序显隐（编辑首页） ================= */
function runQuickAction(actionId) {
  if (actionId === "preset") {
    if (typeof hooks.openPresetSheet === "function") hooks.openPresetSheet();
    else switchTab("charging");
  } else if (actionId === "temp_full" || actionId === "limit") {
    openSubpage("charging:limit");
  } else if (actionId === "night") {
    openSubpage("charging:night");
  } else if (actionId === "battery") {
    if (typeof hooks.openBatteryDetail === "function") hooks.openBatteryDetail($("heroQuickActions"));
    else openSubpage("overview:battery_detail");
  } else if (actionId === "display_oc") {
    openSubpage("features:display_oc");
  } else if (actionId === "diag_logs") {
    openSubpage("diag:logs");
  }
}

export function applyHomeLayout(d) {
  var cfg = normalizeHomeConfig(state.homeConfig);
  state.homeConfig = cfg;
  d = d || state.status || {};

  // 1) 可选轻磨砂快捷操作胶囊（最多 3 枚，保护期或关充控屏蔽提速类动作）
  var bar = $("heroQuickActions");
  if (bar) {
    bar.hidden = !cfg.showQuickActions;
    bar.textContent = "";
    if (cfg.showQuickActions) {
      var phase = String(d.CTL_PHASE || "");
      var blockBoost = d.CFG_CHARGE_ENABLE === "0" ||
        phase === "high_temp" || d.HT_HOLD === "1" ||
        phase === "failsafe" || phase === "failsafe_latched" || d.FAILSAFE_LATCHED === "1";
      for (var i = 0; i < cfg.quickActions.length; i++) {
        var aid = cfg.quickActions[i];
        var meta = null;
        for (var j = 0; j < HOME_QUICK_ACTION_POOL.length; j++) {
          if (HOME_QUICK_ACTION_POOL[j].id === aid) { meta = HOME_QUICK_ACTION_POOL[j]; break; }
        }
        if (!meta) continue;
        var btn = document.createElement("button");
        btn.type = "button";
        btn.className = "hero-quick-pill";
        btn.textContent = meta.label;
        var disabled = !!(blockBoost && meta.isBoost);
        btn.disabled = disabled;
        btn.title = disabled ? "保护期或未开启模块控充时不可执行提速动作" : meta.desc;
        btn.addEventListener("click", (function (id) {
          return function () { runQuickAction(id); };
        })(meta.id));
        bar.appendChild(btn);
      }
    }
  }

  // 2) 主卡下方常规摘要卡排序与显隐（绝不触碰 #otaCard 与 #notices 保护提醒）
  var host = $("homeCardsContainer");
  if (host) {
    for (var k = 0; k < cfg.cards.length; k++) {
      var c = cfg.cards[k];
      var el = $(c.id);
      if (!el) continue;
      el.hidden = !c.visible;
      host.appendChild(el);
    }
  }
}

function renderHomeEditSheetBody() {
  var cfg = normalizeHomeConfig(state.homeConfig);
  state.homeConfig = cfg;
  var sw = $("homeQuickShowSwitch");
  if (sw) {
    sw.classList.toggle("on", !!cfg.showQuickActions);
    sw.setAttribute("aria-checked", cfg.showQuickActions ? "true" : "false");
  }

  var qaBox = $("homeQuickActionPick");
  if (qaBox) {
    qaBox.textContent = "";
    for (var i = 0; i < HOME_QUICK_ACTION_POOL.length; i++) {
      var act = HOME_QUICK_ACTION_POOL[i];
      var selected = cfg.quickActions.indexOf(act.id) >= 0;
      var chip = document.createElement("button");
      chip.type = "button";
      chip.className = "chip-btn" + (selected ? " active" : "");
      chip.textContent = act.label;
      chip.setAttribute("aria-pressed", selected ? "true" : "false");
      chip.addEventListener("click", (function (aid) {
        return function () {
          var next = cfg.quickActions.slice();
          var idx = next.indexOf(aid);
          if (idx >= 0) {
            if (next.length <= 1) { toast("至少保留 1 个快捷动作"); return; }
            next.splice(idx, 1);
          } else {
            if (next.length >= 3) next.shift();
            next.push(aid);
          }
          cfg.quickActions = next;
          state.homeConfig = cfg;
          saveJsonPref(UI_HOME_CONFIG_KEY, cfg);
          applyHomeLayout();
          renderHomeEditSheetBody();
        };
      })(act.id));
      qaBox.appendChild(chip);
    }
  }

  var cardList = $("homeCardOrderList");
  if (cardList) {
    cardList.textContent = "";
    for (var j = 0; j < cfg.cards.length; j++) {
      var item = cfg.cards[j];
      var label = item.id;
      for (var m = 0; m < HOME_CARD_CATALOG.length; m++) {
        if (HOME_CARD_CATALOG[m].id === item.id) { label = HOME_CARD_CATALOG[m].label; break; }
      }
      var row = document.createElement("div");
      row.className = "home-edit-row";

      var nameEl = document.createElement("span");
      nameEl.className = "home-edit-name";
      nameEl.textContent = label;

      var ctrls = document.createElement("div");
      ctrls.className = "home-edit-btns";

      var upBtn = document.createElement("button");
      upBtn.type = "button";
      upBtn.className = "about-pill-btn";
      upBtn.textContent = "上移";
      upBtn.disabled = j === 0;
      upBtn.addEventListener("click", (function (idx) {
        return function () {
          var arr = cfg.cards.slice();
          var tmp = arr[idx - 1]; arr[idx - 1] = arr[idx]; arr[idx] = tmp;
          cfg.cards = arr;
          saveJsonPref(UI_HOME_CONFIG_KEY, cfg);
          applyHomeLayout();
          renderHomeEditSheetBody();
        };
      })(j));

      var dnBtn = document.createElement("button");
      dnBtn.type = "button";
      dnBtn.className = "about-pill-btn";
      dnBtn.textContent = "下移";
      dnBtn.disabled = j === cfg.cards.length - 1;
      dnBtn.addEventListener("click", (function (idx) {
        return function () {
          var arr = cfg.cards.slice();
          var tmp = arr[idx + 1]; arr[idx + 1] = arr[idx]; arr[idx] = tmp;
          cfg.cards = arr;
          saveJsonPref(UI_HOME_CONFIG_KEY, cfg);
          applyHomeLayout();
          renderHomeEditSheetBody();
        };
      })(j));

      var visBtn = document.createElement("button");
      visBtn.type = "button";
      visBtn.className = "about-pill-btn" + (item.visible ? " about-pill-btn--accent" : "");
      visBtn.textContent = item.visible ? "已显示" : "已隐藏";
      visBtn.addEventListener("click", (function (idx) {
        return function () {
          cfg.cards[idx].visible = !cfg.cards[idx].visible;
          saveJsonPref(UI_HOME_CONFIG_KEY, cfg);
          applyHomeLayout();
          renderHomeEditSheetBody();
        };
      })(j));

      ctrls.appendChild(upBtn);
      ctrls.appendChild(dnBtn);
      ctrls.appendChild(visBtn);
      row.appendChild(nameEl);
      row.appendChild(ctrls);
      cardList.appendChild(row);
    }
  }
}

var homeEditBusy = false;
var homeEditTimer = null;

export function openHomeEditSheet() {
  var layer = $("homeEditSheet");
  if (!layer || homeEditBusy) return;
  var sheet = layer.querySelector(".mx-sheet");
  if (!sheet) return;
  if (homeEditTimer) { clearTimeout(homeEditTimer); homeEditTimer = null; }
  renderHomeEditSheetBody();
  var wasHidden = layer.hidden;
  layer.classList.remove("is-open");
  sheet.classList.remove("is-in", "is-out");
  layer.hidden = false;
  if (wasHidden) layerBackPush("homeEditSheet");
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
  homeEditTimer = setTimeout(startAnim, 32);
}

export function closeHomeEditSheet() {
  var layer = $("homeEditSheet");
  if (!layer || layer.hidden || homeEditBusy) return;
  if (layerBackRequestClose("homeEditSheet")) return;
  homeEditBusy = true;
  if (homeEditTimer) { clearTimeout(homeEditTimer); homeEditTimer = null; }
  var sheet = layer.querySelector(".mx-sheet");
  if (sheet) {
    sheet.classList.remove("is-in");
    sheet.classList.add("is-out");
  }
  layer.classList.remove("is-open");
  setTimeout(function () {
    layer.hidden = true;
    if (sheet) sheet.classList.remove("is-out");
    homeEditBusy = false;
    popModalFocus(layer);
    syncScrollLock();
  }, 240);
}

/* ================= 4. 外观页本地主题组合方案（绝不触碰业务配置） ================= */
function captureCurrentThemeCombo(name) {
  return {
    id: "combo_" + Date.now(),
    name: String(name || "").trim() || ("我的方案 " + ((state.themeCombos ? state.themeCombos.length : 0) + 1)),
    uiStyle: readUiPref("mht_ui_style", "miuix"),
    themeMode: readUiPref("mht_theme", "auto"),
    amoledDark: readUiPref("mht_amoled_dark", "0"),
    themePreset: readUiPref("mht_theme_preset", "tempo_mint"),
    subcardStyle: readUiPref("mht_subcard_style", "pearl"),
    accent: readUiPref("mht_accent", "#0ea8a6"),
    fontScaleMode: readUiPref("mht_font_scale", "system"),
    uiDensity: readUiPref("mht_density", "expert"),
    uiZoom: readUiPref("mht_ui_zoom", "100")
  };
}

function applyThemeCombo(combo) {
  if (!combo) return;
  applyUiStyle(combo.uiStyle || "miuix", false, true);
  applyThemeMode(combo.themeMode || "auto", false, true);
  writeUiPref("mht_amoled_dark", combo.amoledDark === "1" ? "1" : "0");
  if (document.documentElement) {
    document.documentElement.classList.toggle("amoled-dark", combo.amoledDark === "1");
  }
  var amSw = $("amoledDarkSwitch");
  if (amSw) {
    amSw.classList.toggle("on", combo.amoledDark === "1");
    amSw.setAttribute("aria-checked", combo.amoledDark === "1" ? "true" : "false");
  }
  if (combo.themePreset === "tempo_mint") {
    applyThemePreset("tempo_mint", false, true);
  } else {
    applyThemePreset("default", false, true);
    if (combo.accent) applyAccent(combo.accent, false, true);
  }
  applySubcardStyle(combo.subcardStyle || "pearl", false, true);
  applyFontScaleMode(combo.fontScaleMode || "system", false, true);
  applyUiDensity(combo.uiDensity || "expert", false, true);
  applyUiZoom(combo.uiZoom || 100, false, true);
  scheduleUiPrefsSync();
  toast("已切换主题方案「" + combo.name + "」（业务配置不受影响）");
}

function renderThemeCombos() {
  var list = $("themeComboList");
  if (!list) return;
  list.textContent = "";
  var combos = Array.isArray(state.themeCombos) ? state.themeCombos : [];
  if (!combos.length) {
    var empty = document.createElement("p");
    empty.className = "touch-tip";
    empty.textContent = "尚未保存自定义主题组合；可点击上方「保存当前组合」一键备份当前风格、配色与字号比例。";
    list.appendChild(empty);
    return;
  }
  for (var i = 0; i < combos.length; i++) {
    var c = combos[i];
    var row = document.createElement("div");
    row.className = "home-edit-row";
    var info = document.createElement("div");
    info.className = "home-edit-name";
    var b = document.createElement("b");
    b.textContent = c.name;
    var sm = document.createElement("small");
    sm.style.display = "block";
    sm.style.color = "var(--mx-text-sub)";
    sm.textContent = (c.uiStyle === "material" ? "Material 3" : "MIUIX") + " · " +
      (c.themePreset === "tempo_mint" ? "萤律青" : (c.accent || "默认蓝")) +
      (c.subcardStyle === "immersive" ? "（沉浸小卡）" : "") + " · " +
      (c.fontScaleMode === "system" ? "跟随系统字号" : (c.fontScaleMode + "%")) +
      (c.uiZoom && String(c.uiZoom) !== "100" ? (" · 缩放 " + c.uiZoom + "%") : "");
    info.appendChild(b);
    info.appendChild(sm);

    var btns = document.createElement("div");
    btns.className = "home-edit-btns";
    var useBtn = document.createElement("button");
    useBtn.type = "button";
    useBtn.className = "about-pill-btn about-pill-btn--accent";
    useBtn.textContent = "应用";
    useBtn.addEventListener("click", (function (item) {
      return function () { applyThemeCombo(item); };
    })(c));
    var delBtn = document.createElement("button");
    delBtn.type = "button";
    delBtn.className = "about-pill-btn";
    delBtn.textContent = "删除";
    delBtn.addEventListener("click", (function (idx) {
      return function () {
        var next = state.themeCombos.slice();
        next.splice(idx, 1);
        state.themeCombos = next;
        saveJsonPref(UI_THEME_COMBOS_KEY, next);
        renderThemeCombos();
        toast("已删除本地主题方案");
      };
    })(i));
    btns.appendChild(useBtn);
    btns.appendChild(delBtn);
    row.appendChild(info);
    row.appendChild(btns);
    list.appendChild(row);
  }
}

export function initPersonalize() {
  state.favorites = loadJsonPref(UI_FAVORITES_KEY, []);
  if (!Array.isArray(state.favorites)) state.favorites = [];
  state.homeConfig = normalizeHomeConfig(loadJsonPref(UI_HOME_CONFIG_KEY, null));
  state.themeCombos = loadJsonPref(UI_THEME_COMBOS_KEY, []);
  if (!Array.isArray(state.themeCombos)) state.themeCombos = [];

  applyHomeLayout(state.status || {});
  renderThemeCombos();

  onEl("btnPendingCenter", "click", openPendingSheet);
  var pLayer = $("pendingSheet");
  if (pLayer) {
    pLayer.addEventListener("click", function (e) {
      if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close")) closePendingSheet();
    });
  }

  onEl("subpageFavBtn", "click", toggleCurrentPageFavorite);

  onEl("openHomeEditBtn", "click", openHomeEditSheet);
  var hLayer = $("homeEditSheet");
  if (hLayer) {
    hLayer.addEventListener("click", function (e) {
      if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close")) closeHomeEditSheet();
    });
  }
  onEl("homeQuickShowSwitch", "click", function () {
    var cfg = normalizeHomeConfig(state.homeConfig);
    cfg.showQuickActions = !cfg.showQuickActions;
    state.homeConfig = cfg;
    saveJsonPref(UI_HOME_CONFIG_KEY, cfg);
    applyHomeLayout();
    renderHomeEditSheetBody();
  });
  onEl("homeEditResetBtn", "click", function () {
    var def = defaultHomeConfig();
    state.homeConfig = def;
    saveJsonPref(UI_HOME_CONFIG_KEY, def);
    applyHomeLayout();
    renderHomeEditSheetBody();
    toast("已恢复默认首页排布");
  });

  onEl("themeComboSaveBtn", "click", function () {
    var inp = $("themeComboNameInput");
    var combo = captureCurrentThemeCombo(inp ? inp.value : "");
    var next = (Array.isArray(state.themeCombos) ? state.themeCombos : []).slice();
    next.unshift(combo);
    if (next.length > 8) next.length = 8;
    state.themeCombos = next;
    if (inp) inp.value = "";
    saveJsonPref(UI_THEME_COMBOS_KEY, next);
    renderThemeCombos();
    toast("已保存主题方案「" + combo.name + "」");
  });

  onEl("themeDefaultResetBtn", "click", function () {
    applyThemeCombo({
      name: "默认外观",
      uiStyle: "miuix",
      themeMode: "auto",
      amoledDark: "0",
      themePreset: "tempo_mint",
      subcardStyle: "pearl",
      accent: "#0ea8a6",
      fontScaleMode: "system",
      uiDensity: "expert",
      uiZoom: 100
    });
  });
}
