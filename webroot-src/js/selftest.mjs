/* 梦华 Ace 5 Pro 工具箱 WebUI —— 阶段 E2 离线自测（bun webroot-src/js/selftest.mjs）
 * 仅测试纯前端模块与静态红线，不依赖设备、不联网、不写入仓库。
 */
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { CSV_NAME_RE, FORM_FIELDS, NOTE_EVENT_MAP } from "./constants.js";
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
  CFG_ENGAGE_MAX_TEMP: "500",
  CFG_ENGAGE_RESUME_TEMP: "480",
  CFG_LADDER_HOOK_ENABLE: "1",
  CFG_PPS_SETPOINT: "4550",
  CFG_THERMAL_TARGET: "500",
  CFG_DERATE_FLOOR_MA: "910",
  CFG_RAMP_COARSE_MA: "500",
  CFG_RAMP_COARSE_BELOW_PCT: "85",
  CFG_BRIGHT_SCREEN_CAP_ENABLE: "0",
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

checkEq("all-default fallback code", encodeShareValues({}), "MHT1:T50,C13700,P5000,B0");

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

if (failed > 0) {
  console.error("selftest: " + passed + " passed, " + failed + " failed");
  process.exit(1);
}
console.log("selftest: " + passed + " checks passed");
