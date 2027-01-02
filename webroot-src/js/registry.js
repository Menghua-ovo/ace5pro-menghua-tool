/* 梦华萤律（Menghua Tempo）WebUI —— registry 模块（V3.4.0 阶段 5A）
 * 声明式功能 / 页面 / 设置项 / 术语 / 预留插槽单一事实源（纯数据与纯函数，无顶层 DOM 访问）。
 * 后续 V3.5.0+ 新增功能仅需在此登记 Schema 并挂载至标准分组槽或预留 data-slot，
 * 全局搜索、收藏夹、简洁/专家密度与无障碍标签自动继承生效。
 */

export var GROUP_SLOTS = [
  { id: "charging_core",    tab: "charging", label: "温控与保护" },
  { id: "charging_proto",   tab: "charging", label: "协议与提速" },
  { id: "charging_sched",   tab: "charging", label: "护电与调度" },
  { id: "charging_expert",  tab: "charging", label: "专家调参" },
  { id: "features_perf",    tab: "features", label: "性能" },
  { id: "features_sysbatt", tab: "features", label: "系统与电池" },
  { id: "features_daily",   tab: "features", label: "日常" },
  { id: "diag_health",      tab: "diag",     label: "电池与会话" },
  { id: "diag_tools",       tab: "diag",     label: "排障与体检" },
  { id: "settings_core",    tab: "settings", label: "应用与外观" }
];

