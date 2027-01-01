/* 梦华萤律（Menghua Tempo）WebUI —— constants 模块（由 webroot-src 构建为 webroot/app.js） */

export var DEFAULT_MODULE_DIR = "/data/adb/modules/menghua_tempo";
export var POLL_MS = 2500;
export var OP_TIMEOUT_MS = 25000;
export var CSV_NAME_RE = /^(?:menghua_tempo-run|menghua_ace5pro-run|cvchg-run)-[0-9]{1,20}\.csv(\.gz)?$/;
export var UI_STYLE_KEY = "mht_ui_style";
export var UI_THEME_KEY = "mht_theme";
export var UI_FONT_SCALE_KEY = "mht_font_scale";
export var UI_DENSITY_KEY = "mht_density";
export var UI_THEME_PRESET_KEY = "mht_theme_preset";
export var UI_SUBCARD_STYLE_KEY = "mht_subcard_style";
export var UI_PRED_BACK_KEY = "mht_pred_back";
export var UI_EDGE_BACK_KEY = "mht_edge_back";
export var UI_PAGE_SWIPE_KEY = "mht_page_swipe";
export var UI_ZOOM_KEY = "mht_ui_zoom";
export var UI_IGNORE_WARN_KEY = "mht_ignore_home_warn";
export var PAGE_SWIPE_LABELS = {
  cross_lock: "跨轴拦截",
  normal: "灵敏滑动",
  off: "关闭手势"
};
export var UI_PREFS_MIGRATED_KEY = "mht_prefs_migrated_v340";
export var UI_FAVORITES_KEY = "mht_favorites";
export var UI_HOME_CONFIG_KEY = "mht_home_config";
export var UI_THEME_COMBOS_KEY = "mht_theme_combos";
export var UI_CONFLICT_LAST_SCAN_KEY = "mht_conflict_last_scan";
export var UI_STYLE_LABELS = { miuix: "MIUIX", material: "Material 3" };
export var UI_STYLE_ORDER = ["miuix", "material"];
export var ACCENT_KEY = "mht_accent";
export var ACCENT_DEFAULT = "#3482ff";
export var UI_THEME_PRESET_DEFAULT = "tempo_mint";
export var TEMPO_MINT_LIGHT = "#0ea8a6";
export var TEMPO_MINT_DARK = "#4ae6ff";
export var DTBO_TOOL_PKG = "com.menghuaovo.ace5pro.dtbotweaker";
export var DTBO_REPO_URL = "https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker";

export var PROTO_MAP = {
  "0": "未接入",
  "1": "USB SDP",
  "2": "DCP 5V",
  "3": "USB CDP",
  "4": "ACA",
  "5": "Type-C",
  "6": "PD",
  "7": "PD DRP",
  "8": "PPS",
  "9": "PD SDP",
  "10": "Apple 5V",
  "11": "QC 2.0",
  "12": "QC 3.0",
  "13": "VOOC",
  "14": "SVOOC",
  "15": "UFCS"
};

export var PHASE_MAP = {
  engaged:          { text: "控充接管", cls: "ok" },
  pd_boost:         { text: "PD 提速控充", cls: "ok" },
  cv_only:          { text: "CV 只降不升", cls: "ok" },
  adsp_assist:      { text: "SVOOC 辅助控温", cls: "ok" },
  terminated:       { text: "满充待拔线", cls: "ok" },
  done_full:        { text: "满充待拔线", cls: "ok" },
  waiting_plug:     { text: "等待插电", cls: "" },
  waiting_hv:       { text: "5V 涓流未升压", cls: "" },
  boot_delay:       { text: "启动缓冲", cls: "warn" },
  hard_red:         { text: "红线降流", cls: "warn" },
  emerg:            { text: "急降保护", cls: "warn" },
  bus_drop:         { text: "掉 5V 释放", cls: "warn" },
  drop_latched:     { text: "掉 5V 熔断", cls: "warn" },
  high_temp:        { text: "高温交还原厂", cls: "warn" },
  low_temp:         { text: "低温交还原厂", cls: "warn" },
  bypass:           { text: "系统旁路供电", cls: "warn" },
  charge_limit:     { text: "已达停充阈值", cls: "warn" },
  app_bypass:       { text: "应用旁路停充", cls: "warn" },
  unsupported:      { text: "原厂供电 (未接管)", cls: "offline" },
  no_cap:           { text: "功率未识别 (未接管)", cls: "offline" },
  failsafe:         { text: "过压锁存停充", cls: "danger" },
  failsafe_latched: { text: "过压熔断退回", cls: "danger" },
  stopped:          { text: "服务已停用", cls: "offline" },
  idle:             { text: "待机", cls: "offline" }
};

