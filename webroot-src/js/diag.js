/* 梦华 Ace 5 Pro 工具箱 WebUI —— diag 模块（由 webroot-src 构建为 webroot/app.js） */
import { UPDATE_ERR, UPDATE_HOSTS, UPDATE_URLS } from "./constants.js";
import { $, execAsync, formatCmdError, hasKsu, isCmdOk, moduleDir, onEl, openExternal, parseKV, sh, shQuote } from "./bridge.js";
import { hooks, setBusy, state } from "./state.js";
import { toast } from "./ui-core.js";
import { loadCsvData, renderCsvSelectFromLines } from "./sessions.js";

function renderNodesFromLines(lines) {
  var host = $("nodesList");
  var mmiVal = null;
  var favs = [];
  var effMap = {};
  for (var i = 0; i < lines.length; i++) {
    var line = lines[i];
    if (line.indexOf("MMI=") === 0) {
      mmiVal = line.slice(4);
    } else if (line.indexOf("FAV=") === 0) {
      var p = line.slice(4).split("|");
      favs.push({ name: p[0], fa: p[1], fv: p[2] });
    } else if (line.indexOf("EFF=") === 0) {
      var ep = line.slice(4).split("|");
      effMap[ep[0]] = ep[1] || "NA";
    }
  }
  host.textContent = "";
  function appendNodeRow(name, isForced, metaPrefix, metaBold, metaSuffix) {
    var row = document.createElement("div");
    row.className = "node-item" + (isForced ? " forced" : "");
    var nEl = document.createElement("span");
    nEl.className = "node-name";
    nEl.textContent = name;
    var mEl = document.createElement("span");
    mEl.className = "node-meta";
    mEl.appendChild(document.createTextNode(metaPrefix));
    var bEl = document.createElement("b");
    bEl.textContent = metaBold;
    mEl.appendChild(bEl);
    if (metaSuffix) mEl.appendChild(document.createTextNode(metaSuffix));
    row.appendChild(nEl);
    row.appendChild(mEl);
    host.appendChild(row);
  }
  if (mmiVal !== null) {
    appendNodeRow("mmi_charging_enable", mmiVal === "0", "当前 ", mmiVal, "");
  }
  for (var j = 0; j < favs.length; j++) {
    var n = favs[j];
    var eff = effMap[n.name] || "NA";
    appendNodeRow(n.name, n.fa === "1", "force=", n.fa + ":" + n.fv, " · eff=" + eff);
  }
  var subEl = $("nodesSubtitle");
  if (subEl && favs.length > 0) {
    subEl.textContent = favs.length + " 个核心强控节点实时状态";
  }
  if (!host.childNodes.length) {
    var empty = document.createElement("div");
    empty.className = "empty-tip";
    empty.textContent = "未能读取节点信息";
    host.appendChild(empty);
  }
}

export async function loadDiag(includeCsvChart) {
  var res = await execAsync(sh("diag"));
  var kv = parseKV(res.out);
  if (!isCmdOk(res, kv)) {
    if (hasKsu()) toast(formatCmdError(res, kv, "加载诊断信息失败"));
    return false;
  }
  var raw = String(res.out || "");
  var split = raw.split(/\r?\n---BEGIN---(?:\r?\n|$)/);
  var headLines = split[0].split(/\r?\n/);
  renderNodesFromLines(headLines);
  var firstCsv = renderCsvSelectFromLines(headLines);
  state.rawLogs = split.length > 1 ? split.slice(1).join("\n---BEGIN---\n") : "(暂无日志)";
  renderLogs();
  if (includeCsvChart && firstCsv) {
    await loadCsvData(firstCsv);
  }
  loadAdvInfo(false).catch(function () {});
  return true;
}

/* V3.1.0 2A/2E-2：多协议握手与链路阻抗只读展示（按需调用，不进 2s 轮询） */
function setAdvText(id, text) {
  var el = $(id);
  if (!el) return;
  var s = String(text == null ? "" : text).trim();
  el.textContent = s || "—";
}

export function renderAdvInfo(kv) {
  kv = kv || {};
  var proto = String(kv.PROTOCOL_TYPE || "").trim();
  var fast = String(kv.FAST_CHG_TYPE || "").trim();
  var protoBits = [];
  if (proto) protoBits.push(proto);
  if (fast && fast !== proto) protoBits.push("fast=" + fast);
  if (!protoBits.length && kv.CHARGE_TYPE) protoBits.push("type=" + kv.CHARGE_TYPE);
  setAdvText("advProto", protoBits.join(" · "));

  var adapterBits = [];
  if (String(kv.ADAPTER_T || "").trim()) adapterBits.push("适配器 " + String(kv.ADAPTER_T).trim());
  var ap = Number(kv.ADAPTER_POWER_MW);
  if (isFinite(ap) && ap > 0) adapterBits.push((ap / 1000).toFixed(1) + "W");
  if (String(kv.EMARK_CABLE_TYPE || "").trim()) adapterBits.push("线材 " + String(kv.EMARK_CABLE_TYPE).trim());
  var ep = Number(kv.EMARK_POWER_MW);
  if (isFinite(ep) && ep > 0) adapterBits.push("eMark " + (ep / 1000).toFixed(1) + "W");
  setAdvText("advAdapter", adapterBits.join(" · "));

  /* 优先消费真实握手 PDO/APDO 键；为空时才回退内核投票者列表 */
  var pdBits = [];
  if (String(kv.PPS_PDO_ACTIVE || "").trim()) pdBits.push("PPS " + String(kv.PPS_PDO_ACTIVE).trim());
  if (String(kv.UFCS_PDOS || "").trim()) pdBits.push("UFCS " + String(kv.UFCS_PDOS).trim());
  if (String(kv.PPS_PDOS || "").trim()) pdBits.push("PPS组 " + String(kv.PPS_PDOS).trim());
  if (String(kv.PD_SOURCE_CAPS || "").trim()) pdBits.push("PD " + String(kv.PD_SOURCE_CAPS).trim());
  if (!pdBits.length) {
    if (String(kv.UFCS_VOTERS || "").trim()) pdBits.push("UFCS voters " + String(kv.UFCS_VOTERS).trim());
    if (String(kv.PPS_VOTERS || "").trim()) pdBits.push("PPS voters " + String(kv.PPS_VOTERS).trim());
  }
  setAdvText("advPdSummary", pdBits.join(" · "));

  var busBits = [];
  if (String(kv.VBUS_MV || "").trim()) busBits.push(String(kv.VBUS_MV).trim() + " mV");
  if (String(kv.IBAT_RAW_MA || "").trim()) busBits.push(String(kv.IBAT_RAW_MA).trim() + " mA");
  setAdvText("advBus", busBits.join(" / "));

  var impBits = [];
  if (String(kv.INPUT_R_MOHM || "").trim()) impBits.push("输入 " + String(kv.INPUT_R_MOHM).trim() + " mΩ");
  if (String(kv.MOS_R_MOHM || "").trim()) impBits.push("MOS " + String(kv.MOS_R_MOHM).trim() + " mΩ");
  setAdvText("advImpedance", impBits.join(" · "));
}

