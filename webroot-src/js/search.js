/* 梦华萤律（Menghua Tempo）WebUI —— search 模块（V3.4.0 阶段 5D：全局秒搜直达）
 * 基于 registry.js 索引全部 20 个二级页与核心设置项（白话名 / 技术名 / 别名 / 缩写），零硬编码散落搜索表。
 */
import { $, onEl } from "./bridge.js";
import { getPageMeta, searchRegistry, suggestSearchTerms } from "./registry.js";
import { state } from "./state.js";
import { confirmLeaveIfDirty, exitSubpageQuiet, isSubpageOpen, openSubpage } from "./subpages.js";
import { setThemeSection } from "./wallpaper.js";
import { layerBackPush, layerBackRequestClose, popModalFocus, pushModalFocus, switchTab, syncScrollLock } from "./ui-core.js";

var TAB_LABELS = {
  overview: "状态",
  charging: "充电",
  features: "功能",
  diag: "诊断",
  settings: "设置"
};

var searchBusy = false;
var searchTimer = null;

function highlightTargetElement(elId) {
  if (!elId) return;
  setTimeout(function () {
    var el = $(elId);
    if (!el) return;
    var themePane = el.closest && el.closest("[data-theme-pane]");
    if (themePane) {
      setThemeSection(themePane.getAttribute("data-theme-pane"));
    }
    for (var anc = el; anc; anc = anc.parentElement) {
      if (anc.tagName === "DETAILS" && anc.open === false) anc.open = true;
    }
    var row = (el.closest && (el.closest(".gesture-row") || el.closest(".gesture-zoom-block") || el.closest(".miuix-row") || el.closest(".field") || el.closest(".setting-block") || el.closest(".miuix-card"))) || el;
    try { row.scrollIntoView({ block: "center", behavior: "smooth" }); } catch (e) {}
    row.classList.remove("search-hit-pulse");
    void row.offsetWidth;
    row.classList.add("search-hit-pulse");
    setTimeout(function () { row.classList.remove("search-hit-pulse"); }, 1800);
  }, 240);
}

function jumpToSearchResult(item) {
  closeSearchSheet();
  if (!item || !item.pageId) return;
  var proceed = function () {
    if (!openSubpage(item.pageId)) {
      if (isSubpageOpen()) exitSubpageQuiet();
      switchTab(item.pageId);
    }
    if (item.targetElId) {
      highlightTargetElement(item.targetElId);
    }
  };
  if (isSubpageOpen() && state.dirty) confirmLeaveIfDirty(proceed);
  else proceed();
}

function renderSearchSuggestions(container, terms) {
  var wrap = document.createElement("div");
  wrap.className = "search-suggest-chips";
  for (var i = 0; i < terms.length; i++) {
    var btn = document.createElement("button");
    btn.type = "button";
    btn.className = "chip-btn";
    btn.textContent = terms[i];
    btn.addEventListener("click", (function (word) {
      return function () {
        var inp = $("globalSearchInput");
        if (inp) {
          inp.value = word;
          renderSearchResults(word);
          try { inp.focus(); } catch (e) {}
        }
      };
    })(terms[i]));
    wrap.appendChild(btn);
  }
  container.appendChild(wrap);
}