export var ERR_MAP = {
  menghua_ace5pro_not_loaded: "充电内核模块（cvchg.ko）未加载",
  invalid_temp_bounds: "高温退回阈值无效：需满足 30°C ≤ 恢复 < 退回 ≤ 49.5°C",
  invalid_value: "参数超出安全校验范围，请检查输入",
  fv_lt_setpoint: "截止电压上限不能小于 UFCS 恒压目标",
  pps_sp_needs_ladder: "关闭阶梯钩子前，请先将 PPS 恒压目标降至 ≤4490mV",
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
  core_missing: "主控程序 bin/menghua_core 缺失或模块尚未重启生效，请重启手机或重刷模块",
  core_not_executable: "主控程序 bin/menghua_core 缺少执行权限（自动补权失败），请重刷模块修复权限",
  timeout: "命令执行超时，请稍后重试",
  all_protocols_disabled: "至少保留一种快充协议，不能同时关闭 UFCS / VOOC / PPS",
  use_set_conf: "请通过配置开关修改内核钩子，禁止直接启用内核节点",
  controller_running: "充电中请先停止接管",
  no_system_wallpaper: "未检测到系统静态桌面壁纸（动态壁纸不支持直接读取），请从相册手动选择图片",
  unsupported_image_format: "不支持的图片格式，请选用 JPG / PNG / WebP",
  image_too_large: "图片体积超过安全限制，请换一张分辨率更适中的图片",
  uv_low_vbat: "电池电压过低，为防止直接关机已拒绝本次解容变更（可先在低功耗下充电后再改，或确认风险后带 UV_FORCE=1）",
  uv_conflict: "检测到外部解容模块（uvctl / uv2800）正在接管关机电压，本模块已自动让渡",
  invalid_module_id: "目标模块 ID 不合法",
  module_not_found: "未找到目标模块目录",
  invalid_domains: "冲突功能域参数无效",
  node_not_found: "该控制节点在当前内核中不存在或暂未就绪",
  sync_failed: "同步内核节点失败，未修改磁盘配置",
  sync_rollback_failed: "同步内核节点失败且回滚未确认，请检查设备状态或重启恢复",
  restore_failed: "还原原生策略文件失败，已安全保留备份",
  apply_failed: "写入成功，但立即应用到内核节点失败",
  invalid_zram_size: "无效的 ZRAM 容量（0 仅限内置 LZ4KDS 模式代表厂商默认，普通算法请填 512–32768 MB）",
  read_failed: "读取现有规则文件失败，已中止操作以保护原有列表",
  cvchg_not_loaded: "充电内核模块（cvchg.ko）未加载",
  bad_pkg: "包名格式无效（仅支持字母、数字、下划线和点）",
  bad_rate: "触控采样率无效（需为 60–1000 的整数）",
  bad_profile: "前台应用充电档位无效",
  bad_action: "应用名称操作类型无效",
  unknown_action: "不支持的操作类型",
  empty_name: "应用名称不能为空",
  no_apk: "未找到内置 APK 安装包，模块文件可能不完整",
  bad_apk: "内置 APK 文件为空或不可读，请重刷完整模块包",
  install_failed: "桌面入口 APK 安装失败（可展开详情查看 pm 返回原因）",
  uninstall_failed: "桌面入口卸载失败",
  service_start_failed: "充电控制服务启动失败，请查看运行日志或重启设备",
  already_applied: "当前已处于防超级省电接管状态，请先恢复原厂策略后再备份",
  backup_failed: "原厂防超级省电策略备份失败，已取消本次操作",
  invalid_json: "界面偏好数据格式无效，未写入",
  archive_failed: "压缩打包失败（tar 命令返回错误）",
  tmp_dir_unavailable: "临时目录创建失败，请检查存储空间或权限",
  rename_failed: "诊断包生成后重命名失败，请检查存储空间或挂载状态",
  empty_image: "图片内容为空，请重新选择图片",
  invalid_base64: "图片编码数据无效，请换一张图片重试",
  invalid_path: "壁纸文件路径无效",
  note_too_long: "备注最多 80 个字符，请精简后再保存",
  storage_busy: "存储清理正在执行，请稍候再试",
  no_txn: "没有可撤销的保存事务",
  undo_conflict: "磁盘配置已被外部修改，已中止撤销，未做任何改动",
  invalid_repro_note: "问题复现说明超出长度上限或编码无效，请精简后重试"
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
  ["ENGAGE_MAX_TEMP",         "inEngageMaxTemp",    "退回温度阈值",             10, 495,   false],
  ["ENGAGE_RESUME_TEMP",      "inEngageResumeTemp", "恢复接管温度",             10, 480,   false],
  ["UFCS_CAP_MAX",            "inCapMax",           "UFCS 电流上限",            1,  13700, false],
  ["PPS_CAP_MAX",             "inPpsCapMax",        "PPS 电流封顶",             1,  5000,  false],
  ["SVOOC_CAP_MAX",           "inSvoocCapMax",      "SVOOC 电流封顶",           1,  9100,  false],
  ["SOC_CV_ONLY",             "inSocCv",            "恒压只降电量门限",          1,  85,    false],
  ["VBAT_CV_ONLY",            "inVbatCv",           "恒压只降电压门限",          1,  4560,  false],
  ["MAX_REENGAGE",            "inMaxReengage",      "最大重接管次数",           1,  3,     false],
  ["KP",                      "inKp",               "比例增益",                 1,  2,     false],
  ["KI",                      "inKi",               "积分增益",                 1,  1,     false],
  ["KD",                      "inKd",               "微分增益",                 1,  6,     false],
  ["TERM_CURR",               "inTermCurr",         "满充截止电流",             1,  1100,  false],
  ["TERM_SOC",                "inTermSoc",          "满充截止电量",             1,  100,   false],
  ["FULL_HOOK_MAX_TEMP",      "inFullHookTemp",     "满充票拦截温限",           10, 495,   false],
  ["LADDER_MV_MARGIN",        "inLadderMargin",     "阶梯抬压余量",             1,  15,    false],
  ["RAMP_COARSE_MA",          "inRampCoarse",       "粗调步长",                 1,  500,   false],
  ["RAMP_COARSE_BELOW_PCT",   "inRampPct",          "粗调启用阈值",             1,  85,    false],
  ["TERM_COUNT",              "inTermCount",        "满充连续确认次数",          1,  3,     false],
  ["GAUGE_RATE",              "inGaugeRate",        "电量计刷新周期",           1,  1000,  false],
  ["VOTABLE_DIV",             "inVotableDiv",       "控制节点写入分频",          1,  1,     false],
  ["SETPOINT",                "inSetpoint",         "UFCS 恒压目标",            1,  4560,  true],
  ["PPS_SETPOINT",            "inPpsSetpoint",      "PPS 恒压目标",             1,  4550,  true],
  ["FV_TARGET",               "inFvTarget",         "截止电压上限",             1,  4560,  true],
  ["WARN_ZONE",               "inWarnZone",         "慢升区电压",               1,  4500,  true],
  ["STOP_ZONE",               "inStopZone",         "停升区电压",               1,  4530,  true],
  ["VOLT_MAX",                "inVoltMax",          "急降阈值",                 1,  4565,  true],
  ["HARD_RED",                "inHardRed",          "硬红线电压",               1,  4570,  true],
  ["FAILSAFE",                "inFailsafe",         "过压锁存线",               1,  4575,  true],
  ["FAILSAFE_HOLD_TICKS",     "inFsHold",           "锁存确认拍数",             1,  3,     true],
  ["FAILSAFE_RECOVER_MV",     "inFsRecover",        "过压解锁电压",             1,  4200,  true],
  ["BRIGHT_SCREEN_CAP_MAX",   "inBrightCapMax",     "亮屏电流上限",             1,  8000,  false],
  ["SCREEN_OFF_CAP_MAX",      "inScreenOffCap",     "息屏电流上限",             1,  13700, false],
  ["GAUGE_SHUTDOWN_VOLTAGE",  "inShutdownVolt",     "软件关机电压",             1,  2800,  false],
  ["GAUGE_TERM_VOLTAGE",      "inTermVolt",         "电量计截止电压",           1,  2800,  false],
  ["SHELL_TEMP_INJECT_VAL",   "inShellInjectVal",   "注入壳温",                 10, 360,   false],
  ["DISPLAY_OC_DELAY_MS",     "inDisplayOcDelay",   "超频恢复延迟",             1,  800,   false],
  ["DISPLAY_OC_STEP_GAP_MS",  "inDisplayOcGap",     "跳板间隔",                 1,  200,   false],
  ["CHARGE_LIMIT_SOC",        "inChargeLimitSoc",   "停充阈值",                 1,  85,    false],
  ["CHARGE_LIMIT_HYST",       "inChargeLimitHyst",  "停充回差",                 1,  3,     false],
  ["NIGHT_THERMAL_TARGET",    "inNightThermal",     "夜间温控目标",             10, 380,   false],
  ["NIGHT_CAP_MAX",           "inNightCap",         "夜间电流封顶",             1,  0,     false],
  ["NIGHT_HOLD_SOC",          "inNightHoldSoc",     "夜间暂缓停充上限",         1,  0,     false],
  ["APP_CHARGE_GENTLE_THERMAL", "inAppChargeThermal", "前台联动温和控温目标",   10, 390,   false],
  ["APP_CHARGE_CAP_MA",       "inAppChargeCap",     "前台联动限流上限",         1,  3000,  false],
  ["APP_CHARGE_BYPASS_MIN_SOC", "inAppChargeBypassSoc", "前台联动旁路最低电量", 1,  20,    false],
  ["PD_WIRED_ICL_MA",         "inPdWiredIcl",       "固定档 PD 输入上限",       1,  2200,  false],
  ["PD_WIRED_FCC_MA",         "inPdWiredFcc",       "固定档 PD 电池端上限",     1,  2200,  false],
  ["CSV_MAX_FILES",           "inCsvMaxFiles",      "会话归档保留份数",         1,  60,    false],
  ["LOG_BUDGET_MB",           "inLogBudgetMb",      "日志空间预算",             1,  20,    false]
];