export async function loadAdvInfo(refresh) {
  var res = await execAsync(sh(refresh ? "adv_info refresh" : "adv_info"));
  var kv = parseKV(res.out);
  if (!isCmdOk(res, kv)) {
    if (hasKsu() && refresh) toast(formatCmdError(res, kv, "读取握手信息失败"));
    renderAdvInfo({});
    return false;
  }
  renderAdvInfo(kv);
  return true;
}

export function triggerLoadDiag(includeCsvChart) {
  if (state.csvLoading) return;
  state.csvLoading = true;
  loadDiag(includeCsvChart).then(function (ok) {
    if (ok && includeCsvChart) state.csvLoaded = true;
    state.csvLoading = false;
  }, function () {
    state.csvLoading = false;
  });
}

export async function loadNodes() {
  var res = await execAsync(sh("nodes"));
  var kv = parseKV(res.out);
  if (!isCmdOk(res, kv)) {
    if (hasKsu()) toast(formatCmdError(res, kv, "读取节点失败"));
    return false;
  }
  renderNodesFromLines(String(res.out || "").split(/\r?\n/));
  return true;
}

export async function loadLogs() {
  var res = await execAsync(sh("logs 120"));
  var kv = parseKV(res.out);
  if (!isCmdOk(res, kv)) {
    if (hasKsu()) toast(formatCmdError(res, kv, "读取日志失败"));
    return false;
  }
  state.rawLogs = kv._BODY || "(暂无日志)";
  renderLogs();
  return true;
}

export function renderLogs() {
  var lines = String(state.rawLogs || "").split(/\r?\n/);
  var f = state.logFilter;
  var filtered = [];
  for (var i = 0; i < lines.length; i++) {
    var l = lines[i];
    if (!l) continue;
    if (f === "events") {
      if (/ENGAGE|RE-ENGAGE|CAP |CV_ONLY|CV_UNLATCH|HIGH_TEMP_RELEASE|HIGH_TEMP_HOLD|HIGH_TEMP_BOOT_HOLD|HIGH_TEMP_RESUME|TIMER_RESET|TERMINATE|DONE_FULL_RESUME|WARM_HOOK|FULL_HOOK|LADDER_HOOK|LADDER_MV|BUS_DROP|DROP_RESET|DROP_DECAY|FAILSAFE|HARD_RED|EMERG|PROTO_SWITCH|PROTO_LOST|UFCS_ENABLE|VOOC_ENABLE|PPS_ENABLE|ALL_PROTOCOLS_DISABLED|STOP_AND_CLEAR|TFG_PROTECT|TFG_DERATE|PPS_FLOOR_RELIEF|TR_GRACE_EXIT|SVOOC_TR_LATCH|SVOOC_TR_VERIFY|SVOOC_INIT_CAP|SHELL_INJECT|PLC_BYPASS|PLC_RESUME|SOFT_CAP_LOCK|FAILSAFE_BREAKER|HIGH_R_MODE|IR_DROP_HOLD|LOW_TEMP_HOLD|LOW_TEMP_RELEASE|LOW_TEMP_RESUME|start /.test(l)) filtered.push(l);
    } else if (f === "warn") {
      if (/FAILSAFE|HARD_RED|EMERG|BUS_DROP|DROP_GATE|drop limit|HIGH_TEMP_RELEASE|HIGH_TEMP_HOLD|HIGH_TEMP_BOOT_HOLD|LADDER_HOOK_DEAD|ALL_PROTOCOLS_DISABLED|STOP_AND_CLEAR|FAIL|ERROR|MISSING|REPLUG|RELEASE_ALL|CLEANUP|PROTO_LOST|TFG_PROTECT|TFG_DERATE|PPS_FLOOR_RELIEF|TR_GRACE_EXIT|SVOOC_TR_LATCH|SHELL_INJECT|FAILSAFE_BREAKER|IR_DROP_HOLD|LOW_TEMP_HOLD/.test(l)) filtered.push(l);
    } else {
      filtered.push(l);
    }
  }
  $("logPre").textContent = filtered.length ? filtered.join("\n") : "(当前过滤条件下无日志)";
}

var updateInfo = {
  localVersion: "", localCode: 0, remote: null, busy: false, cancelled: false,
  apkUrl: "", apkSha256: "", apkCode: 0, dlGen: 0
};

function updateErrText(e) {
  var msg = (e && e.message) || String(e || "");
  return UPDATE_ERR[msg] || msg;
}

function parseModulePropText(t) {
  var out = { version: "", versionCode: 0, updateJson: "" };
  var lines = String(t || "").split(/\r?\n/);
  for (var i = 0; i < lines.length; i++) {
    var m = /^([A-Za-z0-9_]+)=(.*)$/.exec(lines[i].trim());
    if (!m) continue;
    if (m[1] === "version") out.version = m[2].trim();
    else if (m[1] === "versionCode") out.versionCode = parseInt(m[2], 10) || 0;
    else if (m[1] === "updateJson") out.updateJson = m[2].trim();
  }
  return out;
}

function readLocalModuleProp() {
  return execAsync("cat " + moduleDir + "/module.prop", 8000).then(function (r) {
    if (r.code !== 0) return null;
    return parseModulePropText(r.out);
  });
}

function setUpdateStatus(text, isErr) {
  var el = $("updateStatus");
  if (!el) return;
  el.textContent = text;
  if (isErr) el.classList.add("err"); else el.classList.remove("err");
}

function isSha256Hex(s) { return /^[a-fA-F0-9]{64}$/.test(String(s || "")); }

