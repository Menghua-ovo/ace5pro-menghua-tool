/* 梦华萤律（Menghua Tempo）WebUI —— touch 模块（由 webroot-src 构建为 webroot/app.js） */
import { APP_ALIAS } from "./constants.js";
import { $, execAsync, getShellAppIcon, getShellFeatures, num, parseKV, sh } from "./bridge.js";
import { state } from "./state.js";
import { createInlineNotice, layerBackPush, layerBackRequestClose, popModalFocus, pushModalFocus, setSwitch, syncScrollLock, toast } from "./ui-core.js";

var iconLoadQueue = [];
var iconLoadRaf = 0;

function flushIconLoadQueue() {
  iconLoadRaf = 0;
  var batch = 6;
  while (batch > 0 && iconLoadQueue.length > 0) {
    batch--;
    var task = iconLoadQueue.shift();
    if (!task || !task.slot || !task.slot.isConnected) continue;
    var uri = getShellAppIcon(task.pkg);
    if (uri && uri.indexOf("data:image/") === 0) {
      task.slot.textContent = "";
      var img = document.createElement("img");
      img.className = "app-picker-icon";
      img.alt = "";
      img.decoding = "async";
      img.src = uri;
      task.slot.appendChild(img);
      task.slot.classList.add("has-img");
    }
  }
  if (iconLoadQueue.length > 0) {
    iconLoadRaf = requestAnimationFrame(flushIconLoadQueue);
  }
}

/* 在「萤律」App 内为应用行左侧挂载 28x28 真实彩色图标槽（分帧异步加载，管理器 WebUI 下零改动不渲染） */
export function attachAppIconSlot(hostRow, pkg, label) {
  if (!hostRow || !pkg) return null;
  var f = getShellFeatures();
  if (!f || !f.appIcons) return null;
  var slot = document.createElement("span");
  slot.className = "app-icon-slot";
  slot.setAttribute("aria-hidden", "true");
  var seed = String(label || pkg.split(".").pop() || "?").trim();
  slot.textContent = seed ? seed.slice(0, 1).toUpperCase() : "?";
  hostRow.appendChild(slot);
  iconLoadQueue.push({ slot: slot, pkg: pkg });
  if (!iconLoadRaf) {
    iconLoadRaf = requestAnimationFrame(flushIconLoadQueue);
  }
  return slot;
}

/* V3.0 阶段 E2：空态提示统一用 DOM API，禁止 HTML 字符串注入。 */
function setEmptyTip(box, text) {
  if (!box) return;
  box.textContent = "";
  var tip = document.createElement("div");
  tip.className = "sess-empty";
  tip.textContent = text;
  box.appendChild(tip);
}

export function renderTouchRate(rate, available, enabled) {
  var group = $("touchRateGroup");
  if (!group) return;
  var isPreset = rate === 120 || rate === 240 || rate === 360;
  var showCustom = state.touchCustomOpen || !isPreset;
  var btns = group.querySelectorAll("[data-touch-rate]");
  for (var i = 0; i < btns.length; i++) {
    var v = btns[i].getAttribute("data-touch-rate");
    var active = v === "custom" ? showCustom : (!showCustom && Number(v) === rate);
    btns[i].classList.toggle("active", active);
    btns[i].setAttribute("aria-pressed", active ? "true" : "false");
    btns[i].disabled = !available;
  }
  var row = $("touchCustomRow");
  if (row) row.hidden = !showCustom;
  var input = $("inTouchRate");
  if (input) {
    input.disabled = !available;
    if (document.activeElement !== input) input.value = String(rate);
  }
  var applyBtn = $("touchRateApplyBtn");
  if (applyBtn) applyBtn.disabled = !available;
  var cur = $("touchRateCurrent");
  if (cur) {
    if (!available) cur.textContent = "未检测到 touchHidlTest";
    else if (!enabled) cur.textContent = rate + "Hz（已关闭）";
    else cur.textContent = rate + "Hz";
  }
}

