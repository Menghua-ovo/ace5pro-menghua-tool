/* 梦华 Ace 5 Pro 工具箱 WebUI —— constants 模块（由 webroot-src 构建为 webroot/app.js） */

export var DEFAULT_MODULE_DIR = "/data/adb/modules/menghua_ace5pro";
export var POLL_MS = 2500;
export var OP_TIMEOUT_MS = 25000;
export var CSV_NAME_RE = /^(?:menghua_ace5pro-run|cvchg-run)-[0-9]{1,20}\.csv(\.gz)?$/;
export var UI_STYLE_KEY = "mht_ui_style";
export var UI_THEME_KEY = "mht_theme";
export var UI_STYLE_LABELS = { miuix: "MIUIX", material: "Material 3" };
export var UI_STYLE_ORDER = ["miuix", "material"];
export var ACCENT_KEY = "mht_accent";
export var ACCENT_DEFAULT = "#3482ff";
export var DTBO_TOOL_PKG = "com.menghuaovo.ace5pro.dtbotweaker";
export var DTBO_REPO_URL = "https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker";

export var PROTO_MAP = {
  "0": "未接入",
  "1": "USB SDP",
  "2": "USB CDP",
  "4": "DCP 5V",
  "6": "PD (不接管)",
  "8": "PPS",
  "14": "SVOOC",
  "15": "UFCS"
};

export var PHASE_MAP = {
  engaged:      { text: "控充接管", cls: "ok" },
  cv_only:      { text: "CV 只降不升", cls: "ok" },
  terminated:   { text: "满充待拔线", cls: "ok" },
  done_full:    { text: "满充待拔线", cls: "ok" },
  waiting_plug: { text: "等待插电", cls: "" },
  waiting_hv:   { text: "5V 原厂涓流 · 未升压", cls: "" },
  boot_delay:   { text: "启动缓冲", cls: "warn" },
  hard_red:     { text: "红线降流", cls: "warn" },
  emerg:        { text: "急降保护", cls: "warn" },
  bus_drop:     { text: "掉 5V 释放", cls: "warn" },
  drop_latched: { text: "掉 5V 熔断", cls: "warn" },
  high_temp:    { text: "高温交还原厂", cls: "warn" },
  bypass:       { text: "系统旁路供电", cls: "warn" },
  unsupported:  { text: "协议旁路", cls: "offline" },
  no_cap:       { text: "功率未知旁路", cls: "offline" },
  failsafe:     { text: "FAILSAFE 锁存", cls: "danger" },
  stopped:      { text: "服务已停用", cls: "offline" },
  idle:         { text: "待机", cls: "offline" }
};

export var ERR_MAP = {
  menghua_ace5pro_not_loaded: "PKR110 内核模块未加载",
  invalid_temp_bounds: "高温退回阈值无效：需满足 30°C ≤ 恢复 < 退回 ≤ 49.5°C",
  invalid_value: "参数超出安全校验范围，请检查输入",
  fv_lt_setpoint: "FV 节点上限 FV_TARGET 不能小于恒压目标 SETPOINT",
  pps_sp_needs_ladder: "关闭阶梯钩子前，请先将 PPS_SETPOINT 降至 ≤4490mV",
  write_failed: "写入配置或节点失败",
  lock_busy: "配置文件正被占用，请稍后重试",
  not_found: "目标文件不存在",
  invalid_filename: "无效的记录文件名",
  csv_in_use: "当前记录正在写入中，请先停止充电接管后再删除",
  delete_failed: "删除记录文件失败",
  mkdir_failed: "创建 Download 导出目录失败",
  copy_failed: "导出复制失败",
  no_ksu: "未检测到 KernelSU WebUI 环境",
  unknown_key: "未知配置键名",
  invalid_arg: "命令参数无效",
  unknown_cmd: "未知后端命令",
  missing_common_sh: "缺少核心组件 bin/menghua_core，模块文件可能不完整",
  timeout: "命令执行超时，请稍后重试",
  all_protocols_disabled: "至少保留一种快充协议，不能同时关闭 UFCS / VOOC / PPS",
  use_set_conf: "请通过配置开关修改内核钩子，禁止直接启用内核节点",
  controller_running: "充电中请先停止接管"
};

