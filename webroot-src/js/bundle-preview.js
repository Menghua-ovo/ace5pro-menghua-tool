/* 梦华萤律（Menghua Tempo）WebUI —— bundle-preview 模块（V3.6.0 W2-B / F12）
 * 诊断包导出前清单预览、CSV 范围开关与问题复现手填模板（data-slot="bundle-preview"）。
 * 复现说明按「字符 <= 1500 且 UTF-8 字节 <= 1800」双重限长，稳留余量低于后端 2048 B 硬上限。
 */
import { $, execAsync, isCmdOk, parseKV, shArgs } from "./bridge.js";
import { toast } from "./ui-core.js";
import { formatStorageBytes } from "./v360-pure.js";
import {
  BUNDLE_REPRO_MAX_BYTES,
  BUNDLE_REPRO_MAX_CHARS,
  buildReproNote,
  encodeUtf8Base64,
  parseBundlePreviewKv,
  truncateReproNote
} from "./v360-w2-pure.js";

var previewLoaded = false;
var previewBusy = false;

function el(tag, cls, text) {
  var node = document.createElement(tag);
  if (cls) node.className = cls;
  if (text !== undefined && text !== null) node.textContent = text;
  return node;
}

function fieldValue(id) {
  var node = $(id);
  return node ? String(node.value || "") : "";
}

function currentRepro() {
  var note = buildReproNote({
    symptom: fieldValue("bundleReproSymptom"),
    charger: fieldValue("bundleReproCharger"),
    dtbo: fieldValue("bundleReproDtbo")
  });
  var r = truncateReproNote(note, BUNDLE_REPRO_MAX_CHARS, BUNDLE_REPRO_MAX_BYTES);
  return { text: r.text, truncated: r.truncated, chars: r.chars, bytes: r.bytes };
}

export function getBundleExportArgs() {
  var args = [];
  var csv = $("bundleCsvToggle");
  if (csv && !csv.checked) args.push("--no-csv");
  var repro = currentRepro();
  if (repro.text) args.push("--repro-b64", encodeUtf8Base64(repro.text));
  return args;
}

export function isBundleReproTruncated() {
  return currentRepro().truncated;
}

function updateReproCounter() {
  var counter = $("bundleReproCount");
  if (!counter) return;
  var repro = currentRepro();
  var text = "复现说明 " + repro.chars + " / " + BUNDLE_REPRO_MAX_CHARS + " 字符 · " +
    repro.bytes + " / " + BUNDLE_REPRO_MAX_BYTES + " 字节";
  if (repro.truncated) text += "（超出上限，导出时将自动截断）";
  counter.textContent = text;
  counter.classList.toggle("is-over", !!repro.truncated);
}

function renderPreview(data) {
  var summary = $("bundlePreviewSummary");
  if (summary) {
    summary.textContent = "拟打包 " + data.files + " 个文件 · 预估 " + formatStorageBytes(data.estBytes) +
      " · 充电记录 CSV " + data.csvCount + " 份";
  }
  var redact = $("bundlePreviewRedact");
  if (redact) {
    redact.textContent = "";
    for (var r = 0; r < data.redactRules.length; r++) {
      redact.appendChild(el("span", "chip bp-chip", "脱敏 · " + data.redactRules[r]));
    }
    if (!data.redactRules.length) redact.appendChild(el("span", "chip bp-chip", "脱敏规则未报告"));
  }
  var host = $("bundlePreviewList");
  if (!host) return;
  host.textContent = "";
  if (!data.items.length) {
    host.appendChild(el("div", "empty-tip", "清单为空：当前没有可打包的文件"));
    return;
  }
  for (var i = 0; i < data.items.length; i++) {
    var it = data.items[i];
    var row = el("div", "bp-row");
    row.appendChild(el("span", "bp-path", it.path));
    row.appendChild(el("span", "bp-cat", it.category || "—"));
    row.appendChild(el("span", "bp-size", formatStorageBytes(it.bytes)));
    host.appendChild(row);
  }
}

function renderPreviewUnsupported() {
  var summary = $("bundlePreviewSummary");
  if (summary) summary.textContent = "当前后端尚未提供诊断包预览（需升级带 diag_bundle_preview 的主控）；导出按钮仍可使用。";
  var redact = $("bundlePreviewRedact");
  if (redact) redact.textContent = "";
  var host = $("bundlePreviewList");
  if (host) {
    host.textContent = "";
    host.appendChild(el("div", "empty-tip", "无法读取导出清单预览"));
  }
}

export async function refreshBundlePreview() {
  if (previewBusy) return false;
  previewBusy = true;
  var btn = $("bundlePreviewBtn");
  if (btn) {
    btn.disabled = true;
    btn.textContent = "正在预览…";
  }
  try {
    var csv = $("bundleCsvToggle");
    var argv = ["diag_bundle_preview"];
    if (csv && !csv.checked) argv.push("--no-csv");
    var res = await execAsync(shArgs(argv), 20000);
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      renderPreviewUnsupported();
      return false;
    }
    previewLoaded = true;
    renderPreview(parseBundlePreviewKv(kv));
    return true;
  } catch (e) {
    renderPreviewUnsupported();
    return false;
  } finally {
    previewBusy = false;
    if (btn) {
      btn.disabled = false;
      btn.textContent = "预览导出清单";
    }
  }
}

export function bindBundlePreview() {
  var slot = document.querySelector('[data-slot="bundle-preview"]');
  if (!slot) return;
  slot.removeAttribute("hidden");
  var btn = $("bundlePreviewBtn");
  if (btn) btn.addEventListener("click", function () { refreshBundlePreview(); });
  var csv = $("bundleCsvToggle");
  if (csv) {
    csv.addEventListener("change", function () {
      updateReproCounter();
      if (previewLoaded) refreshBundlePreview();
    });
  }
  var ids = ["bundleReproSymptom", "bundleReproCharger", "bundleReproDtbo"];
  for (var i = 0; i < ids.length; i++) {
    var node = $(ids[i]);
    if (node) node.addEventListener("input", updateReproCounter);
  }
  updateReproCounter();
}