export function renderTouchAuto(d) {
  var on = d.CFG_TOUCH_AUTO_SWITCH === "1";
  setSwitch("touchAutoSwitch", on);
  var g = num(d.CFG_TOUCH_RATE_GLOBAL, num(d.CFG_TOUCH_RATE, 360));
  var cur = $("touchGlobalCurrent");
  if (cur) cur.textContent = on ? ("全局 " + g + "Hz") : "未启用";
  var grp = $("touchGlobalGroup");
  if (grp) {
    var btns = grp.querySelectorAll("[data-touch-global]");
    for (var i = 0; i < btns.length; i++) {
      var v = num(btns[i].getAttribute("data-touch-global"), 0);
      btns[i].classList.toggle("active", v === g);
    }
    grp.style.opacity = on ? "" : "0.5";
  }
  renderTouchRulesVisibility(on);
  updateTouchAutoState(on, num(state.touchRuleCount, 0), g);
}

/* 折叠条上的状态徽标：收起时也能看出当前配置 */
function updateTouchAutoState(on, ruleCount, globalRate) {
  var el = $("touchAutoState");
  if (!el) return;
  if (!on) {
    el.textContent = "关闭";
    el.className = "touch-auto-state off";
    return;
  }
  var parts = ["自动"];
  if (ruleCount > 0) parts.push(ruleCount + " 条规则");
  parts.push(globalRate + "Hz");
  el.textContent = parts.join(" · ");
  el.className = "touch-auto-state on";
}

function renderTouchRulesVisibility(autoOn) {
  var blk = $("touchRulesBlock");
  if (!blk) return;
  blk.style.opacity = autoOn ? "" : "0.55";
  blk.style.pointerEvents = autoOn ? "" : "none";
}

function renderTouchRules(kv) {
  var list = $("touchRulesList");
  var cnt = $("touchRulesCount");
  if (!list) return;
  var n = num(kv.RULE_COUNT, 0);
  state.touchRuleCount = n;
  if (cnt) cnt.textContent = n > 0 ? (n + " 条") : "暂无";
  if (state.status) {
    updateTouchAutoState(
      state.status.CFG_TOUCH_AUTO_SWITCH === "1", n,
      num(state.status.CFG_TOUCH_RATE_GLOBAL, num(state.status.CFG_TOUCH_RATE, 360)));
  }
  list.textContent = "";
  if (n === 0) {
    var p = document.createElement("p");
    p.className = "touch-tip";
    p.textContent = "暂无规则。点下方「选择应用」挑选（常见应用自动带名称，其他显示包名）。";
    list.appendChild(p);
    return;
  }
  for (var i = 1; i <= n; i++) {
    var pkg = kv["RULE_" + i + "_PKG"] || "";
    var rate = kv["RULE_" + i + "_RATE"] || "";
    if (!pkg) continue;
    var itemWrap = document.createElement("div");
    itemWrap.className = "touch-rule-item";
    itemWrap.setAttribute("data-rule-pkg", pkg);

    var row = document.createElement("div");
    row.className = "touch-rule-row";

    /* 物理热区分离：左侧独立编辑按钮（名称+包名+采样率）与右侧独立删除按钮（间隔 >= 8px，热区 >= 44x44px） */
    var mainBtn = document.createElement("button");
    mainBtn.type = "button";
    mainBtn.className = "touch-rule-main";
    var _al = (typeof appLabel === "function") ? appLabel(pkg) : "";
    mainBtn.setAttribute("aria-label", "编辑 " + (_al || pkg) + " 采样率（当前 " + rate + "Hz）");

    var textBox = document.createElement("span");
    textBox.className = "touch-rule-text";
    var titleEl = document.createElement("span");
    titleEl.className = "touch-rule-name";
    titleEl.textContent = _al || pkg;
    textBox.appendChild(titleEl);
    if (_al) {
      var pkgEl = document.createElement("span");
      pkgEl.className = "touch-rule-pkg";
      pkgEl.textContent = pkg;
      textBox.appendChild(pkgEl);
    }

    var badge = document.createElement("span");
    badge.className = "touch-rule-rate";
    badge.textContent = rate + "Hz";

    attachAppIconSlot(mainBtn, pkg, _al);
    mainBtn.appendChild(textBox);
    mainBtn.appendChild(badge);
    (function (p, r) {
      mainBtn.addEventListener("click", function () {
        openRuleEdit(p, r);
      });
    })(pkg, rate);

    var del = document.createElement("button");
    del.type = "button";
    del.className = "touch-rule-del";
    del.textContent = "删除";
    del.setAttribute("data-rule-del", pkg);
    del.setAttribute("aria-label", "删除 " + (_al || pkg) + " 触控规则");

    row.appendChild(mainBtn);
    row.appendChild(del);
    itemWrap.appendChild(row);

    /* 若此前删除失败，就近贴在该行下方展示原因与原行重试按钮，绝不虚删 */
    var errMsg = state.touchDelErrors && state.touchDelErrors[pkg];
    if (errMsg) {
      var errNotice = createInlineNotice("danger", "删除失败，规则仍保留：" + errMsg, {
        label: "重试",
        onClick: function () {}
      });
      errNotice.classList.add("touch-rule-error");
      var rBtn = errNotice.querySelector(".inline-notice__btn");
      if (rBtn) rBtn.setAttribute("data-rule-del-retry", pkg);
      itemWrap.appendChild(errNotice);
    }
    list.appendChild(itemWrap);
  }
}