export var CSV_SERIES_META = [
  { key: "power",   label: "功率", unit: "W",  color: "var(--mx-primary)", dec: 1 },
  { key: "current", label: "电流", unit: "mA", color: "var(--mx-curr)",    dec: 0 },
  { key: "temp",    label: "温度", unit: "°C", color: "var(--mx-amber)",   dec: 1 },
  { key: "soc",     label: "SOC",  unit: "%",  color: "var(--mx-soc)",     dec: 0 },
  { key: "vbat",    label: "电压", unit: "V",  color: "var(--mx-green)",   dec: 3 }
];

// Tab 2 全部表单字段统一定义：[confKey, inputId, label, scale, defaultVal, isHv]
export var FORM_FIELDS = [
  ["THERMAL_TARGET",          "inThermalTarget",    "目标平衡温度",             10, 500,   false],
  ["DERATE_FLOOR_MA",         "inThermalFloor",     "温控最低电流",             1,  910,   false],
  ["ENGAGE_MAX_TEMP",         "inEngageMaxTemp",    "退回阈值 MAX_TEMP",        10, 500,   false],
  ["ENGAGE_RESUME_TEMP",      "inEngageResumeTemp", "恢复阈值 RESUME_TEMP",     10, 480,   false],
  ["UFCS_CAP_MAX",            "inCapMax",           "UFCS 上限",               1,  13700, false],
  ["PPS_CAP_MAX",             "inPpsCapMax",        "PPS 电流封顶",            1,  5000,  false],
  ["SVOOC_CAP_MAX",           "inSvoocCapMax",      "SVOOC 电流封顶",          1,  9100,  false],
  ["SOC_CV_ONLY",             "inSocCv",            "SOC_CV_ONLY",             1,  85,    false],
  ["VBAT_CV_ONLY",            "inVbatCv",           "VBAT_CV_ONLY",            1,  4560,  false],
  ["MAX_REENGAGE",            "inMaxReengage",      "MAX_REENGAGE",            1,  3,     false],
  ["KP",                      "inKp",               "KP",                      1,  2,     false],
  ["KI",                      "inKi",               "KI",                      1,  1,     false],
  ["KD",                      "inKd",               "KD",                      1,  6,     false],
  ["TERM_CURR",               "inTermCurr",         "TERM_CURR",               1,  1100,  false],
  ["TERM_SOC",                "inTermSoc",          "TERM_SOC",                1,  100,   false],
  ["FULL_HOOK_MAX_TEMP",      "inFullHookTemp",     "FULL_HOOK_MAX_TEMP",      10, 500,   false],
  ["LADDER_MV_MARGIN",        "inLadderMargin",     "LADDER_MV_MARGIN",        1,  15,    false],
  ["RAMP_COARSE_MA",          "inRampCoarse",       "RAMP_COARSE_MA",          1,  500,   false],
  ["RAMP_COARSE_BELOW_PCT",   "inRampPct",          "RAMP_COARSE_BELOW_PCT",   1,  85,    false],
  ["TERM_COUNT",              "inTermCount",        "TERM_COUNT",              1,  3,     false],
  ["GAUGE_RATE",              "inGaugeRate",        "GAUGE_RATE",              1,  1000,  false],
  ["VOTABLE_DIV",             "inVotableDiv",       "VOTABLE_DIV",             1,  1,     false],
  ["SETPOINT",                "inSetpoint",         "SETPOINT",                1,  4560,  true],
  ["PPS_SETPOINT",            "inPpsSetpoint",      "PPS_SETPOINT",            1,  4550,  true],
  ["FV_TARGET",               "inFvTarget",         "FV_TARGET",               1,  4560,  true],
  ["WARN_ZONE",               "inWarnZone",         "WARN_ZONE",               1,  4500,  true],
  ["STOP_ZONE",               "inStopZone",         "STOP_ZONE",               1,  4530,  true],
  ["VOLT_MAX",                "inVoltMax",          "VOLT_MAX",                1,  4565,  true],
  ["HARD_RED",                "inHardRed",          "HARD_RED",                1,  4570,  true],
  ["FAILSAFE",                "inFailsafe",         "FAILSAFE",                1,  4575,  true],
  ["FAILSAFE_HOLD_TICKS",     "inFsHold",           "FAILSAFE_HOLD_TICKS",     1,  3,     true],
  ["FAILSAFE_RECOVER_MV",     "inFsRecover",        "FAILSAFE_RECOVER_MV",     1,  4200,  true],
  ["BRIGHT_SCREEN_CAP_MAX",   "inBrightCapMax",     "亮屏上限",                1,  8000, false],
  ["SCREEN_OFF_CAP_MAX",      "inScreenOffCap",     "息屏上限",                1,  13700, false],
  ["GAUGE_SHUTDOWN_VOLTAGE",  "inShutdownVolt",     "软件关机电压",            1,  2800, false],
  ["GAUGE_TERM_VOLTAGE",      "inTermVolt",         "电量计截止电压",          1,  2800, false],
  ["SHELL_TEMP_INJECT_VAL",   "inShellInjectVal",   "注入壳温",                10, 360,   false],
  ["DISPLAY_OC_DELAY_MS",     "inDisplayOcDelay",   "超频恢复延迟",            1,  800,   false],
  ["DISPLAY_OC_STEP_GAP_MS",  "inDisplayOcGap",     "跳板间隔",                1,  200,   false],
  ["CHARGE_LIMIT_SOC",        "inChargeLimitSoc",   "停充阈值",                1,  85,    false],
  ["CHARGE_LIMIT_HYST",       "inChargeLimitHyst",  "停充回差",                1,  3,     false],
  ["NIGHT_THERMAL_TARGET",    "inNightThermal",     "夜间温控目标",            10, 380,   false],
  ["NIGHT_CAP_MAX",           "inNightCap",         "夜间电流封顶",            1,  0,     false],
  ["APP_CHARGE_GENTLE_THERMAL", "inAppChargeThermal", "前台联动温和控温目标",  10, 390,   false],
  ["APP_CHARGE_CAP_MA",       "inAppChargeCap",     "前台联动限流上限",        1,  3000,  false],
  ["APP_CHARGE_BYPASS_MIN_SOC", "inAppChargeBypassSoc", "前台联动旁路最低电量", 1,  20,    false]
];

