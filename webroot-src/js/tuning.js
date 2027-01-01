/* 梦华萤律（Menghua Tempo）WebUI —— tuning 模块（由 webroot-src 构建为 webroot/app.js） */
import { DISPLAY_OC_SKIP_TEXT, FORM_FIELDS, SHELL_INJECT_STATE_TEXT, parseHzCsv, parsePpsUnlockStat } from "./constants.js";
import { $, enqueueMutation, execAsync, formatCmdError, isCmdOk, num, parseKV, readShellClipboard, sh, shQuote } from "./bridge.js";
import { hooks, runtime, setBusy, state } from "./state.js";
import { createInlineNotice, layerBackPush, layerBackRequestClose, openModal, popModalFocus, pushModalFocus, setFieldDraftDiff, setFieldError, setSwitch, syncBottomSafePad, syncScrollLock, toast } from "./ui-core.js";
import { buildPresetChanges, matchPreset, presetById, validatePreset } from "./presets.js";
import { SHARE_FIELD_RULES, collectShareValues, encodeShareValues, formatShareValue, parseShareCode, summarizeShareValues } from "./sharecode.js";
import { applyTimingLabel, getSettingMeta } from "./registry.js";
import { appChargeProfileLabel, effectiveChargeLimitInfo, formatMiB, formatNightWindowSummary, formatZramRatio, isValidConfPair, lz4kdsBlockReasonText, nightHoldSocError, pdWiredBoostViewState, pps55wViewState, protoPresetLabel, shellInjectNodeText, summarizeWriteOutcome, volumePendingState, zramLz4kdsState, zramSelftestItemState, zramSelftestState } from "./strategy.js";
import { appLabel, attachAppIconSlot } from "./touch.js";

/* V3.0 阶段 E2：关键封顶/壳温字段的 JS 越界边界（不依赖 HTML min/max 属性）。 */
export var FORM_LIMITS = {
  UFCS_CAP_MAX: { min: 500, max: 13700 },
  PPS_CAP_MAX: { min: 500, max: 6000 },
  SVOOC_CAP_MAX: { min: 500, max: 12700 },
  ENGAGE_MAX_TEMP: { min: 350, max: 495 },
  ENGAGE_RESUME_TEMP: { min: 300, max: 494 },
  FULL_HOOK_MAX_TEMP: { min: 300, max: 495 },
  GAUGE_SHUTDOWN_VOLTAGE: { min: 2600, max: 3100 },
  GAUGE_TERM_VOLTAGE: { min: 2600, max: 3100 },
  SHELL_TEMP_INJECT_VAL: { min: 350, max: 450 },
  DISPLAY_OC_DELAY_MS: { min: 200, max: 3000 },
  DISPLAY_OC_STEP_GAP_MS: { min: 50, max: 1000 },
  CHARGE_LIMIT_SOC: { min: 70, max: 95 },
  CHARGE_LIMIT_HYST: { min: 1, max: 10 },
  NIGHT_THERMAL_TARGET: { min: 300, max: 500 },
  NIGHT_CAP_MAX: { min: 0, max: 9100 },
  NIGHT_HOLD_SOC: { min: 0, max: 95 },
  APP_CHARGE_GENTLE_THERMAL: { min: 300, max: 500 },
  APP_CHARGE_CAP_MA: { min: 1000, max: 9100 },
  APP_CHARGE_BYPASS_MIN_SOC: { min: 10, max: 90 },
  PD_WIRED_ICL_MA: { min: 1000, max: 3000 },
  PD_WIRED_FCC_MA: { min: 1000, max: 4500 },
  CSV_MAX_FILES: { min: 10, max: 500 },
  LOG_BUDGET_MB: { min: 5, max: 200 }
};