export function setTouchRuleDeleteError(pkg, msg) {
  if (!pkg) return;
  if (!state.touchDelErrors) state.touchDelErrors = {};
  state.touchDelErrors[pkg] = String(msg || "操作未成功");
}

export function clearTouchRuleDeleteError(pkg) {
  if (!pkg || !state.touchDelErrors) return;
  delete state.touchDelErrors[pkg];
}

export function updateTouchSelectedPreview(pkg, label) {
  var el = $("touchRuleSelectedName");
  if (!el) return;
  var nm = String(label || "").trim();
  if (!nm && pkg) nm = appLabel(pkg);
  state.touchSelectedName = nm;
  if (nm && pkg) {
    el.textContent = "已选应用：" + nm + "（" + pkg + "）";
    el.hidden = false;
  } else {
    el.textContent = "";
    el.hidden = true;
  }
}

export async function loadTouchRules() {
  var res = await execAsync(sh("touch_rules list"));
  var kv = parseKV(res.out);
  renderTouchRules(kv);
  return kv;
}

export function appLabel(pkg) {
  if (!pkg) return "";
  /* 优先级：用户映射 app_names.conf > 内置别名表 */
  if (state.appNames && state.appNames[pkg]) return state.appNames[pkg];
  return APP_ALIAS[pkg] || "";
}

/* 读 app_names.conf（用户维护的应用名） */
export async function loadAppNames() {
  try {
    var res = await execAsync(sh("touch_names list"));
    var kv = parseKV(res.out);
    var n = num(kv.NAME_COUNT, 0);
    var map = {};
    for (var i = 1; i <= n; i++) {
      var p = kv["NAME_" + i + "_PKG"] || "";
      var v = kv["NAME_" + i + "_VAL"] || "";
      if (p) map[p] = v;
    }
    state.appNames = map;
    return map;
  } catch (e) {
    state.appNames = state.appNames || {};
    return state.appNames;
  }
}

/* 把名称写进 app_names.conf（选应用时自动记录一次，之后就有名字了） */
async function rememberAppName(pkg, name) {
  pkg = String(pkg || "").replace(/[\r\n]+/g, "").trim();
  name = String(name || "").replace(/[\r\n]+/g, "").trim();
  if (!pkg || !name) return;
  if (state.appNames && state.appNames[pkg] === name) return;
  try {
    await execAsync(sh("touch_names setname '" + pkg.replace(/'/g, "") + "' '" + name.replace(/'/g, "") + "'"));
    if (!state.appNames) state.appNames = {};
    state.appNames[pkg] = name;
  } catch (e) { /* 静默 */ }
}

