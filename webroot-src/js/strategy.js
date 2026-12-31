/* 梦华 Ace 5 Pro 工具箱 WebUI — strategy 模块：纯函数（无顶层 DOM 访问，供 overview/tuning/diag/selftest 复用） */

export var PROTO_PRESET_LABELS = {
  auto: "自动",
  ufcs: "仅 UFCS",
  pps: "仅 PPS",
  svooc: "仅 SuperVOOC"
};

export var APP_CHARGE_PROFILE_LABELS = {
  off: "未生效",
  default: "原样",
  gentle: "温和控温",
  cap: "亮屏限流",
  bypass: "优先旁路",
  bypass_low_soc: "优先旁路 · 电量不足",
  bypass_unavail: "优先旁路 · 不可用"
};

export var LZ4KDS_BLOCK_REASON_TEXT = {
  not_ksu: "未检测到 KernelSU 环境",
  ksu_late_load: "KernelSU 为 late-load 模式，不支持 preinit",
  bad_arch: "架构不是 arm64",
  bad_pagesize: "内核页大小不是 4K",
  kmi_mismatch: "内核不在 GKI 6.6-android15-8 4K 分支（需 ColorOS 15/16/17 官方内核）",
  vendor_zsmalloc_missing: "机内缺少原厂 oplus_bsp_zsmalloc.ko",
  export_crc_mismatch: "本机下游模块导出符号 CRC 与内置 KO 不匹配，已拒绝加载",
  ko_asset_missing: "模块包缺少 ZRAM KO 资产",
  metadata_low_space: "/metadata 剩余空间不足 10 MiB",
  conf_write_failed: "写入 preinit 配置失败",
  preinit_dir_failed: "创建 preinit 目录失败",
  ko_copy_failed: "拷贝 ZRAM KO 资产失败",
  ksud_refresh_failed: "刷新 KernelSU initrc 失败",
  metadata_remove_failed: "清理 KernelSU metadata 副本失败"
};

export function protoPresetLabel(v) {
  var k = String(v == null ? "" : v).trim();
  return PROTO_PRESET_LABELS[k] || PROTO_PRESET_LABELS.auto;
}

export function appChargeProfileLabel(v) {
  var k = String(v == null ? "" : v).trim();
  return APP_CHARGE_PROFILE_LABELS[k] || (k || "—");
}

/* set_conf 前端参数白名单校验：放行常规字母数字值与严格 HH:MM 时间值，杜绝 Shell 注入 */
export function isValidConfPair(pair) {
  return /^[A-Z][A-Z0-9_]*=(?:[A-Za-z0-9_-]+|(?:[01]\d|2[0-3]):[0-5]\d)$/.test(String(pair == null ? "" : pair));
}

/* HH:MM 严格校验：返回分钟数，非法返回 null */
export function parseHmStrict(s) {
  var m = /^([01]\d|2[0-3]):([0-5]\d)$/.exec(String(s == null ? "" : s).trim());
  if (!m) return null;
  return Number(m[1]) * 60 + Number(m[2]);
}

/* 手机数字键盘时间输入智能归一化：0300 / 300 / 3 / 3:00 / 03：00 / 03.00 -> 03:00 */
export function normalizeHmInput(raw) {
  var s = String(raw == null ? "" : raw).trim();
  if (!s) return "";
  var cleaned = s.replace(/[：.\-\s]+/g, ":");
  var cand = "";
  if (/^\d{1,4}$/.test(cleaned)) {
    if (cleaned.length <= 2) {
      cand = (cleaned.length === 1 ? "0" : "") + cleaned + ":00";
    } else if (cleaned.length === 3) {
      cand = "0" + cleaned.slice(0, 1) + ":" + cleaned.slice(1);
    } else {
      cand = cleaned.slice(0, 2) + ":" + cleaned.slice(2);
    }
  } else {
    var m = /^(\d{1,2}):(\d{1,2})$/.exec(cleaned);
    if (m) {
      cand = (m[1].length === 1 ? "0" : "") + m[1] + ":" + (m[2].length === 1 ? "0" : "") + m[2];
    }
  }
  return cand && parseHmStrict(cand) !== null ? cand : s;
}

/* 夜间时段校验：允许跨午夜，拒绝非法格式与 start == end */
export function validateNightWindow(start, end) {
  var a = parseHmStrict(start);
  if (a === null) return { ok: false, error: "开始时间格式应为 HH:MM（如 23:00 或 2300）" };
  var b = parseHmStrict(end);
  if (b === null) return { ok: false, error: "结束时间格式应为 HH:MM（如 07:00 或 0700）" };
  if (a === b) return { ok: false, error: "开始时间与结束时间不能相同" };
  return { ok: true, error: "" };
}

export function formatMiB(bytes) {
  var n = Number(bytes);
  if (!isFinite(n) || n <= 0) return "—";
  return (n / 1048576).toFixed(1) + " MiB";
}

export function formatZramRatio(orig, compr) {
  var o = Number(orig);
  var c = Number(compr);
  if (!isFinite(o) || !isFinite(c) || o <= 0 || c <= 0) return "—";
  return (o / c).toFixed(2) + "x";
}

export function zramSelftestItemState(v) {
  var s = String(v == null ? "" : v).trim();
  if (s === "" || s === "-1") return "unrun";
  if (s === "0") return "ok";
  return "bad";
}

export function zramSelftestState(codec, io) {
  var cs = zramSelftestItemState(codec);
  var is = zramSelftestItemState(io);
  if (cs === "bad" || is === "bad") return "bad";
  if (cs === "ok" && is === "ok") return "ok";
  return "unrun";
}

export function zramSelftestOk(codec, io) {
  return zramSelftestState(codec, io) === "ok";
}

