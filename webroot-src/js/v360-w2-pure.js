/* 梦华萤律（Menghua Tempo）WebUI —— v360-w2-pure 模块（V3.6.0 W2-B 纯函数层）
 * 仅含纯数据解析与计算，无顶层 DOM 访问，供 governance / app-workbench / bundle-preview
 * 与 selftest.mjs 共用（与既有 strategy.js / v360-pure.js 同口径约定）。
 */
import { getSettingMeta } from "./registry.js";

/* ================= F01 跨入口保存前 Diff 与单步撤销 ================= */
export var TXN_MAX_ITEMS = 64;

export function parseConfPair(pair) {
  var raw = String(pair == null ? "" : pair);
  var eq = raw.indexOf("=");
  if (eq <= 0) return null;
  return { key: raw.slice(0, eq).trim(), value: raw.slice(eq + 1).trim() };
}

export function parseConfPairList(pairs) {
  var out = [];
  var list = Array.isArray(pairs) ? pairs : [];
  for (var i = 0; i < list.length; i++) {
    var p = parseConfPair(list[i]);
    if (p) out.push(p);
  }
  return out;
}

function confFieldMeta(key, formFields) {
  var list = Array.isArray(formFields) ? formFields : [];
  for (var i = 0; i < list.length; i++) {
    if (list[i] && list[i][0] === key) return list[i];
  }
  return null;
}

export function formatConfValue(key, raw, formFields, metaResolver) {
  if (raw === undefined || raw === null || raw === "") return "—";
  var n = Number(raw);
  var field = confFieldMeta(key, formFields);
  var scale = field ? Number(field[3]) : 1;
  if (!isFinite(scale) || scale <= 0) scale = 1;
  var meta = typeof metaResolver === "function" ? metaResolver(key) : getSettingMeta(key);
  var unit = (meta && meta.unit) ? String(meta.unit) : "";
  if (!isFinite(n)) return String(raw) + unit;
  var shown = scale === 1 ? n : Math.round((n / scale) * 100) / 100;
  return String(shown) + unit;
}

export function buildConfDiffItems(pairs, baseline, formFields, metaResolver) {
  var out = [];
  var base = baseline || {};
  var parsed = parseConfPairList(pairs);
  for (var i = 0; i < parsed.length; i++) {
    var key = parsed[i].key;
    var meta = typeof metaResolver === "function" ? metaResolver(key) : getSettingMeta(key);
    var label = (meta && meta.title) ? String(meta.title) : key;
    out.push({
      key: key,
      label: label,
      oldText: formatConfValue(key, base[key], formFields, metaResolver),
      newText: formatConfValue(key, parsed[i].value, formFields, metaResolver)
    });
  }
  return out;
}

export function parseConfTxnInfo(kv) {
  kv = kv || {};
  var n = Math.round(Number(kv.TXN_COUNT));
  if (!isFinite(n) || n < 0) n = 0;
  if (n > TXN_MAX_ITEMS) n = TXN_MAX_ITEMS;
  var conflictRaw = String(kv.CONFLICT_KEYS == null ? "" : kv.CONFLICT_KEYS);
  var conflictKeys = [];
  var cparts = conflictRaw.split(/[,\s]+/);
  for (var c = 0; c < cparts.length; c++) {
    var ck = cparts[c].trim();
    if (ck && conflictKeys.indexOf(ck) < 0) conflictKeys.push(ck);
  }
  var items = [];
  for (var i = 1; i <= n; i++) {
    var raw = String(kv["TXN_" + i] == null ? "" : kv["TXN_" + i]).trim();
    if (!raw) continue;
    var seg = raw.split("|");
    if (seg.length < 2) continue;
    var key = seg[0].trim();
    if (!key) continue;
    items.push({
      key: key,
      old: seg.length > 1 ? String(seg[1]) : "",
      new: seg.length > 2 ? seg.slice(2).join("|") : ""
    });
  }
  return {
    hasTxn: kv.HAS_TXN === "1" && n > 0,
    epoch: Number(kv.TXN_EPOCH) || 0,
    count: n,
    conflict: kv.TXN_CONFLICT === "1",
    conflictKeys: conflictKeys,
    items: items
  };
}

/* ================= F04 全端接管归属总表 ================= */
export var OWNERSHIP_IDS = ["charging", "pps55w", "zram", "touch", "jierong", "low_batt", "volume", "display_oc"];