/* V3.6.0 F02：功率因果跳变时间线事件与限流原因文案（未知码一律原样展示，不猜语义） */
export var TIMELINE_EVENT_MAP = {
  boot:       { text: "重启",     cls: "info" },
  connect:    { text: "接入",     cls: "ok" },
  change:     { text: "策略变化", cls: "accent" },
  disconnect: { text: "断线",     cls: "danger" }
};

export var TIMELINE_REASON_MAP = {
  none:         "",
  stock_auto:   "原厂自动（未接管）",
  stock_thermal: "原厂温控",
  normal_fast:  "正常快充",
  adapter_cap:  "适配器能力封顶",
  dtbo_3a:      "DTBO 3A 限制",
  cfg_pps_3a:   "PPS 配置 3A 封顶",
  cv_stage:     "恒压阶段",
  mod_thermal:  "温控目标限流",
  ko_fallback:  "内核钩子降级（用户态控流）",
  app_charge:   "前台应用联动限流",
  adsp_assist:  "SVOOC 辅助控温",
  thermal_soft: "温控软降流",
  thermal_derate: "温控降流",
  high_temp:    "高温退回原厂",
  low_temp:     "低温退回原厂",
  cv_taper:     "CV 恒压降流",
  charge_limit: "已达停充阈值",
  app_bypass:   "应用旁路停充",
  bright_cap:   "亮屏电流上限",
  bright_fcc:   "亮屏电流上限",
  night_slow:   "夜间慢充",
  night_mode:   "夜间慢充",
  tfg_protect:  "保护板温降流",
  ovp:          "过压保护",
  failsafe:     "过压锁存停充",
  failsafe_breaker: "过压保护熔断（已交还原厂）",
  plc_bypass:   "系统旁路供电（PLC）",
  drop_latched: "掉 5V 重接管保护",
  done_full:    "已充满",
  pd_boost_active: "固定档 PD 9V 提速生效",
  pd_boost_cap: "固定档 PD 提速被封顶",
  pd_boost_low_vbus: "固定档 PD 停在 5V",
  pd_boost_user_target_low: "PD 提速目标低于下限",
  pd_boost_oem_cap_low: "原厂上限过低，PD 提速让渡",
  pd_boost_oem_unverified: "原厂上限不可核实，PD 提速让渡",
  unplugged:    "未插电",
  reboot:       "重启后待接管"
};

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
  ko_not_available: "当前内核不在内置 KO 支持范围",
  insmod_pending_guard: "防砖崩溃循环守卫",
  selinux_denied: "SELinux/权限拒载",
  vermagic_crc_mismatch: "vermagic/CRC 不匹配",
  kprobe_register_failed: "kprobe 注册失败",
  unknown: "未知原因"
};