/* set_conf 统一回执解释器（供普通保存、分享码导入与首次向导共用） */
export function summarizeSetConfOutcome(kv, stateStatus, opts) {
  kv = kv || {};
  var st = stateStatus || {};
  opts = opts || {};
  var fmtSize = typeof opts.formatSize === "function"
    ? opts.formatSize
    : function (mb) {
      var n = Number(mb);
      if (!isFinite(n) || n <= 0) return "—";
      if (n % 1024 === 0) return (n / 1024) + " GB";
      return Math.round(n) + " MB";
    };

  var partialFails = [];
  var lzAction = String(kv.ZRAM_LZ4KDS_ACTION || "");
  var lzMsg = "";
  if (lzAction === "enabled") lzMsg = "已自动启用内置 LZ4KDS 内核侧载，重启后生效";
  else if (lzAction === "updated") lzMsg = "已同步内置 LZ4KDS 侧载参数，重启后生效";
  else if (lzAction === "disabled") lzMsg = "已自动清理内置 LZ4KDS 侧载，重启后还原原厂";
  else if (lzAction === "blocked") {
    var lzReason = lz4kdsBlockReasonText(kv.ZRAM_LZ4KDS_BLOCK_REASON || "") || "条件不满足";
    lzMsg = "内置 LZ4KDS 门禁未通过（" + lzReason + "）";
    if (kv.ZRAM_LZ4KDS_ALGO_REVERTED) lzMsg += "，已保持原算法 " + kv.ZRAM_LZ4KDS_ALGO_REVERTED;
    partialFails.push(lzMsg);
  }

  var resolveRc7Msg = function () {
    var deferSrc = String(kv.ZRAM_LZ4KDS_DEFER_SOURCE || st.ZRAM_LZ4KDS_DEFER_SOURCE || "").trim();
    if (deferSrc === "builtin") {
      return "内置 lz4kds 已由 preinit 托管，重启后按新参数生效";
    }
    if (deferSrc === "sddc") {
      return "检测到当前 ZRAM 已激活 SDDC 压缩，已安全跳过工具箱重建";
    }
    if (deferSrc === "external" || deferSrc === "both") {
      return "检测到独立 lz4kds 模块活跃，已安全跳过工具箱重建";
    }
    if (kv.ZRAM_LZ4KDS_CONFLICT_KIND === "sddc" || st.ZRAM_LZ4KDS_CONFLICT_KIND === "sddc") {
      return "检测到当前 ZRAM 已激活 SDDC 压缩，已安全跳过工具箱重建";
    }
    var builtinOwned = kv.ZRAM_LZ4KDS_BUILTIN_OWNED === "1" ||
      st.ZRAM_LZ4KDS_BUILTIN_OWNED === "1" ||
      (st.ZRAM_LZ4KDS_BUILTIN_ENABLED === "1" && !String(st.ZRAM_LZ4KDS_EXT_ID || "").trim() && st.ZRAM_LZ4KDS_CONFLICT !== "1");
    if (builtinOwned) {
      return "内置 lz4kds 已由 preinit 托管，重启后按新参数生效";
    }
    return "检测到独立 lz4kds 模块活跃，已安全跳过工具箱重建";
  };

  var zramMsg = "";
  var zramRc = String(kv.ZRAM_APPLY_RC == null ? "" : kv.ZRAM_APPLY_RC).trim();
  if (zramRc === "7") {
    zramMsg = resolveRc7Msg();
  } else if (kv.ZRAM_CHANGED === "1") {
    if (zramRc === "0") {
      if (opts.successMsg) {
        zramMsg = "ZRAM 已按新参数重建" + (kv.ZRAM_FALLBACK === "1" ? "（配置算法不可用，已自动回退）" : "");
      } else {
        zramMsg = "ZRAM 已立即应用：" + fmtSize(kv.ZRAM_APPLIED_MB) + " · " + (kv.ZRAM_APPLIED_ALGO || "—");
        if (kv.ZRAM_FALLBACK === "1") zramMsg += "（配置算法不可用，已自动回退）";
      }
    } else {
      zramMsg = opts.successMsg
        ? ("ZRAM 配置已保存，但立即重建失败（rc=" + (zramRc || "?") + "），重启后将重试")
        : ("ZRAM 配置已保存，但立即应用失败（rc=" + (zramRc || "?") + "），重启后将重试");
      partialFails.push(zramMsg);
    }
  }

  var subsysFails = [];
  if (kv.TOUCH_APPLY_OK === "0") subsysFails.push("触控采样率立即应用/恢复失败");
  if (kv.VOLUME_SYNC_OK === "0") subsysFails.push("媒体音量 system.prop 同步失败");
  if (kv.LOW_BATT_SYNC_OK === "0") subsysFails.push("防超级省电策略同步失败");
  if (kv.CHARGE_CLEANUP_OK === "0") subsysFails.push("停用充电接管后的节点释放未完全确认");
  for (var si = 0; si < subsysFails.length; si++) partialFails.push(subsysFails[si]);

  var msg = "";
  if (opts.successMsg) {
    var parts = [opts.successMsg];
    if (kv.VOLUME_REBOOT_REQUIRED === "1") parts.push("音量阶数需重启生效");
    if (lzMsg) parts.push(lzMsg);
    if (zramMsg) parts.push(zramMsg);
    for (var fi = 0; fi < subsysFails.length; fi++) parts.push(subsysFails[fi]);
    if (kv.ZRAM_LZ4KDS_REBOOT_REQUIRED === "1" && parts.join("；").indexOf("重启") < 0) {
      parts.push("内置 LZ4KDS 侧载将在重启后生效");
    }
    msg = parts.join("；");
  } else if (kv.VOLUME_REBOOT_REQUIRED === "1" || kv.ZRAM_CHANGED === "1" || zramRc === "7" || lzMsg || subsysFails.length) {
    var msgs = [];
    if (kv.VOLUME_REBOOT_REQUIRED === "1") msgs.push("媒体音量档位已保存，重启后生效");
    if (lzMsg) msgs.push(lzMsg);
    if (zramMsg) msgs.push(zramMsg);
    if (subsysFails.length) {
      if (!msgs.length) msgs.push("配置已保存，但部分子系统未立即生效：" + subsysFails.join("、"));
      else msgs.push(subsysFails.join("、"));
    }
    msg = msgs.join("；");
  } else if (kv.DEFERRED_HIGH_TEMP === "1") {
    msg = "配置已保存；当前处于高温退回原厂状态，降温恢复后自动生效";
  } else if (kv.REPLUG_REQUIRED === "1") {
    msg = "配置已保存，请物理重新拔插充电器使其生效";
  } else {
    msg = "配置已应用并生效";
  }

  return {
    message: msg,
    hasPartialFail: partialFails.length > 0,
    partialFails: partialFails
  };
}

/* V3.4.0 阶段 5A：统一写入/应用/恢复三态回执（优先消费后端 7.1 APPLY_STAGE，向后兼容旧 KV） */
export function summarizeWriteOutcome(kv, stateStatus, opts) {
  kv = kv || {};
  opts = opts || {};
  var base = summarizeSetConfOutcome(kv, stateStatus, opts);
  var stage = String(kv.APPLY_STAGE || "").trim();
  var needReboot = kv.NEED_REBOOT === "1" || kv.VOLUME_REBOOT_REQUIRED === "1" || kv.ZRAM_LZ4KDS_REBOOT_REQUIRED === "1";
  var needReplug = kv.NEED_REPLUG === "1" || kv.REPLUG_REQUIRED === "1";
  var rolledBack = String(kv.ROLLED_BACK || "").trim();

  if (!stage) {
    return {
      stage: base.hasPartialFail ? "saved_apply_failed"
        : (needReboot ? "saved_pending_reboot"
          : (needReplug ? "saved_pending_replug" : "saved_and_applied")),
      message: base.message,
      hasPartialFail: base.hasPartialFail,
      partialFails: base.partialFails,
      needReboot: needReboot,
      needReplug: needReplug,
      rolledBack: rolledBack || "0"
    };
  }

  if (stage === "write_failed") {
    var wfMsg = "保存失败，修改仍保留" + (kv.DETAIL ? ("（" + kv.DETAIL + "）") : "");
    return {
      stage: "write_failed",
      message: wfMsg,
      hasPartialFail: true,
      partialFails: [wfMsg],
      needReboot: false,
      needReplug: false,
      rolledBack: rolledBack || "1"
    };
  }

  if (stage === "saved_apply_failed") {
    var failMsg = base.hasPartialFail ? base.message : "设置已保存，但子系统立即应用失败";
    if (rolledBack === "1" && failMsg.indexOf("已恢复原配置") < 0) {
      failMsg += "；已恢复原配置";
    } else if (rolledBack === "unknown" && failMsg.indexOf("待确认") < 0) {
      failMsg += "；恢复结果待确认，请重新读取";
    }
    return {
      stage: "saved_apply_failed",
      message: failMsg,
      hasPartialFail: true,
      partialFails: base.partialFails.length ? base.partialFails : [failMsg],
      needReboot: needReboot,
      needReplug: needReplug,
      rolledBack: rolledBack || "0"
    };
  }

  var msg = base.message;
  if (stage === "saved_pending_reboot" && msg.indexOf("重启") < 0) {
    msg += "；部分变更需重启后生效";
  } else if (stage === "saved_pending_replug" && msg.indexOf("拔插") < 0) {
    msg += "；请物理重新拔插充电线生效";
  }

  return {
    stage: stage,
    message: msg,
    hasPartialFail: base.hasPartialFail,
    partialFails: base.partialFails,
    needReboot: needReboot || stage === "saved_pending_reboot",
    needReplug: needReplug || stage === "saved_pending_replug",
    rolledBack: rolledBack || "0"
  };
}