function renderSearchResults(query) {
  var list = $("globalSearchResults");
  if (!list) return;
  list.textContent = "";
  var q = String(query == null ? "" : query).trim();

  // 空输入时优先展示已收藏常用功能 + 热门直达词
  if (!q) {
    var favs = Array.isArray(state.favorites) ? state.favorites : [];
    if (favs.length > 0) {
      var favHead = document.createElement("div");
      favHead.className = "search-sec-label";
      favHead.textContent = "已收藏常用功能";
      list.appendChild(favHead);
      for (var fi = 0; fi < favs.length; fi++) {
        var pm = getPageMeta(favs[fi]);
        if (!pm) continue;
        var fBtn = document.createElement("button");
        fBtn.type = "button";
        fBtn.className = "search-res-row";
        var fMain = document.createElement("span");
        fMain.className = "search-res-main";
        var fTitle = document.createElement("b");
        fTitle.textContent = "★ " + pm.title;
        var fSub = document.createElement("small");
        fSub.textContent = (TAB_LABELS[pm.tab] || pm.tab) + " › " + pm.shortHint;
        fMain.appendChild(fTitle);
        fMain.appendChild(fSub);
        fBtn.appendChild(fMain);
        fBtn.addEventListener("click", (function (pid) {
          return function () { jumpToSearchResult({ pageId: pid }); };
        })(pm.id));
        list.appendChild(fBtn);
      }
    }

    var sugHead = document.createElement("div");
    sugHead.className = "search-sec-label";
    sugHead.textContent = "快速直达关键词";
    list.appendChild(sugHead);
    renderSearchSuggestions(list, suggestSearchTerms(""));

    var tip = document.createElement("p");
    tip.className = "touch-tip";
    tip.textContent = "支持搜中文白话（电流、旁路、夜间、压缩、健康度）与技术缩写（ICL / FCC / 144 / Qmax / KMI）。";
    list.appendChild(tip);
    return;
  }

  var hits = searchRegistry(q, { deviceStatus: state.status || null });
  if (!hits.length) {
    var empty = document.createElement("div");
    empty.className = "search-empty";
    var ep = document.createElement("p");
    ep.textContent = "未找到与「" + q + "」匹配的页面或设置项，可试试相近词：";
    empty.appendChild(ep);
    renderSearchSuggestions(empty, suggestSearchTerms(q));
    list.appendChild(empty);
    return;
  }

  var shown = hits.slice(0, 24);
  for (var i = 0; i < shown.length; i++) {
    var item = shown[i];
    var pageMeta = getPageMeta(item.pageId);
    var tabName = pageMeta ? (TAB_LABELS[pageMeta.tab] || pageMeta.tab) : "";
    var pathTxt = item.kind === "page"
      ? (tabName + " › 二级页")
      : (tabName + " › " + (pageMeta ? pageMeta.title : item.pageId));

    var btn = document.createElement("button");
    btn.type = "button";
    btn.className = "search-res-row";

    var main = document.createElement("span");
    main.className = "search-res-main";
    var title = document.createElement("b");
    title.textContent = item.title;
    var sub = document.createElement("small");
    sub.textContent = pathTxt + (item.techName ? (" · " + item.techName) : "");
    main.appendChild(title);
    main.appendChild(sub);

    var tag = document.createElement("span");
    tag.className = "search-res-tag";
    tag.textContent = item.kind === "page" ? "页面" : "设置项";

    btn.appendChild(main);
    btn.appendChild(tag);
    btn.addEventListener("click", (function (target) {
      return function () { jumpToSearchResult(target); };
    })(item));
    list.appendChild(btn);
  }
}

export function openSearchSheet() {
  var layer = $("searchSheet");
  if (!layer || searchBusy) return;
  var sheet = layer.querySelector(".mx-sheet");
  if (!sheet) return;
  if (searchTimer) { clearTimeout(searchTimer); searchTimer = null; }
  var wasHidden = layer.hidden;
  layer.classList.remove("is-open");
  sheet.classList.remove("is-in", "is-out");
  layer.hidden = false;
  if (wasHidden) layerBackPush("searchSheet");
  syncScrollLock();
  pushModalFocus(layer);
  var inp = $("globalSearchInput");
  if (inp) inp.value = "";
  renderSearchResults("");
  var started = false;
  function startAnim() {
    if (started) return;
    started = true;
    layer.classList.add("is-open");
    sheet.classList.add("is-in");
    if (inp) {
      try { inp.focus(); } catch (e) {}
    }
  }
  requestAnimationFrame(function () { requestAnimationFrame(startAnim); });
  searchTimer = setTimeout(startAnim, 32);
}

export function closeSearchSheet() {
  var layer = $("searchSheet");
  if (!layer || layer.hidden || searchBusy) return;
  if (layerBackRequestClose("searchSheet")) return;
  searchBusy = true;
  if (searchTimer) { clearTimeout(searchTimer); searchTimer = null; }
  var sheet = layer.querySelector(".mx-sheet");
  if (sheet) {
    sheet.classList.remove("is-in");
    sheet.classList.add("is-out");
  }
  layer.classList.remove("is-open");
  setTimeout(function () {
    layer.hidden = true;
    if (sheet) sheet.classList.remove("is-out");
    searchBusy = false;
    popModalFocus(layer);
    syncScrollLock();
  }, 240);
}

export function bindGlobalSearch() {
  onEl("btnGlobalSearch", "click", openSearchSheet);
  onEl("globalSearchInput", "input", function () {
    renderSearchResults(this.value);
  });
  var layer = $("searchSheet");
  if (layer) {
    layer.addEventListener("click", function (e) {
      if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close")) {
        closeSearchSheet();
      }
    });
  }
}
