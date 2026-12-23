/* 梦华 Ace 5 Pro 工具箱 WebUI —— tuning 模块（由 webroot-src 构建为 webroot/app.js） */
import { FORM_FIELDS } from "./constants.js";
import { $, execAsync, formatCmdError, isCmdOk, num, parseKV, sh } from "./bridge.js";
import { hooks, runtime, setBusy, state } from "./state.js";
import { setSwitch, toast } from "./ui-core.js";

export function readNumInput(id, label, scale) {
  var el = $(id);
  if (!el) return null;
  var raw = String(el.value || "").trim();
  if (!raw) {
    toast("请填写有效数值: " + label);
    return null;
  }
  var n = Number(raw);
  if (!isFinite(n)) {
    toast("数值格式无效: " + label);
    return null;
  }
  // 前端先按 min/max 预校验，避免无效值下发后端
  var mn = el.min !== "" ? Number(el.min) : NaN;
  var mx = el.max !== "" ? Number(el.max) : NaN;
  if (isFinite(mn) && n < mn) { toast(label + " 不能小于 " + el.min); try { el.focus(); } catch (e) {} return null; }
  if (isFinite(mx) && n > mx) { toast(label + " 不能大于 " + el.max); try { el.focus(); } catch (e) {} return null; }
  var val = Math.round(n * (scale || 1));
  if (!isFinite(val) || val < 0 || val > 1e9) {
    toast("数值超出允许范围: " + label);
    return null;
  }
  return val;
}

export function syncFsRecoverMax(warnMv) {
  var fsEl = $("inFsRecover");
  if (!fsEl) return;
  var w = num(warnMv, 4500);
  if (w < 4200 || w > 4580) w = 4500;
  fsEl.max = String(w);
}

export function fmtZramSize(mb) {
  var v = num(mb, 0) / 1024;
  if (!isFinite(v) || v <= 0) return "—";
  return (v >= 10 ? (Math.round(v * 10) / 10).toFixed(v % 1 ? 1 : 0) : v.toFixed(1)) + "G";
}

export function renderVolumeControls(d) {
  var cfg = Math.round(num(d.CFG_MEDIA_VOLUME_STEPS, 30));
  var active = Math.round(num(d.MEDIA_VOLUME_ACTIVE, 0));
  var managed = d.MEDIA_VOLUME_PROP_MANAGED === "1";
  var presets = [0, 30, 50];
  var isPreset = presets.indexOf(cfg) >= 0;
  var volName = cfg === 0 ? "原厂" : cfg === 30 ? "适中" : cfg === 50 ? "均衡" : cfg + " 阶";

  var btns = $("volumeStepsGroup") ? $("volumeStepsGroup").querySelectorAll(".chip-btn") : [];
  for (var i = 0; i < btns.length; i++) {
    var v = btns[i].getAttribute("data-vol-steps");
    var on = v === "custom" ? (!isPreset && cfg !== 0) : (String(cfg) === v);
    btns[i].classList.toggle("active", on);
  }
  if (state.volumeCustomOpen || (!isPreset && cfg !== 0)) {
    if (!state.volumeCustomOpen) state.volumeCustomOpen = true;
  }
  if ($("volumeCustomRow")) $("volumeCustomRow").hidden = !state.volumeCustomOpen;
  var inVol = $("inVolumeSteps");
  if (inVol && document.activeElement !== inVol && state.volumeCustomOpen) {
    inVol.value = cfg >= 5 ? String(cfg) : "";
  }
  if ($("volumeCurrent")) {
    $("volumeCurrent").textContent = active > 0 ? ("当前系统 " + active + " 阶") : "当前系统未知";
  }
  if ($("volumePill")) {
    var pill = $("volumePill");
    pill.className = "badge";
    if (cfg === 0) {
      pill.textContent = "原厂";
    } else if (active === cfg && managed) {
      pill.textContent = volName + " · 已生效";
    } else if (active > 0) {
      pill.textContent = "待重启 · 当前 " + active + " 阶";
    } else {
      pill.textContent = volName + " · 待重启";
    }
  }
  if ($("volumeTip")) {
    if (cfg === 0) {
      $("volumeTip").textContent = "当前为原厂：不做修改（不写 system.prop），沿用系统默认 15 阶；选择下方档位即由模块接管。";
    } else if (active === cfg && managed) {
      $("volumeTip").textContent = "已生效：" + (cfg === 30 || cfg === 50 ? volName + "（" + cfg + " 阶）" : "总档位 " + cfg) + "，系统属性 ro.config.media_vol_steps=" + (cfg - 1) + "。修改后需重启才会切换。";
    } else {
      $("volumeTip").textContent = "已保存为 " + (cfg === 30 || cfg === 50 ? volName + "（" + cfg + " 阶）" : cfg + " 阶") + "（写入属性值 " + (cfg - 1) + "），重启后生效；当前系统仍为 " + (active > 0 ? active + " 阶" : "未知") + "。";
    }
  }
}