export var OWNERSHIP_NAMES = {
  charging: "充电接管",
  pps55w: "55W PPS",
  zram: "ZRAM 内存压缩",
  touch: "触控采样率",
  jierong: "电池解容",
  low_batt: "防超级省电",
  volume: "媒体音量",
  display_oc: "高刷恢复"
};

export var OWNERSHIP_TARGETS = {
  charging: { tab: "charging", subpage: "charging:thermal", card: "chargeEnableCard" },
  pps55w: { tab: "charging", subpage: "charging:proto", card: "protoCard" },
  zram: { tab: "features", subpage: "features:zram", card: "zramCard" },
  touch: { tab: "features", subpage: "features:touch", card: "touchCard" },
  jierong: { tab: "features", subpage: "features:jierong", card: "jierongCard" },
  low_batt: { tab: "features", subpage: "features:super_ps", card: "superPsCard" },
  volume: { tab: "features", subpage: "features:volume", card: "volumeCard" },
  display_oc: { tab: "features", subpage: "features:display_oc", card: "displayOcCard" }
};

export var OWNERSHIP_OBSERVED_LABELS = {
  ok: "已接管",
  idle: "空闲",
  off: "未启用",
  deferred: "延后生效",
  degraded: "降级",
  conflict: "冲突",
  unknown: "未知"
};

export function ownershipOwnerLabel(owner) {
  var o = String(owner == null ? "" : owner).trim();
  if (!o || o === "none") return "未接管";
  if (o === "tempo" || o === "module") return "本模块";
  if (o === "builtin") return "内置";
  if (o.indexOf("external:") === 0) {
    var id = o.slice("external:".length).trim();
    return id ? ("外部 (" + id + ")") : "外部模块";
  }
  if (o === "stock" || o === "factory") return "原厂";
  return o;
}

export function ownershipObservedLabel(observed) {
  var o = String(observed == null ? "" : observed).trim();
  if (!o) return "未知";
  return OWNERSHIP_OBSERVED_LABELS[o] || o;
}

export function ownershipObservedTone(observed) {
  var o = String(observed == null ? "" : observed).trim();
  if (o === "ok") return "ok";
  if (o === "deferred") return "info";
  if (o === "degraded") return "warn";
  if (o === "conflict") return "danger";
  return "muted";
}

export function ownershipWarnings(rec) {
  var out = [];
  if (!rec) return out;
  if (rec.cleanupPending) out.push("待清理");
  if (rec.restoreUnconfirmed) out.push("还原未确认");
  return out;
}

export function ownershipState(rec) {
  rec = rec || {};
  var warnings = ownershipWarnings(rec);
  var observed = String(rec.observed == null ? "" : rec.observed).trim();
  if (observed === "ok") return { tone: "ok", text: "已接管", warnings: warnings };
  if (observed === "idle") return { tone: "muted", text: "空闲", warnings: warnings };
  if (observed === "off") return { tone: "muted", text: "未启用", warnings: warnings };
  if (observed === "deferred") return { tone: "info", text: "延后生效", warnings: warnings };
  if (observed === "degraded") return { tone: "warn", text: "降级", warnings: warnings };
  if (observed === "conflict") return { tone: "danger", text: "冲突", warnings: warnings };
  if (observed) {
    return { tone: ownershipObservedTone(observed), text: ownershipObservedLabel(observed), warnings: warnings };
  }
  if (rec.requested === "1" && rec.applied === "1") return { tone: "ok", text: "已接管", warnings: warnings };
  if (rec.requested === "1") return { tone: "info", text: "待应用", warnings: warnings };
  return { tone: "muted", text: "未接管", warnings: warnings };
}

export function parseOwnershipKv(kv) {
  kv = kv || {};
  var n = Math.round(Number(kv.OWN_COUNT));
  if (!isFinite(n) || n <= 0) n = 0;
  if (n > OWNERSHIP_IDS.length) n = OWNERSHIP_IDS.length;
  var items = [];
  var seen = {};
  for (var i = 1; i <= n; i++) {
    var raw = String(kv["OWN_" + i] == null ? "" : kv["OWN_" + i]).trim();
    if (!raw) continue;
    var seg = raw.split("|");
    if (seg.length < 8) continue;
    var id = String(seg[0] || "").trim();
    if (!id || seen[id]) continue;
    seen[id] = 1;
    items.push({
      id: id,
      requested: String(seg[1] || "").trim(),
      applied: String(seg[2] || "").trim(),
      observed: String(seg[3] || "").trim(),
      cleanupPending: String(seg[4] || "").trim() === "1",
      restoreUnconfirmed: String(seg[5] || "").trim() === "1",
      owner: String(seg[6] || "").trim(),
      note: seg.slice(7).join("|").trim()
    });
  }
  return { count: items.length, items: items };
}