/* V3.4.0 F11：四档字号缩放计算（跟随系统走 hostFontScale 并防 WebView textZoom 二次放大） */
export function computeEffectiveFontScale(mode, hostScale) {
  var m = String(mode == null ? "system" : mode).trim();
  if (m === "100") return 1.0;
  if (m === "115") return 1.15;
  if (m === "130") return 1.3;
  var hs = Number(hostScale);
  if (!isFinite(hs) || hs <= 0) hs = 1.0;
  var clamped = Math.min(1.35, Math.max(0.85, hs));
  return Math.round(clamped * 100) / 100;
}

/* V3.4.0 5A 样板页 ①：首页限流条与策略条二合一单一最高优先级主因裁决（纯函数） */
export function resolveHeroPrimaryReason(d) {
  d = d || {};
  var online = d.WIRED_ONLINE === "1";
  var code = String(d.LIMIT_CODE || "").trim();
  var text = String(d.LIMIT_TEXT || "").trim();
  var lvl = d.LIMIT_LEVEL === "danger" ? "danger"
    : (d.LIMIT_LEVEL === "warn" ? "warn"
      : (d.LIMIT_LEVEL === "ok" ? "ok" : "info"));
  var voter = String(d.LIMIT_VOTER || "").trim();
  var valMa = Number(d.LIMIT_VAL_MA) || 0;
  var voterText = voter ? (voter + (valMa > 0 ? (" · " + Math.round(valMa) + "mA") : "")) : "";

  var reasons = buildReasonItems(d);
  // 1) 保护 / 中断（danger / high_temp / failsafe / bypass / charge_limit）最高优先级
  var isProtCode = code === "failsafe" || code === "failsafe_breaker" || code === "high_temp" ||
    code === "low_temp" || code === "plc_bypass" || code === "charge_limit" || code === "app_bypass" ||
    lvl === "danger";
  if (online && code && code !== "unplugged" && isProtCode) {
    return {
      visible: true,
      level: lvl,
      tag: lvl === "danger" ? "保护" : "策略",
      text: text || "当前处于安全保护或停充状态",
      voterText: voterText,
      targetKey: code,
      extraCount: Math.max(0, reasons.length - 1),
      showVotersBtn: true
    };
  }

  // 2) 活跃策略（固定档 PD 提速 / 临时充满 / 停充 / 夜间慢充 / 前台联动 / 协议互斥）
  if (reasons.length > 0) {
    var top = reasons[0];
    var topLvl = top.tone === "warn" ? "warn" : (top.tone === "ok" ? "ok" : "info");
    var mergedText = (top.key === "pd_boost" && online && text && (code === "pd_boost" || code === "pd_boost_active" || code === "pd_boost_cap"))
      ? text
      : (top.label + (top.detail ? (" · " + top.detail) : ""));
    return {
      visible: true,
      level: topLvl,
      tag: top.key === "pd_boost" ? "提速" : "策略",
      text: mergedText,
      voterText: online ? voterText : "",
      targetKey: top.key,
      extraCount: Math.max(0, reasons.length - 1),
      showVotersBtn: online
    };
  }

  // 3) 常规在线限流归因
  if (online && code && code !== "unplugged") {
    return {
      visible: true,
      level: lvl,
      tag: "限流",
      text: text || "—",
      voterText: voterText,
      targetKey: code,
      extraCount: 0,
      showVotersBtn: true
    };
  }

  return {
    visible: false,
    level: "info",
    tag: "",
    text: "",
    voterText: "",
    targetKey: "",
    extraCount: 0,
    showVotersBtn: false
  };
}

/* V3.4.0 5A 样板页 ②：夜间慢充三态文案（未启用 / 已启用未到时 / 执行中，跨日标「次日」） */
export function formatNightWindowSummary(d) {
  d = d || {};
  var on = d.CFG_NIGHT_MODE_ENABLE === "1";
  var active = d.NIGHT_MODE_ACTIVE === "1";
  var start = String(d.CFG_NIGHT_START_HM || "23:00").trim() || "23:00";
  var end = String(d.CFG_NIGHT_END_HM || "07:00").trim() || "07:00";
  var sMin = parseHmStrict(start);
  var eMin = parseHmStrict(end);
  var crossDay = (sMin !== null && eMin !== null && eMin < sMin);
  var endLabel = (crossDay ? "次日 " : "") + end;
  var windowText = start + " 至 " + endLabel;

  if (!on) {
    return {
      state: "off",
      tone: "offline",
      pillText: "已关闭",
      windowText: windowText,
      hint: "已关闭 · 开启后仅在 " + windowText + " 期间收紧温控与电流，时段外自动恢复常规策略；时间支持直接输 4 位数字（如 0300）自动补冒号。"
    };
  }
  if (active) {
    var th = (Number(d.NIGHT_EFF_THERMAL_TARGET) || Number(d.CFG_NIGHT_THERMAL_TARGET) || 380) / 10;
    var cap = Number(d.NIGHT_EFF_CAP_MAX);
    if (!isFinite(cap)) cap = Number(d.CFG_NIGHT_CAP_MAX) || 0;
    var capTxt = cap > 0 ? ("限流 " + Math.round(cap) + " mA") : "不额外限流";
    return {
      state: "active",
      tone: "ok",
      pillText: "执行中",
      windowText: windowText,
      hint: "执行中（至 " + endLabel + " 结束）：温控目标 " + th.toFixed(1) + "°C，" + capTxt + "。"
    };
  }
  return {
    state: "scheduled",
    tone: "info",
    pillText: "已启用 · 未到时",
    windowText: windowText,
    hint: "已启用，尚未到时 · 下次 " + start + " 开始（" + windowText + "），时段外保持常规策略。"
  };
}

export function lz4kdsBlockReasonText(code) {
  var raw = String(code == null ? "" : code).trim();
  if (!raw) return "";
  if (raw.indexOf("external_conflict:") === 0) {
    return "外部独立模块 " + raw.slice("external_conflict:".length) + " 正在接管 ZRAM";
  }
  return LZ4KDS_BLOCK_REASON_TEXT[raw] || raw;
}

/* 内置 LZ4KDS 侧载状态：active / pending / disabled / unsupported */
export function zramLz4kdsState(d) {
  d = d || {};
  if (d.ZRAM_LZ4KDS_BUILTIN_SUPPORTED !== "1") {
    return {
      key: "unsupported",
      tone: "offline",
      label: "不支持",
      reason: lz4kdsBlockReasonText(d.ZRAM_LZ4KDS_BUILTIN_BLOCK_REASON)
    };
  }
  if (d.ZRAM_LZ4KDS_BUILTIN_ACTIVE === "1") {
    return { key: "active", tone: "ok", label: "已生效", reason: "" };
  }
  if (d.ZRAM_LZ4KDS_BUILTIN_ENABLED === "1") {
    return { key: "pending", tone: "warn", label: "待重启生效", reason: "" };
  }
  return { key: "disabled", tone: "offline", label: "已禁用", reason: "" };
}