export var HOOK_FAIL_TEXT = {
  none: "",
  susfs_uname_spoof: "检测到非标准 KMI / 疑似 SuSFS 伪装 uname：/proc/version 可解析出标准 GKI KMI，但 uname -r 被改写或两者不一致。请关闭 SuSFS 的 uname 伪装（或恢复原厂 GKI 内核）后重启；模块已 fail-closed 降级用户态控流，不会盲插 KO。",
  nonstandard_kmi: "检测到非标准 KMI：/proc/version 与 uname -r 均无法解析出标准 GKI KMI（内核被改动或非官方内核）。内置多 KMI 内核模块（GKI 6.6 / 6.12，实验性 6.1 / 6.18），请确认运行官方 GKI 内核或接受用户态降级控流；模块不会盲插 KO。",
  ko_not_available: "当前内核 KMI 不在内置多 KMI 内核模块支持范围（GKI 6.6 / 6.12，实验性 6.1 / 6.18），已 fail-closed 降级用户态控流，不会盲插 KO。",
  insmod_pending_guard: "上次 insmod 未返回，已触发防砖崩溃循环守卫：本次开机暂停加载 KO。请确认内核与模块版本匹配后重启；若已更换内核，删除 logs/.ko_insmod_pending 后再试。",
  selinux_denied: "KO 加载被 SELinux/权限拒绝（avc denied / permission denied）。请检查 KernelSU 的模块加载权限与 SELinux 策略，不要用强制 insmod 绕过。",
  vermagic_crc_mismatch: "KO vermagic/CRC 不匹配（invalid module format / version magic / no symbol version）。模块内置多 KMI 内核模块（GKI 6.6 / 6.12，实验性 6.1 / 6.18），请确认内核与同版本构建产物匹配，禁止跨 KMI 搬运。",
  kprobe_register_failed: "KO 已插入但 kprobe 注册失败（探针未就绪）。请查看 dmesg 与 logs/menghua_tempo.log；模块已降级用户态控流，不会继续写内核钩子。",
  unknown: "未知钩子失败原因，已 fail-closed 降级用户态控流。请导出诊断包查看 logs/menghua_tempo.log 与 dmesg。"
};

