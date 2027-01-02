/* 梦华 Ace 5 Pro 工具箱 WebUI —— 阶段 E2 离线自测（bun webroot-src/js/selftest.mjs）
 * 仅测试纯前端模块与静态红线，不依赖设备、不联网、不写入仓库。
 */
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { CSV_NAME_RE, DEFAULT_MODULE_DIR, DISPLAY_OC_SKIP_TEXT, FORM_FIELDS, HOOK_FAIL_SHORT, HOOK_FAIL_TEXT, NOTE_EVENT_MAP, PHASE_MAP, PROTO_MAP, SHELL_INJECT_STATE_TEXT, SUBPAGE_KEYS, SUBPAGE_META, TEMPO_MINT_DARK, TEMPO_MINT_LIGHT, UPDATE_URLS, ZRAM_ALGO_DESC, parseHzCsv, parsePpsUnlockStat } from "./constants.js";
import {
  FUTURE_SLOTS,
  GROUP_SLOTS,
  PAGE_REGISTRY,
  PLAIN_TERM_MAP,
  SETTING_REGISTRY,
  THEME_PRESETS,
  detectDeviceTier,
  getPageMeta,
  getSettingMeta,
  isBuiltinLz4kdsAllowed,
  isPkr110Device,
  searchRegistry,
  suggestSearchTerms
} from "./registry.js";
import {
  SHARE_DEFAULTS,
  SHARE_FIELD_RULES,
  SHARE_ORDER,
  SHARE_RESTRICTED_FIELDS,
  collectShareValues,
  encodeShareValues,
  parseShareCode,
  validateShareValue
} from "./sharecode.js";
import {
  PRESET_FIELDS,
  PRESETS,
  buildPresetChanges,
  matchPreset,
  validatePreset
} from "./presets.js";
import {
  APP_CHARGE_PROFILE_LABELS,
  OPLUS_VOTER_DICT,
  PROTO_PRESET_LABELS,
  VOTABLE_ALLOWLIST,
  VOTABLE_QUICK_NODES,
  appChargeProfileLabel,
  buildBatteryHistorySeries,
  buildPendingItems,
  cellSeriesLabel,
  chargeOffTileStates,
  buildReasonItems,
  computeEffectiveFontScale,
  formatHealthTextReport,
  formatMiB,
  formatNightWindowSummary,
  formatTrueHealthSummary,
  formatVoterConclusion,
  formatVoterValue,
  formatVotersSnapshot,
  formatZramRatio,
  groupCsvSessionsByDate,
  isValidConfPair,
  isVotableNodeName,
  lz4kdsBlockReasonText,
  effectiveChargeLimitInfo,
  nightHoldSocError,
  nightHoldLimitText,
  chargeLimitGuardText,
  shellInjectNodeText,
  normalizeHmInput,
  resolveLimitNodeCandidate,
  resolveOverviewScenario,
  parseNodeVotersKv,
  pdWiredBoostViewState,
  resolveHeroPrimaryReason,
  resolveLimitNodeName,
  voteTypeLabel,
  voterClientLabel,
  parseHmStrict,
  parseCsvSessionLines,
  pps55wViewState,
  protoPresetLabel,
  rectsIntersect,
  resolveShutdownView,
  summarizeSetConfOutcome,
  summarizeWriteOutcome,
  validateNightWindow,
  volumePendingState,
  zramLz4kdsState,
  zramSelftestItemState,
  zramSelftestOk,
  zramSelftestState
} from "./strategy.js";
import {
  bookmarkKindLabel,
  clipPointsToSoc,
  compareMetricValue,
  computeHealthCredibility,
  computeOverlapRange,
  formatStorageBytes,
  formatTimelinePower,
  healthShareFilename,
  isComparableSession,
  parseBookmarks,
  parseReasonTimelineKv,
  parseSvoocStat,
  parseTempSessionItems,
  parseTfgState,
  parseTimelineLine,
  sessionSocRange,
  storageBudgetPercent,
  tempSessionItemLabel,
  timelineReasonText,
  timelineSignature
} from "./v360-pure.js";
import {
  AW_CHARGE_OPTIONS,
  BUNDLE_REPRO_MAX_BYTES,
  BUNDLE_REPRO_MAX_CHARS,
  OWNERSHIP_IDS,
  OWNERSHIP_NAMES,
  OWNERSHIP_TARGETS,
  TOUCH_RATE_PRESETS,
  awChargeLabel,
  buildConfDiffItems,
  buildReproNote,
  encodeUtf8Base64,
  mergeAppRules,
  ownershipOwnerLabel,
  ownershipState,
  parseAppChargeRulesKv,
  parseBundlePreviewKv,
  parseConfPairList,
  parseConfTxnInfo,
  parseOwnershipKv,
  parsePreflightKv,
  parseRedactRules,
  parseTouchRulesKv,
  preflightSummary,
  truncateReproNote,
  utf8ByteLength,
  validateTouchRate
} from "./v360-w2-pure.js";
import {
  COMPAT_DIMENSIONS,
  CSV_PROTO_PRESETS,
  CSV_RANGE_PRESETS,
  RUNTIME_SUBSYSTEMS,
  RUNTIME_SUBSYSTEM_META,
  compatDiffBadge,
  compatDiffShouldExpand,
  compatStatusLabel,
  compatVersionLine,
  computeZeroForkPct,
  csvFilterCountText,
  csvSessionSummary,
  defaultCsvFilter,
  extractSessionMonths,
  filterCsvSessions,
  formatUptimeCompact,
  mergeCsvMetaLines,
  parseCompatDiffKv,
  parseCsvMetaLines,
  parseRuntimeStatsKv,
  resetCsvFilter,
  runtimeBadgeText,
  sessionDateKey,
  shortKernelLabel,
  sortCompatDiffItems
} from "./v353-w4-pure.js";
import {
  CAPABILITY_LEVEL_TEXT,
  evaluateCapabilityMatrix,
  resolveAvailableTileBindings,
  tileBindingLabel
} from "./v353-w5-pure.js";

var passed = 0;
var failed = 0;

function check(name, cond, detail) {
  if (cond) {
    passed++;
    return;
  }
  failed++;
  console.error("FAIL: " + name + (detail ? (" -> " + detail) : ""));
}

function checkEq(name, actual, expected) {
  check(name, actual === expected, "expected " + JSON.stringify(expected) + ", got " + JSON.stringify(actual));
}

var baseCfg = {
  CFG_UFCS_CAP_MAX: "13700",
  CFG_PPS_CAP_MAX: "5000",
  CFG_SVOOC_CAP_MAX: "9100",
  CFG_UFCS_ENABLE: "1",
  CFG_VOOC_ENABLE: "1",
  CFG_PPS_ENABLE: "1",
  CFG_ENGAGE_MAX_TEMP: "495",
  CFG_ENGAGE_RESUME_TEMP: "480",
  CFG_LADDER_HOOK_ENABLE: "1",
  CFG_PPS_SETPOINT: "4550",
  CFG_THERMAL_TARGET: "500",
  CFG_DERATE_FLOOR_MA: "910",
  CFG_RAMP_COARSE_MA: "500",
  CFG_RAMP_COARSE_BELOW_PCT: "85",
  CFG_BRIGHT_SCREEN_CAP_ENABLE: "1",
  CFG_BRIGHT_SCREEN_CAP_MAX: "8000",
  CFG_SCREEN_OFF_CAP_MAX: "13700"
};

/* ---- 分享码：V2.4.2 旧码兼容 ---- */
var oldC = parseShareCode("MHT1:C8000", baseCfg);
check("old C code parses", oldC.ok, oldC.error);
checkEq("old C maps to UFCS_CAP_MAX", oldC.values && oldC.values.UFCS_CAP_MAX, 8000);
check("old C produces UFCS_CAP_MAX pair", oldC.pairs && oldC.pairs.indexOf("UFCS_CAP_MAX=8000") >= 0);

var oldFull = parseShareCode("MHT1:CAP_MAX=8000", baseCfg);
check("old CAP_MAX full key parses", oldFull.ok, oldFull.error);
checkEq("old CAP_MAX alias maps to UFCS_CAP_MAX", oldFull.values && oldFull.values.UFCS_CAP_MAX, 8000);

var oldMixed = parseShareCode("MHT1:T45,C8000,P4000", baseCfg);
check("old mixed code parses", oldMixed.ok, oldMixed.error);
checkEq("old mixed C", oldMixed.values && oldMixed.values.UFCS_CAP_MAX, 8000);
checkEq("old mixed P", oldMixed.values && oldMixed.values.PPS_CAP_MAX, 4000);

/* ---- 分享码：V3.0 新码 ---- */
var newP = parseShareCode("MHT1:P6000", baseCfg);
check("P6000 parses", newP.ok, newP.error);
checkEq("P6000 value", newP.values && newP.values.PPS_CAP_MAX, 6000);
check("P6001 rejected", !parseShareCode("MHT1:P6001", baseCfg).ok);

var newSv = parseShareCode("MHT1:SV9000", baseCfg);
check("SV9000 parses", newSv.ok, newSv.error);
checkEq("SV9000 value", newSv.values && newSv.values.SVOOC_CAP_MAX, 9000);
check("SV12701 rejected", !parseShareCode("MHT1:SV12701", baseCfg).ok);
check("SV499 rejected", !parseShareCode("MHT1:SV499", baseCfg).ok);

/* ---- 分享码：高危键继续隔离 / 重复 / 跨键 ---- */
var restricted = parseShareCode("MHT1:T45,SI1,BB1", baseCfg);
check("restricted SI/BB do not break valid code", restricted.ok, restricted.error);
checkEq("restricted code keeps T45", restricted.values && restricted.values.THERMAL_TARGET, 450);
check("restricted SI/BB ignored", restricted.ignored && restricted.ignored.length === 2);
check("SI/BB remain restricted", !!SHARE_RESTRICTED_FIELDS.SHELL_TEMP_INJECT && !!SHARE_RESTRICTED_FIELDS.SHELL_TEMP_INJECT_VAL && !!SHARE_RESTRICTED_FIELDS.BYPASS_FORCE_BUCK);

check("duplicate alias rejected", !parseShareCode("MHT1:C8000,UFCS_CAP_MAX=9000", baseCfg).ok);
check("duplicate C rejected", !parseShareCode("MHT1:C8000,C9000", baseCfg).ok);
check("all protocols off rejected", !parseShareCode("MHT1:U0,V0,PP0", baseCfg).ok);
check("resume >= max rejected", !parseShareCode("MHT1:TX450,TR450", baseCfg).ok);

/* ---- 分享码：导出/默认值/回退 ---- */
var exported = encodeShareValues({ UFCS_CAP_MAX: 8000, PPS_CAP_MAX: 6000, SVOOC_CAP_MAX: 9000 });
check("export has C8000", exported.indexOf("C8000") >= 0, exported);
check("export has P6000", exported.indexOf("P6000") >= 0, exported);
check("export has SV9000", exported.indexOf("SV9000") >= 0, exported);

checkEq("all-default fallback code", encodeShareValues({}), "MHT1:T50,C13700,P5000,B1");

var fallbackCfg = { CFG_CAP_MAX: "8000" };
var collected = collectShareValues(fallbackCfg);
checkEq("collectShareValues falls back CFG_CAP_MAX", collected.UFCS_CAP_MAX, 8000);
check("validateShareValue accepts CAP_MAX alias", validateShareValue("CAP_MAX", 8000).ok);
check("validateShareValue rejects UFCS > 13700", !validateShareValue("UFCS_CAP_MAX", 13701).ok);

check("SHARE_FIELD_RULES has UFCS_CAP_MAX", !!SHARE_FIELD_RULES.UFCS_CAP_MAX);
check("SHARE_FIELD_RULES has SVOOC_CAP_MAX", !!SHARE_FIELD_RULES.SVOOC_CAP_MAX);
check("SHARE_FIELD_RULES has no CAP_MAX", !Object.prototype.hasOwnProperty.call(SHARE_FIELD_RULES, "CAP_MAX"));
check("SHARE_ORDER has UFCS/PPS/SVOOC caps", SHARE_ORDER.indexOf("UFCS_CAP_MAX") >= 0 && SHARE_ORDER.indexOf("PPS_CAP_MAX") >= 0 && SHARE_ORDER.indexOf("SVOOC_CAP_MAX") >= 0);
check("SHARE_ORDER has no CAP_MAX", SHARE_ORDER.indexOf("CAP_MAX") < 0);
checkEq("SHARE_DEFAULTS UFCS", SHARE_DEFAULTS.UFCS_CAP_MAX, 13700);
checkEq("SHARE_DEFAULTS PPS", SHARE_DEFAULTS.PPS_CAP_MAX, 5000);
checkEq("SHARE_DEFAULTS SVOOC", SHARE_DEFAULTS.SVOOC_CAP_MAX, 9100);

/* ---- 表单字段：全链路已收口到 UFCS_CAP_MAX，无裸旧键 ---- */
check("FORM_FIELDS has UFCS_CAP_MAX", FORM_FIELDS.some(function (f) { return f[0] === "UFCS_CAP_MAX"; }));
check("FORM_FIELDS has no bare CAP_MAX key", !FORM_FIELDS.some(function (f) { return f[0] === "CAP_MAX"; }));

/* ---- 预设：4 档 × 9 字段、值不变、键升级 ---- */
check("PRESET_FIELDS has UFCS_CAP_MAX", PRESET_FIELDS.indexOf("UFCS_CAP_MAX") >= 0);
check("PRESET_FIELDS has no CAP_MAX", PRESET_FIELDS.indexOf("CAP_MAX") < 0);
checkEq("preset count", PRESETS.length, 4);
for (var pi = 0; pi < PRESETS.length; pi++) {
  var p = PRESETS[pi];
  var vp = validatePreset(p);
  check("preset valid: " + p.id, vp.ok, vp.error);
  var cfg = {};
  for (var pk in p.values) {
    if (Object.prototype.hasOwnProperty.call(p.values, pk)) cfg["CFG_" + pk] = String(p.values[pk]);
  }
  var matched = matchPreset(cfg);
  check("preset matches: " + p.id, !!matched && matched.id === p.id);
}

var daily = PRESETS[0];
var turbo = PRESETS[1];
var gentle = PRESETS[2];
var dailyCfg = {};
for (var dk in daily.values) {
  if (Object.prototype.hasOwnProperty.call(daily.values, dk)) dailyCfg["CFG_" + dk] = String(daily.values[dk]);
}
var diff = buildPresetChanges(daily, dailyCfg);
checkEq("buildPresetChanges same preset has 0 changes", diff.changes.length, 0);
var turboCfg = {};
for (var tk in turbo.values) {
  if (Object.prototype.hasOwnProperty.call(turbo.values, tk)) turboCfg["CFG_" + tk] = String(turbo.values[tk]);
}
var diff2 = buildPresetChanges(daily, turboCfg);
check("buildPresetChanges keeps UFCS_CAP_MAX unchanged for daily/turbo", !diff2.pairs.some(function (x) { return x.indexOf("UFCS_CAP_MAX=") === 0; }));
var gentleCfg = {};
for (var gk2 in gentle.values) {
  if (Object.prototype.hasOwnProperty.call(gentle.values, gk2)) gentleCfg["CFG_" + gk2] = String(gentle.values[gk2]);
}
var diff3 = buildPresetChanges(daily, gentleCfg);
check("buildPresetChanges uses UFCS_CAP_MAX", diff3.pairs.some(function (x) { return x.indexOf("UFCS_CAP_MAX=") === 0; }));

/* ---- CSV 文件名：新旧双前缀（V2.x menghua_ace5pro-run-* / V3.0 cvchg-run-*） ---- */
check("CSV_NAME_RE accepts V2 prefix", CSV_NAME_RE.test("menghua_ace5pro-run-1700000000.csv"));
check("CSV_NAME_RE accepts V2 .gz", CSV_NAME_RE.test("menghua_ace5pro-run-1700000000.csv.gz"));
check("CSV_NAME_RE accepts V3 prefix", CSV_NAME_RE.test("cvchg-run-1700000000.csv"));
check("CSV_NAME_RE accepts V3 .gz", CSV_NAME_RE.test("cvchg-run-1700000000.csv.gz"));
check("CSV_NAME_RE rejects other prefix", !CSV_NAME_RE.test("other-run-1700000000.csv"));
check("CSV_NAME_RE rejects path traversal", !CSV_NAME_RE.test("../cvchg-run-1700000000.csv"));
check("CSV_NAME_RE rejects non-digits", !CSV_NAME_RE.test("cvchg-run-abc.csv"));
check("CSV_NAME_RE rejects empty stem", !CSV_NAME_RE.test("cvchg-run-.csv"));

/* ---- 事件标签 ---- */
var eventKeys = ["TFG_PROTECT", "TFG_DERATE", "PPS_FLOOR_RELIEF", "TR_GRACE_EXIT", "SVOOC_TR_LATCH", "SVOOC_TR_VERIFY", "SVOOC_INIT_CAP", "SHELL_INJECT"];
for (var ei = 0; ei < eventKeys.length; ei++) {
  check("NOTE_EVENT_MAP has " + eventKeys[ei], Object.prototype.hasOwnProperty.call(NOTE_EVENT_MAP, eventKeys[ei]));
}

/* ---- 静态红线：禁止不安全 DOM/执行 API ---- */
var jsDir = dirname(fileURLToPath(import.meta.url));
var rootDir = resolve(jsDir, "..", "..");
var forbidden = ["inner" + "HTML", "ev" + "al(", "new " + "Function", "document." + "write", "outer" + "HTML", "insertAdjacent" + "HTML"];
var files = readdirSync(jsDir).filter(function (n) { return n.endsWith(".js") && n !== "selftest.mjs"; });
for (var fi = 0; fi < files.length; fi++) {
  var text = readFileSync(join(jsDir, files[fi]), "utf8");
  for (var fj = 0; fj < forbidden.length; fj++) {
    check("no " + forbidden[fj] + " in " + files[fi], text.indexOf(forbidden[fj]) < 0);
  }
}

/* ---- 导入图无环 ---- */
var graph = {};
for (var gi = 0; gi < files.length; gi++) {
  var gtext = readFileSync(join(jsDir, files[gi]), "utf8");
  var deps = [];
  var re = /from\s+"\.\/([A-Za-z0-9_-]+)\.js"/g;
  var m;
  while ((m = re.exec(gtext)) !== null) deps.push(m[1]);
  graph[files[gi].replace(/\.js$/, "")] = deps;
}
function hasCycle(name, stack, seen) {
  if (stack.indexOf(name) >= 0) return true;
  if (seen.indexOf(name) >= 0) return false;
  seen.push(name);
  stack.push(name);
  var ds = graph[name] || [];
  for (var di = 0; di < ds.length; di++) {
    if (hasCycle(ds[di], stack, seen)) { stack.pop(); return true; }
  }
  stack.pop();
  return false;
}
var cycle = false;
for (var gk in graph) {
  if (Object.prototype.hasOwnProperty.call(graph, gk) && hasCycle(gk, [], [])) { cycle = true; break; }
}
check("module import graph has no cycle", !cycle);

/* ---- 构建产物编码 ---- */
var appPath = join(rootDir, "webroot", "app.js");
var appBytes = readFileSync(appPath);
var hasCr = false;
for (var bi = 0; bi < appBytes.length; bi++) {
  if (appBytes[bi] === 13) { hasCr = true; break; }
}
var hasBom = appBytes.length >= 3 && appBytes[0] === 0xEF && appBytes[1] === 0xBB && appBytes[2] === 0xBF;
var appText = appBytes.toString("utf8");
check("webroot/app.js has no CR", !hasCr);
check("webroot/app.js has no BOM", !hasBom);
check("webroot/app.js has no selftest feature", appText.indexOf("selftest") < 0 && appText.indexOf("checks passed") < 0);

/* ---- V3.0.1 1D 增量精修回归 ---- */
checkEq("PROTO_MAP 14 is SVOOC", PROTO_MAP["14"], "SVOOC");
check("PHASE_MAP has waiting_hv", !!PHASE_MAP.waiting_hv && PHASE_MAP.waiting_hv.text === "5V 涓流未升压");

var formMap = {};
for (var ffi = 0; ffi < FORM_FIELDS.length; ffi++) formMap[FORM_FIELDS[ffi][0]] = FORM_FIELDS[ffi];
check("FORM_FIELDS has DISPLAY_OC_DELAY_MS default 800", !!formMap.DISPLAY_OC_DELAY_MS && formMap.DISPLAY_OC_DELAY_MS[4] === 800);
check("FORM_FIELDS has DISPLAY_OC_STEP_GAP_MS default 200", !!formMap.DISPLAY_OC_STEP_GAP_MS && formMap.DISPLAY_OC_STEP_GAP_MS[4] === 200);
check("FORM_FIELDS SVOOC_CAP_MAX default 9100", !!formMap.SVOOC_CAP_MAX && formMap.SVOOC_CAP_MAX[4] === 9100);
check("FORM_FIELDS PPS_CAP_MAX default 5000", !!formMap.PPS_CAP_MAX && formMap.PPS_CAP_MAX[4] === 5000);
checkEq("SHARE_DEFAULTS SVOOC 9100", SHARE_DEFAULTS.SVOOC_CAP_MAX, 9100);
checkEq("SHARE_FIELD_RULES SVOOC max 12700", SHARE_FIELD_RULES.SVOOC_CAP_MAX.max, 12700);
checkEq("SHARE_FIELD_RULES PPS max 6000", SHARE_FIELD_RULES.PPS_CAP_MAX.max, 6000);
checkEq("SHARE_FIELD_RULES UFCS max 13700", SHARE_FIELD_RULES.UFCS_CAP_MAX.max, 13700);

var restrictedKeys = [
  "PPS_55W_KO_ENABLE", "PPS_55W_UNLOCK",
  "DISPLAY_OC_RESTORE_ENABLE", "DISPLAY_OC_TARGET_HZ", "DISPLAY_OC_STEP_HZ",
  "DISPLAY_OC_TRIGGER", "DISPLAY_OC_DELAY_MS", "DISPLAY_OC_STEP_GAP_MS"
];
for (var rki = 0; rki < restrictedKeys.length; rki++) {
  var rk = restrictedKeys[rki];
  check("share rules exclude " + rk, !Object.prototype.hasOwnProperty.call(SHARE_FIELD_RULES, rk));
  check("share order excludes " + rk, SHARE_ORDER.indexOf(rk) < 0);
  check("share defaults exclude " + rk, !Object.prototype.hasOwnProperty.call(SHARE_DEFAULTS, rk));
  check("share restricted includes " + rk, !!SHARE_RESTRICTED_FIELDS[rk]);
  check("presets exclude " + rk, PRESET_FIELDS.indexOf(rk) < 0 && PRESETS.every(function (p) {
    return !Object.prototype.hasOwnProperty.call(p.values, rk);
  }));
}
var restrictedCode = parseShareCode("MHT1:T45,PPS_55W_KO_ENABLE=1,DISPLAY_OC_RESTORE_ENABLE=1", baseCfg);
check("restricted 1D code keeps valid part", restrictedCode.ok, restrictedCode.error);
checkEq("restricted 1D code keeps T45", restrictedCode.values && restrictedCode.values.THERMAL_TARGET, 450);
checkEq("restricted 1D code ignored 2", restrictedCode.ignored && restrictedCode.ignored.length, 2);
check("restricted 1D code not in pairs", !(restrictedCode.pairs || []).some(function (x) {
  return x.indexOf("PPS_55W_KO_ENABLE") === 0 || x.indexOf("DISPLAY_OC_") === 0;
}));

/* ---- V3.1.0 2E-2：电源策略受限字段隔离（13 个） ---- */
var policyRestrictedKeys = [
  "CHARGE_LIMIT_ENABLE", "CHARGE_LIMIT_SOC", "CHARGE_LIMIT_HYST", "CHARGE_LIMIT_MODE",
  "NIGHT_MODE_ENABLE", "NIGHT_START_HM", "NIGHT_END_HM", "NIGHT_THERMAL_TARGET", "NIGHT_CAP_MAX",
  "APP_CHARGE_ENABLE", "APP_CHARGE_GENTLE_THERMAL", "APP_CHARGE_CAP_MA", "APP_CHARGE_BYPASS_MIN_SOC"
];
for (var pri = 0; pri < policyRestrictedKeys.length; pri++) {
  var prk = policyRestrictedKeys[pri];
  check("share rules exclude " + prk, !Object.prototype.hasOwnProperty.call(SHARE_FIELD_RULES, prk));
  check("share order excludes " + prk, SHARE_ORDER.indexOf(prk) < 0);
  check("share defaults exclude " + prk, !Object.prototype.hasOwnProperty.call(SHARE_DEFAULTS, prk));
  check("share restricted includes " + prk, !!SHARE_RESTRICTED_FIELDS[prk]);
  check("presets exclude " + prk, PRESET_FIELDS.indexOf(prk) < 0 && PRESETS.every(function (p) {
    return !Object.prototype.hasOwnProperty.call(p.values, prk);
  }));
}
var policyCode = parseShareCode(
  "MHT1:T45,CHARGE_LIMIT_ENABLE=1,CHARGE_LIMIT_SOC=80,NIGHT_MODE_ENABLE=1,APP_CHARGE_ENABLE=1,APP_CHARGE_CAP_MA=3000",
  baseCfg
);
check("restricted policy code keeps valid part", policyCode.ok, policyCode.error);
checkEq("restricted policy code keeps T45", policyCode.values && policyCode.values.THERMAL_TARGET, 450);
checkEq("restricted policy code ignored 5", policyCode.ignored && policyCode.ignored.length, 5);
check("restricted policy code not in pairs", !(policyCode.pairs || []).some(function (x) {
  return x.indexOf("CHARGE_LIMIT_") === 0 || x.indexOf("NIGHT_") === 0 || x.indexOf("APP_CHARGE_") === 0;
}));

/* ---- V3.1.0 2E-2：strategy.js 纯函数 ---- */
checkEq("protoPresetLabel auto", protoPresetLabel("auto"), "自动");
checkEq("protoPresetLabel pps", protoPresetLabel("pps"), "仅 PPS");
checkEq("protoPresetLabel svooc", protoPresetLabel("svooc"), "仅 SuperVOOC");
checkEq("protoPresetLabel unknown fallback", protoPresetLabel("bogus"), "自动");
check("PROTO_PRESET_LABELS has 4 entries", Object.keys(PROTO_PRESET_LABELS).length === 4);
checkEq("appChargeProfileLabel gentle", appChargeProfileLabel("gentle"), "温和控温");
checkEq("appChargeProfileLabel bypass", appChargeProfileLabel("bypass"), "优先旁路");
check("APP_CHARGE_PROFILE_LABELS has bypass_low_soc", !!APP_CHARGE_PROFILE_LABELS.bypass_low_soc);

checkEq("parseHmStrict 00:00", parseHmStrict("00:00"), 0);
checkEq("parseHmStrict 23:59", parseHmStrict("23:59"), 23 * 60 + 59);
check("parseHmStrict rejects 24:00", parseHmStrict("24:00") === null);
check("parseHmStrict rejects 7:00", parseHmStrict("7:00") === null);
check("parseHmStrict rejects 12:60", parseHmStrict("12:60") === null);
check("parseHmStrict rejects empty", parseHmStrict("") === null);
check("validateNightWindow cross-midnight ok", validateNightWindow("23:00", "07:00").ok);
check("validateNightWindow same rejected", !validateNightWindow("08:00", "08:00").ok);
check("validateNightWindow bad format rejected", !validateNightWindow("23:00", "7:00").ok);

checkEq("formatZramRatio normal", formatZramRatio(100, 32), "3.13x");
checkEq("formatZramRatio invalid", formatZramRatio(0, 32), "—");
checkEq("formatZramRatio compr zero", formatZramRatio(100, 0), "—");
checkEq("formatMiB normal", formatMiB(1572864), "1.5 MiB");
checkEq("formatMiB zero", formatMiB(0), "—");
check("zramSelftestOk zero/zero", zramSelftestOk("0", "0"));
check("zramSelftestOk non-zero bad", !zramSelftestOk("1", "0"));
check("zramSelftestOk empty unknown", !zramSelftestOk("", ""));

checkEq("zramLz4kdsState active", zramLz4kdsState({
  ZRAM_LZ4KDS_BUILTIN_SUPPORTED: "1", ZRAM_LZ4KDS_BUILTIN_ACTIVE: "1", ZRAM_LZ4KDS_BUILTIN_ENABLED: "1"
}).key, "active");
checkEq("zramLz4kdsState pending", zramLz4kdsState({
  ZRAM_LZ4KDS_BUILTIN_SUPPORTED: "1", ZRAM_LZ4KDS_BUILTIN_ACTIVE: "0", ZRAM_LZ4KDS_BUILTIN_ENABLED: "1"
}).key, "pending");
checkEq("zramLz4kdsState disabled", zramLz4kdsState({
  ZRAM_LZ4KDS_BUILTIN_SUPPORTED: "1", ZRAM_LZ4KDS_BUILTIN_ACTIVE: "0", ZRAM_LZ4KDS_BUILTIN_ENABLED: "0"
}).key, "disabled");
var zst = zramLz4kdsState({ ZRAM_LZ4KDS_BUILTIN_SUPPORTED: "0", ZRAM_LZ4KDS_BUILTIN_BLOCK_REASON: "external_conflict:lz4kds" });
checkEq("zramLz4kdsState unsupported", zst.key, "unsupported");
check("zramLz4kdsState reason mentions ext id", zst.reason.indexOf("lz4kds") >= 0);
check("lz4kdsBlockReasonText maps not_ksu", lz4kdsBlockReasonText("not_ksu").indexOf("KernelSU") >= 0);
check("lz4kdsBlockReasonText maps export_crc_mismatch", lz4kdsBlockReasonText("export_crc_mismatch").indexOf("CRC") >= 0);
check("lz4kdsBlockReasonText maps kmi_mismatch family", lz4kdsBlockReasonText("kmi_mismatch").indexOf("6.6-android15-8") >= 0);
check("lz4kdsBlockReasonText maps ko_asset_missing", lz4kdsBlockReasonText("ko_asset_missing").indexOf("KO") >= 0);

var emptyReason = buildReasonItems({});
check("buildReasonItems empty when no strategy", Array.isArray(emptyReason) && emptyReason.length === 0);
var rTemp = buildReasonItems({ TEMP_FULL_ONCE_ACTIVE: "1" });
check("buildReasonItems temp_full", rTemp.length === 1 && rTemp[0].key === "temp_full");
var rSuspend = buildReasonItems({ CHARGE_LIMIT_ACT_MODE: "suspend_mmi", CFG_CHARGE_LIMIT_SOC: "85" });
check("buildReasonItems suspend_mmi", rSuspend.length === 1 && rSuspend[0].label === "停充中");
var rPlc = buildReasonItems({ CHARGE_LIMIT_ACT_MODE: "plc_passthrough", CFG_CHARGE_LIMIT_SOC: "80" });
check("buildReasonItems plc_passthrough", rPlc.length === 1 && rPlc[0].label === "PLC 旁路让渡");
var rNight = buildReasonItems({ NIGHT_MODE_ACTIVE: "1", NIGHT_EFF_THERMAL_TARGET: "380", NIGHT_EFF_CAP_MAX: "0" });
check("buildReasonItems night", rNight.length === 1 && rNight[0].key === "night" && rNight[0].detail.indexOf("38.0°C") >= 0);
var rApp = buildReasonItems({ APP_CHARGE_ACTIVE: "1", APP_CHARGE_FG_PKG: "com.foo", APP_CHARGE_PROFILE: "gentle" });
check("buildReasonItems app", rApp.length === 1 && rApp[0].detail.indexOf("com.foo") >= 0 && rApp[0].detail.indexOf("温和控温") >= 0);
var rProto = buildReasonItems({ PROTO_PRESET_ACTIVE: "pps" });
check("buildReasonItems proto", rProto.length === 1 && rProto[0].key === "proto" && rProto[0].label === "仅 PPS");
var rAll = buildReasonItems({
  TEMP_FULL_ONCE_ACTIVE: "1", CHARGE_LIMIT_ACT_MODE: "plc_passthrough", NIGHT_MODE_ACTIVE: "1",
  APP_CHARGE_ACTIVE: "1", APP_CHARGE_FG_PKG: "p", APP_CHARGE_PROFILE: "cap", PROTO_PRESET_ACTIVE: "ufcs"
});
checkEq("buildReasonItems multi count", rAll.length, 5);

check("rectsIntersect overlap", rectsIntersect({ left: 0, right: 10, top: 0, bottom: 10 }, { left: 5, right: 15, top: 5, bottom: 15 }, 0));
check("rectsIntersect disjoint", !rectsIntersect({ left: 0, right: 10, top: 0, bottom: 10 }, { left: 20, right: 30, top: 0, bottom: 10 }, 0));
check("rectsIntersect pad hits", rectsIntersect({ left: 0, right: 10, top: 0, bottom: 10 }, { left: 13, right: 20, top: 0, bottom: 10 }, 5));

var pst = parsePpsUnlockStat("1 1 1 4400 6400 6400 0 1");
check("parsePpsUnlockStat valid", !!pst && pst.scanOk && pst.captured && pst.active && !pst.canary &&
  pst.origMa === 4400 && pst.curMa === 6400 && pst.targetMa === 6400 && pst.patched === 1);
check("parsePpsUnlockStat rejects short", parsePpsUnlockStat("1 1 1") === null);
check("parsePpsUnlockStat rejects non-numeric", parsePpsUnlockStat("1 1 1 a 6400 6400 0 1") === null);
checkEq("parseHzCsv sorts unique", parseHzCsv("144, 60,120,60,abc,-1,130").join(","), "60,120,130,144");
checkEq("parseHzCsv empty", parseHzCsv("").length, 0);

var algoKeys = ["lz4kds", "lz4kd", "zstd", "lz4", "lzo-rle", "lzo", "deflate"];
for (var aki = 0; aki < algoKeys.length; aki++) check("ZRAM_ALGO_DESC has " + algoKeys[aki], !!ZRAM_ALGO_DESC[algoKeys[aki]]);
check("ZRAM_ALGO_DESC lz4kds mentions LZ4KD+SDDC",
  String(ZRAM_ALGO_DESC.lz4kds).indexOf("LZ4KD") >= 0 && String(ZRAM_ALGO_DESC.lz4kds).indexOf("SDDC") >= 0);