/* 55W PPS 统一前端展示态（合并 DTBO 与内核路径，不区分底层实现方式） */
export function pps55wViewState(d) {
  d = d || {};
  var dtbo5a = d.DTBO_PPS_5A === "1";
  var unlockable = d.POLICY_PPS_55W_UNLOCKABLE === "1";
  var koFallback = d.KO_FALLBACK === "1";
  var canActivate = dtbo5a || (unlockable && !koFallback);
  var pps5aOn = d.CFG_PPS_5A_ENABLE !== "0";
  var koOn = d.CFG_PPS_55W_KO_ENABLE === "1";
  var enabled = pps5aOn && (dtbo5a || koOn);
  if (d.CFG_CHARGE_ENABLE === "0") {
    return {
      key: "master_off",
      tone: "offline",
      canActivate: canActivate,
      enabled: enabled,
      label: "控充已停用",
      sub: "充电总开关已关闭 · 未接管"
    };
  }
  var notOffline = d.WIRED_ONLINE !== "0";
  var ppsEff = Number(d.PPS_CAP_EFF);
  var ppsCap5a = d.CHARGE_TYPE === "8" && isFinite(ppsEff) && ppsEff >= 4000;
  var koAct = d.PPS_55W_KO_ACTIVE === "1";
  var dynRaw = d.DYN_CAP;
  var dynNum = (dynRaw !== undefined && dynRaw !== "") ? Number(dynRaw) : NaN;
  var hasDyn = isFinite(dynNum) && dynNum > 0;
  if (!canActivate) {
    return {
      key: "unavailable",
      tone: "offline",
      canActivate: false,
      enabled: false,
      label: "暂不可用",
      sub: "不满足条件，自动回落 33W"
    };
  }
  if (!enabled) {
    return {
      key: "off",
      tone: "offline",
      canActivate: true,
      enabled: false,
      label: "未开启",
      sub: "可以激活 · 点击开启 55W"
    };
  }
  if (notOffline && (koAct || ppsCap5a)) {
    if (hasDyn && dynNum < 4000) {
      return {
        key: "limited",
        tone: "warn",
        canActivate: true,
        enabled: true,
        label: "当前受限",
        sub: "当前动态上限 " + Math.round(dynNum) + " mA（未运行在 5A 满血档）"
      };
    }
    if (koAct || (ppsCap5a && hasDyn && dynNum >= 4000)) {
      return {
        key: "active",
        tone: "ok",
        canActivate: true,
        enabled: true,
        label: "已激活",
        sub: "55W PPS 运行中"
      };
    }
    return {
      key: "ready",
      tone: "ok",
      canActivate: true,
      enabled: true,
      label: "可以激活",
      sub: "已握手 PPS · 等待 5A 满血档"
    };
  }
  return {
    key: "ready",
    tone: "ok",
    canActivate: true,
    enabled: true,
    label: "可以激活",
    sub: "接入 5A PPS 自动触发"
  };
}

/* V3.3.0 阶段 4B：固定档 PD (9V) 有线提速统一展示态（纯函数，优雅兼容旧后端） */
export function pdWiredBoostViewState(d) {
  d = d || {};
  var masterOff = d.CFG_CHARGE_ENABLE === "0";
  var enabled = d.CFG_PD_WIRED_BOOST_ENABLE === "1";
  var active = !masterOff && enabled && (d.PD_WIRED_BOOST_ACTIVE === "1" || d.PD_WIRED_BOOST_STATE === "active");
  var st = String(d.PD_WIRED_BOOST_STATE || "").trim();
  var effIcl = Math.round(Number(d.PD_WIRED_EFF_ICL_MA) || Number(d.CFG_PD_WIRED_ICL_MA) || 2200);
  var effFcc = Math.round(Number(d.PD_WIRED_EFF_FCC_MA) || Number(d.CFG_PD_WIRED_FCC_MA) || 2200);
  if (masterOff) {
    return {
      key: "master_off",
      tone: "offline",
      enabled: enabled,
      active: false,
      pillText: "控充已停用",
      dirTag: "",
      protoLabel: "PD (不接管)",
      hint: "充电接管总开关已关闭，固定档 PD 提速不会介入，所有节点保持原厂释放。"
    };
  }
  if (!enabled) {
    return {
      key: "off",
      tone: "offline",
      enabled: false,
      active: false,
      pillText: "已关闭",
      dirTag: "",
      protoLabel: "PD (不接管)",
      hint: "默认关闭。开启后仅在握手固定 9V PD（≥8V）且温度安全时受控提升 WIRED_ICL / WIRED_FCC；绝不误触电脑 5V USB 口，拔线或掉回 5V 自动释放。"
    };
  }
  if (active) {
    return {
      key: "active",
      tone: "ok",
      enabled: true,
      active: true,
      pillText: "PD 提速生效中",
      dirTag: "PD 提速中",
      protoLabel: "PD 9V 提速",
      hint: "固定档 PD (9V) 提速生效中：输入上限 " + effIcl + " mA · 电池端上限 " + effFcc + " mA，已同步接入温控闭环、亮屏上限与停充仲裁。"
    };
  }
  if (st === "low_vbus") {
    return {
      key: "low_vbus",
      tone: "warn",
      enabled: true,
      active: false,
      pillText: "5V 未升压让渡",
      dirTag: "PD 待升压",
      protoLabel: "PD (5V 未升压)",
      hint: "当前总线电压低于 8V（未握手 9V PD 档位），已主动保持原厂策略不强提电流，避免拉死 5V 弱头。"
    };
  }
  if (st === "high_temp") {
    return {
      key: "high_temp",
      tone: "warn",
      enabled: true,
      active: false,
      pillText: "高温交还原厂",
      dirTag: "PD 高温退回",
      protoLabel: "PD (高温退回)",
      hint: "电池温度已触达退回阈值，固定档 PD 提速已自动释放 WIRED_ICL / WIRED_FCC 交还原厂温控。"
    };
  }
  if (st === "bypass") {
    return {
      key: "bypass",
      tone: "warn",
      enabled: true,
      active: false,
      pillText: "停充/旁路让渡",
      dirTag: "PD 让渡中",
      protoLabel: "PD (旁路让渡)",
      hint: "当前处于自定义停充或旁路供电状态，固定档 PD 提速已自动释放节点让渡。"
    };
  }
  if (st === "failsafe") {
    return {
      key: "failsafe",
      tone: "danger",
      enabled: true,
      active: false,
      pillText: "保护锁存",
      dirTag: "PD 保护中",
      protoLabel: "PD (保护中)",
      hint: "已触发安全保护锁存，固定档 PD 提速已暂停并释放全部投票节点。"
    };
  }
  if (st === "node_unavail") {
    return {
      key: "node_unavail",
      tone: "offline",
      enabled: true,
      active: false,
      pillText: "节点不可用",
      dirTag: "PD 不可用",
      protoLabel: "PD (不接管)",
      hint: "当前内核未暴露 WIRED_ICL / WIRED_FCC 控制节点，固定档 PD 提速自动跳过。"
    };
  }
  return {
    key: "standby",
    tone: "ok",
    enabled: true,
    active: false,
    pillText: "已开启 · 待接入 9V PD",
    dirTag: "PD 已开",
    protoLabel: "PD (待升 9V)",
    hint: "已开启。接入固定 9V PD 充电头/充电宝（VBUS ≥ 8V）时自动激活；接入 UFCS / SVOOC / PPS 或电脑 5V 口时自动旁路不介入。"
  };
}