export function renderZramControls(d) {
  var en = d.CFG_ZRAM_ENABLE === "1";
  var supported = d.ZRAM_SUPPORTED === "1";
  var size = Math.round(num(d.CFG_ZRAM_SIZE_MB, 16384));
  var active = d.ZRAM_ACTIVE === "1";
  var managed = d.ZRAM_MANAGED === "1";
  var activeMb = Math.round(num(d.ZRAM_SIZE_ACTIVE_MB, 0));
  var activeAlgo = String(d.ZRAM_ALGO_ACTIVE || "");
  var cfgAlgo = String(d.CFG_ZRAM_ALGO || "zstd");
  var presets = [10240, 12288, 16384, 20480, 24576];
  var isPreset = presets.indexOf(size) >= 0;

  setSwitch("zramSwitch", en);
  if ($("zramSwitch")) $("zramSwitch").disabled = !supported;
  if (!isPreset) state.zramCustomOpen = true;
  if ($("zramCustomRow")) $("zramCustomRow").hidden = !state.zramCustomOpen;
  var inSize = $("inZramSize");
  if (inSize && document.activeElement !== inSize && state.zramCustomOpen) {
    inSize.value = size >= 256 ? String(size) : "";
  }

  var btns = $("zramSizeGroup") ? $("zramSizeGroup").querySelectorAll(".chip-btn") : [];
  for (var i = 0; i < btns.length; i++) {
    var v = btns[i].getAttribute("data-zram-mb");
    var on = v === "custom" ? !isPreset : (String(size) === v);
    btns[i].classList.toggle("active", on);
  }
  if ($("zramSizeCurrent")) {
    $("zramSizeCurrent").textContent = size + " MB · " + fmtZramSize(size);
  }
  if ($("zramNodePill")) {
    var np = $("zramNodePill");
    np.className = "node-pill";
    if (!supported) {
      np.classList.add("offline");
      np.textContent = "内核不支持";
    } else if (!en) {
      np.classList.add("offline");
      np.textContent = "已关闭";
    } else if (active && managed) {
      np.classList.add("ok");
      np.textContent = "运行中";
    } else {
      np.classList.add("warn");
      np.textContent = "等待应用";
    }
  }
  if ($("zramPill")) {
    var zp = $("zramPill");
    zp.className = "badge";
    if (!supported) {
      zp.textContent = "不可用";
    } else if (!en) {
      zp.textContent = active ? ("未接管 · 当前 " + fmtZramSize(activeMb)) : "已关闭";
    } else if (active && managed) {
      zp.textContent = fmtZramSize(activeMb) + " · " + (activeAlgo || "—");
    } else {
      zp.textContent = "已启用 · 待应用";
    }
  }

  // 算法下拉：仅在列表变化时重建，避免轮询打断展开
  var algos = String(d.ZRAM_AVAILABLE_ALGOS || "").trim().split(/\s+/).filter(Boolean);
  var sig = algos.join(",") + "|" + cfgAlgo;
  var sel = $("zramAlgoSelect");
  if (sel && sig !== state.zramAlgoSig) {
    state.zramAlgoSig = sig;
    sel.textContent = "";
    var seen = {};
    for (var ai = 0; ai < algos.length; ai++) {
      if (seen[algos[ai]]) continue;
      seen[algos[ai]] = 1;
      var opt = document.createElement("option");
      opt.value = algos[ai];
      opt.textContent = algos[ai] + (algos[ai] === activeAlgo ? "（当前）" : "");
      sel.appendChild(opt);
    }
    if (!seen[cfgAlgo]) {
      var opt2 = document.createElement("option");
      opt2.value = cfgAlgo;
      opt2.textContent = cfgAlgo + "（配置值 · 本机不支持时自动回退）";
      sel.appendChild(opt2);
      seen[cfgAlgo] = 1;
    }
    if (!sel.options.length) {
      var opt3 = document.createElement("option");
      opt3.value = cfgAlgo;
      opt3.textContent = cfgAlgo;
      sel.appendChild(opt3);
    }
    sel.value = cfgAlgo;
  } else if (sel && sel.value !== cfgAlgo) {
    sel.value = cfgAlgo;
  }
  if ($("zramAlgoTip")) {
    if (!supported) {
      $("zramAlgoTip").textContent = "未检测到 zram0 或内核未启用 ZRAM，无法读取压缩算法列表。";
    } else {
      var listTxt = algos.length ? algos.join(" · ") : "读取失败";
      var runTxt = active ? ("当前运行 " + (activeAlgo || "—") + " / " + fmtZramSize(activeMb)) : "当前未挂载 swap";
      $("zramAlgoTip").textContent = "本机内核支持：" + listTxt + "；" + runTxt + "。配置值不可用时会自动回退。";
    }
  }
}