export var SHELL_INJECT_STATE_TEXT = {
  unavailable: "节点不可用",
  off: "已关闭",
  active: "注入生效中",
  ht_restored: "高温恢复原厂",
  bypass_restored: "旁路恢复原厂",
  unplugged: "未插电",
  standby: "待接管",
  idle_proto: "协议未接管",
  ext_low_yield: "外部低温生效 · 自动让渡待命"
};

// 实时曲线：每 POLL_MS 采一点，保留最近 10 分钟（240 点）
export var LIVE_MAX = 240;

/* ================= 在线更新 ================= */
export var UPDATE_URLS = [
  "https://raw.githubusercontent.com/Menghua-ovo/menghua-tempo/main/update.json",
  "https://cdn.jsdelivr.net/gh/Menghua-ovo/menghua-tempo@main/update.json"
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
  "lz4kds": "LZ4KD + SDDC 去重：超高压缩比兼顾低延迟，后台留存首选（需重启生效）",
  "lz4kd": "纯 LZ4KD 高速高压缩变体，无去重开销（需重启生效）",
  "zstd": "原厂高压缩比首选，适合后台应用多但 CPU 负载略高",
  "zstdn": "原厂新版本 ZSTD 压缩，高压缩比、较吃 CPU",
  "zstdn_o": "原厂定制 ZSTD 变体，偏高压缩比",
  "lz4": "极速低延迟均衡档，游戏/重负载最省 CPU",
  "lz4k": "原厂低开销快速压缩，速度与压缩率均衡",
  "lzo-rle": "轻量快速兼容档，压缩率略低于 lz4/zstd",
  "lzo": "传统低延迟兼容模式",
  "deflate": "传统通用压缩，压缩率较高但速度较慢"
};