/* 总览页统一归因条：返回当前生效策略条目（无任何策略时返回空数组） */
export function buildReasonItems(d) {
  d = d || {};
  var out = [];
  if (d.PD_WIRED_BOOST_ACTIVE === "1" && d.CFG_CHARGE_ENABLE !== "0") {
    var pdIcl = Math.round(Number(d.PD_WIRED_EFF_ICL_MA) || Number(d.CFG_PD_WIRED_ICL_MA) || 2200);
    var pdFcc = Math.round(Number(d.PD_WIRED_EFF_FCC_MA) || Number(d.CFG_PD_WIRED_FCC_MA) || 2200);
    out.push({
      key: "pd_boost",
      tone: "ok",
      label: "固定档 PD 提速",
      detail: "ICL " + pdIcl + "mA · FCC " + pdFcc + "mA"
    });
  }
  if (d.TEMP_FULL_ONCE_ACTIVE === "1") {
    out.push({ key: "temp_full", tone: "ok", label: "本次临时充满 100%", detail: "拔线还原" });
  }
  var mode = String(d.CHARGE_LIMIT_ACT_MODE || "off");
  var limitSoc = Math.round(Number(d.CFG_CHARGE_LIMIT_SOC));
  if (!isFinite(limitSoc) || limitSoc <= 0) limitSoc = 85;
  if (mode === "suspend_mmi") {
    out.push({ key: "charge_limit", tone: "warn", label: "停充中", detail: "阈值 " + limitSoc + "%" });
  } else if (mode === "plc_passthrough") {
    out.push({ key: "charge_limit", tone: "info", label: "PLC 旁路让渡", detail: "阈值 " + limitSoc + "%" });
  }
  if (d.NIGHT_MODE_ACTIVE === "1") {
    var th = Number(d.NIGHT_EFF_THERMAL_TARGET);
    if (!isFinite(th) || th <= 0) th = 380;
    var cap = Number(d.NIGHT_EFF_CAP_MAX);
    if (!isFinite(cap) || cap < 0) cap = 0;
    out.push({
      key: "night",
      tone: "info",
      label: "夜间慢充",
      detail: "温控目标 " + (th / 10).toFixed(1) + "°C · " + (cap > 0 ? ("限流 " + Math.round(cap) + " mA") : "不限流")
    });
  }
  if (d.APP_CHARGE_ACTIVE === "1") {
    var pkg = String(d.APP_CHARGE_FG_PKG || "").trim();
    var prof = appChargeProfileLabel(d.APP_CHARGE_PROFILE);
    out.push({
      key: "app",
      tone: "info",
      label: "前台联动",
      detail: (pkg || "未知应用") + " · " + prof
    });
  }
  var preset = String(d.PROTO_PRESET_ACTIVE || "auto");
  if (preset !== "auto") {
    out.push({ key: "proto", tone: "warn", label: protoPresetLabel(preset), detail: "拔线还原" });
  }
  return out;
}

export function rectsIntersect(a, b, pad) {
  if (!a || !b) return false;
  var p = Number(pad) || 0;
  return a.left - p < b.right && a.right + p > b.left &&
    a.top - p < b.bottom && a.bottom + p > b.top;
}