/* 静态红线：零可见原生 <select> / 零危险 DOM / 零旧文案 */
var htmlText = readFileSync(join(rootDir, "webroot", "index.html"), "utf8");
var selectRe = /<select\b[^>]*>/gi;
var selectM = null, selectCount = 0, visibleSelect = 0;
while ((selectM = selectRe.exec(htmlText)) !== null) {
  selectCount++;
  if (!/\bhidden\b/.test(selectM[0])) visibleSelect++;
}
check("index.html has csvSelect hidden container", selectCount >= 1);
check("index.html has zero visible native select", visibleSelect === 0);
check("index.html has no <option tags", htmlText.indexOf("<option") < 0);
for (var fhi = 0; fhi < forbidden.length; fhi++) {
  check("index.html no " + forbidden[fhi], htmlText.indexOf(forbidden[fhi]) < 0);
}
for (var sfi = 0; sfi < files.length; sfi++) {
  var stext = readFileSync(join(jsDir, files[sfi]), "utf8");
  check("no dynamic select in " + files[sfi],
    stext.indexOf("createElement(\"select\")") < 0 && stext.indexOf("createElement('select')") < 0 && stext.indexOf("<select") < 0);
}
check("app.js has no dynamic select",
  appText.indexOf("createElement(\"select\")") < 0 && appText.indexOf("createElement('select')") < 0);

var staleSnippets = [
  "SVOOC (不接管)", "menghua_ace5pro_power_policy", "menghua_ace5pro_common.sh", "ko_abi=7", "目标 ABI 7",
  "WARM 50°C", "生效中 (50.0°C)", "已升至 50.0°C", "44→50°C", "44.0°C 抬至 50.0°C",
  "切 SVOOC 自动恢复", "不做主动封顶", "目前只放开 PPS", "仍交还原厂控制",
  "menghua_ace5pro_charger_wait", "启用阶梯钩子后（默认关闭）",
  "缺少公共库 lib/menhua_ace5pro_common.sh", "无可用 menghua_ace5pro_power_policy.ko"
];
var staleTargets = [{ name: "index.html", text: htmlText }, { name: "app.js", text: appText }];
for (var sfi2 = 0; sfi2 < files.length; sfi2++) {
  staleTargets.push({ name: files[sfi2], text: readFileSync(join(jsDir, files[sfi2]), "utf8") });
}
for (var sti = 0; sti < staleTargets.length; sti++) {
  for (var snj = 0; snj < staleSnippets.length; snj++) {
    check("no stale copy '" + staleSnippets[snj] + "' in " + staleTargets[sti].name,
      staleTargets[sti].text.indexOf(staleSnippets[snj]) < 0);
  }
}

/* 新卡片/元素与关键接口静态检查 */
var requiredIds = [
  "protoCard", "pps5aSwitch", "pps5aPill", "displayOcCard", "displayOcKickBtn", "displayOcProbeBtn",
  "zramAlgoTrigger", "tileBindingTrigger", "zramLz4kdsBadge", "zramLz4kdsWarn",
  "svoocCanaryAlert", "koLastErrState", "jierongGuard", "hsRawFcc",
  "inDisplayOcDelay", "inDisplayOcGap"
];
for (var ri = 0; ri < requiredIds.length; ri++) {
  check("index.html has id " + requiredIds[ri], htmlText.indexOf('id="' + requiredIds[ri] + '"') >= 0);
}
var uiCoreText = readFileSync(join(jsDir, "ui-core.js"), "utf8");
check("ui-core exports openOptionSheet", uiCoreText.indexOf("export function openOptionSheet") >= 0);
check("ui-core exports closeOptionSheet", uiCoreText.indexOf("export function closeOptionSheet") >= 0);
var tuningText = readFileSync(join(jsDir, "tuning.js"), "utf8");
var strategyText = readFileSync(join(jsDir, "strategy.js"), "utf8");
check("tuning/strategy handles ZRAM_APPLY_RC 7", (tuningText + strategyText).indexOf('zramRc === "7"') >= 0 || (tuningText + strategyText).indexOf('ZRAM_APPLY_RC === "7"') >= 0);
check("tuning/strategy lz4kds toast text", (tuningText + strategyText).indexOf("检测到独立 lz4kds 模块活跃，已安全跳过本模块重建") >= 0);
check("tuning FORM_LIMITS display oc",
  tuningText.indexOf("DISPLAY_OC_DELAY_MS: { min: 200, max: 3000 }") >= 0 &&
  tuningText.indexOf("DISPLAY_OC_STEP_GAP_MS: { min: 50, max: 1000 }") >= 0);
check("tuning FORM_LIMITS SVOOC", tuningText.indexOf("SVOOC_CAP_MAX: { min: 500, max: 12700 }") >= 0);

/* ---- V3.1.0 2E-2：新增 DOM ID / FORM_FIELDS / FORM_LIMITS 断言 ---- */
var requiredIds2e2 = [
  "strategyReasonBar", "protoPresetCard", "protoPresetTrigger", "protoPresetValue", "protoPresetPill",
  "chargeLimitCard", "chargeLimitSwitch", "inChargeLimitSoc", "inChargeLimitHyst",
  "chargeLimitModeTrigger", "chargeLimitModeValue", "tempFullBtn", "tempFullState",
  "nightModeCard", "nightModeSwitch", "inNightStart", "inNightEnd", "inNightThermal", "inNightCap",
  "appChargeCard", "appChargeSwitch", "inAppChargeThermal", "inAppChargeCap", "inAppChargeBypassSoc",
  "inAppChargeRulePkg", "appChargeRulePickBtn", "appChargeProfileTrigger", "appChargeProfileValue",
  "appChargeRuleAddBtn", "appChargeRuleClearBtn", "appChargeRulesList", "appChargeRuleCount",
  "zramBuiltinState", "zramBuiltinHint", "zramMetrics", "zramSddcMetrics", "zramAlgoGuide", "zramRatio", "zramUsed",
  "zramSddcSaved", "zramSddcDetail", "zramSelftest", "zramDownstream", "zramHoldersRow", "zramDownstreamHolders", "zramNodegradeTip",
  "zramDisableToolBtn", "zramLz4kdsWarnText", "advInfoCard", "advProto", "advAdapter",
  "advPdSummary", "advBus", "advImpedance", "advRefreshBtn",
  "conflictCard", "conflictScanBtn", "conflictBadge", "conflictList"
];
for (var ri2 = 0; ri2 < requiredIds2e2.length; ri2++) {
  check("index.html has id " + requiredIds2e2[ri2], htmlText.indexOf('id="' + requiredIds2e2[ri2] + '"') >= 0);
}
check("index.html zramNodegradeTip uses 其他", htmlText.indexOf("回退到其他算法") >= 0);
check("FORM_FIELDS CHARGE_LIMIT_SOC default 85", !!formMap.CHARGE_LIMIT_SOC && formMap.CHARGE_LIMIT_SOC[4] === 85);
check("FORM_FIELDS CHARGE_LIMIT_HYST default 3", !!formMap.CHARGE_LIMIT_HYST && formMap.CHARGE_LIMIT_HYST[4] === 3);
check("FORM_FIELDS NIGHT_THERMAL_TARGET default 380", !!formMap.NIGHT_THERMAL_TARGET && formMap.NIGHT_THERMAL_TARGET[4] === 380);
check("FORM_FIELDS NIGHT_CAP_MAX default 0", !!formMap.NIGHT_CAP_MAX && formMap.NIGHT_CAP_MAX[4] === 0);
check("FORM_FIELDS APP_CHARGE_GENTLE_THERMAL default 390", !!formMap.APP_CHARGE_GENTLE_THERMAL && formMap.APP_CHARGE_GENTLE_THERMAL[4] === 390);
check("FORM_FIELDS APP_CHARGE_CAP_MA default 3000", !!formMap.APP_CHARGE_CAP_MA && formMap.APP_CHARGE_CAP_MA[4] === 3000);
check("FORM_FIELDS APP_CHARGE_BYPASS_MIN_SOC default 20", !!formMap.APP_CHARGE_BYPASS_MIN_SOC && formMap.APP_CHARGE_BYPASS_MIN_SOC[4] === 20);
check("tuning FORM_LIMITS 2B/2C/2D",
  tuningText.indexOf("CHARGE_LIMIT_SOC: { min: 70, max: 95 }") >= 0 &&
  tuningText.indexOf("CHARGE_LIMIT_HYST: { min: 1, max: 10 }") >= 0 &&
  tuningText.indexOf("NIGHT_THERMAL_TARGET: { min: 300, max: 500 }") >= 0 &&
  tuningText.indexOf("NIGHT_CAP_MAX: { min: 0, max: 9100 }") >= 0 &&
  tuningText.indexOf("APP_CHARGE_GENTLE_THERMAL: { min: 300, max: 500 }") >= 0 &&
  tuningText.indexOf("APP_CHARGE_CAP_MA: { min: 1000, max: 9100 }") >= 0 &&
  tuningText.indexOf("APP_CHARGE_BYPASS_MIN_SOC: { min: 10, max: 90 }") >= 0);
check("overview renders strategy reason bar", readFileSync(join(jsDir, "overview.js"), "utf8").indexOf("renderStrategyReason") >= 0);
check("app.js has no innerHTML", appText.indexOf("inner" + "HTML") < 0);

/* ---- V3.2.0 3A：五页底栏、12 个推入式二级详情页与设置指引断言 ---- */
var expectedTabs = ["overview", "charging", "features", "diag", "settings"];
check("index.html sets --mx-tab-count:5", htmlText.indexOf("--mx-tab-count:5") >= 0);
check("index.html has no legacy tab-tuning", htmlText.indexOf('id="tab-tuning"') < 0);
for (var ti = 0; ti < expectedTabs.length; ti++) {
  var tn = expectedTabs[ti];
  check("index.html has tab panel tab-" + tn, htmlText.indexOf('id="tab-' + tn + '"') >= 0);
  check("index.html has nav item data-tab=" + tn, htmlText.indexOf('data-tab="' + tn + '"') >= 0);
}
checkEq("SUBPAGE_KEYS count is 21", SUBPAGE_KEYS.length, 21);
for (var ski = 0; ski < SUBPAGE_KEYS.length; ski++) {
  var sk = SUBPAGE_KEYS[ski];
  var sm = SUBPAGE_META[sk];
  check("SUBPAGE_META exists for " + sk, !!sm);
  check("SUBPAGE_META title/badge valid for " + sk, !!(sm && sm.title && sm.badge && (sm.tab === "overview" || sm.tab === "charging" || sm.tab === "features" || sm.tab === "diag" || sm.tab === "settings")));
  check("SUBPAGE_META guide complete for " + sk, !!(sm && sm.guide && sm.guide.what && sm.guide.recommend && sm.guide.effect));
  check("index.html has subpage entry " + sk, sk === "overview:battery_detail"
    ? (htmlText.indexOf('id="healthMoreBtn"') >= 0 && htmlText.indexOf('id="subpage-overview-battery_detail"') >= 0)
    : htmlText.indexOf('data-open-subpage="' + sk + '"') >= 0);
  check("index.html has subpage view " + sk, htmlText.indexOf('data-subpage="' + sk + '"') >= 0);
}
check("diag sessions card is expanded directly on diag tab",
  htmlText.indexOf('id="csvSessionsCard"') >= 0 &&
  htmlText.indexOf('id="csvChartPreview"') >= 0 &&
  htmlText.indexOf('id="csvSvg"') >= 0 &&
  htmlText.indexOf('data-subpage="diag:sessions"') < 0);
check("maintenanceCard merged into diag:logs",
  htmlText.indexOf('id="maintenanceCard"') >= 0 &&
  htmlText.indexOf('data-subpage="settings:maintenance"') < 0);
check("overview deduplicated battExtCard and status tiles",
  htmlText.indexOf('id="battExtCard"') < 0 &&
  htmlText.indexOf('id="stCharge"') < 0 &&
  htmlText.indexOf('id="tfgTile"') >= 0 &&
  htmlText.indexOf('id="sohTile"') >= 0 &&
  htmlText.indexOf('id="cycleTile"') >= 0 &&
  htmlText.indexOf('id="cutoffItem"') >= 0);
check("expert subpage cards are collapsible details",
  htmlText.indexOf('id="expertThermalFold"') >= 0 &&
  htmlText.indexOf('id="expertHooksFold"') >= 0 &&
  htmlText.indexOf('id="expertCapsCard"') >= 0 &&
  htmlText.indexOf('id="expertPidFold"') >= 0 &&
  htmlText.indexOf('id="expertHvFold"') >= 0);
var requiredIds3a = [
  "topbarMain", "topbarSubpage", "subpageBackBtn", "subpageTitle", "subpageGuideBtn",
  "chargingIndex", "chargingStage", "featuresIndex", "featuresStage",
  "diagIndex", "diagStage", "settingsIndex", "settingsStage",
  "presetSheet", "presetSheetTrigger", "dirPresetVal", "shareSheetTrigger",
  "superPsCard"
];
for (var r3i = 0; r3i < requiredIds3a.length; r3i++) {
  check("index.html has 3A id " + requiredIds3a[r3i], htmlText.indexOf('id="' + requiredIds3a[r3i] + '"') >= 0);
}
check("index.html superPsCard title has no 2% prefix", htmlText.indexOf("2% 防超级省电") < 0);
check("index.html has no standalone zramBuiltinSwitch", htmlText.indexOf('id="zramBuiltinSwitch"') < 0);
check("tuning/strategy handles ZRAM_LZ4KDS_ACTION", (tuningText + strategyText).indexOf("ZRAM_LZ4KDS_ACTION") >= 0);

/* ---- V3.2.0 3C：新版状态主页功能落地总览 + 充电通道 2×2 + 设置首页平铺关于/生态/鸣谢 ---- */
var requiredIds3c = [
  "featureOverviewCard", "featureOverviewGrid", "ovSvcPill",
  "ovLz4kds", "ovPps55w", "ovLimitNight", "ovAppProto", "ovThermalBright", "ovSysQuick",
  "chargeCard", "adpPowerVal", "thermalCard",
  "aboutCard", "aboutEcoCard", "aboutCreditsCard", "aboutVersion", "aboutApkLine",
  "updateCard", "aboutApkVer", "openUpdateBtn",
  "openGithubBtn", "openQqGroupBtn", "copyQqGroupBtn", "openCoolapkBtn", "openCreditFglBtn", "openCreditWasdBtn"
];
for (var r3ci = 0; r3ci < requiredIds3c.length; r3ci++) {
  check("index.html has 3C id " + requiredIds3c[r3ci], htmlText.indexOf('id="' + requiredIds3c[r3ci] + '"') >= 0);
}
check("index.html unwraps overviewExtFold into flat cards", htmlText.indexOf('id="overviewExtFold"') < 0);
check("about author is menghua-ovo", htmlText.indexOf("<b>menghua-ovo</b>") >= 0);
check("index.html removed standalone dtboCard and pps55wCard",
  htmlText.indexOf('id="dtboCard"') < 0 && htmlText.indexOf('id="pps55wCard"') < 0 && htmlText.indexOf('id="ovDisplayOc"') < 0);
check("FORM_FIELDS BRIGHT_SCREEN_CAP_MAX default 8000", !!formMap.BRIGHT_SCREEN_CAP_MAX && formMap.BRIGHT_SCREEN_CAP_MAX[4] === 8000);
checkEq("SHARE_DEFAULTS BRIGHT_SCREEN_CAP_MAX", SHARE_DEFAULTS.BRIGHT_SCREEN_CAP_MAX, 8000);
var p55Dtbo = pps55wViewState({ DTBO_PPS_5A: "1", CFG_PPS_5A_ENABLE: "1" });
checkEq("pps55wViewState DTBO ready label", p55Dtbo.label, "可以激活");
check("pps55wViewState DTBO hides impl details", p55Dtbo.label.indexOf("DTBO") < 0 && p55Dtbo.sub.indexOf("KO") < 0);
var p55KoReady = pps55wViewState({ DTBO_PPS_5A: "0", POLICY_PPS_55W_UNLOCKABLE: "1", CFG_PPS_5A_ENABLE: "1", CFG_PPS_55W_KO_ENABLE: "1" });
checkEq("pps55wViewState KO ready label", p55KoReady.label, "可以激活");
var p55KoAct = pps55wViewState({ DTBO_PPS_5A: "0", POLICY_PPS_55W_UNLOCKABLE: "1", CFG_PPS_5A_ENABLE: "1", CFG_PPS_55W_KO_ENABLE: "1", PPS_55W_KO_ACTIVE: "1" });
checkEq("pps55wViewState KO active label", p55KoAct.label, "已激活");
var p55Off = pps55wViewState({ DTBO_PPS_5A: "0", POLICY_PPS_55W_UNLOCKABLE: "1", CFG_PPS_5A_ENABLE: "1", CFG_PPS_55W_KO_ENABLE: "0" });
checkEq("pps55wViewState off label", p55Off.label, "未开启");
var p55Unavail = pps55wViewState({ DTBO_PPS_5A: "0", POLICY_PPS_55W_UNLOCKABLE: "0", CFG_PPS_5A_ENABLE: "1", CFG_PPS_55W_KO_ENABLE: "1" });
checkEq("pps55wViewState unavailable label", p55Unavail.label, "暂不可用");
check("about has Project MHT QQ group 1139289736", htmlText.indexOf("1139289736") >= 0 && htmlText.indexOf("https://qm.qq.com/q/8QIkbbEARG") >= 0);
check("about has 2 active ecosystem repos and hides archived pps5a-ko",
  htmlText.indexOf("ace5pro-dtbo-tweaker") >= 0 &&
  htmlText.indexOf("ace5pro-lz4kds-zram") >= 0 &&
  htmlText.indexOf("ace5pro-pps5a-ko") < 0);
check("about credits 枫落1911 and WASD_Destroy GitHub profiles",
  htmlText.indexOf("https://github.com/aapplle") >= 0 &&
  htmlText.indexOf("枫落1911") >= 0 &&
  htmlText.indexOf("https://github.com/WASDDestroy") >= 0 &&
  htmlText.indexOf("WASD_Destroy") >= 0);

/* ---- V3.2.0 3D：新版 5 步无倒计时引导向导断言 ---- */
check("index.html has wizardPrev button", htmlText.indexOf('id="wizardPrev"') >= 0);
check("index.html has no wizardTimer countdown", htmlText.indexOf('id="wizardTimer"') < 0);
var diagText = readFileSync(join(jsDir, "diag.js"), "utf8");
check("diag wizard is 5 steps without countdown timer", diagText.indexOf("total: 5") >= 0 && diagText.indexOf("秒后按默认继续") < 0);
check("diag exports runConflictScan", diagText.indexOf("export async function runConflictScan") >= 0);

/* ---- V3.2.0 3E：自定义模块内壁纸 + APK 壳 V2.5.0 静态门禁 ---- */
var requiredIds3e = [
  "settingsIndex", "settingsStage", "dirSettingsAppearanceVal", "dirSettingsShellVal",
  "dirDiagLogsVal", "dirSettingsUpdateVal", "themePreviewCard",
  "amoledDarkSwitch", "progBlurSwitch", "wpHighContrastSwitch", "rebootBtn",
  "wpLayer", "wpLayerImg", "wpLayerScrim", "wallpaperBlock",
  "wpFileInput", "wpPickBtn", "wpUseSysBtn", "wpClearBtn", "wpAdjustBlock",
  "wpBlurRange", "wpBlurVal", "wpScrimRange", "wpScrimVal",
  "wpCardAlphaRange", "wpCardAlphaVal", "wpGlassSwitch", "wpStatusTip",
  "heroBgLayer", "heroBgImg", "heroBgCard", "heroBgFileInput", "heroBgPickBtn", "heroBgUseSysBtn", "heroBgClearBtn",
  "heroBgAdjustBlock", "heroStyleGroup", "heroScrimRange", "heroScrimVal", "heroBgStatusTip",
  "cropModal", "cropCanvas", "cropRatioBadge", "cropZoomRange", "cropZoomVal", "cropResetBtn", "cropCancelBtn", "cropApplyBtn"
];
for (var r3ei = 0; r3ei < requiredIds3e.length; r3ei++) {
  check("index.html has 3E id " + requiredIds3e[r3ei], htmlText.indexOf('id="' + requiredIds3e[r3ei] + '"') >= 0);
}
check("index.html wraps sliders with wp-range-fill", htmlText.indexOf('class="wp-range-fill"') >= 0);
check("wallpaper.js supports stage_sys and clear_sys_stage", readFileSync(join(jsDir, "wallpaper.js"), "utf8").indexOf("stage_sys") >= 0 && readFileSync(join(jsDir, "wallpaper.js"), "utf8").indexOf("clear_sys_stage") >= 0);
check("ui-core bindSwipe excludes range inputs", uiCoreText.indexOf('input[type="range"]') >= 0);
var wpText = readFileSync(join(jsDir, "wallpaper.js"), "utf8");
check("wallpaper.js does not store base64 in localStorage", wpText.indexOf("localStorage") < 0);
check("wallpaper.js uses chunked upload for bg and hero", wpText.indexOf("chunk_begin") >= 0 && wpText.indexOf("chunk_commit") >= 0 && wpText.indexOf("hero_") >= 0);
check("wallpaper.js has interactive cropper", wpText.indexOf("exportCroppedJpegBase64") >= 0 && wpText.indexOf("openCropperWithFile") >= 0);
var apkJavaDir = existsSync(join(rootDir, "apk", "src", "com", "menghua", "tempo"))
  ? join(rootDir, "apk", "src", "com", "menghua", "tempo")
  : join(rootDir, "apk", "src", "com", "menghua", "ace5pro");
var mainJava = readFileSync(join(apkJavaDir, "MainActivity.java"), "utf8");
check("MainActivity implements onShowFileChooser", mainJava.indexOf("onShowFileChooser") >= 0 && mainJava.indexOf("onActivityResult") >= 0);
check("MainActivity Java 8 zero lambda", mainJava.indexOf("->") < 0);
var shellProp = readFileSync(join(rootDir, "apk", "shell.prop"), "utf8");
check("shell.prop bumped to V2.5.5 (20505)",
  shellProp.indexOf("versionName=V2.5.5") >= 0 && shellProp.indexOf("versionCode=20505") >= 0);

check("ui-core exports layerBackDropQuiet", uiCoreText.indexOf("export function layerBackDropQuiet") >= 0);
check("ui-core exposes __menghuaHandleBack", uiCoreText.indexOf("__menghuaHandleBack") >= 0);

/* ---- V3.2.0 终审 UI / 状态归因回归门禁 ---- */
var styleCss = readFileSync(join(rootDir, "webroot", "style.css"), "utf8");
check("hero-tags allows natural wrap", /\.hero-tags\s*\{[^}]*flex-wrap:\s*wrap/.test(styleCss));
var constText = readFileSync(join(jsDir, "constants.js"), "utf8");
["charge_limit", "app_bypass", "low_temp", "adsp_assist", "failsafe_latched"].forEach(function (ph) {
  check("PHASE_MAP covers " + ph, constText.indexOf(ph + ":") >= 0);
});
var ovText = readFileSync(join(jsDir, "overview.js"), "utf8");
check("protoConflict checks PROTO_PRESET_ACTIVE", ovText.indexOf("d.PROTO_PRESET_ACTIVE") >= 0 && ovText.indexOf("effUfcsEn") >= 0);
var mainJsText = readFileSync(join(jsDir, "main.js"), "utf8");
check("chargeLimitBar handles bright_fcc jump", mainJsText.indexOf('code === "bright_fcc"') >= 0);
check("resetConf modal reflects 55W default on", mainJsText.indexOf("免 DTBO 内核补丁默认开启") >= 0);
check("wizard skip toast points to diag logs", diagText.indexOf("诊断 → 日志、诊断包与维护重置") >= 0);

/* ---- V3.2.0 阶段 3G 回归门禁 ---- */
// 1) 49.5°C 温度边界（TX / FT / TR）与分享码默认值
checkEq("SHARE_DEFAULTS ENGAGE_MAX_TEMP 495", SHARE_DEFAULTS.ENGAGE_MAX_TEMP, 495);
checkEq("SHARE_DEFAULTS FULL_HOOK_MAX_TEMP 495", SHARE_DEFAULTS.FULL_HOOK_MAX_TEMP, 495);
checkEq("TX max 495", SHARE_FIELD_RULES.ENGAGE_MAX_TEMP.max, 495);
checkEq("TR max 494", SHARE_FIELD_RULES.ENGAGE_RESUME_TEMP.max, 494);
checkEq("FT max 495", SHARE_FIELD_RULES.FULL_HOOK_MAX_TEMP.max, 495);
var tx495 = parseShareCode("MHT1:TX49.5", baseCfg);
check("TX49.5 parses", tx495.ok, tx495.error);
checkEq("TX49.5 zero delta vs 495", tx495.changes && tx495.changes.length, 0);
checkEq("TX49.5 value", tx495.values && tx495.values.ENGAGE_MAX_TEMP, 495);
check("TX50 rejected", !parseShareCode("MHT1:TX50", baseCfg).ok);
check("TR49.5 rejected", !parseShareCode("MHT1:TR49.5", baseCfg).ok);
check("TR49.4 accepted", parseShareCode("MHT1:TR49.4", baseCfg).ok);
check("CHARGE_ENABLE is restricted", !!SHARE_RESTRICTED_FIELDS.CHARGE_ENABLE);
var ceIgnored = parseShareCode("MHT1:T45,CHARGE_ENABLE=0", baseCfg);
check("CHARGE_ENABLE in share code is ignored", ceIgnored.ok && ceIgnored.ignored && ceIgnored.ignored.some(function (x) { return x.key === "CHARGE_ENABLE"; }));

// 2) 4 档预设 10 字段与开箱默认对齐（daily 命中默认配置）
checkEq("PRESET_FIELDS has 10 fields", PRESET_FIELDS.length, 10);
check("PRESET_FIELDS has SVOOC_CAP_MAX", PRESET_FIELDS.indexOf("SVOOC_CAP_MAX") >= 0);
var defaultCfg = {};
Object.keys(SHARE_DEFAULTS).forEach(function (k) { defaultCfg["CFG_" + k] = String(SHARE_DEFAULTS[k]); });
defaultCfg.CFG_CAP_MAX = String(SHARE_DEFAULTS.UFCS_CAP_MAX);
var dailyMatched = matchPreset(defaultCfg);
check("daily preset matches V3.2.0 default config", !!dailyMatched && dailyMatched.id === "daily");
checkEq("daily THERMAL_TARGET 500", PRESETS[0].values.THERMAL_TARGET, 500);
checkEq("daily bright screen on", PRESETS[0].values.BRIGHT_SCREEN_CAP_ENABLE, 1);
checkEq("turbo bright cap 10000", PRESETS[1].values.BRIGHT_SCREEN_CAP_MAX, 10000);
checkEq("gentle thermal 410", PRESETS[2].values.THERMAL_TARGET, 410);
checkEq("gaming bright cap 3500", PRESETS[3].values.BRIGHT_SCREEN_CAP_MAX, 3500);

// 3) 冲突引擎前端契约（域徽章、二选一裁决、待确认提示）
check("constants ERR_MAP has uv_low_vbat", constText.indexOf("uv_low_vbat") >= 0);
check("constants ERR_MAP has uv_conflict", constText.indexOf("uv_conflict") >= 0);
check("diag.js resolves conflicts", diagText.indexOf("conflict_resolve") >= 0 && diagText.indexOf("uninstall_theirs") >= 0 && diagText.indexOf("keep_theirs") >= 0);
check("diag.js joins multi-domain modal labels with slash", diagText.indexOf('domLabels.join(" / ")') >= 0 && diagText.indexOf("domBox.textContent") < 0);
check("overview.js shows CONFLICT_PENDING_COUNT", ovText.indexOf("CONFLICT_PENDING_COUNT") >= 0);
check("overview.js has ko_ready mapping", ovText.indexOf("ko_ready") >= 0 && ovText.indexOf("disabled") >= 0);
check("subpages.js prioritizes disabled/failsafe/watchdog", (function () {
  var sp = readFileSync(join(jsDir, "subpages.js"), "utf8");
  var iDis = sp.indexOf('d.RUN_MODE === "disabled"');
  var iFs = sp.indexOf('d.RUN_MODE === "failsafe"');
  var iWd = sp.indexOf('d.RUN_MODE === "watchdog"');
  var iUf = sp.indexOf('d.RUN_MODE === "user_fallback"');
  var iKo = sp.indexOf('d.RUN_MODE === "ko_ready"');
  return iDis >= 0 && iDis < iFs && iFs < iWd && iWd < iUf && iUf < iKo;
})());
check("index.html has chargeEnableSwitch", htmlText.indexOf('id="chargeEnableSwitch"') >= 0);
check("index.html thresholds 49.5/49.4", htmlText.indexOf('max="49.5"') >= 0 && htmlText.indexOf('max="49.4"') >= 0);
check("style.css replaces soc-ring-inner with soc-track", styleCss.indexOf(".soc-ring-inner") < 0 && styleCss.indexOf("hero-immersive .hero-card .soc-track") >= 0);
var materialCss = readFileSync(join(rootDir, "webroot", "material.css"), "utf8");
check("material.css has has-hero-bg override", materialCss.indexOf('html[data-ui-style="material"].has-hero-bg .hero-card') >= 0);
check("material.css hero-bg soc-track-bg uses stroke not fill", /\.has-hero-bg\s+\.hero-card\s+\.soc-track-bg[\s\S]{0,180}stroke:/.test(materialCss) && !/\.has-hero-bg\s+\.hero-card\s+\.soc-track-bg\s*\{[^}]*fill:/.test(materialCss));
check("overview.js lastNoticeKey tracks CONFLICT_PENDING_COUNT and CFG_CHARGE_ENABLE", /lastNoticeKey[\s\S]{0,2200}d\.CFG_CHARGE_ENABLE[\s\S]{0,120}d\.CONFLICT_PENDING_COUNT/.test(ovText) || /d\.CFG_CHARGE_ENABLE \|\| ""[\s\S]{0,120}d\.CONFLICT_PENDING_COUNT \|\| ""/.test(ovText));
check("overview.js guards fallback notice on CFG_CHARGE_ENABLE !== 0", ovText.indexOf('d.CFG_CHARGE_ENABLE !== "0" && !isHt && fastProtoOn') >= 0);
check("overview.js ht fallback default is 495", ovText.indexOf("num(d.CFG_ENGAGE_MAX_TEMP, 495)") >= 0);
check("ui-core syncs native system bars", uiCoreText.indexOf("syncNativeSystemBars") >= 0 && uiCoreText.indexOf("syncSystemBars") >= 0);