export var NOTE_EVENT_MAP = {
  BUS_DROP:          "掉 5V 释放",
  HARD_RED:          "硬红线降流",
  EMERG:             "急降保护",
  FAILSAFE:          "FAILSAFE 过压锁存",
  FAILSAFE_HOLD:     "FAILSAFE 锁存保持",
  FAILSAFE_RECOVER:  "FAILSAFE 解锁恢复",
  CV_ONLY:           "进入 CV 只降不升",
  TIMER_START:       "开始 Timer Reset",
  TIMER_DONE:        "Timer Reset 完成",
  TIMER_RESET:       "触发 Timer Reset",
  PROTO_LOST:        "协议掉线重协商",
  LADDER_DEAD:       "阶梯钩子停写",
  LADDER_NOHOOK:     "阶梯钩子未注册",
  DONE_FULL_RESUME:  "电量回落恢复接管",
  REENGAGE:          "重新接管",
  "RE-ENGAGE":       "重新接管",
  HIGH_TEMP_RELEASE: "高温退回原厂",
  HIGH_TEMP_HOLD:    "高温保持",
  HIGH_TEMP_RESUME:  "高温恢复",
  TERMINATE:         "满充终止",
  ENGAGE:            "开始接管",
  TFG_PROTECT:       "T_FG 降流保护",
  TFG_DERATE:        "T_FG 降流保护",
  PPS_FLOOR_RELIEF:  "PPS 底线释放",
  TR_GRACE_EXIT:     "高温恢复宽限退出",
  SVOOC_TR_LATCH:    "SVOOC 温控锁存",
  SVOOC_TR_VERIFY:   "SVOOC 温控校验",
  SVOOC_INIT_CAP:    "SVOOC 初始封顶",
  SHELL_INJECT:      "门控壳温注入",
  WARM_HOOK:         "WARM 温区扩展",
  FULL_HOOK:         "满充票拦截",
  LADDER_HOOK:       "阶梯末档改写",
  PLC_BYPASS:        "系统旁路供电",
  PLC_RESUME:        "旁路供电恢复",
  FAILSAFE_BREAKER:  "FAILSAFE 熔断",
  SOFT_CAP_LOCK:     "软上限锁定",
  HIGH_R_MODE:       "高内阻模式",
  IR_DROP_HOLD:      "内阻压降保持",
  LOW_TEMP_HOLD:     "低温保持",
  LOW_TEMP_RELEASE:  "低温释放",
  LOW_TEMP_RESUME:   "低温恢复"
};