/* 全站 20 个二级页 Schema（含第 20 页 overview:battery_detail，全量 ready: true + deviceScope） */
export var PAGE_REGISTRY = [
  {
    id: "overview:battery_detail",
    tab: "overview",
    groupSlot: "diag_health",
    title: "电池全部数据",
    techName: "batt_health / deep_spec",
    shortHint: "查看去虚标健康度、容量对比、电芯电压/压差与历史趋势。",
    keywords: ["电池", "健康度", "SOH", "FCC", "Qmax", "FV_DEC", "双电芯", "冰川", "压差", "循环", "趋势"],
    applyTiming: "instant",
    density: "both",
    deviceScope: "probe_gated",
    ready: true
  },
  {
    id: "charging:thermal",
    tab: "charging",
    groupSlot: "charging_core",
    title: "智能温控与亮屏快充",
    techName: "THERMAL_TARGET / BRIGHT_SCREEN_CAP",
    shortHint: "调节充电平衡温度与亮屏/息屏电流上限，应用后 1–2 秒热生效。",
    keywords: ["温控", "温度", "亮屏", "快充", "息屏", "电流", "thermal", "bright", "fcc"],
    applyTiming: "instant",
    density: "both",
    deviceScope: "universal",
    ready: true
  },
  {
    id: "charging:proto",
    tab: "charging",
    groupSlot: "charging_proto",
    title: "协议开关与 55W PPS",
    techName: "UFCS / SVOOC / PPS / PD_WIRED_BOOST",
    shortHint: "管理快充协议、55W PPS 激活策略与固定 9V PD 有线提速。",
    keywords: ["协议", "UFCS", "PPS", "SVOOC", "VOOC", "55W", "PD", "9V", "WIRED_ICL", "WIRED_FCC"],
    applyTiming: "replug",
    density: "both",
    deviceScope: "universal",
    ready: true
  },
  {
    id: "charging:limit",
    tab: "charging",
    groupSlot: "charging_sched",
    title: "自定义停充与临时充满",
    techName: "CHARGE_LIMIT / PLC_BYPASS",
    shortHint: "到达设定电量自动停充或转旁路供电，并支持本次临时充满 100%。",
    keywords: ["停充", "阈值", "旁路", "PLC", "临时充满", "护电池", "limit", "soc"],
    applyTiming: "instant",
    density: "both",
    deviceScope: "universal",
    ready: true
  },
  {
    id: "charging:night",
    tab: "charging",
    groupSlot: "charging_sched",
    title: "分时段 / 夜间慢充",
    techName: "NIGHT_MODE / NIGHT_THERMAL_TARGET",
    shortHint: "在设定时段内自动收紧温控与电流，支持跨午夜，时段外自动恢复。",
    keywords: ["夜间", "慢充", "分时段", "定时", "跨午夜", "夜间停充", "夜间暂缓停充", "定时充满", "起床充满", "night", "sleep"],
    applyTiming: "instant",
    density: "both",
    deviceScope: "universal",
    ready: true
  },
  {
    id: "charging:app",
    tab: "charging",
    groupSlot: "charging_sched",
    title: "前台应用联动充电",
    techName: "APP_CHARGE_RULES",
    shortHint: "按前台运行应用自动切换温和控温、限流或旁路策略，切出即还原。",
    keywords: ["应用", "前台", "联动", "游戏", "边玩边充", "旁路", "app"],
    applyTiming: "instant",
    density: "both",
    deviceScope: "universal",
    ready: true
  },
  {
    id: "charging:expert",
    tab: "charging",
    groupSlot: "charging_expert",
    title: "高级调参（专家模式）",
    techName: "PID / HOOK / FAILSAFE / FV_TARGET",
    shortHint: "调整高温退回、内核钩子、三协议封顶、恒压 PID 与过压保护阈值。",
    keywords: ["专家", "高级", "PID", "钩子", "hook", "failsafe", "过压", "壳温", "fv"],
    applyTiming: "instant",
    density: "expert",
    deviceScope: "universal",
    ready: true
  },
  {
    id: "features:zram",
    tab: "features",
    groupSlot: "features_perf",
    title: "ZRAM 内存压缩",
    techName: "ZRAM / LZ4KDS / SDDC",
    shortHint: "管理内存压缩容量与算法，PKR110 支持免冲突内置 LZ4KDS 侧载。",
    keywords: ["ZRAM", "内存", "压缩", "LZ4KDS", "LZ4KD", "SDDC", "zstd", "后台"],
    applyTiming: "reboot",
    density: "both",
    deviceScope: "universal",
    ready: true
  },
  {
    id: "features:display_oc",
    tab: "features",
    groupSlot: "features_perf",
    title: "亮屏 / 解锁恢复超频高刷",
    techName: "DISPLAY_OC_RESTORE",
    shortHint: "息屏或解锁后自动跳板恢复 141Hz/144Hz 等超频刷新率。",
    keywords: ["高刷", "刷新率", "超频", "144", "141", "130", "跳板", "display", "oc", "hz"],
    applyTiming: "instant",
    density: "both",
    deviceScope: "probe_gated",
    ready: true
  },
  {
    id: "features:touch",
    tab: "features",
    groupSlot: "features_perf",
    title: "触控采样率优化",
    techName: "TOUCH_RATE / touch_rules",
    shortHint: "设置全局触控采样率并按前台应用自动切换；24811 静态触控 XML 仅 PKR110 开机挂载。",
    keywords: ["触控", "采样率", "360", "240", "120", "touch", "游戏"],
    applyTiming: "instant",
    density: "both",
    deviceScope: "probe_gated",
    ready: true
  },
  {
    id: "features:app_workbench",
    tab: "features",
    groupSlot: "features_perf",
    title: "统一应用规则工作台",
    techName: "touch_rules + app_charge_rules",
    shortHint: "按应用一卡聚合触控采样率与前台联动充电策略，一次编辑两侧规则。",
    keywords: ["应用", "工作台", "触控", "采样率", "前台", "充电", "聚合", "app", "workbench"],
    applyTiming: "instant",
    density: "both",
    deviceScope: "universal",
    ready: true
  },
  {
    id: "features:volume",
    tab: "features",
    groupSlot: "features_daily",
    title: "媒体音量总阶数",
    techName: "ro.config.media_vol_steps",
    shortHint: "细化媒体音量调节步进（默认 30 阶），修改后重启生效。",
    keywords: ["音量", "阶数", "步进", "30", "50", "volume", "media_vol_steps"],
    applyTiming: "reboot",
    density: "both",
    deviceScope: "universal",
    ready: true
  },
  {
    id: "features:jierong",
    tab: "features",
    groupSlot: "features_sysbatt",
    title: "电池解容（底压校准）",
    techName: "GAUGE_SHUTDOWN_VOLTAGE",
    shortHint: "压低软件关机电压释放低电量余量，关闭或卸载自动还原原厂。",
    keywords: ["解容", "关机电压", "截止电压", "2800", "3100", "续航", "shutdown"],
    applyTiming: "instant",
    density: "both",
    deviceScope: "probe_gated",
    ready: true
  },
  {
    id: "features:super_ps",
    tab: "features",
    groupSlot: "features_sysbatt",
    title: "防超级省电",
    techName: "LOW_BATT_HOLD",
    shortHint: "阻止低电量时强制切入超级省电模式，支持原生策略与电量伪装。",
    keywords: ["防超级省电", "省电", "2%", "低电量", "super_ps", "low_batt"],
    applyTiming: "instant",
    density: "both",
    deviceScope: "universal",
    ready: true
  },
  {
    id: "diag:adv",
    tab: "diag",
    groupSlot: "diag_tools",
    title: "多协议握手与链路阻抗",
    techName: "adv_info",
    shortHint: "按需只读查看握手协议、适配器档位与输入/回路阻抗估算。",
    keywords: ["握手", "阻抗", "内阻", "线材", "适配器", "adv"],
    applyTiming: "instant",
    density: "expert",
    deviceScope: "universal",
    ready: true
  },
  {
    id: "diag:hooks",
    tab: "diag",
    groupSlot: "diag_tools",
    title: "进程、内核钩子与控制节点",
    techName: "cvchg.ko / Votable",
    shortHint: "自检守护进程、内核钩子健康态、KMI 核验与实时控制选票节点。",
    keywords: ["进程", "钩子", "节点", "KMI", "cvchg", "votable", "选票", "hook", "计数器", "唤醒", "跑电", "耗电", "零fork", "runtime"],
    applyTiming: "instant",
    density: "expert",
    deviceScope: "universal",
    ready: true
  },
  {
    id: "diag:conflicts",
    tab: "diag",
    groupSlot: "diag_tools",
    title: "冲突模块一键体检",
    techName: "conflicts_scan",
    shortHint: "只读排查同类充电、ZRAM、解容、触控或音量模块并引导处理。",
    keywords: ["冲突", "体检", "扫描", "避让", "conflict"],
    applyTiming: "instant",
    density: "both",
    deviceScope: "universal",
    ready: true
  },
  {
    id: "diag:logs",
    tab: "diag",
    groupSlot: "diag_tools",
    title: "日志、诊断包与维护重置",
    techName: "logs / diag_bundle / service",
    shortHint: "查看实时日志、导出脱敏诊断包，或重启/停用服务与恢复默认。",
    keywords: ["日志", "诊断包", "导出", "重置", "服务", "向导", "重启", "log", "bundle"],
    applyTiming: "instant",
    density: "both",
    deviceScope: "universal",
    ready: true
  },
  {
    id: "settings:appearance",
    tab: "settings",
    groupSlot: "settings_core",
    title: "外观与主题",
    techName: "theme / gesture / zoom / density / wallpaper",
    shortHint: "定制配色风格、全局壁纸、首页状态卡、交互手势、界面缩放、显示密度与无视主页警告。",
    keywords: ["外观", "主题", "壁纸", "字号", "大字", "缩放", "界面缩放", "80%", "手势", "预测性返回", "横移返回", "跨轴拦截", "无视警告", "隐藏警告", "简洁", "专家", "萤律青", "深色", "AMOLED", "主题方案"],
    applyTiming: "instant",
    density: "both",
    deviceScope: "universal",
    ready: true
  },
  {
    id: "settings:shell",
    tab: "settings",
    groupSlot: "settings_core",
    title: "「萤律」App 壳集成",
    techName: "com.menghua.tempo / Widget / Tile / Notify",
    shortHint: "一键安装或卸载桌面入口，管理 2×2 零耗电小组件、长按图标快捷动作、下拉磁贴、插电通知与拔线小结。",
    keywords: ["APK", "外壳", "萤律", "桌面", "安装", "卸载", "小组件", "widget", "快捷方式", "磁贴", "通知", "战报", "小结", "分享", "tile", "notify", "shell", "停充磁贴", "停充快捷开关"],
    applyTiming: "instant",
    density: "both",
    deviceScope: "universal",
    ready: true
  },
  {
    id: "settings:update",
    tab: "settings",
    groupSlot: "settings_core",
    title: "检查更新",
    techName: "update.json / SHA-256",
    shortHint: "分别核对梦华萤律模块与「萤律」App 最新版本并安全校验安装。",
    keywords: ["更新", "版本", "升级", "下载", "update", "sha256", "OTA差异", "兼容报告", "节点变化", "last_good_compat", "适配等级", "能力台账", "机型支持", "N03"],
    applyTiming: "reboot",
    density: "both",
    deviceScope: "universal",
    ready: true
  }
];