export var DISPLAY_OC_SKIP_TEXT = {
  "skip:dry_run": "当前为测试/预览模式，未实际下发",
  "skip:external_oc_daemon": "检测到外部高刷守护活跃，已自动让渡",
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

/* V3.4.0：五页底栏与 20 个推入式二级详情页元数据（含第 20 页 overview:battery_detail） */
export var SUBPAGE_KEYS = [
  "overview:battery_detail",
  "charging:thermal",
  "charging:proto",
  "charging:limit",
  "charging:night",
  "charging:app",
  "charging:expert",
  "features:zram",
  "features:display_oc",
  "features:touch",
  "features:app_workbench",
  "features:volume",
  "features:jierong",
  "features:super_ps",
  "diag:adv",
  "diag:hooks",
  "diag:conflicts",
  "diag:logs",
  "settings:appearance",
  "settings:shell",
  "settings:update"
];

export var SUBPAGE_META = {
  "overview:battery_detail": {
    tab: "overview",
    title: "电池全部数据",
    badge: "只读体检",
    guide: {
      what: "并列对比系统表显健康度与模型反推健康度、设计/满充容量、Qmax 与历史 CSV 积分、电芯电压（2S 机型含双芯压差）与浮充下调量。",
      recommend: "日常仅需关注模型反推健康度与趋势变化；不同口径（电量计 / 设备树模型 / 会话库仑积分）天然存在小幅偏差，建议结合多份有效满充会话综合参考。",
      effect: "纯只读展示与本地纯文本摘要复制，不写入任何电池或充电控制节点。"
    }
  },
  "charging:thermal": {
    tab: "charging",
    title: "智能温控与亮屏快充",
    badge: "热生效",
    guide: {
      what: "控制充电闭环的目标平衡温度，以及在亮屏使用手机时接管充电电流上限突破原厂 7–9W 亮屏限流。",
      recommend: "默认目标温度 50.0°C、亮屏快充开启且上限 8000mA（8A，对 5A PPS 等于不限流）、息屏 13700mA；偏重护电池可调低至 42–45°C。",
      effect: "开关即时生效；修改数值点击底栏「应用参数」后 1–2 秒热生效，仍完整受 50°C 高温退回与 FAILSAFE 保护。"
    }
  },
  "charging:proto": {
    tab: "charging",
    title: "协议开关与 55W PPS",
    badge: "拔插生效",
    guide: {
      what: "管理 UFCS / SuperVOOC / PPS 三类快充协议开关、55W PPS（5A）激活策略，以及普通固定档 PD（9V）有线提速。",
      recommend: "日常保持三协议与 55W PPS 开启即可；若常用老款无 PPS 的固定 9V PD 充电头/充电宝且亮屏掉速严重，可按需开启「固定档 PD 提速」（默认关闭，绝不触碰 5V 电脑口）。",
      effect: "协议开关变更需物理重新拔插充电线生效；固定档 PD 提速开关与电流上限均接入温控与停充仲裁，拔线或掉回 5V 自动释放。"
    }
  },
  "charging:limit": {
    tab: "charging",
    title: "自定义停充与临时充满",
    badge: "热生效",
    guide: {
      what: "电量达到设定阈值时自动进入停充或让渡系统 PLC 旁路供电，减少长期满电浮充对电芯的损耗。",
      recommend: "长期插电/护电池可设 80%–85% 阈值、3% 回差，模式选「优先 PLC 旁路」；出门前想冲满直接点「本次临时充满 100%」，不改动永久配置。",
      effect: "开关与临时充满即时生效，数值修改需点底栏「应用参数」；临时充满在拔线后自动还原。"
    }
  },
  "charging:night": {
    tab: "charging",
    title: "分时段 / 夜间慢充",
    badge: "热生效",
    guide: {
      what: "在设定的夜间或固定时间窗口内，自动收紧温控目标与可选电流上限，让整夜充电更凉更温和。",
      recommend: "常用时段 23:00–07:00（天然支持跨午夜），夜间温控目标 38.0°C 即可，电流封顶 0 表示不额外限流、按温控平滑运行。",
      effect: "时段外自动恢复常规策略；开始与结束时间修改后即时保存，温控与封顶数值点「应用参数」生效。"
    }
  },
  "charging:app": {
    tab: "charging",
    title: "前台应用联动充电",
    badge: "按需生效",
    guide: {
      what: "按当前前台应用自动套用温和控温、亮屏限流或优先旁路等充电档位，复用触控识别通道不额外增加轮询。",
      recommend: "重度游戏推荐设「温和控温」或「优先旁路」（配合 ≥20% 旁路底线防止掉电关机）；普通应用无需添加规则。",
      effect: "仅在前台且亮屏命中规则时生效；切出应用、息屏或停止服务后立即恢复默认策略。"
    }
  },
  "charging:expert": {
    tab: "charging",
    title: "高级调参（专家模式）",
    badge: "谨慎修改",
    guide: {
      what: "提供高温滞回退回、内核钩子（ladder / full / warm）、旁路强制 Buck、门控壳温注入、三协议电流封顶、恒压 PID 与高压保护阈值。",
      recommend: "默认性能档已按实机安全包络标定（PKR110 深度定制，其余欧加机型走运行时设备树自动标定），日常无需改动；修改高压保护阈值前必须先了解电芯过压风险，无可用 cvchg.ko 时运行期会自动降级到安全包络。",
      effect: "开关即时生效；数值参数修改后点「应用参数」热生效，异常阈值会被前后端双重校验拦截。"
    }
  },
  "features:zram": {
    tab: "features",
    title: "ZRAM 与 LZ4KDS 内存压缩",
    badge: "即时 / 重启",
    guide: {
      what: "配置开机及运行期 zram0 交换区容量、压缩算法，并支持内置 LZ4KDS 内核侧载以显著提升后台留存与压缩率。",
      recommend: "12G/16G 运存机型推荐容量设 16G；若本机支持内置 LZ4KDS 可开启侧载获更高压缩比，否则可选 zstd / lz4；若已安装外部独立 lz4kds 模块，梦华萤律会自动让渡不冲突。",
      effect: "容量与原厂算法修改会立即尝试重建 zram0；启用或关闭 LZ4KDS 内核侧载写入/清理 preinit，需重启生效。"
    }
  },
  "features:display_oc": {
    tab: "features",
    title: "亮屏 / 解锁恢复超频高刷",
    badge: "热生效",
    guide: {
      what: "在系统息屏/解锁后自动回落 120Hz 时，通过轻量边缘触发 + 跳板档位自动恢复 141Hz/144Hz 等超频刷新率。",
      recommend: "目标刷新率选「自动最高档」、跳板档位保持 130Hz（推荐）、触发时机选「解锁后」、延迟 800ms 避开屏下指纹识别窗口；兼容 DTBO OC 与 KO OC。",
      effect: "开关与档位选择即时生效；延迟与间隔数值点「应用参数」生效，可随时点「立即重踢测试」验证。"
    }
  },
  "features:touch": {
    tab: "features",
    title: "触控采样率优化",
    badge: "即时 / 重启",
    guide: {
      what: "通过 touchHidlTest 写入目标触控采样率；24811 静态触控 XML 仅 PKR110 机型开机挂载，外机自动跳过，支持按前台应用自动切换省电档与游戏高刷档。",
      recommend: "日常推荐全局 240Hz 或 360Hz；若在意续航，展开「按应用切换采样率」设全局 120Hz、仅给竞技游戏单独添加 360Hz 规则。",
      effect: "采样率与按应用规则即时生效（轮询约 2 秒切换）；PKR110 的 24811 静态触控 XML 随总开关在下次重启后生效。"
    }
  },
  "features:app_workbench": {
    tab: "features",
    title: "统一应用规则工作台",
    badge: "按应用聚合",
    guide: {
      what: "按包名把「触控采样率规则（touch_rules）」与「前台应用联动充电规则（app_charge_rules）」聚合到同一张应用卡片，一次编辑两侧策略。",
      recommend: "竞技游戏可同时设 360Hz 采样率与「温和控温」或「优先旁路」；普通应用保持不设即可，回落到全局采样率与默认充电策略。",
      effect: "保存时仅对实际改动的一侧调用既有写入命令；触控规则即时生效（约 2 秒轮询），前台充电规则在应用处于前台且亮屏时生效，切出自动还原。"
    }
  },
  "features:volume": {
    tab: "features",
    title: "媒体音量总阶数",
    badge: "需重启",
    guide: {
      what: "通过模块 system.prop 写入 ro.config.media_vol_steps（总档位 − 1），细化媒体音量调节颗粒度。",
      recommend: "模块默认「适中」30 阶（系统默认 15 阶），佩戴耳机觉得步进偏大可选「均衡」50 阶；选「原厂」则清除 system.prop 完全不做修改。",
      effect: "点击档位即时写入模块 system.prop，需重启手机后由 resetprop 生效。"
    }
  },
  "features:jierong": {
    tab: "features",
    title: "电池解容（底压校准）",
    badge: "热生效",
    guide: {
      what: "压低软件关机电压门限（原厂 3100mV），在低电量区间多释放约 2%–3% 可用续航，卸载或关闭自动释放投票还原原厂。",
      recommend: "电池健康度 ≥90% 推荐保持 2800mV；老化明显（<80%）建议不低于 2900mV；右侧「电量计截止电压」属高级选项，不确定时保持关闭。",
      effect: "开关即时生效，电压数值点「应用参数」生效；电压低于 2800mV 有低电量随机掉电风险。"
    }
  },
  "features:super_ps": {
    tab: "features",
    title: "防超级省电",
    badge: "热生效",
    guide: {
      what: "防止低电量时系统强制切入限制重重的超级省电模式，支持「原生策略」与「电量伪装」两种实现。",
      recommend: "优先选择「原生策略」（自动备份并调整系统策略 XML，体验最自然）；若个别系统版本不支持再改用「电量伪装」。",
      effect: "开关与方式切换即时生效；关闭、点击「恢复原厂」或卸载模块均会完整还原原厂策略与真实电量。"
    }
  },
  "diag:adv": {
    tab: "diag",
    title: "多协议握手与链路阻抗",
    badge: "按需读取",
    guide: {
      what: "只读探测当前充电器握手协议、适配器/线材功率、协议档位、总线电压电流以及输入与回路阻抗估算。",
      recommend: "插上快充头后点击「刷新」即可查看真实握手档位；若 55W PPS 未触发，可优先确认线材是否支持 5A。",
      effect: "仅在进入本页或点击刷新时只读采样，不参与后台轮询，零额外功耗。"
    }
  },
  "diag:hooks": {
    tab: "diag",
    title: "进程、内核钩子与控制节点",
    badge: "核心自检",
    guide: {
      what: "展示核心守护进程、内核钩子（温区扩展 / 满充拦截 / 阶梯改写 / SVOOC / 55W PPS）健康态、内核核验与核心强控节点状态。",
      recommend: "遇到降级用户态控流或钩子异常时，重点查看「钩子失败归因」与「最近加载错误」定位原因。",
      effect: "只读展示内核与系统节点状态，点击「刷新节点」即时拉取最新强控投票值。"
    }
  },
  "diag:conflicts": {
    tab: "diag",
    title: "冲突模块一键体检",
    badge: "只读扫描",
    guide: {
      what: "只读扫描已安装模块中可能抢占充电控流、ZRAM / LZ4KDS、电池解容、触控或音量设置的活跃模块。",
      recommend: "出现策略不生效或指标异常时先跑一次冲突体检；若存在同类充电或 ZRAM 模块，建议仅保留单侧启用。",
      effect: "纯只读检测，不会停用或修改任何其他模块；导出脱敏诊断包时会自动附带完整冲突报告。"
    }
  },
  "diag:logs": {
    tab: "diag",
    title: "日志、诊断包与维护重置",
    badge: "排障与维护",
    guide: {
      what: "聚合实时日志筛选、脱敏诊断包与快照导出，以及控制服务重启、停用释放节点、恢复默认配置和重跑首次引导向导。",
      recommend: "向开发者或 QQ 群反馈问题时优先点「一键导出脱敏诊断包」；遇到控制异常可先点「重启控制服务」，想临时完全交还原厂充电则点「停用并释放节点」。",
      effect: "导出仅写入下载目录；服务维护即时生效，恢复默认配置不会删除已设置的自定义壁纸。"
    }
  },
  "settings:appearance": {
    tab: "settings",
    title: "外观与主题",
    badge: "实时生效",
    guide: {
      what: "集中管理界面风格（MIUIX / Material 3）、浅深与纯黑模式、强调色、全局壁纸（含一键导入系统桌面壁纸）与首页状态卡独立背景图。",
      recommend: "选图或导入系统壁纸后可拖动缩放按真实比例裁剪；搭配卡片不透明度与毛玻璃开关即可兼顾颜值与文字清晰度。",
      effect: "全部外观项实时生效，裁剪压缩后的图片原子保存在模块目录，覆盖升级自动保留。"
    }
  },
  "settings:shell": {
    tab: "settings",
    title: "APK 壳集成",
    badge: "壳内可用",
    guide: {
      what: "配置独立 APK 外壳提供的下拉通知栏快捷磁贴绑定动作，以及插电态实时功率/温度常驻通知。",
      recommend: "日常推荐把快捷磁贴绑定到「亮屏快充开关」或常用场景预设，并按需开启充电实时通知。",
      effect: "仅在 V2.4.2+ APK 外壳内可用，设置即时生效；在管理器 WebUI 内打开时保持只读提示。"
    }
  },
  "settings:update": {
    tab: "settings",
    title: "检查更新",
    badge: "SHA-256 校验",
    guide: {
      what: "检查模块与 APK 壳最新版本，一键下载安装官方 Release 更新包与可选 APK 外壳。",
      recommend: "发现新版本后直接点「下载并安装」，安装完毕按提示重启手机即可生效；模块与 APK 壳分开维护版本号，互不干扰。",
      effect: "所有更新包均限定官方域名白名单并强制校验 64 位 SHA-256，校验失败自动中止安装。"
    }
  }
};