// 4) APK 壳 Java 红线：零 lambda / 零方法引用（去除注释后扫描，避免 Javadoc 箭头误报）；新增特性存在
var apkJavaFiles = readdirSync(apkJavaDir).filter(function (n) { return n.endsWith(".java"); });
var javaLambda = [];
var javaMethodRef = [];
for (var ji = 0; ji < apkJavaFiles.length; ji++) {
  var jt = readFileSync(join(apkJavaDir, apkJavaFiles[ji]), "utf8");
  var jtCode = jt.replace(/\/\*[\s\S]*?\*\//g, "").replace(/\/\/.*$/gm, "");
  if (jtCode.indexOf("->") >= 0) javaLambda.push(apkJavaFiles[ji]);
  if (jtCode.indexOf("::") >= 0) javaMethodRef.push(apkJavaFiles[ji]);
}
check("all apk java zero lambda", javaLambda.length === 0, javaLambda.join(","));
check("all apk java zero method reference", javaMethodRef.length === 0, javaMethodRef.join(","));
var ksuJava = readFileSync(join(apkJavaDir, "KsuBridge.java"), "utf8");
check("KsuBridge exposes syncSystemBars", ksuJava.indexOf("syncSystemBars") >= 0);
var notifyJava = readFileSync(join(apkJavaDir, "ChargingNotifyService.java"), "utf8");
var shellStateJava = readFileSync(join(apkJavaDir, "ShellState.java"), "utf8");
["charge_limit", "app_bypass", "failsafe_latched", "low_temp", "adsp_assist", "waiting_hv"].forEach(function (ph) {
  check("ChargingNotifyService phase " + ph, shellStateJava.indexOf('"' + ph + '"') >= 0);
});
check("ShellState presets use UFCS_CAP_MAX and SVOOC_CAP_MAX", shellStateJava.indexOf('"UFCS_CAP_MAX"') >= 0 && shellStateJava.indexOf('"SVOOC_CAP_MAX"') >= 0);
var manifestXml = readFileSync(join(rootDir, "apk", "AndroidManifest.xml"), "utf8");
check("AndroidManifest version 20505 (V2.5.5)",
  manifestXml.indexOf('android:versionCode="20505"') >= 0 && manifestXml.indexOf('android:versionName="V2.5.5"') >= 0);
var nightTheme = readFileSync(join(rootDir, "apk", "res", "values-night", "themes.xml"), "utf8");
check("values-night theme disables light status bar", nightTheme.indexOf("windowLightStatusBar") >= 0 && nightTheme.indexOf("false") >= 0);
check("values-night theme uses transparent system bars", nightTheme.indexOf('name="android:statusBarColor">@android:color/transparent') >= 0 && nightTheme.indexOf('name="android:navigationBarColor">@android:color/transparent') >= 0);
check("MainActivity enables edge-to-edge and density-scaled insets", mainJava.indexOf("setDecorFitsSystemWindows(false)") >= 0 && mainJava.indexOf("setNavigationBarContrastEnforced(false)") >= 0 && mainJava.indexOf("Math.ceil(topPx / density)") >= 0 && mainJava.indexOf("injectInsetsJs") >= 0);
check("KsuBridge keeps system bars transparent", ksuJava.indexOf("setStatusBarColor(Color.TRANSPARENT)") >= 0 && ksuJava.indexOf("setNavigationBarColor(Color.TRANSPARENT)") >= 0);

// 7) V3.3.0 前置修复回归：NIGHT_START_HM/NIGHT_END_HM 冒号白名单、数字键盘时间归一化、滚动感知顶栏防白雾
[
  "NIGHT_START_HM=03:00",
  "NIGHT_END_HM=07:00",
  "NIGHT_START_HM=23:59",
  "NIGHT_END_HM=00:00",
  "THERMAL_TARGET=480",
  "ZRAM_ALGO=lz4kds",
  "CHARGE_LIMIT_MODE=plc_or_suspend",
  "LOW_BATT_HOLD_MODE=native",
  "CHARGE_ENABLE=1"
].forEach(function (pair) {
  check("isValidConfPair accepts " + pair, isValidConfPair(pair));
});
[
  "NIGHT_START_HM=24:00",
  "NIGHT_START_HM=12:60",
  "NIGHT_START_HM=03:00;id",
  "NIGHT_START_HM=03:00'x",
  "THERMAL_TARGET=$(id)",
  "BAD=a:b",
  "lower=1",
  "NO_EQ"
].forEach(function (pair) {
  check("isValidConfPair rejects " + pair, !isValidConfPair(pair));
});
checkEq("normalizeHmInput 0300", normalizeHmInput("0300"), "03:00");
checkEq("normalizeHmInput 300", normalizeHmInput("300"), "03:00");
checkEq("normalizeHmInput 3", normalizeHmInput("3"), "03:00");
checkEq("normalizeHmInput 23", normalizeHmInput("23"), "23:00");
checkEq("normalizeHmInput 3:00", normalizeHmInput("3:00"), "03:00");
checkEq("normalizeHmInput 3:5", normalizeHmInput("3:5"), "03:05");
checkEq("normalizeHmInput fullwidth colon", normalizeHmInput("03：00"), "03:00");
checkEq("normalizeHmInput dot sep", normalizeHmInput("03.30"), "03:30");
checkEq("normalizeHmInput dash sep", normalizeHmInput("07-15"), "07:15");
checkEq("normalizeHmInput space sep", normalizeHmInput("23 45"), "23:45");
check("normalizeHmInput preserves invalid 2400 for rejection", parseHmStrict(normalizeHmInput("2400")) === null);
check("normalizeHmInput preserves invalid 1260 for rejection", parseHmStrict(normalizeHmInput("1260")) === null);
check("tuning.js uses isValidConfPair", readFileSync(join(jsDir, "tuning.js"), "utf8").indexOf("isValidConfPair(pairs[pi])") >= 0);
check("main.js normalizes night time input", readFileSync(join(jsDir, "main.js"), "utf8").indexOf("normalizeHmInput(") >= 0);
check("ui-core toggles html.is-scrolled on panel scroll", uiCoreText.indexOf('"is-scrolled", scrollTop > 8') >= 0);
check("style.css topbar transparent at top and feathered when scrolled", styleCss.indexOf("html.has-wallpaper .topbar {\n  background: transparent;") >= 0 && styleCss.indexOf("html.has-wallpaper.is-scrolled.prog-blur .topbar::before") >= 0);
check("material.css topbar transparent at top and feathered when scrolled", materialCss.indexOf('html[data-ui-style="material"].has-wallpaper .topbar {\n  background: transparent;') >= 0 && materialCss.indexOf('html[data-ui-style="material"].has-wallpaper.is-scrolled.prog-blur .topbar::before') >= 0);

// 5) action.sh 存在、LF 行尾、仅用 echo/printf、流式装 APK
var actionSh = readFileSync(join(rootDir, "action.sh"), "utf8");
check("action.sh uses echo not ui_print", actionSh.indexOf("ui_print") < 0 && actionSh.indexOf("echo") >= 0);
check("action.sh has no CR", actionSh.indexOf("\r") < 0);
check("action.sh passes MODDIR and uses streaming APK install", actionSh.indexOf('MODDIR="$MODDIR" "$CORE" webui install_apk') >= 0 && actionSh.indexOf('pm install -r "$_apk"') < 0);
check("action.sh launches MainActivity", actionSh.indexOf("am start") >= 0 && actionSh.indexOf("MainActivity") >= 0);

// 6) changelog/V3.2.0.md 与 customize.sh 覆盖升级/双根保护
var clText = readFileSync(join(rootDir, "changelog", "V3.2.0.md"), "utf8");
check("changelog V3.2.0 covers 3G highlights", clText.indexOf("CHARGE_ENABLE") >= 0 && clText.indexOf("action.sh") >= 0 && clText.indexOf("二选一裁决") >= 0 && clText.indexOf("防白闪") >= 0);
var custSh = readFileSync(join(rootDir, "customize.sh"), "utf8");
check("customize.sh skips decided modules and preserves config on upgrade", custSh.indexOf("conflict_decisions.conf") >= 0 && custSh.indexOf('_have_conf" = "1"') >= 0 && custSh.indexOf("/data/adb/modules/$_id/disable") >= 0 && custSh.indexOf("/data/adb/modules_update/$_id/disable") >= 0);

// 8) V3.3.0 阶段 4A（冰川硅碳电池去虚标真健康度）与阶段 4C（实时 Votable 选票透视抽屉）
var thEmpty = formatTrueHealthSummary({});
checkEq("4A fallback rawSoh", thEmpty.rawSohText, "—");
checkEq("4A fallback rawFcc", thEmpty.rawFccText, "—");
checkEq("4A fallback qmax", thEmpty.qmaxText, "—");
checkEq("4A fallback cells", thEmpty.cellsText, "—");
checkEq("4A fallback fvDec", thEmpty.fvDecText, "—");
checkEq("4A fallback csvTrend", thEmpty.csvTrendText, "—");
checkEq("4A fallback designCap", thEmpty.designCapText, "—");
check("4A fallback coeffOk false", !thEmpty.coeffOk);

var thFull = formatTrueHealthSummary({
  BATT_TERM_COEFF_OK: "1",
  BATT_TERM_VBAT_UV: "3100000",
  BATT_TERM_SOH_OFFSET: "3",
  BATT_TERM_FCC_OFFSET: "210",
  BATT_RAW_SOH: "96.8",
  BATT_RAW_SOH_CAPPED: "0",
  BATT_RAW_FCC: "5860",
  BATT_DESIGN_CAP: "6100",
  BATT_QMAX_MAH: "5920",
  CELL1_MV: "4125",
  CELL2_MV: "4118",
  CELL_DIFF_MV: "7",
  BATT_FV_DEC_MV: "20",
  CSV_EST_FCC_MAH: "5890",
  CSV_EST_SAMPLES: "6",
  CSV_AVG_IR_MOHM: "42.5"
});
check("4A full coeffOk true", thFull.coeffOk && !thFull.capped);
checkEq("4A full rawSoh", thFull.rawSohText, "96.8 %（表显补偿 +3%）");
check("4A full rawFcc contains cap/pct/offset", thFull.rawFccText.indexOf("5860 mAh") >= 0 && thFull.rawFccText.indexOf("96.1%") >= 0 && thFull.rawFccText.indexOf("+210 mAh") >= 0);
checkEq("4A full qmax", thFull.qmaxText, "5920 mAh");
checkEq("4A full cells", thFull.cellsText, "4125 / 4118 mV（压差 7 mV）");
checkEq("4A full fvDec", thFull.fvDecText, "-20 mV（原厂循环老化扣压）");
checkEq("4A full csvTrend", thFull.csvTrendText, "5890 mAh（近 6 次） · 阻抗 42.5 mΩ");
check("4A full explain mentions 3100 mV", thFull.explainText.indexOf("3100 mV") >= 0);

var thCapped = formatTrueHealthSummary({
  BATT_TERM_COEFF_OK: "1",
  BATT_RAW_SOH: "97.1",
  BATT_RAW_SOH_CAPPED: "1",
  BATT_FV_DEC_MV: "0",
  CELL1_MV: "4200",
  CELL2_MV: "4192"
});
check("4A capped marks lower bound", thCapped.capped && thCapped.rawSohText.indexOf("表显封顶下界") >= 0);
check("4A zero fvDec text", thCapped.fvDecText.indexOf("0 mV") === 0);
check("4A auto computes cell diff when omitted", thCapped.cellsText.indexOf("压差 8 mV") >= 0);

var thZeroOff = formatTrueHealthSummary({
  BATT_TERM_COEFF_OK: "1",
  BATT_TERM_VBAT_UV: "2800000",
  BATT_TERM_SOH_OFFSET: "0",
  BATT_TERM_FCC_OFFSET: "0",
  BATT_RAW_SOH: "88.0",
  BATT_RAW_SOH_CAPPED: "0",
  BATT_RAW_FCC: "4844",
  BATT_DESIGN_CAP: "6100",
  BATT_FV_DEC_MV: "40"
});
check("4E zero-offset marks no offset and explains 2800 mV", thZeroOff.rawSohText.indexOf("当前无补偿偏移") >= 0 && thZeroOff.explainText.indexOf("2800 mV") >= 0 && thZeroOff.explainText.indexOf("低于设备树补偿起算档") >= 0);

// V3.3.0 / V3.5.0 / V3.5.1 / V3.5.2 / V3.6.0 元数据与更新日志对齐门禁
var modProp330 = readFileSync(join(rootDir, "module.prop"), "utf8");
var cargoToml330 = readFileSync(join(rootDir, "Cargo.toml"), "utf8");
var sysRs330 = readFileSync(join(rootDir, "src", "rust", "sys.rs"), "utf8");
var cl330 = readFileSync(join(rootDir, "changelog", "V3.3.0.md"), "utf8");
var cl350 = readFileSync(join(rootDir, "changelog", "V3.5.0.md"), "utf8");
var cl351 = readFileSync(join(rootDir, "changelog", "V3.5.1.md"), "utf8");
var cl352 = readFileSync(join(rootDir, "changelog", "V3.5.2.md"), "utf8");
var cl353 = readFileSync(join(rootDir, "changelog", "V3.5.3.md"), "utf8");
var fullCl330 = readFileSync(join(rootDir, "CHANGELOG.md"), "utf8");
check("module.prop version aligned (V3.5.3 / 30503) and zero parentheses in description",
  modProp330.indexOf("version=V3.5.3") >= 0 && modProp330.indexOf("versionCode=30503") >= 0 &&
  !/^description=.*[()（）]/m.test(modProp330));
check("Cargo.toml version aligned (3.5.3)",
  cargoToml330.indexOf('version = "3.5.3"') >= 0);
check("sys.rs MODULE_VERSION aligned (v3.5.3)",
  sysRs330.indexOf('pub const MODULE_VERSION: &str = "v3.5.3";') >= 0);
check("index.html asset cache query bumped to ?v=30503",
  htmlText.indexOf('href="style.css?v=30503"') >= 0 &&
  htmlText.indexOf('href="material.css?v=30503"') >= 0 &&
  htmlText.indexOf('src="app.js?v=30503"') >= 0);
check("V3.3.0 changelog exists and covers highlights", cl330.indexOf("V3.3.0（30300）") >= 0 && cl330.indexOf("V2.5.2（20502）") >= 0 && fullCl330.indexOf("## V3.3.0") >= 0);
check("V3.5.0 changelog exists and covers highlights", cl350.indexOf("V3.5.0（30500）") >= 0 && cl350.indexOf("V2.5.3（20503）") >= 0 && fullCl330.indexOf("## V3.5.0") >= 0);
check("V3.5.1 changelog exists (CN manager + EN/CN CHANGELOG)",
  cl351.indexOf("V3.5.1（30501）") >= 0 &&
  fullCl330.indexOf("## V3.5.1") >= 0);
check("V3.5.2 changelog exists (CN manager + EN/CN CHANGELOG)",
  cl352.indexOf("V3.5.2（30502）") >= 0 &&
  cl352.indexOf("V2.5.4（20504）") >= 0 &&
  fullCl330.indexOf("## V3.5.2") >= 0);
check("V3.5.3 changelog exists (CN manager + EN/CN CHANGELOG without extra ## truncation)",
  (function () {
    var i353 = fullCl330.indexOf("## V3.5.3");
    var i352 = fullCl330.indexOf("## V3.5.2");
    var sec353 = (i353 >= 0 && i352 > i353) ? fullCl330.slice(i353 + 9, i352) : "";
    return cl353.indexOf("V3.5.3（30503）") >= 0 &&
      cl353.indexOf("V2.5.5（20505）") >= 0 &&
      sec353.indexOf("### English") >= 0 &&
      sec353.indexOf("### 简体中文") >= 0 &&
      !/^##\s+/m.test(sec353);
  })());

check("4C VOTABLE_ALLOWLIST >= 15 nodes", VOTABLE_ALLOWLIST.length >= 15);
check("4C VOTABLE_ALLOWLIST covers *_NOT_ALLOW", ["VOOC_NOT_ALLOW", "PPS_NOT_ALLOW", "UFCS_NOT_ALLOW"].every(function (n) { return isVotableNodeName(n); }));
checkEq("4C formatVoterValue VOOC_NOT_ALLOW 1", formatVoterValue("VOOC_NOT_ALLOW", "1"), "1（禁用 / 拦截）");
checkEq("4C formatVoterValue VOOC_NOT_ALLOW 0", formatVoterValue("VOOC_NOT_ALLOW", "0"), "0（放行）");
checkEq("4C voterClientLabel SWITCH_TEMP_RANGE", voterClientLabel("SWITCH_TEMP_RANGE"), "温度区间切换禁快充");
checkEq("4E PROTO_MAP 2 DCP 5V", PROTO_MAP["2"], "DCP 5V");
checkEq("4E PROTO_MAP 3 USB CDP", PROTO_MAP["3"], "USB CDP");
checkEq("4E PROTO_MAP 4 ACA", PROTO_MAP["4"], "ACA");
checkEq("4E PROTO_MAP 5 Type-C", PROTO_MAP["5"], "Type-C");
checkEq("4E PROTO_MAP 6 PD", PROTO_MAP["6"], "PD");
checkEq("4E PROTO_MAP 7 PD DRP", PROTO_MAP["7"], "PD DRP");
checkEq("4E PROTO_MAP 9 PD SDP", PROTO_MAP["9"], "PD SDP");
checkEq("4E PROTO_MAP 10 Apple 5V", PROTO_MAP["10"], "Apple 5V");
checkEq("4E PROTO_MAP 11 QC 2.0", PROTO_MAP["11"], "QC 2.0");
checkEq("4E PROTO_MAP 12 QC 3.0", PROTO_MAP["12"], "QC 3.0");
checkEq("4E PROTO_MAP 13 VOOC", PROTO_MAP["13"], "VOOC");
check("4E PHASE_MAP unsupported/no_cap avoid 旁路", PHASE_MAP.unsupported.text === "原厂供电 (未接管)" && PHASE_MAP.unsupported.text.indexOf("旁路") < 0 && PHASE_MAP.no_cap.text === "功率未识别 (未接管)" && PHASE_MAP.no_cap.text.indexOf("旁路") < 0);
check("4E PHASE_MAP bypass/app_bypass retain 旁路", PHASE_MAP.bypass.text.indexOf("旁路") >= 0 && PHASE_MAP.app_bypass.text.indexOf("旁路") >= 0);
check("4C VOTABLE_QUICK_NODES all in allowlist", VOTABLE_QUICK_NODES.every(function (n) { return isVotableNodeName(n); }));
check("4C rejects path traversal and non-votable", !isVotableNodeName("../etc/passwd") && !isVotableNodeName("mmi_charging_enable") && !isVotableNodeName(""));
check("4C OPLUS_VOTER_DICT >= 30 entries", Object.keys(OPLUS_VOTER_DICT).length >= 30);
checkEq("4C voterClientLabel exact", voterClientLabel("BATT_TEMP_VOTER"), "电池温控保护");
checkEq("4C voterClientLabel DEBUG_FORCE_CLIENT", voterClientLabel("DEBUG_FORCE_CLIENT"), "强制覆盖（梦华萤律/调试强控）");
check("4C voterClientLabel fuzzy fallback", voterClientLabel("CUSTOM_THERM_VOTER").indexOf("温控") >= 0);
checkEq("4C voteTypeLabel Min", voteTypeLabel("Min"), "取最小值 (Min)");
checkEq("4C voteTypeLabel Bool", voteTypeLabel("Bool"), "布尔或 (Bool)");
checkEq("4C formatVoterValue curr", formatVoterValue("PPS_CURR", "2600"), "2600 mA");
checkEq("4C formatVoterValue volt", formatVoterValue("FV_MAX", "4560"), "4560 mV");
checkEq("4C formatVoterValue disable 1", formatVoterValue("CHG_DISABLE", "1"), "1（禁用 / 拦截）");
checkEq("4C resolveLimitNodeName PPS", resolveLimitNodeName({ CHARGE_TYPE: "8", LIMIT_CODE: "thermal" }), "PPS_CURR");
checkEq("4C resolveLimitNodeName UFCS", resolveLimitNodeName({ CHARGE_TYPE: "15", LIMIT_CODE: "bright_fcc" }), "UFCS_CURR");
checkEq("4C resolveLimitNodeName VOOC", resolveLimitNodeName({ CHARGE_TYPE: "14", LIMIT_CODE: "thermal" }), "VOOC_CURR");
checkEq("4C resolveLimitNodeName PD wired", resolveLimitNodeName({ CHARGE_TYPE: "6", LIMIT_CODE: "normal" }), "WIRED_FCC");
checkEq("4C resolveLimitNodeName suspend", resolveLimitNodeName({ CHARGE_TYPE: "15", LIMIT_CODE: "charge_limit" }), "CHG_DISABLE");

var parsedVoters = parseNodeVotersKv({
  NODE: "PPS_CURR",
  VOTE_TYPE: "Min",
  EFFECTIVE_VAL: "2600",
  EFFECTIVE_CLIENT: "BATT_TEMP_VOTER",
  FORCE_ACTIVE: "0",
  FORCE_VAL: "0",
  VOTER_COUNT: "3",
  VOTER_1_CLIENT: "ADAPTER_IMAX_VOTER",
  VOTER_1_VAL: "5000",
  VOTER_1_EN: "1",
  VOTER_2_CLIENT: "BATT_TEMP_VOTER",
  VOTER_2_VAL: "2600",
  VOTER_2_EN: "1",
  VOTER_3_CLIENT: "LED_ON_VOTER",
  VOTER_3_VAL: "3500",
  VOTER_3_EN: "1"
});
checkEq("4C parseNodeVotersKv count", parsedVoters.voters.length, 3);
check("4C winner sorted first", parsedVoters.voters[0].client === "BATT_TEMP_VOTER" && parsedVoters.voters[0].isWinner);
checkEq("4C second voter ascending Min", parsedVoters.voters[1].client, "LED_ON_VOTER");
var snapText = formatVotersSnapshot(parsedVoters);
check("4C snapshot includes winner star and node", snapText.indexOf("[MHT Votable Snapshot] PPS_CURR") === 0 && snapText.indexOf("* BATT_TEMP_VOTER=2600") >= 0);

var parsedForced = parseNodeVotersKv({
  NODE: "UFCS_CURR",
  VOTE_TYPE: "Min",
  EFFECTIVE_VAL: "8000",
  EFFECTIVE_CLIENT: "DEBUG_FORCE_CLIENT",
  FORCE_ACTIVE: "1",
  FORCE_VAL: "8000",
  VOTER_COUNT: "1",
  VOTER_1_CLIENT: "BATT_TEMP_VOTER",
  VOTER_1_VAL: "5000",
  VOTER_1_EN: "1"
});
check("4C force active clears normal winner badge", parsedForced.forceActive && !parsedForced.voters[0].isWinner);

["hsRawSoh", "hsRawFcc", "hsDesignCap", "hsQmax", "hsCellsMv", "hsFvDec", "hsCsvTrend", "hsExplain", "voterSheet", "voterQuickBar", "voterList", "voterRefreshBtn", "voterCopyBtn", "chargeLimitVotersBtn"].forEach(function (id) {
  check("4A/4C HTML id=" + id, htmlText.indexOf('id="' + id + '"') >= 0);
});
check("4C OVERLAY_SHEETS registers voterSheet", uiCoreText.indexOf('voterSheet: ".mx-sheet"') >= 0);
check("4C main.js binds voterSheet back and limit btn", mainJsText.indexOf("voterSheet: closeVoterSheet") >= 0 && mainJsText.indexOf('onEl("chargeLimitVotersBtn"') >= 0);
check("4C diag.js calls node_voters", diagText.indexOf('sh("node_voters "') >= 0 && diagText.indexOf('code === "unknown_cmd"') >= 0);
check("4C constants ERR_MAP has node_not_found", constText.indexOf("node_not_found") >= 0);
check("4A/4C style.css & material.css have voter styles", styleCss.indexOf(".voter-row.is-winner") >= 0 && materialCss.indexOf('html[data-ui-style="material"] .voter-row.is-winner') >= 0);

// 9) V3.3.0 阶段 4B：固定档 PD (9V) 有线提速纯函数、表单边界与 APK 通知相位回归
var pdOff = pdWiredBoostViewState({});
check("4B default off", pdOff.key === "off" && !pdOff.enabled && !pdOff.active);
checkEq("4B default protoLabel", pdOff.protoLabel, "PD (不接管)");
var pdMasterOff = pdWiredBoostViewState({ CFG_CHARGE_ENABLE: "0", CFG_PD_WIRED_BOOST_ENABLE: "1", PD_WIRED_BOOST_ACTIVE: "1" });
check("4B master off overrides active", pdMasterOff.key === "master_off" && !pdMasterOff.active);
var pdStandby = pdWiredBoostViewState({ CFG_PD_WIRED_BOOST_ENABLE: "1", PD_WIRED_BOOST_STATE: "standby" });
check("4B standby state", pdStandby.key === "standby" && pdStandby.enabled && !pdStandby.active && pdStandby.dirTag === "PD 已开");
var pdActive = pdWiredBoostViewState({ CFG_PD_WIRED_BOOST_ENABLE: "1", PD_WIRED_BOOST_ACTIVE: "1", PD_WIRED_BOOST_STATE: "active", PD_WIRED_EFF_ICL_MA: "2500", PD_WIRED_EFF_FCC_MA: "2400" });
check("4B active state", pdActive.key === "active" && pdActive.active && pdActive.protoLabel === "PD 9V 提速" && pdActive.hint.indexOf("2500 mA") >= 0 && pdActive.hint.indexOf("2400 mA") >= 0);
var pdLowVbus = pdWiredBoostViewState({ CFG_PD_WIRED_BOOST_ENABLE: "1", PD_WIRED_BOOST_STATE: "low_vbus" });
check("4B low_vbus warn", pdLowVbus.key === "low_vbus" && pdLowVbus.tone === "warn" && pdLowVbus.protoLabel.indexOf("5V") >= 0);
var pdHt = pdWiredBoostViewState({ CFG_PD_WIRED_BOOST_ENABLE: "1", PD_WIRED_BOOST_STATE: "high_temp" });
check("4B high_temp warn", pdHt.key === "high_temp" && pdHt.tone === "warn");
var pdReasons = buildReasonItems({ PD_WIRED_BOOST_ACTIVE: "1", PD_WIRED_EFF_ICL_MA: "2200", PD_WIRED_EFF_FCC_MA: "2200" });
check("4B buildReasonItems emits pd_boost pill", pdReasons.some(function (x) { return x.key === "pd_boost" && x.detail.indexOf("2200mA") >= 0; }));
check("4B buildReasonItems suppressed when CHARGE_ENABLE=0", !buildReasonItems({ CFG_CHARGE_ENABLE: "0", PD_WIRED_BOOST_ACTIVE: "1" }).some(function (x) { return x.key === "pd_boost"; }));
check("4B FORM_FIELDS PD_WIRED_ICL_MA default 2200", !!formMap.PD_WIRED_ICL_MA && formMap.PD_WIRED_ICL_MA[4] === 2200);
check("4B FORM_FIELDS PD_WIRED_FCC_MA default 2200", !!formMap.PD_WIRED_FCC_MA && formMap.PD_WIRED_FCC_MA[4] === 2200);
check("4B tuning FORM_LIMITS PD_WIRED", tuningText.indexOf("PD_WIRED_ICL_MA: { min: 1000, max: 3000 }") >= 0 && tuningText.indexOf("PD_WIRED_FCC_MA: { min: 1000, max: 4500 }") >= 0);
check("4B PHASE_MAP has pd_boost", !!PHASE_MAP.pd_boost && PHASE_MAP.pd_boost.cls === "ok");
check("4B ChargingNotifyService has pd_boost", shellStateJava.indexOf('"pd_boost"') >= 0);
["pdBoostCard", "pdBoostPill", "pdBoostSwitch", "pdBoostHint", "pdBoostFold", "pdBoostFields", "inPdWiredIcl", "inPdWiredFcc"].forEach(function (id) {
  check("4B HTML id=" + id, htmlText.indexOf('id="' + id + '"') >= 0);
});
check("4B style.css & material.css have sub-fold", styleCss.indexOf(".sub-fold-head") >= 0 && materialCss.indexOf('html[data-ui-style="material"] .sub-fold') >= 0);
check("4E charge-limit-bar uses 14px card radius in both themes", styleCss.indexOf(".hero-card > .charge-limit-bar {\n  margin: 0 0 10px;\n  padding: 7px 12px;\n  border-radius: 14px;") >= 0 && materialCss.indexOf('html[data-ui-style="material"] .hero-card > .charge-limit-bar {\n  border-radius: 14px;\n  padding: 7px 12px;') >= 0);
var strategyText4e = readFileSync(join(jsDir, "strategy.js"), "utf8");
check("4E strategyReasonBar nested inside hero-card and deduplicates pd_boost", htmlText.indexOf('<div class="reason-bar" id="strategyReasonBar"') >= 0 && ovText.indexOf("resolveHeroPrimaryReason") >= 0 && strategyText4e.indexOf('code === "pd_boost_active"') >= 0);
check("4E hero tele-item uses two-line column layout for wide fonts", styleCss.indexOf(".hero-card .tele-item {\n  background: var(--mx-surface-2);\n  border: 1px solid var(--mx-border);\n  border-radius: var(--radius-inner);\n  padding: 8px 11px;\n  flex-direction: column;") >= 0);
check("4E healthSheet drops redundant real-time, legacy FCC and advice rows", htmlText.indexOf('id="hsAdvice"') < 0 && htmlText.indexOf('id="hsRealFcc"') < 0 && htmlText.indexOf('id="hsNotify"') < 0 && htmlText.indexOf('id="hsSoc"') < 0);
check("4E voter dict covers CHAEGE_DISABLE/EIS/NON_STANDARD", voterClientLabel("CHAEGE_DISABLE_VOTER") === "内核充电禁用开关" && voterClientLabel("EIS_VOTER").indexOf("EIS") >= 0 && voterClientLabel("NON_STANDARD_VOTER").indexOf("非标") >= 0);

// 10) V3.3.0 阶段 4F-UI-SHELL 回归门禁（U01–U14 / B06–B12 / M01–M03 / A07）
var touchJsText = readFileSync(join(jsDir, "touch.js"), "utf8");
var shellJsText = readFileSync(join(jsDir, "shell.js"), "utf8");
var notifyJavaText = readFileSync(join(apkJavaDir, "ChargingNotifyService.java"), "utf8");
var updateBinText = readFileSync(join(rootDir, "META-INF", "com", "google", "android", "update-binary"), "utf8");
var releaseYmlText = readFileSync(join(rootDir, ".github", "workflows", "release.yml"), "utf8");
var confTplPath = existsSync(join(rootDir, "menghua_tempo.conf")) ? join(rootDir, "menghua_tempo.conf") : join(rootDir, "menghua_ace5pro.conf");
var confTplText = readFileSync(confTplPath, "utf8");

// U01 / U02 / U03
check("4F U01 touchRuleFgBtn passes explicit targetId", mainJsText.indexOf('openAppPicker("inTouchRulePkg")') >= 0 && touchJsText.indexOf('typeof targetId === "string" && targetId') >= 0);
check("4F U02 touch rule row separates main/del controls and del/clear check isCmdOk", touchJsText.indexOf("touch-rule-main") >= 0 && touchJsText.indexOf("data-rule-del") >= 0 && mainJsText.indexOf('formatCmdError(res, kv, "删除失败")') >= 0 && mainJsText.indexOf('formatCmdError(res, kv, "清空失败")') >= 0);
check("4F U03 touch-rules-add input uses active theme tokens", styleCss.indexOf("background: var(--surface, #fff)") < 0 && styleCss.indexOf("background: var(--mx-surface-2);") >= 0 && materialCss.indexOf("--m3-outline") < 0 && materialCss.indexOf("--m3-primary") < 0);

// U13 / U14
check("4F U13 hero reason-bar elevated above hero-bg-layer", styleCss.indexOf(".hero-card > .reason-bar {") >= 0 && styleCss.indexOf("html.has-hero-bg .hero-card .reason-pill") >= 0 && materialCss.indexOf('html[data-ui-style="material"].has-hero-bg .hero-card .reason-pill') >= 0);
check("4F U14 overview deduplicates pd_boost_active and action.sh maps full 0-15 protos", strategyText4e.indexOf('code === "pd_boost_active"') >= 0 && ovText.indexOf("resolveHeroPrimaryReason") >= 0 && actionSh.indexOf('6)  _proto_txt="PD"') >= 0 && actionSh.indexOf('2)  _proto_txt="DCP 5V"') >= 0 && actionSh.indexOf('13) _proto_txt="VOOC"') >= 0);

// U04 / U05 / U06
var p55MasterOff = pps55wViewState({ CFG_CHARGE_ENABLE: "0", DTBO_PPS_5A: "1", CFG_PPS_5A_ENABLE: "1", PPS_55W_KO_ACTIVE: "1", CHARGE_TYPE: "8", PPS_CAP_EFF: "5000" });
check("4F U04 pps55wViewState master_off never claims running", p55MasterOff.key === "master_off" && p55MasterOff.sub.indexOf("运行中") < 0);
check("4F U05 wizard reuses PRESET_FIELDS and presetById", diagText.indexOf("PRESET_FIELDS") >= 0 && diagText.indexOf("presetById(") >= 0 && diagText.indexOf('chargePreset: "daily"') >= 0);
check("4F U06 ibat sign copy aligned and livePush freezes offline buffer", htmlText.indexOf("负值表示充电流入电池") >= 0 && ovText.indexOf("state.liveWasOnline") >= 0);

// U07 选票抽屉总数/激活数分离 + 并列胜出 + 6 词典 + VOOC(13)
checkEq("4F U07 resolveLimitNodeName VOOC 13", resolveLimitNodeName({ CHARGE_TYPE: "13", LIMIT_CODE: "thermal" }), "VOOC_CURR");
["IBAT_OVER_VOTER", "BAD_SUBBOARD_VOTER", "SVOOC_CURR_OCP_VOTER", "VERITY_VOTER", "MAX_VOTER", "BASE_MAX_VOTER"].forEach(function (k) {
  check("4F U07 voter dict has " + k, !!OPLUS_VOTER_DICT[k]);
});
var parsedTied = parseNodeVotersKv({
  NODE: "WIRED_FCC",
  VOTE_TYPE: "Min",
  EFFECTIVE_VAL: "4400",
  EFFECTIVE_CLIENT: "",
  EFFECTIVE_TIED: "1",
  ACTIVE_VOTER_COUNT: "2",
  FORCE_ACTIVE: "0",
  VOTER_COUNT: "4",
  VOTER_1_CLIENT: "SPEC_VOTER",
  VOTER_1_VAL: "4400",
  VOTER_1_EN: "1",
  VOTER_2_CLIENT: "LED_ON_VOTER",
  VOTER_2_VAL: "4400",
  VOTER_2_EN: "1",
  VOTER_3_CLIENT: "EIS_VOTER",
  VOTER_3_VAL: "0",
  VOTER_3_EN: "0",
  VOTER_4_CLIENT: "FFC_VOTER",
  VOTER_4_VAL: "0",
  VOTER_4_EN: "0"
});
check("4F U07 tied voters counts and winners", parsedTied.totalCount === 4 && parsedTied.activeCount === 2 && parsedTied.isTied && parsedTied.winners.length === 2);
check("4F U07 tied snapshot lists winners_tied and active=2", formatVotersSnapshot(parsedTied).indexOf("active=2") >= 0 && formatVotersSnapshot(parsedTied).indexOf("winners_tied=SPEC_VOTER,LED_ON_VOTER") >= 0);
var parsedTiedAuto = parseNodeVotersKv({
  NODE: "WIRED_FCC",
  VOTE_TYPE: "Min",
  EFFECTIVE_VAL: "4400",
  EFFECTIVE_CLIENT: "",
  FORCE_ACTIVE: "0",
  VOTER_COUNT: "3",
  VOTER_1_CLIENT: "SPEC_VOTER",
  VOTER_1_VAL: "4400",
  VOTER_1_EN: "1",
  VOTER_2_CLIENT: "LED_ON_VOTER",
  VOTER_2_VAL: "4400",
  VOTER_2_EN: "1",
  VOTER_3_CLIENT: "EIS_VOTER",
  VOTER_3_VAL: "0",
  VOTER_3_EN: "0"
});
check("4F U07 auto-computes activeCount and tie without new backend keys", parsedTiedAuto.activeCount === 2 && parsedTiedAuto.isTied && parsedTiedAuto.winners.length === 2);

// B08 / B09 真健康度实际补偿差额、封顶区间/下界、零偏移原因
var thDelta = formatTrueHealthSummary({
  BATT_TERM_COEFF_OK: "1",
  BATT_TERM_VBAT_UV: "3200000",
  BATT_TERM_SOH_OFFSET: "9",
  BATT_TERM_FCC_OFFSET: "1000",
  BATT_FCC_ACTUAL_DELTA: "900",
  BATT_RAW_SOH: "90.0",
  BATT_RAW_FCC: "5000",
  BATT_DESIGN_CAP: "6100"
});
check("4F B08 distinguishes actual delta +900 from level coeff +1000", thDelta.rawFccText.indexOf("实际补偿 +900 mAh") >= 0 && thDelta.rawFccText.indexOf("档位系数 +1000 mAh") >= 0);
var thDeltaDerived = formatTrueHealthSummary({
  BATT_TERM_COEFF_OK: "1",
  BATT_TERM_FCC_OFFSET: "1000",
  HEALTH_FCC: "5900",
  BATT_RAW_SOH: "90.0",
  BATT_RAW_FCC: "5000"
});
check("4F B08 derives actual delta from HEALTH_FCC - BATT_RAW_FCC when key absent", thDeltaDerived.rawFccText.indexOf("实际补偿 +900 mAh") >= 0);
var thCapRange = formatTrueHealthSummary({
  BATT_TERM_COEFF_OK: "1",
  BATT_RAW_SOH: "94.3",
  BATT_RAW_SOH_CAPPED: "1",
  BATT_RAW_FCC: "5400",
  BATT_RAW_FCC_MIN: "5350",
  BATT_RAW_FCC_MAX: "5450"
});
check("4F B09 capped range displays min-max", thCapRange.rawFccText.indexOf("5350–5450 mAh") >= 0 && thCapRange.rawFccText.indexOf("表显封顶估算区间") >= 0);
var thCapEqual = formatTrueHealthSummary({
  BATT_TERM_COEFF_OK: "1",
  BATT_RAW_SOH: "94.3",
  BATT_RAW_SOH_CAPPED: "1",
  BATT_RAW_FCC: "5400",
  BATT_RAW_FCC_MIN: "5400",
  BATT_RAW_FCC_MAX: "5400"
});
check("4F B09 capped equal min/max displays lower bound", thCapEqual.rawFccText.indexOf("≥ 5400 mAh") >= 0 && thCapEqual.rawFccText.indexOf("表显封顶下界") >= 0);
var thZeroAtLevel = formatTrueHealthSummary({
  BATT_TERM_COEFF_OK: "1",
  BATT_TERM_VBAT_UV: "3000000",
  BATT_TERM_SOH_OFFSET: "0",
  BATT_TERM_FCC_OFFSET: "0",
  BATT_TERM_BELOW_MIN: "0",
  BATT_RAW_SOH: "95.0",
  BATT_RAW_FCC: "5600"
});
check("4F B09 below_min=0 explains zero-coeff level", thZeroAtLevel.explainText.indexOf("补偿系数为 0") >= 0);

// U08 / U09 / B06 ZRAM
checkEq("4F U09 zramSelftestState -1 unrun", zramSelftestState("-1", "-1"), "unrun");
checkEq("4F U09 zramSelftestState 0/0 ok", zramSelftestState("0", "0"), "ok");
checkEq("4F U09 zramSelftestState 1/0 bad", zramSelftestState("1", "0"), "bad");
check("4F U09 tuning checks NODEGRADE via ^(y|1)$", tuningText.indexOf("/^(y|1)$/i.test") >= 0 && htmlText.indexOf("忽略外部向 comp_algorithm 写入并回退到其他算法") >= 0);
check("4F U08 tuning and diag delegate set_conf outcome to summarizeWriteOutcome", tuningText.indexOf("summarizeWriteOutcome") >= 0 && diagText.indexOf("summarizeWriteOutcome") >= 0);
checkEq("4F B06 ZRAM_SIZE_MB min is 512", SHARE_FIELD_RULES.ZRAM_SIZE_MB.min, 512);
check("4F B06 sharecode rejects 256 and accepts 512", !validateShareValue("ZRAM_SIZE_MB", 256).ok && validateShareValue("ZRAM_SIZE_MB", 512).ok);
check("4F B06 HTML and main.js enforce 512 min", htmlText.indexOf('min="512" max="32768"') >= 0 && mainJsText.indexOf("mb < 512 || mb > 32768") >= 0);

// B11 / B12 / ERR_MAP
check("4F B11 distinguishes failsafe latch vs breaker in PHASE_MAP, overview and APK", PHASE_MAP.failsafe.text === "过压锁存停充" && PHASE_MAP.failsafe_latched.text === "过压熔断退回" && ovText.indexOf('fsMode === "breaker"') >= 0 && shellStateJava.indexOf('"过压熔断退回"') >= 0);
check("4F B12 TFG unsampled and KO_ABI readback", ovText.indexOf("parseTfgState") >= 0 && ovText.indexOf("未采样") >= 0 && ovText.indexOf("d.KO_ABI") >= 0);
check("4F ERR_MAP covers sync_failed/restore_failed/apply_failed", constText.indexOf("sync_failed:") >= 0 && constText.indexOf("restore_failed:") >= 0 && constText.indexOf("apply_failed:") >= 0);

// U10 / U11 / U12
var switchMatches = htmlText.match(/<button[^>]*role="switch"[^>]*>/g) || [];
check("4F U10 all role=switch buttons have aria-label", switchMatches.length >= 25 && switchMatches.every(function (tag) { return tag.indexOf("aria-label=") >= 0 || tag.indexOf("aria-labelledby=") >= 0; }));
check("4F U10 inactive tab panels start aria-hidden and initTabs runs", htmlText.indexOf('id="tab-charging" aria-hidden="true" inert') >= 0 && mainJsText.indexOf("initTabs();") >= 0);
check("4F U11 voters btn keydown stops propagation & Escape/back cover crop/ruleEdit/appPicker", mainJsText.indexOf('onEl("chargeLimitVotersBtn", "keydown"') >= 0 && mainJsText.indexOf('if ($("cropModal") && !$("cropModal").hidden)') >= 0 && uiCoreText.indexOf('["cropModal", "cropModal"]') >= 0 && uiCoreText.indexOf('["ruleEditSheet", "ruleEdit"]') >= 0 && uiCoreText.indexOf('["appPickerSheet", "appPicker"]') >= 0);
check("4F U12 save-bar toggles html.has-save-bar bottom padding", tuningText.indexOf('"has-save-bar"') >= 0 && styleCss.indexOf("html.has-save-bar .tab-panel") >= 0);

// M03 / A07 / M02 / M01
check("4F M03 MainActivity onResume syncs shell and zero lambda/method-ref", mainJava.indexOf("__menghuaShellSync") >= 0 && shellJsText.indexOf("window.__menghuaShellSync") >= 0 && mainJava.indexOf("->") < 0 && mainJava.indexOf("::") < 0 && notifyJavaText.indexOf("->") < 0 && notifyJavaText.indexOf("::") < 0);
check("4F A07 update-binary never falls back to inplace /data/adb/modules/$_modid", updateBinText.indexOf('MODPATH="/data/adb/modules/$_modid"') < 0 && updateBinText.indexOf('MODPATH="/data/adb/modules_update/$_modid"') >= 0);
check("4F A07 customize.sh adds PD_WIRED_* keys, cleans .wait.pid/.dt_term_coeff_cache, guards migration", custSh.indexOf("PD_WIRED_BOOST_ENABLE=") >= 0 && custSh.indexOf("PD_WIRED_ICL_MA=") >= 0 && custSh.indexOf("PD_WIRED_FCC_MA=") >= 0 && custSh.indexOf(".wait.pid") >= 0 && custSh.indexOf(".dt_term_coeff_cache") >= 0 && custSh.indexOf("_mig_ok=1") >= 0);
check("4F M02 release.yml runs selftest.mjs", releaseYmlText.indexOf("bun webroot-src/js/selftest.mjs") >= 0);
check("4F M01 conf comment aligns DCP(2)", confTplText.indexOf("SDP(1)/DCP(2)/CDP(3)/ACA(4)") >= 0);
check("4F B07 lz4kdsBlockReasonText covers ksud_refresh_failed and metadata_remove_failed", lz4kdsBlockReasonText("ksud_refresh_failed").indexOf("initrc") >= 0 && lz4kdsBlockReasonText("metadata_remove_failed").indexOf("metadata") >= 0);

// 11) V3.3.0 阶段 4G-UI-SHELL 封版前复测清零与终审加固回归门禁
// R01 / U04：55W PPS 动态受限不谎报运行中，subpages 支持 master_off / limited
var p55Limited = pps55wViewState({
  CFG_CHARGE_ENABLE: "1",
  WIRED_ONLINE: "1",
  DTBO_PPS_5A: "1",
  CFG_PPS_5A_ENABLE: "1",
  CHARGE_TYPE: "8",
  PPS_CAP_EFF: "5000",
  DYN_CAP: "3000",
  PPS_55W_KO_ACTIVE: "0"
});
check("4G U04 R01 pps55wViewState limited when DYN_CAP < 4000", p55Limited.key === "limited" && p55Limited.tone === "warn" && p55Limited.sub.indexOf("3000 mA") >= 0);
var p55FullDyn = pps55wViewState({
  CFG_CHARGE_ENABLE: "1",
  WIRED_ONLINE: "1",
  DTBO_PPS_5A: "1",
  CFG_PPS_5A_ENABLE: "1",
  CHARGE_TYPE: "8",
  PPS_CAP_EFF: "5000",
  DYN_CAP: "5000",
  PPS_55W_KO_ACTIVE: "0"
});
checkEq("4G U04 pps55wViewState active when DYN_CAP >= 4000", p55FullDyn.key, "active");
var p55NoDynNoKo = pps55wViewState({
  CFG_CHARGE_ENABLE: "1",
  WIRED_ONLINE: "1",
  DTBO_PPS_5A: "1",
  CFG_PPS_5A_ENABLE: "1",
  CHARGE_TYPE: "8",
  PPS_CAP_EFF: "5000",
  PPS_55W_KO_ACTIVE: "0"
});
check("4G U04 pps55wViewState does not claim active without runtime cap or ko active", p55NoDynNoKo.key !== "active");
var spText4g = readFileSync(join(jsDir, "subpages.js"), "utf8");
check("4G U04 subpages handles master_off and limited", spText4g.indexOf('p55.key === "master_off"') >= 0 && spText4g.indexOf('p55.key === "limited"') >= 0);

// R02 / B08 / B09 / B01：封顶区间补偿推算 + 默认 3100mV 估算标注 + 解容实读
var thR02 = formatTrueHealthSummary({
  BATT_TERM_COEFF_OK: "1",
  BATT_RAW_SOH: "96.0",
  BATT_RAW_SOH_CAPPED: "1",
  BATT_TERM_SOH_OFFSET: "5",
  BATT_TERM_FCC_OFFSET: "200",
  BATT_FCC_ACTUAL_DELTA: "200",
  BATT_FCC: "6000",
  BATT_RAW_FCC: "5800",
  BATT_RAW_FCC_MIN: "5800",
  BATT_RAW_FCC_MAX: "5808",
  BATT_DESIGN_CAP: "6100"
});
check("4G B08 R02 capped range outputs 192-200 mAh delta and never single +200 mAh",
  thR02.rawFccText.indexOf("5800–5808 mAh") >= 0 &&
  thR02.rawFccText.indexOf("+192–200 mAh") >= 0 &&
  thR02.rawFccText.indexOf("实际补偿 +200 mAh") < 0 &&
  thR02.rawFccText.indexOf("95.1–95.2%") >= 0);
var thDefaultSrc = formatTrueHealthSummary({
  BATT_TERM_COEFF_OK: "1",
  BATT_TERM_VBAT_UV: "3100000",
  BATT_TERM_VBAT_SRC: "default_3100",
  BATT_TERM_SOH_OFFSET: "3",
  BATT_TERM_FCC_OFFSET: "210",
  BATT_RAW_SOH: "96.8",
  BATT_RAW_FCC: "5860"
});
check("4G B09 default_3100 src explains estimated fallback", thDefaultSrc.explainText.indexOf("按默认 3100 mV") >= 0 && thDefaultSrc.explainText.indexOf("未读到实时选票") >= 0);
check("4G B01 ERR_MAP has sync_rollback_failed, invalid_zram_size, read_failed",
  constText.indexOf("sync_rollback_failed:") >= 0 &&
  constText.indexOf("invalid_zram_size:") >= 0 &&
  constText.indexOf("read_failed:") >= 0);
check("4G B01 fillHealthSheet reads EFF_SHUTDOWN_VOLTAGE_SRC and EFF_GAUGE_TERM_VOLTAGE_SRC",
  ovText.indexOf("EFF_SHUTDOWN_VOLTAGE_SRC") >= 0 && ovText.indexOf("EFF_GAUGE_TERM_VOLTAGE_SRC") >= 0);

// R03 / U09：自测错误优先 + 分项文案
checkEq("4G U09 R03 zramSelftestState -22/-1 is bad", zramSelftestState("-22", "-1"), "bad");
checkEq("4G U09 zramSelftestState -1/-5 is bad", zramSelftestState("-1", "-5"), "bad");
checkEq("4G U09 zramSelftestState 0/-1 is unrun", zramSelftestState("0", "-1"), "unrun");
checkEq("4G U09 zramSelftestItemState checks", zramSelftestItemState("-1") + "/" + zramSelftestItemState("0") + "/" + zramSelftestItemState("-22"), "unrun/ok/bad");
check("4G U09 tuning renders codec/io split descriptions", tuningText.indexOf("编解码") >= 0 && tuningText.indexOf("I/O ") >= 0);

// R04 / U05 + U08 / M04：向导无硬塞字段 + 统一回执解释器
check("4G U05 R04 wizBuildPairs only adds PPS_55W_KO_ENABLE on explicit opt-in",
  diagText.indexOf('v.pps55wKoOptIn === true') >= 0 && diagText.indexOf('preset.id === "daily" || preset.id === "turbo"') < 0);
var outRc6 = summarizeSetConfOutcome({ ZRAM_CHANGED: "1", ZRAM_APPLY_RC: "6" }, {}, { successMsg: "首次设置已应用" });
check("4G U08 summarizeSetConfOutcome flags rc=6 partial failure", outRc6.hasPartialFail && outRc6.message.indexOf("失败") >= 0 && outRc6.message.indexOf("rc=6") >= 0);
var outSubFail = summarizeSetConfOutcome({ TOUCH_APPLY_OK: "0", LOW_BATT_SYNC_OK: "0" }, {}, {});
check("4G M04 summarizeSetConfOutcome flags subsystem partial failures", outSubFail.hasPartialFail && outSubFail.message.indexOf("触控") >= 0 && outSubFail.message.indexOf("防超级省电") >= 0);
var outSddc = summarizeSetConfOutcome({ ZRAM_CHANGED: "1", ZRAM_APPLY_RC: "7", ZRAM_LZ4KDS_DEFER_SOURCE: "sddc" }, {}, {});
check("4G B05 summarizeSetConfOutcome handles sddc defer", !outSddc.hasPartialFail && outSddc.message.indexOf("SDDC") >= 0);

// B03 / B05 / B11 / B12 / M04 / N21
check("4G B12 KO_ABI unknown fallback without hardcoded 10", ovText.indexOf('"ko_abi=未知"') >= 0 && ovText.indexOf('KO_TARGET_ABI') >= 0);
check("4G B12 TFG_FRESH stale and TFG_DERATING checks", ovText.indexOf("TFG_FRESH") >= 0 && ovText.indexOf("TFG_DERATING") >= 0 && ovText.indexOf("样本陈旧 >15s") >= 0);
check("4G B05 SDDC defer rendering", ovText.indexOf("SDDC 已激活 · 已让渡") >= 0 && spText4g.indexOf("SDDC 已激活 · 已让渡") >= 0);
check("4G B03 WATCHDOG_COOLDOWN_REMAIN_SEC", ovText.indexOf("WATCHDOG_COOLDOWN_REMAIN_SEC") >= 0);
check("4G B11 FAILSAFE breaker in runModeState without CHG_DISABLE=1", ovText.indexOf('"FAILSAFE 熔断交还"') >= 0 && spText4g.indexOf('"过压熔断交还"') >= 0);
check("4G M04 TOUCH_RESTORE_FAILED pill", ovText.indexOf("TOUCH_RESTORE_FAILED") >= 0 && ovText.indexOf("恢复 120Hz 失败") >= 0);
check("4G N21 ZRAM_SIZE_OUT_OF_RANGE_MB notice", ovText.indexOf("ZRAM_SIZE_OUT_OF_RANGE_MB") >= 0);

// U06：净放电三端方向一致 + 10 分钟时间戳裁切
check("4G U06 overview livePush signed discharge & 10-min cutoff",
  ovText.indexOf("10 * 60 * 1000") >= 0 && ovText.indexOf("W（净放电）") >= 0 && ovText.indexOf("discharging") >= 0);
check("4G U06 ChargingNotifyService net discharge sign",
  notifyJavaText.indexOf('kv.get("IBAT_MA")') >= 0 &&
  (notifyJavaText.indexOf("净放电 -%.1f W") >= 0 || notifyJavaText.indexOf("已接电，仍在放电") >= 0));

// U10 / U11：焦点栈管理器 + 返回键优先级 + 防 layerBackPending 卡死
check("4G U10 ui-core exports pushModalFocus and popModalFocus with inert and Tab trap",
  uiCoreText.indexOf("export function pushModalFocus") >= 0 &&
  uiCoreText.indexOf("export function popModalFocus") >= 0 &&
  uiCoreText.indexOf("lockBackgroundRoots") >= 0 &&
  uiCoreText.indexOf('e.key !== "Tab"') >= 0);
check("4G U11 ui-core layerBack timeout guard and modalConfirm immediate close",
  uiCoreText.indexOf("layerBackPendingTimer") >= 0 &&
  uiCoreText.indexOf('state.tab !== "overview"') >= 0 &&
  mainJsText.indexOf("closeModal({ immediate: true })") >= 0);
check("4G U11 MainActivity prioritizes __menghuaHandleBack and checks confirm modal before csv modal",
  mainJava.indexOf("window.__menghuaHandleBack()") > 0 &&
  mainJava.indexOf("window.__menghuaHandleBack()") < mainJava.indexOf(".csv-modal-backdrop") &&
  mainJava.indexOf(".modal-backdrop:not(.csv-modal-backdrop):not([hidden])") < mainJava.indexOf(".csv-modal-backdrop:not([hidden])"));

// U12 / N33：双主题保存栏留白、长属性折行、MIUIX 亮色正常绿色限流条高对比
check("4G U12 shared --panel-bottom-pad and material.css has-save-bar",
  styleCss.indexOf("--panel-bottom-pad:") >= 0 &&
  styleCss.indexOf("overflow-wrap: anywhere") >= 0 &&
  materialCss.indexOf("var(--panel-bottom-pad)") >= 0 &&
  materialCss.indexOf('html[data-ui-style="material"].has-save-bar .tab-panel') >= 0);
check("4G N33 light mode ok charge-limit-bar uses #126f47 contrast text",
  styleCss.indexOf("--mx-green-text: #126f47;") >= 0 &&
  styleCss.indexOf("color: var(--mx-green-text);") >= 0);

// A07：update-binary 原地先备份（纯 POSIX 无 local）+ customize.sh 跨 ID cmp -s 保留与缓存清理
check("4G A07 update-binary inplace backup without bash/local",
  updateBinText.indexOf("MHT_INPLACE_BAK") >= 0 &&
  updateBinText.indexOf("abort \"原地安装备份旧配置/数据失败，已中止覆盖\"") >= 0 &&
  !/^\s*local\s+/m.test(updateBinText));
check("4G A07 customize.sh cmp -s migrated preservation and .zram_managed/.csv_rows.cache cleanup",
  custSh.indexOf("_mh_migrate_file_safe") >= 0 &&
  custSh.indexOf("cmp -s") >= 0 &&
  custSh.indexOf(".migrated_") >= 0 &&
  custSh.indexOf(".zram_managed") >= 0 &&
  custSh.indexOf(".csv_rows.cache") >= 0 &&
  custSh.indexOf("MHT_INPLACE_BAK") >= 0);

// 12) V3.4.0 Wave 1 (W1-WEBUI-5A)：可扩展注册表、F11 字号缩放、2A 萤律青、三态回执与三张 320px×130% 样板页回归
// 12.1) registry.js 声明式 Schema 完整性与零占高预留插槽
checkEq("5A PAGE_REGISTRY covers 21 subpages including battery_detail", PAGE_REGISTRY.length, 21);
var regPageIds = PAGE_REGISTRY.map(function (p) { return p.id; });
check("5A PAGE_REGISTRY has unique ids", new Set(regPageIds).size === PAGE_REGISTRY.length);
check("5A PAGE_REGISTRY activates overview:battery_detail (20th subpage)", !!getPageMeta("overview:battery_detail") && getPageMeta("overview:battery_detail").ready === true);
check("5A PAGE_REGISTRY covers all 21 active SUBPAGE_KEYS", SUBPAGE_KEYS.every(function (k) { var m = getPageMeta(k); return !!m && m.ready === true; }));
check("5A GROUP_SLOTS defines performance/sysbatt/daily/charging slots", GROUP_SLOTS.length >= 10);
check("5A SETTING_REGISTRY non-empty with valid timing/density", SETTING_REGISTRY.length >= 25 && SETTING_REGISTRY.every(function (s) {
  return s.id && s.confKey && s.title && s.techName && Array.isArray(s.keywords) && s.keywords.length > 0 &&
    ["instant", "replug", "reboot"].indexOf(s.applyTiming) >= 0 &&
    ["both", "expert"].indexOf(s.density) >= 0;
}));
["WIRED_ICL", "WIRED_FCC", "BATT_FCC", "THERMAL_TARGET", "Votable", "ZRAM", "Hook", "FAILSAFE", "FV_DEC", "Qmax"].forEach(function (term) {
  check("5A PLAIN_TERM_MAP covers " + term, !!PLAIN_TERM_MAP[term] && !!PLAIN_TERM_MAP[term].plain);
});
check("5A searchRegistry finds ICL and 144Hz", searchRegistry("ICL").some(function (x) { return x.confKey === "PD_WIRED_ICL_MA"; }) && searchRegistry("144").some(function (x) { return x.pageId === "features:display_oc"; }));
checkEq("5A FUTURE_SLOTS defines 5 reserved slots", FUTURE_SLOTS.length, 5);
FUTURE_SLOTS.forEach(function (slot) {
  check("5A index.html mounts zero-height data-slot=" + slot, htmlText.indexOf('data-slot="' + slot + '"') >= 0);
});
check("5A style.css hides empty/hidden data-slot at 0px", styleCss.indexOf("[data-slot]:empty") >= 0 && styleCss.indexOf("height: 0 !important;") >= 0);

// 12.2) 跨窗新名片与桥接接口契约
checkEq("5A DEFAULT_MODULE_DIR switched to menghua_tempo", DEFAULT_MODULE_DIR, "/data/adb/modules/menghua_tempo");
check("5A UPDATE_URLS points to Menghua-ovo/menghua-tempo", UPDATE_URLS.every(function (u) { return u.indexOf("Menghua-ovo/menghua-tempo") >= 0; }));
check("5A CSV_NAME_RE supports menghua_tempo/menghua_ace5pro/cvchg prefixes",
  CSV_NAME_RE.test("menghua_tempo-run-1700000000.csv") &&
  CSV_NAME_RE.test("menghua_tempo-run-1700000000.csv.gz") &&
  CSV_NAME_RE.test("menghua_ace5pro-run-1700000000.csv") &&
  CSV_NAME_RE.test("cvchg-run-1700000000.csv.gz"));
check("5A constants covers ko_not_available multi-KMI hook fail reason", !!HOOK_FAIL_SHORT.ko_not_available && HOOK_FAIL_TEXT.ko_not_available.indexOf("GKI 6.6 / 6.12") >= 0);
var bridgeText5a = readFileSync(join(jsDir, "bridge.js"), "utf8");
check("5A bridge.js uses menghua_tempo_webui.sh and tempo callback",
  bridgeText5a.indexOf("menghua_tempo_webui.sh") >= 0 &&
  bridgeText5a.indexOf("__menghua_tempo_cb_") >= 0 &&
  bridgeText5a.indexOf("readModuleUiPrefs") >= 0 &&
  bridgeText5a.indexOf("writeModuleUiPrefs") >= 0 &&
  bridgeText5a.indexOf("hostFontScale") >= 0 &&
  bridgeText5a.indexOf("liveNotifyMode") >= 0 &&
  bridgeText5a.indexOf("setShellLiveNotifyMode") >= 0);
check("5A index.html displays 梦华萤律 / Menghua Tempo / 萤律充电",
  htmlText.indexOf("<title>梦华萤律（Menghua Tempo）</title>") >= 0 &&
  htmlText.indexOf("<h1>梦华萤律</h1>") >= 0 &&
  htmlText.indexOf("萤律充电") >= 0 &&
  htmlText.indexOf("原「梦华 Ace 5 Pro 工具箱」") >= 0 &&
  htmlText.indexOf("未连接充电器时实时通知暂不显示") >= 0);

// 12.3) F11 四档字号缩放与防二次放大
checkEq("5A F11 fixed 100%", computeEffectiveFontScale("100", 1.3), 1.0);
checkEq("5A F11 fixed 115%", computeEffectiveFontScale("115", 1.0), 1.15);
checkEq("5A F11 fixed 130%", computeEffectiveFontScale("130", 1.0), 1.3);
checkEq("5A F11 system follows hostFontScale", computeEffectiveFontScale("system", 1.2), 1.2);
checkEq("5A F11 system clamps high hostFontScale to 1.35", computeEffectiveFontScale("system", 1.8), 1.35);
checkEq("5A F11 system clamps low hostFontScale to 0.85", computeEffectiveFontScale("system", 0.5), 0.85);
check("5A ui-core listens __onHostFontScaleChange and syncs ui_prefs",
  uiCoreText.indexOf("__onHostFontScaleChange") >= 0 &&
  uiCoreText.indexOf("syncUiPrefsFromModule") >= 0 &&
  uiCoreText.indexOf("syncBottomSafePad") >= 0);

// 12.4) 7.1 三态保存回执 summarizeWriteOutcome
var woApplied = summarizeWriteOutcome({ APPLY_STAGE: "saved_and_applied" }, {}, {});
check("5A writeOutcome saved_and_applied", woApplied.stage === "saved_and_applied" && !woApplied.hasPartialFail);
var woReboot = summarizeWriteOutcome({ APPLY_STAGE: "saved_pending_reboot", NEED_REBOOT: "1" }, {}, {});
check("5A writeOutcome saved_pending_reboot", woReboot.stage === "saved_pending_reboot" && woReboot.needReboot && woReboot.message.indexOf("重启") >= 0);
var woReplug = summarizeWriteOutcome({ APPLY_STAGE: "saved_pending_replug", NEED_REPLUG: "1" }, {}, {});
check("5A writeOutcome saved_pending_replug", woReplug.stage === "saved_pending_replug" && woReplug.needReplug && woReplug.message.indexOf("拔插") >= 0);
var woRbOk = summarizeWriteOutcome({ APPLY_STAGE: "saved_apply_failed", ROLLED_BACK: "1" }, {}, {});
check("5A writeOutcome saved_apply_failed rolled back", woRbOk.hasPartialFail && woRbOk.message.indexOf("已恢复原配置") >= 0);
var woRbUnk = summarizeWriteOutcome({ APPLY_STAGE: "saved_apply_failed", ROLLED_BACK: "unknown" }, {}, {});
check("5A writeOutcome saved_apply_failed unknown rollback", woRbUnk.hasPartialFail && woRbUnk.message.indexOf("恢复结果待确认") >= 0);
var woWf = summarizeWriteOutcome({ APPLY_STAGE: "write_failed", DETAIL: "disk_full" }, {}, {});
check("5A writeOutcome write_failed keeps draft msg", woWf.stage === "write_failed" && woWf.hasPartialFail && woWf.message.indexOf("修改仍保留") >= 0);

// 12.5) 2A 萤律青定调版（默认开启 + B亮色流萤晴空翡翠金 / A暗色琉璃宝蓝蝶翼 + 方案三双矢量徽标）与七类语义色令牌
checkEq("5A 2A TEMPO_MINT light/dark constants", TEMPO_MINT_LIGHT + "/" + TEMPO_MINT_DARK, "#0ea8a6/#4ae6ff");
check("5A THEME_PRESETS includes tempo_mint first as default", THEME_PRESETS[0] && THEME_PRESETS[0].id === "tempo_mint" && THEME_PRESETS[0].accentLight === "#0ea8a6" && THEME_PRESETS[0].accentDark === "#4ae6ff");
check("5A style.css & material.css define tempo_mint and semantic tokens",
  styleCss.indexOf('data-theme-preset="tempo_mint"') >= 0 &&
  styleCss.indexOf("--mx-green-text: #126f47;") >= 0 &&
  styleCss.indexOf("--mx-ok-text: #13734b;") >= 0 &&
  styleCss.indexOf("--mx-warn-text: #925600;") >= 0 &&
  styleCss.indexOf("--mx-danger-text: #b62d36;") >= 0 &&
  styleCss.indexOf("--save-bar-h") >= 0 &&
  styleCss.indexOf("--kb-inset") >= 0 &&
  styleCss.indexOf("url(#tempoRingGrad)") >= 0 &&
  materialCss.indexOf('data-theme-preset="tempo_mint"') >= 0 &&
  materialCss.indexOf("--md-primary: #0ea8a6;") >= 0 &&
  materialCss.indexOf("--md-on-primary: #061830;") >= 0);
var titleWrapMatch = htmlText.match(/<div class="title-wrap">[\s\S]*?<\/div>/);
var aboutBrandMatch = htmlText.match(/<div class="about-brand">[\s\S]*?<div class="about-update"/);
check("5A index.html removes topbar sub-mono-wing, embeds about-brand sub-mono-wing, brand-app-logo, hero-wing-emblem and default tempo_mint",
  htmlText.indexOf('data-theme-preset="tempo_mint"') >= 0 &&
  htmlText.indexOf('class="brand-app-logo"') >= 0 &&
  !!titleWrapMatch &&
  titleWrapMatch[0].indexOf("sub-mono-wing") < 0 &&
  titleWrapMatch[0].indexOf("<span>Menghua Tempo</span>") >= 0 &&
  !!aboutBrandMatch &&
  aboutBrandMatch[0].indexOf('class="sub-mono-wing"') >= 0 &&
  htmlText.indexOf('class="hero-wing-emblem"') >= 0 &&
  htmlText.indexOf('id="tempoRingGrad"') >= 0);
check("5A style.css has wallpaper badge backdrop and prefers-reduced-motion",
  styleCss.indexOf("html.has-wallpaper #ovSvcPill") >= 0 &&
  styleCss.indexOf("prefers-reduced-motion: reduce") >= 0);

// 12.6) 三张先行样板页：状态首页、夜间慢充、触控规则
var heroPd = resolveHeroPrimaryReason({
  WIRED_ONLINE: "1",
  CFG_CHARGE_ENABLE: "1",
  LIMIT_CODE: "pd_boost_active",
  LIMIT_TEXT: "固定档 PD 9V 提速生效中",
  LIMIT_LEVEL: "ok",
  PD_WIRED_BOOST_ACTIVE: "1",
  PD_WIRED_EFF_ICL_MA: "2200",
  PD_WIRED_EFF_FCC_MA: "2200"
});
check("5A hero primary reason merges PD boost cleanly", heroPd.visible && heroPd.text.indexOf("PD") >= 0 && heroPd.showVotersBtn);
var heroProt = resolveHeroPrimaryReason({
  WIRED_ONLINE: "1",
  LIMIT_CODE: "high_temp",
  LIMIT_TEXT: "高温退回原厂",
  LIMIT_LEVEL: "danger",
  NIGHT_MODE_ACTIVE: "1"
});
check("5A hero primary reason prioritizes protection over active policy", heroProt.visible && heroProt.level === "danger" && heroProt.tag === "保护");
check("5A index.html hides svoocChip by default and overview toggles hidden",
  htmlText.indexOf('id="svoocChip" role="button" tabindex="0" hidden') >= 0 &&
  ovText.indexOf("scEl.hidden = !svoocActive;") >= 0);

var nightOff = formatNightWindowSummary({ CFG_NIGHT_MODE_ENABLE: "0", CFG_NIGHT_START_HM: "23:00", CFG_NIGHT_END_HM: "07:00" });
check("5A night summary off state marks 次日", nightOff.state === "off" && nightOff.windowText.indexOf("次日 07:00") >= 0);
var nightSched = formatNightWindowSummary({ CFG_NIGHT_MODE_ENABLE: "1", NIGHT_MODE_ACTIVE: "0", CFG_NIGHT_START_HM: "23:00", CFG_NIGHT_END_HM: "07:00" });
check("5A night summary scheduled distinguishes not-yet-active", nightSched.state === "scheduled" && nightSched.hint.indexOf("尚未到时") >= 0 && nightSched.hint.indexOf("23:00") >= 0);
var nightAct = formatNightWindowSummary({ CFG_NIGHT_MODE_ENABLE: "1", NIGHT_MODE_ACTIVE: "1", CFG_NIGHT_START_HM: "23:00", CFG_NIGHT_END_HM: "07:00", NIGHT_EFF_THERMAL_TARGET: "380", NIGHT_EFF_CAP_MAX: "0" });
check("5A night summary active renders plain no-cap wording", nightAct.state === "active" && nightAct.hint.indexOf("执行中") >= 0 && nightAct.hint.indexOf("不额外限流") >= 0);

var touchText5a = readFileSync(join(jsDir, "touch.js"), "utf8");
check("5A touch rule separates main edit button and delete button + inline retry",
  touchText5a.indexOf("touch-rule-main") >= 0 &&
  touchText5a.indexOf("data-rule-del-retry") >= 0 &&
  touchText5a.indexOf("删除失败，规则仍保留") >= 0 &&
  styleCss.indexOf("var(--surface-2") < 0);

// 12.7) V3.4.0 5C.5：KMI 门禁 ko_not_available 分流 + 关闭充电总开关时主页充电/KO 告警 100% 免打扰
check("5C.5 HOOK_FAIL_TEXT uses menghua_tempo.log without legacy menghua_ace5pro.log",
  HOOK_FAIL_TEXT.kprobe_register_failed.indexOf("logs/menghua_tempo.log") >= 0 &&
  HOOK_FAIL_TEXT.unknown.indexOf("logs/menghua_tempo.log") >= 0 &&
  HOOK_FAIL_TEXT.kprobe_register_failed.indexOf("menghua_ace5pro.log") < 0 &&
  HOOK_FAIL_TEXT.unknown.indexOf("menghua_ace5pro.log") < 0);
var rnIdx = ovText.indexOf("function renderNotices(d)");
var rnEnd = ovText.indexOf("function livePush(d)", rnIdx);
var rnBody = rnIdx >= 0 && rnEnd > rnIdx ? ovText.slice(rnIdx, rnEnd) : "";
check("5C.5 renderNotices defines chargeOn = d.CFG_CHARGE_ENABLE !== \"0\"",
  rnBody.indexOf('var chargeOn = d.CFG_CHARGE_ENABLE !== "0";') >= 0);
var chargeMuteBlockIdx = rnBody.indexOf("if (chargeOn) {\n    var hookReason");
var touchIndepIdx = rnBody.indexOf('if (d.CFG_TOUCH_ENABLE === "1"');
check("5C.5 renderNotices gates hookReason/KMI/tfg/shell_inject/bypass_buck/isHt/isBypass inside chargeOn block before independent subsystems",
  chargeMuteBlockIdx > 0 &&
  touchIndepIdx > chargeMuteBlockIdx &&
  rnBody.slice(chargeMuteBlockIdx, touchIndepIdx).indexOf("hookFailReasonText(hookReason)") >= 0 &&
  rnBody.slice(chargeMuteBlockIdx, touchIndepIdx).indexOf("kmiStatusReasonText(d.KMI_STATUS)") >= 0 &&
  rnBody.slice(chargeMuteBlockIdx, touchIndepIdx).indexOf("CFG_SHELL_TEMP_INJECT") >= 0 &&
  rnBody.slice(chargeMuteBlockIdx, touchIndepIdx).indexOf("CFG_BYPASS_FORCE_BUCK") >= 0 &&
  rnBody.slice(chargeMuteBlockIdx, touchIndepIdx).indexOf("if (isBypass)") >= 0 &&
  rnBody.indexOf("var protoConflict = chargeOn &&") >= 0 &&
  rnBody.indexOf('if (chargeOn && (d.RUN_MODE === "watchdog"') >= 0);

// 13) V3.4.0 Wave 2 (W2-WEBUI-5BCD)：去单机型死绑、外机 LZ4KDS 门控、第 20 页电池详情、8 大情境、待处理 5C.5 免打扰、全局搜索与个性化套件
// 13.1) 去单机型死绑与多 KMI 文案同步
check("W2 index.html topbar subtitle removes Ace 5 Pro suffix", htmlText.indexOf("<span>Menghua Tempo</span>") >= 0 && htmlText.indexOf("Menghua Tempo · Ace 5 Pro") < 0);
check("W2 overview.js removes Ace 5 Pro from fallback notice and uses multi-KMI copy",
  ovText.indexOf("Ace 5 Pro 已进入用户态安全降级") < 0 &&
  ovText.indexOf("已进入用户态安全降级（内核钩子不可用）") >= 0 &&
  ovText.indexOf("GKI 6.6 / 6.12") >= 0);
check("W2 about card shows multi-device positioning and on-demand ecosystem guidance",
  htmlText.indexOf("欧加系（一加 / OPPO / 真我）充电管理与系统调校模块｜一加 Ace 5 Pro 深度定制") >= 0 &&
  htmlText.indexOf("DTBO 属修改分区的进阶可选工具，日常使用无需安装") >= 0 &&
  htmlText.indexOf("各司其职、互不冲突") < 0);
check("W2 diag wizard supports non-PKR110 universal tier", diagText.indexOf("不兼容（非 PKR110，仅适配 Ace 5 Pro）") < 0 && diagText.indexOf("欧加通用适配") >= 0);

// 13.2) registry deviceScope 与外机 LZ4KDS 自适应门控
check("W2 all 20 PAGE_REGISTRY items declare valid deviceScope and ready=true",
  PAGE_REGISTRY.every(function (p) { return p.ready === true && ["universal", "pkr110_only", "probe_gated"].indexOf(p.deviceScope) >= 0; }));
check("W2 all SETTING_REGISTRY items declare valid deviceScope",
  SETTING_REGISTRY.every(function (s) { return ["universal", "pkr110_only", "probe_gated"].indexOf(s.deviceScope) >= 0; }));
checkEq("W2 detectDeviceTier PKR110", detectDeviceTier({ DEVICE_MODEL: "PKR110" }), "flagship_pkr110");
checkEq("W2 detectDeviceTier PLR110 universal", detectDeviceTier({ DEVICE_MODEL: "PLR110" }), "oplus_universal");
checkEq("W2 detectDeviceTier explicit DEVICE_TIER", detectDeviceTier({ DEVICE_TIER: "oplus_universal", DEVICE_MODEL: "PKR110" }), "oplus_universal");
checkEq("W2 detectDeviceTier unsupported_device_model forces universal", detectDeviceTier({ DEVICE_MODEL: "PKR110", ZRAM_LZ4KDS_BUILTIN_BLOCK_REASON: "unsupported_device_model" }), "oplus_universal");
check("W2 isBuiltinLz4kdsAllowed blocks non-PKR110 and allows supported PKR110",
  !isBuiltinLz4kdsAllowed({ DEVICE_MODEL: "PLR110", ZRAM_LZ4KDS_BUILTIN_SUPPORTED: "1" }) &&
  isBuiltinLz4kdsAllowed({ DEVICE_MODEL: "PKR110", ZRAM_LZ4KDS_BUILTIN_SUPPORTED: "1", ZRAM_LZ4KDS_CONFLICT: "0" }));
check("W2 lz4kdsBlockReasonText covers unsupported_device_model", lz4kdsBlockReasonText("unsupported_device_model").indexOf("PKR110") >= 0);
check("W2 main.js disables builtin lz4kds/lz4kd on non-PKR110 with reason", mainJsText.indexOf("仅一加 Ace 5 Pro 支持内置驱动侧载") >= 0 && mainJsText.indexOf("disabled: true") >= 0);
check("W2 searchRegistry hides pkr110_only setting on universal device",
  !searchRegistry("LZ4KDS", { deviceStatus: { DEVICE_MODEL: "PLR110" } }).some(function (x) { return x.id === "zram_lz4kds_builtin"; }));

// 13.3) 5B 状态首页 8 大情境状态机 + 保护后失读兜底 + 功率正数绝对值
var scDisch = resolveOverviewScenario({ WIRED_ONLINE: "1", CFG_CHARGE_ENABLE: "1", IBAT_MA: "420", PACK_MW: "3500", CTL_PHASE: "engaged" });
check("W2 5B daily net discharging shows positive W and plain pill", scDisch.scenario === "daily_discharging" && scDisch.powerText === "3.5" && scDisch.pillText === "已接电，仍在放电");
var scLim = resolveOverviewScenario({ WIRED_ONLINE: "1", CFG_CHARGE_ENABLE: "1", CHARGE_LIMIT_ACT_MODE: "suspend_mmi", CFG_CHARGE_LIMIT_SOC: "85", CFG_CHARGE_LIMIT_HYST: "4", PACK_MW: "0" });
check("W2 5B charge_limit computes resume SOC 81% and 0.0 W", scLim.scenario === "charge_limit" && scLim.kicker.indexOf("降至 81% 后恢复") >= 0 && scLim.powerText === "0.0");
var scSysOff = resolveOverviewScenario({ WIRED_ONLINE: "1", CFG_CHARGE_ENABLE: "0", PACK_MW: "18000", IBAT_MA: "-2000" });
check("W2 5B system_managed blocks boost actions", scSysOff.scenario === "system_managed" && scSysOff.blockBoostActions && scSysOff.pillText === "未启用模块控充");
var scHt = resolveOverviewScenario({ WIRED_ONLINE: "1", CFG_CHARGE_ENABLE: "1", CTL_PHASE: "high_temp", PACK_MW: "9000" });
check("W2 5B high_temp marks protection and blocks boost", scHt.scenario === "high_temp" && scHt.isProtection && scHt.blockBoostActions);
var scLostAfterProt = resolveOverviewScenario(null, { readFailed: true, lastProtection: { label: "高温保护", timeText: "14:20" } });
check("W2 5B read failure after protection preserves timestamp & unknown state",
  scLostAfterProt.scenario === "read_failed_after_protection" &&
  scLostAfterProt.kicker.indexOf("上次检测到高温保护（14:20）") >= 0 &&
  scLostAfterProt.kicker.indexOf("当前状态未知") >= 0 &&
  scLostAfterProt.powerText === "—");
var scUnplug = resolveOverviewScenario({ WIRED_ONLINE: "0", IBAT_MA: "300", PACK_MW: "2400" });
check("W2 5B unplugged scenario reports ended session", scUnplug.scenario === "unplugged" && scUnplug.kicker.indexOf("上次充电已结束") >= 0);

// 13.4) 5B 选票结论先行与模糊节点分流
var ambCand = resolveLimitNodeCandidate({ CHARGE_TYPE: "0", LIMIT_CODE: "unknown" });
check("W2 5B resolveLimitNodeCandidate flags ambiguous unknown node", ambCand.ambiguous && ambCand.candidates.length >= 4);
var vConcl = formatVoterConclusion(parseNodeVotersKv({
  NODE: "UFCS_CURR",
  VOTE_TYPE: "Min",
  EFFECTIVE_VAL: "2600",
  EFFECTIVE_CLIENT: "BATT_TEMP_VOTER",
  VOTER_COUNT: "3",
  VOTER_1_CLIENT: "BATT_TEMP_VOTER", VOTER_1_VAL: "2600", VOTER_1_EN: "1",
  VOTER_2_CLIENT: "SPEC_VOTER", VOTER_2_VAL: "10000", VOTER_2_EN: "1",
  VOTER_3_CLIENT: "FFC_VOTER", VOTER_3_VAL: "0", VOTER_3_EN: "0"
}));
check("W2 5B formatVoterConclusion leads with plain summary and active/total counts",
  vConcl.headline.indexOf("2600 mA") >= 0 && vConcl.headline.indexOf("2 条有效 / 共 3 条") >= 0);

// 13.5) 5D 待处理中心同动作合并计数 + 放行令 5C.5 关充控 100% 免打扰
var pendMerged = buildPendingItems(
  { CFG_CHARGE_ENABLE: "1", CFG_MEDIA_VOLUME_STEPS: "30", MEDIA_VOLUME_ACTIVE: "15", ZRAM_LZ4KDS_BUILTIN_ENABLED: "1", ZRAM_LZ4KDS_BUILTIN_REBOOT_PENDING: "1" },
  [{ stage: "saved_pending_replug", label: "协议开关", domain: "charging" }]
);
check("W2 5D buildPendingItems merges reboot actions and includes replug when chargeOn",
  pendMerged.some(function (x) { return x.kind === "reboot" && x.title.indexOf("等 2 项需重启") >= 0; }) &&
  pendMerged.some(function (x) { return x.kind === "replug"; }));
var pendMuted = buildPendingItems(
  { CFG_CHARGE_ENABLE: "0", CFG_MEDIA_VOLUME_STEPS: "30", MEDIA_VOLUME_ACTIVE: "15", HOOK_FAIL_REASON: "ko_not_available", KO_FALLBACK: "1" },
  [
    { stage: "saved_pending_replug", label: "协议开关", domain: "charging" },
    { stage: "write_failed", label: "温控目标", domain: "charging" }
  ]
);
check("W2 5C.5 buildPendingItems mutes charging replug/fail when CFG_CHARGE_ENABLE=0 while keeping volume reboot",
  !pendMuted.some(function (x) { return x.kind === "replug" || x.kind === "fail"; }) &&
  pendMuted.some(function (x) { return x.kind === "reboot" && x.title.indexOf("媒体音量") >= 0; }));

// 13.6) 5B/5C/5D 电池详情趋势、本地摘要、日期分组、三大新建模块安全与预设完全匹配
var groupedSess = groupCsvSessionsByDate([
  { name: "menghua_tempo-run-1700000000.csv", rows: 50, tsMs: Date.now() - 10000 },
  { name: "menghua_tempo-run-1699900000.csv", rows: 40, tsMs: Date.now() - 86400000 - 10000 }
]);
check("W2 5C groupCsvSessionsByDate groups today and yesterday", groupedSess.length === 2 && groupedSess[0].label === "今天" && groupedSess[1].label === "昨天");
var histSeries = buildBatteryHistorySeries([
  { name: "a.csv", tsMs: Date.now() - 2 * 86400000, estCapMah: 5900, peakTempC: 39.2, peakVbatV: 4.48 },
  { name: "b.csv", tsMs: Date.now() - 50 * 86400000, estCapMah: 5950, peakTempC: 40.1, peakVbatV: 4.50 }
], "30d", "cap");
checkEq("W2 5B buildBatteryHistorySeries 30d filters old sessions", histSeries.length, 1);
var emptyHealthRep = formatHealthTextReport({}, []);
check("W2 5B formatHealthTextReport refuses estimate when data missing", !emptyHealthRep.ready && emptyHealthRep.text.indexOf("暂不生成") >= 0);
var okHealthRep = formatHealthTextReport({ HEALTH_SOH: "98", BATT_DESIGN_CAP: "6100", HEALTH_FCC: "5980", BATT_TERM_COEFF_OK: "1", BATT_RAW_SOH: "94.0", BATT_RAW_FCC: "5734" }, []);
check("W2 5B formatHealthTextReport outputs structured summary", okHealthRep.ready && okHealthRep.text.indexOf("系统表显健康度：98%") >= 0);
check("W2 5D suggestSearchTerms returns non-empty chips", suggestSearchTerms("不存在的词").length >= 4);
["battery-detail.js", "search.js", "personalize.js"].forEach(function (mf) {
  var t = readFileSync(join(jsDir, mf), "utf8");
  check("W2 new module " + mf + " has zero unsafe HTML injection", t.indexOf("inner" + "HTML") < 0 && t.indexOf("outer" + "HTML") < 0 && t.indexOf("insertAdjacent" + "HTML") < 0);
});
check("W2 charging tab renders inline 4-card preset grid & features tab uses 3 standard group slots",
  htmlText.indexOf('id="chargingPresetGrid"') >= 0 &&
  htmlText.indexOf('<div class="settings-group-label">性能</div>') >= 0 &&
  htmlText.indexOf('<div class="settings-group-label">系统与电池</div>') >= 0 &&
  htmlText.indexOf('<div class="settings-group-label">日常</div>') >= 0 &&
  htmlText.indexOf('id="searchSheet"') >= 0 &&
  htmlText.indexOf('id="pendingSheet"') >= 0 &&
  htmlText.indexOf('id="homeEditSheet"') >= 0 &&
  htmlText.indexOf('id="btnGlobalSearch"') >= 0 &&
  htmlText.indexOf('id="btnPendingCenter"') >= 0);
check("W2 presets.js matchPreset returns null when any of 10 fields differs (custom)",
  matchPreset({
    CFG_THERMAL_TARGET: "500", CFG_DERATE_FLOOR_MA: "910", CFG_UFCS_CAP_MAX: "13700",
    CFG_PPS_CAP_MAX: "5000", CFG_SVOOC_CAP_MAX: "9100", CFG_RAMP_COARSE_MA: "500",
    CFG_RAMP_COARSE_BELOW_PCT: "85", CFG_BRIGHT_SCREEN_CAP_ENABLE: "1",
    CFG_BRIGHT_SCREEN_CAP_MAX: "7900", CFG_SCREEN_OFF_CAP_MAX: "13700"
  }) === null);

check("W2 display_oc external_oc_daemon skip text mapped cleanly",
  DISPLAY_OC_SKIP_TEXT["skip:external_oc_daemon"].indexOf("自动让渡") >= 0);

// 13.7) V3.4.0 -> V3.5.0 元旦首发收官：桌面入口一键装卸 + APK 5 大专属原生能力硬门禁
var shortcutJava = readFileSync(join(apkJavaDir, "ShortcutActionActivity.java"), "utf8");
var shareProviderJava = readFileSync(join(apkJavaDir, "TempoShareProvider.java"), "utf8");
var widgetJava = readFileSync(join(apkJavaDir, "TempoWidgetProvider.java"), "utf8");
var widgetInfoXml = readFileSync(join(rootDir, "apk", "res", "xml", "widget_tempo_info.xml"), "utf8");
var shortcutsXml = readFileSync(join(rootDir, "apk", "res", "xml", "shortcuts.xml"), "utf8");
var bridgeJsLatest = readFileSync(join(jsDir, "bridge.js"), "utf8");
var shellJsLatest = readFileSync(join(jsDir, "shell.js"), "utf8");
var diagJsLatest = readFileSync(join(jsDir, "diag.js"), "utf8");
var touchJsLatest = readFileSync(join(jsDir, "touch.js"), "utf8");
var mainJsLatest = readFileSync(join(jsDir, "main.js"), "utf8");
var opsRsLatest = readFileSync(join(rootDir, "src", "rust", "webui", "ops.rs"), "utf8");

check("APK Widget enforces updatePeriodMillis=0 zero periodic wakeup",
  widgetInfoXml.indexOf('android:updatePeriodMillis="0"') >= 0 &&
  widgetJava.indexOf("pushLiveSnapshot") >= 0 &&
  widgetJava.indexOf("requestAsyncUpdate") >= 0);
check("APK TempoShareProvider is pure Android SDK ContentProvider with zero AndroidX",
  shareProviderJava.indexOf("extends ContentProvider") >= 0 &&
  shareProviderJava.indexOf("androidx.") < 0 &&
  shareProviderJava.indexOf("isAllowedCanonicalPath") >= 0);
check("APK ShortcutActionActivity verifies 128-bit shortcut_token",
  shortcutJava.indexOf("getOrCreateShortcutToken") >= 0 &&
  shortcutsXml.indexOf("battery_detail") >= 0 &&
  shortcutsXml.indexOf("diag_sessions") >= 0);
check("APK ChargingNotifyService implements dual dynamic buttons, setProgress, and plug summary",
  notifyJava.indexOf("ACTION_TOGGLE_TEMP_FULL") >= 0 &&
  notifyJava.indexOf("ACTION_TOGGLE_GAMING") >= 0 &&
  notifyJava.indexOf("setProgress(") >= 0 &&
  notifyJava.indexOf("requestPromotedOngoing") >= 0 &&
  notifyJava.indexOf("maybePostUnplugSummary") >= 0);
check("APK KsuBridge exposes setPlugSummaryEnabled, shareLocalFile, getAppIconBase64",
  ksuJava.indexOf("setPlugSummaryEnabled") >= 0 &&
  ksuJava.indexOf("shareLocalFile") >= 0 &&
  ksuJava.indexOf("getAppIconBase64") >= 0);
check("WebUI & Rust wire one-click install/uninstall APK, plug summary, share bundle, app icons, and deep nav",
  opsRsLatest.indexOf("pub fn cmd_uninstall_apk()") >= 0 &&
  htmlText.indexOf('id="shellInstallApkBtn"') >= 0 &&
  htmlText.indexOf('id="shellUninstallApkBtn"') >= 0 &&
  htmlText.indexOf('id="plugSummarySwitch"') >= 0 &&
  htmlText.indexOf('id="shareDiagBundleBtn"') >= 0 &&
  bridgeJsLatest.indexOf("setShellPlugSummary") >= 0 &&
  bridgeJsLatest.indexOf("shareShellLocalFile") >= 0 &&
  bridgeJsLatest.indexOf("getShellAppIcon") >= 0 &&
  shellJsLatest.indexOf('sh("uninstall_apk")') >= 0 &&
  shellJsLatest.indexOf('sh("install_apk")') >= 0 &&
  diagJsLatest.indexOf("shareLastDiagBundle") >= 0 &&
  touchJsLatest.indexOf("attachAppIconSlot") >= 0 &&
  mainJsLatest.indexOf("window.__menghuaNavigateTarget") >= 0);
["shell.js", "touch.js", "bridge.js"].forEach(function (mf) {
  var t = readFileSync(join(jsDir, mf), "utf8");
  check("Updated module " + mf + " has zero unsafe HTML injection",
    t.indexOf("inner" + "HTML") < 0 && t.indexOf("outer" + "HTML") < 0 && t.indexOf("insertAdjacent" + "HTML") < 0);
});

// 13.8) WebUI 视觉精修硬门禁：四状态动态流光电量环、状态卡壁纸经典/沉浸重构、小卡白底/沉浸双模式开关与萤律青全站渐变体系
check("WebUI #socRing embeds 4 animated linearGradients (idle/ok/warn/danger)",
  htmlText.indexOf('id="tempoRingGrad"') >= 0 &&
  htmlText.indexOf('id="tempoRingOkGrad"') >= 0 &&
  htmlText.indexOf('id="tempoRingWarnGrad"') >= 0 &&
  htmlText.indexOf('id="tempoRingDangerGrad"') >= 0);
check("WebUI wires subcard style pearl/immersive switch (default pearl) across HTML, ui-core, personalize",
  htmlText.indexOf('id="subcardStyleGroup"') >= 0 &&
  htmlText.indexOf('data-subcard-style="pearl"') >= 0 &&
  htmlText.indexOf('data-subcard-style="immersive"') >= 0 &&
  uiCoreText.indexOf("applySubcardStyle") >= 0 &&
  uiCoreText.indexOf("initSubcardStyle") >= 0 &&
  readFileSync(join(jsDir, "personalize.js"), "utf8").indexOf('subcardStyle: "pearl"') >= 0);
check("style.css defines hero-bg classic/immersive isolation, zero-weight :where subcards, and tempo_mint rich gradient tokens",
  styleCss.indexOf("html.has-hero-bg:not(.hero-immersive)[data-ui-style] .miuix-card.hero-card") >= 0 &&
  styleCss.indexOf("html.has-hero-bg.hero-immersive[data-ui-style] .miuix-card.hero-card") >= 0 &&
  styleCss.indexOf('[data-subcard-style="immersive"]') >= 0 &&
  styleCss.indexOf("--tempo-title-grad:") >= 0 &&
  styleCss.indexOf("--tempo-nav-grad:") >= 0 &&
  styleCss.indexOf("--tempo-group-bar:") >= 0 &&
  styleCss.indexOf("--tempo-slider-grad:") >= 0 &&
  styleCss.indexOf("--tempo-ico-primary-bg:") >= 0);

// 13.9) 渐变色球 border-box 修复 + 「交互与手势」4 项设置 + 「无视主页警告」开关 + APK 预测性返回桥接门禁
var manifestXmlLatest = readFileSync(join(rootDir, "apk", "AndroidManifest.xml"), "utf8");
check("accent-swatch enforces border-box background-origin/clip to eliminate gradient border seam",
  styleCss.indexOf("background-origin: border-box;") >= 0 &&
  styleCss.indexOf("background-clip: border-box;") >= 0);
check("Appearance subpage mounts SukiSU-style 6-category grid & Interaction/Gestures/Detail panes",
  htmlText.indexOf('data-theme-sec="color"') >= 0 &&
  htmlText.indexOf('data-theme-sec="bg"') >= 0 &&
  htmlText.indexOf('data-theme-sec="hero"') >= 0 &&
  htmlText.indexOf('data-theme-sec="gesture"') >= 0 &&
  htmlText.indexOf('data-theme-sec="detail"') >= 0 &&
  htmlText.indexOf('data-theme-sec="combo"') >= 0 &&
  htmlText.indexOf('id="interactionGestureCard" data-theme-pane="gesture"') >= 0 &&
  htmlText.indexOf('id="themeDetailCard" data-theme-pane="detail"') >= 0 &&
  htmlText.indexOf('id="themeComboCard" data-theme-pane="combo"') >= 0 &&
  htmlText.indexOf('id="predBackSwitch"') >= 0 &&
  htmlText.indexOf('id="edgeBackSwitch"') >= 0 &&
  htmlText.indexOf('id="pageSwipeModeBtn"') >= 0 &&
  htmlText.indexOf('id="uiZoomRange"') >= 0 &&
  htmlText.indexOf('id="ignoreHomeWarnSwitch"') >= 0 &&
  uiCoreText.indexOf("initInteractionGestures") >= 0 &&
  uiCoreText.indexOf("bindEdgeBackSwipe") >= 0 &&
  uiCoreText.indexOf("applyUiZoom") >= 0 &&
  uiCoreText.indexOf("applyIgnoreHomeWarn") >= 0 &&
  styleCss.indexOf('html[data-ignore-home-warn="1"] #notices') >= 0);
check("APK enables OnBackInvokedCallback & bridges syncBackIntercept without Java lambdas",
  manifestXmlLatest.indexOf('android:enableOnBackInvokedCallback="true"') >= 0 &&
  mainJava.indexOf("OnBackAnimationCallback") >= 0 &&
  mainJava.indexOf("updateBackInterceptState") >= 0 &&
  ksuJava.indexOf("syncBackIntercept") >= 0);
check("searchRegistry indexes new gesture, zoom (80%), and ignore home warning entries",
  searchRegistry("跨轴拦截").length > 0 &&
  searchRegistry("80%").length > 0 &&
  searchRegistry("无视警告").length > 0);

// 13.10) BUG-V350-01（搜索/输入抽屉顶部停靠与软键盘留白）& BUG-V350-02（100%/125% 缩放全站排版根治）回归门禁
check("BUG-V350-01 wires --eff-kb-inset & top-docked #searchSheet/#appPickerSheet across style.css & material.css",
  styleCss.indexOf("--eff-kb-inset:") >= 0 &&
  styleCss.indexOf("align-items: flex-start;") >= 0 &&
  styleCss.indexOf("#searchSheet .mx-sheet") >= 0 &&
  materialCss.indexOf('html[data-ui-style="material"] #searchSheet') >= 0);
check("BUG-V350-02 syncs data-compact-390/360 with uiZoom, removes 52% .dir-val trap, and enables adaptive .bd-ref-item/.log-filters wrap",
  htmlText.indexOf("data-compact-390") >= 0 &&
  htmlText.indexOf("data-compact-360") >= 0 &&
  uiCoreText.indexOf("export function syncViewportZoomFlags()") >= 0 &&
  styleCss.indexOf(".dir-val {\n  max-width: 100%;") >= 0 &&
  styleCss.indexOf(".dir-val { max-width: 48%;") < 0 &&
  styleCss.indexOf(".bd-ref-item > div") >= 0 &&
  styleCss.indexOf(".log-filters .chip-btn") >= 0 &&
  styleCss.indexOf(".topbar-subpage .subpage-title {\n  white-space: normal;\n  overflow: hidden;") >= 0 &&
  styleCss.indexOf('html[data-compact-360="1"] .ov-tile-main') >= 0 &&
  styleCss.indexOf('html[data-compact-390="1"] .csv-select-row') >= 0);

// 13.11) V3.5.0 补强回归：实时功率曲线未插电前台常驻、125% 缩放全站弹窗 --vh-unit 防溢屏、AMOLED 分类卡去缝、webui 薄包装自愈
var tempoWrapperSh = readFileSync(join(rootDir, "bin", "menghua_tempo_webui.sh"), "utf8");
var legacyWrapperSh = readFileSync(join(rootDir, "bin", "menghua_ace5pro_webui.sh"), "utf8");
var unscaledVhStyle = styleCss.replace("--vh-unit: calc(1dvh / var(--ui-zoom, 1));", "");
var unscaledVhMat = materialCss;
check("V3.5.0 live power chart samples offline foreground & splits segments cleanly",
  ovText.indexOf("实时放电 · 最近 10 分钟") >= 0 &&
  ovText.indexOf(" W（放电）") >= 0 &&
  ovText.indexOf("if (buf.length < 1)") >= 0 &&
  ovText.indexOf("state.liveWasOnline !== online") >= 0);
check("V3.5.0 all modals/sheets/scroll containers scale via --vh-unit with zero unscaled vh/dvh",
  styleCss.indexOf("--vh-unit: calc(1dvh / var(--ui-zoom, 1));") >= 0 &&
  !/\b\d+(?:\.\d+)?d?vh\b/.test(unscaledVhStyle) &&
  !/\b\d+(?:\.\d+)?d?vh\b/.test(unscaledVhMat) &&
  styleCss.indexOf("padding-top: calc(12px + var(--top-inset, 0px));") >= 0 &&
  materialCss.indexOf("calc(100 * var(--vh-unit)") >= 0);
check("V3.5.0 tempo_mint gradient pills/buttons enforce border-box origin/clip and no-repeat",
  styleCss.indexOf("html[data-ui-style=\"miuix\"][data-theme-preset=\"tempo_mint\"] .theme-sec-pill.active,") >= 0 &&
  styleCss.indexOf("background: var(--tempo-grad);\n  background-origin: border-box;\n  background-clip: border-box;\n  background-repeat: no-repeat;") >= 0);
check("V3.5.0 webui wrapper scripts self-heal chmod 0755 & emit structured core_missing/core_not_executable",
  [tempoWrapperSh, legacyWrapperSh].every(function (shTxt) {
    return shTxt.indexOf("chmod 0755") >= 0 &&
      shTxt.indexOf("CODE=core_missing") >= 0 &&
      shTxt.indexOf("CODE=core_not_executable") >= 0;
  }) &&
  constText.indexOf("core_missing:") >= 0 &&
  constText.indexOf("core_not_executable:") >= 0);

/* ---- N04：V3.6.0 五组自动化防回退门禁 ---- */
var n04DomIds = {};
var n04IdRe = /\bid="([^"]+)"/g;
var n04Im;
while ((n04Im = n04IdRe.exec(htmlText)) !== null) n04DomIds[n04Im[1]] = true;
var n04MissTargets = SETTING_REGISTRY.filter(function (s) {
  return !s.targetElId || !n04DomIds[s.targetElId];
}).map(function (s) { return s.id + "->" + (s.targetElId || "(empty)"); });
check("N04 G1 SETTING_REGISTRY targetElId all exist in index.html",
  n04MissTargets.length === 0, n04MissTargets.join(","));