/* ================= F06 升级前资产自检 ================= */
export function parsePreflightKv(kv) {
  kv = kv || {};
  var n = Math.round(Number(kv.PF_ITEM_COUNT));
  if (!isFinite(n) || n < 0) n = 0;
  if (n > 32) n = 32;
  var items = [];
  for (var i = 1; i <= n; i++) {
    var raw = String(kv["PF_ITEM_" + i] == null ? "" : kv["PF_ITEM_" + i]).trim();
    if (!raw) continue;
    var seg = raw.split("|");
    if (seg.length < 3) continue;
    var id = String(seg[0] || "").trim();
    if (!id) continue;
    items.push({
      id: id,
      status: String(seg[1] || "").trim() || "info",
      label: String(seg[2] || "").trim() || id,
      detail: seg.length > 3 ? seg.slice(3).join("|").trim() : ""
    });
  }
  return {
    ready: kv.PF_READY === "1",
    warnCount: Math.max(0, Math.round(Number(kv.PF_WARN_COUNT)) || 0),
    count: items.length,
    items: items
  };
}

export function preflightSummary(kv) {
  if (!kv || kv.PF_READY === undefined) return { text: "未检测", tone: "", ready: false, warnCount: 0, count: 0 };
  var data = parsePreflightKv(kv);
  if (data.ready && data.warnCount === 0) {
    return { text: data.count + " 项就绪", tone: "ok", ready: true, warnCount: 0, count: data.count };
  }
  return {
    text: "存在 " + data.warnCount + " 项提醒",
    tone: "warn",
    ready: data.ready,
    warnCount: data.warnCount,
    count: data.count
  };
}

export function preflightStatusTone(status) {
  var s = String(status == null ? "" : status).trim();
  if (s === "ok") return "ok";
  if (s === "warn") return "warn";
  return "info";
}

/* ================= F09 统一应用规则工作台 ================= */
export var TOUCH_RATE_PRESETS = [120, 240, 360];
export var AW_CHARGE_OPTIONS = ["gentle", "cap", "bypass"];
export var AW_CHARGE_LABELS = {
  gentle: "温和控温",
  cap: "强力限流",
  bypass: "优先旁路"
};

export function awChargeLabel(profile) {
  var k = String(profile == null ? "" : profile).trim();
  if (!k) return "不设";
  if (Object.prototype.hasOwnProperty.call(AW_CHARGE_LABELS, k)) return AW_CHARGE_LABELS[k];
  return k;
}

export function parseTouchRulesKv(kv) {
  kv = kv || {};
  var n = Math.round(Number(kv.RULE_COUNT));
  if (!isFinite(n) || n < 0) n = 0;
  if (n > 512) n = 512;
  var out = [];
  for (var i = 1; i <= n; i++) {
    var pkg = String(kv["RULE_" + i + "_PKG"] == null ? "" : kv["RULE_" + i + "_PKG"]).trim();
    if (!pkg) continue;
    var rate = Number(kv["RULE_" + i + "_RATE"]);
    out.push({ pkg: pkg, rate: isFinite(rate) && rate > 0 ? Math.round(rate) : null });
  }
  return out;
}

export function parseAppChargeRulesKv(kv) {
  kv = kv || {};
  var n = Math.round(Number(kv.RULE_COUNT));
  if (!isFinite(n) || n < 0) n = 0;
  if (n > 512) n = 512;
  var out = [];
  for (var i = 1; i <= n; i++) {
    var pkg = String(kv["RULE_" + i + "_PKG"] == null ? "" : kv["RULE_" + i + "_PKG"]).trim();
    if (!pkg) continue;
    var prof = String(kv["RULE_" + i + "_PROFILE"] == null ? "" : kv["RULE_" + i + "_PROFILE"]).trim();
    out.push({ pkg: pkg, profile: prof || null });
  }
  return out;
}