/* V3.0 阶段 E：KMI / 钩子失败归因 / 门控壳温状态文案（与 src/rust/webui.rs、service.rs 取值对齐） */
export var KMI_STATUS_TEXT = {
  ok: "KMI 匹配",
  uname_spoof_suspect: "疑似 SuSFS 伪装 uname",
  nonstandard_kmi: "非标准 KMI",
  unknown: "KMI 未知"
};

export var HOOK_FAIL_SHORT = {
  none: "无",
  susfs_uname_spoof: "疑似 SuSFS 伪装 uname",
  nonstandard_kmi: "非标准 KMI",
  insmod_pending_guard: "防砖崩溃循环守卫",
  selinux_denied: "SELinux/权限拒载",
  vermagic_crc_mismatch: "vermagic/CRC 不匹配",
  kprobe_register_failed: "kprobe 注册失败",
  unknown: "未知原因"
};

export var HOOK_FAIL_TEXT = {
  none: "",
  susfs_uname_spoof: "检测到非标准 KMI / 疑似 SuSFS 伪装 uname：/proc/version 可解析出标准 GKI KMI，但 uname -r 被改写或两者不一致。请关闭 SuSFS 的 uname 伪装（或恢复原厂 GKI 内核）后重启；模块已 fail-closed 降级用户态控流，不会盲插 KO。",
  nonstandard_kmi: "检测到非标准 KMI：/proc/version 与 uname -r 均无法解析出标准 GKI KMI（内核被改动或非官方内核）。请刷回官方 6.6-android15-8-4k GKI 内核，或接受用户态降级控流；模块不会盲插 KO。",
  insmod_pending_guard: "上次 insmod 未返回，已触发防砖崩溃循环守卫：本次开机暂停加载 KO。请确认内核与模块版本匹配后重启；若已更换内核，删除 logs/.ko_insmod_pending 后再试。",
  selinux_denied: "KO 加载被 SELinux/权限拒绝（avc denied / permission denied）。请检查 KernelSU 的模块加载权限与 SELinux 策略，不要用强制 insmod 绕过。",
  vermagic_crc_mismatch: "KO vermagic/CRC 不匹配（invalid module format / version magic / no symbol version）。请确认内核为 6.6-android15-8-4k 且 KO 为同版本构建产物，禁止跨 KMI 搬运。",
  kprobe_register_failed: "KO 已插入但 kprobe 注册失败（探针未就绪）。请查看 dmesg 与 logs/menghua_ace5pro.log；模块已降级用户态控流，不会继续写内核钩子。",
  unknown: "未知钩子失败原因，已 fail-closed 降级用户态控流。请导出诊断包查看 logs/menghua_ace5pro.log 与 dmesg。"
};

export var SHELL_INJECT_STATE_TEXT = {
  unavailable: "节点不可用",
  off: "已关闭",
  active: "注入生效中",
  ht_restored: "高温恢复原厂",
  bypass_restored: "旁路恢复原厂",
  unplugged: "未插电",
  standby: "待接管",
  idle_proto: "协议未接管"
};