/* 技术字段 → 白话主名规范映射表（对齐 V3.4.0 任务书 5A-4） */
export var PLAIN_TERM_MAP = {
  WIRED_ICL:       { plain: "有线输入电流上限 (mA)", tech: "WIRED_ICL" },
  WIRED_FCC:       { plain: "电池充电电流上限 (mA)", tech: "WIRED_FCC" },
  BATT_FCC:        { plain: "满充容量 (mAh)",        tech: "BATT_FCC" },
  THERMAL_TARGET:  { plain: "温控目标",              tech: "THERMAL_TARGET" },
  Votable:         { plain: "限流规则与选票",        tech: "Votable" },
  ZRAM:            { plain: "内存压缩",              tech: "ZRAM / LZ4KDS" },
  LZ4KDS:          { plain: "压缩算法",              tech: "LZ4KDS" },
  Hook:            { plain: "内核钩子",              tech: "Hook / cvchg.ko" },
  FAILSAFE:        { plain: "过压保护",              tech: "FAILSAFE" },
  FV_DEC:          { plain: "浮充电压下调量 (mV)",   tech: "FV_DEC" },
  Qmax:            { plain: "电池化学容量",          tech: "Qmax" }
};

/* 核心配置项 Schema（供草稿差异提示、生效时机标注、全局搜索索引与高亮定位共用） */
export var SETTING_REGISTRY = [
  { id: "charge_enable",        confKey: "CHARGE_ENABLE",             pageId: "charging:thermal",   targetElId: "chargeEnableSwitch", groupSlot: "charging_core",   title: "充电接管总开关",       techName: "CHARGE_ENABLE",             unit: "",    applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["总开关", "接管", "控充"] },
  { id: "thermal_target",       confKey: "THERMAL_TARGET",            pageId: "charging:thermal",   targetElId: "inThermalTarget",    groupSlot: "charging_core",   title: "温控目标",             techName: "THERMAL_TARGET",            unit: "°C",  applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["温度", "温控", "thermal"] },
  { id: "bright_cap_max",       confKey: "BRIGHT_SCREEN_CAP_MAX",     pageId: "charging:thermal",   targetElId: "inBrightCapMax",     groupSlot: "charging_core",   title: "亮屏电流上限",         techName: "BRIGHT_SCREEN_CAP_MAX",     unit: "mA",  applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["亮屏", "快充", "电流"] },
  { id: "screen_off_cap_max",   confKey: "SCREEN_OFF_CAP_MAX",        pageId: "charging:thermal",   targetElId: "inScreenOffCap",     groupSlot: "charging_core",   title: "息屏电流上限",         techName: "SCREEN_OFF_CAP_MAX",        unit: "mA",  applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["息屏", "快充", "电流"] },
  { id: "pps_55w_ko",           confKey: "PPS_55W_KO_ENABLE",         pageId: "charging:proto",     targetElId: "pps5aSwitch",        groupSlot: "charging_proto",  title: "55W PPS 激活",         techName: "PPS_55W_KO_ENABLE",         unit: "",    applyTiming: "replug",  density: "both",   deviceScope: "universal",   keywords: ["55W", "PPS", "5A", "PPS_5A_ENABLE"] },
  { id: "pd_wired_boost",       confKey: "PD_WIRED_BOOST_ENABLE",     pageId: "charging:proto",     targetElId: "pdBoostSwitch",      groupSlot: "charging_proto",  title: "固定档 PD 9V 提速",    techName: "PD_WIRED_BOOST_ENABLE",     unit: "",    applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["PD", "9V", "充电宝", "提速"] },
  { id: "pd_wired_icl",         confKey: "PD_WIRED_ICL_MA",           pageId: "charging:proto",     targetElId: "inPdWiredIcl",       groupSlot: "charging_proto",  title: "有线输入电流上限",     techName: "WIRED_ICL",                 unit: "mA",  applyTiming: "instant", density: "expert", deviceScope: "universal",   keywords: ["ICL", "WIRED_ICL", "PD", "输入电流"] },
  { id: "pd_wired_fcc",         confKey: "PD_WIRED_FCC_MA",           pageId: "charging:proto",     targetElId: "inPdWiredFcc",       groupSlot: "charging_proto",  title: "电池充电电流上限",     techName: "WIRED_FCC",                 unit: "mA",  applyTiming: "instant", density: "expert", deviceScope: "universal",   keywords: ["FCC", "WIRED_FCC", "PD", "电池电流"] },
  { id: "charge_limit_soc",     confKey: "CHARGE_LIMIT_SOC",          pageId: "charging:limit",     targetElId: "inChargeLimitSoc",   groupSlot: "charging_sched",  title: "停充目标电量",         techName: "CHARGE_LIMIT_SOC",          unit: "%",   applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["停充", "电量", "80%", "85%"] },
  { id: "charge_limit_hyst",    confKey: "CHARGE_LIMIT_HYST",         pageId: "charging:limit",     targetElId: "inChargeLimitHyst",  groupSlot: "charging_sched",  title: "停充恢复回差",         techName: "CHARGE_LIMIT_HYST",         unit: "%",   applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["回差", "恢复", "停充"] },
  { id: "night_mode_enable",    confKey: "NIGHT_MODE_ENABLE",         pageId: "charging:night",     targetElId: "nightModeSwitch",    groupSlot: "charging_sched",  title: "启用夜间慢充",         techName: "NIGHT_MODE_ENABLE",         unit: "",    applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["夜间", "慢充", "分时段"] },
  { id: "night_start_hm",       confKey: "NIGHT_START_HM",            pageId: "charging:night",     targetElId: "inNightStart",       groupSlot: "charging_sched",  title: "夜间开始时间",         techName: "NIGHT_START_HM",            unit: "",    applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["开始时间", "夜间", "23:00"] },
  { id: "night_end_hm",         confKey: "NIGHT_END_HM",              pageId: "charging:night",     targetElId: "inNightEnd",         groupSlot: "charging_sched",  title: "夜间结束时间",         techName: "NIGHT_END_HM",              unit: "",    applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["结束时间", "夜间", "07:00"] },
  { id: "night_thermal_target", confKey: "NIGHT_THERMAL_TARGET",      pageId: "charging:night",     targetElId: "inNightThermal",     groupSlot: "charging_sched",  title: "夜间温控目标",         techName: "NIGHT_THERMAL_TARGET",      unit: "°C",  applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["夜间", "温控", "38"] },
  { id: "night_cap_max",        confKey: "NIGHT_CAP_MAX",             pageId: "charging:night",     targetElId: "inNightCap",         groupSlot: "charging_sched",  title: "夜间电流封顶",         techName: "NIGHT_CAP_MAX",             unit: "mA",  applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["夜间", "电流", "限流"] },
  { id: "night_hold_soc",       confKey: "NIGHT_HOLD_SOC",            pageId: "charging:night",     targetElId: "inNightHoldSoc",     groupSlot: "charging_sched",  title: "夜间暂缓停充阈值",     techName: "NIGHT_HOLD_SOC",            unit: "%",   applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["夜间停充", "夜间暂缓停充", "定时充满", "起床充满", "night", "hold"] },
  { id: "app_charge_thermal",   confKey: "APP_CHARGE_GENTLE_THERMAL", pageId: "charging:app",       targetElId: "inAppChargeThermal", groupSlot: "charging_sched",  title: "前台温和控温目标",     techName: "APP_CHARGE_GENTLE_THERMAL", unit: "°C",  applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["前台", "游戏", "温控"] },
  { id: "app_charge_cap",       confKey: "APP_CHARGE_CAP_MA",         pageId: "charging:app",       targetElId: "inAppChargeCap",     groupSlot: "charging_sched",  title: "前台限流上限",         techName: "APP_CHARGE_CAP_MA",         unit: "mA",  applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["前台", "限流", "游戏"] },
  { id: "app_charge_bypass",    confKey: "APP_CHARGE_BYPASS_MIN_SOC", pageId: "charging:app",       targetElId: "inAppChargeBypassSoc", groupSlot: "charging_sched", title: "旁路最低电量",        techName: "APP_CHARGE_BYPASS_MIN_SOC", unit: "%",   applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["旁路", "最低电量", "游戏"] },
  { id: "zram_size",            confKey: "ZRAM_SIZE_MB",              pageId: "features:zram",      targetElId: "zramSizeGroup",      groupSlot: "features_perf",   title: "内存压缩容量",         techName: "ZRAM_SIZE_MB",              unit: "MB",  applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["ZRAM", "内存", "压缩", "16G"] },
  { id: "zram_algo",            confKey: "ZRAM_ALGO",                 pageId: "features:zram",      targetElId: "zramAlgoTrigger",    groupSlot: "features_perf",   title: "压缩算法",             techName: "ZRAM_ALGO",                 unit: "",    applyTiming: "reboot",  density: "both",   deviceScope: "universal",   keywords: ["算法", "LZ4KDS", "zstd", "lz4"] },
  { id: "zram_lz4kds_builtin",  confKey: "ZRAM_LZ4KDS_BUILTIN",       pageId: "features:zram",      targetElId: "zramAlgoTrigger",    groupSlot: "features_perf",   title: "内置 LZ4KDS 驱动侧载", techName: "LZ4KDS / preinit",          unit: "",    applyTiming: "reboot",  density: "both",   deviceScope: "pkr110_only", keywords: ["LZ4KDS", "LZ4KD", "SDDC", "侧载", "PKR110"] },
  { id: "display_oc_delay",     confKey: "DISPLAY_OC_DELAY_MS",       pageId: "features:display_oc",targetElId: "inDisplayOcDelay",   groupSlot: "features_perf",   title: "超频恢复延迟",         techName: "DISPLAY_OC_DELAY_MS",       unit: "ms",  applyTiming: "instant", density: "expert", deviceScope: "probe_gated", keywords: ["高刷", "延迟", "指纹", "144"] },
  { id: "display_oc_gap",       confKey: "DISPLAY_OC_STEP_GAP_MS",    pageId: "features:display_oc",targetElId: "inDisplayOcGap",     groupSlot: "features_perf",   title: "跳板档位间隔",         techName: "DISPLAY_OC_STEP_GAP_MS",    unit: "ms",  applyTiming: "instant", density: "expert", deviceScope: "probe_gated", keywords: ["跳板", "间隔", "130", "144"] },
  { id: "touch_rate",           confKey: "TOUCH_RATE",                pageId: "features:touch",     targetElId: "touchRateGroup",     groupSlot: "features_perf",   title: "触控采样率",           techName: "TOUCH_RATE",                unit: "Hz",  applyTiming: "instant", density: "both",   deviceScope: "probe_gated", keywords: ["触控", "采样率", "360Hz"] },
  { id: "media_volume",         confKey: "MEDIA_VOLUME_STEPS",        pageId: "features:volume",    targetElId: "volumeStepsGroup",   groupSlot: "features_daily",  title: "媒体音量总阶数",       techName: "ro.config.media_vol_steps", unit: "阶",  applyTiming: "reboot",  density: "both",   deviceScope: "universal",   keywords: ["音量", "阶数", "30"] },
  { id: "shutdown_volt",        confKey: "GAUGE_SHUTDOWN_VOLTAGE",    pageId: "features:jierong",   targetElId: "inShutdownVolt",     groupSlot: "features_sysbatt",title: "软件关机电压",         techName: "GAUGE_SHUTDOWN_VOLTAGE",    unit: "mV",  applyTiming: "instant", density: "both",   deviceScope: "probe_gated", keywords: ["解容", "关机电压", "2800"] },
  { id: "term_volt",            confKey: "GAUGE_TERM_VOLTAGE",        pageId: "features:jierong",   targetElId: "inTermVolt",         groupSlot: "features_sysbatt",title: "电量计截止电压",       techName: "GAUGE_TERM_VOLTAGE",        unit: "mV",  applyTiming: "instant", density: "expert", deviceScope: "probe_gated", keywords: ["解容", "截止电压", "电量计"] },
  { id: "engage_max_temp",      confKey: "ENGAGE_MAX_TEMP",           pageId: "charging:expert",    targetElId: "inEngageMaxTemp",    groupSlot: "charging_expert", title: "高温退回阈值",         techName: "ENGAGE_MAX_TEMP",           unit: "°C",  applyTiming: "instant", density: "expert", deviceScope: "universal",   keywords: ["高温", "退回", "49.5"] },
  { id: "failsafe",             confKey: "FAILSAFE",                  pageId: "charging:expert",    targetElId: "inFailsafe",         groupSlot: "charging_expert", title: "过压保护线",           techName: "FAILSAFE",                  unit: "mV",  applyTiming: "instant", density: "expert", deviceScope: "universal",   keywords: ["过压", "锁存", "FAILSAFE"] },
  { id: "ui_pred_back",         confKey: "UI_PRED_BACK",              pageId: "settings:appearance", targetElId: "predBackRow",        groupSlot: "settings_core",   title: "预测性返回手势",       techName: "OnBackAnimationCallback",   unit: "",    applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["预测性返回", "返回", "手势", "交互", "侧滑"] },
  { id: "ui_edge_back",         confKey: "UI_EDGE_BACK",              pageId: "settings:appearance", targetElId: "edgeBackRow",        groupSlot: "settings_core",   title: "横移返回手势",         techName: "Edge Back Swipe",           unit: "",    applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["横移返回", "边缘", "滑动关闭", "手势", "上一页"] },
  { id: "ui_page_swipe",        confKey: "UI_PAGE_SWIPE",             pageId: "settings:appearance", targetElId: "pageSwipeModeBtn",   groupSlot: "settings_core",   title: "页面切换手势",         techName: "Cross-Axis Swipe",          unit: "",    applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["页面切换", "翻页手势", "跨轴拦截", "横滑"] },
  { id: "ui_global_zoom",       confKey: "UI_ZOOM",                   pageId: "settings:appearance", targetElId: "uiZoomBlock",        groupSlot: "settings_core",   title: "界面缩放",             techName: "Global UI Zoom (75%-125%)", unit: "%",   applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["界面缩放", "显示比例", "80%", "全局缩放", "DPI"] },
  { id: "ui_ignore_home_warn",  confKey: "UI_IGNORE_HOME_WARN",       pageId: "settings:appearance", targetElId: "ignoreHomeWarnRow",  groupSlot: "settings_core",   title: "无视主页警告",         techName: "Suppress Home Warnings",    unit: "",    applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["无视警告", "隐藏警告", "主页警告", "横幅", "免打扰"] },
  { id: "csv_max_files",        confKey: "CSV_MAX_FILES",             pageId: "diag:logs",          targetElId: "inCsvMaxFiles",      groupSlot: "diag_tools",      title: "会话归档保留份数",     techName: "CSV_MAX_FILES",             unit: "份",  applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["存储", "清理", "CSV", "保留", "预算"] },
  { id: "log_budget_mb",        confKey: "LOG_BUDGET_MB",             pageId: "diag:logs",          targetElId: "inLogBudgetMb",      groupSlot: "diag_tools",      title: "日志空间预算",         techName: "LOG_BUDGET_MB",             unit: "MB",  applyTiming: "instant", density: "both",   deviceScope: "universal",   keywords: ["存储", "日志", "预算", "清理"] }
];