export function mergeAppRules(touchRules, chargeRules, appNames) {
  var names = appNames || {};
  var order = [];
  var map = {};
  function slot(pkg) {
    if (!pkg) return null;
    if (!map[pkg]) {
      map[pkg] = { pkg: pkg, name: "", touchRate: null, chargeProfile: null };
      order.push(pkg);
    }
    return map[pkg];
  }
  var tl = Array.isArray(touchRules) ? touchRules : [];
  for (var i = 0; i < tl.length; i++) {
    var t = tl[i];
    if (!t || !t.pkg) continue;
    var ts = slot(String(t.pkg).trim());
    if (ts && t.rate !== null && t.rate !== undefined && isFinite(Number(t.rate))) {
      ts.touchRate = Math.round(Number(t.rate));
    }
  }
  var cl = Array.isArray(chargeRules) ? chargeRules : [];
  for (var j = 0; j < cl.length; j++) {
    var c = cl[j];
    if (!c || !c.pkg) continue;
    var cs = slot(String(c.pkg).trim());
    if (cs && c.profile) cs.chargeProfile = String(c.profile).trim();
  }
  var out = [];
  for (var k = 0; k < order.length; k++) {
    var item = map[order[k]];
    item.name = Object.prototype.hasOwnProperty.call(names, item.pkg) && names[item.pkg] ? String(names[item.pkg]) : "";
    out.push(item);
  }
  return out;
}

export function validateTouchRate(raw) {
  var s = String(raw == null ? "" : raw).trim();
  if (!/^\d{1,4}$/.test(s)) return null;
  var n = Number(s);
  if (!isFinite(n) || n < 60 || n > 1000) return null;
  return n;
}

/* ================= F12 诊断包预览与复现说明 ================= */
export var BUNDLE_REPRO_MAX_CHARS = 1500;
export var BUNDLE_REPRO_MAX_BYTES = 1800;

export function utf8ByteLength(str) {
  var s = String(str == null ? "" : str);
  var bytes = 0;
  for (var i = 0; i < s.length; i++) {
    var code = s.charCodeAt(i);
    if (code >= 0xD800 && code <= 0xDBFF && i + 1 < s.length) {
      var next = s.charCodeAt(i + 1);
      if (next >= 0xDC00 && next <= 0xDFFF) {
        bytes += 4;
        i++;
        continue;
      }
    }
    if (code < 0x80) bytes += 1;
    else if (code < 0x800) bytes += 2;
    else bytes += 3;
  }
  return bytes;
}

function codePointByteLength(cp) {
  if (cp < 0x80) return 1;
  if (cp < 0x800) return 2;
  if (cp < 0x10000) return 3;
  return 4;
}

export function buildReproNote(parts) {
  parts = parts || {};
  var lines = [];
  function add(label, value) {
    var v = String(value == null ? "" : value).replace(/\r\n?/g, "\n").trim();
    if (!v) return;
    lines.push(label + "：" + v);
  }
  add("问题现象与复现步骤", parts.symptom);
  add("充电器/线材型号", parts.charger);
  add("是否修改 DTBO", parts.dtbo);
  return lines.join("\n");
}

export function truncateReproNote(text, maxChars, maxBytes) {
  var s = String(text == null ? "" : text);
  var charLimit = (maxChars === undefined || maxChars === null) ? BUNDLE_REPRO_MAX_CHARS : Number(maxChars);
  var byteLimit = (maxBytes === undefined || maxBytes === null) ? BUNDLE_REPRO_MAX_BYTES : Number(maxBytes);
  if (!isFinite(charLimit) || charLimit < 0) charLimit = BUNDLE_REPRO_MAX_CHARS;
  if (!isFinite(byteLimit) || byteLimit < 0) byteLimit = BUNDLE_REPRO_MAX_BYTES;
  var out = "";
  var chars = 0;
  var bytes = 0;
  var truncated = false;
  for (var i = 0; i < s.length; i++) {
    var cp = s.codePointAt(i);
    var step = cp > 0xFFFF ? 2 : 1;
    var cb = codePointByteLength(cp);
    if (chars + 1 > charLimit || bytes + cb > byteLimit) {
      truncated = true;
      break;
    }
    out += String.fromCodePoint(cp);
    chars++;
    bytes += cb;
    if (step === 2) i++;
  }
  return { text: out, truncated: truncated, chars: chars, bytes: bytes };
}