// 实时曲线：每 POLL_MS 采一点，保留最近 10 分钟（240 点）
export var LIVE_MAX = 240;

/* ================= 在线更新 ================= */
export var UPDATE_URLS = [
  "https://raw.githubusercontent.com/Menghua-ovo/ace5pro-menghua-tool/main/update.json",
  "https://cdn.jsdelivr.net/gh/Menghua-ovo/ace5pro-menghua-tool@main/update.json"
];
export var UPDATE_HOSTS = ["github.com", "raw.githubusercontent.com", "objects.githubusercontent.com", "cdn.jsdelivr.net"];

export var UPDATE_ERR = {
  cancelled: "已取消更新",
  download_failed: "下载失败（网络或服务器返回错误）",
  download_timeout: "下载超时",
  sha_failed: "校验失败（无法计算 SHA-256）",
  sha_mismatch: "校验失败（SHA-256 不匹配）",
  install_failed: "安装失败（ksud / magisk 返回错误）",
  apk_sha_failed: "APK 校验失败（无法计算 SHA-256）",
  apk_sha_mismatch: "APK 校验失败（SHA-256 不匹配）",
  apk_install_failed: "APK 安装失败（pm install 返回错误）",
  manifest_no_sha256: "更新清单缺少有效的 SHA-256，已拒绝更新",
  manifest_bad_url: "更新地址不在允许的域名内",
  read_prop_failed: "读取模块版本失败",
  bad_manifest: "更新清单格式错误",
  no_downloader: "设备上没有 curl 或 busybox，无法下载"
};

/* ================= 充电会话（独立实现，不依赖旧的 csvSelect 渲染） ================= */










