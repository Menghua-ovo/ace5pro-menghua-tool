/* 梦华萤律（Menghua Tempo）WebUI —— state 模块（由 webroot-src 构建为 webroot/app.js） */
import { $ } from "./bridge.js";

export var state = {
  appNames: {},
  tab: "overview",
  subpage: null,
  subpageScroll: { overview: 0, charging: 0, features: 0, diag: 0, settings: 0 },
  subpageReturnEl: null,
  overviewReturnScroll: 0,
  status: null,
  formBaseline: null,
  dirty: false,
  hvUnlocked: false,
  logFilter: "all",
  rawLogs: "",
  csvLoaded: false,
  csvLoading: false,
  csvPoints: [],
  csvDetail: null,
  csvSessionsCache: [],
  csvSeries: { power: true, current: true, temp: true, soc: false, vbat: false },
  csvScrubIdx: null,
  touchCustomOpen: false,
  volumeCustomOpen: false,
  zramCustomOpen: false,
  zramAlgoSig: "",
  appChargeProfile: "gentle",
  liveBuf: [],
  liveWasOnline: null,
  healthOpen: false,
  busy: false,
  statusLoadedOnce: false,
  statusFailed: false,
  statusErrorText: "",
  lastStatusAt: 0,
  lastProtection: null,
  fontScaleMode: "system",
  hostFontScale: 1.0,
  uiDensity: "expert",
  themePreset: "tempo_mint",
  subcardStyle: "pearl",
  predBack: true,
  edgeBack: true,
  pageSwipeMode: "cross_lock",
  uiZoom: 1.0,
  ignoreHomeWarn: false,
  touchSelectedName: "",
  touchDelErrors: {},
  favorites: [],
  homeConfig: null,
  themeCombos: [],
  recentChanges: [],
  pendingItems: [],
  batteryTrendRange: "30d",
  batteryTrendMetric: "cap",
  lastConflictScanAt: "",
  lastNodesRefreshAt: ""
};

/* 运行期共享状态：供多个模块读写的可变字段（ESM 导入绑定只读，故集中到对象属性） */
export var runtime = {
  csvDetailPlot: null,
  scrubX: 0,
  scrubPending: false,
  csvScrubbing: false,
  modalCallback: null,
  mutationGen: 0,
  appSearchTimer: null
};

/* 跨模块回调注入：main.js 初始化时挂上 overview/diag 的加载函数，避免模块循环依赖 */
export var hooks = {
  loadStatus: null,
  loadDiag: null,
  onSubpageOpen: null,
  onAmoledApplied: null,
  refreshConfTxn: null
};

/* UI 偏好读写（localStorage 不可用时静默回退） */
export function readUiPref(key, fallback) {
  try {
    var v = localStorage.getItem(key);
    return v || fallback;
  } catch (e) { return fallback; }
}

export function writeUiPref(key, val) {
  try { localStorage.setItem(key, val); } catch (e) {}
}

export function setBusy(on) {
  state.busy = !!on;
  var bar = $("busyBar");
  if (bar) bar.hidden = !on;
}