function n04StripCssComments(css) {
  return css.replace(/\/\*[\s\S]*?\*\//g, function (m) { return m.replace(/[^\n]/g, " "); });
}
function n04CssBalanced(css) {
  var s = n04StripCssComments(css);
  var depth = 0;
  for (var i = 0; i < s.length; i++) {
    if (s[i] === "{") depth++;
    else if (s[i] === "}") {
      depth--;
      if (depth < 0) return false;
    }
  }
  return depth === 0;
}
function n04CssRules(css) {
  var s = n04StripCssComments(css);
  var stack = [];
  var rules = [];
  var start = 0;
  for (var i = 0; i < s.length; i++) {
    var c = s[i];
    if (c === "{") {
      stack.push({ header: s.slice(start, i).trim(), bodyStart: i + 1 });
      start = i + 1;
    } else if (c === "}") {
      if (stack.length) {
        var f = stack.pop();
        var body = s.slice(f.bodyStart, i);
        if (f.header && f.header.charAt(0) !== "@" && body.indexOf("{") < 0) {
          rules.push({ selector: f.header.replace(/\s+/g, " "), body: body });
        }
      }
      start = i + 1;
    }
  }
  return rules;
}
var n04StyleRules = n04CssRules(styleCss);
var n04MatRules = n04CssRules(materialCss);
check("N04 G2a style.css & material.css braces balanced",
  n04CssBalanced(styleCss) && n04CssBalanced(materialCss));

var n04Defs = {};
var n04AllCss = styleCss + "\n" + materialCss;
var n04DefRe = /(--[A-Za-z0-9_-]+)\s*:/g;
var n04Dm;
while ((n04Dm = n04DefRe.exec(n04AllCss)) !== null) n04Defs[n04Dm[1]] = true;
while ((n04Dm = n04DefRe.exec(htmlText)) !== null) n04Defs[n04Dm[1]] = true;
for (var n04Fi = 0; n04Fi < files.length; n04Fi++) {
  var n04Js = readFileSync(join(jsDir, files[n04Fi]), "utf8");
  var n04SetRe = /setProperty\(\s*["'](--[A-Za-z0-9_-]+)["']/g;
  while ((n04Dm = n04SetRe.exec(n04Js)) !== null) n04Defs[n04Dm[1]] = true;
}
var n04JavaSetRe = /setProperty\(\s*'(--[A-Za-z0-9_-]+)'/g;
while ((n04Dm = n04JavaSetRe.exec(mainJava)) !== null) n04Defs[n04Dm[1]] = true;
var n04UndefVars = [];
var n04VarRe = /var\(\s*(--[A-Za-z0-9_-]+)\s*\)/g;
[["style.css", styleCss], ["material.css", materialCss]].forEach(function (pair) {
  var re = new RegExp(n04VarRe.source, "g");
  var m;
  while ((m = re.exec(pair[1])) !== null) {
    if (!n04Defs[m[1]]) n04UndefVars.push(m[1] + "@" + pair[0]);
  }
});
check("N04 G2b zero undefined CSS variables without fallback",
  n04UndefVars.length === 0, n04UndefVars.slice(0, 20).join(",") + " total=" + n04UndefVars.length);

var n04StatusRs = readFileSync(join(rootDir, "src", "rust", "webui", "status.rs"), "utf8");
var n04OtaBackend = n04StatusRs.indexOf("OTA_ALERT=") >= 0;
var n04PendingOtaOn = buildPendingItems({ CFG_CHARGE_ENABLE: "1", OTA_ALERT: "1" }, []);
var n04PendingOtaOff = buildPendingItems({ CFG_CHARGE_ENABLE: "1", OTA_NEED_ACK: "1" }, []);
check("N04 G3a OTA_ALERT wired and OTA_NEED_ACK removed",
  n04OtaBackend &&
  strategyText.indexOf("d.OTA_ALERT") >= 0 &&
  strategyText.indexOf("OTA_NEED_ACK") < 0 &&
  n04PendingOtaOn.some(function (x) { return x.id === "pending_ota"; }) &&
  !n04PendingOtaOff.some(function (x) { return x.id === "pending_ota"; }));
var n04CsvRs = readFileSync(join(rootDir, "src", "rust", "webui", "csv.rs"), "utf8");
var n04Csv5 = parseCsvSessionLines(["CSV=a.csv|10|4500|41.5|4.32", "CSV=b.csv|5"]);
var n04CsvSeries = buildBatteryHistorySeries(n04Csv5, "all", "cap", 1700000000000);
check("N04 G3b CSV parser & csv.rs backend 5-column contract",
  n04CsvRs.indexOf("CSV={}|{}|{}|{}|{}") >= 0 &&
  n04CsvRs.indexOf('const CSV_CACHE_HEADER: &str = "#v3"') >= 0 &&
  n04Csv5.length === 2 &&
  n04Csv5[0].rows === 10 && n04Csv5[0].estCapMah === 4500 &&
  n04Csv5[0].peakTempC === 41.5 && n04Csv5[0].peakVbatV === 4.32 &&
  n04Csv5[1].rows === 5 && n04Csv5[1].estCapMah === 0 &&
  n04CsvSeries.length === 1);
check("N04 G3c cell series / shutdown / volume / charge-off pure helpers",
  cellSeriesLabel({ CELL_SERIES: "1" }) === "1S" &&
  cellSeriesLabel({ CELL_SERIES: "2" }) === "2S" &&
  cellSeriesLabel({}) === "" &&
  resolveShutdownView({ EFF_SHUTDOWN_VOLTAGE: "2750", EFF_SHUTDOWN_VOLTAGE_SRC: "votable", CFG_GAUGE_SHUTDOWN_VOLTAGE: "2800", CFG_SHUTDOWN_ENABLE: "1" }).mv === 2750 &&
  resolveShutdownView({ EFF_SHUTDOWN_VOLTAGE: "2800", EFF_SHUTDOWN_VOLTAGE_SRC: "config_fallback", CFG_GAUGE_SHUTDOWN_VOLTAGE: "2800", CFG_SHUTDOWN_ENABLE: "1" }).real === false &&
  volumePendingState(0, 50, false) === true &&
  volumePendingState(30, 30, true) === false &&
  chargeOffTileStates({ CFG_CHARGE_ENABLE: "0" }).length === 4 &&
  chargeOffTileStates({ CFG_CHARGE_ENABLE: "0" }).every(function (t) { return t.tone === "offline"; }));

var n04NoUnitStyle = styleCss.replace("--vh-unit: calc(1dvh / var(--ui-zoom, 1));", "");
var n04VhRe = /(?:^|[^\w.-])\d*\.?\d+(?:d|s|l)?vh\b/i;
check("N04 G4 zero bare vh/dvh outside --vh-unit definition",
  styleCss.indexOf("--vh-unit: calc(1dvh / var(--ui-zoom, 1));") >= 0 &&
  !n04VhRe.test(n04NoUnitStyle) && !n04VhRe.test(materialCss) && !n04VhRe.test(htmlText));

var n04LabelRanges = [];
var n04LblRe = /<label\b[^>]*>[\s\S]*?<\/label>/gi;
var n04Lm;
while ((n04Lm = n04LblRe.exec(htmlText)) !== null) {
  n04LabelRanges.push([n04Lm.index, n04Lm.index + n04Lm[0].length]);
}
var n04ForIds = {};
var n04ForRe = /<label\b[^>]*\bfor\s*=\s*["']([^"']+)["']/gi;
while ((n04Lm = n04ForRe.exec(htmlText)) !== null) n04ForIds[n04Lm[1]] = true;
var n04Unnamed = [];
var n04InputRe = /<input\b[^>]*>/gi;
while ((n04Lm = n04InputRe.exec(htmlText)) !== null) {
  var n04Tag = n04Lm[0];
  if (/\bhidden\b/i.test(n04Tag) || /\btype\s*=\s*["']hidden["']/i.test(n04Tag)) continue;
  var n04IdM = /\bid\s*=\s*["']([^"']+)["']/i.exec(n04Tag);
  var n04Id = n04IdM ? n04IdM[1] : "";
  var n04Pos = n04Lm.index;
  var n04Named = /\baria-label\s*=\s*["'][^"']+["']/i.test(n04Tag) ||
    /\baria-labelledby\s*=\s*["'][^"']+["']/i.test(n04Tag) ||
    (n04Id && n04ForIds[n04Id]) ||
    n04LabelRanges.some(function (p) { return p[0] < n04Pos && p[1] > n04Pos; });
  if (!n04Named) n04Unnamed.push(n04Id || ("line " + n04Pos));
}
check("N04 G5a visible inputs have accessible labels",
  n04Unnamed.length === 0, n04Unnamed.join(","));

var n04BtnRe = /<button\b[^>]*>[\s\S]*?<\/button>/gi;
var n04BtnCount = 0;
var n04BadBtn = [];
while ((n04Lm = n04BtnRe.exec(htmlText)) !== null) {
  n04BtnCount++;
  var n04Open = /<button\b[^>]*>/i.exec(n04Lm[0])[0];
  if (!/\btype\s*=/.test(n04Open)) { n04BadBtn.push("type"); continue; }
  if (/\baria-label\s*=|\baria-labelledby\s*=/.test(n04Open)) continue;
  var n04Body = n04Lm[0].slice(n04Open.length, n04Lm[0].length - 9).replace(/<[^>]+>/g, "").replace(/&[^;]+;/g, " ").trim();
  if (!n04Body) n04BadBtn.push("name");
}
check("N04 G5b all buttons have type and accessible name",
  n04BtnCount >= 250 && n04BadBtn.length === 0, n04BadBtn.slice(0, 5).join(","));

var n04TouchJs = readFileSync(join(jsDir, "touch.js"), "utf8");
var n04PickIdx = n04TouchJs.indexOf('className = "app-picker-item"');
var n04PickSlice = n04TouchJs.slice(Math.max(0, n04PickIdx - 220), n04PickIdx + 500);
check("N04 G5c app picker selector rows are buttons",
  n04PickIdx >= 0 &&
  /createElement\(\s*["']button["']\s*\)/.test(n04PickSlice) &&
  /\.type\s*=\s*["']button["']/.test(n04PickSlice));

var n04AmoledBad = n04StyleRules.filter(function (r) {
  return r.selector.indexOf("tempo_mint") >= 0 && /--mx-bg\s*:/.test(r.body) &&
    r.selector.indexOf(':not([data-theme="dark"])') >= 0 && r.selector.indexOf(".amoled-dark") < 0;
}).length;
var n04BadgeOverrideBad = n04StyleRules.filter(function (r) {
  return r.selector.indexOf("tempo_mint") >= 0 && r.selector.indexOf(".card-head .badge") >= 0 &&
    /var\(--tempo-grad\)/.test(r.body) && !/:not\(\.ok\)/.test(r.selector);
}).length;
check("N04 G5d tempo_mint AMOLED exclusion & semantic badge overrides",
  n04AmoledBad === 0 && n04BadgeOverrideBad === 0,
  "amoledBad=" + n04AmoledBad + " badgeBad=" + n04BadgeOverrideBad);

var n04UiCore = readFileSync(join(jsDir, "ui-core.js"), "utf8");
var n04Wp = readFileSync(join(jsDir, "wallpaper.js"), "utf8");
var n04Bridge = readFileSync(join(jsDir, "bridge.js"), "utf8");
check("N04 G5e unified AMOLED entry and shell quoting helpers",
  n04UiCore.indexOf("export function applyAmoledDark") >= 0 &&
  n04Wp.indexOf('classList.toggle("amoled-dark"') < 0 &&
  n04Bridge.indexOf("export function shArgs") >= 0);

var n04BdJs = readFileSync(join(jsDir, "battery-detail.js"), "utf8");
check("N04 G5f SVGElement hidden toggles use attribute APIs (not .hidden)",
  n04BdJs.indexOf('svg.removeAttribute("hidden")') >= 0 &&
  n04BdJs.indexOf('svg.setAttribute("hidden"') >= 0 &&
  !/\bsvg\.hidden\s*=/.test(n04BdJs));

/* ---- V3.6.0 W1-B：U01 / U02 / F02 / F03 / F05 / F08 / N06 回归断言 ---- */
var v360OvText = readFileSync(join(jsDir, "overview.js"), "utf8");
var v360BridgeText = readFileSync(join(jsDir, "bridge.js"), "utf8");
var v360CmpText = readFileSync(join(jsDir, "csv-compare.js"), "utf8");
var v360HcText = readFileSync(join(jsDir, "health-card.js"), "utf8");
var v360TlText = readFileSync(join(jsDir, "timeline.js"), "utf8");
var v360StorageText = readFileSync(join(jsDir, "storage.js"), "utf8");
var v360TempText = readFileSync(join(jsDir, "temp-session.js"), "utf8");
var v360SessionsText = readFileSync(join(jsDir, "sessions.js"), "utf8");
var v360PureText = readFileSync(join(jsDir, "v360-pure.js"), "utf8");

/* U01 限流条垂直居中紧致化 */
check("V360 U01 charge-limit-bar centered nowrap",
  styleCss.indexOf(".hero-card > .charge-limit-bar {\n  margin: 0 0 10px;\n  padding: 7px 12px;\n  border-radius: 14px;") >= 0 &&
  styleCss.indexOf("  display: flex;\n  align-items: center;\n  flex-wrap: nowrap;\n  gap: 8px;") >= 0);
check("V360 U01 dot margin-top 6px removed",
  styleCss.indexOf(".charge-limit-dot {\n  width: 6px;\n  height: 6px;\n  align-self: center;") >= 0 &&
  styleCss.indexOf("margin-top: 6px;\n  border-radius: 50%;") < 0);
check("V360 U01 voters btn tightened to 28px",
  styleCss.indexOf("  min-height: 28px;\n  padding: 3px 10px;") >= 0 &&
  styleCss.indexOf(".charge-limit-voters-btn {\n  min-height: 36px;") < 0 &&
  styleCss.indexOf("  min-height: 36px;\n  padding: 4px 12px;") < 0);
check("V360 U01 material padding tightened", materialCss.indexOf('html[data-ui-style="material"] .hero-card > .charge-limit-bar {\n  border-radius: 14px;\n  padding: 7px 12px;') >= 0);
check("V360 U01 narrow-screen guard", styleCss.indexOf("@media (max-width: 360px)") >= 0 && styleCss.indexOf(".hero-card > .charge-limit-bar .charge-limit-voter {\n    display: none;") >= 0);

/* U02 诊断页副行精简 */
var v360Svooc18 = parseSvoocStat({ SVOOC_STAT: "1 1 1 2 3 0 1 0 1 1 480 500 510 0 0 1 1200 1" });
check("V360 U02 svooc 18-col txbuff index 15", v360Svooc18.valid && v360Svooc18.txbuffKnown && v360Svooc18.txbuffOk === true && v360Svooc18.warmAct === true && v360Svooc18.currPatched === true);
var v360Svooc19 = parseSvoocStat({ SVOOC_STAT: "1 1 1 2 3 0 0 0 1 0 480 500 510 0 0 0 0 1200 1" });
check("V360 U02 svooc 19-col txbuff index 16", v360Svooc19.txbuffKnown && v360Svooc19.txbuffOk === false && v360Svooc19.currPatched === false);
var v360Svooc16 = parseSvoocStat({ SVOOC_STAT: "1 1 1 2 3 0 0 0 1 0 480 500 510 0 0 0" });
check("V360 U02 svooc 16-col txbuff unknown", v360Svooc16.valid && v360Svooc16.txbuffKnown === false);
var v360Tfg = parseTfgState({ TFG_STAT: "1 382 3264", TFG_TEMP: "382" });
check("V360 U02 tfg seq parsed", v360Tfg.sampled && v360Tfg.seq === 3264 && v360Tfg.temp === 382);
check("V360 U02 tfg not-ready degraded", parseTfgState({ TFG_STAT: "0 0 0" }).sampled === false && parseTfgState({}).seq === 0);
check("V360 U02 overview renders readable sub lines with title",
  v360OvText.indexOf("探针就绪 · 采样 #") >= 0 &&
  v360OvText.indexOf('$("tfgState").title') >= 0 &&
  v360OvText.indexOf("txbuff ") >= 0 &&
  v360OvText.indexOf("电流已改写") >= 0 &&
  v360OvText.indexOf('$("svoocState").title') >= 0);

/* F02 时间线解析与单位换算 */
var v360Tl = parseTimelineLine("1700000000|change|engaged|thermal_soft|14|45200|382|62");
check("V360 F02 timeline units mW->W temp01->C",
  !!v360Tl && v360Tl.powerW === 45.2 && v360Tl.tempC === 38.2 && v360Tl.soc === 62 && v360Tl.proto === "14");
check("V360 F02 timeline power sign formatting",
  formatTimelinePower(45.2) === "+45.2 W" && formatTimelinePower(-5.2) === "-5.2 W" && formatTimelinePower(NaN) === "—");
var v360TlItems = parseReasonTimelineKv({
  TL_COUNT: "3",
  TL_1: "1700000300|disconnect|idle|unplugged|0|0|300|58",
  TL_2: "1700000200|change|engaged|high_temp|14|30000|420|50",
  TL_3: "1700000100|connect|engaged|none|14|60000|350|20"
});
checkEq("V360 F02 timeline count", v360TlItems.length, 3);
check("V360 F02 timeline newest first", v360TlItems[0].ts === 1700000300 && v360TlItems[2].ts === 1700000100);
check("V360 F02 timeline empty contract", parseReasonTimelineKv({ TL_COUNT: "0" }).length === 0 && parseReasonTimelineKv({}).length === 0);
check("V360 F02 timeline invalid lines dropped", parseTimelineLine("x|change|a|b|1|2|3|4") === null && parseTimelineLine("1700000000|weird|a|b|1|2|3|4") === null);
check("V360 F02 timeline reason map known codes",
  timelineReasonText("thermal_soft") === "温控软降流" &&
  timelineReasonText("high_temp") === "高温退回原厂" &&
  timelineReasonText("cv_taper") === "CV 恒压降流" &&
  timelineReasonText("charge_limit") === "已达停充阈值" &&
  timelineReasonText("app_bypass") === "应用旁路停充" &&
  timelineReasonText("bright_cap") === "亮屏电流上限" &&
  timelineReasonText("night_slow") === "夜间慢充" &&
  timelineReasonText("tfg_protect") === "保护板温降流" &&
  timelineReasonText("ovp") === "过压保护" &&
  timelineReasonText("failsafe") === "过压锁存停充" &&
  timelineReasonText("unplugged") === "未插电" &&
  timelineReasonText("reboot") === "重启后待接管" &&
  timelineReasonText("none") === "");
check("V360 F02 timeline unknown reason passthrough", timelineReasonText("weird_code") === "weird_code");
check("V360 F02 timeline signature", timelineSignature({ CTL_PHASE: "engaged", LIMIT_CODE: "thermal_soft", PROTO: "14", WIRED_ONLINE: "1" }) === "engaged|thermal_soft|14|1");
check("V360 F02 timeline module contract",
  v360TlText.indexOf('shArgs(["reason_timeline", "16"])') >= 0 &&
  v360TlText.indexOf('data-slot="reason-timeline"') >= 0 &&
  v360TlText.indexOf("setAttribute(\"hidden\", \"\")") >= 0 &&
  v360TlText.indexOf("removeAttribute(\"hidden\")") >= 0);

/* F03 健康可信等级 */
var v360HcA = computeHealthCredibility({ BATT_TERM_COEFF_OK: "1", BATT_TERM_TABLE_MATCH: "exact_model", BATT_TERM_VBAT_SRC: "votable", BATT_RAW_SOH: "96.5", BATT_RAW_SOH_CAPPED: "0", BATT_QMAX_MAH: "5800", CSV_EST_SAMPLES: "4" });
checkEq("V360 F03 grade A", v360HcA.grade, "A");
check("V360 F03 A basis badge", v360HcA.basis.some(function (x) { return x.text === "设备树补偿表精确匹配"; }));
var v360HcB1 = computeHealthCredibility({ BATT_TERM_COEFF_OK: "1", BATT_TERM_TABLE_MATCH: "consensus_fallback", BATT_TERM_VBAT_SRC: "sysfs", BATT_RAW_SOH: "94", BATT_QMAX_MAH: "5800", CSV_EST_SAMPLES: "2" });
checkEq("V360 F03 grade B fallback table", v360HcB1.grade, "B");
var v360HcB2 = computeHealthCredibility({ BATT_TERM_COEFF_OK: "1", BATT_TERM_TABLE_MATCH: "exact_model", BATT_TERM_VBAT_SRC: "votable", BATT_RAW_SOH: "96", BATT_RAW_SOH_CAPPED: "1", BATT_QMAX_MAH: "5800", CSV_EST_SAMPLES: "2" });
checkEq("V360 F03 grade B capped", v360HcB2.grade, "B");
check("V360 F03 capped lower-bound badge", v360HcB2.limits.some(function (x) { return x.text === "表显封顶 100% 呈下界区间"; }));
var v360HcB3 = computeHealthCredibility({ BATT_TERM_COEFF_OK: "1", BATT_TERM_TABLE_MATCH: "exact_model", BATT_TERM_VBAT_SRC: "default_3100", BATT_RAW_SOH: "95", BATT_QMAX_MAH: "5800", CSV_EST_SAMPLES: "2" });
checkEq("V360 F03 grade B estimated source", v360HcB3.grade, "B");
var v360HcC = computeHealthCredibility({ BATT_TERM_COEFF_OK: "0" });
checkEq("V360 F03 grade C no coeff", v360HcC.grade, "C");
var v360HcMiss = computeHealthCredibility({ BATT_TERM_COEFF_OK: "1", BATT_TERM_TABLE_MATCH: "exact_model", BATT_TERM_VBAT_SRC: "sysfs", BATT_RAW_SOH: "95" });
check("V360 F03 missing qmax / csv badges",
  v360HcMiss.limits.some(function (x) { return x.text === "缺少 Qmax"; }) &&
  v360HcMiss.limits.some(function (x) { return x.text === "缺少有效 CSV 样本"; }));
check("V360 F03 share filename pattern", /^menghua-tempo-health-\d{8}-\d{4}\.png$/.test(healthShareFilename(new Date(2027, 0, 1, 9, 5).getTime())));
check("V360 F03 canvas share + bridge + download fallback toast",
  v360HcText.indexOf('createElement("canvas")') >= 0 &&
  v360HcText.indexOf("shareShellImageBase64") >= 0 &&
  v360HcText.indexOf("系统分享不可用，已改为下载 PNG") >= 0 &&
  v360HcText.indexOf('toDataURL("image/png")') >= 0);
check("V360 F03 bridge shareImage capability",
  v360BridgeText.indexOf("export function shareShellImageBase64") >= 0 &&
  v360BridgeText.indexOf("shareImage: false") >= 0 &&
  v360BridgeText.indexOf("f.shareImage = !!obj.shareImage") >= 0 &&
  v360BridgeText.indexOf("window.ksu.shareImageBase64") >= 0);

/* F05 多会话重叠 SOC 对比与书签 */
check("V360 F05 comparable rows >= 20 only",
  isComparableSession({ rows: 20 }) === true && isComparableSession({ rows: 19 }) === false && isComparableSession(null) === false);
var v360OvRange = computeOverlapRange([{ startSoc: 10, endSoc: 60 }, { startSoc: 30, endSoc: 90 }]);
check("V360 F05 overlap range max/min", v360OvRange.ok && v360OvRange.startSoc === 30 && v360OvRange.endSoc === 60);
check("V360 F05 overlap none", computeOverlapRange([{ startSoc: 10, endSoc: 20 }, { startSoc: 40, endSoc: 60 }]).ok === false);
check("V360 F05 overlap requires 2 sessions", computeOverlapRange([{ startSoc: 10, endSoc: 60 }]).ok === false);
check("V360 F05 session soc range", sessionSocRange([{ soc: 40 }, { soc: 12 }, { soc: 88 }]).startSoc === 12 && sessionSocRange([{ soc: 40 }, { soc: 12 }, { soc: 88 }]).endSoc === 88);
var v360CmpPts = clipPointsToSoc([{ soc: 10, power: 10 }, { soc: 30, power: 30 }, { soc: 70, power: 70 }], 20, 60);
check("V360 F05 clip points to overlap", v360CmpPts.length === 1 && v360CmpPts[0].soc === 30);
check("V360 F05 metric value vbat volts", compareMetricValue({ power: 45.2, temp: 38.2, vbat: 4320 }, "vbat") === 4.32);
var v360Bms = parseBookmarks({ BOOKMARK_COUNT: "2", BOOKMARK_1: "1700000000|62|proto_switch|UFCS->PPS", BOOKMARK_2: "1700000100|80|cv_taper|taper" });
check("V360 F05 parse bookmarks", v360Bms.length === 2 && v360Bms[0].soc === 62 && v360Bms[0].kind === "proto_switch" && v360Bms[0].detail === "UFCS->PPS");
check("V360 F05 bookmark kind labels",
  bookmarkKindLabel("proto_switch") === "协议切换" && bookmarkKindLabel("thermal_derate") === "温控降流" &&
  bookmarkKindLabel("cv_taper") === "CV 拐点" && bookmarkKindLabel("charge_limit") === "停充" &&
  bookmarkKindLabel("weird") === "weird");
check("V360 F05 sessions note/bookmark hooks",
  v360SessionsText.indexOf("csv_note_set") >= 0 &&
  v360SessionsText.indexOf("USER_NOTE") >= 0 &&
  v360SessionsText.indexOf("renderCsvBookmarks") >= 0 &&
  v360PureText.indexOf("BOOKMARK_") >= 0);
check("V360 F05 csv-compare svg hidden attribute API",
  v360CmpText.indexOf('svg.setAttribute("hidden", "")') >= 0 &&
  v360CmpText.indexOf('svg.removeAttribute("hidden")') >= 0 &&
  !/\bsvg\.hidden\s*=/.test(v360CmpText));
check("V360 F05 csv-compare no native select",
  v360CmpText.indexOf('createElement("select")') < 0 && v360CmpText.indexOf("<select") < 0);

/* F08 临时策略卡 */
check("V360 F08 temp session items parse", parseTempSessionItems("temp_full,proto_ufcs,charge_limit_hold, ,temp_full").length === 3);
check("V360 F08 temp session labels",
  tempSessionItemLabel("temp_full") === "临时充满" &&
  tempSessionItemLabel("charge_limit_hold") === "停充保持" &&
  tempSessionItemLabel("app_charge_bypass") === "应用旁路" &&
  tempSessionItemLabel("proto_ufcs") === "临时协议 · 仅 UFCS" &&
  tempSessionItemLabel("unknown_x") === "unknown_x");
check("V360 F08 temp-session module contract",
  v360TempText.indexOf('sh("temp_session_clear")') >= 0 &&
  v360TempText.indexOf("TEMP_SESSION_ACTIVE") >= 0 &&
  v360TempText.indexOf("CLEARED_ITEMS") >= 0 &&
  v360TempText.indexOf("REMAINING_ITEMS") >= 0 &&
  v360TempText.indexOf('data-slot="temp-session-card"') >= 0);

/* N06 存储统计 */
check("V360 N06 byte formatting",
  formatStorageBytes(512) === "512 B" && formatStorageBytes(2048) === "2.0 KB" &&
  formatStorageBytes(1048576) === "1.0 MB" && formatStorageBytes(-1) === "—");
check("V360 N06 budget percent clamp",
  storageBudgetPercent(20 * 1024 * 1024, 20) === 100 &&
  storageBudgetPercent(40 * 1024 * 1024, 20) === 100 &&
  storageBudgetPercent(0, 20) === 0 &&
  storageBudgetPercent(1024 * 1024, 0) === 0);
check("V360 N06 storage module contract",
  v360StorageText.indexOf('sh("storage_stats")') >= 0 &&
  v360StorageText.indexOf('sh("storage_prune")') >= 0 &&
  v360StorageText.indexOf("openModal(") >= 0 &&
  v360StorageText.indexOf("OVER_BUDGET") >= 0);
check("V360 N06 FORM_FIELDS budget keys",
  !!formMap.CSV_MAX_FILES && formMap.CSV_MAX_FILES[1] === "inCsvMaxFiles" && formMap.CSV_MAX_FILES[4] === 60 &&
  !!formMap.LOG_BUDGET_MB && formMap.LOG_BUDGET_MB[1] === "inLogBudgetMb" && formMap.LOG_BUDGET_MB[4] === 20);
check("V360 N06 FORM_LIMITS budget ranges",
  tuningText.indexOf("CSV_MAX_FILES: { min: 10, max: 500 }") >= 0 &&
  tuningText.indexOf("LOG_BUDGET_MB: { min: 5, max: 200 }") >= 0);
check("V360 N06 registry budget settings",
  !!getSettingMeta("CSV_MAX_FILES") && getSettingMeta("CSV_MAX_FILES").pageId === "diag:logs" &&
  getSettingMeta("CSV_MAX_FILES").targetElId === "inCsvMaxFiles" &&
  !!getSettingMeta("LOG_BUDGET_MB") && getSettingMeta("LOG_BUDGET_MB").targetElId === "inLogBudgetMb");
check("V360 N06 ERR_MAP new codes", constText.indexOf("note_too_long:") >= 0 && constText.indexOf("storage_busy:") >= 0);

/* 静态 DOM 挂载与主循环接线 */
var v360Ids = [
  "csvCompareOpenBtn", "csvCompareSheet", "csvCompareOptions", "csvCompareRunBtn", "csvCompareModal",
  "csvCompareClose", "csvCompareSvg", "csvCompareEmpty", "csvCompareLegend", "csvBookmarks",
  "csvNoteInput", "csvNoteSaveBtn", "storageCard", "storageCsvStat", "storageLogStat",
  "storageExportStat", "storageTotalStat", "storageBudgetBar", "storageBudgetFill", "storageBudgetTip",
  "storageRefreshBtn", "storagePruneBtn", "inCsvMaxFiles", "inLogBudgetMb"
];
for (var v360i = 0; v360i < v360Ids.length; v360i++) {
  check("V360 index.html has id " + v360Ids[v360i], htmlText.indexOf('id="' + v360Ids[v360i] + '"') >= 0);
}
check("V360 index.html mounts all four reserved slots unhidden-able",
  htmlText.indexOf('data-slot="reason-timeline"') >= 0 &&
  htmlText.indexOf('data-slot="health-model-basis"') >= 0 &&
  htmlText.indexOf('data-slot="health-share-image"') >= 0 &&
  htmlText.indexOf('data-slot="temp-session-card"') >= 0);
check("V360 main.js wires new modules",
  mainJsText.indexOf("bindCsvCompare();") >= 0 &&
  mainJsText.indexOf("bindStorage();") >= 0 &&
  mainJsText.indexOf('onEl("csvNoteSaveBtn", "click", saveCsvNote)') >= 0 &&
  mainJsText.indexOf("csvCompareSheet: closeCompareSheet") >= 0 &&
  mainJsText.indexOf("csvCompareModal: closeCompareModal") >= 0);
check("V360 overview mounts timeline and temp-session",
  v360OvText.indexOf("maybeRefreshReasonTimeline(d)") >= 0 && v360OvText.indexOf("renderTempSessionCard(d)") >= 0);

/* ================= V3.6.0 W2-B（F01 / F04 / F06 / F09 / F12） ================= */
check("V360 W2B F01 parseConfPairList parses pairs",
  parseConfPairList(["THERMAL_TARGET=480", "bad", "CHARGE_ENABLE=1"]).length === 2 &&
  parseConfPairList(["THERMAL_TARGET=480"])[0].key === "THERMAL_TARGET" &&
  parseConfPairList(["THERMAL_TARGET=480"])[0].value === "480");
check("V360 W2B F01 buildConfDiffItems labels and values",
  (function () {
    var items = buildConfDiffItems(["THERMAL_TARGET=480"], { THERMAL_TARGET: 500 }, FORM_FIELDS, getSettingMeta);
    return items.length === 1 && items[0].label === getSettingMeta("THERMAL_TARGET").title &&
      items[0].oldText.indexOf("50") === 0 && items[0].newText.indexOf("48") === 0;
  })());
check("V360 W2B F01 parseConfTxnInfo",
  (function () {
    var info = parseConfTxnInfo({ HAS_TXN: "1", TXN_EPOCH: "1700000000", TXN_COUNT: "2", TXN_CONFLICT: "1", CONFLICT_KEYS: "A_KEY,B_KEY", TXN_1: "A_KEY|1|2", TXN_2: "B_KEY|old|new|with|pipe" });
    return info.hasTxn === true && info.count === 2 && info.conflict === true &&
      info.conflictKeys.length === 2 && info.items[0].old === "1" && info.items[0].new === "2" &&
      info.items[1].new === "new|with|pipe";
  })());
check("V360 W2B F01 no txn empty state", parseConfTxnInfo({ HAS_TXN: "0", TXN_COUNT: "0" }).hasTxn === false);

check("V360 W2B F04 ownership owner labels",
  ownershipOwnerLabel("tempo") === "本模块" && ownershipOwnerLabel("module") === "本模块" &&
  ownershipOwnerLabel("builtin") === "内置" && ownershipOwnerLabel("external:foo") === "外部 (foo)" &&
  ownershipOwnerLabel("external:") === "外部模块" && ownershipOwnerLabel("stock") === "原厂" &&
  ownershipOwnerLabel("factory") === "原厂" && ownershipOwnerLabel("none") === "未接管" &&
  ownershipOwnerLabel("") === "未接管");
check("V360 W2B F04 ownership state 7 observed",
  ownershipState({ observed: "ok" }).tone === "ok" && ownershipState({ observed: "idle" }).tone === "muted" &&
  ownershipState({ observed: "off" }).tone === "muted" && ownershipState({ observed: "deferred" }).tone === "info" &&
  ownershipState({ observed: "degraded" }).tone === "warn" && ownershipState({ observed: "conflict" }).tone === "danger" &&
  ownershipState({ observed: "unknown" }).text === "未知");
check("V360 W2B F04 ownership cleanup/restore warnings",
  ownershipState({ observed: "degraded", cleanupPending: true }).text === "降级" &&
  ownershipState({ observed: "degraded", cleanupPending: true }).tone === "warn" &&
  ownershipState({ observed: "degraded", cleanupPending: true }).warnings.indexOf("待清理") >= 0 &&
  ownershipState({ observed: "ok", restoreUnconfirmed: true }).text === "已接管" &&
  ownershipState({ observed: "ok", restoreUnconfirmed: true }).warnings.indexOf("还原未确认") >= 0 &&
  ownershipState({ observed: "conflict", restoreUnconfirmed: true }).tone === "danger");
check("V360 W2B F04 parseOwnershipKv 8 fields",
  (function () {
    var data = parseOwnershipKv({ OWN_COUNT: "2", OWN_1: "zram|1|1|ok|0|0|tempo|note", OWN_2: "touch|1|0|deferred|1|1|external:foo|a|b" });
    return data.count === 2 && data.items[0].owner === "tempo" && data.items[0].note === "note" &&
      data.items[1].cleanupPending === true && data.items[1].restoreUnconfirmed === true && data.items[1].note === "a|b";
  })());
check("V360 W2B F04 ownership targets cover 8 ids",
  OWNERSHIP_IDS.length === 8 && OWNERSHIP_IDS.every(function (id) { return !!OWNERSHIP_TARGETS[id] && !!OWNERSHIP_NAMES[id]; }));

check("V360 W2B F06 parsePreflightKv",
  (function () {
    var data = parsePreflightKv({ PF_READY: "1", PF_WARN_COUNT: "0", PF_ITEM_COUNT: "2", PF_ITEM_1: "conf|ok|配置|正常", PF_ITEM_2: "rules|warn|规则|2 条待确认|附注" });
    var sum = preflightSummary({ PF_READY: "1", PF_WARN_COUNT: "0", PF_ITEM_COUNT: "2", PF_ITEM_1: "conf|ok|配置|正常", PF_ITEM_2: "rules|warn|规则|2 条待确认" });
    return data.count === 2 && data.items[1].detail === "2 条待确认|附注" && sum.text === "2 项就绪" && sum.tone === "ok" &&
      preflightSummary({ PF_READY: "0", PF_WARN_COUNT: "3", PF_ITEM_COUNT: "7" }).text === "存在 3 项提醒" &&
      preflightSummary(null).text === "未检测";
  })());

check("V360 W2B F09 mergeAppRules union by package",
  (function () {
    var merged = mergeAppRules(
      [{ pkg: "com.a", rate: 360 }, { pkg: "com.b", rate: 120 }],
      [{ pkg: "com.b", profile: "gentle" }, { pkg: "com.c", profile: "cap" }],
      { "com.a": "应用A" }
    );
    return merged.length === 3 && merged[0].pkg === "com.a" && merged[0].name === "应用A" &&
      merged[0].touchRate === 360 && merged[0].chargeProfile === null &&
      merged[1].touchRate === 120 && merged[1].chargeProfile === "gentle" &&
      merged[2].touchRate === null && merged[2].chargeProfile === "cap";
  })());
check("V360 W2B F09 parse rule kv + validateTouchRate",
  (function () {
    var t = parseTouchRulesKv({ RULE_COUNT: "1", RULE_1_PKG: "com.a", RULE_1_RATE: "240" });
    var c = parseAppChargeRulesKv({ RULE_COUNT: "1", RULE_1_PKG: "com.a", RULE_1_PROFILE: "bypass" });
    return t.length === 1 && t[0].rate === 240 && c.length === 1 && c[0].profile === "bypass" &&
      validateTouchRate("360") === 360 && validateTouchRate("59") === null &&
      validateTouchRate("1001") === null && validateTouchRate("abc") === null && validateTouchRate("120.5") === null;
  })());
check("V360 W2B F09 charge labels", awChargeLabel("cap") === "强力限流" && awChargeLabel("gentle") === "温和控温" && awChargeLabel(null) === "不设");
check("V360 W2B F09 workbench options",
  TOUCH_RATE_PRESETS.join(",") === "120,240,360" && AW_CHARGE_OPTIONS.join(",") === "gentle,cap,bypass");

check("V360 W2B F12 utf8ByteLength", utf8ByteLength("abc") === 3 && utf8ByteLength("中") === 3 && utf8ByteLength("😀") === 4 && utf8ByteLength("") === 0);
check("V360 W2B F12 truncateReproNote dual limit (chars<=1500 & bytes<=1800)",
  (function () {
    var long = new Array(2001).join("汉");
    var r = truncateReproNote(long, BUNDLE_REPRO_MAX_CHARS, BUNDLE_REPRO_MAX_BYTES);
    return r.truncated === true && r.chars === 600 && r.bytes === 1800 && utf8ByteLength(r.text) === 1800;
  })());
check("V360 W2B F12 truncateReproNote char limit for ASCII",
  (function () {
    var r = truncateReproNote(new Array(1601).join("a"), BUNDLE_REPRO_MAX_CHARS, BUNDLE_REPRO_MAX_BYTES);
    return r.truncated === true && r.chars === 1500 && r.bytes === 1500;
  })());
check("V360 W2B F12 truncateReproNote no split multibyte",
  (function () {
    var r = truncateReproNote("ab中中", 4, 6);
    return r.truncated === true && r.text === "ab中" && r.bytes === 5 && r.chars === 3;
  })());
check("V360 W2B F12 buildReproNote + base64",
  (function () {
    var note = buildReproNote({ symptom: "功率跳变", charger: "", dtbo: "否" });
    return note.indexOf("问题现象与复现步骤：功率跳变") === 0 && note.indexOf("充电器/线材型号") < 0 &&
      note.indexOf("是否修改 DTBO：否") > 0 &&
      encodeUtf8Base64("功率") === "5Yqf546H" && encodeUtf8Base64("a") === "YQ==" && encodeUtf8Base64("") === "";
  })());
check("V360 W2B F12 parseBundlePreviewKv + redact rules",
  (function () {
    var data = parseBundlePreviewKv({ PREVIEW_FILES: "3", PREVIEW_EST_BYTES: "2048", PREVIEW_CSV_COUNT: "1", PREVIEW_REDACT_RULES: "serial,imei,mac,ipv4,pkg", PREVIEW_ITEM_1: "conf/menghua_tempo.conf|120|config", PREVIEW_ITEM_2: "logs/a.log|88|log" });
    return data.files === 3 && data.estBytes === 2048 && data.csvCount === 1 && data.items.length === 2 &&
      data.items[0].path === "conf/menghua_tempo.conf" && data.items[0].category === "config" &&
      data.redactRules.join(",") === "序列号,IMEI,MAC,IPv4,第三方包名" &&
      parseRedactRules("6").join(",") === "6 条脱敏规则" &&
      parseRedactRules("serialno,battery_sn,imei,mac,ipv4,third_party_pkgs").join(",") === "序列号,电池 SN,IMEI,MAC,IPv4,第三方包名";
  })());

/* W2-B 静态红线与挂载断言 */
var w2bHtmlIds = ["ownershipCard", "ownershipBadge", "ownershipRefreshBtn", "ownershipList",
  "confUndoRow", "confUndoInfo", "confUndoBtn", "confDiffSheet", "confDiffList", "confDiffSkip", "confDiffConfirm",
  "preflightCard", "preflightBadge", "preflightRefreshBtn", "preflightList",
  "appWorkbenchCard", "appWorkbenchCount", "appWorkbenchAddBtn", "appWorkbenchRefreshBtn", "appWorkbenchList", "inAppWorkbenchPkg",
  "appWorkbenchSheet", "awSheetTitle", "awSheetPkg", "awTouchRates", "awTouchCustom", "awChargeProfiles", "awSaveBtn",
  "bundleCsvToggle", "bundlePreviewBtn", "bundlePreviewSummary", "bundlePreviewRedact", "bundlePreviewList",
  "bundleReproSymptom", "bundleReproCharger", "bundleReproDtbo", "bundleReproCount"];
for (var w2bi = 0; w2bi < w2bHtmlIds.length; w2bi++) {
  check("V360 W2B index.html has id " + w2bHtmlIds[w2bi], htmlText.indexOf('id="' + w2bHtmlIds[w2bi] + '"') >= 0);
}
check("V360 W2B index.html mounts app_workbench subpage and entry",
  htmlText.indexOf('data-subpage="features:app_workbench"') >= 0 &&
  htmlText.indexOf('data-open-subpage="features:app_workbench"') >= 0 &&
  htmlText.indexOf('data-slot="bundle-preview"') >= 0);
check("V360 W2B registry registers app_workbench",
  !!getPageMeta("features:app_workbench") && getPageMeta("features:app_workbench").ready === true);
check("V360 W2B ERR_MAP new codes", constText.indexOf("no_txn:") >= 0 && constText.indexOf("undo_conflict:") >= 0 && constText.indexOf("invalid_repro_note:") >= 0);
check("V360 W2B main.js wires governance/workbench/bundle-preview",
  mainJsText.indexOf("bindGovernance({ jumpToCard: jumpToCard })") >= 0 &&
  mainJsText.indexOf("bindAppWorkbench();") >= 0 &&
  mainJsText.indexOf("bindBundlePreview();") >= 0 &&
  mainJsText.indexOf("requestConfSave(pairs, function () {") >= 0 &&
  mainJsText.indexOf("hooks.refreshConfTxn = refreshConfTxn;") >= 0);
check("V360 W2B touch.js quiet picker close",
  touchJsText.indexOf("closeAppPickerQuiet") >= 0 && touchJsText.indexOf('layerBackDropQuiet("appPicker")') >= 0);
check("V360 W2B diag.js export args",
  diagText.indexOf("getBundleExportArgs()") >= 0 && diagText.indexOf('shArgs(["diag_bundle"].concat(exportArgs))') >= 0);
check("V360 W2B new modules exist and have zero innerHTML",
  ["governance.js", "app-workbench.js", "bundle-preview.js", "v360-w2-pure.js"].every(function (f) {
    var p = join(jsDir, f);
    return existsSync(p) && readFileSync(p, "utf8").indexOf("inner" + "HTML") < 0;
  }));

/* ================= V3.6.0 W3-B（F13 / UX-V360-03 / OPT-V360-02） ================= */
check("V360 W3B F13 FORM_FIELDS NIGHT_HOLD_SOC",
  !!formMap.NIGHT_HOLD_SOC && formMap.NIGHT_HOLD_SOC[1] === "inNightHoldSoc" && formMap.NIGHT_HOLD_SOC[4] === 0);
check("V360 W3B F13 index.html night hold controls & guidance",
  htmlText.indexOf('id="inNightHoldSoc"') >= 0 &&
  htmlText.indexOf('id="nightHoldGroup"') >= 0 &&
  htmlText.indexOf('data-night-hold="0"') >= 0 &&
  htmlText.indexOf('data-night-hold="80"') >= 0 &&
  htmlText.indexOf("80%（推荐）") >= 0 &&
  htmlText.indexOf('id="nightHoldTip"') >= 0 &&
  htmlText.indexOf("设为 80% 时，夜间时段内充至 80% 自动暂停养电池；建议将结束时间设为早于起床闹钟 30–45 分钟（如 07:30 起床设 06:50），到点自动放开充满 100%。") >= 0);
check("V360 W3B F13 registry night hold metadata & search",
  !!getSettingMeta("NIGHT_HOLD_SOC") &&
  getSettingMeta("NIGHT_HOLD_SOC").pageId === "charging:night" &&
  getSettingMeta("NIGHT_HOLD_SOC").targetElId === "inNightHoldSoc" &&
  getSettingMeta("NIGHT_HOLD_SOC").title === "夜间暂缓停充阈值" &&
  getSettingMeta("NIGHT_HOLD_SOC").unit === "%" &&
  searchRegistry("夜间停充").some(function (x) { return x.confKey === "NIGHT_HOLD_SOC" && x.pageId === "charging:night"; }) &&
  searchRegistry("定时充满").some(function (x) { return x.pageId === "charging:night"; }) &&
  searchRegistry("起床充满").some(function (x) { return x.pageId === "charging:night"; }) &&
  !!(getPageMeta("charging:night") && getPageMeta("charging:night").keywords.indexOf("起床充满") >= 0));
check("V360 W3B F13 tuning validation & chip wiring present",
  tuningText.indexOf("NIGHT_HOLD_SOC: { min: 0, max: 95 }") >= 0 &&
  tuningText.indexOf("nightHoldSocError(") >= 0 &&
  tuningText.indexOf("nightHoldGroup") >= 0 &&
  tuningText.indexOf("data-night-hold") >= 0 &&
  strategyText.indexOf("NIGHT_HOLD_SOC - CHARGE_LIMIT_HYST ≥ 60") >= 0);
checkEq("V360 W3B F13 nightHoldSocError 0 off", nightHoldSocError(0, 3), "");
checkEq("V360 W3B F13 nightHoldSocError 70/10 ok", nightHoldSocError(70, 10), "");
checkEq("V360 W3B F13 nightHoldSocError 80/3 ok", nightHoldSocError(80, 3), "");
check("V360 W3B F13 nightHoldSocError rejects 1..69, >95 and non-int",
  nightHoldSocError(1, 3).indexOf("0（关闭）或 70–95%") >= 0 &&
  nightHoldSocError(69, 3).indexOf("0（关闭）或 70–95%") >= 0 &&
  nightHoldSocError(96, 3).indexOf("0（关闭）或 70–95%") >= 0 &&
  nightHoldSocError(80.5, 3).indexOf("整数") >= 0);
check("V360 W3B F13 nightHoldSocError cross-key >= 60",
  nightHoldSocError(70, 11).indexOf("≥ 60") >= 0 &&
  nightHoldSocError(71, 12).indexOf("≥ 60") >= 0);
var nhSummaryAct = formatNightWindowSummary({
  CFG_NIGHT_MODE_ENABLE: "1", NIGHT_MODE_ACTIVE: "1",
  CFG_NIGHT_START_HM: "23:00", CFG_NIGHT_END_HM: "06:50",
  CFG_NIGHT_HOLD_SOC: "80", NIGHT_EFF_THERMAL_TARGET: "380", NIGHT_EFF_CAP_MAX: "0"
});
check("V360 W3B F13 formatNightWindowSummary active includes night hold tail",
  nhSummaryAct.state === "active" && nhSummaryAct.hint.indexOf("执行中") >= 0 &&
  nhSummaryAct.hint.indexOf("夜间停充 80%（06:50 放开充满）") >= 0);
var nhSummarySched = formatNightWindowSummary({
  CFG_NIGHT_MODE_ENABLE: "1", NIGHT_MODE_ACTIVE: "0",
  CFG_NIGHT_START_HM: "23:00", CFG_NIGHT_END_HM: "06:50", CFG_NIGHT_HOLD_SOC: "80"
});
check("V360 W3B F13 formatNightWindowSummary scheduled includes night hold tail",
  nhSummarySched.state === "scheduled" &&
  nhSummarySched.hint.indexOf("尚未到时") >= 0 &&
  nhSummarySched.hint.indexOf("夜间停充 80%（06:50 放开充满）") >= 0);
var nhSummaryOffHold = formatNightWindowSummary({
  CFG_NIGHT_MODE_ENABLE: "1", NIGHT_MODE_ACTIVE: "0",
  CFG_NIGHT_START_HM: "23:00", CFG_NIGHT_END_HM: "07:00", CFG_NIGHT_HOLD_SOC: "0"
});
check("V360 W3B F13 no night hold tail when disabled or out of range",
  nhSummaryOffHold.hint.indexOf("夜间停充") < 0 &&
  formatNightWindowSummary({ CFG_NIGHT_MODE_ENABLE: "1", NIGHT_MODE_ACTIVE: "0", CFG_NIGHT_HOLD_SOC: "69" }).hint.indexOf("夜间停充") < 0 &&
  formatNightWindowSummary({ CFG_NIGHT_MODE_ENABLE: "1", NIGHT_MODE_ACTIVE: "0", CFG_NIGHT_HOLD_SOC: "96" }).hint.indexOf("夜间停充") < 0);

/* UX-V360-03：停充防呆（含 全天停充关闭 + 仅夜间暂缓停充 组合与 PLC 旁路让渡） */
var nhOnlyState = resolveOverviewScenario({
  WIRED_ONLINE: "1", CFG_CHARGE_ENABLE: "1",
  CFG_CHARGE_LIMIT_ENABLE: "0", CFG_NIGHT_MODE_ENABLE: "1", CFG_NIGHT_HOLD_SOC: "80",
  CTL_PHASE: "charge_limit", EFF_CHARGE_LIMIT_SOURCE: "night_hold", NIGHT_HOLD_ACTIVE: "1",
  EFF_CHARGE_LIMIT_SOC: "80", CFG_NIGHT_END_HM: "06:50", CHARGE_LIMIT_ACT_MODE: "suspend_mmi", PACK_MW: "0"
});
check("V360 W3B UX night-hold-only (CFG_CHARGE_LIMIT_ENABLE=0) shows no-fault copy",
  nhOnlyState.scenario === "charge_limit" &&
  nhOnlyState.pillText === "夜间暂缓停充" &&
  nhOnlyState.kicker.indexOf("夜间暂缓停充：已达 80% 保护线（至 06:50 自动放开充满 · 非故障）") >= 0);
var nhOnlyPlc = resolveOverviewScenario({
  WIRED_ONLINE: "1", CFG_CHARGE_ENABLE: "1",
  CFG_CHARGE_LIMIT_ENABLE: "0", CFG_NIGHT_MODE_ENABLE: "1", CFG_NIGHT_HOLD_SOC: "80",
  CTL_PHASE: "charge_limit", EFF_CHARGE_LIMIT_SOURCE: "night_hold", NIGHT_HOLD_ACTIVE: "1",
  EFF_CHARGE_LIMIT_SOC: "80", CFG_NIGHT_END_HM: "06:50", CHARGE_LIMIT_ACT_MODE: "plc_passthrough", PACK_MW: "0"
});
check("V360 W3B UX night-hold-only compatible with plc_passthrough",
  nhOnlyPlc.scenario === "charge_limit" &&
  nhOnlyPlc.pillText === "夜间暂缓停充" &&
  nhOnlyPlc.kicker.indexOf("夜间暂缓停充：已达 80% 保护线（至 06:50 自动放开充满 · 非故障）") >= 0 &&
  nhOnlyPlc.kicker.indexOf("PLC 旁路供电") >= 0);
var nhOnlyReason = buildReasonItems({
  CFG_CHARGE_LIMIT_ENABLE: "0", CFG_NIGHT_MODE_ENABLE: "1", CFG_NIGHT_HOLD_SOC: "80",
  CTL_PHASE: "charge_limit", EFF_CHARGE_LIMIT_SOURCE: "night_hold", NIGHT_HOLD_ACTIVE: "1",
  EFF_CHARGE_LIMIT_SOC: "80", CFG_NIGHT_END_HM: "06:50", CHARGE_LIMIT_ACT_MODE: "suspend_mmi"
});
check("V360 W3B UX buildReasonItems night_hold without CFG_CHARGE_LIMIT_ENABLE",
  nhOnlyReason.some(function (x) {
    return x.key === "night_hold" && x.label === "夜间暂缓停充" &&
      x.detail.indexOf("80%") >= 0 && x.detail.indexOf("06:50") >= 0 && x.detail.indexOf("非故障") >= 0;
  }));
var nhOnlyHero = resolveHeroPrimaryReason({
  WIRED_ONLINE: "1", CFG_CHARGE_LIMIT_ENABLE: "0", CFG_NIGHT_MODE_ENABLE: "1", CFG_NIGHT_HOLD_SOC: "80",
  CTL_PHASE: "charge_limit", EFF_CHARGE_LIMIT_SOURCE: "night_hold", NIGHT_HOLD_ACTIVE: "1",
  EFF_CHARGE_LIMIT_SOC: "80", CFG_NIGHT_END_HM: "06:50", CHARGE_LIMIT_ACT_MODE: "suspend_mmi",
  LIMIT_CODE: "charge_limit", LIMIT_LEVEL: "warn", LIMIT_TEXT: "已达停充阈值"
});
check("V360 W3B UX resolveHeroPrimaryReason night_hold-only text & targetKey",
  nhOnlyHero.visible &&
  nhOnlyHero.targetKey === "night_hold" &&
  nhOnlyHero.text.indexOf("夜间暂缓停充：已达 80% 保护线（至 06:50 自动放开充满 · 非故障）") >= 0);
var guardSc = resolveOverviewScenario({
  WIRED_ONLINE: "1", CFG_CHARGE_ENABLE: "1",
  CHARGE_LIMIT_ACT_MODE: "suspend_mmi", CFG_CHARGE_LIMIT_SOC: "85", CFG_CHARGE_LIMIT_HYST: "4",
  EFF_CHARGE_LIMIT_SOC: "85", EFF_CHARGE_LIMIT_SOURCE: "charge_limit", PACK_MW: "0"
});
check("V360 W3B UX charge_limit guard copy with fallback & resume math",
  guardSc.scenario === "charge_limit" &&
  guardSc.pillText === "到量暂停充电" &&
  guardSc.kicker.indexOf("已达您设定的 85% 停充保护线（非故障）") >= 0 &&
  guardSc.kicker.indexOf("降至 81% 后恢复") >= 0);
var guardPlc = resolveOverviewScenario({
  WIRED_ONLINE: "1", CFG_CHARGE_ENABLE: "1",
  CHARGE_LIMIT_ACT_MODE: "plc_passthrough", CFG_CHARGE_LIMIT_SOC: "85", CFG_CHARGE_LIMIT_HYST: "4",
  EFF_CHARGE_LIMIT_SOC: "0", EFF_CHARGE_LIMIT_SOURCE: "charge_limit", PACK_MW: "0"
});
check("V360 W3B UX charge_limit PLC pill + 0 EFF SOC fallback",
  guardPlc.pillText === "旁路供电中" &&
  guardPlc.kicker.indexOf("已达您设定的 85% 停充保护线（非故障）") >= 0);
var guardHero = resolveHeroPrimaryReason({
  WIRED_ONLINE: "1", CHARGE_LIMIT_ACT_MODE: "suspend_mmi",
  CFG_CHARGE_LIMIT_SOC: "85", CFG_CHARGE_LIMIT_HYST: "4",
  EFF_CHARGE_LIMIT_SOC: "85", EFF_CHARGE_LIMIT_SOURCE: "charge_limit",
  LIMIT_CODE: "charge_limit", LIMIT_LEVEL: "warn", LIMIT_TEXT: "已达停充阈值"
});
check("V360 W3B UX resolveHeroPrimaryReason charge_limit guard text & targetKey",
  guardHero.visible && guardHero.targetKey === "charge_limit" &&
  guardHero.text.indexOf("已达您设定的 85% 停充保护线（非故障）") >= 0 &&
  mainJsText.indexOf("/limit|bypass|plc|suspend|temp_full/i") >= 0 &&
  mainJsText.indexOf("/night/i") >= 0);
check("V360 W3B UX effectiveChargeLimitInfo fallback chain",
  effectiveChargeLimitInfo({ EFF_CHARGE_LIMIT_SOC: "80" }).soc === 80 &&
  effectiveChargeLimitInfo({ CFG_CHARGE_LIMIT_SOC: "85" }).soc === 85 &&
  effectiveChargeLimitInfo({}).soc === 0 &&
  effectiveChargeLimitInfo({ NIGHT_HOLD_ACTIVE: "1", CFG_NIGHT_HOLD_SOC: "80" }).nightHold === true &&
  nightHoldLimitText({ EFF_CHARGE_LIMIT_SOC: "80", EFF_CHARGE_LIMIT_SOURCE: "night_hold", CFG_NIGHT_END_HM: "06:50" }).indexOf("80% 保护线（至 06:50 自动放开充满 · 非故障）") >= 0 &&
  chargeLimitGuardText({ EFF_CHARGE_LIMIT_SOC: "85" }) === "已达您设定的 85% 停充保护线（非故障）");
check("V360 W3B UX old 工具箱 self-reference cleared except historical name",
  strategyText.indexOf("已安全跳过工具箱重建") < 0 &&
  strategyText.indexOf("工具箱/调试强控") < 0 &&
  strategyText.indexOf("梦华萤律/调试强控") >= 0 &&
  htmlText.indexOf("原「梦华 Ace 5 Pro 工具箱」") >= 0 &&
  diagText.indexOf("原「梦华 Ace 5 Pro 工具箱」") >= 0);
check("V360 W3B UX tempSessionItemLabel night_hold",
  tempSessionItemLabel("night_hold") === "夜间暂缓停充保持");
var mmiZeroOfflineMock = resolveOverviewScenario({
  WIRED_ONLINE: "0", CFG_CHARGE_ENABLE: "1",
  CTL_PHASE: "charge_limit", NIGHT_HOLD_ACTIVE: "1", EFF_CHARGE_LIMIT_SOURCE: "night_hold",
  EFF_CHARGE_LIMIT_SOC: "80", CFG_NIGHT_END_HM: "06:50", CHARGE_LIMIT_ACT_MODE: "suspend_mmi", PACK_MW: "0"
});
check("V360 W3B UX mmi=0 wired_online=0 hold still stays in charge_limit scenario",
  mmiZeroOfflineMock.scenario === "charge_limit" && mmiZeroOfflineMock.pillText === "夜间暂缓停充");

/* OPT-V360-02：三路壳温 / ext_low_yield / MMI_BIND_MOUNTED */
check("V360 W3B OPT shell inject ext_low_yield state text",
  SHELL_INJECT_STATE_TEXT.ext_low_yield === "外部低温生效 · 自动让渡待命" &&
  constText.indexOf("ext_low_yield") >= 0);
check("V360 W3B OPT shellInjectNodeText tz count & fallback",
  shellInjectNodeText({ SHELL_INJECT_NODE_OK: "1", SHELL_INJECT_TZ_COUNT: "3" }) === "可用（3 路温区）" &&
  shellInjectNodeText({ SHELL_INJECT_NODE_OK: "1" }) === "节点可用" &&
  shellInjectNodeText({ SHELL_INJECT_NODE_OK: "0", SHELL_INJECT_TZ_COUNT: "3" }) === "节点不可用");
check("V360 W3B OPT shellInjectCard copy mentions 3 routes, 40C, 15C and Extreme GT AB",
  htmlText.indexOf("shell_back / front / frame") >= 0 &&
  htmlText.indexOf("外壳 ≥40°C 智能护航") >= 0 &&
  htmlText.indexOf("Extreme GT AB") >= 0 &&
  htmlText.indexOf("15°C 温差断充") >= 0);
check("V360 W3B OPT MMI_BIND_MOUNTED notice in overview",
  ovText.indexOf("MMI_BIND_MOUNTED") >= 0 &&
  ovText.indexOf("检测到 mmi_charging_enable 被外部模块（如 Extreme GT AB 锁频开关）只读挂载遮蔽：游戏 PLC 旁路下仍可正常让渡，日常非旁路待机将暂时无法暂停充电。") >= 0 &&
  ovText.indexOf("CFG_NIGHT_HOLD_SOC") >= 0);

/* 工作区现场保护：3 处 FAQ 未提交文案 + 3 处 ?v=30600 原样保留 */
check("V360 W3B preserves uncommitted FAQ copy and 3 cache-busting queries",
  htmlText.indexOf("到达阈值后按所选模式停充（建议关闭系统设置中的「智能充电保护 / 自定义充电上限」，避免被系统提前在 80% 截停）；回差用于避免阈值附近抖动。") >= 0 &&
  htmlText.indexOf("游戏 PLC 旁路激活时保留旁路，日常待机则安全暂停充电") >= 0 &&
  htmlText.indexOf("复用触控通道零常驻轮询；检测到系统游戏助手 PLC 旁路时自动让位，非游戏应用也可按前后台自动控温、限流或暂停充电。") >= 0 &&
  htmlText.indexOf('href="style.css?v=30503"') >= 0 &&
  htmlText.indexOf('href="material.css?v=30503"') >= 0 &&
  htmlText.indexOf('src="app.js?v=30503"') >= 0 &&
  htmlText.split("?v=30503").length - 1 === 3);

/* ================= V3.5.3 Wave 4（W4-B：F07 / F10 / F05+） ================= */
var w4PurePath = join(jsDir, "v353-w4-pure.js");
var w4PureText = existsSync(w4PurePath) ? readFileSync(w4PurePath, "utf8") : "";
check("V353 W4B v353-w4-pure.js exists and has zero DOM/unsafe APIs",
  existsSync(w4PurePath) &&
  w4PureText.indexOf("inner" + "HTML") < 0 &&
  w4PureText.indexOf("outer" + "HTML") < 0 &&
  w4PureText.indexOf("insertAdjacent" + "HTML") < 0 &&
  w4PureText.indexOf("document.") < 0 &&
  w4PureText.indexOf("window.") < 0);

/* F07：runtime_stats 解析、零 fork 占比与挂载 */
var w4Rt = parseRuntimeStatsKv({
  BOOT_ID: "boot-abc",
  UPTIME_SEC: "3660",
  RT_COUNT: "5",
  RT_1: "service|1|101|40|0|2|主循环",
  RT_2: "charging|1|202|100|80|5|控充运行",
  RT_3: "touch|0|0|200|150|3|息屏待机",
  RT_4: "display_oc|1|303|50|40|7|高刷恢复",
  RT_5: "low_batt|0|0|30|25|0|native 静态策略已生效（零常驻进程）"
});
check("V353 W4B F07 parseRuntimeStatsKv five subsystems fixed order",
  w4Rt.rows.length === 5 && w4Rt.count === 5 && w4Rt.bootId === "boot-abc" && w4Rt.uptimeSec === 3660 &&
  w4Rt.rows.map(function (r) { return r.id; }).join(",") === RUNTIME_SUBSYSTEMS.join(",") &&
  w4Rt.rows[0].label === "主守护（epoll）" && w4Rt.rows[2].label === "触控与前台感知循环" &&
  w4Rt.rows[4].label === "低电防省电守护" &&
  !!RUNTIME_SUBSYSTEM_META.display_oc);
check("V353 W4B F07 parseRuntimeStatsKv row fields",
  w4Rt.rows[0].running === true && w4Rt.rows[0].pid === 101 &&
  w4Rt.rows[0].metricA === 40 && w4Rt.rows[0].metricB === 0 && w4Rt.rows[0].metricC === 2 &&
  w4Rt.rows[0].note === "主循环" &&
  w4Rt.rows[3].metricA === 50 && w4Rt.rows[3].metricB === 40 && w4Rt.rows[3].metricC === 7 &&
  w4Rt.rows[4].note === "native 静态策略已生效（零常驻进程）");
checkEq("V353 W4B F07 computeZeroForkPct aggregates rows", computeZeroForkPct(w4Rt.rows), 70);
checkEq("V353 W4B F07 computeZeroForkPct clamp high", computeZeroForkPct([{ metricA: 10, metricB: 20 }]), 100);
checkEq("V353 W4B F07 computeZeroForkPct zero total", computeZeroForkPct([{ metricA: 0, metricB: 5 }]), 0);
checkEq("V353 W4B F07 formatUptimeCompact 3660", formatUptimeCompact(3660), "1h 1m");
check("V353 W4B F07 formatUptimeCompact variants",
  formatUptimeCompact(0) === "0m" && formatUptimeCompact(15) === "15s" &&
  formatUptimeCompact(90000) === "25h 0m" && formatUptimeCompact("bad") === "0m");
checkEq("V353 W4B F07 runtimeBadgeText", runtimeBadgeText(w4Rt), "开机 1h 1m · 省开销 70%");
var w4RtShort = parseRuntimeStatsKv({ RT_COUNT: "2", RT_1: "charging|0", RT_2: "mystery|1|9|1|2|3|n" });
check("V353 W4B F07 parseRuntimeStatsKv short row & unknown id degrade",
  w4RtShort.rows.length === 2 && w4RtShort.rows[0].id === "charging" &&
  w4RtShort.rows[0].running === false && w4RtShort.rows[0].pid === 0 &&
  w4RtShort.rows[0].metricC === 0 && w4RtShort.rows[0].note === "" &&
  w4RtShort.rows[1].label === "mystery");
check("V353 W4B F07 parseRuntimeStatsKv empty kv",
  parseRuntimeStatsKv({}).rows.length === 0 && parseRuntimeStatsKv(null).uptimeSec === 0);

/* F10：compat_diff 解析、退化置顶、徽章与版本条 */
var w4DiffKv = {
  HAS_BASELINE: "1", HAS_DIFF: "1", OTA_PENDING_ACK: "1",
  PREV_BUILD: "ColorOS 15.0.0", CUR_BUILD: "ColorOS 16.0.0",
  PREV_KERNEL: "6.6.0-android15-8-g111 (6.6-android15-8)",
  CUR_KERNEL: "6.12.0-android16-6-g222 (6.12-android16-6)",
  REGRESSED_COUNT: "2", IMPROVED_COUNT: "1", CHANGED_COUNT: "2", UNCHANGED_COUNT: "7", DIFF_COUNT: "12",
  DIFF_1: "rom_build|regressed|ColorOS 15.0.0|ColorOS 16.0.0|OTA 后建议重新应用防超级省电策略",
  DIFF_2: "kernel_kmi|changed|6.6.0|6.12.0|",
  DIFF_3: "cvchg_ko|improved|kmi_mismatch|ok:abi10|",
  DIFF_4: "pps_55w|unchanged|hook_g_ready|hook_g_ready|",
  DIFF_5: "votables_core|unchanged|9/9:ok|9/9:ok|",
  DIFF_6: "mmi_plc|changed|mmi=1,plc=1|mmi=1,plc=0|",
  DIFF_7: "shell_tzs|unchanged|3:shell_back,shell_front,shell_frame|3:shell_back,shell_front,shell_frame|",
  DIFF_8: "dtbo_caps|regressed|pps5a=1,ufcs7a=1,oc=120|pps5a=0,ufcs7a=0,oc=120|建议补刷修改版 DTBO",
  DIFF_9: "batt_health_dt|unchanged|exact_model|exact_model|",
  DIFF_10: "zram_lz4kds|unchanged|lz4kds_active|lz4kds_active|",
  DIFF_11: "touch_chan|unchanged|hidl=1,xml24811=1|hidl=1,xml24811=1|",
  DIFF_12: "super_ps_xml|unchanged|policy_xml=1,backup=1|policy_xml=1,backup=1|"
};
var w4Diff = parseCompatDiffKv(w4DiffKv);
check("V353 W4B F10 parseCompatDiffKv 12 dimensions & counts",
  w4Diff.hasBaseline === true && w4Diff.hasDiff === true && w4Diff.otaPendingAck === true &&
  w4Diff.prevBuild === "ColorOS 15.0.0" && w4Diff.curBuild === "ColorOS 16.0.0" &&
  w4Diff.regressedCount === 2 && w4Diff.improvedCount === 1 &&
  w4Diff.changedCount === 2 && w4Diff.unchangedCount === 7 &&
  w4Diff.items.length === 12 &&
  COMPAT_DIMENSIONS.length === 12 &&
  w4Diff.items[0].label === "系统固件版本" && w4Diff.items[0].note.length > 0 &&
  COMPAT_DIMENSIONS[11].id === "super_ps_xml" && COMPAT_DIMENSIONS[11].label === "1% 防超级省电策略备份");
check("V353 W4B F10 parseCompatDiffKv regressed first, unchanged last",
  w4Diff.items[0].id === "rom_build" && w4Diff.items[0].status === "regressed" &&
  w4Diff.items[1].id === "dtbo_caps" && w4Diff.items[1].status === "regressed" &&
  w4Diff.items[2].id === "cvchg_ko" && w4Diff.items[2].status === "improved" &&
  w4Diff.items[3].status === "changed" && w4Diff.items[4].status === "changed" &&
  w4Diff.items[11].status === "unchanged");
check("V353 W4B F10 sortCompatDiffItems stable priority",
  sortCompatDiffItems([
    { id: "u", status: "unchanged" }, { id: "r", status: "regressed" },
    { id: "c", status: "changed" }, { id: "i", status: "improved" }
  ]).map(function (x) { return x.id; }).join("") === "ricu");
var w4DiffBadge = compatDiffBadge(w4Diff);
check("V353 W4B F10 compatDiffBadge regressed",
  w4DiffBadge.tone === "danger" && w4DiffBadge.text === "发现 2 项退化需留意" &&
  compatDiffShouldExpand(w4Diff) === true &&
  compatStatusLabel("regressed") === "退化" && compatStatusLabel("improved") === "改善" &&
  compatStatusLabel("changed") === "变化" && compatStatusLabel("unchanged") === "一致");
var w4DiffOk = compatDiffBadge({ hasBaseline: true, hasDiff: true, regressedCount: 0, improvedCount: 1, changedCount: 1 });
check("V353 W4B F10 compatDiffBadge ok no regression",
  w4DiffOk.tone === "ok" && w4DiffOk.text === "OTA 升级兼容无退化（变更 2 项）");
var w4DiffInfo = compatDiffBadge({ hasBaseline: true, hasDiff: false, regressedCount: 0 });
check("V353 W4B F10 compatDiffBadge baseline same",
  w4DiffInfo.tone === "info" && w4DiffInfo.text === "基线一致（12 项正常）");
var w4NoBase = parseCompatDiffKv({
  HAS_BASELINE: "0", HAS_DIFF: "0", DIFF_COUNT: "0",
  CUR_BUILD: "ColorOS 16.0.0", CUR_KERNEL: "6.12.0-android16-6-g222 (6.12-android16-6)"
});
check("V353 W4B F10 no-baseline single-sided version line",
  w4NoBase.items.length === 0 &&
  compatDiffBadge(w4NoBase).tone === "info" &&
  compatDiffBadge(w4NoBase).text === "已记录当前兼容基线（12 项）" &&
  compatVersionLine(w4NoBase) === "当前基线：ColorOS 16.0.0（6.12-android16-6）" &&
  compatVersionLine(w4NoBase).indexOf("旧基线") < 0 &&
  compatDiffShouldExpand(w4NoBase) === false);
check("V353 W4B F10 expand triggers",
  compatDiffShouldExpand({ hasDiff: false, otaPendingAck: true, regressedCount: 0 }) === true &&
  compatDiffShouldExpand({ hasDiff: false, otaPendingAck: false, regressedCount: 1 }) === true &&
  compatDiffShouldExpand({ hasDiff: false, otaPendingAck: false, regressedCount: 0 }) === false &&
  compatDiffShouldExpand({}) === false);
var w4VerLine = compatVersionLine(w4Diff);
check("V353 W4B F10 compatVersionLine old->cur with short kernel",
  w4VerLine.indexOf("旧基线：ColorOS 15.0.0（6.6-android15-8）") === 0 &&
  w4VerLine.indexOf(" → 当前：ColorOS 16.0.0（6.12-android16-6）") > 0);
check("V353 W4B F10 shortKernelLabel",
  shortKernelLabel("6.6.0-android15-8-g123 (6.6-android15-8)") === "6.6-android15-8" &&
  shortKernelLabel("") === "未知" &&
  shortKernelLabel(new Array(41).join("x")).length === 28 &&
  shortKernelLabel(new Array(41).join("x")).charAt(27) === "…");
check("V353 W4B F10 parseCompatDiffKv empty degrades",
  parseCompatDiffKv({}).items.length === 0 && parseCompatDiffKv(null).hasDiff === false);

/* F05+：CSVMETA 合并、月份提取、组合筛选与摘要 */
var w4D = function (y, mo, day) { return new Date(y, mo - 1, day, 12, 0, 0).getTime(); };
var w4Now = w4D(2026, 2, 15);
var w4Sessions = mergeCsvMetaLines([
  { name: "menghua_tempo-run-1.csv", rows: 50, tsMs: w4D(2026, 2, 14), peakTempC: 43.8 },
  { name: "menghua_tempo-run-2.csv", rows: 40, tsMs: w4D(2026, 2, 1), peakTempC: 40.1 },
  { name: "menghua_tempo-run-3.csv", rows: 30, tsMs: w4D(2026, 1, 20), peakTempC: 38.0 },
  { name: "menghua_tempo-run-4.csv", rows: 20, tsMs: w4D(2025, 12, 10), peakTempC: 36.5 },
  { name: "menghua_tempo-run-5.csv", rows: 10, tsMs: w4D(2025, 11, 10), peakTempC: 35.0 },
  { name: "menghua_tempo-run-legacy.csv", rows: 10, tsMs: 0, peakTempC: 0 }
], [
  "CSVMETA=menghua_tempo-run-1.csv|15|18|100|84.2|充电宝 室温测试",
  "CSVMETA=menghua_tempo-run-2.csv|8|20|90|55.5|PPS 实测",
  "CSVMETA=menghua_tempo-run-3.csv|14|5|80|120.0|",
  "CSVMETA=menghua_tempo-run-4.csv|13|10|70|100.0|VOOC 老线",
  "CSVMETA=menghua_tempo-run-5.csv|6|15|60|18.0|PD 充电"
]);
check("V353 W4B F05+ mergeCsvMetaLines attaches metadata",
  w4Sessions.length === 6 && w4Sessions[0].hasMeta === true &&
  w4Sessions[0].protoCode === 15 && w4Sessions[0].protoLabel === "UFCS" &&
  w4Sessions[0].startSoc === 18 && w4Sessions[0].endSoc === 100 &&
  w4Sessions[0].peakW === 84.2 && w4Sessions[0].userNote === "充电宝 室温测试" &&
  w4Sessions[1].protoLabel === "PPS" && w4Sessions[2].userNote === "" &&
  w4Sessions[5].hasMeta === false && w4Sessions[5].rows === 10 && w4Sessions[5].userNote === "");
check("V353 W4B F05+ parseCsvSessionLines backward compatible 5-column CSV",
  (function () {
    var leg = parseCsvSessionLines(["CSV=a.csv|10|4500|41.5|4.32", "CSV=b.csv|5"]);
    return leg.length === 2 && leg[0].rows === 10 && leg[0].estCapMah === 4500 &&
      leg[0].peakTempC === 41.5 && leg[0].peakVbatV === 4.32 &&
      leg[1].rows === 5 && leg[1].estCapMah === 0 && leg[0].hasMeta === false;
  })());
check("V353 W4B F05+ parseCsvSessionLines merges CSVMETA lines",
  (function () {
    var m = parseCsvSessionLines([
      "CSV=menghua_tempo-run-1700000000.csv|50|4500|43.8|4.4",
      "CSV=menghua_tempo-run-1700000001.csv|20",
      "CSVMETA=menghua_tempo-run-1700000000.csv|15|18|100|84.2|充电宝"
    ]);
    return m.length === 2 && m[0].hasMeta === true && m[0].protoCode === 15 &&
      m[0].protoLabel === "UFCS" && m[0].startSoc === 18 && m[0].endSoc === 100 &&
      m[0].peakW === 84.2 && m[0].userNote === "充电宝" &&
      m[1].hasMeta === false && m[1].rows === 20;
  })());
check("V353 W4B F05+ mergeCsvMetaLines defensive pipe note",
  (function () {
    var mm = mergeCsvMetaLines([{ name: "x.csv", rows: 1 }], ["CSVMETA=x.csv|8|10|90|50.0|a|b"]);
    return mm.length === 1 && mm[0].protoCode === 8 && mm[0].protoLabel === "PPS" &&
      mm[0].userNote === "a|b" && parseCsvMetaLines(["CSVMETA=x.csv|8|10|90|50.0|a|b"])["x.csv"].peakW === 50;
  })());
checkEq("V353 W4B F05+ sessionDateKey", sessionDateKey(w4Sessions[0]), "2026-02-14");
var w4Months = extractSessionMonths(w4Sessions, 6);
check("V353 W4B F05+ extractSessionMonths desc & count",
  w4Months.length === 4 &&
  w4Months[0].value === "month:2026-02" && w4Months[0].month === "2026-02" && w4Months[0].count === 2 &&
  w4Months[1].month === "2026-01" && w4Months[2].month === "2025-12" && w4Months[3].month === "2025-11");
checkEq("V353 W4B F05+ extractSessionMonths max limit", extractSessionMonths(w4Sessions, 2).length, 2);
var w4All = filterCsvSessions(w4Sessions, { range: "all", proto: "all", query: "" }, w4Now);
checkEq("V353 W4B F05+ filter all", w4All.length, 6);
var w4Range7 = filterCsvSessions(w4Sessions, { range: "7d", proto: "all", query: "" }, w4Now);
var w4Range30 = filterCsvSessions(w4Sessions, { range: "30d", proto: "all", query: "" }, w4Now);
check("V353 W4B F05+ filter 7d/30d windows",
  w4Range7.length === 1 && w4Range7[0].name === w4Sessions[0].name &&
  w4Range30.length === 3 && w4Range30[2].name === w4Sessions[2].name);
check("V353 W4B F05+ filter month",
  filterCsvSessions(w4Sessions, { range: "month:2026-01", proto: "all", query: "" }, w4Now).length === 1 &&
  filterCsvSessions(w4Sessions, { range: "month:2025-12", proto: "all", query: "" }, w4Now)[0].name === w4Sessions[3].name);
check("V353 W4B F05+ filter proto mappings",
  filterCsvSessions(w4Sessions, { range: "all", proto: "ufcs", query: "" }, w4Now).length === 1 &&
  filterCsvSessions(w4Sessions, { range: "all", proto: "pps", query: "" }, w4Now).length === 1 &&
  filterCsvSessions(w4Sessions, { range: "all", proto: "svooc", query: "" }, w4Now).length === 2 &&
  filterCsvSessions(w4Sessions, { range: "all", proto: "pd", query: "" }, w4Now).length === 1 &&
  filterCsvSessions(w4Sessions, { range: "all", proto: "qc", query: "" }, w4Now).length === 0);
check("V353 W4B F05+ filter query name/date/proto/note case-insensitive",
  filterCsvSessions(w4Sessions, { range: "all", proto: "all", query: "充电宝" }, w4Now).length === 1 &&
  filterCsvSessions(w4Sessions, { range: "all", proto: "all", query: "ppS" }, w4Now).length === 1 &&
  filterCsvSessions(w4Sessions, { range: "all", proto: "all", query: "01-20" }, w4Now)[0].name === w4Sessions[2].name &&
  filterCsvSessions(w4Sessions, { range: "all", proto: "all", query: "LEGACY" }, w4Now)[0].name === w4Sessions[5].name);
check("V353 W4B F05+ filter combined range+proto+query",
  filterCsvSessions(w4Sessions, { range: "30d", proto: "pps", query: "PPS" }, w4Now).length === 1 &&
  filterCsvSessions(w4Sessions, { range: "30d", proto: "ufcs", query: "PPS" }, w4Now).length === 0 &&
  filterCsvSessions(w4Sessions, { range: "7d", proto: "all", query: "" }, w4Now)[0].name === w4Sessions[0].name);
checkEq("V353 W4B F05+ csvSessionSummary meta",
  csvSessionSummary(w4Sessions[0]),
  "18% → 100% · 峰值 84.2W · 43.8°C · UFCS");
checkEq("V353 W4B F05+ csvSessionSummary fallback", csvSessionSummary(w4Sessions[5]), "10 条采样");
checkEq("V353 W4B F05+ csvFilterCountText", csvFilterCountText(3, 6), "匹配 3 / 共 6 份");
check("V353 W4B F05+ filter presets & reset",
  CSV_RANGE_PRESETS.length === 3 && CSV_PROTO_PRESETS.length === 5 &&
  (function () {
    var f = defaultCsvFilter();
    f.range = "7d"; f.proto = "ufcs"; f.query = "x";
    resetCsvFilter(f);
    return f.range === "all" && f.proto === "all" && f.query === "";
  })());

/* W4-B 静态挂载、接线与红线断言 */
var w4HtmlIds = [
  "runtimeStatsCard", "runtimeStatsBadge", "runtimeStatsRefreshBtn", "runtimeStatsList",
  "compatDiffCard", "compatDiffBadge", "compatDiffRefreshBtn", "compatDiffAckBtn",
  "compatDiffList", "compatVersionBar", "otaCompatLink",
  "csvFilterBar", "csvFilterSearch", "csvFilterRange", "csvFilterProto", "csvFilterCount",
  "csvCompareFilterBar", "csvCompareFilterSearch", "csvCompareFilterRange",
  "csvCompareFilterProto", "csvCompareFilterCount"
];
for (var w4i = 0; w4i < w4HtmlIds.length; w4i++) {
  check("V353 W4B index.html has id " + w4HtmlIds[w4i], htmlText.indexOf('id="' + w4HtmlIds[w4i] + '"') >= 0);
}
check("V353 W4B index.html mount order & no native date input",
  htmlText.indexOf('id="ownershipCard"') < htmlText.indexOf('id="runtimeStatsCard"') &&
  htmlText.indexOf('id="runtimeStatsCard"') < htmlText.indexOf('id="diagHookCard"') &&
  htmlText.indexOf('id="preflightCard"') < htmlText.indexOf('id="compatDiffCard"') &&
  htmlText.indexOf('id="compatDiffCard"') < htmlText.indexOf('id="updateCard"') &&
  htmlText.indexOf('id="csvFilterBar"') < htmlText.indexOf('id="csvOptions"') &&
  htmlText.indexOf('id="csvCompareFilterBar"') < htmlText.indexOf('id="csvCompareOptions"') &&
  htmlText.indexOf('id="otaCard"') < htmlText.indexOf('id="otaCompatLink"') &&
  htmlText.indexOf('type="date"') < 0);
var w4HooksMeta = getPageMeta("diag:hooks");
var w4UpdateMeta = getPageMeta("settings:update");
check("V353 W4B registry keywords & search",
  !!w4HooksMeta && !!w4UpdateMeta &&
  ["计数器", "唤醒", "跑电", "耗电", "零fork", "runtime"].every(function (k) { return w4HooksMeta.keywords.indexOf(k) >= 0; }) &&
  ["OTA差异", "兼容报告", "节点变化", "last_good_compat"].every(function (k) { return w4UpdateMeta.keywords.indexOf(k) >= 0; }) &&
  searchRegistry("零fork").some(function (x) { return x.id === "diag:hooks"; }) &&
  searchRegistry("OTA差异").some(function (x) { return x.id === "settings:update"; }));
var w4GovText = readFileSync(join(jsDir, "governance.js"), "utf8");
var w4MainText = readFileSync(join(jsDir, "main.js"), "utf8");
var w4OvText = readFileSync(join(jsDir, "overview.js"), "utf8");
var w4SessionsText = readFileSync(join(jsDir, "sessions.js"), "utf8");
var w4CompareText = readFileSync(join(jsDir, "csv-compare.js"), "utf8");
var w4StrategyText = readFileSync(join(jsDir, "strategy.js"), "utf8");
check("V353 W4B governance runtime_stats/compat_diff/ota_ack wiring",
  w4GovText.indexOf('sh("runtime_stats")') >= 0 &&
  w4GovText.indexOf('sh("compat_diff")') >= 0 &&
  w4GovText.indexOf('sh("ota_ack")') >= 0);
check("V353 W4B main/overview wiring",
  w4MainText.indexOf("refreshRuntimeStats();") >= 0 &&
  w4MainText.indexOf("refreshCompatDiff();") >= 0 &&
  w4MainText.indexOf("hooks.jumpToCard = jumpToCard;") >= 0 &&
  w4MainText.indexOf("bindCsvFilterBar();") >= 0 &&
  w4OvText.indexOf("otaCompatLink") >= 0 &&
  w4OvText.indexOf("hooks.jumpToCard") >= 0);
check("V353 W4B sessions/csv-compare/strategy wiring",
  w4SessionsText.indexOf("updateCsvSessionNote(detail.file, detail.userNote)") >= 0 &&
  w4SessionsText.indexOf("filterCsvSessions") >= 0 &&
  w4SessionsText.indexOf("renderCsvFilterControls") >= 0 &&
  w4CompareText.indexOf("filterCsvSessions") >= 0 &&
  w4CompareText.indexOf("bindCsvFilterEvents") >= 0 &&
  w4StrategyText.indexOf("mergeCsvMetaLines(list, arr)") >= 0);
check("V353 W4B style classes & badge wrap",
  [".rt-row", ".rt-metric", ".compat-row", ".compat-pill", ".csv-filter-bar", ".csv-filter-chips", ".csv-note-chip"].every(function (c) {
    return styleCss.indexOf(c) >= 0;
  }) &&
  styleCss.indexOf(".rt-badge") >= 0 && styleCss.indexOf(".compat-badge") >= 0 &&
  styleCss.indexOf("white-space: normal") >= 0);

/* ================= V3.6.0 Wave 5（W5-B：N03 能力台账 / B2 磁贴绑定） ================= */
var w5PurePath = join(jsDir, "v353-w5-pure.js");
var w5PureText = existsSync(w5PurePath) ? readFileSync(w5PurePath, "utf8") : "";
check("V360 W5B v353-w5-pure.js exists and has zero DOM/unsafe APIs",
  existsSync(w5PurePath) &&
  w5PureText.indexOf("inner" + "HTML") < 0 &&
  w5PureText.indexOf("outer" + "HTML") < 0 &&
  w5PureText.indexOf("insertAdjacent" + "HTML") < 0 &&
  w5PureText.indexOf("document.") < 0 &&
  w5PureText.indexOf("window.") < 0);

/* B2：快捷磁贴绑定新旧壳兼容 */
function w5TileValues(list) {
  return (list || []).map(function (x) { return x.value; }).join(",");
}
var w5TileBaseOrder = "bright_cap,preset:daily,preset:turbo,preset:gentle,preset:gaming";
var w5TileSix = resolveAvailableTileBindings({ tileChargeLimit: true });
check("V360 W5B B2 resolveAvailableTileBindings new APK inserts charge_limit at index 1",
  w5TileSix.length === 6 &&
  w5TileValues(w5TileSix) === "bright_cap,charge_limit,preset:daily,preset:turbo,preset:gentle,preset:gaming" &&
  w5TileSix[0].label === "亮屏快充开关" &&
  w5TileSix[1].label === "停充保护开关" &&
  w5TileSix[1].value === "charge_limit" &&
  w5TileSix[5].label === "边玩边充");
check("V360 W5B B2 resolveAvailableTileBindings old APK / missing stays 5 items",
  w5TileValues(resolveAvailableTileBindings({ tileChargeLimit: false })) === w5TileBaseOrder &&
  w5TileValues(resolveAvailableTileBindings({})) === w5TileBaseOrder &&
  w5TileValues(resolveAvailableTileBindings(null)) === w5TileBaseOrder &&
  w5TileValues(resolveAvailableTileBindings(undefined)) === w5TileBaseOrder &&
  w5TileValues(resolveAvailableTileBindings({ tileChargeLimit: "true" })) === w5TileBaseOrder &&
  resolveAvailableTileBindings({ tileChargeLimit: false }).every(function (x) { return x.value !== "charge_limit"; }));
check("V360 W5B B2 resolveAvailableTileBindings returns fresh objects",
  (function () {
    var a = resolveAvailableTileBindings({ tileChargeLimit: true });
    var b = resolveAvailableTileBindings({ tileChargeLimit: true });
    a[0].label = "mutated";
    return a !== b && a[0] !== b[0] && b[0].label === "亮屏快充开关" && b[1].label === "停充保护开关";
  })());
check("V360 W5B B2 tileBindingLabel covers 6 modes and rejects unknown",
  tileBindingLabel("bright_cap") === "亮屏快充开关" &&
  tileBindingLabel("charge_limit") === "停充保护开关" &&
  tileBindingLabel("preset:daily") === "日常均衡" &&
  tileBindingLabel("preset:turbo") === "极速快充" &&
  tileBindingLabel("preset:gentle") === "低温护电池" &&
  tileBindingLabel("preset:gaming") === "边玩边充" &&
  tileBindingLabel("bogus") === "" &&
  tileBindingLabel(null) === "" &&
  tileBindingLabel(undefined) === "");

/* N03：纯函数台账 */
var w5NotReady = evaluateCapabilityMatrix(null);
var w5NotReadyEmpty = evaluateCapabilityMatrix({});
check("V360 W5B N03 not-ready degrades to waiting state",
  w5NotReady.ready === false && w5NotReadyEmpty.ready === false &&
  w5NotReady.tier === "" && w5NotReady.tierBadge === "" &&
  w5NotReady.tierText === "等待状态同步…" &&
  w5NotReady.deviceLine === "等待状态同步…" &&
  w5NotReady.items.length === 0 && w5NotReadyEmpty.items.length === 0 &&
  evaluateCapabilityMatrix(null).ready === false &&
  evaluateCapabilityMatrix(undefined).ready === false);
check("V360 W5B N03 CAPABILITY_LEVEL_TEXT exact four levels",
  CAPABILITY_LEVEL_TEXT.verified === "真机深度支持" &&
  CAPABILITY_LEVEL_TEXT.probed === "通用探测可用" &&
  CAPABILITY_LEVEL_TEXT.experimental === "实验/受限" &&
  CAPABILITY_LEVEL_TEXT.unsupported === "本机不支持/未启用");

var w5FlagKv = {
  DEVICE_MODEL: "PKR110", DEVICE_TIER: "flagship_pkr110",
  KMI_KEY: "6.6-android15-8-4k", CELL_SERIES: "2",
  HOOK_LOADED: "1", KO_ABI: "10", KO_FALLBACK: "0", CFG_CHARGE_ENABLE: "1",
  DTBO_PPS_5A: "1", POLICY_PPS_55W_UNLOCKABLE: "1", PPS_UNLOCK_STAT: "1 1 1 13700 5000 5000 0 1",
  BATT_TERM_COEFF_OK: "1", BATT_TERM_TABLE_MATCH: "exact_model",
  SHELL_INJECT_NODE_OK: "1", SHELL_INJECT_TZ_COUNT: "3",
  ZRAM_ALGO_ACTIVE: "lz4kds", TOUCH_AVAILABLE: "1",
  EFF_SHUTDOWN_VOLTAGE: "2800", EFF_SHUTDOWN_VOLTAGE_SRC: "votable", EFF_SHUTDOWN_ENABLE: "1",
  CFG_LOW_BATT_HOLD_ENABLE: "1", CFG_LOW_BATT_HOLD_MODE: "native",
  SUPER_PS_NATIVE_APPLIED: "0", LOW_BATT_PID: ""
};
var w5Flag = evaluateCapabilityMatrix(w5FlagKv);
check("V360 W5B N03 flagship tier & 8 items fixed order",
  w5Flag.ready === true && w5Flag.tier === "flagship" &&
  w5Flag.tierBadge === "ok" && w5Flag.tierText === "旗舰深度定制 · PKR110" &&
  w5Flag.deviceLine.indexOf("一加 Ace 5 Pro（PKR110）") >= 0 &&
  w5Flag.deviceLine.indexOf("6.6-android15-8-4k") >= 0 &&
  w5Flag.deviceLine.indexOf("2S 双电芯") >= 0 &&
  w5Flag.items.length === 8 &&
  w5Flag.items.map(function (x) { return x.id; }).join(",") ===
    "cvchg_ko,pps_55w,batt_health,shell_escort,zram_lz4kds,touch_rate,uv_jierong,low_batt" &&
  w5Flag.items.map(function (x) { return x.label; }).join(",") ===
    "5-KMI 内核恒压控充钩子,55W PPS 满血解锁,硅碳电池真健康反推,三路门控壳温智能护航,ZRAM 与内置 LZ4KDS + SDDC,触控采样率与 24811 固件覆盖,电池低压解容,1% 防超级省电策略");
check("V360 W5B N03 flagship item levels",
  w5Flag.items[0].level === "verified" && w5Flag.items[0].levelText === "真机深度支持" &&
  w5Flag.items[1].level === "verified" &&
  w5Flag.items[2].level === "verified" &&
  w5Flag.items[3].level === "verified" &&
  w5Flag.items[4].level === "verified" && w5Flag.items[4].evidence.indexOf("lz4kds") >= 0 &&
  w5Flag.items[5].level === "verified" &&
  w5Flag.items[6].level === "verified" &&
  w5Flag.items[7].level === "probed" && w5Flag.items[7].levelText === "通用探测可用");

var w5GenKv = {
  DEVICE_MODEL: "PJD110", DEVICE_TIER: "oplus_universal",
  KMI_KEY: "6.6-android15-8-4k", CELL_SERIES: "1",
  HOOK_LOADED: "1", KO_ABI: "10", KO_FALLBACK: "0", CFG_CHARGE_ENABLE: "1",
  DTBO_PPS_5A: "0", POLICY_PPS_55W_UNLOCKABLE: "1", PPS_UNLOCK_STAT: "1 1 1 13700 5000 5000 0 1",
  BATT_TERM_COEFF_OK: "1", BATT_TERM_TABLE_MATCH: "single_fallback",
  SHELL_INJECT_NODE_OK: "1", SHELL_INJECT_TZ_COUNT: "2",
  ZRAM_ALGO_ACTIVE: "zstd", TOUCH_AVAILABLE: "1",
  EFF_SHUTDOWN_VOLTAGE: "3000", EFF_SHUTDOWN_VOLTAGE_SRC: "config_fallback", EFF_SHUTDOWN_ENABLE: "1",
  CFG_LOW_BATT_HOLD_ENABLE: "0", CFG_LOW_BATT_HOLD_MODE: "native",
  SUPER_PS_NATIVE_APPLIED: "0", LOW_BATT_PID: ""
};
var w5Gen = evaluateCapabilityMatrix(w5GenKv);
check("V360 W5B N03 generic tier & probed/unsupported levels",
  w5Gen.ready === true && w5Gen.tier === "generic" &&
  w5Gen.tierBadge === "info" && w5Gen.tierText === "欧加通用 · DT 自动标定" &&
  w5Gen.deviceLine.indexOf("PJD110") >= 0 &&
  w5Gen.items[0].level === "probed" &&
  w5Gen.items[1].level === "probed" && w5Gen.items[1].evidence.indexOf("scan_ok=1") >= 0 &&
  w5Gen.items[2].level === "probed" &&
  w5Gen.items[3].level === "probed" &&
  w5Gen.items[4].level === "probed" && w5Gen.items[4].evidence.indexOf("zstd") >= 0 &&
  w5Gen.items[5].level === "probed" &&
  w5Gen.items[6].level === "probed" &&
  w5Gen.items[7].level === "unsupported" &&
  w5Gen.items[7].levelText === "本机不支持/未启用");

function w5With(base, patch) {
  var o = {};
  for (var k in base) if (Object.prototype.hasOwnProperty.call(base, k)) o[k] = base[k];
  for (var p in patch) if (Object.prototype.hasOwnProperty.call(patch, p)) o[p] = patch[p];
  return o;
}
check("V360 W5B N03 tier experimental branches",
  evaluateCapabilityMatrix({ DEVICE_MODEL: "PJD110", KMI_KEY: "6.1-android14-11-4k", HOOK_LOADED: "1" }).tier === "experimental" &&
  evaluateCapabilityMatrix({ DEVICE_MODEL: "PJD110", KMI_KEY: "6.18-android17-5-4k", HOOK_LOADED: "1" }).tier === "experimental" &&
  evaluateCapabilityMatrix({ DEVICE_MODEL: "PJD110", KMI_KEY: "6.6-android15-8-4k", HOOK_LOADED: "1", KO_FALLBACK: "1" }).tier === "experimental" &&
  evaluateCapabilityMatrix({ DEVICE_MODEL: "PJD110", KMI_KEY: "6.6-android15-8-4k", HOOK_LOADED: "0", CFG_CHARGE_ENABLE: "1" }).tier === "experimental" &&
  evaluateCapabilityMatrix({ DEVICE_MODEL: "PJD110", KMI_KEY: "6.6-android15-8-4k", HOOK_LOADED: "1", KO_FALLBACK: "0", CFG_CHARGE_ENABLE: "1" }).tier === "generic" &&
  evaluateCapabilityMatrix({ DEVICE_MODEL: "PJD110", KMI_KEY: "6.6-android15-8-4k", HOOK_LOADED: "0", KO_FALLBACK: "0", CFG_CHARGE_ENABLE: "0" }).tier === "generic" &&
  evaluateCapabilityMatrix({ DEVICE_MODEL: "PKR110-EN", KMI_KEY: "6.1-android14-11-4k", HOOK_LOADED: "0" }).tier === "flagship" &&
  evaluateCapabilityMatrix({ DEVICE_MODEL: "PJD110", KMI_KEY: "6.6-android15-8-4k", HOOK_LOADED: "1" }).tierBadge === "info" &&
  evaluateCapabilityMatrix({ DEVICE_MODEL: "PJD110", KMI_KEY: "6.1-android14-11-4k", HOOK_LOADED: "1" }).tierText === "实验 KMI / 用户态降级" &&
  evaluateCapabilityMatrix({ DEVICE_MODEL: "PJD110", KMI_KEY: "6.1-android14-11-4k", HOOK_LOADED: "1" }).tierBadge === "warn");

/* 专项：cvchg_ko 分级分支 */
function w5Item(kv, id) {
  var m = evaluateCapabilityMatrix(kv);
  for (var i = 0; i < m.items.length; i++) if (m.items[i].id === id) return m.items[i];
  return { level: "", evidence: "" };
}
check("V360 W5B N03 cvchg_ko classification branches",
  w5Item(w5FlagKv, "cvchg_ko").level === "verified" &&
  w5Item(w5GenKv, "cvchg_ko").level === "probed" &&
  w5Item(w5With(w5GenKv, { KMI_KEY: "6.1-android14-11-4k" }), "cvchg_ko").level === "experimental" &&
  w5Item(w5With(w5GenKv, { KMI_KEY: "6.18-android17-5-4k" }), "cvchg_ko").level === "experimental" &&
  w5Item(w5With(w5GenKv, { KMI_KEY: "6.6-android15-8-4k", HOOK_LOADED: "0", CFG_CHARGE_ENABLE: "1" }), "cvchg_ko").level === "experimental" &&
  w5Item(w5With(w5GenKv, { KMI_KEY: "6.6-android15-8-4k", HOOK_LOADED: "0", CFG_CHARGE_ENABLE: "1", HOOK_FAIL_REASON: "ko_not_available" }), "cvchg_ko").evidence.indexOf("ko_not_available") >= 0 &&
  w5Item(w5With(w5GenKv, { HOOK_LOADED: "0", CFG_CHARGE_ENABLE: "0" }), "cvchg_ko").level === "unsupported");

/* 专项：pps_55w 分级分支 */
check("V360 W5B N03 pps_55w classification branches",
  w5Item(w5FlagKv, "pps_55w").level === "verified" &&
  w5Item(w5FlagKv, "pps_55w").evidence.indexOf("DTBO_PPS_5A=1") >= 0 &&
  w5Item(w5With(w5FlagKv, { DTBO_PPS_5A: "0" }), "pps_55w").level === "verified" &&
  w5Item(w5GenKv, "pps_55w").level === "probed" &&
  w5Item(w5With(w5GenKv, { PPS_UNLOCK_STAT: "0 1 1 13700 5000 5000 0 1" }), "pps_55w").level === "experimental" &&
  w5Item(w5With(w5GenKv, { PPS_UNLOCK_STAT: "" }), "pps_55w").level === "experimental" &&
  w5Item(w5With(w5GenKv, { POLICY_PPS_55W_UNLOCKABLE: "0" }), "pps_55w").level === "unsupported");

/* 专项：batt_health 分级分支 */
check("V360 W5B N03 batt_health classification branches",
  w5Item(w5FlagKv, "batt_health").level === "verified" &&
  w5Item(w5With(w5GenKv, { BATT_TERM_TABLE_MATCH: "consensus_fallback" }), "batt_health").level === "probed" &&
  w5Item(w5With(w5GenKv, { BATT_TERM_TABLE_MATCH: "none" }), "batt_health").level === "unsupported" &&
  w5Item(w5With(w5GenKv, { BATT_TERM_COEFF_OK: "0" }), "batt_health").level === "unsupported");

/* 专项：shell_escort / zram / touch / uv 分级分支 */
check("V360 W5B N03 shell_escort classification branches",
  w5Item(w5FlagKv, "shell_escort").level === "verified" &&
  w5Item(w5With(w5GenKv, { SHELL_INJECT_TZ_COUNT: "2" }), "shell_escort").level === "probed" &&
  w5Item(w5With(w5GenKv, { SHELL_INJECT_TZ_COUNT: "1" }), "shell_escort").level === "probed" &&
  w5Item(w5With(w5GenKv, { SHELL_INJECT_TZ_COUNT: "0" }), "shell_escort").level === "unsupported" &&
  w5Item(w5With(w5GenKv, { SHELL_INJECT_TZ_COUNT: "" }), "shell_escort").level === "unsupported");
check("V360 W5B N03 zram_lz4kds classification branches",
  w5Item(w5FlagKv, "zram_lz4kds").level === "verified" &&
  w5Item(w5FlagKv, "zram_lz4kds").evidence.indexOf("c17/c16") >= 0 &&
  w5Item(w5GenKv, "zram_lz4kds").level === "probed" &&
  w5Item(w5With(w5GenKv, { ZRAM_ALGO_ACTIVE: "" }), "zram_lz4kds").evidence.indexOf("未启用") >= 0);
check("V360 W5B N03 touch_rate classification branches",
  w5Item(w5FlagKv, "touch_rate").level === "verified" &&
  w5Item(w5FlagKv, "touch_rate").evidence.indexOf("24811") >= 0 &&
  w5Item(w5GenKv, "touch_rate").level === "probed" &&
  w5Item(w5With(w5GenKv, { TOUCH_AVAILABLE: "0" }), "touch_rate").level === "unsupported");
check("V360 W5B N03 uv_jierong classification branches",
  w5Item(w5FlagKv, "uv_jierong").level === "verified" &&
  w5Item(w5With(w5FlagKv, { CELL_SERIES: "1" }), "uv_jierong").level === "probed" &&
  w5Item(w5With(w5GenKv, { CELL_SERIES: "2" }), "uv_jierong").level === "probed" &&
  w5Item(w5With(w5GenKv, { CELL_SERIES: "" }), "uv_jierong").level === "probed" &&
  w5Item(w5With(w5FlagKv, { CELL_SERIES: "2", EFF_SHUTDOWN_ENABLE: "0" }), "uv_jierong").evidence.indexOf("EFF_SHUTDOWN_ENABLE=0") >= 0);

/* 专项：low_batt 分级分支（含 status.rs:1399 SUPER_PS_NATIVE_APPLIED=1 → verified） */
check("V360 W5B N03 low_batt classification branches",
  w5Item(w5With(w5FlagKv, { SUPER_PS_NATIVE_APPLIED: "1" }), "low_batt").level === "verified" &&
  w5Item(w5With(w5GenKv, { LOW_BATT_APPLIED: "1" }), "low_batt").level === "verified" &&
  w5Item(w5With(w5GenKv, { CFG_LOW_BATT_HOLD_ENABLE: "1", CFG_LOW_BATT_HOLD_MODE: "native", SUPER_PS_NATIVE_APPLIED: "0" }), "low_batt").level === "probed" &&
  w5Item(w5With(w5GenKv, { CFG_LOW_BATT_HOLD_ENABLE: "1", CFG_LOW_BATT_HOLD_MODE: "dumpsys", LOW_BATT_PID: "123" }), "low_batt").level === "probed" &&
  w5Item(w5With(w5GenKv, { CFG_LOW_BATT_HOLD_ENABLE: "1", CFG_LOW_BATT_HOLD_MODE: "dumpsys", LOW_BATT_PID: "" }), "low_batt").level === "experimental" &&
  w5Item(w5With(w5GenKv, { CFG_LOW_BATT_HOLD_ENABLE: "0", SUPER_PS_NATIVE_APPLIED: "0", LOW_BATT_APPLIED: "0" }), "low_batt").level === "unsupported");
check("V360 W5B N03 low_batt evidence carries SUPER_PS_NATIVE_APPLIED",
  w5Item(w5With(w5FlagKv, { SUPER_PS_NATIVE_APPLIED: "1" }), "low_batt").evidence.indexOf("SUPER_PS_NATIVE_APPLIED=1") >= 0 &&
  w5Item(w5GenKv, "low_batt").evidence.indexOf("SUPER_PS_NATIVE_APPLIED=0") >= 0);

/* 静态挂载、接线、文案与红线断言 */
check("V360 W5B index.html capability card ids & mount order",
  htmlText.indexOf('id="capabilityTierCard"') >= 0 &&
  htmlText.indexOf('id="capabilityTierBadge"') >= 0 &&
  htmlText.indexOf('id="capabilityDeviceBar"') >= 0 &&
  htmlText.indexOf('id="capabilityTierList"') >= 0 &&
  htmlText.indexOf('id="compatDiffCard"') < htmlText.indexOf('id="capabilityTierCard"') &&
  htmlText.indexOf('id="capabilityTierCard"') < htmlText.indexOf('id="updateCard"') &&
  htmlText.indexOf('<details class="miuix-card collapsible" id="capabilityTierCard">') >= 0 &&
  htmlText.indexOf('id="capabilityTierCard" open') < 0);
check("V360 W5B index.html keeps ?v=30503 three times",
  htmlText.indexOf('href="style.css?v=30503"') >= 0 &&
  htmlText.indexOf('href="material.css?v=30503"') >= 0 &&
  htmlText.indexOf('src="app.js?v=30503"') >= 0 &&
  htmlText.split("?v=30503").length - 1 === 3);

var w5GovText = readFileSync(join(jsDir, "governance.js"), "utf8");
var w5ShellText = readFileSync(join(jsDir, "shell.js"), "utf8");
var w5MainText = readFileSync(join(jsDir, "main.js"), "utf8");
check("V360 W5B governance capability card wiring & oc_daemon label",
  w5GovText.indexOf('from "./v353-w5-pure.js"') >= 0 &&
  w5GovText.indexOf("export function renderCapabilityTierCard") >= 0 &&
  w5GovText.indexOf("evaluateCapabilityMatrix(statusKv)") >= 0 &&
  w5GovText.indexOf("external:oc_daemon") >= 0 &&
  w5GovText.indexOf("外部高刷守护") >= 0 &&
  w5GovText.indexOf("ownershipOwnerLabel(rec.owner)") < 0 &&
  w5GovText.indexOf("inner" + "HTML") < 0);
check("V360 W5B shell.js tile bindings use pure helpers & raw tileChargeLimit probe",
  w5ShellText.indexOf('from "./v353-w5-pure.js"') >= 0 &&
  w5ShellText.indexOf("resolveAvailableTileBindings") >= 0 &&
  w5ShellText.indexOf("tileBindingLabel") >= 0 &&
  w5ShellText.indexOf("getShellFeaturesJson") >= 0 &&
  w5ShellText.indexOf("tileChargeLimit === true") >= 0 &&
  w5ShellText.indexOf("var TILE_BINDINGS") < 0 &&
  w5ShellText.indexOf("openOptionSheet") >= 0 &&
  w5ShellText.indexOf("inner" + "HTML") < 0);
check("V360 W5B main.js capability card refresh wiring",
  w5MainText.indexOf("renderCapabilityTierCard") >= 0 &&
  w5MainText.indexOf("syncCapabilityTierCard();") >= 0 &&
  w5MainText.indexOf("prevShellSyncHook") >= 0 &&
  w5MainText.indexOf("__menghuaShellSync") >= 0 &&
  w5MainText.indexOf("inner" + "HTML") < 0);

var w5ShellMeta = getPageMeta("settings:shell");
var w5UpdateMeta = getPageMeta("settings:update");
check("V360 W5B registry keywords & search",
  !!w5ShellMeta && !!w5UpdateMeta &&
  ["停充磁贴", "停充快捷开关"].every(function (k) { return w5ShellMeta.keywords.indexOf(k) >= 0; }) &&
  ["适配等级", "能力台账", "机型支持", "N03"].every(function (k) { return w5UpdateMeta.keywords.indexOf(k) >= 0; }) &&
  searchRegistry("适配等级").some(function (x) { return x.id === "settings:update"; }) &&
  searchRegistry("停充快捷开关").some(function (x) { return x.id === "settings:shell"; }));

var w5CssTail = styleCss.slice(styleCss.indexOf("/* ================= V3.6.0 Wave 5 W5-B1"));
check("V360 W5B style.css capability classes, balanced braces, no bare vh/dvh",
  w5CssTail.length > 0 &&
  [".cap-badge", ".cap-device-bar", ".cap-list", ".cap-row", ".cap-head", ".cap-name",
    ".cap-pill", ".cap-pill.is-verified", ".cap-pill.is-probed", ".cap-pill.is-experimental",
    ".cap-pill.is-unsupported", ".cap-evidence"].every(function (c) { return styleCss.indexOf(c) >= 0; }) &&
  (styleCss.split("{").length - 1) === (styleCss.split("}").length - 1) &&
  !/[0-9](d?vh)\b/.test(w5CssTail));
check("V360 W5B app.js bundles Wave 5 pure helpers & capability card",
  appText.indexOf("evaluateCapabilityMatrix") >= 0 &&
  appText.indexOf("resolveAvailableTileBindings") >= 0 &&
  appText.indexOf("capabilityTierCard") >= 0 &&
  appText.indexOf("inner" + "HTML") < 0);

if (failed > 0) {
  console.error("selftest: " + passed + " passed, " + failed + " failed");
  process.exit(1);
}
console.log("selftest: " + passed + " checks passed");
