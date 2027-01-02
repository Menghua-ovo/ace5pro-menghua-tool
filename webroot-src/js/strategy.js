/* 梦华萤律（Menghua Tempo）WebUI — strategy 模块：纯函数（无顶层 DOM 访问，供 overview/tuning/diag/battery-detail/personalize/selftest 复用） */

import { mergeCsvMetaLines } from "./v353-w4-pure.js";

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
  unsupported_device_model: "仅一加 Ace 5 Pro（PKR110）支持内置 LZ4KDS 驱动侧载，当前机型请使用原厂内核算法",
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

/* 电池串数口径：1 -> 1S，2 -> 2S，未知返回空串，绝不冒充 2S */
export function cellSeriesLabel(d) {
  var n = Number(d && d.CELL_SERIES);
  return n === 1 ? "1S" : (n === 2 ? "2S" : "");
}

/* 解容生效值统一视图：实读优先（votable），缺失才回退配置，并标记目标/实读偏差 */
export function resolveShutdownView(d) {
  d = d || {};
  var effNum = Number(d.EFF_SHUTDOWN_VOLTAGE);
  var effMv = (d.EFF_SHUTDOWN_VOLTAGE !== undefined && d.EFF_SHUTDOWN_VOLTAGE !== "" && isFinite(effNum) && effNum > 0)
    ? Math.round(effNum) : 0;
  var real = d.EFF_SHUTDOWN_VOLTAGE_SRC === "votable" && effMv > 0;
  var cfgNum = Number(d.CFG_GAUGE_SHUTDOWN_VOLTAGE);
  var cfgMv = (d.CFG_GAUGE_SHUTDOWN_VOLTAGE !== undefined && d.CFG_GAUGE_SHUTDOWN_VOLTAGE !== "" && isFinite(cfgNum) && cfgNum > 0)
    ? Math.round(cfgNum) : 2800;
  var mv = real ? effMv : (effMv > 0 ? effMv : cfgMv);
  var on = d.CFG_SHUTDOWN_ENABLE === "1";
  return {
    mv: mv,
    real: real,
    on: on,
    cfgMv: cfgMv,
    mismatch: on && real && Math.abs(effMv - cfgMv) > 1
  };
}

/* 音量待重启判据：原厂 15 阶为系统默认值 */
export function volumePendingState(cfg, active, managed) {
  var c = Number(cfg);
  var a = Number(active);
  if (!isFinite(c) || c < 0 || !isFinite(a) || a <= 0) return false;
  if (c === 0) return a !== 15;
  return c > 0 && !(a === c && managed === true);
}

/* CSV 摘要列表纯解析：兼容 5 列新契约与 2 列旧输出（缺列落 0 不报错） */
export function parseCsvSessionLines(lines) {
  var arr = Array.isArray(lines) ? lines : String(lines == null ? "" : lines).split(/\r?\n/);
  var list = [];
  for (var i = 0; i < arr.length; i++) {
    var line = String(arr[i] || "");
    if (line.indexOf("CSV=") !== 0) continue;
    var seg = line.slice(4).split("|");
    var nm = String(seg[0] || "").trim();
    if (!nm) continue;
    list.push({
      name: nm,
      rows: Number(seg[1]) || 0,
      tsMs: parseCsvTimestampMs(nm),
      estCapMah: seg.length > 2 ? (Number(seg[2]) || 0) : 0,
      peakTempC: seg.length > 3 ? (Number(seg[3]) || 0) : 0,
      peakVbatV: seg.length > 4 ? (Number(seg[4]) || 0) : 0
    });
  }
  return mergeCsvMetaLines(list, arr);
}