/* 应用列表：不在前端缓存全量（30KB 会被 exec 截断），改为按关键词向后端要 */
async function fetchApps(keyword) {
  var kw = String(keyword || "").trim();
  var cmd = kw ? ("touch_apps '" + kw.replace(/'/g, "") + "' 80") : "touch_apps";
  var res = await execAsync(sh(cmd));
  var kv = parseKV(res.out);
  var n = num(kv.APP_COUNT, 0);
  var out = [];
  for (var i = 1; i <= n; i++) {
    var raw = String(kv["APP_" + i] || "").replace(/[\r\n]+/g, "");
    if (!raw) continue;
    var seg = raw.split("|");
    var pkg = String(seg[0] || "").replace(/[\r\n]+/g, "").trim();
    if (!pkg) continue;
    var label = String(seg[1] || "").replace(/[\r\n]+/g, "").trim();
    out.push({ pkg: pkg, label: label, sys: ((seg[2] || "3").trim() === "1") });
  }
  return out;
}

/* 中文别名 -> 包名（后端只认包名，中文关键词先在这里翻译成包名再补进结果） */
function aliasMatch(kw) {
  var out = [];
  if (!kw) return out;
  var k = kw.toLowerCase();
  for (var pkg in APP_ALIAS) {
    if (!APP_ALIAS.hasOwnProperty(pkg)) continue;
    if (APP_ALIAS[pkg].toLowerCase().indexOf(k) >= 0) out.push(pkg);
  }
  return out;
}

var APP_PICK_TARGET = "inTouchRulePkg";

function renderAppRows(list, keyword) {
  var box = $("appPickerList");
  if (!box) return;
  box.textContent = "";
  var kw = String(keyword || "").trim().toLowerCase();

  /* 中文别名命中项排前面 */
  var seen = {};
  var merged = [];
  /* 系统返回的结果（已带真实应用名），保持后端顺序 */
  for (var j = 0; j < list.length; j++) {
    var it = list[j];
    var pk = (typeof it === "string") ? it : it.pkg;
    if (!pk || seen[pk]) continue;
    seen[pk] = 1;
    merged.push({ pkg: pk, label: (typeof it === "string") ? "" : (it.label || ""), sys: (typeof it === "string") ? false : !!it.sys });
  }
  /* 别名表命中但后端没返回的，补到前面（中文搜索兜底） */
  var aliases = aliasMatch(kw);
  var front = [];
  for (var i = 0; i < aliases.length; i++) {
    if (!seen[aliases[i]]) { seen[aliases[i]] = 1; front.push({ pkg: aliases[i], label: appLabel(aliases[i]), sys: false }); }
  }
  merged = front.concat(merged);

  if (!merged.length) {
    var e = document.createElement("div");
    e.className = "sess-empty";
    e.textContent = kw ? "没有匹配的应用" : "没有可用的应用";
    box.appendChild(e);
    return;
  }

  for (var k = 0; k < merged.length; k++) {
    var item = merged[k];
    var p = item.pkg;
    var label = item.label || appLabel(p);
    var row = document.createElement("div");
    row.className = "app-picker-item";
    row.setAttribute("data-pkg", p);

    var nm = document.createElement("span");
    nm.className = "app-picker-name";
    nm.textContent = label || p.split(".").pop();

    var pg = document.createElement("span");
    pg.className = "app-picker-pkg";
    pg.textContent = p;

    attachAppIconSlot(row, p, label);
    row.appendChild(nm);
    row.appendChild(pg);
    row.addEventListener("click", function () {
      var pkg = this.getAttribute("data-pkg");
      var inp = $(APP_PICK_TARGET);
      if (inp) inp.value = pkg;
      var known = label || appLabel(pkg);
      if (known) rememberAppName(pkg, known);
      if (APP_PICK_TARGET === "inTouchRulePkg") {
        updateTouchSelectedPreview(pkg, known);
      }
      closeAppPicker();
      toast("已选择：" + (known ? (known + "（" + pkg + "）") : pkg));
    });
    box.appendChild(row);
  }
}


export function doAppSearch(kw) {
  var box = $("appPickerList");
  setEmptyTip(box, "搜索中…");
  fetchApps(kw).then(function (list) {
    renderAppRows(list, kw);
  }).catch(function () {
    setEmptyTip(box, "搜索失败");
  });
}

export function openAppPicker(targetId) {
  APP_PICK_TARGET = (typeof targetId === "string" && targetId) ? targetId : "inTouchRulePkg";
  var layer = $("appPickerSheet");
  if (!layer) return;
  var sheet = layer.querySelector(".mx-sheet");
  if (!sheet) return;
  var box = $("appPickerList");
  setEmptyTip(box, "加载中…");
  var inp = $("appPickerSearch");
  if (inp) inp.value = "";
  var wasHidden = layer.hidden;
  layer.classList.remove("is-open");
  sheet.classList.remove("is-in", "is-out");
  layer.hidden = false;
  if (wasHidden) layerBackPush("appPicker");
  if (typeof syncScrollLock === "function") syncScrollLock();
  pushModalFocus(layer);
  var started = false;
  function anim() {
    if (started) return;
    started = true;
    layer.classList.add("is-open");
    sheet.classList.add("is-in");
  }
  requestAnimationFrame(function () { requestAnimationFrame(anim); });
  setTimeout(anim, 32);
  doAppSearch("");
}

export function closeAppPicker() {
  var layer = $("appPickerSheet");
  if (!layer || layer.hidden) return;
  if (layerBackRequestClose("appPicker")) return;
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
    if (typeof syncScrollLock === "function") syncScrollLock();
  }, 240);
}