/* 未来 V3.5.0+ 预留零占高扩展插槽清单（无数据时 0px 隐藏，绝不露空废卡） */
export var FUTURE_SLOTS = [
  "reason-timeline",
  "temp-session-card",
  "health-model-basis",
  "health-share-image",
  "bundle-preview"
];

/* 主题配色方案预设（出厂默认启用招牌主题「萤律青」，保留经典「默认蓝」随时一键切换） */
export var THEME_PRESETS = [
  {
    id: "tempo_mint",
    name: "萤律青",
    accentLight: "#0ea8a6",
    accentDark: "#4ae6ff",
    accentBase: "#0ea8a6",
    desc: "流萤晴空翡翠金（亮色）× 琉璃宝蓝蝶翼（深色）招牌主题（默认）"
  },
  {
    id: "default",
    name: "默认蓝",
    accentLight: "#245dc1",
    accentDark: "#91b5ff",
    accentBase: "#3482ff",
    desc: "经典高对比科技蓝"
  }
];

export var APPLY_TIMING_LABELS = {
  instant: "应用后热生效",
  replug: "重新拔插后生效",
  reboot: "需重启生效"
};

export function getPageMeta(id) {
  var k = String(id || "").trim();
  for (var i = 0; i < PAGE_REGISTRY.length; i++) {
    if (PAGE_REGISTRY[i].id === k) return PAGE_REGISTRY[i];
  }
  return null;
}