/* ================= 应用选择器 + 规则编辑 ================= */
/* 常见应用别名（拿不到系统 label，用内置表补中文名，搜「王者」也能命中） */
export var APP_ALIAS = {
  /* ---- 腾讯 · 游戏 ---- */
  "com.tencent.tmgp.sgame": "王者荣耀",
  "com.tencent.tmgp.pubgmhd": "和平精英",
  "com.tencent.tmgp.speedmobile": "QQ飞车",
  "com.tencent.tmgp.speed": "QQ飞车",
  "com.tencent.lolm": "英雄联盟手游",
  "com.riotgames.league.wildrift": "英雄联盟手游",
  "com.tencent.gamehelper.smoba": "掌上英雄联盟",
  "com.tencent.gamehelper.pg": "和平营地",
  "com.tencent.tmgp.dfm": "三角洲行动",
  "com.tencent.tmgp.cf": "穿越火线",
  "com.tencent.tmgp.dnf": "DNF手游",
  "com.tencent.tmgp.wuxia": "天涯明月刀",
  "com.tencent.tmgp.gnyx": "火影忍者",
  "com.tencent.KiHan": "火影忍者",
  "com.tencent.jkchess": "金铲铲之战",
  "com.tencent.tmgp.zzs": "火影忍者OL",
  "com.tencent.tmgp.qqsgs": "QQ三国",
  "com.tencent.tmgp.koei": "三国志战略版",
  "com.tencent.tmgp.legou": "乐高无限",
  "com.tencent.tmgp.ffom": "自由幻想",
  "com.tencent.tmgp.speed2": "QQ飞车",
  "com.tencent.tmgp.ddtank": "弹弹堂",
  /* ---- 腾讯 · 应用 ---- */
  "com.tencent.mm": "微信",
  "com.tencent.mobileqq": "QQ",
  "com.tencent.tim": "TIM",
  "com.tencent.wework": "企业微信",
  "com.tencent.mtt": "QQ浏览器",
  "com.tencent.qqlive": "腾讯视频",
  "com.tencent.qqmusic": "QQ音乐",
  "com.tencent.karaoke": "全民K歌",
  "com.tencent.androidqqmail": "QQ邮箱",
  "com.tencent.djcity": "腾讯文档",
  "com.tencent.start": "腾讯START",
  "com.tencent.weishi": "微视",
  "com.tencent.qqpim": "QQ同步助手",
  /* ---- 网易 ---- */
  "com.netease.party": "蛋仔派对",
  "com.netease.mrzh": "明日之后",
  "com.netease.g78na.gb": "第五人格",
  "com.netease.onmyoji": "阴阳师",
  "com.netease.cloudmusic": "网易云音乐",
  "com.netease.music": "网易云音乐",
  "com.netease.newsreader.activity": "网易新闻",
  "com.netease.nshm": "逆水寒",
  "com.netease.pm02": "暗黑破坏神不朽",
  "com.netease.acerola": "蛋仔派对",
  "com.netease.yhtj": "永劫无间手游",
  /* ---- 米哈游 / 库洛 ---- */
  "com.miHoYo.Yuanshen": "原神",
  "com.miHoYo.hkrpg": "崩坏星穹铁道",
  "com.miHoYo.bh3": "崩坏3",
  "com.miHoYo.zenless": "绝区零",
  "com.HoYoverse.hkrpgoversea": "崩铁国际服",
  "com.kurogame.mingchao": "鸣潮",
  "com.kurogame.kjq": "库街区",
  "com.kurogame.pgr": "战双帕弥什",
  /* ---- 字节 / 其他大厂 ---- */
  "com.ss.android.ugc.aweme": "抖音",
  "com.ss.android.article.news": "今日头条",
  "com.ss.android.ugc.live": "抖音火山版",
  "com.ss.android.article.lite": "头条极速版",
  "com.xingin.xhs": "小红书",
  "com.phoenix.read": "番茄小说",
  "com.sina.weibo": "微博",
  "com.zhihu.android": "知乎",
  "tv.danmaku.bili": "哔哩哔哩",
  "com.douban.frodo": "豆瓣",
  "com.taptap": "TapTap",
  "com.taptap.global": "TapTap国际",
  "com.taobao.taobao": "淘宝",
  "com.eg.android.AlipayGphone": "支付宝",
  "com.alibaba.android.rimet": "钉钉",
  "com.taobao.idlefish": "闲鱼",
  "com.cainiao.wireless": "菜鸟",
  "com.jingdong.app.mall": "京东",
  "com.xunmeng.pinduoduo": "拼多多",
  "com.achievo.vipshop": "唯品会",
  "com.sankuai.meituan": "美团",
  "me.ele": "饿了么",
  "com.autonavi.minimap": "高德地图",
  "com.baidu.BaiduMap": "百度地图",
  "com.baidu.searchbox": "百度",
  "com.UCMobile": "UC浏览器",
  "com.qiyi.video": "爱奇艺",
  "com.youku.phone": "优酷",
  "com.hunantv.imgo.activity": "芒果TV",
  "air.tv.douyu.android": "斗鱼",
  "com.duowan.kiwi": "虎牙直播",
  "com.xycz.simple_live": "Simple Live",
  "com.xunlei.downloadprovider": "迅雷",
  "com.netease.uuremote": "UU加速器",
  /* ---- 游戏 · 其他 ---- */
  "com.dts.freefireth": "Free Fire",
  "com.tencent.ig": "PUBG Mobile",
  "com.garena.game.codm": "使命召唤手游",
  "com.activision.callofduty.shooter": "使命召唤手游",
  "com.ea.gp.apexlegendsmobilefps": "Apex手游",
  "com.mobile.legends": "无尽对决",
  "com.supercell.clashofclans": "部落冲突",
  "com.supercell.brawlstars": "荒野乱斗",
  "com.levelinfinite.sgameGlobal": "王者荣耀国际服",
  "com.mojang.minecraftpe": "我的世界",
  "com.netease.mc": "我的世界网易版",
  "com.hottagames.yh.laohu": "元气骑士",
  "com.aliothmoon.maameow": "MAA",
  "com.hypergryph.arknights": "明日方舟",
  "com.hypergryph.arknights.bilibili": "明日方舟B服",
  "com.bilibili.fatego": "FGO",
  "com.miHoYo.bh3.bilibili": "崩坏3B服",
  /* ---- 系统 / 工具 ---- */
  "com.oplus.camera": "相机",
  "com.coloros.gallery3d": "相册",
  "com.coloros.calculator": "计算器",
  "com.coloros.calendar": "日历",
  "com.coloros.alarmclock": "时钟",
  "com.coloros.soundrecorder": "录音机",
  "com.coloros.note": "便签",
  "com.coloros.filemanager": "文件管理",
  "com.coloros.weather2": "天气",
  "com.android.settings": "设置",
  "com.android.chrome": "Chrome",
  "com.microsoft.emmx": "Edge",
  "com.google.android.youtube": "YouTube",
  "com.twitter.android": "X",
  "com.github.android": "GitHub",
  "com.termux": "Termux",
  "com.itos.metric.monitor": "Metric Monitor",
  "com.pmahz": "pmahz",
  "com.vasthread.webviewtv.v2": "WebViewTV",
  "bin.mt.plus": "MT管理器",
  "com.ireddragonicy.konabessnext": "Konabess",
  "cn.astriafr.acobattery": "ACO Battery",
  "com.dijia1124.plusplusbattery": "++Battery",
  "com.zte.smarthome": "中兴智慧生活",
  "com.MobileTicket": "铁路12306",
  "com.chinamworld.main": "中国建设银行",
  "cn.wps.moffice_eng": "WPS Office",
  "com.example.piliplus": "PiliPlus",
  "com.tencent.tmgp.pubgm": "和平精英",
  "com.tencent.tmgp.sgame.lite": "王者荣耀"
};