/* 亮屏快充：只管开关与输入框可用性；数值由 Tab2 统一回填/保存机制处理 */
export function renderBrightCap(d) {
  var on = d.CFG_BRIGHT_SCREEN_CAP_ENABLE === "1";
  setSwitch("brightCapSwitch", on);
  var a1 = $("inBrightCapMax"); if (a1) a1.disabled = !on;
  var a2 = $("inScreenOffCap"); if (a2) a2.disabled = !on;
  var blk = $("brightCapBlock");
  if (blk) { blk.style.opacity = on ? "" : "0.55"; blk.style.pointerEvents = on ? "" : "none"; }
}

// 解容建议：按电量计健康度给出关机电压参考，仅提示不写配置
export function jierongAdviceText(d) {
  var soh = num(d.HEALTH_SOH, num(d.BATT_SOH, 0));
  if (!(soh > 0)) return "";
  var termEn = d.CFG_SHUTDOWN_TERM_ENABLE === "1";
  if (soh < 80) {
    return "电量计健康度 " + Math.round(soh) + "%，电池老化明显：建议软件关机电压不低于 2900mV，并保持「电量计截止电压」原厂（关闭高级开关）。";
  }
  if (soh < 90) {
    return "电量计健康度 " + Math.round(soh) + "%：建议软件关机电压 2800–2900mV，不建议低于 2800mV" + (termEn ? "；如非必要，关闭「电量计截止电压」高级开关更稳妥。" : "。");
  }
  return "电量计健康度 " + Math.round(soh) + "%，状态良好：2800mV 为常用推荐值，仍不建议低于 2800mV。";
}

function formatFieldValue(intVal, scale) {
  return scale === 10 ? (intVal / 10).toFixed(1) : String(intVal);
}

export function fillTuningForm(d) {
  var baseline = {};
  for (var i = 0; i < FORM_FIELDS.length; i++) {
    var f = FORM_FIELDS[i];
    var confKey = f[0], inputId = f[1], scale = f[3], defVal = f[4];
    var intVal = Math.round(num(d["CFG_" + confKey], defVal));
    baseline[confKey] = intVal;
    var el = $(inputId);
    if (el) el.value = formatFieldValue(intVal, scale);
  }
  state.formBaseline = baseline;
  syncFsRecoverMax(baseline.WARN_ZONE);
  setDirty(false);
}

export function restoreAllFieldsFromBaseline() {
  var base = state.formBaseline;
  if (!base) return;
  for (var i = 0; i < FORM_FIELDS.length; i++) {
    var f = FORM_FIELDS[i];
    var el = $(f[1]);
    if (el && base[f[0]] !== undefined) {
      el.value = formatFieldValue(base[f[0]], f[3]);
    }
  }
  syncFsRecoverMax(base.WARN_ZONE);
}

function syncBaselineFromPairs(pairs) {
  if (!pairs || !pairs.length) return;
  var kvMap = {};
  for (var i = 0; i < pairs.length; i++) {
    var eq = pairs[i].indexOf("=");
    if (eq > 0) kvMap[pairs[i].slice(0, eq)] = pairs[i].slice(eq + 1);
  }
  if (state.status) {
    for (var k in kvMap) {
      if (kvMap.hasOwnProperty(k)) state.status["CFG_" + k] = kvMap[k];
    }
  }
  if (!state.formBaseline) return;
  for (var j = 0; j < FORM_FIELDS.length; j++) {
    var f = FORM_FIELDS[j];
    var confKey = f[0];
    if (kvMap.hasOwnProperty(confKey)) {
      state.formBaseline[confKey] = Math.round(num(kvMap[confKey], f[4]));
    }
  }
  if (kvMap.hasOwnProperty("WARN_ZONE")) {
    syncFsRecoverMax(state.formBaseline.WARN_ZONE);
  }
}