export function getSettingMeta(confKey) {
  var k = String(confKey || "").trim();
  for (var i = 0; i < SETTING_REGISTRY.length; i++) {
    if (SETTING_REGISTRY[i].confKey === k) return SETTING_REGISTRY[i];
  }
  return null;
}

export function getPlainTerm(tech) {
  var k = String(tech || "").trim();
  return PLAIN_TERM_MAP[k] || null;
}

export function applyTimingLabel(timing) {
  return APPLY_TIMING_LABELS[timing] || APPLY_TIMING_LABELS.instant;
}

export var SEARCH_SUGGESTIONS = ["电流", "旁路", "夜间", "144", "压缩", "健康度", "音量", "解容", "壁纸"];

/* V3.4.0 Wave 2：多机型分级判定（PKR110 深度定制 vs 其余欧加通用适配） */
export function detectDeviceTier(d) {
  d = d || {};
  if (d.ZRAM_LZ4KDS_BUILTIN_BLOCK_REASON === "unsupported_device_model") {
    return "oplus_universal";
  }
  var explicit = String(d.DEVICE_TIER || "").trim();
  if (explicit === "flagship_pkr110" || explicit === "oplus_universal") {
    return explicit;
  }
  var model = String(d.DEVICE_MODEL || d.PROBE_MODEL || "").trim();
  var dev = String(d.DEVICE_NAME || d.PROBE_DEVICE || "").trim();
  var combined = (model + " " + dev).trim();
  if (!combined) return "flagship_pkr110";
  return /PKR110|OP60EBL1|Ace\s*5\s*Pro|Ace5Pro/i.test(combined)
    ? "flagship_pkr110"
    : "oplus_universal";
}