/* ---- 规则编辑 ---- */
export var RULE_EDIT = { pkg: "", rate: 0 };

function openRuleEdit(pkg, rate) {
  RULE_EDIT.pkg = pkg;
  RULE_EDIT.rate = num(rate, 120);
  var layer = $("ruleEditSheet");
  if (!layer) return;
  var sheet = layer.querySelector(".mx-sheet");
  if (!sheet) return;
  var t = $("ruleEditTitle");
  if (t) t.textContent = "修改采样率";
  var p = $("ruleEditPkg");
  if (p) p.textContent = (appLabel(pkg) ? appLabel(pkg) + " · " : "") + pkg;

  var grp = $("ruleEditRates");
  if (grp) {
    grp.textContent = "";
    var opts = [120, 180, 240, 300, 360];
    for (var i = 0; i < opts.length; i++) {
      (function (v) {
        var b = document.createElement("button");
        b.type = "button";
        b.className = "chip-btn" + (v === RULE_EDIT.rate ? " active" : "");
        b.textContent = v + "Hz";
        b.addEventListener("click", function () {
          RULE_EDIT.rate = v;
          var all = grp.querySelectorAll(".chip-btn");
          for (var k = 0; k < all.length; k++) all[k].classList.toggle("active", all[k] === b);
        });
        grp.appendChild(b);
      })(opts[i]);
    }
  }

  var wasHidden = layer.hidden;
  layer.classList.remove("is-open");
  sheet.classList.remove("is-in", "is-out");
  layer.hidden = false;
  if (wasHidden) layerBackPush("ruleEdit");
  if (typeof syncScrollLock === "function") syncScrollLock();
  pushModalFocus(layer);
  var started = false;
  function anim2() {
    if (started) return;
    started = true;
    layer.classList.add("is-open");
    sheet.classList.add("is-in");
  }
  requestAnimationFrame(function () { requestAnimationFrame(anim2); });
  setTimeout(anim2, 32);
}

export function closeRuleEdit() {
  var layer = $("ruleEditSheet");
  if (!layer || layer.hidden) return;
  if (layerBackRequestClose("ruleEdit")) return;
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
    if (typeof syncScrollLock === "function") syncScrollLock();
  }, 240);
}