var B64_ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

export function utf8Bytes(str) {
  var s = String(str == null ? "" : str);
  var out = [];
  for (var i = 0; i < s.length; i++) {
    var cp = s.codePointAt(i);
    if (cp > 0xFFFF) i++;
    if (cp < 0x80) {
      out.push(cp);
    } else if (cp < 0x800) {
      out.push(0xC0 | (cp >> 6), 0x80 | (cp & 0x3F));
    } else if (cp < 0x10000) {
      out.push(0xE0 | (cp >> 12), 0x80 | ((cp >> 6) & 0x3F), 0x80 | (cp & 0x3F));
    } else {
      out.push(0xF0 | (cp >> 18), 0x80 | ((cp >> 12) & 0x3F), 0x80 | ((cp >> 6) & 0x3F), 0x80 | (cp & 0x3F));
    }
  }
  return out;
}

export function encodeUtf8Base64(str) {
  var bytes = utf8Bytes(str);
  var out = "";
  for (var i = 0; i < bytes.length; i += 3) {
    var b0 = bytes[i];
    var b1 = i + 1 < bytes.length ? bytes[i + 1] : -1;
    var b2 = i + 2 < bytes.length ? bytes[i + 2] : -1;
    out += B64_ALPHABET.charAt(b0 >> 2);
    out += B64_ALPHABET.charAt(((b0 & 3) << 4) | (b1 >= 0 ? (b1 >> 4) : 0));
    out += b1 >= 0 ? B64_ALPHABET.charAt(((b1 & 15) << 2) | (b2 >= 0 ? (b2 >> 6) : 0)) : "=";
    out += b2 >= 0 ? B64_ALPHABET.charAt(b2 & 63) : "=";
  }
  return out;
}

var REDACT_RULE_LABELS = {
  serial: "序列号",
  serialno: "序列号",
  sn: "序列号",
  batt_sn: "电池 SN",
  battery_sn: "电池 SN",
  bsn: "电池 SN",
  imei: "IMEI",
  mac: "MAC",
  mac_addr: "MAC",
  ipv4: "IPv4",
  ip: "IPv4",
  pkg: "第三方包名",
  package: "第三方包名",
  third_party_pkg: "第三方包名",
  third_party_pkgs: "第三方包名",
  app_pkg: "第三方包名"
};

export function parseRedactRules(raw) {
  var s = String(raw == null ? "" : raw).trim();
  if (!s) return [];
  if (/^\d+$/.test(s)) return [s + " 条脱敏规则"];
  var parts = s.split(/[,;|、，]+/);
  var out = [];
  for (var i = 0; i < parts.length; i++) {
    var token = parts[i].trim();
    if (!token) continue;
    var lower = token.toLowerCase();
    var label = Object.prototype.hasOwnProperty.call(REDACT_RULE_LABELS, lower) ? REDACT_RULE_LABELS[lower] : token;
    if (out.indexOf(label) < 0) out.push(label);
  }
  return out;
}

export function parseBundlePreviewKv(kv) {
  kv = kv || {};
  var files = Math.max(0, Math.round(Number(kv.PREVIEW_FILES)) || 0);
  var estBytes = Math.max(0, Math.round(Number(kv.PREVIEW_EST_BYTES)) || 0);
  var csvCount = Math.max(0, Math.round(Number(kv.PREVIEW_CSV_COUNT)) || 0);
  var redactRules = parseRedactRules(kv.PREVIEW_REDACT_RULES);
  var items = [];
  var re = /^PREVIEW_ITEM_(\d+)$/;
  for (var key in kv) {
    if (!Object.prototype.hasOwnProperty.call(kv, key)) continue;
    if (!re.test(key)) continue;
    var raw = String(kv[key] == null ? "" : kv[key]).trim();
    if (!raw) continue;
    var seg = raw.split("|");
    if (seg.length < 3) continue;
    var path = String(seg[0] || "").trim();
    if (!path) continue;
    var bytes = Number(seg[1]);
    items.push({
      path: path,
      bytes: isFinite(bytes) && bytes >= 0 ? Math.round(bytes) : 0,
      category: seg.length > 3 ? seg.slice(2).join("|").trim() : String(seg[2] || "").trim()
    });
  }
  return { files: files, estBytes: estBytes, csvCount: csvCount, redactRules: redactRules, items: items };
}