function isAllowedUpdateUrl(u) {
  var s = String(u || "");
  // 字符白名单：拒绝引号、反斜杠、反引号、$、命令分隔符、重定向、括号及空白
  if (!s || /[\s'"\\`$;&|<>()]/.test(s)) return false;
  try {
    var url = new URL(s);
    if (url.protocol !== "https:") return false;
    if (url.username || url.password) return false;
    if (url.port && url.port !== "443") return false;
    return UPDATE_HOSTS.indexOf(url.hostname.toLowerCase()) >= 0;
  } catch (e) {
    return false;
  }
}

function fmtBytes(n) {
  n = Number(n) || 0;
  if (n >= 1048576) return (n / 1048576).toFixed(1) + " MB";
  if (n >= 1024) return Math.round(n / 1024) + " KB";
  return n + " B";
}

function copyText(text) {
  function fallback() {
    try {
      var ta = document.createElement("textarea");
      ta.value = text;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      var ok = document.execCommand("copy");
      document.body.removeChild(ta);
      toast(ok ? "已复制" : "复制失败，请手动选择");
    } catch (e) {
      toast("复制失败，请手动选择");
    }
  }
  try {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(function () { toast("已复制"); }, fallback);
      return;
    }
  } catch (e) {}
  fallback();
}

function fetchWithTimeout(url, ms) {
  if (typeof AbortController === "function") {
    var ctrl = new AbortController();
    var timer = setTimeout(function () { ctrl.abort(); }, ms);
    return fetch(url, { cache: "no-store", signal: ctrl.signal }).then(function (r) {
      clearTimeout(timer);
      return r;
    }, function (e) {
      clearTimeout(timer);
      throw e;
    });
  }
  return Promise.race([
    fetch(url, { cache: "no-store" }),
    new Promise(function (_, reject) { setTimeout(function () { reject(new Error("timeout")); }, ms); })
  ]);
}

function fetchUpdateJson(urls) {
  var i = 0;
  function next() {
    if (i >= urls.length) return Promise.reject(new Error("fetch_failed"));
    var u = urls[i++];
    return fetchWithTimeout(u, 15000).then(function (r) {
      if (!r.ok) throw new Error("HTTP " + r.status);
      return r.json();
    }).catch(function () { return next(); });
  }
  return next();
}

function hideUpdateChangelog() {
  var box = $("updateChangelog");
  if (box) { box.hidden = true; box.textContent = ""; }
}

function loadUpdateChangelog(remote) {
  var box = $("updateChangelog");
  if (!box) return;
  var u = remote && remote.changelog ? String(remote.changelog) : "";
  if (!u) { hideUpdateChangelog(); return; }
  box.hidden = false;
  if (!isAllowedUpdateUrl(u)) { box.textContent = "更新说明：" + u; return; }
  box.textContent = "正在读取更新说明…";
  fetchWithTimeout(u, 10000).then(function (r) {
    if (!r.ok) throw new Error("HTTP " + r.status);
    return r.text();
  }).then(function (t) {
    t = String(t || "").trim();
    if (t.length > 3000) t = t.slice(0, 3000) + "\n…";
    box.textContent = t || ("更新说明：" + u);
  }).catch(function () {
    box.textContent = "更新说明：" + u;
  });
}

// 下载文件统一放在模块 logs 下的 0700 root 私有目录，避免 /data/local/tmp TOCTOU。
var dlPathCache = {};
function dlPaths(gen) {
  if (dlPathCache[gen]) return dlPathCache[gen];
  var rnd = Math.floor(Math.random() * 0x7fffffff).toString(36);
  var dir = moduleDir + "/logs/.dl_" + gen + "_" + rnd;
  var p = {
    dir: dir,
    bin: dir + "/menghua_dl_" + gen + ".bin",
    rc: dir + "/menghua_dl_" + gen + ".rc",
    pid: dir + "/menghua_dl_" + gen + ".pid",
    job: dir + "/menghua_dl_" + gen + ".job",
    total: dir + "/menghua_dl_" + gen + ".total"
  };
  dlPathCache[gen] = p;
  return p;
}

function buildDownloadScript(url, p) {
  var q = shQuote(url);
  var dir = shQuote(p.dir);
  return [
    "rm -rf " + dir + "; ",
    "mkdir -p " + dir + " && chmod 700 " + dir + " || exit 1; ",
    "( DL=''; ",
    "if command -v curl >/dev/null 2>&1; then DL=curl; ",
    "elif command -v busybox >/dev/null 2>&1; then DL=busybox; ",
    "elif [ -x /data/adb/ksu/bin/busybox ]; then DL=/data/adb/ksu/bin/busybox; ",
    "elif [ -x /data/adb/magisk/busybox ]; then DL=/data/adb/magisk/busybox; fi; ",
    "if [ \"$DL\" = curl ]; then ",
    "TOT=$(curl -fsIL --proto '=https' --proto-redir '=https' --max-redirs 5 --connect-timeout 20 --max-time 30 " + q + " 2>/dev/null | tr 'A-Z' 'a-z' | awk '/^content-length:/{v=$2} END{gsub(/\\r/,\"\",v);print v}'); ",
    "echo \"$TOT\" > " + shQuote(p.total) + "; ",
    "curl -fL --proto '=https' --proto-redir '=https' --max-redirs 5 --connect-timeout 20 --max-time 600 -o " + shQuote(p.bin) + " " + q + " & CPID=$!; ",
    "elif [ -n \"$DL\" ]; then ",
    "\"$DL\" wget -O " + shQuote(p.bin) + " " + q + " & CPID=$!; ",
    "else echo 127 > " + shQuote(p.rc) + "; exit 127; fi; ",
    "echo \"$CPID\" > " + shQuote(p.pid) + "; ",
    "wait \"$CPID\"; echo $? > " + shQuote(p.rc) + " ) >/dev/null 2>&1 & ",
    "echo $! > " + shQuote(p.job)
  ].join("");
}

function killDownloadProcess(gen) {
  var p = dlPaths(gen);
  return execAsync(
    "J=$(cat " + shQuote(p.job) + " 2>/dev/null); P=$(cat " + shQuote(p.pid) + " 2>/dev/null); " +
    "for X in \"$P\" \"$J\"; do [ -n \"$X\" ] && kill \"$X\" 2>/dev/null; done; " +
    "sleep 0.2 2>/dev/null || sleep 1; " +
    "for X in \"$P\" \"$J\"; do [ -n \"$X\" ] && kill -9 \"$X\" 2>/dev/null; done; " +
    "pkill -f \"menghua_dl_" + gen + "\\.bin\" 2>/dev/null; " +
    "rm -rf " + shQuote(p.dir) + "; true", 8000);
}

function checkApkUpdate(remote) {
  var btn = $("updateApkBtn");
  var hashEl = $("updateApkHash");
  var appCode = 0;
  try {
    if (window.ksu && typeof window.ksu.appVersionCode === "function") {
      appCode = Number(window.ksu.appVersionCode()) || 0;
    }
  } catch (e) { appCode = 0; }
  updateInfo.apkUrl = "";
  updateInfo.apkSha256 = "";
  updateInfo.apkCode = 0;
  if (btn) { btn.hidden = true; btn.title = ""; }
  if (hashEl) { hashEl.hidden = true; hashEl.textContent = ""; }
  if (!appCode || !remote || !remote.apkUrl || !remote.apkSha256) return false;
  if (!isSha256Hex(remote.apkSha256) || !isAllowedUpdateUrl(remote.apkUrl)) return false;
  var apkCode = Number(remote.apkVersionCode) || Number(remote.versionCode) || 0;
  if (!(apkCode > appCode)) return false;
  updateInfo.apkUrl = String(remote.apkUrl);
  updateInfo.apkSha256 = String(remote.apkSha256).toLowerCase();
  updateInfo.apkCode = apkCode;
  if (btn) {
    btn.hidden = false;
    btn.title = "APK SHA-256: " + updateInfo.apkSha256;
  }
  if (hashEl) {
    hashEl.hidden = false;
    hashEl.textContent = "APK SHA-256: " + updateInfo.apkSha256 + "（点击复制）";
  }
  return true;
}

function checkForUpdates() {
  if (updateInfo.busy) return;
  updateInfo.busy = true;
  updateInfo.cancelled = false;
  var checkBtn = $("updateCheckBtn");
  if (checkBtn) checkBtn.disabled = true;
  setUpdateStatus("正在检查更新…", false);
  readLocalModuleProp().then(function (local) {
    if (!local) throw new Error("read_prop_failed");
    updateInfo.localVersion = local.version || "";
    updateInfo.localCode = local.versionCode || 0;
    if ($("updateCurrent")) {
      $("updateCurrent").textContent = local.version + "（" + local.versionCode + "）";
    }
    return fetchUpdateJson(UPDATE_URLS);
  }).then(function (remote) {
    if (!remote || typeof remote.versionCode !== "number" || !remote.version) {
      throw new Error("bad_manifest");
    }
    if (!isSha256Hex(remote.sha256)) throw new Error("manifest_no_sha256");
    if (!isAllowedUpdateUrl(remote.zipUrl)) throw new Error("manifest_bad_url");
    updateInfo.remote = remote;
    var hasNew = remote.versionCode > updateInfo.localCode;
    if ($("updateInstallBtn")) $("updateInstallBtn").hidden = !hasNew;
    var apkNew = checkApkUpdate(remote);
    if (hasNew) {
      setUpdateStatus("发现新版本 " + remote.version + "（" + remote.versionCode + "）", false);
      loadUpdateChangelog(remote);
      if ($("updateTip")) {
        $("updateTip").textContent = "更新会下载官方 Release ZIP 并校验 SHA-256，安装后需重启生效。";
      }
    } else if (apkNew) {
      setUpdateStatus("模块已是最新 " + updateInfo.localVersion + "（" + updateInfo.localCode + "），APK 可更新", false);
      loadUpdateChangelog(remote);
      if ($("updateTip")) {
        $("updateTip").textContent = "APK 版本落后于模块，可点「下载 APK」更新外壳；不影响模块功能。";
      }
    } else {
      setUpdateStatus("已是最新版本 " + updateInfo.localVersion + "（" + updateInfo.localCode + "）", false);
      hideUpdateChangelog();
    }
  }).catch(function (e) {
    setUpdateStatus(updateErrText(e), true);
  }).then(function () {
    updateInfo.busy = false;
    if (checkBtn) checkBtn.disabled = false;
  });
}

function beginUpdateOp() {
  updateInfo.busy = true;
  updateInfo.cancelled = false;
  updateInfo.dlGen = (updateInfo.dlGen || 0) + 1;
  var cancelBtn = $("updateCancelBtn");
  if (cancelBtn) { cancelBtn.hidden = false; cancelBtn.disabled = false; }
  return updateInfo.dlGen;
}

function endUpdateOp(gen, btn) {
  if (updateInfo.dlGen !== gen) return;
  updateInfo.busy = false;
  updateInfo.cancelled = false;
  if (btn) btn.disabled = false;
  var cancelBtn = $("updateCancelBtn");
  if (cancelBtn) { cancelBtn.hidden = true; cancelBtn.disabled = false; }
}

function installUpdate() {
  var remote = updateInfo.remote;
  if (updateInfo.busy || !remote || !remote.zipUrl) return;
  if (!isSha256Hex(remote.sha256)) {
    setUpdateStatus(updateErrText(new Error("manifest_no_sha256")), true);
    return;
  }
  if (!isAllowedUpdateUrl(remote.zipUrl)) {
    setUpdateStatus(updateErrText(new Error("manifest_bad_url")), true);
    return;
  }
  var gen = beginUpdateOp();
  var btn = $("updateInstallBtn");
  var cancelBtn = $("updateCancelBtn");
  if (btn) btn.disabled = true;
  setUpdateStatus("正在下载 " + remote.version + "…", false);
  var p = dlPaths(gen);
  execAsync(buildDownloadScript(String(remote.zipUrl), p), 15000).then(function () {
    return waitForDownload(600000, gen, remote.version);
  }).then(function () {
    if (cancelBtn) cancelBtn.hidden = true;
    setUpdateStatus("下载完成，正在校验…", false);
    return execAsync("sha256sum " + shQuote(p.bin), 15000);
  }).then(function (r) {
    if (r.code !== 0) throw new Error("sha_failed");
    var actual = String(r.out || "").trim().split(/\s+/)[0].toLowerCase();
    if (actual !== String(remote.sha256).toLowerCase()) throw new Error("sha_mismatch");
    setUpdateStatus("校验通过，正在安装…", false);
    return execAsync(
      "if [ -x /data/adb/ksu/bin/ksud ]; then /data/adb/ksu/bin/ksud module install " + shQuote(p.bin) + "; " +
      "elif command -v ksud >/dev/null 2>&1; then ksud module install " + shQuote(p.bin) + "; " +
      "elif [ -x /data/adb/magisk/magisk ]; then /data/adb/magisk/magisk --install-module " + shQuote(p.bin) + "; " +
      "elif command -v magisk >/dev/null 2>&1; then magisk --install-module " + shQuote(p.bin) + "; " +
      "else echo NO_INSTALLER; exit 3; fi", 120000);
  }).then(function (r) {
    if (r.code !== 0) throw new Error("install_failed");
    setUpdateStatus("安装完成，重启手机后生效", false);
    if ($("updateTip")) $("updateTip").textContent = "已安装 " + remote.version + "，请重启手机生效。";
    if (btn) btn.hidden = true;
  }).catch(function (e) {
    if (updateInfo.dlGen !== gen) return;
    setUpdateStatus(updateErrText(e), true);
  }).then(function () {
    return execAsync("rm -rf " + shQuote(p.dir), 8000).catch(function () {});
  }).then(function () {
    endUpdateOp(gen, btn);
  });
}

function installApkUpdate() {
  if (updateInfo.busy) return;
  var url = updateInfo.apkUrl;
  var sha = updateInfo.apkSha256;
  if (!url || !isSha256Hex(sha) || !isAllowedUpdateUrl(url)) {
    setUpdateStatus("APK 更新信息无效", true);
    return;
  }
  if (!hasKsu()) {
    openExternal(url, url, "APK");
    return;
  }
  var gen = beginUpdateOp();
  var btn = $("updateApkBtn");
  if (btn) btn.disabled = true;
  setUpdateStatus("正在下载 APK…", false);
  var p = dlPaths(gen);
  execAsync(buildDownloadScript(url, p), 15000).then(function () {
    return waitForDownload(600000, gen, "APK");
  }).then(function () {
    setUpdateStatus("APK 下载完成，正在校验…", false);
    return execAsync("sha256sum " + shQuote(p.bin), 15000);
  }).then(function (r) {
    if (r.code !== 0) throw new Error("apk_sha_failed");
    var actual = String(r.out || "").trim().split(/\s+/)[0].toLowerCase();
    if (actual !== sha.toLowerCase()) throw new Error("apk_sha_mismatch");
    setUpdateStatus("APK 校验通过，正在安装…", false);
    // 流式安装（pm 从 stdin 读 APK），安装会结束本应用进程，清理放在同一条 root 命令里
    return execAsync(
      "SZ=$(wc -c < " + shQuote(p.bin) + " 2>/dev/null | tr -d ' \\t\\r\\n'); " +
      "case \"$SZ\" in ''|*[!0-9]*) exit 2 ;; esac; " +
      "pm install -r -S \"$SZ\" < " + shQuote(p.bin) + "; RC=$?; " +
      "rm -rf " + shQuote(p.dir) + "; exit $RC", 120000);
  }).then(function (r) {
    if (r.code !== 0) throw new Error("apk_install_failed");
    setUpdateStatus("APK 安装完成，重新打开即可生效", false);
    if (btn) btn.hidden = true;
  }).catch(function (e) {
    if (updateInfo.dlGen !== gen) return;
    setUpdateStatus(updateErrText(e), true);
  }).then(function () {
    return execAsync("rm -rf " + shQuote(p.dir), 8000).catch(function () {});
  }).then(function () {
    endUpdateOp(gen, btn);
  });
}

function cancelUpdate() {
  if (!updateInfo.busy) return;
  var gen = updateInfo.dlGen;
  updateInfo.cancelled = true;
  var cancelBtn = $("updateCancelBtn");
  if (cancelBtn) cancelBtn.disabled = true;
  setUpdateStatus("正在取消…", false);
  killDownloadProcess(gen);
}

function waitForDownload(maxMs, gen, label) {
  var start = Date.now();
  var p = dlPaths(gen);
  return new Promise(function (resolve, reject) {
    function stopped() { return updateInfo.cancelled || gen !== updateInfo.dlGen; }
    function failStopped() { reject(new Error("cancelled")); }
    function poll() {
      if (stopped()) { failStopped(); return; }
      execAsync(
        "R=''; [ -f " + shQuote(p.rc) + " ] && R=$(cat " + shQuote(p.rc) + " 2>/dev/null); " +
        "S=0; [ -f " + shQuote(p.bin) + " ] && S=$(wc -c < " + shQuote(p.bin) + " 2>/dev/null); " +
        "T=''; [ -f " + shQuote(p.total) + " ] && T=$(cat " + shQuote(p.total) + " 2>/dev/null); " +
        "printf '%s|%s|%s\\n' \"$R\" \"$S\" \"$T\"",
        5000).then(function (r) {
        if (stopped()) { failStopped(); return; }
        var parts = String(r.out || "").trim().split("|");
        var rc = parts[0] ? parts[0].trim() : "";
        var done = parseInt(parts[1], 10) || 0;
        var total = parseInt(parts[2], 10) || 0;
        if (rc !== "") {
          if (rc === "0") resolve();
          else if (rc === "127") reject(new Error("no_downloader"));
          else reject(new Error("download_failed"));
          return;
        }
        if (done > 0) {
          var text = "正在下载 " + (label || "") + "… " + fmtBytes(done);
          if (total > 0) text += " / " + fmtBytes(total) + "（" + Math.min(100, Math.round(done * 100 / total)) + "%）";
          setUpdateStatus(text, false);
        }
        if (Date.now() - start > maxMs) {
          killDownloadProcess(gen).then(function () { reject(new Error("download_timeout")); });
          return;
        }
        setTimeout(poll, 1500);
      }).catch(function () {
        if (stopped()) { failStopped(); return; }
        if (Date.now() - start > maxMs) {
          killDownloadProcess(gen).then(function () { reject(new Error("download_timeout")); });
          return;
        }
        setTimeout(poll, 1500);
      });
    }
    setTimeout(poll, 1000);
  });
}

export function bindUpdate() {
  onEl("updateCheckBtn", "click", checkForUpdates);
  onEl("updateInstallBtn", "click", installUpdate);
  onEl("updateCancelBtn", "click", cancelUpdate);
  onEl("updateApkBtn", "click", installApkUpdate);
  onEl("updateApkHash", "click", function () {
    if (updateInfo.apkSha256) copyText(updateInfo.apkSha256);
  });
  readLocalModuleProp().then(function (local) {
    if (!local) return;
    updateInfo.localVersion = local.version || "";
    updateInfo.localCode = local.versionCode || 0;
    if ($("updateCurrent")) {
      $("updateCurrent").textContent = local.version + "（" + local.versionCode + "）";
    }
  }).catch(function () {});
}

/* ================= V2.4.2 阶段 C：一键脱敏诊断包 ================= */
var DIAG_BUNDLE_ERR = {
  out_dir_not_found: "导出目录不存在（/sdcard/Download）",
  out_dir_not_writable: "导出目录不可写，请检查存储空间或权限",
  archive_failed: "打包失败（tar 返回错误）",
  archive_empty: "打包结果为空",
  log_dir_unavailable: "模块日志目录不可用",
  tmp_dir_unavailable: "临时目录创建失败",
  redact_failed: "脱敏过滤失败，已中止导出"
};

var diagBundleBusy = false;

function fmtBundleSize(n) {
  n = Number(n);
  if (!isFinite(n) || n < 0) return "未知大小";
  if (n >= 1048576) return (n / 1048576).toFixed(1) + " MB";
  if (n >= 1024) return (n / 1024).toFixed(1) + " KB";
  return n + " B";
}

function setDiagBundleResult(text, isErr) {
  var box = $("diagBundleResult");
  if (!box) return;
  box.textContent = text || "";
  box.hidden = !text;
  if (isErr) box.classList.add("err"); else box.classList.remove("err");
}

function setDiagBundleBusy(on) {
  var btn = $("exportDiagBundleBtn");
  if (!btn) return;
  btn.disabled = !!on;
  btn.textContent = on ? "正在打包…" : "导出脱敏诊断包";
}

export function isDiagBundleBusy() { return diagBundleBusy; }

export async function exportDiagBundle() {
  if (diagBundleBusy) return false;
  diagBundleBusy = true;
  setDiagBundleBusy(true);
  setDiagBundleResult("正在打包脱敏诊断包…", false);
  try {
    var res = await execAsync(sh("diag_bundle"), 30000);
    var kv = parseKV(res.out);
    if (isCmdOk(res, kv)) {
      var p = kv.PATH || "";
      setDiagBundleResult("已导出：" + p + "\n体积：" + fmtBundleSize(kv.SIZE), false);
      toast("脱敏诊断包已导出");
      return true;
    }
    var code = String((kv && (kv.ERR || kv.CODE)) || "");
    var msg = DIAG_BUNDLE_ERR[code]
      ? DIAG_BUNDLE_ERR[code] + "（" + code + "）"
      : formatCmdError(res, kv, "导出脱敏诊断包失败");
    setDiagBundleResult(msg, true);
    toast("脱敏诊断包导出失败");
    return false;
  } catch (e) {
    setDiagBundleResult("导出失败：" + ((e && e.message) || e), true);
    toast("脱敏诊断包导出失败");
    return false;
  } finally {
    diagBundleBusy = false;
    setDiagBundleBusy(false);
  }
}

/* ================= 首次设置向导 ================= */
var wizard = {
  probe: null, page: 0, total: 6, timer: null, remain: 15,
  values: { apk: "0", shutdown: "2800", bright: "0", touch: "120", pps5a: "0", lowbatt: "0", volume: "30", zram: "0", zramSize: "16384", zramAlgo: "" }
};

function wizApkAction(p) {
  if (!p || p.PROBE_BUNDLED_APK !== "1") return "none";
  var bundled = parseInt(p.PROBE_BUNDLED_VER, 10) || 0;
  if (p.PROBE_APK_INSTALLED !== "1") return "install";
  var cur = parseInt(p.PROBE_APK_VERSION, 10) || 0;
  return bundled > cur ? "update" : "current";
}

function wizDefaults(p) {
  var action = wizApkAction(p);
  var algos = String(p.PROBE_ZRAM_ALGOS || "").split(/\s+/).filter(Boolean);
  var defAlgo = String(p.PROBE_ZRAM_DEFAULT_ALGO || "").trim();
  if (!defAlgo) defAlgo = algos.indexOf("lz4") >= 0 ? "lz4" : (algos[0] || "");
  wizard.values = {
    apk: (action === "install" || action === "update") ? "1" : "0",
    shutdown: "2800",
    bright: "0",
    touch: "120",
    pps5a: p.PROBE_DTBO_5A === "1" ? "1" : "0",
    lowbatt: "0",
    volume: "30",
    zram: "0",
    zramSize: String(p.PROBE_ZRAM_DEFAULT_MB || "16384"),
    zramAlgo: defAlgo
  };
}

function wizConclusion(p) {
  var dev = (p.PROBE_MODEL || "") + " " + (p.PROBE_DEVICE || "");
  if (!/PKR110|Ace5Pro|ace5pro|Ace 5 Pro/i.test(dev)) return "不兼容（非 PKR110，仅适配 Ace 5 Pro）";
  if (p.PROBE_KO_KMI_OK !== "1") return "用户态降级（KMI 不匹配，KO 不加载）";
  if (p.PROBE_KO_LOADED === "1" && p.PROBE_HOOK_OK !== "1") return "用户态降级（KO 探针异常）";
  if (p.PROBE_KO_LOADED === "1") return "全功能（KO 已加载，钩子正常）";
  return "全功能（KO 可加载，重启后生效）";
}

function wizTimerText() {
  var el = $("wizardTimer");
  if (!el) return;
  if (wizard.page >= wizard.total - 1) { el.textContent = ""; return; }
  el.textContent = wizard.remain + " 秒后按默认继续";
}

function wizStopTimer() {
  if (wizard.timer) { clearInterval(wizard.timer); wizard.timer = null; }
}

function wizStartTimer() {
  wizStopTimer();
  if (wizard.page >= wizard.total - 1) { wizTimerText(); return; }
  wizard.remain = 15;
  wizTimerText();
  wizard.timer = setInterval(function () {
    wizard.remain -= 1;
    if (wizard.remain <= 0) { wizNext(); return; }
    wizTimerText();
  }, 1000);
}

function wizResetTimer() {
  wizard.remain = 15;
  wizTimerText();
}

function wizClose() {
  wizStopTimer();
  var layer = $("wizardLayer");
  if (layer) layer.hidden = true;
}

function wizMarkDone() {
  return execAsync(sh("first_run_done"), 8000).catch(function () {});
}

function wizItem(parent, title, desc) {
  var item = document.createElement("div");
  item.className = "wizard-item";
  var t = document.createElement("div");
  t.className = "wizard-item-title";
  t.textContent = title;
  item.appendChild(t);
  if (desc) {
    var d = document.createElement("div");
    d.className = "wizard-item-desc";
    d.textContent = desc;
    item.appendChild(d);
  }
  parent.appendChild(item);
  return item;
}

function wizOpts(item, options, key, onChange) {
  var grp = document.createElement("div");
  grp.className = "wizard-opts";
  options.forEach(function (o) {
    var b = document.createElement("button");
    b.type = "button";
    b.className = "wizard-opt" + (wizard.values[key] === o.value ? " on" : "");
    b.textContent = o.label;
    b.addEventListener("click", function () {
      wizard.values[key] = o.value;
      var all = grp.querySelectorAll(".wizard-opt");
      for (var i = 0; i < all.length; i++) all[i].classList.toggle("on", all[i] === b);
      wizResetTimer();
      if (onChange) onChange(o.value);
    });
    grp.appendChild(b);
  });
  item.appendChild(grp);
}

function wizRender() {
  var body = $("wizardBody");
  if (!body) return;
  body.textContent = "";
  var p = wizard.probe || {};
  var page = wizard.page;
  var titles = ["兼容性检测", "壳子与解容", "亮屏快充与触控", "5A PPS 与防超级省电", "媒体音量与 ZRAM", "完成"];
  if ($("wizardTitle")) $("wizardTitle").textContent = titles[page] || "首次设置";
  if ($("wizardStep")) $("wizardStep").textContent = (page + 1) + " / " + wizard.total;
  if ($("wizardNext")) $("wizardNext").textContent = page >= wizard.total - 1 ? "完成" : "下一页";
  if ($("wizardSkip")) $("wizardSkip").hidden = page >= wizard.total - 1;

  if (page === 0) {
    var rows = [
      ["机型", (p.PROBE_MODEL || "—") + " / " + (p.PROBE_DEVICE || "—")],
      ["系统", (p.PROBE_BUILD || "—") + "（Android " + (p.PROBE_ANDROID || "—") + "）"],
      ["内核", (p.PROBE_KERNEL || "—") + " · KMI " + (p.PROBE_KMI || "未识别")],
      ["Root", p.PROBE_ROOT || "未知"],
      ["KO", (p.PROBE_KO_KMI_OK === "1" ? "KMI 匹配" : "KMI 不匹配") + "，" + (p.PROBE_KO_LOADED === "1" ? "已加载" : "未加载") + "，探针 " + (p.PROBE_HOOK_OK === "1" ? "正常" : "未就绪")],
      ["dtbo 5A PPS", p.PROBE_DTBO_5A === "1" ? "已解锁" : (p.PROBE_DTBO_5A === "0" ? "未解锁" : "未知")],
      ["下载器", ((p.PROBE_CURL === "1" ? "curl " : "") + (p.PROBE_BUSYBOX === "1" ? "busybox" : "")).trim() || "无"],
      ["电池 SOH", p.PROBE_SOH ? p.PROBE_SOH + "%" : "—"]
    ];
    var box = document.createElement("div");
    box.className = "wizard-probe";
    rows.forEach(function (r) {
      var d = document.createElement("div");
      var sp = document.createElement("span"); sp.textContent = r[0];
      var b = document.createElement("b"); b.textContent = r[1];
      d.appendChild(sp); d.appendChild(b); box.appendChild(d);
    });
    body.appendChild(box);
    var c = document.createElement("div");
    c.className = "wizard-concl";
    c.textContent = "结论：" + wizConclusion(p);
    body.appendChild(c);
  } else if (page === 1) {
    var action = wizApkAction(p);
    if (action === "install") {
      var it = wizItem(body, "安装 APK 壳子", "把 WebUI 包成独立桌面应用；不装也可以从 KSU 管理器打开 WebUI。");
      wizOpts(it, [{ label: "安装", value: "1" }, { label: "不安装", value: "0" }], "apk");
    } else if (action === "update") {
      var it2 = wizItem(body, "更新 APK 壳子", "已装 v" + (p.PROBE_APK_NAME || p.PROBE_APK_VERSION || "?") + "，模块内置 v" + (p.PROBE_BUNDLED_VER || "?") + "。");
      wizOpts(it2, [{ label: "更新", value: "1" }, { label: "不更新", value: "0" }], "apk");
    } else if (action === "current") {
      wizItem(body, "APK 壳子", "已是最新（v" + (p.PROBE_APK_NAME || p.PROBE_APK_VERSION || "?") + "）。");
    } else {
      wizItem(body, "APK 壳子", "模块未内置壳子，可到 Release 页面下载。");
    }
    var it3 = wizItem(body, "解容", "降低软件关机电压，多榨出少量电量；压得过低可能低电量随机掉电，建议不低于 2800mV。");
    wizOpts(it3, [{ label: "不解容", value: "0" }, { label: "解容到 2800mV", value: "2800" }, { label: "稍后自定义", value: "skip" }], "shutdown");
  } else if (page === 2) {
    var it4 = wizItem(body, "亮屏快充", "开启后接管亮屏充电电流上限（默认 8000mA），亮屏充电更快；会增加发热，长时间高负载可能触发温控降流。");
    wizOpts(it4, [{ label: "开", value: "1" }, { label: "关", value: "0" }], "bright");
    var it5 = wizItem(body, "触控采样率", "120Hz 为系统默认；提高采样率更跟手但更耗电，部分屏幕可能不支持。");
    wizOpts(it5, [{ label: "120（默认）", value: "120" }, { label: "240", value: "240" }, { label: "360", value: "360" }, { label: "自定义", value: "skip" }], "touch");
  } else if (page === 3) {
    var it6 = wizItem(body, "5A PPS", "可刷修改版 DTBO，或使用免 DTBO 内核 55W 补丁（默认关闭）。" + (p.PROBE_DTBO_5A === "1" ? "检测到 dtbo 已解锁。" : (p.PROBE_DTBO_5A === "0" ? "检测到 dtbo 未解锁。" : "无法确认 dtbo 状态，默认关闭。")));
    wizOpts(it6, [{ label: "开", value: "1" }, { label: "关", value: "0" }], "pps5a");
    var it7 = wizItem(body, "防超级省电", "防止系统在低电量时进入超级省电；native 会修改系统策略并自动备份/恢复，dumpsys 仅在 ≤2% 时伪装电量。");
    wizOpts(it7, [{ label: "关", value: "0" }, { label: "native", value: "native" }, { label: "dumpsys", value: "dumpsys" }], "lowbatt");
  } else if (page === 4) {
    var it8 = wizItem(body, "媒体音量", "调整媒体音量总阶数；原厂 = 不修改，重启后生效。");
    wizOpts(it8, [{ label: "原厂", value: "0" }, { label: "适中 30", value: "30" }, { label: "均衡 50", value: "50" }, { label: "自定义", value: "skip" }], "volume");
    var it9 = wizItem(body, "ZRAM 内存压缩", "开机时按配置重建 zram0；不接管则保持系统默认。");
    wizOpts(it9, [{ label: "不接管", value: "0" }, { label: "接管", value: "1" }], "zram", function () { wizRender(); });
    if (wizard.values.zram === "1") {
      var gb = Math.round((parseInt(wizard.values.zramSize, 10) || 0) / 1024);
      var it10 = wizItem(body, "ZRAM 容量", "按本机内存推荐，默认 " + gb + "G。");
      wizOpts(it10, [
        { label: "10G", value: "10240" }, { label: "12G", value: "12288" }, { label: "16G", value: "16384" },
        { label: "20G", value: "20480" }, { label: "24G", value: "24576" }
      ], "zramSize");
      var algos = String(p.PROBE_ZRAM_ALGOS || "").split(/\s+/).filter(Boolean);
      if (!algos.length) algos = [wizard.values.zramAlgo || "lz4"];
      var it11 = wizItem(body, "ZRAM 类型", "本机支持：" + algos.join(" / ") + "；默认 " + (wizard.values.zramAlgo || "lz4") + "。");
      wizOpts(it11, algos.map(function (a) { return { label: a, value: a }; }), "zramAlgo");
    }
  } else {
    var em = document.createElement("div");
    em.className = "wizard-emoji";
    em.textContent = "😋";
    body.appendChild(em);
    var tip = document.createElement("div");
    tip.className = "wizard-done-tip";
    tip.textContent = "设置完成，点击下方「完成」进入正式界面";
    body.appendChild(tip);
  }
  wizTimerText();
}

function wizNext() {
  if (wizard.page >= wizard.total - 1) { wizFinish(); return; }
  wizard.page += 1;
  wizRender();
  wizStartTimer();
}

function wizBuildPairs() {
  var v = wizard.values;
  var pairs = [];
  if (v.shutdown === "0") pairs.push("SHUTDOWN_ENABLE=0");
  else if (v.shutdown === "2800") pairs.push("SHUTDOWN_ENABLE=1", "GAUGE_SHUTDOWN_VOLTAGE=2800", "GAUGE_TERM_VOLTAGE=2800", "SHUTDOWN_TERM_ENABLE=0");
  pairs.push("BRIGHT_SCREEN_CAP_ENABLE=" + (v.bright === "1" ? "1" : "0"));
  if (v.touch === "120" || v.touch === "240" || v.touch === "360") {
    pairs.push("TOUCH_ENABLE=1", "TOUCH_RATE=" + v.touch);
  }
  pairs.push("PPS_5A_ENABLE=" + (v.pps5a === "1" ? "1" : "0"));
  if (v.lowbatt === "0") pairs.push("LOW_BATT_HOLD_ENABLE=0");
  else if (v.lowbatt === "native" || v.lowbatt === "dumpsys") pairs.push("LOW_BATT_HOLD_ENABLE=1", "LOW_BATT_HOLD_MODE=" + v.lowbatt);
  if (v.volume === "0" || v.volume === "30" || v.volume === "50") pairs.push("MEDIA_VOLUME_STEPS=" + v.volume);
  if (v.zram === "1") pairs.push("ZRAM_ENABLE=1", "ZRAM_SIZE_MB=" + v.zramSize, "ZRAM_ALGO=" + v.zramAlgo);
  else pairs.push("ZRAM_ENABLE=0");
  return pairs;
}

async function wizFinish() {
  wizStopTimer();
  var pairs = wizBuildPairs();
  var quoted = pairs.map(function (x) { return "'" + x + "'"; }).join(" ");
  setBusy(true);
  try {
    var res = await execAsync(sh("set_conf " + quoted), 60000);
    var kv = parseKV(res.out);
    var ok = isCmdOk(res, kv);
    if (!ok) toast(formatCmdError(res, kv, "保存设置失败"));
    var action = wizApkAction(wizard.probe || {});
    if (ok) {
      await wizMarkDone();
      if (wizard.values.apk === "1" && (action === "install" || action === "update")) {
        var r2 = await execAsync(sh("install_apk"), 120000);
        var kv2 = parseKV(r2.out);
        if (isCmdOk(r2, kv2)) toast(action === "update" ? "壳子已更新" : "壳子已安装");
        else toast("壳子安装失败：" + (kv2.DETAIL || kv2.ERR || "未知"));
      }
    }
    wizClose();
    await hooks.loadStatus(true);
    if (ok) toast("设置已应用");
  } catch (e) {
    toast("保存失败：" + ((e && e.message) || e));
  } finally {
    setBusy(false);
  }
}

function wizSkip() {
  wizStopTimer();
  wizMarkDone().then(function () {
    wizClose();
    toast("已跳过设置，可随时在「其他设置 · 维护」里重新运行向导");
  });
}

function wizStart(p) {
  wizard.probe = p || {};
  wizDefaults(wizard.probe);
  wizard.page = 0;
  var layer = $("wizardLayer");
  if (!layer) return;
  layer.hidden = false;
  wizRender();
  wizStartTimer();
}

function wizProbeAndStart() {
  if (!hasKsu()) return;
  execAsync(sh("probe"), 15000).then(function (r) {
    var kv = parseKV(r.out);
    if (!isCmdOk(r, kv)) { toast("兼容性检测失败"); return; }
    wizStart(kv);
  }).catch(function () {});
}

export function maybeStartWizard() {
  if (!hasKsu()) return;
  execAsync(sh("probe"), 15000).then(function (r) {
    var kv = parseKV(r.out);
    if (!isCmdOk(r, kv)) return;
    if (kv.PROBE_FIRST_RUN_DONE === "1") return;
    wizStart(kv);
  }).catch(function () {});
}

export function bindWizard() {
  onEl("wizardNext", "click", wizNext);
  onEl("wizardSkip", "click", wizSkip);
  onEl("runWizardBtn", "click", wizProbeAndStart);
}