/* 关闭充控时首页 4 张充电磁贴统一 offline 静默态（独立功能磁贴不在内） */
export function chargeOffTileStates(d) {
  if (!d || d.CFG_CHARGE_ENABLE !== "0") return null;
  return [
    { id: "ovPps55w", tone: "offline", mainText: "控充已停用", subText: "充电总开关已关闭 · 未接管" },
    { id: "ovLimitNight", tone: "offline", mainText: "已停用", subText: "充电总开关已关闭 · 停充/夜间未接管" },
    { id: "ovAppProto", tone: "offline", mainText: "已停用", subText: "充电总开关已关闭 · 联动未接管" },
    { id: "ovThermalBright", tone: "offline", mainText: "已停用", subText: "充电总开关已关闭 · 温控/亮屏未接管" }
  ];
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
      return "检测到当前 ZRAM 已激活 SDDC 压缩，已安全跳过本模块重建";
    }
    if (deferSrc === "external" || deferSrc === "both") {
      return "检测到独立 lz4kds 模块活跃，已安全跳过本模块重建";
    }
    if (kv.ZRAM_LZ4KDS_CONFLICT_KIND === "sddc" || st.ZRAM_LZ4KDS_CONFLICT_KIND === "sddc") {
      return "检测到当前 ZRAM 已激活 SDDC 压缩，已安全跳过本模块重建";
    }
    var builtinOwned = kv.ZRAM_LZ4KDS_BUILTIN_OWNED === "1" ||
      st.ZRAM_LZ4KDS_BUILTIN_OWNED === "1" ||
      (st.ZRAM_LZ4KDS_BUILTIN_ENABLED === "1" && !String(st.ZRAM_LZ4KDS_EXT_ID || "").trim() && st.ZRAM_LZ4KDS_CONFLICT !== "1");
    if (builtinOwned) {
      return "内置 lz4kds 已由 preinit 托管，重启后按新参数生效";
    }
    return "检测到独立 lz4kds 模块活跃，已安全跳过本模块重建";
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

  var finalStage = (stage === "saved_and_applied" && needReboot) ? "saved_pending_reboot" : stage;
  if (finalStage === "saved_pending_reboot" && msg.indexOf("重启") < 0) {
    msg += "；部分变更需重启后生效";
  }
  return {
    stage: finalStage,
    message: msg,
    hasPartialFail: base.hasPartialFail,
    partialFails: base.partialFails,
    needReboot: needReboot || finalStage === "saved_pending_reboot",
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

/* V3.6.0 Wave 3：夜间暂缓停充 / 停充防呆纯函数 */
export function nightHoldSocError(value, hyst) {
  var v = Number(value);
  if (!isFinite(v) || Math.floor(v) !== v) {
    return "夜间暂缓停充上限 NIGHT_HOLD_SOC 仅允许 0（关闭）或 70–95 的整数";
  }
  if (v === 0) return "";
  if (v < 70 || v > 95) {
    return "夜间暂缓停充上限 NIGHT_HOLD_SOC 仅允许 0（关闭）或 70–95%";
  }
  var h = Number(hyst);
  if (!isFinite(h) || h < 0) h = 3;
  if (v - h < 60) {
    return "夜间暂缓停充上限需满足 NIGHT_HOLD_SOC - CHARGE_LIMIT_HYST ≥ 60（当前回差 " + Math.round(h) + "%，上限至少 " + Math.ceil(h + 60) + "%）";
  }
  return "";
}

export function effectiveChargeLimitInfo(d) {
  d = d || {};
  var src = String(d.EFF_CHARGE_LIMIT_SOURCE || "").trim();
  var nightHold = d.NIGHT_HOLD_ACTIVE === "1" || src === "night_hold";
  var effRaw = Number(d.EFF_CHARGE_LIMIT_SOC);
  var soc = 0;
  if (isFinite(effRaw) && effRaw > 0) soc = Math.round(effRaw);
  if (soc <= 0 && nightHold) {
    var nh = Number(d.CFG_NIGHT_HOLD_SOC);
    if (isFinite(nh) && nh >= 70 && nh <= 95) soc = Math.round(nh);
  }
  if (soc <= 0) {
    var cfgLim = Number(d.CFG_CHARGE_LIMIT_SOC);
    if (isFinite(cfgLim) && cfgLim > 0) soc = Math.round(cfgLim);
  }
  return {
    nightHold: nightHold,
    soc: soc,
    source: src || (nightHold ? "night_hold" : (soc > 0 ? "charge_limit" : "none"))
  };
}

export function nightHoldEndHm(d) {
  d = d || {};
  var end = String(d.CFG_NIGHT_END_HM || "07:00").trim();
  return end || "07:00";
}

export function nightHoldLimitText(d) {
  d = d || {};
  var info = effectiveChargeLimitInfo(d);
  var soc = info.soc > 0 ? info.soc : (Number(d.CFG_NIGHT_HOLD_SOC) >= 70 ? Math.round(Number(d.CFG_NIGHT_HOLD_SOC)) : 80);
  return "夜间暂缓停充：已达 " + soc + "% 保护线（至 " + nightHoldEndHm(d) + " 自动放开充满 · 非故障）";
}

export function chargeLimitGuardText(d) {
  d = d || {};
  var info = effectiveChargeLimitInfo(d);
  var soc = info.soc > 0 ? info.soc : 85;
  return "已达您设定的 " + soc + "% 停充保护线（非故障）";
}

export function shellInjectNodeText(d) {
  d = d || {};
  if (d.SHELL_INJECT_NODE_OK !== "1") return "节点不可用";
  var tz = Math.round(Number(d.SHELL_INJECT_TZ_COUNT));
  if (isFinite(tz) && tz > 0) return "可用（" + tz + " 路温区）";
  return "节点可用";
}

/* V3.4.0 5A 样板页 ①：首页限流条与策略条二合一单一最高优先级主因裁决（纯函数） */
export function resolveHeroPrimaryReason(d) {
  d = d || {};
  var phaseCheck = String(d.CTL_PHASE || "").trim();
  var mmiHeldOnline = (phaseCheck === "charge_limit" || phaseCheck === "app_bypass" || d.CHARGE_LIMIT_ACTIVE === "1" || d.NIGHT_HOLD_ACTIVE === "1") &&
    phaseCheck !== "stopped" && phaseCheck !== "waiting_plug";
  var online = d.WIRED_ONLINE === "1" || mmiHeldOnline;
  var code = String(d.LIMIT_CODE || "").trim();
  var text = String(d.LIMIT_TEXT || "").trim();
  var lvl = d.LIMIT_LEVEL === "danger" ? "danger"
    : (d.LIMIT_LEVEL === "warn" ? "warn"
      : (d.LIMIT_LEVEL === "ok" ? "ok" : "info"));
  var voter = String(d.LIMIT_VOTER || "").trim();
  var valMa = Number(d.LIMIT_VAL_MA) || 0;
  var voterText = voter ? (voter + (valMa > 0 ? (" · " + Math.round(valMa) + "mA") : "")) : "";
  var effLim = effectiveChargeLimitInfo(d);
  var modeRaw = String(d.CHARGE_LIMIT_ACT_MODE || "off");
  var phaseRaw = String(d.CTL_PHASE || "").trim();
  var nightHoldHit = effLim.nightHold || d.NIGHT_HOLD_ACTIVE === "1";
  var nightHoldContext = nightHoldHit && (code === "night_hold" || code === "charge_limit" || phaseRaw === "charge_limit" || modeRaw === "plc_passthrough" || modeRaw === "suspend_mmi" || !code);

  var reasons = buildReasonItems(d);
  // 1) 保护 / 中断（danger / high_temp / failsafe / bypass / charge_limit）最高优先级
  var isProtCode = code === "failsafe" || code === "failsafe_breaker" || code === "high_temp" ||
    code === "low_temp" || code === "plc_bypass" || code === "charge_limit" || code === "night_hold" || code === "app_bypass" ||
    lvl === "danger";
  if (online && code && code !== "unplugged" && isProtCode) {
    var protText = text || "当前处于安全保护或停充状态";
    var protTarget = code;
    if (nightHoldContext) {
      protText = nightHoldLimitText(d);
      protTarget = "night_hold";
      if (code === "charge_limit" && modeRaw === "plc_passthrough") protText += " · PLC 旁路供电";
    } else if (code === "charge_limit") {
      protText = chargeLimitGuardText(d) + " · 跌至恢复阈值自动续充，或可在充电页点「本次临时充满 100%」";
      protTarget = "charge_limit";
    }
    return {
      visible: true,
      level: lvl,
      tag: lvl === "danger" ? "保护" : "策略",
      text: protText,
      voterText: voterText,
      targetKey: protTarget,
      extraCount: Math.max(0, reasons.length - 1),
      showVotersBtn: true
    };
  }

  // 2) 活跃策略（固定档 PD 提速 / 临时充满 / 停充 / 夜间慢充 / 前台联动 / 协议互斥）
  if (reasons.length > 0) {
    var top = reasons[0];
    var topLvl = top.tone === "warn" ? "warn" : (top.tone === "ok" ? "ok" : "info");
    var topTarget = top.key;
    var mergedText = (top.key === "pd_boost" && online && text && (code === "pd_boost" || code === "pd_boost_active" || code === "pd_boost_cap"))
      ? text
      : (top.label + (top.detail ? (" · " + top.detail) : ""));
    if (top.key === "night_hold") {
      mergedText = nightHoldLimitText(d) + (modeRaw === "plc_passthrough" ? " · PLC 旁路供电" : "");
      topTarget = "night_hold";
    }
    return {
      visible: true,
      level: topLvl,
      tag: top.key === "pd_boost" ? "提速" : "策略",
      text: mergedText,
      voterText: online ? voterText : "",
      targetKey: topTarget,
      extraCount: Math.max(0, reasons.length - 1),
      showVotersBtn: online
    };
  }

  // 3) 常规在线限流归因
  if (online && code && code !== "unplugged") {
    var regText = text || "—";
    var regTarget = code;
    if (code === "charge_limit") {
      regText = nightHoldContext ? nightHoldLimitText(d) : (chargeLimitGuardText(d) + " · 跌至恢复阈值自动续充，或可在充电页点「本次临时充满 100%」");
      regTarget = nightHoldContext ? "night_hold" : "charge_limit";
    }
    return {
      visible: true,
      level: lvl,
      tag: "限流",
      text: regText,
      voterText: voterText,
      targetKey: regTarget,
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
  var holdRaw = Number(d.CFG_NIGHT_HOLD_SOC);
  var holdSoc = (isFinite(holdRaw) && holdRaw >= 70 && holdRaw <= 95) ? Math.round(holdRaw) : 0;
  var holdTail = holdSoc > 0 ? ("夜间停充 " + holdSoc + "%（" + end + " 放开充满）。") : "";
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
      hint: "执行中（至 " + endLabel + " 结束）：温控目标 " + th.toFixed(1) + "°C，" + capTxt + "。" + holdTail
    };
  }
  return {
    state: "scheduled",
    tone: "info",
    pillText: "已启用 · 未到时",
    windowText: windowText,
    hint: "已启用，尚未到时 · 下次 " + start + " 开始（" + windowText + "），时段外保持常规策略。" + holdTail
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
  var effLim = effectiveChargeLimitInfo(d);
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
  var limitSoc = effLim.soc > 0 ? effLim.soc : Math.round(Number(d.CFG_CHARGE_LIMIT_SOC));
  if (!isFinite(limitSoc) || limitSoc <= 0) limitSoc = 85;
  var phaseNow = String(d.CTL_PHASE || "").trim();
  var nightHoldShow = d.NIGHT_HOLD_ACTIVE === "1" ||
    (String(d.EFF_CHARGE_LIMIT_SOURCE || "").trim() === "night_hold" && (phaseNow === "charge_limit" || mode === "plc_passthrough" || mode === "suspend_mmi"));
  if (nightHoldShow) {
    out.push({
      key: "night_hold",
      tone: "warn",
      label: "夜间暂缓停充",
      detail: "已达 " + limitSoc + "% 保护线（至 " + nightHoldEndHm(d) + " 自动放开充满 · 非故障）"
    });
  } else if (mode === "suspend_mmi") {
    out.push({ key: "charge_limit", tone: "warn", label: "停充中", detail: "已达您设定的 " + limitSoc + "% 停充保护线（非故障）" });
  } else if (mode === "plc_passthrough") {
    out.push({ key: "charge_limit", tone: "info", label: "PLC 旁路让渡", detail: "已达您设定的 " + limitSoc + "% 停充保护线（非故障）" });
  }
  if (d.NIGHT_MODE_ACTIVE === "1") {
    var th = Number(d.NIGHT_EFF_THERMAL_TARGET);
    if (!isFinite(th) || th <= 0) th = 380;
    var cap = Number(d.NIGHT_EFF_CAP_MAX);
    if (!isFinite(cap) || cap < 0) cap = 0;
    var nhCfg = Number(d.CFG_NIGHT_HOLD_SOC);
    var nhTxt = (isFinite(nhCfg) && nhCfg >= 70 && nhCfg <= 95) ? (" · 夜间停充 " + Math.round(nhCfg) + "%（" + nightHoldEndHm(d) + " 放开充满）") : "";
    out.push({
      key: "night",
      tone: "info",
      label: "夜间慢充",
      detail: "温控目标 " + (th / 10).toFixed(1) + "°C · " + (cap > 0 ? ("限流 " + Math.round(cap) + " mA") : "不限流") + nhTxt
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
  if (Number(d.CELL_SERIES) === 1 && d.CELL1_MV !== undefined && d.CELL1_MV !== "" && isFinite(c1) && c1 > 0) {
    cellsText = Math.round(c1) + " mV（单电芯）";
  } else if (d.CELL1_MV !== undefined && d.CELL1_MV !== "" && d.CELL2_MV !== undefined && d.CELL2_MV !== "" &&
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
  DEBUG_FORCE_CLIENT:      "强制覆盖（梦华萤律/调试强控）",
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

/* ================= V3.4.0 Wave 2（5B/5C/5D）：纯函数业务裁决与数据聚合 ================= */

function pad2Num(n) {
  return (n < 10 ? "0" : "") + String(n);
}

export function formatClockHm(tsMs) {
  var d = tsMs ? new Date(tsMs) : new Date();
  if (isNaN(d.getTime())) return "--:--";
  return pad2Num(d.getHours()) + ":" + pad2Num(d.getMinutes());
}

/* 5B.2：8 大标准状态情境统一裁决 + 保护后失读兜底（纯展示裁决，不改变后台控制优先级） */
export function resolveOverviewScenario(d, ctx) {
  ctx = ctx || {};
  var readFailed = !!ctx.readFailed || !d || typeof d !== "object";
  if (readFailed) {
    var lp = ctx.lastProtection;
    if (lp && lp.label && lp.timeText) {
      return {
        scenario: "read_failed_after_protection",
        pillText: "状态未知",
        pillCls: "danger",
        kicker: "上次检测到" + lp.label + "（" + lp.timeText + "）· 当前状态未知",
        powerText: "—",
        isProtection: true,
        blockBoostActions: true,
        detail: "读取状态失败，保留上次保护记录；请点击「重新读取」确认当前设备状态。"
      };
    }
    return {
      scenario: "read_failed",
      pillText: "读取失败",
      pillCls: "offline",
      kicker: "读取设备状态失败 · 暂不沿用陈旧数值",
      powerText: "—",
      isProtection: false,
      blockBoostActions: false,
      detail: "未能获取最新充电遥测，请点击「重新读取」或进入诊断排查。"
    };
  }

  var phase = String(d.CTL_PHASE || "").trim();
  var mmiHeldOnline = (phase === "charge_limit" || phase === "app_bypass" || d.CHARGE_LIMIT_ACTIVE === "1" || d.NIGHT_HOLD_ACTIVE === "1") &&
    phase !== "stopped" && phase !== "waiting_plug";
  var online = d.WIRED_ONLINE === "1" || mmiHeldOnline;
  var chargeOn = d.CFG_CHARGE_ENABLE !== "0";
  var rawIbat = Number(d.IBAT_MA);
  var packMw = Number(d.PACK_MW);
  if (!isFinite(rawIbat)) rawIbat = 0;
  if (!isFinite(packMw) || packMw < 0) packMw = 0;
  var netDischarging = online && rawIbat > 0 && packMw >= 50;
  var isFailsafe = phase === "failsafe" || phase === "failsafe_latched" || d.FAILSAFE_LATCHED === "1";
  var isHt = phase === "high_temp" || d.HT_HOLD === "1";
  var isBypass = phase === "bypass" || d.PLC_BYPASS === "1";
  var limAct = String(d.CHARGE_LIMIT_ACT_MODE || "off");
  var limSoc = Math.round(Number(d.CFG_CHARGE_LIMIT_SOC));
  var limHyst = Math.round(Number(d.CFG_CHARGE_LIMIT_HYST));
  if (!isFinite(limSoc) || limSoc <= 0) limSoc = 85;
  if (!isFinite(limHyst) || limHyst <= 0) limHyst = 3;
  var resumeSoc = Math.max(1, limSoc - limHyst);

  // 功率统一显示绝对值（方向由文案表达，窄屏不占额外负号宽）
  var absW = (packMw / 1000).toFixed(1);

  if (isFailsafe) {
    return {
      scenario: "failsafe",
      pillText: phase === "failsafe_latched" ? "过压熔断退回" : "过压保护停充",
      pillCls: "danger",
      kicker: "已触发过压保护 · 等待满足恢复条件",
      powerText: absW,
      isProtection: true,
      protectionLabel: "过压保护",
      blockBoostActions: true,
      detail: "已触发过压保护，提速操作已自动禁用。"
    };
  }
  if (isHt) {
    return {
      scenario: "high_temp",
      pillText: "高温交还原厂",
      pillCls: "warn",
      kicker: "已交还原厂 · 等待满足恢复条件",
      powerText: absW,
      isProtection: true,
      protectionLabel: "高温保护",
      blockBoostActions: true,
      detail: "电池温度达到退回阈值，强控与内核钩子已释放交还原厂。"
    };
  }
  if (!online) {
    return {
      scenario: "unplugged",
      pillText: "等待插电",
      pillCls: "",
      kicker: rawIbat > 0 && packMw >= 50 ? "上次充电已结束 · 电池待机放电" : "上次充电已结束 · 未接入电源",
      powerText: absW,
      isProtection: false,
      blockBoostActions: false,
      detail: "上一段充电曲线已冻结，可查看上次充电会话。"
    };
  }
  if (!chargeOn) {
    return {
      scenario: "system_managed",
      pillText: "未启用模块控充",
      pillCls: "offline",
      kicker: netDischarging ? "已接电，仍在放电 · 系统原厂管理" : "系统原厂管理 · 模块控充已关闭",
      powerText: absW,
      isProtection: false,
      blockBoostActions: true,
      detail: "充电接管总开关已关闭，仅运行独立功能。"
    };
  }
  if (limAct === "suspend_mmi" || limAct === "plc_passthrough" || phase === "charge_limit" || d.NIGHT_HOLD_ACTIVE === "1") {
    var isPlc = limAct === "plc_passthrough";
    var effInfo = effectiveChargeLimitInfo(d);
    var effLimSoc = effInfo.soc > 0 ? effInfo.soc : limSoc;
    var effResume = Math.max(1, effLimSoc - limHyst);
    var nightHoldHit = effInfo.nightHold || d.NIGHT_HOLD_ACTIVE === "1" ||
      (phase === "charge_limit" && String(d.EFF_CHARGE_LIMIT_SOURCE || "").trim() === "night_hold") ||
      (limAct === "plc_passthrough" && String(d.EFF_CHARGE_LIMIT_SOURCE || "").trim() === "night_hold");
    if (nightHoldHit) {
      var nhBase = "夜间暂缓停充：已达 " + effLimSoc + "% 保护线（至 " + nightHoldEndHm(d) + " 自动放开充满 · 非故障）";
      return {
        scenario: "charge_limit",
        pillText: "夜间暂缓停充",
        pillCls: "warn",
        kicker: isPlc ? (nhBase + " · PLC 旁路供电") : nhBase,
        powerText: packMw < 50 ? "0.0" : absW,
        isProtection: false,
        blockBoostActions: false,
        detail: isPlc ? (nhBase + "；旁路让渡态下由系统 PLC 直接供电。") : nhBase
      };
    }
    var guardBase = "已达您设定的 " + effLimSoc + "% 停充保护线（非故障）";
    return {
      scenario: "charge_limit",
      pillText: isPlc ? "旁路供电中" : "到量暂停充电",
      pillCls: "warn",
      kicker: isPlc
        ? (guardBase + " · PLC 旁路供电（降至 " + effResume + "% 后恢复）")
        : (guardBase + " · 降至 " + effResume + "% 后恢复"),
      powerText: packMw < 50 ? "0.0" : absW,
      isProtection: false,
      blockBoostActions: false,
      detail: isPlc ? ("系统 PLC 旁路直接供电给主板，减少电芯循环；" + guardBase + "。") : (guardBase + "，降至 " + effResume + "% 后自动续充，或可在充电页点「本次临时充满 100%」。")
    };
  }
  if (isBypass) {
    return {
      scenario: "system_bypass",
      pillText: "系统旁路供电",
      pillCls: "warn",
      kicker: "系统旁路供电（PLC）· 已释放接管",
      powerText: absW,
      isProtection: false,
      blockBoostActions: false,
      detail: "检测到系统旁路供电开启，关闭后自动恢复接管。"
    };
  }
  if (d.APP_CHARGE_ACTIVE === "1") {
    var fgName = String(ctx.fgAppName || d.APP_CHARGE_FG_PKG || "").trim();
    var profLabel = appChargeProfileLabel(d.APP_CHARGE_PROFILE);
    return {
      scenario: "app_rule",
      pillText: netDischarging ? "已接电，仍在放电" : "前台联动生效",
      pillCls: netDischarging ? "warn" : "ok",
      kicker: (fgName ? ("前台「" + fgName + "」· ") : "前台应用规则 · ") + profLabel + "（切出应用后结束）",
      powerText: absW,
      isProtection: false,
      blockBoostActions: false,
      detail: "当前命中前台应用规则，切出应用后自动恢复默认策略。"
    };
  }
  if (d.NIGHT_MODE_ACTIVE === "1") {
    var nEnd = String(d.CFG_NIGHT_END_HM || "07:00");
    return {
      scenario: "night_active",
      pillText: netDischarging ? "已接电，仍在放电" : "夜间慢充中",
      pillCls: netDischarging ? "warn" : "ok",
      kicker: netDischarging
        ? "已接电，仍在放电 · 夜间慢充时段"
        : ("夜间慢充执行中 · " + nEnd + " 结束"),
      powerText: absW,
      isProtection: false,
      blockBoostActions: false,
      detail: "夜间慢充正在执行，时段结束后自动恢复常规策略。"
    };
  }
  if (netDischarging) {
    return {
      scenario: "daily_discharging",
      pillText: "已接电，仍在放电",
      pillCls: "warn",
      kicker: "已接电，仍在放电（负载大于当前充入功率）",
      powerText: absW,
      isProtection: false,
      blockBoostActions: false,
      detail: "当前整机耗电大于输入功率，电池净流出中。"
    };
  }
  return {
    scenario: "daily_charging",
    pillText: "",
    pillCls: "",
    kicker: (cellSeriesLabel(d) ? (cellSeriesLabel(d) + " ") : "") + "实时包功率",
    powerText: absW,
    isProtection: false,
    blockBoostActions: false,
    detail: ""
  };
}

/* 5B.4：限流节点解析（无法唯一映射时显式标记 ambiguous，弹出节点选择而非盲跳） */
export function resolveLimitNodeCandidate(d) {
  d = d || {};
  var code = String(d.LIMIT_CODE || "").trim().toLowerCase();
  var ctype = String(d.CHARGE_TYPE || "").trim();
  if (d.LIMIT_VOTABLE && isVotableNodeName(d.LIMIT_VOTABLE)) {
    return { node: String(d.LIMIT_VOTABLE).trim(), ambiguous: false, candidates: [] };
  }
  if (code.indexOf("suspend") >= 0 || code.indexOf("limit") >= 0 || code.indexOf("bypass") >= 0 || code.indexOf("plc") >= 0) {
    return { node: "CHG_DISABLE", ambiguous: false, candidates: [] };
  }
  if (ctype === "15") return { node: "UFCS_CURR", ambiguous: false, candidates: [] };
  if (ctype === "8") return { node: "PPS_CURR", ambiguous: false, candidates: [] };
  if (ctype === "14" || ctype === "13") return { node: "VOOC_CURR", ambiguous: false, candidates: [] };
  if (ctype === "6" || ctype === "4" || ctype === "2" || ctype === "1") {
    return { node: "WIRED_FCC", ambiguous: false, candidates: [] };
  }
  return {
    node: "",
    ambiguous: true,
    candidates: ["UFCS_CURR", "PPS_CURR", "VOOC_CURR", "WIRED_FCC", "WIRED_ICL", "CHG_DISABLE"]
  };
}

/* 5B.4：选票抽屉顶部白话结论生成 */
export function formatVoterConclusion(parsed) {
  if (!parsed || !parsed.node) {
    return {
      tone: "warn",
      headline: "节点未知，尚未读取有效选票",
      subline: "请在上方选择具体控制节点重新采集。"
    };
  }
  var totalN = typeof parsed.totalCount === "number" ? parsed.totalCount : (parsed.voters ? parsed.voters.length : 0);
  var activeN = typeof parsed.activeCount === "number" ? parsed.activeCount : 0;
  var countTail = activeN + " 条有效 / 共 " + totalN + " 条";
  if (parsed.forceActive) {
    return {
      tone: "warn",
      headline: "强制覆盖生效为 " + (parsed.forceValText || "—") + " · " + countTail,
      subline: "DEBUG_FORCE_CLIENT 已强制接管当前节点，下方常规投票暂被旁路。"
    };
  }
  if (activeN === 0) {
    return {
      tone: "muted",
      headline: "当前无有效限制票 · " + countTail,
      subline: "节点处于默认放行或空闲状态，当前值 " + (parsed.effectiveValText || "—") + "。"
    };
  }
  if (parsed.isTied && parsed.winners && parsed.winners.length > 1) {
    var names = parsed.winners.slice(0, 2).map(function (w) { return w.label; }).join(" / ");
    return {
      tone: "info",
      headline: parsed.winners.length + " 条同为最低值（" + (parsed.effectiveValText || "—") + "）· " + countTail,
      subline: names + (parsed.winners.length > 2 ? " 等" : "") + "并列生效，未指定唯一来源。"
    };
  }
  var winLabel = parsed.effectiveClientLabel ||
    (parsed.winners && parsed.winners[0] ? parsed.winners[0].label : "内核策略");
  return {
    tone: "ok",
    headline: winLabel + "限制为 " + (parsed.effectiveValText || "—") + " · " + countTail,
    subline: "仲裁方式：" + (parsed.voteTypeText || "未知") + "（未启用票已置灰排在列表末尾）。"
  };
}

/* 5D.2：待处理中心聚合纯函数（严守 5C.5：CFG_CHARGE_ENABLE=0 时绝不把充电域/KO 项计入待处理） */
export function buildPendingItems(d, recentChanges, ctx) {
  d = d || {};
  recentChanges = Array.isArray(recentChanges) ? recentChanges : [];
  ctx = ctx || {};
  var chargeOn = d.CFG_CHARGE_ENABLE !== "0";
  var items = [];

  // 1) 需重启生效项（同动作合并计数，按活跃功能过滤）
  var rebootFeatures = [];
  var volCfg = Math.round(Number(d.CFG_MEDIA_VOLUME_STEPS));
  var volAct = Math.round(Number(d.MEDIA_VOLUME_ACTIVE));
  if (volumePendingState(volCfg, volAct, d.MEDIA_VOLUME_PROP_MANAGED === "1")) {
    rebootFeatures.push({
      label: "媒体音量阶数",
      pageId: "features:volume",
      detail: volCfg === 0 ? ("已保存恢复原厂（当前 " + volAct + " 阶）") : ("已保存 " + volCfg + " 阶（当前 " + volAct + " 阶）")
    });
  }
  if (d.ZRAM_LZ4KDS_BUILTIN_ENABLED === "1" && d.ZRAM_LZ4KDS_BUILTIN_REBOOT_PENDING === "1") {
    rebootFeatures.push({ label: "内置 LZ4KDS 侧载", pageId: "features:zram", detail: "preinit 已写入，重启后加载" });
  }
  for (var ri = 0; ri < recentChanges.length; ri++) {
    var rc = recentChanges[ri];
    if (rc && rc.stage === "saved_pending_reboot" && rc.label) {
      var existsRb = rebootFeatures.some(function (x) { return x.label === rc.label; });
      if (!existsRb) {
        rebootFeatures.push({ label: rc.label, pageId: rc.pageId || "diag:logs", detail: rc.summary || "已保存，需重启生效" });
      }
    }
  }
  if (rebootFeatures.length === 1) {
    items.push({
      id: "pending_reboot",
      kind: "reboot",
      level: "warn",
      title: rebootFeatures[0].label + "需重启生效",
      detail: rebootFeatures[0].detail,
      pageId: rebootFeatures[0].pageId,
      actionLabel: "去查看"
    });
  } else if (rebootFeatures.length > 1) {
    items.push({
      id: "pending_reboot",
      kind: "reboot",
      level: "warn",
      title: rebootFeatures[0].label + "等 " + rebootFeatures.length + " 项需重启",
      detail: rebootFeatures.map(function (x) { return x.label; }).join("、") + " 已保存，重启设备后统一生效。",
      pageId: "diag:logs",
      actionLabel: "前往重启"
    });
  }

  // 2) 需重新拔插生效项（严守 5C.5：关充控时不把充电域待重插计入待处理）
  if (chargeOn) {
    var replugLabels = [];
    for (var pi = 0; pi < recentChanges.length; pi++) {
      var rp = recentChanges[pi];
      if (rp && rp.stage === "saved_pending_replug") {
        replugLabels.push(rp.label || "快充协议变更");
      }
    }
    if (replugLabels.length > 0) {
      items.push({
        id: "pending_replug",
        kind: "replug",
        level: "warn",
        title: replugLabels.length === 1 ? (replugLabels[0] + "需重新拔插") : (replugLabels[0] + "等 " + replugLabels.length + " 项需重插"),
        detail: "重新拔插充电线后触发新协议握手，生效后自动消除此提示。",
        pageId: "charging:proto",
        actionLabel: "查看协议"
      });
    }
  }

  // 3) 最近保存或恢复失败项（按功能域过滤，若失败项属充电且已关充控则仅保留独立功能失败）
  for (var fi = 0; fi < recentChanges.length; fi++) {
    var fc = recentChanges[fi];
    if (!fc || (fc.stage !== "write_failed" && fc.stage !== "saved_apply_failed")) continue;
    if (!chargeOn && fc.domain === "charging") continue;
    items.push({
      id: "pending_fail_" + fi,
      kind: "fail",
      level: "danger",
      title: (fc.label || "配置操作") + (fc.stage === "write_failed" ? "保存失败" : "应用失败"),
      detail: fc.summary || "请返回对应设置页重新应用或检查设备状态。",
      pageId: fc.pageId || "diag:logs",
      actionLabel: "去处理"
    });
    break;
  }

  // 4) 独立功能运行异常 / 容量越界
  var zramOor = Math.round(Number(d.ZRAM_SIZE_OUT_OF_RANGE_MB));
  if (isFinite(zramOor) && zramOor > 0) {
    items.push({
      id: "pending_zram_oor",
      kind: "zram",
      level: "warn",
      title: "ZRAM 旧容量配置超出安全范围",
      detail: "检测到 " + zramOor + " MB 低于 512 MB 下限，需重新确认容量。",
      pageId: "features:zram",
      actionLabel: "去调整"
    });
  }
  if (d.TOUCH_RESTORE_FAILED === "1") {
    items.push({
      id: "pending_touch_restore",
      kind: "touch",
      level: "danger",
      title: "触控采样率恢复 120Hz 失败",
      detail: "关闭触控优化后未能确认恢复原厂采样率，建议前往重试。",
      pageId: "features:touch",
      actionLabel: "去检查"
    });
  }

  // 5) 待确认模块冲突（关充控时若仅剩充电域冲突由后端计数，前端有非 0 仍引导查看独立域冲突）
  var conflictCnt = Math.round(Number(d.CONFLICT_PENDING_COUNT));
  if (isFinite(conflictCnt) && conflictCnt > 0) {
    items.push({
      id: "pending_conflicts",
      kind: "conflict",
      level: "warn",
      title: "发现 " + conflictCnt + " 项模块冲突待裁决",
      detail: "已自动避让冲突功能，请前往冲突体检确认保留本模块或对方模块。",
      pageId: "diag:conflicts",
      actionLabel: "去裁决"
    });
  }

  // 6) OTA 自检待确认（仅系统版本/内核确实变化时）
  if (d.OTA_ALERT === "1") {
    items.push({
      id: "pending_ota",
      kind: "ota",
      level: "warn",
      title: "系统更新后自检待确认",
      detail: "检测到系统或内核版本变化，请核对首页自检结果并确认。",
      pageId: "overview",
      actionLabel: "去查看"
    });
  }

  return items;
}

/* 5C.3：充电会话按日期分组（今日 / 昨日 / YYYY-MM-DD） */
export function parseCsvTimestampMs(filename) {
  var m = /-([0-9]{9,13})\.csv/.exec(String(filename || ""));
  if (!m) return 0;
  var n = Number(m[1]);
  if (!isFinite(n) || n <= 0) return 0;
  return n < 1e12 ? n * 1000 : n;
}

export function groupCsvSessionsByDate(sessions, nowMs) {
  var list = Array.isArray(sessions) ? sessions : [];
  var now = nowMs ? new Date(nowMs) : new Date();
  var todayStart = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  var yesterdayStart = todayStart - 86400000;
  var groups = [];
  var map = {};
  for (var i = 0; i < list.length; i++) {
    var item = list[i];
    var ts = item.tsMs || parseCsvTimestampMs(item.name);
    var label = "更早记录";
    if (ts > 0) {
      var d = new Date(ts);
      var dayStart = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
      if (dayStart >= todayStart) label = "今天";
      else if (dayStart >= yesterdayStart) label = "昨天";
      else label = d.getFullYear() + "-" + pad2Num(d.getMonth() + 1) + "-" + pad2Num(d.getDate());
    }
    if (!map[label]) {
      map[label] = { label: label, items: [] };
      groups.push(map[label]);
    }
    map[label].items.push(item);
  }
  return groups;
}

/* 5B.3：电池详情页历史趋势聚合（近 30 天 / 90 天 / 全部 × 容量/峰值温度/峰值电压分开查看） */
export function buildBatteryHistorySeries(sessions, range, metric, nowMs) {
  var list = Array.isArray(sessions) ? sessions : [];
  var now = nowMs || Date.now();
  var cutoff = 0;
  if (range === "30d") cutoff = now - 30 * 86400000;
  else if (range === "90d") cutoff = now - 90 * 86400000;
  var pts = [];
  for (var i = 0; i < list.length; i++) {
    var s = list[i];
    if (!s) continue;
    var ts = s.tsMs || parseCsvTimestampMs(s.name);
    if (cutoff > 0 && ts > 0 && ts < cutoff) continue;
    var val = NaN;
    if (metric === "temp") val = Number(s.peakTempC);
    else if (metric === "vbat") val = Number(s.peakVbatV);
    else val = Number(s.estCapMah);
    if (!isFinite(val) || val <= 0) continue;
    var dt = ts > 0 ? new Date(ts) : null;
    var label = dt ? (pad2Num(dt.getMonth() + 1) + "/" + pad2Num(dt.getDate())) : ("#" + (i + 1));
    pts.push({ tsMs: ts, label: label, value: val, name: s.name || "" });
  }
  pts.sort(function (a, b) { return (a.tsMs || 0) - (b.tsMs || 0); });
  return pts;
}

/* 5B.3：本地健康摘要纯文本生成（缺必要数据时绝不生成估算结论） */
export function formatHealthTextReport(d, sessions, sampleAtMs) {
  d = d || {};
  var th = formatTrueHealthSummary(d);
  var dispSoh = (d.HEALTH_SOH && d.HEALTH_SOH !== "0") ? d.HEALTH_SOH + "%" : ((d.BATT_SOH && d.BATT_SOH !== "0") ? d.BATT_SOH + "%" : "");
  var cycle = String(d.BATT_CYCLE || d.HEALTH_CYCLE || "").trim();
  var fcc = d.HEALTH_FCC || d.BATT_FCC || "";
  var coeffOk = d.BATT_TERM_COEFF_OK === "1";
  var hasCore = !!(dispSoh || fcc || (coeffOk && d.BATT_RAW_SOH));
  if (!hasCore) {
    return {
      ready: false,
      text: "当前缺少必要的电池健康度或容量读数，暂不生成估算摘要；请刷新状态或接入设备后重试。"
    };
  }
  var lines = [
    "【梦华萤律 · 电池健康只读摘要】",
    "采样时间：" + (sampleAtMs ? formatClockHm(sampleAtMs) : "—") + (d.DEVICE_MODEL ? (" · 机型：" + d.DEVICE_MODEL) : ""),
    "系统表显健康度：" + (dispSoh || "—") + (cycle ? (" · 循环 " + cycle + " 次") : ""),
    "模型反推健康度：" + (coeffOk && th.rawSohText !== "—" ? th.rawSohText : "暂不能估算（未匹配设备树补偿表）"),
    "容量对比：设计 " + th.designCapText + " / 表显满充 " + (fcc ? (fcc + " mAh") : "—") + " / 模型反推 " + (coeffOk ? th.rawFccText : "—")
  ];
  if (th.qmaxText !== "—") lines.push("化学容量 Qmax：" + th.qmaxText);
  if (th.csvTrendText !== "—") lines.push("CSV 会话库仑积分参考：" + th.csvTrendText);
  if (th.cellsText !== "—") lines.push((Number(d.CELL_SERIES) === 1 ? "电芯电压：" : "双电芯电压：") + th.cellsText);
  if (th.fvDecText !== "—") lines.push("浮充下调量 FV_DEC：" + th.fvDecText);
  var validSessions = Array.isArray(sessions) ? sessions.length : 0;
  if (validSessions > 0) lines.push("已统计本地会话数：" + validSessions + " 份（各口径独立展示，不强取均值）");
  return { ready: true, text: lines.join("\n") };
}