/* ================= V3.0.1 1D：ZRAM 算法说明 / 刷新率超频映射 ================= */

export var ZRAM_ALGO_DESC = {
  "lz4kds": "第三方 LZ4KD + SDDC 内存压缩模块",
  "lz4kd": "原厂低开销高速压缩",
  "zstd": "高压缩比",
  "lz4": "极速均衡",
  "lzo-rle": "兼容模式",
  "lzo": "兼容模式",
  "deflate": "经典压缩"
};

export var DISPLAY_OC_SKIP_TEXT = {
  "skip:dry_run": "当前为测试/预览模式，未实际下发",
  "skip:no_oc_mode": "当前未检测到 >120Hz 超频档位",
  "skip:target_not_found": "目标刷新率在当前分辨率档位表中不存在",
  "skip:parse_failed": "档位表解析失败",
  "skip:invalid_index": "模式索引无效",
  "skip:probe_unavailable": "当前环境不支持档位探测"
};

/* pps_unlock_stat 8 列：scan_ok captured active orig_ma cur_ma target_ma canary patched */
export function parsePpsUnlockStat(raw) {
  var parts = String(raw == null ? "" : raw).trim().split(/\s+/).filter(Boolean);
  if (parts.length < 8) return null;
  var nums = [];
  for (var i = 0; i < 8; i++) {
    if (!/^-?[0-9]+$/.test(parts[i])) return null;
    var n = Number(parts[i]);
    if (!isFinite(n)) return null;
    nums.push(n);
  }
  return {
    valid: true,
    scanOk: nums[0] !== 0,
    captured: nums[1] !== 0,
    active: nums[2] !== 0,
    origMa: nums[3],
    curMa: nums[4],
    targetMa: nums[5],
    canary: nums[6] !== 0,
    patched: nums[7]
  };
}

/* DISPLAY_SUPPORTED_HZ 逗号分隔 -> 升序去重整数数组 */
export function parseHzCsv(raw) {
  var seen = {};
  var out = [];
  var parts = String(raw == null ? "" : raw).split(",");
  for (var i = 0; i < parts.length; i++) {
    var t = String(parts[i]).trim();
    if (!/^[0-9]+$/.test(t)) continue;
    var n = Number(t);
    if (!isFinite(n) || n <= 0 || seen[n]) continue;
    seen[n] = 1;
    out.push(n);
  }
  out.sort(function (a, b) { return a - b; });
  return out;
}