export function restoreHvFieldsFromBaseline() {
  var base = state.formBaseline;
  if (!base) return;
  for (var i = 0; i < FORM_FIELDS.length; i++) {
    var f = FORM_FIELDS[i];
    if (!f[5]) continue;
    var el = $(f[1]);
    if (el && base[f[0]] !== undefined) {
      el.value = formatFieldValue(base[f[0]], f[3]);
    }
  }
  syncFsRecoverMax(base.WARN_ZONE);
}

export function isFormDirty() {
  var base = state.formBaseline;
  if (!base) return false;
  for (var i = 0; i < FORM_FIELDS.length; i++) {
    var f = FORM_FIELDS[i];
    if (f[5] && !state.hvUnlocked) continue;
    var el = $(f[1]);
    if (!el) continue;
    var raw = String(el.value || "").trim();
    if (!raw) return true;
    var n = Number(raw);
    if (!isFinite(n)) return true;
    var curInt = Math.round(n * f[3]);
    if (curInt !== base[f[0]]) return true;
  }
  return false;
}

export function setDirty(on) {
  state.dirty = !!on;
  $("saveBar").classList.toggle("dirty", !!on);
  $("dirtyText").textContent = on ? "有未保存的参数更改" : "参数已同步";
  $("discardBtn").disabled = !on;
  $("saveConfBtn").disabled = !on;
}

export async function applyConfPairs(pairs, opts) {
  opts = opts || {};
  if (!opts.quiet) setBusy(true);
  runtime.mutationGen++;
  try {
    var quotedPairs = [];
    for (var pi = 0; pi < pairs.length; pi++) {
      if (!/^[A-Z][A-Z0-9_]*=[A-Za-z0-9_-]+$/.test(pairs[pi])) {
        toast("无效的参数格式: " + pairs[pi]);
        if (opts.onRollback) opts.onRollback();
        return false;
      }
      quotedPairs.push("'" + pairs[pi] + "'");
    }
    var res = await execAsync(sh("set_conf " + quotedPairs.join(" ")));
    var kv = parseKV(res.out);
    if (isCmdOk(res, kv)) {
      syncBaselineFromPairs(pairs);
      if (opts.successMsg) {
        toast(opts.successMsg);
      } else if (kv.VOLUME_REBOOT_REQUIRED === "1" || kv.ZRAM_CHANGED === "1") {
        var msgs = [];
        if (kv.VOLUME_REBOOT_REQUIRED === "1") {
          msgs.push("媒体音量档位已保存，重启后生效");
        }
        if (kv.ZRAM_CHANGED === "1") {
          if (kv.ZRAM_APPLY_RC === "0") {
            var zmsg = "ZRAM 已立即应用：" + fmtZramSize(kv.ZRAM_APPLIED_MB) + " · " + (kv.ZRAM_APPLIED_ALGO || "—");
            if (kv.ZRAM_FALLBACK === "1") zmsg += "（配置算法不可用，已自动回退）";
            msgs.push(zmsg);
          } else {
            msgs.push("ZRAM 配置已保存，但立即应用失败（rc=" + (kv.ZRAM_APPLY_RC || "?") + "），重启后将重试");
          }
        }
        toast(msgs.join("；"));
      } else if (kv.DEFERRED_HIGH_TEMP === "1") {
        toast("配置已保存；当前处于高温退回原厂状态，降温恢复后自动生效");
      } else if (kv.REPLUG_REQUIRED === "1") {
        toast("配置已保存，请物理重新拔插充电器使其生效");
      } else {
        toast("配置已应用并生效");
      }
      if (!opts.keepDirty) setDirty(isFormDirty());
      await hooks.loadStatus(true);
      return true;
    } else {
      toast(formatCmdError(res, kv, "保存失败"));
      if (opts.onRollback) opts.onRollback();
      if (opts.revertOnFail) await hooks.loadStatus(true);
      return false;
    }
  } finally {
    if (!opts.quiet) setBusy(false);
  }
}