/* ================= V3.3.0 阶段 4A：冰川硅碳电池真健康度格式化（纯函数） ================= */
export function formatTrueHealthSummary(d) {
  d = d || {};
  var coeffOk = d.BATT_TERM_COEFF_OK === "1";
  var rawSohNum = Number(d.BATT_RAW_SOH);
  var sohOff = Number(d.BATT_TERM_SOH_OFFSET);
  var capped = d.BATT_RAW_SOH_CAPPED === "1";
  var zeroOffset = coeffOk && d.BATT_TERM_SOH_OFFSET === "0" && d.BATT_TERM_FCC_OFFSET === "0";
  var rawSohText = "—";
  if (coeffOk && d.BATT_RAW_SOH !== undefined && d.BATT_RAW_SOH !== "" && isFinite(rawSohNum) && rawSohNum > 0) {
    var sohStr = rawSohNum.toFixed(1) + " %";
    if (capped) {
      rawSohText = "≈ " + sohStr + "（表显封顶下界）";
    } else if (isFinite(sohOff) && sohOff !== 0) {
      rawSohText = sohStr + "（表显补偿 " + (sohOff > 0 ? "+" : "") + Math.round(sohOff) + "%）";
    } else if (zeroOffset) {
      rawSohText = sohStr + "（当前无补偿偏移）";
    } else {
      rawSohText = sohStr;
    }
  }

  var rawFccNum = Number(d.BATT_RAW_FCC);
  var fccOff = Number(d.BATT_TERM_FCC_OFFSET);
  var designCap = Number(d.BATT_DESIGN_CAP);
  var dispFccRaw = (d.HEALTH_FCC !== undefined && d.HEALTH_FCC !== "") ? d.HEALTH_FCC : d.BATT_FCC;
  var dispFccNum = Number(dispFccRaw);
  var actualDeltaNum = NaN;
  if (d.BATT_FCC_ACTUAL_DELTA !== undefined && d.BATT_FCC_ACTUAL_DELTA !== "" && isFinite(Number(d.BATT_FCC_ACTUAL_DELTA))) {
    actualDeltaNum = Math.round(Number(d.BATT_FCC_ACTUAL_DELTA));
  } else if (dispFccRaw !== undefined && dispFccRaw !== "" && isFinite(dispFccNum) && dispFccNum > 0 && isFinite(rawFccNum) && rawFccNum > 0) {
    actualDeltaNum = Math.round(dispFccNum) - Math.round(rawFccNum);
  } else if (isFinite(fccOff) && fccOff !== 0 && isFinite(rawSohNum) && rawSohNum > 0) {
    actualDeltaNum = Math.trunc((fccOff * Math.floor(rawSohNum)) / 100);
  }
  var rawFccMin = (d.BATT_RAW_FCC_MIN !== undefined && d.BATT_RAW_FCC_MIN !== "") ? Number(d.BATT_RAW_FCC_MIN) : NaN;
  var rawFccMax = (d.BATT_RAW_FCC_MAX !== undefined && d.BATT_RAW_FCC_MAX !== "") ? Number(d.BATT_RAW_FCC_MAX) : NaN;
  var hasCappedRange = capped && isFinite(rawFccMin) && rawFccMin > 0 && isFinite(rawFccMax) && rawFccMax > rawFccMin;
  var rawFccText = "—";
  if (coeffOk && d.BATT_RAW_FCC !== undefined && d.BATT_RAW_FCC !== "" && isFinite(rawFccNum) && rawFccNum > 0) {
    var fccHead = "";
    var fccNotes = [];
    if (capped) {
      if (hasCappedRange) {
        fccHead = Math.round(rawFccMin) + "–" + Math.round(rawFccMax) + " mAh";
        fccNotes.push("表显封顶估算区间");
      } else {
        var lb = (isFinite(rawFccMin) && rawFccMin > 0) ? Math.round(rawFccMin) : Math.round(rawFccNum);
        fccHead = "≥ " + lb + " mAh";
        fccNotes.push("表显封顶下界");
      }
    } else {
      fccHead = Math.round(rawFccNum) + " mAh";
    }
    if (isFinite(designCap) && designCap > 0) {
      if (hasCappedRange) {
        var pctLo = ((rawFccMin / designCap) * 100).toFixed(1);
        var pctHi = ((rawFccMax / designCap) * 100).toFixed(1);
        fccNotes.push("占设计 " + (pctLo === pctHi ? (pctLo + "%") : (pctLo + "–" + pctHi + "%")));
      } else {
        fccNotes.push("占设计 " + ((rawFccNum / designCap) * 100).toFixed(1) + "%");
      }
    }
    if (hasCappedRange) {
      var dMin = (d.BATT_FCC_DELTA_MIN !== undefined && d.BATT_FCC_DELTA_MIN !== "" && isFinite(Number(d.BATT_FCC_DELTA_MIN)))
        ? Math.round(Number(d.BATT_FCC_DELTA_MIN)) : NaN;
      var dMax = (d.BATT_FCC_DELTA_MAX !== undefined && d.BATT_FCC_DELTA_MAX !== "" && isFinite(Number(d.BATT_FCC_DELTA_MAX)))
        ? Math.round(Number(d.BATT_FCC_DELTA_MAX)) : NaN;
      if ((!isFinite(dMin) || !isFinite(dMax)) && dispFccRaw !== undefined && dispFccRaw !== "" && isFinite(dispFccNum) && dispFccNum > 0) {
        var da = Math.round(dispFccNum) - Math.round(rawFccMax);
        var db = Math.round(dispFccNum) - Math.round(rawFccMin);
        dMin = Math.min(da, db);
        dMax = Math.max(da, db);
      }
      if (isFinite(dMin) && isFinite(dMax) && (dMin !== 0 || dMax !== 0)) {
        if (dMin > dMax) { var tmpD = dMin; dMin = dMax; dMax = tmpD; }
        if (dMin !== dMax) {
          var rangeSign = dMin >= 0 ? "+" : "";
          var rangeStr = rangeSign + dMin + "–" + dMax + " mAh";
          if (isFinite(fccOff) && fccOff !== 0 && (Math.round(fccOff) < dMin || Math.round(fccOff) > dMax)) {
            fccNotes.push("实际补偿 " + rangeStr + " / 档位系数 " + (fccOff > 0 ? "+" : "") + Math.round(fccOff) + " mAh");
          } else {
            fccNotes.push("实际补偿 " + rangeStr);
          }
        } else if (isFinite(fccOff) && fccOff !== 0) {
          fccNotes.push("档位系数 " + (fccOff > 0 ? "+" : "") + Math.round(fccOff) + " mAh");
        }
      } else if (isFinite(fccOff) && fccOff !== 0) {
        fccNotes.push("档位系数 " + (fccOff > 0 ? "+" : "") + Math.round(fccOff) + " mAh");
      }
    } else if (isFinite(actualDeltaNum) && actualDeltaNum !== 0) {
      var dSign = actualDeltaNum > 0 ? "+" : "";
      if (isFinite(fccOff) && fccOff !== 0 && Math.round(fccOff) !== actualDeltaNum) {
        var cSign = fccOff > 0 ? "+" : "";
        fccNotes.push("实际补偿 " + dSign + actualDeltaNum + " mAh / 档位系数 " + cSign + Math.round(fccOff) + " mAh");
      } else {
        fccNotes.push("实际补偿 " + dSign + actualDeltaNum + " mAh");
      }
    } else if (isFinite(fccOff) && fccOff !== 0) {
      fccNotes.push("档位系数 " + (fccOff > 0 ? "+" : "") + Math.round(fccOff) + " mAh");
    }
    rawFccText = fccNotes.length
      ? (fccHead + "（" + fccNotes.join(" · ") + "）")
      : fccHead;
  }

  var qmaxNum = Number(d.BATT_QMAX_MAH);
  var qmaxText = (d.BATT_QMAX_MAH !== undefined && d.BATT_QMAX_MAH !== "" && isFinite(qmaxNum) && qmaxNum > 0)
    ? (Math.round(qmaxNum) + " mAh")
    : "—";

  var c1 = Number(d.CELL1_MV);
  var c2 = Number(d.CELL2_MV);
  var cdiff = Number(d.CELL_DIFF_MV);
  var cellsText = "—";
  if (d.CELL1_MV !== undefined && d.CELL1_MV !== "" && d.CELL2_MV !== undefined && d.CELL2_MV !== "" &&
      isFinite(c1) && isFinite(c2) && c1 > 0 && c2 > 0) {
    var diffVal = (d.CELL_DIFF_MV !== undefined && d.CELL_DIFF_MV !== "" && isFinite(cdiff) && cdiff >= 0)
      ? Math.round(cdiff)
      : Math.abs(Math.round(c1 - c2));
    cellsText = Math.round(c1) + " / " + Math.round(c2) + " mV（压差 " + diffVal + " mV）";
  }

  var fvDecRaw = d.BATT_FV_DEC_MV;
  var fvDecNum = Number(fvDecRaw);
  var fvDecText = "—";
  if (fvDecRaw !== undefined && fvDecRaw !== "" && isFinite(fvDecNum) && fvDecNum >= 0) {
    fvDecText = Math.round(fvDecNum) === 0
      ? "0 mV（尚未触发循环扣压）"
      : ("-" + Math.round(fvDecNum) + " mV（原厂循环老化扣压）");
  }

  var estFcc = Number(d.CSV_EST_FCC_MAH);
  var estSamples = Math.round(Number(d.CSV_EST_SAMPLES));
  var avgIr = Number(d.CSV_AVG_IR_MOHM);
  var csvTrendText = "—";
  var trendBits = [];
  if (d.CSV_EST_FCC_MAH !== undefined && d.CSV_EST_FCC_MAH !== "" && isFinite(estFcc) && estFcc > 0) {
    trendBits.push(Math.round(estFcc) + " mAh" + (isFinite(estSamples) && estSamples > 0 ? ("（近 " + estSamples + " 次）") : ""));
  }
  if (d.CSV_AVG_IR_MOHM !== undefined && d.CSV_AVG_IR_MOHM !== "" && isFinite(avgIr) && avgIr > 0) {
    trendBits.push("阻抗 " + avgIr.toFixed(1) + " mΩ");
  }
  if (trendBits.length) csvTrendText = trendBits.join(" · ");

  var designCapText = (d.BATT_DESIGN_CAP !== undefined && d.BATT_DESIGN_CAP !== "" && isFinite(designCap) && designCap > 0)
    ? (Math.round(designCap) + " mAh")
    : "—";

  var termVbat = Number(d.BATT_TERM_VBAT_UV);
  var termVbatMv = (isFinite(termVbat) && termVbat > 0) ? Math.round(termVbat / 1000) : 0;
  var termVbatLabel = termVbatMv > 0 ? ("（" + termVbatMv + " mV）") : "";
  var belowMinFlag = d.BATT_TERM_BELOW_MIN;
  var vbatSrc = String(d.BATT_TERM_VBAT_SRC || "").trim();
  var isEstimatedSrc = vbatSrc === "default_3100" || vbatSrc === "config";
  var estMv = termVbatMv > 0 ? termVbatMv : 3100;
  var explainText = coeffOk
    ? (isEstimatedSrc
      ? (zeroOffset
        ? ("按" + (vbatSrc === "config" ? "配置" : "默认") + " " + estMv + " mV 截止电压估算（未读到实时选票），当前档位无补偿偏移，系统表显即原始值（纯只读）。")
        : ("按" + (vbatSrc === "config" ? "配置" : "默认") + " " + estMv + " mV 截止电压估算硅碳补偿档位（未读到实时选票 · 纯只读）。"))
      : (zeroOffset
        ? (belowMinFlag === "1"
          ? ("当前截止电压" + termVbatLabel + "低于设备树补偿起算档，内核未叠加偏移，系统表显即原始值（纯只读）。")
          : (belowMinFlag === "0"
            ? ("当前截止电压" + termVbatLabel + "已命中设备树档位，但该档补偿系数为 0，系统表显即原始值（纯只读）。")
            : ("当前截止电压" + termVbatLabel + "无补偿偏移（低于设备树补偿起算档或该档系数为 0），系统表显即原始值（纯只读）。")))
        : ("已匹配设备树硅碳补偿档位（" +
          (termVbatMv > 0 ? (termVbatMv + " mV 档 · ") : "") +
          "纯只读反推，不写入任何电池参数）。")))
    : "欧加冰川硅碳电池表显健康度通常含正向补偿；升级或读取设备树补偿表后将自动反推未补偿原始值（纯只读）。";

  return {
    coeffOk: coeffOk,
    capped: capped,
    designCapText: designCapText,
    rawSohText: rawSohText,
    rawFccText: rawFccText,
    qmaxText: qmaxText,
    cellsText: cellsText,
    fvDecText: fvDecText,
    csvTrendText: csvTrendText,
    explainText: explainText
  };
}