export function isPkr110Device(d) {
  return detectDeviceTier(d) === "flagship_pkr110";
}

export function isBuiltinLz4kdsAllowed(d) {
  d = d || {};
  if (!isPkr110Device(d)) return false;
  if (d.ZRAM_LZ4KDS_BUILTIN_BLOCK_REASON === "unsupported_device_model") return false;
  return d.ZRAM_LZ4KDS_BUILTIN_SUPPORTED === "1" && d.ZRAM_LZ4KDS_CONFLICT !== "1";
}

export function searchRegistry(query, opts) {
  opts = opts || {};
  var q = String(query == null ? "" : query).trim().toLowerCase();
  var includePending = !!opts.includePending;
  var pkr110 = opts.deviceStatus ? isPkr110Device(opts.deviceStatus) : true;
  var out = [];
  for (var i = 0; i < PAGE_REGISTRY.length; i++) {
    var p = PAGE_REGISTRY[i];
    if (!includePending && !p.ready) continue;
    var title = (p.id === "features:zram" && pkr110) ? "ZRAM 与 LZ4KDS 内存压缩" : p.title;
    var blob = [title, p.title, p.techName, p.shortHint].concat(p.keywords || []).join(" ").toLowerCase();
    if (!q || blob.indexOf(q) >= 0) {
      out.push({
        kind: "page",
        id: p.id,
        pageId: p.id,
        tab: p.tab,
        title: title,
        techName: p.techName,
        hint: p.shortHint,
        density: p.density,
        deviceScope: p.deviceScope || "universal"
      });
    }
  }
  for (var j = 0; j < SETTING_REGISTRY.length; j++) {
    var s = SETTING_REGISTRY[j];
    if (s.deviceScope === "pkr110_only" && !pkr110) continue;
    var sblob = [s.title, s.techName, s.confKey].concat(s.keywords || []).join(" ").toLowerCase();
    if (!q || sblob.indexOf(q) >= 0) {
      out.push({
        kind: "setting",
        id: s.id,
        pageId: s.pageId,
        targetElId: s.targetElId || "",
        confKey: s.confKey,
        title: s.title,
        techName: s.techName,
        unit: s.unit,
        applyTiming: s.applyTiming,
        density: s.density,
        deviceScope: s.deviceScope || "universal"
      });
    }
  }
  return out;
}

export function suggestSearchTerms(query) {
  var q = String(query == null ? "" : query).trim().toLowerCase();
  if (!q) return SEARCH_SUGGESTIONS.slice(0, 6);
  var out = [];
  for (var i = 0; i < SEARCH_SUGGESTIONS.length; i++) {
    var term = SEARCH_SUGGESTIONS[i];
    if (term.toLowerCase() !== q) out.push(term);
    if (out.length >= 6) break;
  }
  return out;
}
