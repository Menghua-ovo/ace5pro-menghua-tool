/* 梦华萤律（Menghua Tempo）WebUI —— storage 模块（V3.6.0 W1-B / N06）
 * 诊断页「日志、诊断包与维护重置」子页的本地存储占用统计与按预算清理。
 * 约束：零 HTML 字符串注入；清理必须二次确认；命令不可用时优雅降级为"当前后端不支持"，零报错。
 */
import { $, execAsync, formatCmdError, isCmdOk, num, parseKV, sh } from "./bridge.js";
import { hooks, setBusy, state } from "./state.js";
import { openModal, toast } from "./ui-core.js";
import { formatStorageBytes, storageBudgetPercent } from "./v360-pure.js";

var storageBusy = false;

function setStat(id, text) {
  var el = $(id);
  if (el) el.textContent = text;
}

export function renderStorageStats(kv) {
  kv = kv || {};
  var over = kv.OVER_BUDGET === "1";
  var budgetMb = num(kv.CFG_LOG_BUDGET_MB, 0);
  var maxFiles = num(kv.CFG_CSV_MAX_FILES, 0);
  setStat("storageCsvStat", (num(kv.CSV_COUNT, 0) + " 份 · " + formatStorageBytes(num(kv.CSV_BYTES, 0))));
  setStat("storageLogStat", formatStorageBytes(num(kv.LOG_BYTES, 0)));
  setStat("storageExportStat", (num(kv.EXPORT_COUNT, 0) + " 份 · " + formatStorageBytes(num(kv.EXPORT_BYTES, 0))));
  setStat("storageTotalStat", formatStorageBytes(num(kv.TOTAL_BYTES, 0)));

  var fill = $("storageBudgetFill");
  var pct = storageBudgetPercent(num(kv.TOTAL_BYTES, 0), budgetMb);
  if (fill) fill.style.width = pct + "%";
  var bar = $("storageBudgetBar");
  if (bar) bar.classList.toggle("is-over", over);
  var tip = $("storageBudgetTip");
  if (tip) {
    var bits = [];
    if (budgetMb > 0) bits.push("日志预算 " + budgetMb + " MB");
    if (maxFiles > 0) bits.push("会话保留上限 " + maxFiles + " 份");
    if (bits.length) bits.push(over ? "已超出预算，可一键清理旧文件" : "当前在预算内");
    tip.textContent = bits.length ? bits.join(" · ") : "预算未配置";
  }
  var pruneBtn = $("storagePruneBtn");
  if (pruneBtn) pruneBtn.disabled = false;
}

export function renderStorageUnsupported() {
  setStat("storageCsvStat", "—");
  setStat("storageLogStat", "—");
  setStat("storageExportStat", "—");
  setStat("storageTotalStat", "—");
  var fill = $("storageBudgetFill");
  if (fill) fill.style.width = "0%";
  var tip = $("storageBudgetTip");
  if (tip) tip.textContent = "当前后端尚未提供存储统计（需升级到带 storage_stats 的主控）";
  var pruneBtn = $("storagePruneBtn");
  if (pruneBtn) pruneBtn.disabled = true;
}

export async function loadStorageStats() {
  var res = await execAsync(sh("storage_stats"), 12000);
  var kv = parseKV(res.out);
  if (!isCmdOk(res, kv)) {
    renderStorageUnsupported();
    return false;
  }
  renderStorageStats(kv);
  return true;
}

function doPrune() {
  if (storageBusy) { toast("存储清理正在执行，请稍候再试"); return; }
  openModal(
    "按预算清理旧文件",
    "将按修改时间由旧到新清理超出预算的历史充电 CSV 与导出压缩包；当前会话、配置、备份与备注文件不会被触碰。是否继续？",
    function () {
      if (storageBusy) return;
      storageBusy = true;
      setBusy(true);
      (async function () {
        try {
          var res = await execAsync(sh("storage_prune"), 25000);
          var kv = parseKV(res.out);
          if (!isCmdOk(res, kv)) {
            toast(formatCmdError(res, kv, "清理旧文件失败"));
            return;
          }
          var prunedCsv = num(kv.PRUNED_CSV, 0);
          var prunedExp = num(kv.PRUNED_EXPORT, 0);
          var freed = formatStorageBytes(num(kv.FREED_BYTES, 0));
          toast("已清理 CSV " + prunedCsv + " 份、导出包 " + prunedExp + " 份，释放 " + freed);
          await loadStorageStats();
          if (typeof hooks.loadDiag === "function") {
            try { await hooks.loadDiag(false); } catch (e) {}
          }
        } finally {
          storageBusy = false;
          setBusy(false);
        }
      })();
    },
    { confirmText: "开始清理", cancelText: "取消", confirmDanger: true }
  );
}

export function bindStorage() {
  var refreshBtn = $("storageRefreshBtn");
  if (refreshBtn) refreshBtn.addEventListener("click", function () { loadStorageStats(); });
  var pruneBtn = $("storagePruneBtn");
  if (pruneBtn) pruneBtn.addEventListener("click", function () {
    if (state.busy) return;
    doPrune();
  });
}