/* ================= V3.3.0 阶段 4C：Votable 选票透视字典与纯函数解析 ================= */
export var VOTABLE_ALLOWLIST = [
  "UFCS_CURR",
  "PPS_CURR",
  "VOOC_CURR",
  "WIRED_FCC",
  "WIRED_ICL",
  "FV_MAX",
  "CHG_DISABLE",
  "UFCS_DISABLE",
  "PPS_DISABLE",
  "VOOC_DISABLE",
  "VOOC_NOT_ALLOW",
  "PPS_NOT_ALLOW",
  "UFCS_NOT_ALLOW",
  "GAUGE_SHUTDOWN_VOLTAGE",
  "GAUGE_TERM_VOLTAGE",
  "TARGET_SHUTDOWN_VOLTAGE",
  "TARGET_TERM_VOLTAGE",
  "COOL_DOWN",
  "PD_CURR",
  "USB_ICL"
];

export var VOTABLE_QUICK_NODES = [
  "UFCS_CURR",
  "PPS_CURR",
  "VOOC_CURR",
  "WIRED_FCC",
  "WIRED_ICL",
  "FV_MAX",
  "CHG_DISABLE"
];

export var OPLUS_VOTER_DICT = {
  DEBUG_FORCE_CLIENT:      "强制覆盖（工具箱/调试强控）",
  BATT_TEMP_VOTER:         "电池温控保护",
  SHELL_TEMP_VOTER:        "机身壳温温控",
  THERMAL_VOTER:           "系统温控策略",
  SWITCH_TEMP_RANGE:       "温度区间切换禁快充",
  COOL_DOWN_VOTER:         "系统温控降流档位（CoolDown）",
  LED_ON_VOTER:            "亮屏充电限流",
  SCREEN_ON_VOTER:         "亮屏充电限流",
  ADAPTER_IMAX_VOTER:      "充电头最大输出电流上限",
  ADAPTER_POWER_VOTER:     "适配器额定功率上限",
  CABLE_MAX_VOTER:         "数据线规格/eMark 上限",
  EMARK_VOTER:             "数据线 eMark 电流上限",
  IBUS_OVER_VOTER:         "输入总线过流保护",
  IBAT_OVER_VOTER:         "电芯过流保护",
  BAD_SUBBOARD_VOTER:      "副板/尾插异常保护",
  SVOOC_CURR_OCP_VOTER:    "SuperVOOC 过流保护",
  VERITY_VOTER:            "系统完整性/校验保护",
  MAX_VOTER:               "协议/路径最大电流上限",
  BASE_MAX_VOTER:          "基础硬件最大电流上限",
  VBAT_OVER_VOTER:         "电芯过压保护",
  TFG_VOTER:               "电量计芯片高温保护（T_FG）",
  CHG_FULL_VOTER:          "满充截止保护",
  BATT_FULL_VOTER:         "满充截止保护",
  BATT_BAL_VOTER:          "双电芯均衡保护",
  BATT_VOL_VOTER:          "电芯电压阶梯限流",
  BATT_CURVE_VOTER:        "原厂恒流充电阶梯曲线",
  STEP_CHG_VOTER:          "原厂分阶梯充电曲线",
  USER_VOTER:              "用户态/系统策略配置",
  CAMERA_VOTER:            "相机运行中防发热限流",
  CALL_VOTER:              "通话中防发热限流",
  GAME_VOTER:              "游戏场景温控限流",
  PLC_VOTER:               "系统旁路供电（PLC）",
  DEEP_COUNT_VOTER:        "深度充放电循环寿命保护",
  AGING_VOTER:             "电池循环老化保护",
  AGING_FFC_VOTER:         "循环老化满充电压下调",
  FFC_VOTER:               "快充末段恒压（FFC）",
  SPEC_VOTER:              "硬件规格硬上限",
  DEF_VOTER:               "内核默认兜底值",
  DEFAULT_VOTER:           "内核默认兜底值",
  HW_MAX_VOTER:            "硬件电路上限",
  COMM_VOTER:              "充电通信管理模块",
  MMI_CHG_VOTER:           "停充开关（mmi_charging_enable）",
  SUSPEND_VOTER:           "充电挂起/停充保护",
  WIRED_ONLINE_VOTER:      "有线电源接入状态",
  UFCS_VOTER:              "UFCS 协议握手上限",
  PPS_VOTER:               "PPS 协议握手上限",
  VOOC_VOTER:              "SuperVOOC 协议管理",
  PD_VOTER:                "PD 协议握手上限",
  CHG_PAUSE_VOTER:         "系统智能暂停充电（如 80% 保护）",
  CHAEGE_DISABLE_VOTER:    "内核充电禁用开关",
  CHARGE_DISABLE_VOTER:    "内核充电禁用开关",
  EIS_VOTER:               "电池内阻（EIS）检测限流",
  NON_STANDARD_VOTER:      "非标充电器/线材限流",
  PROTECT_VOTER:           "电池安全保护机制",
  WATCHDOG_VOTER:          "看门狗异常保护"
};

export function isVotableNodeName(name) {
  var k = String(name == null ? "" : name).trim();
  return VOTABLE_ALLOWLIST.indexOf(k) >= 0;
}

export function voterClientLabel(client) {
  var raw = String(client == null ? "" : client).trim();
  if (!raw) return "未知来源";
  if (OPLUS_VOTER_DICT[raw]) return OPLUS_VOTER_DICT[raw];
  var upper = raw.toUpperCase();
  if (OPLUS_VOTER_DICT[upper]) return OPLUS_VOTER_DICT[upper];
  if (upper.indexOf("FORCE") >= 0) return "强制覆盖控制";
  if (upper.indexOf("TEMP") >= 0 || upper.indexOf("THERM") >= 0 || upper.indexOf("COOL") >= 0) return "温控策略限制";
  if (upper.indexOf("LED_ON") >= 0 || upper.indexOf("SCREEN") >= 0) return "亮屏状态限流";
  if (upper.indexOf("FULL") >= 0) return "满充保护限制";
  if (upper.indexOf("ADAPTER") >= 0 || upper.indexOf("CABLE") >= 0 || upper.indexOf("EMARK") >= 0) return "充电器/线材上限";
  if (upper.indexOf("BAL") >= 0) return "双电芯均衡限制";
  if (upper.indexOf("CURVE") >= 0 || upper.indexOf("STEP") >= 0) return "分阶梯电流曲线";
  if (upper.indexOf("PLC") >= 0 || upper.indexOf("BYPASS") >= 0) return "旁路供电策略";
  if (upper.indexOf("CAMERA") >= 0) return "相机场景限流";
  if (upper.indexOf("CALL") >= 0) return "通话场景限流";
  return "内核投票来源";
}

export function voteTypeLabel(voteType) {
  var k = String(voteType == null ? "" : voteType).trim().toLowerCase();
  if (k === "min") return "取最小值 (Min)";
  if (k === "max") return "取最大值 (Max)";
  if (k === "bool" || k === "set_any") return "布尔或 (Bool)";
  return voteType ? String(voteType) : "未知仲裁";
}