export function readNumInput(id, label, scale, confKey) {
  var el = $(id);
  if (!el) return null;
  var failField = function (msg) {
    setFieldError(el, msg);
    toast(msg);
    try { el.scrollIntoView({ block: "center", behavior: "smooth" }); } catch (e) {}
    try { el.focus(); } catch (e2) {}
    return null;
  };
  var raw = String(el.value || "").trim();
  if (!raw) return failField("请填写有效数值: " + label);
  var n = Number(raw);
  if (!isFinite(n)) return failField("数值格式无效: " + label);
  var val = Math.round(n * (scale || 1));
  if (!isFinite(val) || val < 0 || val > 1e9) return failField("数值超出允许范围: " + label);
  if (confKey === "NIGHT_HOLD_SOC") {
    var hyEl = $("inChargeLimitHyst");
    var hyRaw = hyEl ? String(hyEl.value || "").trim() : "";
    var hyNum = hyRaw !== "" ? Number(hyRaw) : Number(state.status && state.status.CFG_CHARGE_LIMIT_HYST);
    if (!isFinite(hyNum)) hyNum = 3;
    var nhErr = nightHoldSocError(n, hyNum);
    if (nhErr) return failField(nhErr);
    setFieldError(el, "");
    return val;
  }
  var lim = confKey && FORM_LIMITS[confKey];
  if (lim) {
    if (val < lim.min || val > lim.max) {
      var rangeTxt = (scale === 10)
        ? ((lim.min / 10).toFixed(1) + "–" + (lim.max / 10).toFixed(1) + "°C")
        : (lim.min + "–" + lim.max);
      return failField(label + " 超出允许范围 (" + rangeTxt + ")");
    }
    setFieldError(el, "");
    return val;
  }
  // 其余字段继续按既有 HTML min/max 预校验，避免无效值下发后端
  var mn = el.min !== "" ? Number(el.min) : NaN;
  var mx = el.max !== "" ? Number(el.max) : NaN;
  if (isFinite(mn) && n < mn) return failField(label + " 不能小于 " + el.min);
  if (isFinite(mx) && n > mx) return failField(label + " 不能大于 " + el.max);
  setFieldError(el, "");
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
  var showCustom = state.volumeCustomOpen || (!isPreset && cfg !== 0);
  if (showCustom) state.volumeCustomOpen = true;
  var volPending = volumePendingState(cfg, active, managed);
  var volName = cfg === 0 ? "原厂" : cfg === 30 ? "适中" : cfg === 50 ? "均衡" : cfg + " 阶";

  var btns = $("volumeStepsGroup") ? $("volumeStepsGroup").querySelectorAll(".chip-btn") : [];
  for (var i = 0; i < btns.length; i++) {
    var v = btns[i].getAttribute("data-vol-steps");
    var on = v === "custom" ? showCustom : (!showCustom && String(cfg) === v);
    btns[i].classList.toggle("active", on);
    btns[i].setAttribute("aria-pressed", on ? "true" : "false");
  }
  if ($("volumeCustomRow")) $("volumeCustomRow").hidden = !showCustom;
  var inVol = $("inVolumeSteps");
  if (inVol && document.activeElement !== inVol && showCustom && !(inVol.dataset && inVol.dataset.userEdited)) {
    inVol.value = cfg >= 5 ? String(cfg) : "";
  }
  if ($("volumeCurrent")) {
    $("volumeCurrent").textContent = active > 0 ? ("当前系统 " + active + " 阶") : "当前系统未知";
  }
  if ($("volumePill")) {
    var pill = $("volumePill");
    pill.className = "badge";
    if (cfg === 0) {
      if (volPending) {
        pill.className = "badge warn";
        pill.textContent = "待重启恢复原厂 · 当前 " + active + " 阶";
      } else {
        pill.textContent = "原厂";
      }
    } else if (!volPending && active === cfg && managed) {
      pill.textContent = volName + " · 已生效";
    } else if (active > 0) {
      pill.className = "badge warn";
      pill.textContent = "待重启 · 当前 " + active + " 阶";
    } else {
      pill.className = "badge warn";
      pill.textContent = volName + " · 待重启";
    }
  }
  if ($("volumeTip")) {
    if (cfg === 0) {
      $("volumeTip").textContent = volPending
        ? ("已保存恢复原厂（移除模块 system.prop），重启后生效；当前系统仍为 " + active + " 阶。")
        : "当前为原厂：不做修改（不写 system.prop），沿用系统默认 15 阶；选择下方档位即由模块接管。";
    } else if (!volPending && active === cfg && managed) {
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

  // 算法选择器：触发行为自绘 openOptionSheet；此处仅更新当前值与摘要
  var algos = String(d.ZRAM_AVAILABLE_ALGOS || "").trim().split(/\s+/).filter(Boolean);
  var uniqAlgos = [];
  var seenAlgo = {};
  for (var ai = 0; ai < algos.length; ai++) {
    if (!algos[ai] || seenAlgo[algos[ai]]) continue;
    seenAlgo[algos[ai]] = 1;
    uniqAlgos.push(algos[ai]);
  }
  if ($("zramAlgoValue")) $("zramAlgoValue").textContent = cfgAlgo || "—";
  if ($("zramAlgoSummary")) {
    var algoSummary = uniqAlgos.length
      ? ("支持 " + uniqAlgos.length + " 种" + (activeAlgo ? (" · 当前运行 " + activeAlgo) : ""))
      : "来自本机内核支持列表";
    $("zramAlgoSummary").textContent = algoSummary;
  }
  // V3.1.0 2E-2：头部徽章 + 独立告警卡 + 内置 LZ4KDS 侧载状态 + 实时指标（全部安全 DOM API）
  var extConflict = d.ZRAM_LZ4KDS_CONFLICT === "1";
  var extId = String(d.ZRAM_LZ4KDS_EXT_ID || "").trim();
  var bState = zramLz4kdsState(d);
  var badge = $("zramLz4kdsBadge");
  if (badge) {
    var badgeOn = d.ZRAM_LZ4KDS_DETECTED === "1" || d.ZRAM_LZ4KDS_BUILTIN_ENABLED === "1";
    badge.hidden = !badgeOn;
    if (badgeOn) {
      badge.textContent = extConflict
        ? ("外部模块 " + (extId || "lz4kds"))
        : (d.ZRAM_LZ4KDS_BUILTIN_ENABLED === "1" ? "内置 LZ4KDS 侧载" : "lz4kds 已检测");
    }
  }
  var warn = $("zramLz4kdsWarn");
  if (warn) {
    warn.hidden = !extConflict;
    if (extConflict) {
      var wt = $("zramLz4kdsWarnText");
      if (wt) wt.textContent = "检测到外部独立模块 " + (extId || "lz4kds") + " 正在接管 ZRAM，梦华萤律已自动让渡（不双加载）。";
      var disableBtn = $("zramDisableToolBtn");
      if (disableBtn) disableBtn.hidden = !extId;
    }
  }
  var bPill = $("zramBuiltinState");
  if (bPill) {
    bPill.className = "node-pill";
    if (bState.tone && bState.tone !== "offline") bPill.classList.add(bState.tone);
    bPill.textContent = bState.label;
  }
  var bHint = $("zramBuiltinHint");
  if (bHint) {
    bHint.textContent = bState.key === "unsupported"
      ? ("当前环境不支持内置 LZ4KDS 侧载：" + (bState.reason || "条件不满足") + "，请使用本机内核原厂算法。")
      : (bState.key === "pending"
        ? "已自动写入 preinit，重启后生效；切回原厂算法或关闭 ZRAM 总开关会自动清理并重启还原原厂。"
        : (bState.key === "active"
          ? "内置 LZ4KDS 内核侧载运行中；容量与算法调整会自动联动 preinit，关闭或切原厂算法自动清理。"
          : "本机已通过 6 项软门禁：开启 ZRAM 并选择 lz4kds / lz4kd 即可自动启用侧载（需重启生效）。"));
  }
  // V3.2.0 3B：mm_stat 压缩比与已用内存全算法常驻；SDDC/自检/下游仅在 LZ4KDS/存在数据时动态展开
  var metrics = $("zramMetrics");
  if (metrics) {
    var ratioTxt = formatZramRatio(d.ZRAM_MM_ORIG_BYTES, d.ZRAM_MM_COMPR_BYTES);
    var usedTxt = formatMiB(d.ZRAM_MM_MEM_USED_BYTES);
    var savedTxt = formatMiB(d.ZRAM_SDDC_SAVED_BYTES);
    var codec = String(d.ZRAM_LZ4KDS_SELFTEST_CODEC == null ? "" : d.ZRAM_LZ4KDS_SELFTEST_CODEC).trim();
    var io = String(d.ZRAM_LZ4KDS_SELFTEST_IO == null ? "" : d.ZRAM_LZ4KDS_SELFTEST_IO).trim();
    var holders = String(d.ZRAM_LZ4KDS_DOWNSTREAM_HOLDERS || "").trim();
    var holderList = holders ? holders.split(",").map(function (s) { return s.trim(); }).filter(Boolean) : [];
    var hasSddc = d.ZRAM_SDDC_PRESENT === "1" || savedTxt !== "—" || codec !== "" || io !== "" ||
      holderList.length > 0 || d.ZRAM_LZ4KDS_DOWNSTREAM_OK === "1";

    metrics.hidden = !supported && ratioTxt === "—" && usedTxt === "—";
    if ($("zramRatio")) $("zramRatio").textContent = ratioTxt;
    if ($("zramUsed")) $("zramUsed").textContent = usedTxt;

    var sddcBox = $("zramSddcMetrics");
    if (sddcBox) sddcBox.hidden = !hasSddc;
    if (hasSddc) {
      if ($("zramSddcSaved")) $("zramSddcSaved").textContent = savedTxt;
      if ($("zramSddcDetail")) $("zramSddcDetail").textContent =
        "别名 " + Math.round(num(d.ZRAM_SDDC_ALIASES, 0)) +
        " · 增量 " + Math.round(num(d.ZRAM_SDDC_DELTAS, 0)) +
        " · 失败 " + Math.round(num(d.ZRAM_SDDC_DECODE_FAIL, 0));
      var stEl = $("zramSelftest");
      if (stEl) {
        var cs = zramSelftestItemState(codec);
        var is = zramSelftestItemState(io);
        var stMode = zramSelftestState(codec, io);
        var fmtPart = function (stCode, rawVal) {
          if (stCode === "ok") return "通过";
          if (stCode === "unrun") return "未执行";
          return "失败 " + (rawVal || "?");
        };
        if (cs === "ok" && is === "ok") {
          stEl.textContent = "通过 (0/0)";
        } else if (cs === "unrun" && is === "unrun") {
          stEl.textContent = "未执行";
        } else if (stMode === "bad") {
          stEl.textContent = "异常（编解码" + fmtPart(cs, codec) + " / I/O " + fmtPart(is, io) + "）";
        } else {
          stEl.textContent = "部分完成（编解码" + fmtPart(cs, codec) + " / I/O " + fmtPart(is, io) + "）";
        }
        stEl.classList.toggle("is-bad", stMode === "bad");
      }
      if ($("zramDownstream")) {
        var dsOk = d.ZRAM_LZ4KDS_DOWNSTREAM_OK === "1";
        $("zramDownstream").textContent = (dsOk ? "正常" : "未就绪") +
          (holderList.length ? ("（" + holderList.length + " 模块）") : "");
      }
      if ($("zramHoldersRow")) {
        $("zramHoldersRow").hidden = holderList.length === 0;
      }
      if ($("zramDownstreamHolders") && holderList.length > 0) {
        $("zramDownstreamHolders").textContent = holderList.join(" · ");
      }
    }
    if ($("zramNodegradeTip")) {
      $("zramNodegradeTip").hidden = !/^(y|1)$/i.test(String(d.ZRAM_LZ4KDS_NODEGRADE || "").trim());
    }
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

/* ================= V3.1.0 2E-2：协议互斥 / 停充 / 夜间 / 前台联动 渲染 ================= */

export function renderProtoPreset(d) {
  var cur = String(d.PROTO_PRESET_ACTIVE || "auto");
  if ($("protoPresetValue")) $("protoPresetValue").textContent = protoPresetLabel(cur);
  var pill = $("protoPresetPill");
  if (pill) {
    pill.className = "node-pill";
    if (cur === "auto") {
      pill.classList.add("offline");
      pill.textContent = "自动";
    } else {
      pill.classList.add("warn");
      pill.textContent = "仅本次";
    }
  }
  if ($("protoPresetHint")) {
    $("protoPresetHint").textContent = cur === "auto"
      ? "自动协商全部已启用协议；选择后仅本次生效，拔线 4s 自动还原，不写入配置。"
      : ("当前仅限 " + protoPresetLabel(cur) + " · 仅本次生效 · 拔线 4s 自动还原（不写入配置）");
  }
}

export function renderChargeLimitControls(d) {
  var on = d.CFG_CHARGE_LIMIT_ENABLE === "1";
  setSwitch("chargeLimitSwitch", on);
  var mode = d.CFG_CHARGE_LIMIT_MODE === "suspend" ? "suspend" : "plc_or_suspend";
  if ($("chargeLimitModeValue")) {
    $("chargeLimitModeValue").textContent = mode === "suspend" ? "直接安全停充" : "优先 PLC 旁路";
  }
  var tempOn = d.TEMP_FULL_ONCE_ACTIVE === "1";
  var btn = $("tempFullBtn");
  if (btn) btn.textContent = tempOn ? "取消本次临时充满" : "本次临时充满 100%";
  if ($("tempFullState")) {
    $("tempFullState").textContent = tempOn ? "生效中 · 拔线自动还原" : "未启用";
    $("tempFullState").className = "node-pill " + (tempOn ? "ok" : "offline");
  }
  if ($("chargeLimitHint")) {
    var limInfo = effectiveChargeLimitInfo(d);
    var limSocShown = limInfo.soc > 0 ? limInfo.soc : Math.round(num(d.CFG_CHARGE_LIMIT_SOC, 85));
    var isHoldingNight = d.NIGHT_HOLD_ACTIVE === "1" ||
      ((d.CTL_PHASE === "charge_limit" || d.CHARGE_LIMIT_ACT_MODE === "suspend_mmi" || d.CHARGE_LIMIT_ACT_MODE === "plc_passthrough") &&
        limInfo.source === "night_hold");
    $("chargeLimitHint").textContent = "停充阈值 " + limSocShown +
      "%，回差 " + Math.round(num(d.CFG_CHARGE_LIMIT_HYST, 3)) + "%；" +
      (isHoldingNight ? "当前夜间暂缓停充：已达 " + limSocShown + "% 保护线（至 " + String(d.CFG_NIGHT_END_HM || "07:00") + " 自动放开充满 · 非故障）"
        : d.CHARGE_LIMIT_ACT_MODE === "suspend_mmi" ? "当前停充中（已达您设定的 " + limSocShown + "% 停充保护线，非故障）"
        : d.CHARGE_LIMIT_ACT_MODE === "plc_passthrough" ? "当前 PLC 旁路让渡"
        : limInfo.source === "night_hold" ? ("当前未触发停充（夜间充至 " + limSocShown + "% 时暂缓）")
          : "当前未触发停充") + "。临时充满不改配置，拔线自动还原。";
  }
}

var nightHoldGroupBound = false;
var NIGHT_HOLD_PRESETS = [0, 75, 80, 85, 90];

function syncNightHoldChips() {
  var group = $("nightHoldGroup");
  var el = $("inNightHoldSoc");
  if (!group || !el) return;
  var raw = String(el.value || "").trim();
  var v = raw === "" ? NaN : Number(raw);
  var btns = group.querySelectorAll("[data-night-hold]");
  for (var i = 0; i < btns.length; i++) {
    var key = btns[i].getAttribute("data-night-hold");
    var on = key === "custom" ? (!isFinite(v) || NIGHT_HOLD_PRESETS.indexOf(Math.round(v)) < 0)
      : (isFinite(v) && Math.round(v) === Number(key));
    btns[i].classList.toggle("active", on);
    btns[i].setAttribute("aria-pressed", on ? "true" : "false");
  }
}

function bindNightHoldGroupOnce() {
  if (nightHoldGroupBound) return;
  var group = $("nightHoldGroup");
  if (!group) return;
  nightHoldGroupBound = true;
  group.addEventListener("click", function (e) {
    var btn = e.target && e.target.closest ? e.target.closest("[data-night-hold]") : null;
    if (!btn || !group.contains(btn)) return;
    var key = btn.getAttribute("data-night-hold");
    var inp = $("inNightHoldSoc");
    if (!inp) return;
    if (key === "custom") {
      try { inp.focus(); inp.select(); } catch (e2) {}
      return;
    }
    var vv = Number(key);
    if (!isFinite(vv) || (vv !== 0 && (vv < 70 || vv > 95))) return;
    inp.value = String(vv);
    setFieldError(inp, "");
    syncNightHoldChips();
    try { inp.dispatchEvent(new Event("input", { bubbles: true })); } catch (e3) {}
  });
  var inp2 = $("inNightHoldSoc");
  if (inp2) {
    inp2.addEventListener("input", function () {
      setFieldError(this, "");
      syncNightHoldChips();
    });
  }
}

export function renderNightModeControls(d) {
  var on = d.CFG_NIGHT_MODE_ENABLE === "1";
  setSwitch("nightModeSwitch", on);
  var sEl = $("inNightStart");
  var eEl = $("inNightEnd");
  if (sEl && document.activeElement !== sEl) sEl.value = String(d.CFG_NIGHT_START_HM || "23:00");
  if (eEl && document.activeElement !== eEl) eEl.value = String(d.CFG_NIGHT_END_HM || "07:00");
  var holdEl = $("inNightHoldSoc");
  if (holdEl && document.activeElement !== holdEl && !state.dirty) {
    var holdRaw = d.CFG_NIGHT_HOLD_SOC;
    var holdNum = Number(holdRaw);
    holdEl.value = (holdRaw !== undefined && holdRaw !== null && String(holdRaw).trim() !== "" && isFinite(holdNum))
      ? String(Math.round(holdNum)) : "0";
  }
  bindNightHoldGroupOnce();
  syncNightHoldChips();
  var summary = formatNightWindowSummary(d);
  var pill = $("nightModePill");
  if (pill) {
    pill.className = "node-pill" + (summary.tone === "ok" ? " ok" : (summary.tone === "offline" ? " offline" : ""));
    pill.textContent = summary.pillText;
  }
  var winBar = $("nightWindowBar");
  if (winBar) {
    winBar.textContent = "设定时段：" + summary.windowText;
  }
  if ($("nightModeHint")) {
    $("nightModeHint").textContent = summary.hint;
  }
}

export function renderAppChargeControls(d) {
  var on = d.CFG_APP_CHARGE_ENABLE === "1";
  setSwitch("appChargeSwitch", on);
  if ($("appChargeRuleCount")) {
    $("appChargeRuleCount").textContent = "共 " + Math.round(num(d.APP_CHARGE_RULE_COUNT, 0)) + " 条规则";
  }
  if ($("appChargeHint")) {
    $("appChargeHint").textContent = d.APP_CHARGE_ACTIVE === "1"
      ? ("生效中：" + (d.APP_CHARGE_FG_PKG || "未知应用") + " · " + appChargeProfileLabel(d.APP_CHARGE_PROFILE))
      : "仅前台应用命中规则时生效；切出、息屏或停服自动恢复默认策略。";
  }
  if ($("appChargeProfileValue")) {
    $("appChargeProfileValue").textContent = appChargeProfileLabel(state.appChargeProfile || "gentle");
  }
}

export async function loadAppChargeRules() {
  try {
    var res = await execAsync(sh("app_charge_rules list"));
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      var host = $("appChargeRulesList");
      if (host) {
        var old = host.querySelector('[data-load-err-for="appChargeRules"]');
        if (old && old.parentNode) old.parentNode.removeChild(old);
        var notice = createInlineNotice("danger", "读取前台应用充电规则失败：" + formatCmdError(res, kv, "读取失败") + "（原列表已保留）", {
          label: "重试",
          onClick: function () { loadAppChargeRules(); }
        });
        notice.setAttribute("data-load-err-for", "appChargeRules");
        host.insertBefore(notice, host.firstChild);
      }
      return null;
    }
    renderAppChargeRules(kv);
    return kv;
  } catch (e) {
    var host2 = $("appChargeRulesList");
    if (host2) {
      var old2 = host2.querySelector('[data-load-err-for="appChargeRules"]');
      if (old2 && old2.parentNode) old2.parentNode.removeChild(old2);
      var notice2 = createInlineNotice("danger", "读取前台应用充电规则异常（原列表已保留）", {
        label: "重试",
        onClick: function () { loadAppChargeRules(); }
      });
      notice2.setAttribute("data-load-err-for", "appChargeRules");
      host2.insertBefore(notice2, host2.firstChild);
    }
    return null;
  }
}

export function renderAppChargeRules(kv) {
  var host = $("appChargeRulesList");
  if (!host) return;
  host.textContent = "";
  var n = Math.round(num(kv && kv.RULE_COUNT, 0));
  for (var i = 1; i <= n; i++) {
    var pkg = String((kv && kv["RULE_" + i + "_PKG"]) || "").trim();
    var prof = String((kv && kv["RULE_" + i + "_PROFILE"]) || "default");
    if (!pkg) continue;
    var row = document.createElement("div");
    row.className = "app-rule-row";
    var name = (state.appNames && state.appNames[pkg]) || appLabel(pkg) || "";
    attachAppIconSlot(row, pkg, name);
    var info = document.createElement("span");
    info.className = "app-rule-info";
    info.textContent = (name ? (name + "（" + pkg + "）") : pkg) + " · " + appChargeProfileLabel(prof);
    var del = document.createElement("button");
    del.type = "button";
    del.className = "miuix-btn neutral small";
    del.setAttribute("data-del-pkg", pkg);
    del.textContent = "删除";
    row.appendChild(info);
    row.appendChild(del);
    host.appendChild(row);
  }
  if (!host.childNodes.length) {
    var empty = document.createElement("div");
    empty.className = "empty-tip";
    empty.textContent = "暂无规则";
    host.appendChild(empty);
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

/* V3.0 阶段 E：门控壳温注入（开关即时生效；SHELL_TEMP_INJECT_VAL 由 FORM_FIELDS 统一保存） */
export function renderShellInjectControls(d) {
  var on = d.CFG_SHELL_TEMP_INJECT === "1";
  setSwitch("shellInjectSwitch", on);
  var valEl = $("inShellInjectVal");
  if (valEl) valEl.disabled = !on;
  var stateKey = String(d.SHELL_INJECT_STATE || "");
  var stateText = SHELL_INJECT_STATE_TEXT[stateKey] || (stateKey || "—");
  var nodeOk = d.SHELL_INJECT_NODE_OK === "1";
  var active = d.SHELL_INJECT_ACTIVE === "1";
  var pill = $("shellInjectPill");
  if (pill) {
    pill.className = "node-pill";
    if (!nodeOk) {
      pill.classList.add("warn");
      pill.textContent = "节点不可用";
    } else if (!on) {
      pill.classList.add("offline");
      pill.textContent = "已关闭";
    } else if (active) {
      pill.classList.add("ok");
      pill.textContent = "注入中";
    } else if (stateKey === "ext_low_yield") {
      pill.classList.add("warn");
      pill.textContent = stateText;
    } else if (stateKey === "ht_restored" || stateKey === "bypass_restored") {
      pill.classList.add("warn");
      pill.textContent = stateText;
    } else {
      pill.classList.add("offline");
      pill.textContent = stateText;
    }
  }
  if ($("shellInjectState")) $("shellInjectState").textContent = stateText;
  if ($("shellInjectGate")) {
    var gate = num(d.SHELL_INJECT_GATE_TEMP, 0);
    $("shellInjectGate").textContent = gate > 0 ? (gate / 10).toFixed(1) + "°C" : "—";
  }
  if ($("shellInjectNode")) $("shellInjectNode").textContent = shellInjectNodeText(d);
  if ($("shellInjectActive")) $("shellInjectActive").textContent = active ? "1 · 生效中" : "0 · 未生效";
}

/* V3.0 阶段 E：系统旁路供电增强（BYPASS_FORCE_BUCK） */
export function renderBypassBuckControls(d) {
  var on = d.CFG_BYPASS_FORCE_BUCK === "1";
  setSwitch("bypassForceBuckSwitch", on);
  var nodeOk = d.PLC_FORCE_BUCK_NODE_OK === "1";
  var active = d.BYPASS_FORCE_BUCK === "1";
  var pill = $("bypassForceBuckPill");
  if (pill) {
    pill.className = "node-pill";
    if (!nodeOk) {
      pill.classList.add("warn");
      pill.textContent = "节点不可用";
    } else if (!on) {
      pill.classList.add("offline");
      pill.textContent = "已关闭";
    } else if (active) {
      pill.classList.add("ok");
      pill.textContent = "旁路生效中";
    } else {
      pill.classList.add("warn");
      pill.textContent = "待旁路触发";
    }
  }
  if ($("bypassBuckState")) {
    $("bypassBuckState").textContent = on ? (active ? "已开启 · 生效中" : "已开启 · 待触发") : "已关闭";
  }
  if ($("bypassBuckNode")) $("bypassBuckNode").textContent = nodeOk ? "节点可用" : "节点不可用";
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
    var rawCfg = d["CFG_" + confKey];
    // 读取状态兜底：新键 CFG_UFCS_CAP_MAX 缺失时回退旧键 CFG_CAP_MAX。
    if (confKey === "UFCS_CAP_MAX" && (rawCfg === undefined || rawCfg === null || rawCfg === "") &&
        d.CFG_CAP_MAX !== undefined && d.CFG_CAP_MAX !== "") {
      rawCfg = d.CFG_CAP_MAX;
    }
    var intVal = Math.round(num(rawCfg, defVal));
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
      if (kvMap.hasOwnProperty(k)) {
        state.status["CFG_" + k] = kvMap[k];
      }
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

/* 原子写入成功后，把已生效字段同步回表单输入框（预设/分享码导入不经过表单输入） */
function syncFormInputsFromPairs(pairs) {
  if (!pairs || !pairs.length) return;
  var kvMap = {};
  for (var i = 0; i < pairs.length; i++) {
    var eq = pairs[i].indexOf("=");
    if (eq > 0) kvMap[pairs[i].slice(0, eq)] = pairs[i].slice(eq + 1);
  }
  for (var j = 0; j < FORM_FIELDS.length; j++) {
    var f = FORM_FIELDS[j];
    var confKey = f[0];
    if (!kvMap.hasOwnProperty(confKey)) continue;
    var el = $(f[1]);
    if (!el || document.activeElement === el) continue;
    el.value = formatFieldValue(Math.round(num(kvMap[confKey], f[4])), f[3]);
  }
  if (kvMap.hasOwnProperty("WARN_ZONE")) {
    syncFsRecoverMax(Math.round(num(kvMap.WARN_ZONE, 4500)));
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

export function countDirtyFields() {
  var base = state.formBaseline;
  if (!base) return 0;
  var count = 0;
  for (var i = 0; i < FORM_FIELDS.length; i++) {
    var f = FORM_FIELDS[i];
    if (f[5] && !state.hvUnlocked) continue;
    var el = $(f[1]);
    if (!el) continue;
    var raw = String(el.value || "").trim();
    if (!raw) { count++; continue; }
    var n = Number(raw);
    if (!isFinite(n)) { count++; continue; }
    var curInt = Math.round(n * f[3]);
    if (curInt !== base[f[0]]) count++;
  }
  return count;
}

/* V3.4.0 5A：逐字段就近标出「原值 → 草稿新值 · 生效时机」，未改动字段自动隐藏 */
export function syncFormDraftHints() {
  var base = state.formBaseline;
  if (!base) return;
  for (var i = 0; i < FORM_FIELDS.length; i++) {
    var f = FORM_FIELDS[i];
    var confKey = f[0], inputId = f[1], scale = f[3];
    var el = $(inputId);
    if (!el) continue;
    if (f[5] && !state.hvUnlocked) {
      setFieldDraftDiff(el, "");
      continue;
    }
    var raw = String(el.value || "").trim();
    var origStr = formatFieldValue(base[confKey], scale);
    var n = Number(raw);
    var dirty = !raw || !isFinite(n) || Math.round(n * scale) !== base[confKey];
    if (!dirty) {
      setFieldDraftDiff(el, "");
      continue;
    }
    var meta = getSettingMeta(confKey);
    var unit = (meta && meta.unit) ? meta.unit : "";
    var timing = applyTimingLabel(meta ? meta.applyTiming : "instant");
    setFieldDraftDiff(el, "草稿：原 " + origStr + unit + " → " + (raw || "空") + unit + " · " + timing);
  }
}

export function isFormDirty() {
  return countDirtyFields() > 0;
}

export function setDirty(on) {
  state.dirty = !!on;
  var cnt = on ? Math.max(1, countDirtyFields()) : 0;
  var sb = $("saveBar");
  if (sb) sb.classList.toggle("dirty", !!on);
  if (document.documentElement && document.documentElement.classList) {
    document.documentElement.classList.toggle("has-save-bar", !!on);
  }
  if ($("dirtyText")) $("dirtyText").textContent = on ? ("待应用 " + cnt + " 项修改") : "参数已同步";
  if ($("discardBtn")) {
    $("discardBtn").disabled = !on;
    $("discardBtn").textContent = on ? "放弃修改" : "撤销";
  }
  if ($("saveConfBtn")) {
    $("saveConfBtn").disabled = !on;
    $("saveConfBtn").textContent = on ? ("应用 " + cnt + " 项") : "应用参数";
  }
  syncFormDraftHints();
  syncBottomSafePad();
}

export async function applyConfPairs(pairs, opts) {
  opts = opts || {};
  if (!opts.quiet) setBusy(true);
  runtime.mutationGen++;
  try {
    var quotedPairs = [];
    for (var pi = 0; pi < pairs.length; pi++) {
      if (!isValidConfPair(pairs[pi])) {
        toast("无效的参数格式: " + pairs[pi]);
        if (opts.onRollback) opts.onRollback();
        return false;
      }
      quotedPairs.push(shQuote(pairs[pi]));
    }
    var res = await execAsync(sh("set_conf " + quotedPairs.join(" ")));
    var kv = parseKV(res.out);
    if (isCmdOk(res, kv)) {
      syncBaselineFromPairs(pairs);
      syncFormInputsFromPairs(pairs);
      setDirty(isFormDirty());
      if (state.status) {
        for (var si = 0; si < pairs.length; si++) {
          var se = pairs[si].indexOf("=");
          if (se > 0) {
            var sk = pairs[si].slice(0, se);
            var sv = pairs[si].slice(se + 1);
            state.status["CFG_" + sk] = sv;
          }
        }
        renderPresets(state.status);
      }
      var outcome = summarizeWriteOutcome(kv, state.status, {
        successMsg: opts.successMsg,
        formatSize: fmtZramSize
      });
      toast(outcome.message);
      if (typeof hooks.recordRecentChange === "function") {
        var firstKey = pairs.length ? pairs[0].split("=")[0] : "";
        var meta0 = getSettingMeta(firstKey);
        var isFeatureKey = /^(ZRAM_|TOUCH_|MEDIA_VOLUME_|DISPLAY_OC_|GAUGE_|SHUTDOWN_|LOW_BATT_)/.test(firstKey);
        hooks.recordRecentChange({
          label: opts.changeLabel || (meta0 ? meta0.title : (pairs.length > 1 ? ("批量配置（" + pairs.length + " 项）") : firstKey)),
          stage: outcome.stage,
          summary: outcome.message,
          pageId: (meta0 && meta0.pageId) || state.subpage || "",
          domain: isFeatureKey ? "feature" : "charging"
        });
      }
      if (!opts.keepDirty) setDirty(isFormDirty());
      var statusOk = await hooks.loadStatus(true);
      if (statusOk === false) toast("配置已提交，但最新状态读取失败，请手动刷新");
      if (typeof hooks.refreshConfTxn === "function") {
        try { hooks.refreshConfTxn(); } catch (e) {}
      }
      return true;
    } else {
      var errTxt = formatCmdError(res, kv, "保存失败");
      toast(errTxt);
      if (typeof hooks.recordRecentChange === "function") {
        var fKey = pairs.length ? pairs[0].split("=")[0] : "";
        var fMeta = getSettingMeta(fKey);
        var fIsFeat = /^(ZRAM_|TOUCH_|MEDIA_VOLUME_|DISPLAY_OC_|GAUGE_|SHUTDOWN_|LOW_BATT_)/.test(fKey);
        hooks.recordRecentChange({
          label: opts.changeLabel || (fMeta ? fMeta.title : "配置保存"),
          stage: "write_failed",
          summary: errTxt,
          pageId: (fMeta && fMeta.pageId) || state.subpage || "",
          domain: fIsFeat ? "feature" : "charging"
        });
      }
      if (opts.onRollback) opts.onRollback();
      if (opts.revertOnFail) await hooks.loadStatus(true);
      return false;
    }
  } finally {
    if (!opts.quiet) setBusy(false);
  }
}

/* ================= V2.4.1 一键场景预设 ================= */

/* 根据当前实际配置刷新预设卡片高亮与状态指示；表单有未保存改动时视为「自定义」 */
export function renderPresets(d) {
  var badges = [$("presetCurrent"), $("chargingPresetBadge")];
  var dirVal = $("dirPresetVal");
  var btns = document.querySelectorAll("[data-preset]");
  if (!d) {
    for (var bi0 = 0; bi0 < badges.length; bi0++) {
      if (badges[bi0]) { badges[bi0].className = "badge"; badges[bi0].textContent = "—"; }
    }
    if (dirVal) { dirVal.textContent = "—"; dirVal.classList.remove("is-ok", "is-warn", "is-muted"); }
    for (var n = 0; n < btns.length; n++) {
      btns[n].classList.remove("active");
      btns[n].setAttribute("aria-pressed", "false");
    }
    return;
  }
  var matched = matchPreset(d);
  var dirty = !!state.dirty;
  for (var bi = 0; bi < badges.length; bi++) {
    var badge = badges[bi];
    if (!badge) continue;
    badge.className = "badge";
    if (dirty) {
      badge.classList.add("warn");
      badge.textContent = "自定义 · 有未保存更改";
    } else if (matched) {
      badge.classList.add("ok");
      badge.textContent = "当前：" + matched.name;
    } else {
      badge.textContent = "自定义";
    }
  }
  if (dirVal) {
    dirVal.classList.remove("is-ok", "is-warn", "is-muted");
    if (dirty) { dirVal.textContent = "有未保存更改"; dirVal.classList.add("is-warn"); }
    else if (matched) { dirVal.textContent = matched.name; dirVal.classList.add("is-ok"); }
    else { dirVal.textContent = "自定义"; dirVal.classList.add("is-muted"); }
  }
  for (var i = 0; i < btns.length; i++) {
    var id = btns[i].getAttribute("data-preset");
    var on = !dirty && !!matched && matched.id === id;
    btns[i].classList.toggle("active", on);
    btns[i].setAttribute("aria-pressed", on ? "true" : "false");
    var tagEl = btns[i].querySelector(".preset-card__state");
    if (tagEl) tagEl.textContent = on ? "当前" : "";
  }
}

export function openPresetSheet() {
  var layer = $("presetSheet");
  if (!layer) return;
  var sheet = layer.querySelector(".mx-sheet");
  if (!sheet) return;
  renderPresets(state.status || null);
  var wasHidden = layer.hidden;
  layer.classList.remove("is-open");
  sheet.classList.remove("is-in", "is-out");
  layer.hidden = false;
  if (wasHidden) layerBackPush("presetSheet");
  var trig = $("presetSheetTrigger");
  if (trig) trig.setAttribute("aria-expanded", "true");
  syncScrollLock();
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
}

export function closePresetSheet() {
  var layer = $("presetSheet");
  if (!layer || layer.hidden) return;
  if (layerBackRequestClose("presetSheet")) return;
  var sheet = layer.querySelector(".mx-sheet");
  if (sheet) {
    sheet.classList.remove("is-in");
    sheet.classList.add("is-out");
  }
  layer.classList.remove("is-open");
  var trig = $("presetSheetTrigger");
  if (trig) trig.setAttribute("aria-expanded", "false");
  setTimeout(function () {
    layer.hidden = true;
    if (sheet) sheet.classList.remove("is-out");
    popModalFocus(layer);
    syncScrollLock();
  }, 240);
}

/* 点击预设：先展示变更摘要，确认后一次性 set_conf 原子写入 */
export function requestApplyPreset(id) {
  var preset = presetById(id);
  if (!preset) return;
  if (state.busy) return;
  if (!state.status) { toast("状态尚未加载，请稍后重试"); return; }
  var vp = validatePreset(preset);
  if (!vp.ok) { toast("预设定义无效：" + vp.error); return; }
  var diff = buildPresetChanges(preset, state.status);
  if (!diff.changes.length) {
    toast("当前已是「" + preset.name + "」预设");
    return;
  }
  var parts = [];
  for (var i = 0; i < diff.changes.length; i++) {
    var c = diff.changes[i];
    var rule = SHARE_FIELD_RULES[c.key];
    parts.push((rule ? rule.label : c.key) + "：" + formatShareValue(c.key, c.from) + " → " + formatShareValue(c.key, c.to));
  }
  openModal(
    "应用预设：" + preset.name,
    "将一次性原子写入以下参数（不触碰 FAILSAFE / 高温退回 / 过压保护 / 协议开关）：" + parts.join("；"),
    function () {
      enqueueMutation(function () {
        return applyConfPairs(diff.pairs, { successMsg: "已应用预设：" + preset.name }).then(function (ok) {
          if (ok) closePresetSheet();
          return ok;
        });
      });
    }
  );
}

/* ================= V2.4.1 配置分享码 ================= */

var shareState = { mode: "export", parsed: null };

function showShareError(msg) {
  var el = $("shareError");
  if (!el) return;
  el.textContent = msg || "";
  el.hidden = !msg;
}

/* 导出摘要：项数 + 「中文名(代号) = 值」列表（仅 textContent，不拼 HTML） */
function renderShareExportSummary(values) {
  var box = $("shareExportSummary");
  if (!box) return;
  box.textContent = "";
  var items = values ? summarizeShareValues(values) : [];
  if (!items.length) {
    box.hidden = true;
    return;
  }
  box.hidden = false;
  var title = document.createElement("div");
  title.className = "share-export-summary-title";
  title.textContent = "本次导出 " + items.length + " 项（仅差量，默认值不写入）";
  box.appendChild(title);
  for (var i = 0; i < items.length; i++) {
    var row = document.createElement("div");
    row.className = "share-export-summary-row";
    row.textContent = items[i].label + " (" + items[i].code + ") = " + items[i].text;
    box.appendChild(row);
  }
}

function resetSharePreview() {
  var box = $("sharePreview");
  if (!box) return;
  box.textContent = "";
  box.hidden = true;
}

/* 分享码输入变化：立即作废旧解析结果，隐藏/禁用确认按钮并清空预览与错误 */
export function invalidateShareParse() {
  shareState.parsed = null;
  var confirmBtn = $("shareConfirmBtn");
  if (confirmBtn) { confirmBtn.hidden = true; confirmBtn.disabled = true; }
  showShareError("");
  resetSharePreview();
}

export function openShareSheet(mode) {
  var layer = $("shareSheet");
  if (!layer) return;
  var sheet = layer.querySelector(".mx-sheet");
  if (!sheet) return;
  var m = mode === "import" ? "import" : "export";
  shareState.mode = m;
  shareState.parsed = null;
  var title = $("shareSheetTitle");
  if (title) title.textContent = m === "import" ? "导入配置分享码" : "导出配置分享码";
  var tabExp = $("shareExportBtn");
  var tabImp = $("shareImportBtn");
  if (tabExp) { tabExp.classList.toggle("active", m === "export"); tabExp.setAttribute("aria-selected", m === "export" ? "true" : "false"); }
  if (tabImp) { tabImp.classList.toggle("active", m === "import"); tabImp.setAttribute("aria-selected", m === "import" ? "true" : "false"); }
  var exportBox = $("shareExportBox");
  var importBox = $("shareImportBox");
  if (exportBox) exportBox.hidden = m !== "export";
  if (importBox) importBox.hidden = m !== "import";
  var copyBtn = $("shareCopyBtn");
  var readBtn = $("shareReadClipboardBtn");
  var parseBtn = $("shareParseBtn");
  var confirmBtn = $("shareConfirmBtn");
  if (copyBtn) copyBtn.hidden = m !== "export";
  if (readBtn) readBtn.hidden = m !== "import";
  if (parseBtn) parseBtn.hidden = m !== "import";
  if (confirmBtn) { confirmBtn.hidden = true; confirmBtn.disabled = true; }
  var input = $("shareCodeInput");
  if (input && m === "import") input.value = "";
  var out = $("shareCodeOutput");
  if (out) out.value = (m === "export" && state.status) ? encodeShareValues(collectShareValues(state.status)) : "";
  renderShareExportSummary((m === "export" && state.status) ? collectShareValues(state.status) : null);
  showShareError("");
  resetSharePreview();
  if (m === "export" && !state.status) showShareError("状态尚未加载，无法导出分享码");
  var wasHidden = layer.hidden;
  if (!wasHidden) return;
  layer.classList.remove("is-open");
  sheet.classList.remove("is-in", "is-out");
  layer.hidden = false;
  layerBackPush("shareSheet");
  var trig = $("shareSheetTrigger");
  if (trig) trig.setAttribute("aria-expanded", "true");
  syncScrollLock();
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
}

export function closeShareSheet() {
  var layer = $("shareSheet");
  if (!layer || layer.hidden) return;
  if (layerBackRequestClose("shareSheet")) return;
  var sheet = layer.querySelector(".mx-sheet");
  if (sheet) {
    sheet.classList.remove("is-in");
    sheet.classList.add("is-out");
  }
  layer.classList.remove("is-open");
  var trig = $("shareSheetTrigger");
  if (trig) trig.setAttribute("aria-expanded", "false");
  setTimeout(function () {
    layer.hidden = true;
    if (sheet) sheet.classList.remove("is-out");
    popModalFocus(layer);
    syncScrollLock();
  }, 240);
}

export function copyShareCode() {
  var out = $("shareCodeOutput");
  var code = out ? String(out.value || "") : "";
  if (!code) { toast("暂无可复制的分享码"); return; }
  var fallback = function () {
    if (out) { try { out.focus(); out.select(); } catch (e) {} }
    toast("已选中分享码，请手动复制");
  };
  try {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(code).then(function () { toast("分享码已复制到剪贴板"); }, fallback);
      return;
    }
  } catch (e) {}
  fallback();
}

export function readShareFromClipboard() {
  var inp = $("shareCodeInput");
  var fallback = function () {
    try { if (inp) inp.focus(); } catch (e) {}
    toast("当前壳限制自动读剪贴板，请长按输入框直接粘贴");
  };
  // V2.4.2：优先走 APK 壳原生剪贴板桥接（旧壳 20306 / KSU WebUI 自动回退）
  var native = readShellClipboard();
  if (native && native.supported) {
    var text = String(native.text == null ? "" : native.text);
    if (!text.trim()) {
      toast("剪贴板为空");
      return;
    }
    if (inp) inp.value = text.trim();
    invalidateShareParse();
    toast("已读取剪贴板");
    return;
  }
  try {
    if (navigator.clipboard && navigator.clipboard.readText) {
      navigator.clipboard.readText().then(function (t) {
        var v = String(t || "").trim();
        if (!v) { toast("剪贴板为空"); return; }
        if (inp) inp.value = v;
        invalidateShareParse();
        toast("已读取剪贴板");
      }, fallback);
      return;
    }
  } catch (e) {}
  fallback();
}

function renderSharePreview(res) {
  var box = $("sharePreview");
  if (!box) return;
  box.textContent = "";
  box.hidden = false;
  var title = document.createElement("div");
  title.className = "share-preview-title";
  title.textContent = "差异预览（" + res.changes.length + " 项变更）";
  box.appendChild(title);
  for (var i = 0; i < res.changes.length; i++) {
    var c = res.changes[i];
    var rule = SHARE_FIELD_RULES[c.key];
    var row = document.createElement("div");
    row.className = "share-preview-row";
    var keyEl = document.createElement("span");
    keyEl.className = "share-preview-key";
    keyEl.textContent = (rule ? rule.label : c.key) + " (" + (rule && rule.code ? rule.code : c.key) + ")";
    var valEl = document.createElement("span");
    valEl.className = "share-preview-val";
    var oldEl = document.createElement("span");
    oldEl.className = "share-old";
    oldEl.textContent = formatShareValue(c.key, c.from);
    var arrow = document.createElement("span");
    arrow.className = "share-arrow";
    arrow.textContent = " → ";
    var newEl = document.createElement("b");
    newEl.textContent = formatShareValue(c.key, c.to);
    valEl.appendChild(oldEl);
    valEl.appendChild(arrow);
    valEl.appendChild(newEl);
    row.appendChild(keyEl);
    row.appendChild(valEl);
    box.appendChild(row);
  }
  if (res.ignored.length) {
    var sub = document.createElement("div");
    sub.className = "share-preview-title";
    sub.textContent = "已忽略字段（" + res.ignored.length + "）";
    box.appendChild(sub);
    for (var j = 0; j < res.ignored.length; j++) {
      var ig = res.ignored[j];
      var line = document.createElement("div");
      line.className = "share-preview-ignored";
      line.textContent = ig.key + "：" + ig.reason;
      box.appendChild(line);
    }
  }
}

export function parseShareInput() {
  var inp = $("shareCodeInput");
  var confirmBtn = $("shareConfirmBtn");
  shareState.parsed = null;
  showShareError("");
  resetSharePreview();
  if (confirmBtn) { confirmBtn.hidden = true; confirmBtn.disabled = true; }
  if (!state.status) { showShareError("状态尚未加载，请稍后重试"); return; }
  var res = parseShareCode(inp ? inp.value : "", state.status);
  if (!res.ok) { showShareError(res.error); return; }
  shareState.parsed = res;
  renderSharePreview(res);
  if (!res.changes.length) {
    showShareError("分享码中的参数与当前配置一致，无需导入");
    return;
  }
  if (confirmBtn) { confirmBtn.hidden = false; confirmBtn.disabled = false; }
}

export function confirmShareImport() {
  var res = shareState.parsed;
  if (!res || !res.pairs.length) { toast("请先解析分享码"); return; }
  var btn = $("shareConfirmBtn");
  if (btn) btn.disabled = true;
  var pairs = res.pairs.slice();
  enqueueMutation(function () {
    return applyConfPairs(pairs, { successMsg: "已导入分享码配置（" + pairs.length + " 项）" }).then(function (ok) {
      if (ok) {
        shareState.parsed = null;
        closeShareSheet();
      } else if (btn) {
        btn.disabled = false;
      }
      return ok;
    }, function (err) {
      if (btn) btn.disabled = false;
      throw err;
    });
  });
}

/* ================= V3.0.1 1D：免改 DTBO 5A PPS（Hook G）卡片 ================= */

export function ppsUnlockStatText(raw) {
  var st = parsePpsUnlockStat(raw);
  if (!st) return String(raw || "").trim() || "—";
  return "scan " + (st.scanOk ? "✓" : "✗") +
    " / captured " + (st.captured ? "✓" : "✗") +
    " / active " + (st.active ? "✓" : "✗") +
    " / canary " + (st.canary ? "✗" : "✓") +
    " · 原 " + st.origMa + " → 当前 " + st.curMa + " / 目标 " + st.targetMa + " mA · 改写 " + st.patched;
}

export function renderPps55w(d) {
  var st = pps55wViewState(d);
  var sw = $("pps5aSwitch");
  setSwitch("pps5aSwitch", st.enabled);
  if (sw) sw.disabled = !st.canActivate || st.key === "master_off";

  if ($("pps5aPill")) {
    var pill = $("pps5aPill");
    pill.className = "node-pill";
    if (st.tone === "ok") pill.classList.add("ok");
    else if (st.tone === "warn") pill.classList.add("warn");
    else pill.classList.add("offline");
    pill.textContent = st.label;
  }
  if ($("pps5awHint")) {
    if (st.key === "master_off") {
      $("pps5awHint").textContent = "充电接管总开关已关闭，55W PPS 当前未接管；重新开启总开关后自动恢复。";
    } else if (!st.canActivate) {
      $("pps5awHint").textContent = "当前环境暂不支持激活 55W PPS，将自动以原厂 3A（约 33W）安全充电。";
    } else if (st.key === "limited") {
      $("pps5awHint").textContent = "55W PPS 已开启，但" + st.sub + "；待温控或场景条件放开后自动恢复 5A 满血档。";
    } else if (st.key === "active") {
      $("pps5awHint").textContent = "55W PPS 已激活运行中；按温度档自动限流：<41°C 5A / 41–42.9°C 3A / ≥43°C 2A（系统图标可能仍显示 33W，以实际功率为准）。";
    } else if (st.key === "ready") {
      $("pps5awHint").textContent = "已开启且可以激活 55W PPS；接入支持 5A 的 PPS 充电器与线材后自动触发，并按温度档安全限流。";
    } else {
      $("pps5awHint").textContent = "本机可以激活 55W PPS（约 55W）；当前已关闭，PPS 充电将保持原厂 3A（约 33W）。";
    }
  }
}

export function renderPdWiredBoost(d) {
  var st = pdWiredBoostViewState(d);
  var sw = $("pdBoostSwitch");
  setSwitch("pdBoostSwitch", st.enabled);
  if (sw) sw.disabled = d.CFG_CHARGE_ENABLE === "0";
  var pill = $("pdBoostPill");
  if (pill) {
    pill.className = "node-pill";
    if (st.tone === "ok") pill.classList.add("ok");
    else if (st.tone === "warn" || st.tone === "danger") pill.classList.add("warn");
    else pill.classList.add("offline");
    pill.textContent = st.pillText;
  }
  if ($("pdBoostHint")) $("pdBoostHint").textContent = st.hint;
  var dis = !st.enabled || d.CFG_CHARGE_ENABLE === "0";
  var icl = $("inPdWiredIcl"); if (icl) icl.disabled = dis;
  var fcc = $("inPdWiredFcc"); if (fcc) fcc.disabled = dis;
  var blk = $("pdBoostFields");
  if (blk) {
    blk.style.opacity = dis ? "0.55" : "";
    blk.style.pointerEvents = dis ? "none" : "";
  }
}

/* ================= V3.0.1 1D：亮屏/解锁自动恢复超频刷新率卡片 ================= */

export function displayOcResultText(code) {
  var c = String(code || "").trim();
  if (!c) return "—";
  if (c === "ok") return "成功";
  if (c === "warn:verify_mismatch") return "已发送（实测档位与目标不一致）";
  if (c.indexOf("skip:") === 0) return "已跳过：" + (DISPLAY_OC_SKIP_TEXT[c] || c);
  if (c.indexOf("err:") === 0) return "失败：" + c;
  return c;
}

export function renderDisplayOc(d) {
  var maxHz = num(d.DISPLAY_MAX_HZ, 0);
  var activeHz = num(d.DISPLAY_ACTIVE_HZ, 0);
  var supported = parseHzCsv(d.DISPLAY_SUPPORTED_HZ);
  var over = maxHz > 120;
  if ($("displayOcBadge")) {
    var badge = $("displayOcBadge");
    badge.className = "badge";
    if (over) {
      badge.classList.add("ok");
      badge.textContent = "已检测 " + maxHz + "Hz";
    } else {
      badge.textContent = "未检测到超频";
    }
  }
  if ($("displayOcHint")) {
    $("displayOcHint").textContent = over
      ? ("已检测到 " + maxHz + "Hz 超频档位（兼容 DTBO OC / KO OC），支持：" + (supported.length ? (supported.join(" / ") + " Hz") : (maxHz + " Hz")) + "；解锁/亮屏后自动逐级跳板恢复")
      : "当前未检测到 >120Hz 档位，可先点刷新档位";
  }
  var targetCfg = num(d.CFG_DISPLAY_OC_TARGET_HZ, 0);
  var stepCfg = num(d.CFG_DISPLAY_OC_STEP_HZ, 130);
  var trigCfg = d.CFG_DISPLAY_OC_TRIGGER === "wake" ? "wake" : "unlock";
  if ($("displayOcTargetValue")) {
    $("displayOcTargetValue").textContent = targetCfg > 0
      ? (targetCfg + " Hz")
      : ("自动最高档" + (over ? (" (" + maxHz + "Hz)") : ""));
  }
  if ($("displayOcStepValue")) {
    $("displayOcStepValue").textContent = stepCfg > 0
      ? (stepCfg + " Hz" + (stepCfg === 130 ? "（推荐）" : ""))
      : "单发目标档（不跳板）";
  }
  if ($("displayOcTriggerValue")) $("displayOcTriggerValue").textContent = trigCfg === "wake" ? "亮屏即触发" : "解锁后（推荐）";
  setSwitch("displayOcSwitch", d.CFG_DISPLAY_OC_RESTORE_ENABLE === "1");
  if ($("displayOcMax")) $("displayOcMax").textContent = maxHz > 0 ? (maxHz + " Hz") : "—";
  if ($("displayOcActive")) $("displayOcActive").textContent = activeHz > 0 ? (activeHz + " Hz") : "—";
  if ($("displayOcSupported")) $("displayOcSupported").textContent = supported.length ? (supported.join(", ") + " Hz") : "—";
  if ($("displayOcRunning")) {
    var running = d.DISPLAY_OC_RUNNING === "1";
    var pid = num(d.DISPLAY_OC_PID, 0);
    $("displayOcRunning").textContent = running ? ("运行中 (PID " + pid + ")") : "未运行";
  }
  if ($("displayOcPid")) $("displayOcPid").textContent = num(d.DISPLAY_OC_PID, 0) > 0 ? String(d.DISPLAY_OC_PID) : "—";
  if ($("displayOcLastResult")) $("displayOcLastResult").textContent = displayOcResultText(d.DISPLAY_OC_LAST_RESULT);
  if ($("displayOcLastTs")) $("displayOcLastTs").textContent = d.DISPLAY_OC_LAST_TS || "—";
  if ($("displayOcKickCount")) $("displayOcKickCount").textContent = String(num(d.DISPLAY_OC_KICK_COUNT, 0));
}