export function formatVoterValue(nodeName, val) {
  var raw = String(val == null ? "" : val).trim();
  if (!raw || raw === "NA") return "—";
  var n = String(nodeName == null ? "" : nodeName).trim().toUpperCase();
  if (n.indexOf("_DISABLE") >= 0 || n.indexOf("_NOT_ALLOW") >= 0 || n === "CHG_DISABLE") {
    if (raw === "1") return "1（禁用 / 拦截）";
    if (raw === "0") return "0（放行）";
  }
  if (n === "FV_MAX" || n.indexOf("_VOLTAGE") >= 0) {
    return /^-?\d+$/.test(raw) ? (raw + " mV") : raw;
  }
  if (n.indexOf("_CURR") >= 0 || n.indexOf("_FCC") >= 0 || n.indexOf("_ICL") >= 0) {
    return /^-?\d+$/.test(raw) ? (raw + " mA") : raw;
  }
  return raw;
}

export function resolveLimitNodeName(d) {
  d = d || {};
  var code = String(d.LIMIT_CODE || "").trim().toLowerCase();
  var ctype = String(d.CHARGE_TYPE || "").trim();
  if (code.indexOf("suspend") >= 0 || code.indexOf("limit") >= 0 || code.indexOf("bypass") >= 0 || code.indexOf("plc") >= 0) {
    return "CHG_DISABLE";
  }
  if (code.indexOf("bright") >= 0 || code.indexOf("screen") >= 0) {
    if (ctype === "15") return "UFCS_CURR";
    if (ctype === "8") return "PPS_CURR";
    if (ctype === "14" || ctype === "13") return "VOOC_CURR";
    return "WIRED_FCC";
  }
  if (ctype === "15") return "UFCS_CURR";
  if (ctype === "8") return "PPS_CURR";
  if (ctype === "14" || ctype === "13") return "VOOC_CURR";
  if (ctype === "6" || ctype === "4" || ctype === "2" || ctype === "1") return "WIRED_FCC";
  return "UFCS_CURR";
}

export function parseNodeVotersKv(kv) {
  kv = kv || {};
  var node = String(kv.NODE || "").trim();
  var voteType = String(kv.VOTE_TYPE || "Unknown").trim();
  var effectiveVal = String(kv.EFFECTIVE_VAL == null ? "" : kv.EFFECTIVE_VAL).trim();
  var effectiveClient = String(kv.EFFECTIVE_CLIENT || "").trim();
  var forceActive = kv.FORCE_ACTIVE === "1";
  var forceVal = String(kv.FORCE_VAL == null ? "" : kv.FORCE_VAL).trim();
  var count = Math.max(0, Math.min(64, Math.round(Number(kv.VOTER_COUNT) || 0)));
  var voters = [];
  var activeComputed = 0;
  for (var i = 1; i <= count; i++) {
    var client = String(kv["VOTER_" + i + "_CLIENT"] || "").trim();
    if (!client) continue;
    var val = String(kv["VOTER_" + i + "_VAL"] == null ? "" : kv["VOTER_" + i + "_VAL"]).trim();
    var en = kv["VOTER_" + i + "_EN"] !== "0";
    if (en) activeComputed++;
    voters.push({
      client: client,
      label: voterClientLabel(client),
      val: val,
      valText: formatVoterValue(node, val),
      enabled: en,
      isWinner: false
    });
  }
  var vt = voteType.toLowerCase();
  var winners = [];
  if (!forceActive) {
    var effNum = Number(effectiveVal);
    var effIsNum = effectiveVal !== "" && effectiveVal !== "NA" && isFinite(effNum);
    var isBoolType = vt === "bool" || vt === "set_any";
    var matchedByVal = [];
    if (effIsNum) {
      for (var m = 0; m < voters.length; m++) {
        if (!voters[m].enabled) continue;
        var vn = Number(voters[m].val);
        if (isBoolType) {
          if (effNum !== 0 && isFinite(vn) && vn !== 0) matchedByVal.push(voters[m]);
        } else if (isFinite(vn) && vn === effNum) {
          matchedByVal.push(voters[m]);
        }
      }
    }
    var tied = kv.EFFECTIVE_TIED === "1" || matchedByVal.length > 1;
    if (tied && matchedByVal.length > 0) {
      for (var t = 0; t < matchedByVal.length; t++) {
        matchedByVal[t].isWinner = true;
        winners.push(matchedByVal[t]);
      }
    } else if (effectiveClient) {
      for (var w = 0; w < voters.length; w++) {
        if (voters[w].client === effectiveClient) {
          voters[w].isWinner = true;
          winners.push(voters[w]);
          break;
        }
      }
    } else if (matchedByVal.length === 1) {
      matchedByVal[0].isWinner = true;
      winners.push(matchedByVal[0]);
    }
  }
  var isTied = !forceActive && (kv.EFFECTIVE_TIED === "1" || winners.length > 1);
  if (!effectiveClient && winners.length === 1) {
    effectiveClient = winners[0].client;
  }
  var activeRaw = kv.ACTIVE_VOTER_COUNT;
  var activeCount = (activeRaw !== undefined && activeRaw !== "" && isFinite(Number(activeRaw)) && Number(activeRaw) >= 0)
    ? Math.round(Number(activeRaw))
    : activeComputed;
  voters.sort(function (a, b) {
    if (a.isWinner !== b.isWinner) return a.isWinner ? -1 : 1;
    if (a.enabled !== b.enabled) return a.enabled ? -1 : 1;
    var na = Number(a.val);
    var nb = Number(b.val);
    if (isFinite(na) && isFinite(nb) && na !== nb) {
      if (vt === "min") return na - nb;
      if (vt === "max" || vt === "bool" || vt === "set_any") return nb - na;
    }
    return a.client.localeCompare(b.client);
  });
  return {
    node: node,
    voteType: voteType,
    voteTypeText: voteTypeLabel(voteType),
    effectiveVal: effectiveVal,
    effectiveValText: formatVoterValue(node, effectiveVal),
    effectiveClient: effectiveClient,
    effectiveClientLabel: effectiveClient ? voterClientLabel(effectiveClient) : "",
    forceActive: forceActive,
    forceVal: forceVal,
    forceValText: formatVoterValue(node, forceVal),
    totalCount: voters.length,
    activeCount: activeCount,
    isTied: isTied,
    winners: winners,
    voters: voters
  };
}

export function formatVotersSnapshot(parsed) {
  if (!parsed || !parsed.node) return "";
  var winTxt = "";
  if (parsed.isTied && parsed.winners && parsed.winners.length > 1) {
    winTxt = " winners_tied=" + parsed.winners.map(function (w) { return w.client; }).join(",");
  } else if (parsed.effectiveClient) {
    winTxt = " winner=" + parsed.effectiveClient + " (" + parsed.effectiveClientLabel + ")";
  }
  var totalN = typeof parsed.totalCount === "number" ? parsed.totalCount : (parsed.voters ? parsed.voters.length : 0);
  var activeN = typeof parsed.activeCount === "number" ? parsed.activeCount : totalN;
  var lines = [
    "[MHT Votable Snapshot] " + parsed.node + " (" + parsed.voteTypeText + ", total=" + totalN + ", active=" + activeN + ")",
    "effective=" + (parsed.effectiveVal || "NA") + winTxt,
    "force=" + (parsed.forceActive ? ("1:" + parsed.forceVal) : "0")
  ];
  if (!parsed.voters.length) {
    lines.push("voters=(none)");
  } else {
    for (var i = 0; i < parsed.voters.length; i++) {
      var v = parsed.voters[i];
      lines.push(
        (v.isWinner ? "* " : "  ") +
        v.client + "=" + v.val +
        (v.enabled ? "" : " [disabled]") +
        " (" + v.label + ")"
      );
    }
  }
  return lines.join("\n");
}
