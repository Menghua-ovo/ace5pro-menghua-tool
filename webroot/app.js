/* 梦华萤律（Menghua Tempo）WebUI 前端控制逻辑（由 webroot-src 构建生成，请勿直接修改） */
(() => {

  // webroot-src/js/constants.js
  var DEFAULT_MODULE_DIR = "/data/adb/modules/menghua_tempo";
  var POLL_MS = 2500;
  var OP_TIMEOUT_MS = 25000;
  var CSV_NAME_RE = /^(?:menghua_tempo-run|menghua_ace5pro-run|cvchg-run)-[0-9]{1,20}\.csv(\.gz)?$/;
  var UI_STYLE_KEY = "mht_ui_style";
  var UI_THEME_KEY = "mht_theme";
  var UI_FONT_SCALE_KEY = "mht_font_scale";
  var UI_DENSITY_KEY = "mht_density";
  var UI_THEME_PRESET_KEY = "mht_theme_preset";
  var UI_SUBCARD_STYLE_KEY = "mht_subcard_style";
  var UI_PRED_BACK_KEY = "mht_pred_back";
  var UI_EDGE_BACK_KEY = "mht_edge_back";
  var UI_PAGE_SWIPE_KEY = "mht_page_swipe";
  var UI_ZOOM_KEY = "mht_ui_zoom";
  var UI_IGNORE_WARN_KEY = "mht_ignore_home_warn";
  var PAGE_SWIPE_LABELS = {
    cross_lock: "跨轴拦截",
    normal: "灵敏滑动",
    off: "关闭手势"
  };
  var UI_PREFS_MIGRATED_KEY = "mht_prefs_migrated_v340";
  var UI_FAVORITES_KEY = "mht_favorites";
  var UI_HOME_CONFIG_KEY = "mht_home_config";
  var UI_THEME_COMBOS_KEY = "mht_theme_combos";
  var UI_CONFLICT_LAST_SCAN_KEY = "mht_conflict_last_scan";
  var UI_STYLE_LABELS = { miuix: "MIUIX", material: "Material 3" };
  var UI_STYLE_ORDER = ["miuix", "material"];
  var ACCENT_KEY = "mht_accent";
  var ACCENT_DEFAULT = "#3482ff";
  var UI_THEME_PRESET_DEFAULT = "tempo_mint";
  var TEMPO_MINT_LIGHT = "#0ea8a6";
  var TEMPO_MINT_DARK = "#4ae6ff";
  var DTBO_TOOL_PKG = "com.menghuaovo.ace5pro.dtbotweaker";
  var DTBO_REPO_URL = "https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker";
  var PROTO_MAP = {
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
  var PHASE_MAP = {
    engaged: { text: "控充接管", cls: "ok" },
    pd_boost: { text: "PD 提速控充", cls: "ok" },
    cv_only: { text: "CV 只降不升", cls: "ok" },
    adsp_assist: { text: "SVOOC 辅助控温", cls: "ok" },
    terminated: { text: "满充待拔线", cls: "ok" },
    done_full: { text: "满充待拔线", cls: "ok" },
    waiting_plug: { text: "等待插电", cls: "" },
    waiting_hv: { text: "5V 涓流未升压", cls: "" },
    boot_delay: { text: "启动缓冲", cls: "warn" },
    hard_red: { text: "红线降流", cls: "warn" },
    emerg: { text: "急降保护", cls: "warn" },
    bus_drop: { text: "掉 5V 释放", cls: "warn" },
    drop_latched: { text: "掉 5V 熔断", cls: "warn" },
    high_temp: { text: "高温交还原厂", cls: "warn" },
    low_temp: { text: "低温交还原厂", cls: "warn" },
    bypass: { text: "系统旁路供电", cls: "warn" },
    charge_limit: { text: "已达停充阈值", cls: "warn" },
    app_bypass: { text: "应用旁路停充", cls: "warn" },
    unsupported: { text: "原厂供电 (未接管)", cls: "offline" },
    no_cap: { text: "功率未识别 (未接管)", cls: "offline" },
    failsafe: { text: "过压锁存停充", cls: "danger" },
    failsafe_latched: { text: "过压熔断退回", cls: "danger" },
    stopped: { text: "服务已停用", cls: "offline" },
    idle: { text: "待机", cls: "offline" }
  };
  var ERR_MAP = {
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
  var CSV_SERIES_META = [
    { key: "power", label: "功率", unit: "W", color: "var(--mx-primary)", dec: 1 },
    { key: "current", label: "电流", unit: "mA", color: "var(--mx-curr)", dec: 0 },
    { key: "temp", label: "温度", unit: "°C", color: "var(--mx-amber)", dec: 1 },
    { key: "soc", label: "SOC", unit: "%", color: "var(--mx-soc)", dec: 0 },
    { key: "vbat", label: "电压", unit: "V", color: "var(--mx-green)", dec: 3 }
  ];
  var FORM_FIELDS = [
    ["THERMAL_TARGET", "inThermalTarget", "目标平衡温度", 10, 500, false],
    ["DERATE_FLOOR_MA", "inThermalFloor", "温控最低电流", 1, 910, false],
    ["ENGAGE_MAX_TEMP", "inEngageMaxTemp", "退回温度阈值", 10, 495, false],
    ["ENGAGE_RESUME_TEMP", "inEngageResumeTemp", "恢复接管温度", 10, 480, false],
    ["UFCS_CAP_MAX", "inCapMax", "UFCS 电流上限", 1, 13700, false],
    ["PPS_CAP_MAX", "inPpsCapMax", "PPS 电流封顶", 1, 5000, false],
    ["SVOOC_CAP_MAX", "inSvoocCapMax", "SVOOC 电流封顶", 1, 9100, false],
    ["SOC_CV_ONLY", "inSocCv", "恒压只降电量门限", 1, 85, false],
    ["VBAT_CV_ONLY", "inVbatCv", "恒压只降电压门限", 1, 4560, false],
    ["MAX_REENGAGE", "inMaxReengage", "最大重接管次数", 1, 3, false],
    ["KP", "inKp", "比例增益", 1, 2, false],
    ["KI", "inKi", "积分增益", 1, 1, false],
    ["KD", "inKd", "微分增益", 1, 6, false],
    ["TERM_CURR", "inTermCurr", "满充截止电流", 1, 1100, false],
    ["TERM_SOC", "inTermSoc", "满充截止电量", 1, 100, false],
    ["FULL_HOOK_MAX_TEMP", "inFullHookTemp", "满充票拦截温限", 10, 495, false],
    ["LADDER_MV_MARGIN", "inLadderMargin", "阶梯抬压余量", 1, 15, false],
    ["RAMP_COARSE_MA", "inRampCoarse", "粗调步长", 1, 500, false],
    ["RAMP_COARSE_BELOW_PCT", "inRampPct", "粗调启用阈值", 1, 85, false],
    ["TERM_COUNT", "inTermCount", "满充连续确认次数", 1, 3, false],
    ["GAUGE_RATE", "inGaugeRate", "电量计刷新周期", 1, 1000, false],
    ["VOTABLE_DIV", "inVotableDiv", "控制节点写入分频", 1, 1, false],
    ["SETPOINT", "inSetpoint", "UFCS 恒压目标", 1, 4560, true],
    ["PPS_SETPOINT", "inPpsSetpoint", "PPS 恒压目标", 1, 4550, true],
    ["FV_TARGET", "inFvTarget", "截止电压上限", 1, 4560, true],
    ["WARN_ZONE", "inWarnZone", "慢升区电压", 1, 4500, true],
    ["STOP_ZONE", "inStopZone", "停升区电压", 1, 4530, true],
    ["VOLT_MAX", "inVoltMax", "急降阈值", 1, 4565, true],
    ["HARD_RED", "inHardRed", "硬红线电压", 1, 4570, true],
    ["FAILSAFE", "inFailsafe", "过压锁存线", 1, 4575, true],
    ["FAILSAFE_HOLD_TICKS", "inFsHold", "锁存确认拍数", 1, 3, true],
    ["FAILSAFE_RECOVER_MV", "inFsRecover", "过压解锁电压", 1, 4200, true],
    ["BRIGHT_SCREEN_CAP_MAX", "inBrightCapMax", "亮屏电流上限", 1, 8000, false],
    ["SCREEN_OFF_CAP_MAX", "inScreenOffCap", "息屏电流上限", 1, 13700, false],
    ["GAUGE_SHUTDOWN_VOLTAGE", "inShutdownVolt", "软件关机电压", 1, 2800, false],
    ["GAUGE_TERM_VOLTAGE", "inTermVolt", "电量计截止电压", 1, 2800, false],
    ["SHELL_TEMP_INJECT_VAL", "inShellInjectVal", "注入壳温", 10, 360, false],
    ["DISPLAY_OC_DELAY_MS", "inDisplayOcDelay", "超频恢复延迟", 1, 800, false],
    ["DISPLAY_OC_STEP_GAP_MS", "inDisplayOcGap", "跳板间隔", 1, 200, false],
    ["CHARGE_LIMIT_SOC", "inChargeLimitSoc", "停充阈值", 1, 85, false],
    ["CHARGE_LIMIT_HYST", "inChargeLimitHyst", "停充回差", 1, 3, false],
    ["NIGHT_THERMAL_TARGET", "inNightThermal", "夜间温控目标", 10, 380, false],
    ["NIGHT_CAP_MAX", "inNightCap", "夜间电流封顶", 1, 0, false],
    ["NIGHT_HOLD_SOC", "inNightHoldSoc", "夜间暂缓停充上限", 1, 0, false],
    ["APP_CHARGE_GENTLE_THERMAL", "inAppChargeThermal", "前台联动温和控温目标", 10, 390, false],
    ["APP_CHARGE_CAP_MA", "inAppChargeCap", "前台联动限流上限", 1, 3000, false],
    ["APP_CHARGE_BYPASS_MIN_SOC", "inAppChargeBypassSoc", "前台联动旁路最低电量", 1, 20, false],
    ["PD_WIRED_ICL_MA", "inPdWiredIcl", "固定档 PD 输入上限", 1, 2200, false],
    ["PD_WIRED_FCC_MA", "inPdWiredFcc", "固定档 PD 电池端上限", 1, 2200, false],
    ["CSV_MAX_FILES", "inCsvMaxFiles", "会话归档保留份数", 1, 60, false],
    ["LOG_BUDGET_MB", "inLogBudgetMb", "日志空间预算", 1, 20, false]
  ];
  var TIMELINE_EVENT_MAP = {
    boot: { text: "重启", cls: "info" },
    connect: { text: "接入", cls: "ok" },
    change: { text: "策略变化", cls: "accent" },
    disconnect: { text: "断线", cls: "danger" }
  };
  var TIMELINE_REASON_MAP = {
    none: "",
    stock_auto: "原厂自动（未接管）",
    stock_thermal: "原厂温控",
    normal_fast: "正常快充",
    adapter_cap: "适配器能力封顶",
    dtbo_3a: "DTBO 3A 限制",
    cfg_pps_3a: "PPS 配置 3A 封顶",
    cv_stage: "恒压阶段",
    mod_thermal: "温控目标限流",
    ko_fallback: "内核钩子降级（用户态控流）",
    app_charge: "前台应用联动限流",
    adsp_assist: "SVOOC 辅助控温",
    thermal_soft: "温控软降流",
    thermal_derate: "温控降流",
    high_temp: "高温退回原厂",
    low_temp: "低温退回原厂",
    cv_taper: "CV 恒压降流",
    charge_limit: "已达停充阈值",
    app_bypass: "应用旁路停充",
    bright_cap: "亮屏电流上限",
    bright_fcc: "亮屏电流上限",
    night_slow: "夜间慢充",
    night_mode: "夜间慢充",
    tfg_protect: "保护板温降流",
    ovp: "过压保护",
    failsafe: "过压锁存停充",
    failsafe_breaker: "过压保护熔断（已交还原厂）",
    plc_bypass: "系统旁路供电（PLC）",
    drop_latched: "掉 5V 重接管保护",
    done_full: "已充满",
    pd_boost_active: "固定档 PD 9V 提速生效",
    pd_boost_cap: "固定档 PD 提速被封顶",
    pd_boost_low_vbus: "固定档 PD 停在 5V",
    pd_boost_user_target_low: "PD 提速目标低于下限",
    pd_boost_oem_cap_low: "原厂上限过低，PD 提速让渡",
    pd_boost_oem_unverified: "原厂上限不可核实，PD 提速让渡",
    unplugged: "未插电",
    reboot: "重启后待接管"
  };
  var NOTE_EVENT_MAP = {
    BUS_DROP: "掉 5V 释放",
    HARD_RED: "硬红线降流",
    EMERG: "急降保护",
    FAILSAFE: "FAILSAFE 过压锁存",
    FAILSAFE_HOLD: "FAILSAFE 锁存保持",
    FAILSAFE_RECOVER: "FAILSAFE 解锁恢复",
    CV_ONLY: "进入 CV 只降不升",
    TIMER_START: "开始 Timer Reset",
    TIMER_DONE: "Timer Reset 完成",
    TIMER_RESET: "触发 Timer Reset",
    PROTO_LOST: "协议掉线重协商",
    LADDER_DEAD: "阶梯钩子停写",
    LADDER_NOHOOK: "阶梯钩子未注册",
    DONE_FULL_RESUME: "电量回落恢复接管",
    REENGAGE: "重新接管",
    "RE-ENGAGE": "重新接管",
    HIGH_TEMP_RELEASE: "高温退回原厂",
    HIGH_TEMP_HOLD: "高温保持",
    HIGH_TEMP_RESUME: "高温恢复",
    TERMINATE: "满充终止",
    ENGAGE: "开始接管",
    TFG_PROTECT: "T_FG 降流保护",
    TFG_DERATE: "T_FG 降流保护",
    PPS_FLOOR_RELIEF: "PPS 底线释放",
    TR_GRACE_EXIT: "高温恢复宽限退出",
    SVOOC_TR_LATCH: "SVOOC 温控锁存",
    SVOOC_TR_VERIFY: "SVOOC 温控校验",
    SVOOC_INIT_CAP: "SVOOC 初始封顶",
    SHELL_INJECT: "门控壳温注入",
    WARM_HOOK: "WARM 温区扩展",
    FULL_HOOK: "满充票拦截",
    LADDER_HOOK: "阶梯末档改写",
    PLC_BYPASS: "系统旁路供电",
    PLC_RESUME: "旁路供电恢复",
    FAILSAFE_BREAKER: "FAILSAFE 熔断",
    SOFT_CAP_LOCK: "软上限锁定",
    HIGH_R_MODE: "高内阻模式",
    IR_DROP_HOLD: "内阻压降保持",
    LOW_TEMP_HOLD: "低温保持",
    LOW_TEMP_RELEASE: "低温释放",
    LOW_TEMP_RESUME: "低温恢复"
  };
  var KMI_STATUS_TEXT = {
    ok: "KMI 匹配",
    uname_spoof_suspect: "疑似 SuSFS 伪装 uname",
    nonstandard_kmi: "非标准 KMI",
    unknown: "KMI 未知"
  };
  var HOOK_FAIL_SHORT = {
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
  var HOOK_FAIL_TEXT = {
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
  var SHELL_INJECT_STATE_TEXT = {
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
  var LIVE_MAX = 240;
  var UPDATE_URLS = [
    "https://raw.githubusercontent.com/Menghua-ovo/menghua-tempo/main/update.json",
    "https://cdn.jsdelivr.net/gh/Menghua-ovo/menghua-tempo@main/update.json"
  ];
  var UPDATE_HOSTS = ["github.com", "raw.githubusercontent.com", "objects.githubusercontent.com", "cdn.jsdelivr.net"];
  var UPDATE_ERR = {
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
  var APP_ALIAS = {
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
    "com.miHoYo.Yuanshen": "原神",
    "com.miHoYo.hkrpg": "崩坏星穹铁道",
    "com.miHoYo.bh3": "崩坏3",
    "com.miHoYo.zenless": "绝区零",
    "com.HoYoverse.hkrpgoversea": "崩铁国际服",
    "com.kurogame.mingchao": "鸣潮",
    "com.kurogame.kjq": "库街区",
    "com.kurogame.pgr": "战双帕弥什",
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
  var ZRAM_ALGO_DESC = {
    lz4kds: "LZ4KD + SDDC 去重：超高压缩比兼顾低延迟，后台留存首选（需重启生效）",
    lz4kd: "纯 LZ4KD 高速高压缩变体，无去重开销（需重启生效）",
    zstd: "原厂高压缩比首选，适合后台应用多但 CPU 负载略高",
    zstdn: "原厂新版本 ZSTD 压缩，高压缩比、较吃 CPU",
    zstdn_o: "原厂定制 ZSTD 变体，偏高压缩比",
    lz4: "极速低延迟均衡档，游戏/重负载最省 CPU",
    lz4k: "原厂低开销快速压缩，速度与压缩率均衡",
    "lzo-rle": "轻量快速兼容档，压缩率略低于 lz4/zstd",
    lzo: "传统低延迟兼容模式",
    deflate: "传统通用压缩，压缩率较高但速度较慢"
  };
  var DISPLAY_OC_SKIP_TEXT = {
    "skip:dry_run": "当前为测试/预览模式，未实际下发",
    "skip:external_oc_daemon": "检测到外部高刷守护活跃，已自动让渡",
    "skip:no_oc_mode": "当前未检测到 >120Hz 超频档位",
    "skip:target_not_found": "目标刷新率在当前分辨率档位表中不存在",
    "skip:parse_failed": "档位表解析失败",
    "skip:invalid_index": "模式索引无效",
    "skip:probe_unavailable": "当前环境不支持档位探测"
  };
  function parsePpsUnlockStat(raw) {
    var parts = String(raw == null ? "" : raw).trim().split(/\s+/).filter(Boolean);
    if (parts.length < 8)
      return null;
    var nums = [];
    for (var i = 0;i < 8; i++) {
      if (!/^-?[0-9]+$/.test(parts[i]))
        return null;
      var n = Number(parts[i]);
      if (!isFinite(n))
        return null;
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
  function parseHzCsv(raw) {
    var seen = {};
    var out = [];
    var parts = String(raw == null ? "" : raw).split(",");
    for (var i = 0;i < parts.length; i++) {
      var t = String(parts[i]).trim();
      if (!/^[0-9]+$/.test(t))
        continue;
      var n = Number(t);
      if (!isFinite(n) || n <= 0 || seen[n])
        continue;
      seen[n] = 1;
      out.push(n);
    }
    out.sort(function(a, b) {
      return a - b;
    });
    return out;
  }
  var SUBPAGE_KEYS = [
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
  var SUBPAGE_META = {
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

  // webroot-src/js/bridge.js
  var notifyToast = function() {};
  function setBridgeToast(fn) {
    notifyToast = fn;
  }
  function $(id) {
    return document.getElementById(id);
  }
  function onEl(id, ev, fn, opts) {
    var el = typeof id === "string" ? $(id) : id;
    if (!el) {
      console.warn("[bind] 缺少元素 #" + id + " ,已跳过 " + ev);
      return null;
    }
    el.addEventListener(ev, fn, opts);
    return el;
  }
  var moduleDir = resolveModuleDir();
  var cbSeq = 0;
  var mutationQueue = Promise.resolve();
  function hasKsu() {
    return !!(window.ksu && typeof window.ksu.exec === "function");
  }
  function isSafeDir(dir) {
    return typeof dir === "string" && dir.length > 0 && dir.length <= 200 && dir.charAt(0) === "/" && dir.indexOf("..") < 0 && /^\/[A-Za-z0-9_.\/-]+$/.test(dir);
  }
  function isValidCsvName(name) {
    return typeof name === "string" && CSV_NAME_RE.test(name);
  }
  function resolveModuleDir() {
    var dir = "";
    try {
      if (window.ksu && typeof window.ksu.moduleInfo === "function") {
        var info = window.ksu.moduleInfo();
        if (info && typeof info === "object") {
          dir = info.moduleDir || info.dir || info.path || "";
        } else if (typeof info === "string") {
          var m = info.match(/"moduleDir"\s*:\s*"([^"]+)"/);
          if (m)
            dir = m[1];
        }
      }
    } catch (e) {
      dir = "";
    }
    return isSafeDir(dir) ? dir : DEFAULT_MODULE_DIR;
  }
  function shQuote(s) {
    return "'" + String(s == null ? "" : s).replace(/'/g, "'\\''") + "'";
  }
  function execAsync(cmd, timeoutMs) {
    timeoutMs = timeoutMs || OP_TIMEOUT_MS;
    return new Promise(function(resolve) {
      if (!hasKsu()) {
        resolve({ code: -1, out: "", err: "no_ksu" });
        return;
      }
      var name = "__menghua_tempo_cb_" + ++cbSeq + "_" + Date.now();
      var done = false;
      var timer = setTimeout(function() {
        finish(-2, "", "timeout");
      }, timeoutMs);
      function finish(code, out, err) {
        if (done)
          return;
        done = true;
        clearTimeout(timer);
        try {
          delete window[name];
        } catch (e) {
          window[name] = undefined;
        }
        var numCode = code === null || code === undefined || code === "" ? -1 : Number(code);
        if (!isFinite(numCode))
          numCode = -1;
        resolve({
          code: numCode,
          out: out == null ? "" : String(out),
          err: err == null ? "" : String(err)
        });
      }
      window[name] = function(a, b, c) {
        if (a && typeof a === "object")
          finish(a.errno, a.stdout, a.stderr);
        else
          finish(a, b, c);
      };
      try {
        var ret;
        if (typeof window.ksu.execWithTimeout === "function") {
          ret = window.ksu.execWithTimeout(cmd, name, String(timeoutMs));
        } else {
          ret = window.ksu.exec(cmd, name);
        }
        if (ret && typeof ret.then === "function") {
          ret.then(function(r) {
            if (r && typeof r === "object")
              finish(r.errno, r.stdout, r.stderr);
            else
              finish(0, r, "");
          })["catch"](function(e) {
            finish(-1, "", String(e));
          });
        }
      } catch (e) {
        finish(-1, "", String(e && e.message || e));
      }
    });
  }
  function sh(args) {
    var script = shQuote(moduleDir + "/bin/menghua_tempo_webui.sh");
    return "sh " + script + (args ? " " + args : "");
  }
  function shArgs(argv) {
    var parts = [];
    var list = Array.isArray(argv) ? argv : [];
    for (var i = 0;i < list.length; i++)
      parts.push(shQuote(list[i]));
    return "sh " + shQuote(moduleDir + "/bin/menghua_tempo_webui.sh") + (parts.length ? " " + parts.join(" ") : "");
  }
  async function readModuleUiPrefs() {
    if (!hasKsu())
      return { ok: false, exists: false, prefs: null };
    try {
      var res = await execAsync(sh("ui_prefs get"), 8000);
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv))
        return { ok: false, exists: false, prefs: null };
      if (kv.EXISTS !== "1" || !kv._BODY)
        return { ok: true, exists: false, prefs: null };
      var parsed = JSON.parse(String(kv._BODY).trim());
      if (parsed && typeof parsed === "object") {
        return { ok: true, exists: true, prefs: parsed };
      }
    } catch (e) {}
    return { ok: false, exists: false, prefs: null };
  }
  async function writeModuleUiPrefs(prefsObj) {
    if (!hasKsu() || !prefsObj || typeof prefsObj !== "object")
      return false;
    try {
      var json = JSON.stringify(prefsObj);
      if (!json || json.length > 15360)
        return false;
      var res = await execAsync(sh("ui_prefs set " + shQuote(json)), 8000);
      var kv = parseKV(res.out);
      return isCmdOk(res, kv);
    } catch (e) {
      return false;
    }
  }
  function enqueueMutation(fn) {
    var next = mutationQueue.then(fn, fn).then(undefined, function(err) {
      console.error("[mutation]", err);
    });
    mutationQueue = next;
    return next;
  }
  function parseKV(text) {
    var out = {};
    var bodySplit = String(text || "").split(/\r?\n---BEGIN---(?:\r?\n|$)/);
    var head = bodySplit[0];
    var lines = head.split(/\r?\n/);
    for (var i = 0;i < lines.length; i++) {
      var line = lines[i];
      var eq = line.indexOf("=");
      if (eq <= 0)
        continue;
      var k = line.slice(0, eq).trim();
      if (!/^[A-Z][A-Z0-9_]*$/.test(k))
        continue;
      out[k] = line.slice(eq + 1).trim();
    }
    if (bodySplit.length > 1)
      out._BODY = bodySplit.slice(1).join(`
---BEGIN---
`);
    return out;
  }
  function isCmdOk(res, kv) {
    return !!(res && res.code === 0 && kv && kv.RESULT === "ok");
  }
  function num(v, fallback) {
    if (v === "" || v === null || v === undefined)
      return fallback !== undefined ? fallback : 0;
    var n = Number(v);
    return isFinite(n) ? n : fallback !== undefined ? fallback : 0;
  }
  function valOr(v, fallback) {
    return v !== undefined && v !== null && v !== "" ? v : fallback;
  }
  function formatCmdError(res, kv, fallbackMsg) {
    var code = kv && (kv.CODE || kv.ERR) || res && res.err || "";
    var base = ERR_MAP[code] || fallbackMsg + (code ? ": " + code : res && res.code !== 0 ? " (exit=" + res.code + ")" : "");
    var detailMap = {
      restore_first: "请先恢复原厂策略",
      shutdown_voltage_rollback_unconfirmed: "回滚结果待确认，请重新读取状态"
    };
    if (kv && kv.DETAIL)
      return base + " (" + (detailMap[kv.DETAIL] || kv.DETAIL) + ")";
    return base;
  }
  function openExternal(scheme, fallback, label) {
    var s = String(scheme || "");
    var fb = String(fallback || "");
    if (!/^(github|coolmarket|https):\/\//i.test(s) || !/^https:\/\//i.test(fb)) {
      notifyToast("不支持的外部链接");
      return;
    }
    var settled = false;
    var timers = [];
    var amFailRe = /Error|Exception|does not exist|Unable to find|Activity class|not found/i;
    function done() {
      settled = true;
      for (var i = 0;i < timers.length; i++)
        clearTimeout(timers[i]);
      timers.length = 0;
    }
    function navFallbackWindow() {
      var w = null;
      try {
        w = window.open(fb, "_blank", "noopener");
      } catch (e) {}
      if (!w) {
        try {
          location.href = fb;
        } catch (e2) {}
      }
    }
    function openBrowserOnly() {
      if (hasKsu()) {
        execAsync("am start -a android.intent.action.VIEW -d " + shQuote(fb) + " 2>&1", 8000).then(function(r) {
          var outErr = String(r && r.out || "") + String(r && r.err || "");
          if (r && r.code === 0 && !amFailRe.test(outErr))
            return;
          navFallbackWindow();
        }, navFallbackWindow);
      } else {
        navFallbackWindow();
      }
    }
    function toFallback() {
      if (settled)
        return;
      done();
      openBrowserOnly();
      notifyToast("未能唤起 App，已尝试改用浏览器打开" + (label ? "（" + label + "）" : ""));
    }
    function tryTopNavigation() {
      try {
        location.href = s;
      } catch (e) {
        toFallback();
        return;
      }
      timers.push(setTimeout(function() {
        if (document.hidden) {
          done();
          return;
        }
        toFallback();
      }, 1500));
    }
    if (/^https:\/\//i.test(s)) {
      openBrowserOnly();
      return;
    }
    if (hasKsu()) {
      execAsync("am start -a android.intent.action.VIEW -d " + shQuote(s) + " 2>&1", 8000).then(function(r) {
        var outErr = String(r && r.out || "") + String(r && r.err || "");
        if (r && r.code === 0 && !amFailRe.test(outErr)) {
          done();
          return;
        }
        tryTopNavigation();
      })["catch"](tryTopNavigation);
      return;
    }
    tryTopNavigation();
  }
  var appIconCache = {};
  var appIconCacheCount = 0;
  function shellFallbackFeatures() {
    return {
      available: false,
      tile: false,
      liveNotify: false,
      clipboardRead: false,
      consoleLogcat: false,
      shareFile: false,
      shareImage: false,
      appIcons: false,
      shortcuts: false,
      widget: false,
      tileBinding: "bright_cap",
      liveNotifyEnabled: false,
      liveNotifyMode: "detailed",
      plugSummaryEnabled: true,
      notifPermGranted: false,
      hostFontScale: 1,
      sdkInt: 0
    };
  }
  function getShellFeatures() {
    try {
      if (window.ksu && typeof window.ksu.getShellFeaturesJson === "function") {
        var raw = window.ksu.getShellFeaturesJson();
        var obj = typeof raw === "string" ? JSON.parse(raw) : raw;
        if (obj && typeof obj === "object") {
          var f = shellFallbackFeatures();
          f.available = true;
          f.tile = !!obj.tile;
          f.liveNotify = !!obj.liveNotify;
          f.clipboardRead = !!obj.clipboardRead;
          f.consoleLogcat = !!obj.consoleLogcat;
          f.shareFile = !!obj.shareFile;
          f.shareImage = !!obj.shareImage;
          f.appIcons = !!obj.appIcons;
          f.shortcuts = !!obj.shortcuts;
          f.widget = !!obj.widget;
          f.tileBinding = typeof obj.tileBinding === "string" && obj.tileBinding ? obj.tileBinding : "bright_cap";
          f.liveNotifyEnabled = !!obj.liveNotifyEnabled;
          f.liveNotifyMode = obj.liveNotifyMode === "compact" ? "compact" : "detailed";
          f.plugSummaryEnabled = obj.plugSummaryEnabled === undefined ? true : !!obj.plugSummaryEnabled;
          f.notifPermGranted = !!obj.notifPermGranted;
          var hfs = Number(obj.hostFontScale);
          f.hostFontScale = isFinite(hfs) && hfs > 0.5 && hfs < 3 ? hfs : 1;
          f.sdkInt = Number(obj.sdkInt) || 0;
          return f;
        }
      }
    } catch (e) {}
    return shellFallbackFeatures();
  }
  function setShellLiveNotifyMode(mode) {
    try {
      if (window.ksu && typeof window.ksu.setLiveNotifyMode === "function") {
        var next = mode === "compact" ? "compact" : "detailed";
        var r = window.ksu.setLiveNotifyMode(next);
        return String(r == null ? "" : r);
      }
    } catch (e) {}
    return "error:unsupported";
  }
  function setShellTileBinding(mode) {
    try {
      if (window.ksu && typeof window.ksu.setTileBinding === "function") {
        var r = window.ksu.setTileBinding(String(mode == null ? "" : mode));
        return String(r == null ? "" : r);
      }
    } catch (e) {}
    return "error:unsupported";
  }
  function setShellLiveNotify(enable) {
    try {
      if (window.ksu && typeof window.ksu.setLiveNotifyEnabled === "function") {
        var r = window.ksu.setLiveNotifyEnabled(!!enable);
        return String(r == null ? "" : r);
      }
    } catch (e) {}
    return "error:unsupported";
  }
  function setShellPlugSummary(enable) {
    try {
      if (window.ksu && typeof window.ksu.setPlugSummaryEnabled === "function") {
        var r = window.ksu.setPlugSummaryEnabled(!!enable);
        return String(r == null ? "" : r);
      }
    } catch (e) {}
    return "error:unsupported";
  }
  function shareShellLocalFile(absPath, mimeType, title) {
    try {
      if (window.ksu && typeof window.ksu.shareLocalFile === "function") {
        var r = window.ksu.shareLocalFile(String(absPath == null ? "" : absPath), String(mimeType == null ? "application/gzip" : mimeType), String(title == null ? "分享诊断文件" : title));
        return String(r == null ? "" : r);
      }
    } catch (e) {}
    return "error:unsupported";
  }
  function shareShellImageBase64(b64, filename, title) {
    var name = String(filename == null ? "" : filename);
    var data = String(b64 == null ? "" : b64);
    if (!/^menghua-tempo-[A-Za-z0-9._-]+\.png$/.test(name))
      return "error:bad_name";
    if (data.indexOf("data:image/png;base64,") === 0)
      data = data.slice("data:image/png;base64,".length);
    if (!data)
      return "error:bad_data";
    if (data.length > 5600000)
      return "error:too_large";
    try {
      if (window.ksu && typeof window.ksu.shareImageBase64 === "function") {
        var r = window.ksu.shareImageBase64(data, name, String(title == null ? "梦华萤律 · 电池体检" : title));
        return String(r == null ? "" : r);
      }
    } catch (e) {}
    return "error:unsupported";
  }
  function getShellAppIcon(pkg) {
    var clean = String(pkg == null ? "" : pkg).trim();
    if (!clean || clean.length > 128)
      return "";
    if (Object.prototype.hasOwnProperty.call(appIconCache, clean)) {
      return appIconCache[clean];
    }
    try {
      if (window.ksu && typeof window.ksu.getAppIconBase64 === "function") {
        var uri = String(window.ksu.getAppIconBase64(clean) || "");
        var valid = uri.indexOf("data:image/") === 0 ? uri : "";
        if (valid) {
          if (appIconCacheCount >= 256) {
            appIconCache = {};
            appIconCacheCount = 0;
          }
          appIconCache[clean] = valid;
          appIconCacheCount++;
        }
        return valid;
      }
    } catch (e) {}
    return "";
  }
  function readShellClipboard() {
    try {
      if (window.ksu && typeof window.ksu.readClipboardText === "function") {
        var t = window.ksu.readClipboardText();
        return { supported: true, text: String(t == null ? "" : t) };
      }
    } catch (e) {}
    return { supported: false, text: "" };
  }

  // webroot-src/js/registry.js
  var PAGE_REGISTRY = [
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
  var SETTING_REGISTRY = [
    { id: "charge_enable", confKey: "CHARGE_ENABLE", pageId: "charging:thermal", targetElId: "chargeEnableSwitch", groupSlot: "charging_core", title: "充电接管总开关", techName: "CHARGE_ENABLE", unit: "", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["总开关", "接管", "控充"] },
    { id: "thermal_target", confKey: "THERMAL_TARGET", pageId: "charging:thermal", targetElId: "inThermalTarget", groupSlot: "charging_core", title: "温控目标", techName: "THERMAL_TARGET", unit: "°C", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["温度", "温控", "thermal"] },
    { id: "bright_cap_max", confKey: "BRIGHT_SCREEN_CAP_MAX", pageId: "charging:thermal", targetElId: "inBrightCapMax", groupSlot: "charging_core", title: "亮屏电流上限", techName: "BRIGHT_SCREEN_CAP_MAX", unit: "mA", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["亮屏", "快充", "电流"] },
    { id: "screen_off_cap_max", confKey: "SCREEN_OFF_CAP_MAX", pageId: "charging:thermal", targetElId: "inScreenOffCap", groupSlot: "charging_core", title: "息屏电流上限", techName: "SCREEN_OFF_CAP_MAX", unit: "mA", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["息屏", "快充", "电流"] },
    { id: "pps_55w_ko", confKey: "PPS_55W_KO_ENABLE", pageId: "charging:proto", targetElId: "pps5aSwitch", groupSlot: "charging_proto", title: "55W PPS 激活", techName: "PPS_55W_KO_ENABLE", unit: "", applyTiming: "replug", density: "both", deviceScope: "universal", keywords: ["55W", "PPS", "5A", "PPS_5A_ENABLE"] },
    { id: "pd_wired_boost", confKey: "PD_WIRED_BOOST_ENABLE", pageId: "charging:proto", targetElId: "pdBoostSwitch", groupSlot: "charging_proto", title: "固定档 PD 9V 提速", techName: "PD_WIRED_BOOST_ENABLE", unit: "", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["PD", "9V", "充电宝", "提速"] },
    { id: "pd_wired_icl", confKey: "PD_WIRED_ICL_MA", pageId: "charging:proto", targetElId: "inPdWiredIcl", groupSlot: "charging_proto", title: "有线输入电流上限", techName: "WIRED_ICL", unit: "mA", applyTiming: "instant", density: "expert", deviceScope: "universal", keywords: ["ICL", "WIRED_ICL", "PD", "输入电流"] },
    { id: "pd_wired_fcc", confKey: "PD_WIRED_FCC_MA", pageId: "charging:proto", targetElId: "inPdWiredFcc", groupSlot: "charging_proto", title: "电池充电电流上限", techName: "WIRED_FCC", unit: "mA", applyTiming: "instant", density: "expert", deviceScope: "universal", keywords: ["FCC", "WIRED_FCC", "PD", "电池电流"] },
    { id: "charge_limit_soc", confKey: "CHARGE_LIMIT_SOC", pageId: "charging:limit", targetElId: "inChargeLimitSoc", groupSlot: "charging_sched", title: "停充目标电量", techName: "CHARGE_LIMIT_SOC", unit: "%", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["停充", "电量", "80%", "85%"] },
    { id: "charge_limit_hyst", confKey: "CHARGE_LIMIT_HYST", pageId: "charging:limit", targetElId: "inChargeLimitHyst", groupSlot: "charging_sched", title: "停充恢复回差", techName: "CHARGE_LIMIT_HYST", unit: "%", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["回差", "恢复", "停充"] },
    { id: "night_mode_enable", confKey: "NIGHT_MODE_ENABLE", pageId: "charging:night", targetElId: "nightModeSwitch", groupSlot: "charging_sched", title: "启用夜间慢充", techName: "NIGHT_MODE_ENABLE", unit: "", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["夜间", "慢充", "分时段"] },
    { id: "night_start_hm", confKey: "NIGHT_START_HM", pageId: "charging:night", targetElId: "inNightStart", groupSlot: "charging_sched", title: "夜间开始时间", techName: "NIGHT_START_HM", unit: "", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["开始时间", "夜间", "23:00"] },
    { id: "night_end_hm", confKey: "NIGHT_END_HM", pageId: "charging:night", targetElId: "inNightEnd", groupSlot: "charging_sched", title: "夜间结束时间", techName: "NIGHT_END_HM", unit: "", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["结束时间", "夜间", "07:00"] },
    { id: "night_thermal_target", confKey: "NIGHT_THERMAL_TARGET", pageId: "charging:night", targetElId: "inNightThermal", groupSlot: "charging_sched", title: "夜间温控目标", techName: "NIGHT_THERMAL_TARGET", unit: "°C", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["夜间", "温控", "38"] },
    { id: "night_cap_max", confKey: "NIGHT_CAP_MAX", pageId: "charging:night", targetElId: "inNightCap", groupSlot: "charging_sched", title: "夜间电流封顶", techName: "NIGHT_CAP_MAX", unit: "mA", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["夜间", "电流", "限流"] },
    { id: "night_hold_soc", confKey: "NIGHT_HOLD_SOC", pageId: "charging:night", targetElId: "inNightHoldSoc", groupSlot: "charging_sched", title: "夜间暂缓停充阈值", techName: "NIGHT_HOLD_SOC", unit: "%", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["夜间停充", "夜间暂缓停充", "定时充满", "起床充满", "night", "hold"] },
    { id: "app_charge_thermal", confKey: "APP_CHARGE_GENTLE_THERMAL", pageId: "charging:app", targetElId: "inAppChargeThermal", groupSlot: "charging_sched", title: "前台温和控温目标", techName: "APP_CHARGE_GENTLE_THERMAL", unit: "°C", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["前台", "游戏", "温控"] },
    { id: "app_charge_cap", confKey: "APP_CHARGE_CAP_MA", pageId: "charging:app", targetElId: "inAppChargeCap", groupSlot: "charging_sched", title: "前台限流上限", techName: "APP_CHARGE_CAP_MA", unit: "mA", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["前台", "限流", "游戏"] },
    { id: "app_charge_bypass", confKey: "APP_CHARGE_BYPASS_MIN_SOC", pageId: "charging:app", targetElId: "inAppChargeBypassSoc", groupSlot: "charging_sched", title: "旁路最低电量", techName: "APP_CHARGE_BYPASS_MIN_SOC", unit: "%", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["旁路", "最低电量", "游戏"] },
    { id: "zram_size", confKey: "ZRAM_SIZE_MB", pageId: "features:zram", targetElId: "zramSizeGroup", groupSlot: "features_perf", title: "内存压缩容量", techName: "ZRAM_SIZE_MB", unit: "MB", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["ZRAM", "内存", "压缩", "16G"] },
    { id: "zram_algo", confKey: "ZRAM_ALGO", pageId: "features:zram", targetElId: "zramAlgoTrigger", groupSlot: "features_perf", title: "压缩算法", techName: "ZRAM_ALGO", unit: "", applyTiming: "reboot", density: "both", deviceScope: "universal", keywords: ["算法", "LZ4KDS", "zstd", "lz4"] },
    { id: "zram_lz4kds_builtin", confKey: "ZRAM_LZ4KDS_BUILTIN", pageId: "features:zram", targetElId: "zramAlgoTrigger", groupSlot: "features_perf", title: "内置 LZ4KDS 驱动侧载", techName: "LZ4KDS / preinit", unit: "", applyTiming: "reboot", density: "both", deviceScope: "pkr110_only", keywords: ["LZ4KDS", "LZ4KD", "SDDC", "侧载", "PKR110"] },
    { id: "display_oc_delay", confKey: "DISPLAY_OC_DELAY_MS", pageId: "features:display_oc", targetElId: "inDisplayOcDelay", groupSlot: "features_perf", title: "超频恢复延迟", techName: "DISPLAY_OC_DELAY_MS", unit: "ms", applyTiming: "instant", density: "expert", deviceScope: "probe_gated", keywords: ["高刷", "延迟", "指纹", "144"] },
    { id: "display_oc_gap", confKey: "DISPLAY_OC_STEP_GAP_MS", pageId: "features:display_oc", targetElId: "inDisplayOcGap", groupSlot: "features_perf", title: "跳板档位间隔", techName: "DISPLAY_OC_STEP_GAP_MS", unit: "ms", applyTiming: "instant", density: "expert", deviceScope: "probe_gated", keywords: ["跳板", "间隔", "130", "144"] },
    { id: "touch_rate", confKey: "TOUCH_RATE", pageId: "features:touch", targetElId: "touchRateGroup", groupSlot: "features_perf", title: "触控采样率", techName: "TOUCH_RATE", unit: "Hz", applyTiming: "instant", density: "both", deviceScope: "probe_gated", keywords: ["触控", "采样率", "360Hz"] },
    { id: "media_volume", confKey: "MEDIA_VOLUME_STEPS", pageId: "features:volume", targetElId: "volumeStepsGroup", groupSlot: "features_daily", title: "媒体音量总阶数", techName: "ro.config.media_vol_steps", unit: "阶", applyTiming: "reboot", density: "both", deviceScope: "universal", keywords: ["音量", "阶数", "30"] },
    { id: "shutdown_volt", confKey: "GAUGE_SHUTDOWN_VOLTAGE", pageId: "features:jierong", targetElId: "inShutdownVolt", groupSlot: "features_sysbatt", title: "软件关机电压", techName: "GAUGE_SHUTDOWN_VOLTAGE", unit: "mV", applyTiming: "instant", density: "both", deviceScope: "probe_gated", keywords: ["解容", "关机电压", "2800"] },
    { id: "term_volt", confKey: "GAUGE_TERM_VOLTAGE", pageId: "features:jierong", targetElId: "inTermVolt", groupSlot: "features_sysbatt", title: "电量计截止电压", techName: "GAUGE_TERM_VOLTAGE", unit: "mV", applyTiming: "instant", density: "expert", deviceScope: "probe_gated", keywords: ["解容", "截止电压", "电量计"] },
    { id: "engage_max_temp", confKey: "ENGAGE_MAX_TEMP", pageId: "charging:expert", targetElId: "inEngageMaxTemp", groupSlot: "charging_expert", title: "高温退回阈值", techName: "ENGAGE_MAX_TEMP", unit: "°C", applyTiming: "instant", density: "expert", deviceScope: "universal", keywords: ["高温", "退回", "49.5"] },
    { id: "failsafe", confKey: "FAILSAFE", pageId: "charging:expert", targetElId: "inFailsafe", groupSlot: "charging_expert", title: "过压保护线", techName: "FAILSAFE", unit: "mV", applyTiming: "instant", density: "expert", deviceScope: "universal", keywords: ["过压", "锁存", "FAILSAFE"] },
    { id: "ui_pred_back", confKey: "UI_PRED_BACK", pageId: "settings:appearance", targetElId: "predBackRow", groupSlot: "settings_core", title: "预测性返回手势", techName: "OnBackAnimationCallback", unit: "", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["预测性返回", "返回", "手势", "交互", "侧滑"] },
    { id: "ui_edge_back", confKey: "UI_EDGE_BACK", pageId: "settings:appearance", targetElId: "edgeBackRow", groupSlot: "settings_core", title: "横移返回手势", techName: "Edge Back Swipe", unit: "", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["横移返回", "边缘", "滑动关闭", "手势", "上一页"] },
    { id: "ui_page_swipe", confKey: "UI_PAGE_SWIPE", pageId: "settings:appearance", targetElId: "pageSwipeModeBtn", groupSlot: "settings_core", title: "页面切换手势", techName: "Cross-Axis Swipe", unit: "", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["页面切换", "翻页手势", "跨轴拦截", "横滑"] },
    { id: "ui_global_zoom", confKey: "UI_ZOOM", pageId: "settings:appearance", targetElId: "uiZoomBlock", groupSlot: "settings_core", title: "界面缩放", techName: "Global UI Zoom (75%-125%)", unit: "%", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["界面缩放", "显示比例", "80%", "全局缩放", "DPI"] },
    { id: "ui_ignore_home_warn", confKey: "UI_IGNORE_HOME_WARN", pageId: "settings:appearance", targetElId: "ignoreHomeWarnRow", groupSlot: "settings_core", title: "无视主页警告", techName: "Suppress Home Warnings", unit: "", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["无视警告", "隐藏警告", "主页警告", "横幅", "免打扰"] },
    { id: "csv_max_files", confKey: "CSV_MAX_FILES", pageId: "diag:logs", targetElId: "inCsvMaxFiles", groupSlot: "diag_tools", title: "会话归档保留份数", techName: "CSV_MAX_FILES", unit: "份", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["存储", "清理", "CSV", "保留", "预算"] },
    { id: "log_budget_mb", confKey: "LOG_BUDGET_MB", pageId: "diag:logs", targetElId: "inLogBudgetMb", groupSlot: "diag_tools", title: "日志空间预算", techName: "LOG_BUDGET_MB", unit: "MB", applyTiming: "instant", density: "both", deviceScope: "universal", keywords: ["存储", "日志", "预算", "清理"] }
  ];
  var APPLY_TIMING_LABELS = {
    instant: "应用后热生效",
    replug: "重新拔插后生效",
    reboot: "需重启生效"
  };
  function getPageMeta(id) {
    var k = String(id || "").trim();
    for (var i = 0;i < PAGE_REGISTRY.length; i++) {
      if (PAGE_REGISTRY[i].id === k)
        return PAGE_REGISTRY[i];
    }
    return null;
  }
  function getSettingMeta(confKey) {
    var k = String(confKey || "").trim();
    for (var i = 0;i < SETTING_REGISTRY.length; i++) {
      if (SETTING_REGISTRY[i].confKey === k)
        return SETTING_REGISTRY[i];
    }
    return null;
  }
  function applyTimingLabel(timing) {
    return APPLY_TIMING_LABELS[timing] || APPLY_TIMING_LABELS.instant;
  }
  var SEARCH_SUGGESTIONS = ["电流", "旁路", "夜间", "144", "压缩", "健康度", "音量", "解容", "壁纸"];
  function detectDeviceTier(d) {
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
    if (!combined)
      return "flagship_pkr110";
    return /PKR110|OP60EBL1|Ace\s*5\s*Pro|Ace5Pro/i.test(combined) ? "flagship_pkr110" : "oplus_universal";
  }
  function isPkr110Device(d) {
    return detectDeviceTier(d) === "flagship_pkr110";
  }
  function isBuiltinLz4kdsAllowed(d) {
    d = d || {};
    if (!isPkr110Device(d))
      return false;
    if (d.ZRAM_LZ4KDS_BUILTIN_BLOCK_REASON === "unsupported_device_model")
      return false;
    return d.ZRAM_LZ4KDS_BUILTIN_SUPPORTED === "1" && d.ZRAM_LZ4KDS_CONFLICT !== "1";
  }
  function searchRegistry(query, opts) {
    opts = opts || {};
    var q = String(query == null ? "" : query).trim().toLowerCase();
    var includePending = !!opts.includePending;
    var pkr110 = opts.deviceStatus ? isPkr110Device(opts.deviceStatus) : true;
    var out = [];
    for (var i = 0;i < PAGE_REGISTRY.length; i++) {
      var p = PAGE_REGISTRY[i];
      if (!includePending && !p.ready)
        continue;
      var title = p.id === "features:zram" && pkr110 ? "ZRAM 与 LZ4KDS 内存压缩" : p.title;
      var blob = [title, p.title, p.techName, p.shortHint].concat(p.keywords || []).join(" ").toLowerCase();
      if (!q || blob.indexOf(q) >= 0) {
        out.push({
          kind: "page",
          id: p.id,
          pageId: p.id,
          tab: p.tab,
          title,
          techName: p.techName,
          hint: p.shortHint,
          density: p.density,
          deviceScope: p.deviceScope || "universal"
        });
      }
    }
    for (var j = 0;j < SETTING_REGISTRY.length; j++) {
      var s = SETTING_REGISTRY[j];
      if (s.deviceScope === "pkr110_only" && !pkr110)
        continue;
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
  function suggestSearchTerms(query) {
    var q = String(query == null ? "" : query).trim().toLowerCase();
    if (!q)
      return SEARCH_SUGGESTIONS.slice(0, 6);
    var out = [];
    for (var i = 0;i < SEARCH_SUGGESTIONS.length; i++) {
      var term = SEARCH_SUGGESTIONS[i];
      if (term.toLowerCase() !== q)
        out.push(term);
      if (out.length >= 6)
        break;
    }
    return out;
  }

  // webroot-src/js/state.js
  var state = {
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
    hostFontScale: 1,
    uiDensity: "expert",
    themePreset: "tempo_mint",
    subcardStyle: "pearl",
    predBack: true,
    edgeBack: true,
    pageSwipeMode: "cross_lock",
    uiZoom: 1,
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
  var runtime = {
    csvDetailPlot: null,
    scrubX: 0,
    scrubPending: false,
    csvScrubbing: false,
    modalCallback: null,
    mutationGen: 0,
    appSearchTimer: null
  };
  var hooks = {
    loadStatus: null,
    loadDiag: null,
    onSubpageOpen: null,
    onAmoledApplied: null,
    refreshConfTxn: null
  };
  function readUiPref(key, fallback) {
    try {
      var v = localStorage.getItem(key);
      return v || fallback;
    } catch (e) {
      return fallback;
    }
  }
  function writeUiPref(key, val) {
    try {
      localStorage.setItem(key, val);
    } catch (e) {}
  }
  function setBusy(on) {
    state.busy = !!on;
    var bar = $("busyBar");
    if (bar)
      bar.hidden = !on;
  }

  // webroot-src/js/v353-w4-pure.js
  function toFiniteNum(v) {
    var n = Number(v);
    return isFinite(n) ? n : 0;
  }
  function clampNum(v, lo, hi) {
    var n = toFiniteNum(v);
    if (n < lo)
      return lo;
    if (n > hi)
      return hi;
    return n;
  }
  function pad2(n) {
    return n < 10 ? "0" + n : String(n);
  }
  function parseNameTs(name) {
    var m = /-([0-9]{9,13})\.csv/.exec(String(name || ""));
    if (!m)
      return 0;
    var n = Number(m[1]);
    if (!isFinite(n) || n <= 0)
      return 0;
    return n < 1000000000000 ? n * 1000 : n;
  }
  var RUNTIME_SUBSYSTEMS = ["service", "charging", "touch", "display_oc", "low_batt"];
  var RUNTIME_SUBSYSTEM_META = {
    service: { label: "主守护（epoll）", hint: "主守护 epoll 事件循环" },
    charging: { label: "控充引擎", hint: "控充引擎与 Votable 写节点" },
    touch: { label: "触控与前台感知循环", hint: "触控采样率与前台感知循环" },
    display_oc: { label: "高刷恢复守护", hint: "亮屏/解锁后恢复高刷新率" },
    low_batt: { label: "低电防省电守护", hint: "低电量防超级省电策略" }
  };
  function runtimeRow(line) {
    var seg = String(line == null ? "" : line).split("|");
    if (seg.length < 2)
      return null;
    var id = String(seg[0] || "").trim();
    if (!id)
      return null;
    var meta = Object.prototype.hasOwnProperty.call(RUNTIME_SUBSYSTEM_META, id) ? RUNTIME_SUBSYSTEM_META[id] : { label: id, hint: "" };
    return {
      id,
      label: meta.label,
      hint: meta.hint,
      running: String(seg[1] || "").trim() === "1",
      pid: Math.max(0, Math.round(toFiniteNum(seg[2]))),
      metricA: Math.max(0, toFiniteNum(seg[3])),
      metricB: Math.max(0, toFiniteNum(seg[4])),
      metricC: Math.max(0, toFiniteNum(seg[5])),
      note: seg.length > 6 ? seg.slice(6).join("|").trim() : ""
    };
  }
  function parseRuntimeStatsKv(kv) {
    var k = kv || {};
    var uptimeSec = Math.max(0, Math.floor(toFiniteNum(k.UPTIME_SEC)));
    var count = Math.max(0, Math.floor(toFiniteNum(k.RT_COUNT)));
    var lines = [];
    var i;
    if (count > 0) {
      for (i = 1;i <= count && i <= 64; i++) {
        if (k["RT_" + i] !== undefined)
          lines.push(k["RT_" + i]);
      }
    } else {
      for (i = 1;i <= 64; i++) {
        if (k["RT_" + i] !== undefined)
          lines.push(k["RT_" + i]);
      }
    }
    var parsed = [];
    var seen = {};
    for (var li = 0;li < lines.length; li++) {
      var row = runtimeRow(lines[li]);
      if (!row || seen[row.id])
        continue;
      seen[row.id] = true;
      parsed.push(row);
    }
    var ordered = [];
    for (var oi = 0;oi < RUNTIME_SUBSYSTEMS.length; oi++) {
      for (var pi = 0;pi < parsed.length; pi++) {
        if (parsed[pi].id === RUNTIME_SUBSYSTEMS[oi]) {
          ordered.push(parsed[pi]);
          break;
        }
      }
    }
    for (var ui = 0;ui < parsed.length; ui++) {
      if (RUNTIME_SUBSYSTEMS.indexOf(parsed[ui].id) < 0)
        ordered.push(parsed[ui]);
    }
    return {
      bootId: String(k.BOOT_ID == null ? "" : k.BOOT_ID).trim(),
      uptimeSec,
      rows: ordered,
      count: ordered.length
    };
  }
  function computeZeroForkPct(rows) {
    var list = Array.isArray(rows) ? rows : rows && Array.isArray(rows.rows) ? rows.rows : [];
    var total = 0;
    var skipped = 0;
    for (var i = 0;i < list.length; i++) {
      var r = list[i] || {};
      total += Math.max(0, toFiniteNum(r.metricA));
      skipped += Math.max(0, toFiniteNum(r.metricB));
    }
    if (total <= 0)
      return 0;
    var pct = Math.round(skipped * 100 / total);
    if (pct < 0)
      return 0;
    if (pct > 100)
      return 100;
    return pct;
  }
  function formatUptimeCompact(uptimeSec) {
    var s = Math.max(0, Math.floor(toFiniteNum(uptimeSec)));
    var h = Math.floor(s / 3600);
    var m = Math.floor(s % 3600 / 60);
    if (h > 0)
      return h + "h " + m + "m";
    if (m > 0)
      return m + "m";
    if (s > 0)
      return s + "s";
    return "0m";
  }
  function runtimeBadgeText(data) {
    var d = data || {};
    return "开机 " + formatUptimeCompact(d.uptimeSec) + " · 省开销 " + computeZeroForkPct(d.rows) + "%";
  }
  var COMPAT_DIMENSIONS = [
    { id: "rom_build", label: "系统固件版本" },
    { id: "kernel_kmi", label: "内核版本与 KMI" },
    { id: "cvchg_ko", label: "充电内核钩子 (cvchg.ko)" },
    { id: "pps_55w", label: "免 DTBO 55W PPS 能力" },
    { id: "votables_core", label: "核心充电 Votable 选票节点" },
    { id: "mmi_plc", label: "停充与系统 PLC 旁路节点" },
    { id: "shell_tzs", label: "三路壳温 emul_temp 温区" },
    { id: "dtbo_caps", label: "DTBO 硬件破限状态" },
    { id: "batt_health_dt", label: "硅碳电池真健康设备树表" },
    { id: "zram_lz4kds", label: "ZRAM 与内置 LZ4KDS 驱动" },
    { id: "touch_chan", label: "触控 HIDL 与 24811 配置" },
    { id: "super_ps_xml", label: "1% 防超级省电策略备份" }
  ];
  var COMPAT_LABELS = {};
  for (_di = 0;_di < COMPAT_DIMENSIONS.length; _di++) {
    COMPAT_LABELS[COMPAT_DIMENSIONS[_di].id] = COMPAT_DIMENSIONS[_di].label;
  }
  var _di;
  var COMPAT_STATUS_LABELS = {
    regressed: "退化",
    improved: "改善",
    changed: "变化",
    unchanged: "一致"
  };
  function normalizeCompatStatus(status) {
    var v = String(status == null ? "" : status).trim().toLowerCase();
    return Object.prototype.hasOwnProperty.call(COMPAT_STATUS_LABELS, v) ? v : "changed";
  }
  function compatPriority(status) {
    var s = normalizeCompatStatus(status);
    if (s === "regressed")
      return 0;
    if (s === "improved")
      return 1;
    if (s === "changed")
      return 2;
    return 3;
  }
  function sortCompatDiffItems(items) {
    var arr = Array.isArray(items) ? items : [];
    var wrapped = [];
    for (var i = 0;i < arr.length; i++)
      wrapped.push({ it: arr[i], idx: i });
    wrapped.sort(function(a, b) {
      var pa = compatPriority(a.it && a.it.status);
      var pb = compatPriority(b.it && b.it.status);
      if (pa !== pb)
        return pa - pb;
      return a.idx - b.idx;
    });
    var out = [];
    for (var j = 0;j < wrapped.length; j++)
      out.push(wrapped[j].it);
    return out;
  }
  function parseCompatDiffKv(kv) {
    var k = kv || {};
    var hasBaseline = String(k.HAS_BASELINE == null ? "0" : k.HAS_BASELINE) === "1";
    var hasDiff = String(k.HAS_DIFF == null ? "0" : k.HAS_DIFF) === "1";
    var otaPendingAck = String(k.OTA_PENDING_ACK == null ? "0" : k.OTA_PENDING_ACK) === "1";
    var prevBuild = String(k.PREV_BUILD == null ? "" : k.PREV_BUILD).trim();
    var curBuild = String(k.CUR_BUILD == null ? "" : k.CUR_BUILD).trim();
    var prevKernel = String(k.PREV_KERNEL == null ? "" : k.PREV_KERNEL).trim();
    var curKernel = String(k.CUR_KERNEL == null ? "" : k.CUR_KERNEL).trim();
    var count = Math.max(0, Math.floor(toFiniteNum(k.DIFF_COUNT)));
    var lines = [];
    var i;
    if (count > 0) {
      for (i = 1;i <= count && i <= 64; i++) {
        if (k["DIFF_" + i] !== undefined)
          lines.push(k["DIFF_" + i]);
      }
    } else {
      for (i = 1;i <= 64; i++) {
        if (k["DIFF_" + i] !== undefined)
          lines.push(k["DIFF_" + i]);
      }
    }
    var items = [];
    var counted = { regressed: 0, improved: 0, changed: 0, unchanged: 0 };
    var seen = {};
    for (var li = 0;li < lines.length; li++) {
      var seg = String(lines[li] == null ? "" : lines[li]).split("|");
      if (seg.length < 4)
        continue;
      var id = String(seg[0] || "").trim();
      if (!id || seen[id])
        continue;
      seen[id] = true;
      var status = normalizeCompatStatus(seg[1]);
      counted[status]++;
      items.push({
        id,
        label: Object.prototype.hasOwnProperty.call(COMPAT_LABELS, id) ? COMPAT_LABELS[id] : id,
        status,
        prevVal: String(seg[2] == null ? "" : seg[2]).trim(),
        curVal: String(seg[3] == null ? "" : seg[3]).trim(),
        note: seg.length > 4 ? seg.slice(4).join("|").trim() : ""
      });
    }
    var regressedCount = k.REGRESSED_COUNT !== undefined && k.REGRESSED_COUNT !== "" ? Math.max(0, Math.floor(toFiniteNum(k.REGRESSED_COUNT))) : counted.regressed;
    var improvedCount = k.IMPROVED_COUNT !== undefined && k.IMPROVED_COUNT !== "" ? Math.max(0, Math.floor(toFiniteNum(k.IMPROVED_COUNT))) : counted.improved;
    var changedCount = k.CHANGED_COUNT !== undefined && k.CHANGED_COUNT !== "" ? Math.max(0, Math.floor(toFiniteNum(k.CHANGED_COUNT))) : counted.changed;
    var unchangedCount = k.UNCHANGED_COUNT !== undefined && k.UNCHANGED_COUNT !== "" ? Math.max(0, Math.floor(toFiniteNum(k.UNCHANGED_COUNT))) : counted.unchanged;
    return {
      hasBaseline,
      hasDiff,
      otaPendingAck,
      prevBuild,
      curBuild,
      prevKernel,
      curKernel,
      regressedCount,
      improvedCount,
      changedCount,
      unchangedCount,
      items: sortCompatDiffItems(items)
    };
  }
  function compatDiffShouldExpand(data) {
    var d = data || {};
    return d.hasDiff === true || d.otaPendingAck === true || Math.max(0, toFiniteNum(d.regressedCount)) > 0;
  }
  function compatDiffBadge(data) {
    var d = data || {};
    var reg = Math.max(0, Math.floor(toFiniteNum(d.regressedCount)));
    if (reg > 0)
      return { tone: "danger", text: "发现 " + reg + " 项退化需留意" };
    if (d.hasBaseline === false)
      return { tone: "info", text: "已记录当前兼容基线（12 项）" };
    if (d.hasDiff) {
      var total = Math.max(0, Math.floor(toFiniteNum(d.improvedCount))) + Math.max(0, Math.floor(toFiniteNum(d.changedCount)));
      return { tone: "ok", text: "OTA 升级兼容无退化（变更 " + total + " 项）" };
    }
    return { tone: "info", text: "基线一致（12 项正常）" };
  }
  function compatStatusLabel(status) {
    return COMPAT_STATUS_LABELS[normalizeCompatStatus(status)] || "变化";
  }
  function shortKernelLabel(raw) {
    var s = String(raw == null ? "" : raw).trim();
    if (!s)
      return "未知";
    var m = /\(([^()]+)\)\s*$/.exec(s);
    var v = m && m[1].trim() ? m[1].trim() : s.replace(/\s+/g, " ");
    return v.length > 28 ? v.slice(0, 27) + "…" : v;
  }
  function compatVersionLine(data) {
    var d = data || {};
    var prevBuild = String(d.prevBuild == null ? "" : d.prevBuild).trim();
    var curBuild = String(d.curBuild == null ? "" : d.curBuild).trim();
    var curText = (curBuild || "未知") + "（" + shortKernelLabel(d.curKernel) + "）";
    if (!d.hasBaseline || !prevBuild)
      return "当前基线：" + curText;
    var prevText = prevBuild + "（" + shortKernelLabel(d.prevKernel) + "）";
    return "旧基线：" + prevText + " → 当前：" + curText;
  }
  var CSV_RANGE_PRESETS = [
    { value: "all", label: "全部" },
    { value: "7d", label: "近7天" },
    { value: "30d", label: "近30天" }
  ];
  var CSV_PROTO_PRESETS = [
    { value: "all", label: "全部协议" },
    { value: "ufcs", label: "UFCS" },
    { value: "pps", label: "PPS" },
    { value: "svooc", label: "SVOOC" },
    { value: "pd", label: "PD" }
  ];
  var CSV_PROTO_CODES = {
    ufcs: [15],
    pps: [8],
    svooc: [14, 13],
    pd: [6, 7]
  };
  function defaultCsvFilter() {
    return { range: "all", proto: "all", query: "" };
  }
  function resetCsvFilter(filter) {
    var f = filter || {};
    f.range = "all";
    f.proto = "all";
    f.query = "";
    return f;
  }
  function parseCsvMetaLines(lines) {
    var arr = Array.isArray(lines) ? lines : String(lines == null ? "" : lines).split(/\r?\n/);
    var map = {};
    for (var i = 0;i < arr.length; i++) {
      var line = String(arr[i] == null ? "" : arr[i]).trim();
      if (line.indexOf("CSVMETA=") !== 0)
        continue;
      var seg = line.slice(8).split("|");
      var name = String(seg[0] || "").trim();
      if (!name)
        continue;
      var code = Math.max(0, Math.floor(toFiniteNum(seg[1])));
      var note = seg.length > 5 ? seg.slice(5).join("|").trim() : "";
      map[name] = {
        name,
        protoCode: code,
        protoLabel: PROTO_MAP[String(code)] || "",
        startSoc: clampNum(seg[2], 0, 100),
        endSoc: clampNum(seg[3], 0, 100),
        peakW: Math.max(0, toFiniteNum(seg[4])),
        userNote: note
      };
    }
    return map;
  }
  function mergeCsvMetaLines(list, lines) {
    var src = Array.isArray(list) ? list : [];
    var meta = parseCsvMetaLines(lines);
    var out = [];
    for (var i = 0;i < src.length; i++) {
      var item = src[i];
      if (!item)
        continue;
      var copy = {};
      for (var k in item) {
        if (Object.prototype.hasOwnProperty.call(item, k))
          copy[k] = item[k];
      }
      var m = meta[item.name];
      copy.hasMeta = !!m;
      if (m) {
        copy.protoCode = m.protoCode;
        copy.protoLabel = m.protoLabel;
        copy.startSoc = m.startSoc;
        copy.endSoc = m.endSoc;
        copy.peakW = m.peakW;
        copy.userNote = m.userNote;
      } else {
        copy.protoCode = 0;
        copy.protoLabel = "";
        copy.startSoc = 0;
        copy.endSoc = 0;
        copy.peakW = 0;
        copy.userNote = item.userNote !== undefined ? String(item.userNote || "") : "";
      }
      out.push(copy);
    }
    return out;
  }
  function sessionDateKey(item) {
    if (!item)
      return "";
    var ts = toFiniteNum(item.tsMs) || parseNameTs(item.name);
    if (ts <= 0)
      return "";
    var d = new Date(ts);
    if (isNaN(d.getTime()))
      return "";
    return d.getFullYear() + "-" + pad2(d.getMonth() + 1) + "-" + pad2(d.getDate());
  }
  function extractSessionMonths(list, maxMonths) {
    var limit = Math.floor(toFiniteNum(maxMonths));
    if (!(limit > 0))
      limit = 6;
    var arr = Array.isArray(list) ? list : [];
    var counts = {};
    var keys = [];
    for (var i = 0;i < arr.length; i++) {
      var dk = sessionDateKey(arr[i]);
      if (!dk)
        continue;
      var month = dk.slice(0, 7);
      if (!Object.prototype.hasOwnProperty.call(counts, month)) {
        counts[month] = 0;
        keys.push(month);
      }
      counts[month]++;
    }
    keys.sort(function(a, b) {
      if (a === b)
        return 0;
      return a < b ? 1 : -1;
    });
    var out = [];
    for (var j = 0;j < keys.length && j < limit; j++) {
      var m = keys[j];
      out.push({ value: "month:" + m, month: m, label: m, count: counts[m] });
    }
    return out;
  }
  function filterCsvSessions(list, filter, nowMs) {
    var arr = Array.isArray(list) ? list : [];
    var f = filter || {};
    var range = String(f.range == null ? "all" : f.range).trim() || "all";
    var proto = String(f.proto == null ? "all" : f.proto).trim().toLowerCase();
    var q = String(f.query == null ? "" : f.query).trim().toLowerCase();
    var now = toFiniteNum(nowMs);
    if (now <= 0 && (range === "7d" || range === "30d"))
      now = Date.now();
    var cutoff = 0;
    if (range === "7d")
      cutoff = now - 7 * 86400000;
    else if (range === "30d")
      cutoff = now - 30 * 86400000;
    var monthMatch = /^month:(\d{4}-\d{2})$/.exec(range);
    var monthKey = monthMatch ? monthMatch[1] : "";
    var codes = null;
    if (proto && proto !== "all")
      codes = CSV_PROTO_CODES[proto] || [];
    var out = [];
    for (var i = 0;i < arr.length; i++) {
      var it = arr[i];
      if (!it)
        continue;
      var ts = toFiniteNum(it.tsMs) || parseNameTs(it.name);
      if (cutoff > 0 && (ts <= 0 || ts < cutoff))
        continue;
      if (monthKey) {
        var dk = sessionDateKey(it);
        if (dk.slice(0, 7) !== monthKey)
          continue;
      }
      if (codes) {
        if (!it.hasMeta)
          continue;
        var pc = Math.floor(toFiniteNum(it.protoCode));
        if (codes.indexOf(pc) < 0)
          continue;
      }
      if (q) {
        var hay = [
          String(it.name == null ? "" : it.name),
          sessionDateKey(it),
          String(it.protoLabel == null ? "" : it.protoLabel),
          String(it.userNote == null ? "" : it.userNote)
        ].join(`
`).toLowerCase();
        if (hay.indexOf(q) < 0)
          continue;
      }
      out.push(it);
    }
    return out;
  }
  function csvSessionSummary(item) {
    var it = item || {};
    var rows = Math.max(0, Math.floor(toFiniteNum(it.rows)));
    if (it.hasMeta && rows > 0) {
      var bits = [];
      bits.push(Math.round(toFiniteNum(it.startSoc)) + "% → " + Math.round(toFiniteNum(it.endSoc)) + "%");
      bits.push("峰值 " + toFiniteNum(it.peakW).toFixed(1) + "W");
      bits.push(toFiniteNum(it.peakTempC).toFixed(1) + "°C");
      var pl = String(it.protoLabel == null ? "" : it.protoLabel).trim();
      if (pl)
        bits.push(pl);
      return bits.join(" · ");
    }
    return rows + " 条采样";
  }
  function csvFilterCountText(matched, total) {
    var m = Math.max(0, Math.floor(toFiniteNum(matched)));
    var t = Math.max(0, Math.floor(toFiniteNum(total)));
    return "匹配 " + m + " / 共 " + t + " 份";
  }

  // webroot-src/js/strategy.js
  var PROTO_PRESET_LABELS = {
    auto: "自动",
    ufcs: "仅 UFCS",
    pps: "仅 PPS",
    svooc: "仅 SuperVOOC"
  };
  var APP_CHARGE_PROFILE_LABELS = {
    off: "未生效",
    default: "原样",
    gentle: "温和控温",
    cap: "亮屏限流",
    bypass: "优先旁路",
    bypass_low_soc: "优先旁路 · 电量不足",
    bypass_unavail: "优先旁路 · 不可用"
  };
  var LZ4KDS_BLOCK_REASON_TEXT = {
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
  function protoPresetLabel(v) {
    var k = String(v == null ? "" : v).trim();
    return PROTO_PRESET_LABELS[k] || PROTO_PRESET_LABELS.auto;
  }
  function appChargeProfileLabel(v) {
    var k = String(v == null ? "" : v).trim();
    return APP_CHARGE_PROFILE_LABELS[k] || (k || "—");
  }
  function isValidConfPair(pair) {
    return /^[A-Z][A-Z0-9_]*=(?:[A-Za-z0-9_-]+|(?:[01]\d|2[0-3]):[0-5]\d)$/.test(String(pair == null ? "" : pair));
  }
  function cellSeriesLabel(d) {
    var n = Number(d && d.CELL_SERIES);
    return n === 1 ? "1S" : n === 2 ? "2S" : "";
  }
  function resolveShutdownView(d) {
    d = d || {};
    var effNum = Number(d.EFF_SHUTDOWN_VOLTAGE);
    var effMv = d.EFF_SHUTDOWN_VOLTAGE !== undefined && d.EFF_SHUTDOWN_VOLTAGE !== "" && isFinite(effNum) && effNum > 0 ? Math.round(effNum) : 0;
    var real = d.EFF_SHUTDOWN_VOLTAGE_SRC === "votable" && effMv > 0;
    var cfgNum = Number(d.CFG_GAUGE_SHUTDOWN_VOLTAGE);
    var cfgMv = d.CFG_GAUGE_SHUTDOWN_VOLTAGE !== undefined && d.CFG_GAUGE_SHUTDOWN_VOLTAGE !== "" && isFinite(cfgNum) && cfgNum > 0 ? Math.round(cfgNum) : 2800;
    var mv = real ? effMv : effMv > 0 ? effMv : cfgMv;
    var on = d.CFG_SHUTDOWN_ENABLE === "1";
    return {
      mv,
      real,
      on,
      cfgMv,
      mismatch: on && real && Math.abs(effMv - cfgMv) > 1
    };
  }
  function volumePendingState(cfg, active, managed) {
    var c = Number(cfg);
    var a = Number(active);
    if (!isFinite(c) || c < 0 || !isFinite(a) || a <= 0)
      return false;
    if (c === 0)
      return a !== 15;
    return c > 0 && !(a === c && managed === true);
  }
  function parseCsvSessionLines(lines) {
    var arr = Array.isArray(lines) ? lines : String(lines == null ? "" : lines).split(/\r?\n/);
    var list = [];
    for (var i = 0;i < arr.length; i++) {
      var line = String(arr[i] || "");
      if (line.indexOf("CSV=") !== 0)
        continue;
      var seg = line.slice(4).split("|");
      var nm = String(seg[0] || "").trim();
      if (!nm)
        continue;
      list.push({
        name: nm,
        rows: Number(seg[1]) || 0,
        tsMs: parseCsvTimestampMs(nm),
        estCapMah: seg.length > 2 ? Number(seg[2]) || 0 : 0,
        peakTempC: seg.length > 3 ? Number(seg[3]) || 0 : 0,
        peakVbatV: seg.length > 4 ? Number(seg[4]) || 0 : 0
      });
    }
    return mergeCsvMetaLines(list, arr);
  }
  function chargeOffTileStates(d) {
    if (!d || d.CFG_CHARGE_ENABLE !== "0")
      return null;
    return [
      { id: "ovPps55w", tone: "offline", mainText: "控充已停用", subText: "充电总开关已关闭 · 未接管" },
      { id: "ovLimitNight", tone: "offline", mainText: "已停用", subText: "充电总开关已关闭 · 停充/夜间未接管" },
      { id: "ovAppProto", tone: "offline", mainText: "已停用", subText: "充电总开关已关闭 · 联动未接管" },
      { id: "ovThermalBright", tone: "offline", mainText: "已停用", subText: "充电总开关已关闭 · 温控/亮屏未接管" }
    ];
  }
  function parseHmStrict(s) {
    var m = /^([01]\d|2[0-3]):([0-5]\d)$/.exec(String(s == null ? "" : s).trim());
    if (!m)
      return null;
    return Number(m[1]) * 60 + Number(m[2]);
  }
  function normalizeHmInput(raw) {
    var s = String(raw == null ? "" : raw).trim();
    if (!s)
      return "";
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
  function validateNightWindow(start, end) {
    var a = parseHmStrict(start);
    if (a === null)
      return { ok: false, error: "开始时间格式应为 HH:MM（如 23:00 或 2300）" };
    var b = parseHmStrict(end);
    if (b === null)
      return { ok: false, error: "结束时间格式应为 HH:MM（如 07:00 或 0700）" };
    if (a === b)
      return { ok: false, error: "开始时间与结束时间不能相同" };
    return { ok: true, error: "" };
  }
  function formatMiB(bytes) {
    var n = Number(bytes);
    if (!isFinite(n) || n <= 0)
      return "—";
    return (n / 1048576).toFixed(1) + " MiB";
  }
  function formatZramRatio(orig, compr) {
    var o = Number(orig);
    var c = Number(compr);
    if (!isFinite(o) || !isFinite(c) || o <= 0 || c <= 0)
      return "—";
    return (o / c).toFixed(2) + "x";
  }
  function zramSelftestItemState(v) {
    var s = String(v == null ? "" : v).trim();
    if (s === "" || s === "-1")
      return "unrun";
    if (s === "0")
      return "ok";
    return "bad";
  }
  function zramSelftestState(codec, io) {
    var cs = zramSelftestItemState(codec);
    var is = zramSelftestItemState(io);
    if (cs === "bad" || is === "bad")
      return "bad";
    if (cs === "ok" && is === "ok")
      return "ok";
    return "unrun";
  }
  function summarizeSetConfOutcome(kv, stateStatus, opts) {
    kv = kv || {};
    var st = stateStatus || {};
    opts = opts || {};
    var fmtSize = typeof opts.formatSize === "function" ? opts.formatSize : function(mb) {
      var n = Number(mb);
      if (!isFinite(n) || n <= 0)
        return "—";
      if (n % 1024 === 0)
        return n / 1024 + " GB";
      return Math.round(n) + " MB";
    };
    var partialFails = [];
    var lzAction = String(kv.ZRAM_LZ4KDS_ACTION || "");
    var lzMsg = "";
    if (lzAction === "enabled")
      lzMsg = "已自动启用内置 LZ4KDS 内核侧载，重启后生效";
    else if (lzAction === "updated")
      lzMsg = "已同步内置 LZ4KDS 侧载参数，重启后生效";
    else if (lzAction === "disabled")
      lzMsg = "已自动清理内置 LZ4KDS 侧载，重启后还原原厂";
    else if (lzAction === "blocked") {
      var lzReason = lz4kdsBlockReasonText(kv.ZRAM_LZ4KDS_BLOCK_REASON || "") || "条件不满足";
      lzMsg = "内置 LZ4KDS 门禁未通过（" + lzReason + "）";
      if (kv.ZRAM_LZ4KDS_ALGO_REVERTED)
        lzMsg += "，已保持原算法 " + kv.ZRAM_LZ4KDS_ALGO_REVERTED;
      partialFails.push(lzMsg);
    }
    var resolveRc7Msg = function() {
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
      var builtinOwned = kv.ZRAM_LZ4KDS_BUILTIN_OWNED === "1" || st.ZRAM_LZ4KDS_BUILTIN_OWNED === "1" || st.ZRAM_LZ4KDS_BUILTIN_ENABLED === "1" && !String(st.ZRAM_LZ4KDS_EXT_ID || "").trim() && st.ZRAM_LZ4KDS_CONFLICT !== "1";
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
          if (kv.ZRAM_FALLBACK === "1")
            zramMsg += "（配置算法不可用，已自动回退）";
        }
      } else {
        zramMsg = opts.successMsg ? "ZRAM 配置已保存，但立即重建失败（rc=" + (zramRc || "?") + "），重启后将重试" : "ZRAM 配置已保存，但立即应用失败（rc=" + (zramRc || "?") + "），重启后将重试";
        partialFails.push(zramMsg);
      }
    }
    var subsysFails = [];
    if (kv.TOUCH_APPLY_OK === "0")
      subsysFails.push("触控采样率立即应用/恢复失败");
    if (kv.VOLUME_SYNC_OK === "0")
      subsysFails.push("媒体音量 system.prop 同步失败");
    if (kv.LOW_BATT_SYNC_OK === "0")
      subsysFails.push("防超级省电策略同步失败");
    if (kv.CHARGE_CLEANUP_OK === "0")
      subsysFails.push("停用充电接管后的节点释放未完全确认");
    for (var si = 0;si < subsysFails.length; si++)
      partialFails.push(subsysFails[si]);
    var msg = "";
    if (opts.successMsg) {
      var parts = [opts.successMsg];
      if (kv.VOLUME_REBOOT_REQUIRED === "1")
        parts.push("音量阶数需重启生效");
      if (lzMsg)
        parts.push(lzMsg);
      if (zramMsg)
        parts.push(zramMsg);
      for (var fi = 0;fi < subsysFails.length; fi++)
        parts.push(subsysFails[fi]);
      if (kv.ZRAM_LZ4KDS_REBOOT_REQUIRED === "1" && parts.join("；").indexOf("重启") < 0) {
        parts.push("内置 LZ4KDS 侧载将在重启后生效");
      }
      msg = parts.join("；");
    } else if (kv.VOLUME_REBOOT_REQUIRED === "1" || kv.ZRAM_CHANGED === "1" || zramRc === "7" || lzMsg || subsysFails.length) {
      var msgs = [];
      if (kv.VOLUME_REBOOT_REQUIRED === "1")
        msgs.push("媒体音量档位已保存，重启后生效");
      if (lzMsg)
        msgs.push(lzMsg);
      if (zramMsg)
        msgs.push(zramMsg);
      if (subsysFails.length) {
        if (!msgs.length)
          msgs.push("配置已保存，但部分子系统未立即生效：" + subsysFails.join("、"));
        else
          msgs.push(subsysFails.join("、"));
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
      partialFails
    };
  }
  function summarizeWriteOutcome(kv, stateStatus, opts) {
    kv = kv || {};
    opts = opts || {};
    var base = summarizeSetConfOutcome(kv, stateStatus, opts);
    var stage = String(kv.APPLY_STAGE || "").trim();
    var needReboot = kv.NEED_REBOOT === "1" || kv.VOLUME_REBOOT_REQUIRED === "1" || kv.ZRAM_LZ4KDS_REBOOT_REQUIRED === "1";
    var needReplug = kv.NEED_REPLUG === "1" || kv.REPLUG_REQUIRED === "1";
    var rolledBack = String(kv.ROLLED_BACK || "").trim();
    if (!stage) {
      return {
        stage: base.hasPartialFail ? "saved_apply_failed" : needReboot ? "saved_pending_reboot" : needReplug ? "saved_pending_replug" : "saved_and_applied",
        message: base.message,
        hasPartialFail: base.hasPartialFail,
        partialFails: base.partialFails,
        needReboot,
        needReplug,
        rolledBack: rolledBack || "0"
      };
    }
    if (stage === "write_failed") {
      var wfMsg = "保存失败，修改仍保留" + (kv.DETAIL ? "（" + kv.DETAIL + "）" : "");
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
        needReboot,
        needReplug,
        rolledBack: rolledBack || "0"
      };
    }
    var msg = base.message;
    if (stage === "saved_pending_reboot" && msg.indexOf("重启") < 0) {
      msg += "；部分变更需重启后生效";
    } else if (stage === "saved_pending_replug" && msg.indexOf("拔插") < 0) {
      msg += "；请物理重新拔插充电线生效";
    }
    var finalStage = stage === "saved_and_applied" && needReboot ? "saved_pending_reboot" : stage;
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
  function computeEffectiveFontScale(mode, hostScale) {
    var m = String(mode == null ? "system" : mode).trim();
    if (m === "100")
      return 1;
    if (m === "115")
      return 1.15;
    if (m === "130")
      return 1.3;
    var hs = Number(hostScale);
    if (!isFinite(hs) || hs <= 0)
      hs = 1;
    var clamped = Math.min(1.35, Math.max(0.85, hs));
    return Math.round(clamped * 100) / 100;
  }
  function nightHoldSocError(value, hyst) {
    var v = Number(value);
    if (!isFinite(v) || Math.floor(v) !== v) {
      return "夜间暂缓停充上限 NIGHT_HOLD_SOC 仅允许 0（关闭）或 70–95 的整数";
    }
    if (v === 0)
      return "";
    if (v < 70 || v > 95) {
      return "夜间暂缓停充上限 NIGHT_HOLD_SOC 仅允许 0（关闭）或 70–95%";
    }
    var h = Number(hyst);
    if (!isFinite(h) || h < 0)
      h = 3;
    if (v - h < 60) {
      return "夜间暂缓停充上限需满足 NIGHT_HOLD_SOC - CHARGE_LIMIT_HYST ≥ 60（当前回差 " + Math.round(h) + "%，上限至少 " + Math.ceil(h + 60) + "%）";
    }
    return "";
  }
  function effectiveChargeLimitInfo(d) {
    d = d || {};
    var src = String(d.EFF_CHARGE_LIMIT_SOURCE || "").trim();
    var nightHold = d.NIGHT_HOLD_ACTIVE === "1" || src === "night_hold";
    var effRaw = Number(d.EFF_CHARGE_LIMIT_SOC);
    var soc = 0;
    if (isFinite(effRaw) && effRaw > 0)
      soc = Math.round(effRaw);
    if (soc <= 0 && nightHold) {
      var nh = Number(d.CFG_NIGHT_HOLD_SOC);
      if (isFinite(nh) && nh >= 70 && nh <= 95)
        soc = Math.round(nh);
    }
    if (soc <= 0) {
      var cfgLim = Number(d.CFG_CHARGE_LIMIT_SOC);
      if (isFinite(cfgLim) && cfgLim > 0)
        soc = Math.round(cfgLim);
    }
    return {
      nightHold,
      soc,
      source: src || (nightHold ? "night_hold" : soc > 0 ? "charge_limit" : "none")
    };
  }
  function nightHoldEndHm(d) {
    d = d || {};
    var end = String(d.CFG_NIGHT_END_HM || "07:00").trim();
    return end || "07:00";
  }
  function nightHoldLimitText(d) {
    d = d || {};
    var info = effectiveChargeLimitInfo(d);
    var soc = info.soc > 0 ? info.soc : Number(d.CFG_NIGHT_HOLD_SOC) >= 70 ? Math.round(Number(d.CFG_NIGHT_HOLD_SOC)) : 80;
    return "夜间暂缓停充：已达 " + soc + "% 保护线（至 " + nightHoldEndHm(d) + " 自动放开充满 · 非故障）";
  }
  function chargeLimitGuardText(d) {
    d = d || {};
    var info = effectiveChargeLimitInfo(d);
    var soc = info.soc > 0 ? info.soc : 85;
    return "已达您设定的 " + soc + "% 停充保护线（非故障）";
  }
  function shellInjectNodeText(d) {
    d = d || {};
    if (d.SHELL_INJECT_NODE_OK !== "1")
      return "节点不可用";
    var tz = Math.round(Number(d.SHELL_INJECT_TZ_COUNT));
    if (isFinite(tz) && tz > 0)
      return "可用（" + tz + " 路温区）";
    return "节点可用";
  }
  function resolveHeroPrimaryReason(d) {
    d = d || {};
    var phaseCheck = String(d.CTL_PHASE || "").trim();
    var mmiHeldOnline = (phaseCheck === "charge_limit" || phaseCheck === "app_bypass" || d.CHARGE_LIMIT_ACTIVE === "1" || d.NIGHT_HOLD_ACTIVE === "1") && phaseCheck !== "stopped" && phaseCheck !== "waiting_plug";
    var online = d.WIRED_ONLINE === "1" || mmiHeldOnline;
    var code = String(d.LIMIT_CODE || "").trim();
    var text = String(d.LIMIT_TEXT || "").trim();
    var lvl = d.LIMIT_LEVEL === "danger" ? "danger" : d.LIMIT_LEVEL === "warn" ? "warn" : d.LIMIT_LEVEL === "ok" ? "ok" : "info";
    var voter = String(d.LIMIT_VOTER || "").trim();
    var valMa = Number(d.LIMIT_VAL_MA) || 0;
    var voterText = voter ? voter + (valMa > 0 ? " · " + Math.round(valMa) + "mA" : "") : "";
    var effLim = effectiveChargeLimitInfo(d);
    var modeRaw = String(d.CHARGE_LIMIT_ACT_MODE || "off");
    var phaseRaw = String(d.CTL_PHASE || "").trim();
    var nightHoldHit = effLim.nightHold || d.NIGHT_HOLD_ACTIVE === "1";
    var nightHoldContext = nightHoldHit && (code === "night_hold" || code === "charge_limit" || phaseRaw === "charge_limit" || modeRaw === "plc_passthrough" || modeRaw === "suspend_mmi" || !code);
    var reasons = buildReasonItems(d);
    var isProtCode = code === "failsafe" || code === "failsafe_breaker" || code === "high_temp" || code === "low_temp" || code === "plc_bypass" || code === "charge_limit" || code === "night_hold" || code === "app_bypass" || lvl === "danger";
    if (online && code && code !== "unplugged" && isProtCode) {
      var protText = text || "当前处于安全保护或停充状态";
      var protTarget = code;
      if (nightHoldContext) {
        protText = nightHoldLimitText(d);
        protTarget = "night_hold";
        if (code === "charge_limit" && modeRaw === "plc_passthrough")
          protText += " · PLC 旁路供电";
      } else if (code === "charge_limit") {
        protText = chargeLimitGuardText(d) + " · 跌至恢复阈值自动续充，或可在充电页点「本次临时充满 100%」";
        protTarget = "charge_limit";
      }
      return {
        visible: true,
        level: lvl,
        tag: lvl === "danger" ? "保护" : "策略",
        text: protText,
        voterText,
        targetKey: protTarget,
        extraCount: Math.max(0, reasons.length - 1),
        showVotersBtn: true
      };
    }
    if (reasons.length > 0) {
      var top = reasons[0];
      var topLvl = top.tone === "warn" ? "warn" : top.tone === "ok" ? "ok" : "info";
      var topTarget = top.key;
      var mergedText = top.key === "pd_boost" && online && text && (code === "pd_boost" || code === "pd_boost_active" || code === "pd_boost_cap") ? text : top.label + (top.detail ? " · " + top.detail : "");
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
    if (online && code && code !== "unplugged") {
      var regText = text || "—";
      var regTarget = code;
      if (code === "charge_limit") {
        regText = nightHoldContext ? nightHoldLimitText(d) : chargeLimitGuardText(d) + " · 跌至恢复阈值自动续充，或可在充电页点「本次临时充满 100%」";
        regTarget = nightHoldContext ? "night_hold" : "charge_limit";
      }
      return {
        visible: true,
        level: lvl,
        tag: "限流",
        text: regText,
        voterText,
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
  function formatNightWindowSummary(d) {
    d = d || {};
    var on = d.CFG_NIGHT_MODE_ENABLE === "1";
    var active = d.NIGHT_MODE_ACTIVE === "1";
    var start = String(d.CFG_NIGHT_START_HM || "23:00").trim() || "23:00";
    var end = String(d.CFG_NIGHT_END_HM || "07:00").trim() || "07:00";
    var sMin = parseHmStrict(start);
    var eMin = parseHmStrict(end);
    var crossDay = sMin !== null && eMin !== null && eMin < sMin;
    var endLabel = (crossDay ? "次日 " : "") + end;
    var windowText = start + " 至 " + endLabel;
    if (!on) {
      return {
        state: "off",
        tone: "offline",
        pillText: "已关闭",
        windowText,
        hint: "已关闭 · 开启后仅在 " + windowText + " 期间收紧温控与电流，时段外自动恢复常规策略；时间支持直接输 4 位数字（如 0300）自动补冒号。"
      };
    }
    var holdRaw = Number(d.CFG_NIGHT_HOLD_SOC);
    var holdSoc = isFinite(holdRaw) && holdRaw >= 70 && holdRaw <= 95 ? Math.round(holdRaw) : 0;
    var holdTail = holdSoc > 0 ? "夜间停充 " + holdSoc + "%（" + end + " 放开充满）。" : "";
    if (active) {
      var th = (Number(d.NIGHT_EFF_THERMAL_TARGET) || Number(d.CFG_NIGHT_THERMAL_TARGET) || 380) / 10;
      var cap = Number(d.NIGHT_EFF_CAP_MAX);
      if (!isFinite(cap))
        cap = Number(d.CFG_NIGHT_CAP_MAX) || 0;
      var capTxt = cap > 0 ? "限流 " + Math.round(cap) + " mA" : "不额外限流";
      return {
        state: "active",
        tone: "ok",
        pillText: "执行中",
        windowText,
        hint: "执行中（至 " + endLabel + " 结束）：温控目标 " + th.toFixed(1) + "°C，" + capTxt + "。" + holdTail
      };
    }
    return {
      state: "scheduled",
      tone: "info",
      pillText: "已启用 · 未到时",
      windowText,
      hint: "已启用，尚未到时 · 下次 " + start + " 开始（" + windowText + "），时段外保持常规策略。" + holdTail
    };
  }
  function lz4kdsBlockReasonText(code) {
    var raw = String(code == null ? "" : code).trim();
    if (!raw)
      return "";
    if (raw.indexOf("external_conflict:") === 0) {
      return "外部独立模块 " + raw.slice("external_conflict:".length) + " 正在接管 ZRAM";
    }
    return LZ4KDS_BLOCK_REASON_TEXT[raw] || raw;
  }
  function zramLz4kdsState(d) {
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
  function pps55wViewState(d) {
    d = d || {};
    var dtbo5a = d.DTBO_PPS_5A === "1";
    var unlockable = d.POLICY_PPS_55W_UNLOCKABLE === "1";
    var koFallback = d.KO_FALLBACK === "1";
    var canActivate = dtbo5a || unlockable && !koFallback;
    var pps5aOn = d.CFG_PPS_5A_ENABLE !== "0";
    var koOn = d.CFG_PPS_55W_KO_ENABLE === "1";
    var enabled = pps5aOn && (dtbo5a || koOn);
    if (d.CFG_CHARGE_ENABLE === "0") {
      return {
        key: "master_off",
        tone: "offline",
        canActivate,
        enabled,
        label: "控充已停用",
        sub: "充电总开关已关闭 · 未接管"
      };
    }
    var notOffline = d.WIRED_ONLINE !== "0";
    var ppsEff = Number(d.PPS_CAP_EFF);
    var ppsCap5a = d.CHARGE_TYPE === "8" && isFinite(ppsEff) && ppsEff >= 4000;
    var koAct = d.PPS_55W_KO_ACTIVE === "1";
    var dynRaw = d.DYN_CAP;
    var dynNum = dynRaw !== undefined && dynRaw !== "" ? Number(dynRaw) : NaN;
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
      if (koAct || ppsCap5a && hasDyn && dynNum >= 4000) {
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
  function pdWiredBoostViewState(d) {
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
        enabled,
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
  function buildReasonItems(d) {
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
    if (!isFinite(limitSoc) || limitSoc <= 0)
      limitSoc = 85;
    var phaseNow = String(d.CTL_PHASE || "").trim();
    var nightHoldShow = d.NIGHT_HOLD_ACTIVE === "1" || String(d.EFF_CHARGE_LIMIT_SOURCE || "").trim() === "night_hold" && (phaseNow === "charge_limit" || mode === "plc_passthrough" || mode === "suspend_mmi");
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
      if (!isFinite(th) || th <= 0)
        th = 380;
      var cap = Number(d.NIGHT_EFF_CAP_MAX);
      if (!isFinite(cap) || cap < 0)
        cap = 0;
      var nhCfg = Number(d.CFG_NIGHT_HOLD_SOC);
      var nhTxt = isFinite(nhCfg) && nhCfg >= 70 && nhCfg <= 95 ? " · 夜间停充 " + Math.round(nhCfg) + "%（" + nightHoldEndHm(d) + " 放开充满）" : "";
      out.push({
        key: "night",
        tone: "info",
        label: "夜间慢充",
        detail: "温控目标 " + (th / 10).toFixed(1) + "°C · " + (cap > 0 ? "限流 " + Math.round(cap) + " mA" : "不限流") + nhTxt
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
  function rectsIntersect(a, b, pad) {
    if (!a || !b)
      return false;
    var p = Number(pad) || 0;
    return a.left - p < b.right && a.right + p > b.left && a.top - p < b.bottom && a.bottom + p > b.top;
  }
  function formatTrueHealthSummary(d) {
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
    var dispFccRaw = d.HEALTH_FCC !== undefined && d.HEALTH_FCC !== "" ? d.HEALTH_FCC : d.BATT_FCC;
    var dispFccNum = Number(dispFccRaw);
    var actualDeltaNum = NaN;
    if (d.BATT_FCC_ACTUAL_DELTA !== undefined && d.BATT_FCC_ACTUAL_DELTA !== "" && isFinite(Number(d.BATT_FCC_ACTUAL_DELTA))) {
      actualDeltaNum = Math.round(Number(d.BATT_FCC_ACTUAL_DELTA));
    } else if (dispFccRaw !== undefined && dispFccRaw !== "" && isFinite(dispFccNum) && dispFccNum > 0 && isFinite(rawFccNum) && rawFccNum > 0) {
      actualDeltaNum = Math.round(dispFccNum) - Math.round(rawFccNum);
    } else if (isFinite(fccOff) && fccOff !== 0 && isFinite(rawSohNum) && rawSohNum > 0) {
      actualDeltaNum = Math.trunc(fccOff * Math.floor(rawSohNum) / 100);
    }
    var rawFccMin = d.BATT_RAW_FCC_MIN !== undefined && d.BATT_RAW_FCC_MIN !== "" ? Number(d.BATT_RAW_FCC_MIN) : NaN;
    var rawFccMax = d.BATT_RAW_FCC_MAX !== undefined && d.BATT_RAW_FCC_MAX !== "" ? Number(d.BATT_RAW_FCC_MAX) : NaN;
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
          var lb = isFinite(rawFccMin) && rawFccMin > 0 ? Math.round(rawFccMin) : Math.round(rawFccNum);
          fccHead = "≥ " + lb + " mAh";
          fccNotes.push("表显封顶下界");
        }
      } else {
        fccHead = Math.round(rawFccNum) + " mAh";
      }
      if (isFinite(designCap) && designCap > 0) {
        if (hasCappedRange) {
          var pctLo = (rawFccMin / designCap * 100).toFixed(1);
          var pctHi = (rawFccMax / designCap * 100).toFixed(1);
          fccNotes.push("占设计 " + (pctLo === pctHi ? pctLo + "%" : pctLo + "–" + pctHi + "%"));
        } else {
          fccNotes.push("占设计 " + (rawFccNum / designCap * 100).toFixed(1) + "%");
        }
      }
      if (hasCappedRange) {
        var dMin = d.BATT_FCC_DELTA_MIN !== undefined && d.BATT_FCC_DELTA_MIN !== "" && isFinite(Number(d.BATT_FCC_DELTA_MIN)) ? Math.round(Number(d.BATT_FCC_DELTA_MIN)) : NaN;
        var dMax = d.BATT_FCC_DELTA_MAX !== undefined && d.BATT_FCC_DELTA_MAX !== "" && isFinite(Number(d.BATT_FCC_DELTA_MAX)) ? Math.round(Number(d.BATT_FCC_DELTA_MAX)) : NaN;
        if ((!isFinite(dMin) || !isFinite(dMax)) && dispFccRaw !== undefined && dispFccRaw !== "" && isFinite(dispFccNum) && dispFccNum > 0) {
          var da = Math.round(dispFccNum) - Math.round(rawFccMax);
          var db = Math.round(dispFccNum) - Math.round(rawFccMin);
          dMin = Math.min(da, db);
          dMax = Math.max(da, db);
        }
        if (isFinite(dMin) && isFinite(dMax) && (dMin !== 0 || dMax !== 0)) {
          if (dMin > dMax) {
            var tmpD = dMin;
            dMin = dMax;
            dMax = tmpD;
          }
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
      rawFccText = fccNotes.length ? fccHead + "（" + fccNotes.join(" · ") + "）" : fccHead;
    }
    var qmaxNum = Number(d.BATT_QMAX_MAH);
    var qmaxText = d.BATT_QMAX_MAH !== undefined && d.BATT_QMAX_MAH !== "" && isFinite(qmaxNum) && qmaxNum > 0 ? Math.round(qmaxNum) + " mAh" : "—";
    var c1 = Number(d.CELL1_MV);
    var c2 = Number(d.CELL2_MV);
    var cdiff = Number(d.CELL_DIFF_MV);
    var cellsText = "—";
    if (Number(d.CELL_SERIES) === 1 && d.CELL1_MV !== undefined && d.CELL1_MV !== "" && isFinite(c1) && c1 > 0) {
      cellsText = Math.round(c1) + " mV（单电芯）";
    } else if (d.CELL1_MV !== undefined && d.CELL1_MV !== "" && d.CELL2_MV !== undefined && d.CELL2_MV !== "" && isFinite(c1) && isFinite(c2) && c1 > 0 && c2 > 0) {
      var diffVal = d.CELL_DIFF_MV !== undefined && d.CELL_DIFF_MV !== "" && isFinite(cdiff) && cdiff >= 0 ? Math.round(cdiff) : Math.abs(Math.round(c1 - c2));
      cellsText = Math.round(c1) + " / " + Math.round(c2) + " mV（压差 " + diffVal + " mV）";
    }
    var fvDecRaw = d.BATT_FV_DEC_MV;
    var fvDecNum = Number(fvDecRaw);
    var fvDecText = "—";
    if (fvDecRaw !== undefined && fvDecRaw !== "" && isFinite(fvDecNum) && fvDecNum >= 0) {
      fvDecText = Math.round(fvDecNum) === 0 ? "0 mV（尚未触发循环扣压）" : "-" + Math.round(fvDecNum) + " mV（原厂循环老化扣压）";
    }
    var estFcc = Number(d.CSV_EST_FCC_MAH);
    var estSamples = Math.round(Number(d.CSV_EST_SAMPLES));
    var avgIr = Number(d.CSV_AVG_IR_MOHM);
    var csvTrendText = "—";
    var trendBits = [];
    if (d.CSV_EST_FCC_MAH !== undefined && d.CSV_EST_FCC_MAH !== "" && isFinite(estFcc) && estFcc > 0) {
      trendBits.push(Math.round(estFcc) + " mAh" + (isFinite(estSamples) && estSamples > 0 ? "（近 " + estSamples + " 次）" : ""));
    }
    if (d.CSV_AVG_IR_MOHM !== undefined && d.CSV_AVG_IR_MOHM !== "" && isFinite(avgIr) && avgIr > 0) {
      trendBits.push("阻抗 " + avgIr.toFixed(1) + " mΩ");
    }
    if (trendBits.length)
      csvTrendText = trendBits.join(" · ");
    var designCapText = d.BATT_DESIGN_CAP !== undefined && d.BATT_DESIGN_CAP !== "" && isFinite(designCap) && designCap > 0 ? Math.round(designCap) + " mAh" : "—";
    var termVbat = Number(d.BATT_TERM_VBAT_UV);
    var termVbatMv = isFinite(termVbat) && termVbat > 0 ? Math.round(termVbat / 1000) : 0;
    var termVbatLabel = termVbatMv > 0 ? "（" + termVbatMv + " mV）" : "";
    var belowMinFlag = d.BATT_TERM_BELOW_MIN;
    var vbatSrc = String(d.BATT_TERM_VBAT_SRC || "").trim();
    var isEstimatedSrc = vbatSrc === "default_3100" || vbatSrc === "config";
    var estMv = termVbatMv > 0 ? termVbatMv : 3100;
    var explainText = coeffOk ? isEstimatedSrc ? zeroOffset ? "按" + (vbatSrc === "config" ? "配置" : "默认") + " " + estMv + " mV 截止电压估算（未读到实时选票），当前档位无补偿偏移，系统表显即原始值（纯只读）。" : "按" + (vbatSrc === "config" ? "配置" : "默认") + " " + estMv + " mV 截止电压估算硅碳补偿档位（未读到实时选票 · 纯只读）。" : zeroOffset ? belowMinFlag === "1" ? "当前截止电压" + termVbatLabel + "低于设备树补偿起算档，内核未叠加偏移，系统表显即原始值（纯只读）。" : belowMinFlag === "0" ? "当前截止电压" + termVbatLabel + "已命中设备树档位，但该档补偿系数为 0，系统表显即原始值（纯只读）。" : "当前截止电压" + termVbatLabel + "无补偿偏移（低于设备树补偿起算档或该档系数为 0），系统表显即原始值（纯只读）。" : "已匹配设备树硅碳补偿档位（" + (termVbatMv > 0 ? termVbatMv + " mV 档 · " : "") + "纯只读反推，不写入任何电池参数）。" : "欧加冰川硅碳电池表显健康度通常含正向补偿；升级或读取设备树补偿表后将自动反推未补偿原始值（纯只读）。";
    return {
      coeffOk,
      capped,
      designCapText,
      rawSohText,
      rawFccText,
      qmaxText,
      cellsText,
      fvDecText,
      csvTrendText,
      explainText
    };
  }
  var VOTABLE_ALLOWLIST = [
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
  var VOTABLE_QUICK_NODES = [
    "UFCS_CURR",
    "PPS_CURR",
    "VOOC_CURR",
    "WIRED_FCC",
    "WIRED_ICL",
    "FV_MAX",
    "CHG_DISABLE"
  ];
  var OPLUS_VOTER_DICT = {
    DEBUG_FORCE_CLIENT: "强制覆盖（梦华萤律/调试强控）",
    BATT_TEMP_VOTER: "电池温控保护",
    SHELL_TEMP_VOTER: "机身壳温温控",
    THERMAL_VOTER: "系统温控策略",
    SWITCH_TEMP_RANGE: "温度区间切换禁快充",
    COOL_DOWN_VOTER: "系统温控降流档位（CoolDown）",
    LED_ON_VOTER: "亮屏充电限流",
    SCREEN_ON_VOTER: "亮屏充电限流",
    ADAPTER_IMAX_VOTER: "充电头最大输出电流上限",
    ADAPTER_POWER_VOTER: "适配器额定功率上限",
    CABLE_MAX_VOTER: "数据线规格/eMark 上限",
    EMARK_VOTER: "数据线 eMark 电流上限",
    IBUS_OVER_VOTER: "输入总线过流保护",
    IBAT_OVER_VOTER: "电芯过流保护",
    BAD_SUBBOARD_VOTER: "副板/尾插异常保护",
    SVOOC_CURR_OCP_VOTER: "SuperVOOC 过流保护",
    VERITY_VOTER: "系统完整性/校验保护",
    MAX_VOTER: "协议/路径最大电流上限",
    BASE_MAX_VOTER: "基础硬件最大电流上限",
    VBAT_OVER_VOTER: "电芯过压保护",
    TFG_VOTER: "电量计芯片高温保护（T_FG）",
    CHG_FULL_VOTER: "满充截止保护",
    BATT_FULL_VOTER: "满充截止保护",
    BATT_BAL_VOTER: "双电芯均衡保护",
    BATT_VOL_VOTER: "电芯电压阶梯限流",
    BATT_CURVE_VOTER: "原厂恒流充电阶梯曲线",
    STEP_CHG_VOTER: "原厂分阶梯充电曲线",
    USER_VOTER: "用户态/系统策略配置",
    CAMERA_VOTER: "相机运行中防发热限流",
    CALL_VOTER: "通话中防发热限流",
    GAME_VOTER: "游戏场景温控限流",
    PLC_VOTER: "系统旁路供电（PLC）",
    DEEP_COUNT_VOTER: "深度充放电循环寿命保护",
    AGING_VOTER: "电池循环老化保护",
    AGING_FFC_VOTER: "循环老化满充电压下调",
    FFC_VOTER: "快充末段恒压（FFC）",
    SPEC_VOTER: "硬件规格硬上限",
    DEF_VOTER: "内核默认兜底值",
    DEFAULT_VOTER: "内核默认兜底值",
    HW_MAX_VOTER: "硬件电路上限",
    COMM_VOTER: "充电通信管理模块",
    MMI_CHG_VOTER: "停充开关（mmi_charging_enable）",
    SUSPEND_VOTER: "充电挂起/停充保护",
    WIRED_ONLINE_VOTER: "有线电源接入状态",
    UFCS_VOTER: "UFCS 协议握手上限",
    PPS_VOTER: "PPS 协议握手上限",
    VOOC_VOTER: "SuperVOOC 协议管理",
    PD_VOTER: "PD 协议握手上限",
    CHG_PAUSE_VOTER: "系统智能暂停充电（如 80% 保护）",
    CHAEGE_DISABLE_VOTER: "内核充电禁用开关",
    CHARGE_DISABLE_VOTER: "内核充电禁用开关",
    EIS_VOTER: "电池内阻（EIS）检测限流",
    NON_STANDARD_VOTER: "非标充电器/线材限流",
    PROTECT_VOTER: "电池安全保护机制",
    WATCHDOG_VOTER: "看门狗异常保护"
  };
  function isVotableNodeName(name) {
    var k = String(name == null ? "" : name).trim();
    return VOTABLE_ALLOWLIST.indexOf(k) >= 0;
  }
  function voterClientLabel(client) {
    var raw = String(client == null ? "" : client).trim();
    if (!raw)
      return "未知来源";
    if (OPLUS_VOTER_DICT[raw])
      return OPLUS_VOTER_DICT[raw];
    var upper = raw.toUpperCase();
    if (OPLUS_VOTER_DICT[upper])
      return OPLUS_VOTER_DICT[upper];
    if (upper.indexOf("FORCE") >= 0)
      return "强制覆盖控制";
    if (upper.indexOf("TEMP") >= 0 || upper.indexOf("THERM") >= 0 || upper.indexOf("COOL") >= 0)
      return "温控策略限制";
    if (upper.indexOf("LED_ON") >= 0 || upper.indexOf("SCREEN") >= 0)
      return "亮屏状态限流";
    if (upper.indexOf("FULL") >= 0)
      return "满充保护限制";
    if (upper.indexOf("ADAPTER") >= 0 || upper.indexOf("CABLE") >= 0 || upper.indexOf("EMARK") >= 0)
      return "充电器/线材上限";
    if (upper.indexOf("BAL") >= 0)
      return "双电芯均衡限制";
    if (upper.indexOf("CURVE") >= 0 || upper.indexOf("STEP") >= 0)
      return "分阶梯电流曲线";
    if (upper.indexOf("PLC") >= 0 || upper.indexOf("BYPASS") >= 0)
      return "旁路供电策略";
    if (upper.indexOf("CAMERA") >= 0)
      return "相机场景限流";
    if (upper.indexOf("CALL") >= 0)
      return "通话场景限流";
    return "内核投票来源";
  }
  function voteTypeLabel(voteType) {
    var k = String(voteType == null ? "" : voteType).trim().toLowerCase();
    if (k === "min")
      return "取最小值 (Min)";
    if (k === "max")
      return "取最大值 (Max)";
    if (k === "bool" || k === "set_any")
      return "布尔或 (Bool)";
    return voteType ? String(voteType) : "未知仲裁";
  }
  function formatVoterValue(nodeName, val) {
    var raw = String(val == null ? "" : val).trim();
    if (!raw || raw === "NA")
      return "—";
    var n = String(nodeName == null ? "" : nodeName).trim().toUpperCase();
    if (n.indexOf("_DISABLE") >= 0 || n.indexOf("_NOT_ALLOW") >= 0 || n === "CHG_DISABLE") {
      if (raw === "1")
        return "1（禁用 / 拦截）";
      if (raw === "0")
        return "0（放行）";
    }
    if (n === "FV_MAX" || n.indexOf("_VOLTAGE") >= 0) {
      return /^-?\d+$/.test(raw) ? raw + " mV" : raw;
    }
    if (n.indexOf("_CURR") >= 0 || n.indexOf("_FCC") >= 0 || n.indexOf("_ICL") >= 0) {
      return /^-?\d+$/.test(raw) ? raw + " mA" : raw;
    }
    return raw;
  }
  function parseNodeVotersKv(kv) {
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
    for (var i = 1;i <= count; i++) {
      var client = String(kv["VOTER_" + i + "_CLIENT"] || "").trim();
      if (!client)
        continue;
      var val = String(kv["VOTER_" + i + "_VAL"] == null ? "" : kv["VOTER_" + i + "_VAL"]).trim();
      var en = kv["VOTER_" + i + "_EN"] !== "0";
      if (en)
        activeComputed++;
      voters.push({
        client,
        label: voterClientLabel(client),
        val,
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
        for (var m = 0;m < voters.length; m++) {
          if (!voters[m].enabled)
            continue;
          var vn = Number(voters[m].val);
          if (isBoolType) {
            if (effNum !== 0 && isFinite(vn) && vn !== 0)
              matchedByVal.push(voters[m]);
          } else if (isFinite(vn) && vn === effNum) {
            matchedByVal.push(voters[m]);
          }
        }
      }
      var tied = kv.EFFECTIVE_TIED === "1" || matchedByVal.length > 1;
      if (tied && matchedByVal.length > 0) {
        for (var t = 0;t < matchedByVal.length; t++) {
          matchedByVal[t].isWinner = true;
          winners.push(matchedByVal[t]);
        }
      } else if (effectiveClient) {
        for (var w = 0;w < voters.length; w++) {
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
    var activeCount = activeRaw !== undefined && activeRaw !== "" && isFinite(Number(activeRaw)) && Number(activeRaw) >= 0 ? Math.round(Number(activeRaw)) : activeComputed;
    voters.sort(function(a, b) {
      if (a.isWinner !== b.isWinner)
        return a.isWinner ? -1 : 1;
      if (a.enabled !== b.enabled)
        return a.enabled ? -1 : 1;
      var na = Number(a.val);
      var nb = Number(b.val);
      if (isFinite(na) && isFinite(nb) && na !== nb) {
        if (vt === "min")
          return na - nb;
        if (vt === "max" || vt === "bool" || vt === "set_any")
          return nb - na;
      }
      return a.client.localeCompare(b.client);
    });
    return {
      node,
      voteType,
      voteTypeText: voteTypeLabel(voteType),
      effectiveVal,
      effectiveValText: formatVoterValue(node, effectiveVal),
      effectiveClient,
      effectiveClientLabel: effectiveClient ? voterClientLabel(effectiveClient) : "",
      forceActive,
      forceVal,
      forceValText: formatVoterValue(node, forceVal),
      totalCount: voters.length,
      activeCount,
      isTied,
      winners,
      voters
    };
  }
  function formatVotersSnapshot(parsed) {
    if (!parsed || !parsed.node)
      return "";
    var winTxt = "";
    if (parsed.isTied && parsed.winners && parsed.winners.length > 1) {
      winTxt = " winners_tied=" + parsed.winners.map(function(w) {
        return w.client;
      }).join(",");
    } else if (parsed.effectiveClient) {
      winTxt = " winner=" + parsed.effectiveClient + " (" + parsed.effectiveClientLabel + ")";
    }
    var totalN = typeof parsed.totalCount === "number" ? parsed.totalCount : parsed.voters ? parsed.voters.length : 0;
    var activeN = typeof parsed.activeCount === "number" ? parsed.activeCount : totalN;
    var lines = [
      "[MHT Votable Snapshot] " + parsed.node + " (" + parsed.voteTypeText + ", total=" + totalN + ", active=" + activeN + ")",
      "effective=" + (parsed.effectiveVal || "NA") + winTxt,
      "force=" + (parsed.forceActive ? "1:" + parsed.forceVal : "0")
    ];
    if (!parsed.voters.length) {
      lines.push("voters=(none)");
    } else {
      for (var i = 0;i < parsed.voters.length; i++) {
        var v = parsed.voters[i];
        lines.push((v.isWinner ? "* " : "  ") + v.client + "=" + v.val + (v.enabled ? "" : " [disabled]") + " (" + v.label + ")");
      }
    }
    return lines.join(`
`);
  }
  function pad2Num(n) {
    return (n < 10 ? "0" : "") + String(n);
  }
  function formatClockHm(tsMs) {
    var d = tsMs ? new Date(tsMs) : new Date;
    if (isNaN(d.getTime()))
      return "--:--";
    return pad2Num(d.getHours()) + ":" + pad2Num(d.getMinutes());
  }
  function resolveOverviewScenario(d, ctx) {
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
    var mmiHeldOnline = (phase === "charge_limit" || phase === "app_bypass" || d.CHARGE_LIMIT_ACTIVE === "1" || d.NIGHT_HOLD_ACTIVE === "1") && phase !== "stopped" && phase !== "waiting_plug";
    var online = d.WIRED_ONLINE === "1" || mmiHeldOnline;
    var chargeOn = d.CFG_CHARGE_ENABLE !== "0";
    var rawIbat = Number(d.IBAT_MA);
    var packMw = Number(d.PACK_MW);
    if (!isFinite(rawIbat))
      rawIbat = 0;
    if (!isFinite(packMw) || packMw < 0)
      packMw = 0;
    var netDischarging = online && rawIbat > 0 && packMw >= 50;
    var isFailsafe = phase === "failsafe" || phase === "failsafe_latched" || d.FAILSAFE_LATCHED === "1";
    var isHt = phase === "high_temp" || d.HT_HOLD === "1";
    var isBypass = phase === "bypass" || d.PLC_BYPASS === "1";
    var limAct = String(d.CHARGE_LIMIT_ACT_MODE || "off");
    var limSoc = Math.round(Number(d.CFG_CHARGE_LIMIT_SOC));
    var limHyst = Math.round(Number(d.CFG_CHARGE_LIMIT_HYST));
    if (!isFinite(limSoc) || limSoc <= 0)
      limSoc = 85;
    if (!isFinite(limHyst) || limHyst <= 0)
      limHyst = 3;
    var resumeSoc = Math.max(1, limSoc - limHyst);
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
      var nightHoldHit = effInfo.nightHold || d.NIGHT_HOLD_ACTIVE === "1" || phase === "charge_limit" && String(d.EFF_CHARGE_LIMIT_SOURCE || "").trim() === "night_hold" || limAct === "plc_passthrough" && String(d.EFF_CHARGE_LIMIT_SOURCE || "").trim() === "night_hold";
      if (nightHoldHit) {
        var nhBase = "夜间暂缓停充：已达 " + effLimSoc + "% 保护线（至 " + nightHoldEndHm(d) + " 自动放开充满 · 非故障）";
        return {
          scenario: "charge_limit",
          pillText: "夜间暂缓停充",
          pillCls: "warn",
          kicker: isPlc ? nhBase + " · PLC 旁路供电" : nhBase,
          powerText: packMw < 50 ? "0.0" : absW,
          isProtection: false,
          blockBoostActions: false,
          detail: isPlc ? nhBase + "；旁路让渡态下由系统 PLC 直接供电。" : nhBase
        };
      }
      var guardBase = "已达您设定的 " + effLimSoc + "% 停充保护线（非故障）";
      return {
        scenario: "charge_limit",
        pillText: isPlc ? "旁路供电中" : "到量暂停充电",
        pillCls: "warn",
        kicker: isPlc ? guardBase + " · PLC 旁路供电（降至 " + effResume + "% 后恢复）" : guardBase + " · 降至 " + effResume + "% 后恢复",
        powerText: packMw < 50 ? "0.0" : absW,
        isProtection: false,
        blockBoostActions: false,
        detail: isPlc ? "系统 PLC 旁路直接供电给主板，减少电芯循环；" + guardBase + "。" : guardBase + "，降至 " + effResume + "% 后自动续充，或可在充电页点「本次临时充满 100%」。"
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
        kicker: (fgName ? "前台「" + fgName + "」· " : "前台应用规则 · ") + profLabel + "（切出应用后结束）",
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
        kicker: netDischarging ? "已接电，仍在放电 · 夜间慢充时段" : "夜间慢充执行中 · " + nEnd + " 结束",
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
      kicker: (cellSeriesLabel(d) ? cellSeriesLabel(d) + " " : "") + "实时包功率",
      powerText: absW,
      isProtection: false,
      blockBoostActions: false,
      detail: ""
    };
  }
  function resolveLimitNodeCandidate(d) {
    d = d || {};
    var code = String(d.LIMIT_CODE || "").trim().toLowerCase();
    var ctype = String(d.CHARGE_TYPE || "").trim();
    if (d.LIMIT_VOTABLE && isVotableNodeName(d.LIMIT_VOTABLE)) {
      return { node: String(d.LIMIT_VOTABLE).trim(), ambiguous: false, candidates: [] };
    }
    if (code.indexOf("suspend") >= 0 || code.indexOf("limit") >= 0 || code.indexOf("bypass") >= 0 || code.indexOf("plc") >= 0) {
      return { node: "CHG_DISABLE", ambiguous: false, candidates: [] };
    }
    if (ctype === "15")
      return { node: "UFCS_CURR", ambiguous: false, candidates: [] };
    if (ctype === "8")
      return { node: "PPS_CURR", ambiguous: false, candidates: [] };
    if (ctype === "14" || ctype === "13")
      return { node: "VOOC_CURR", ambiguous: false, candidates: [] };
    if (ctype === "6" || ctype === "4" || ctype === "2" || ctype === "1") {
      return { node: "WIRED_FCC", ambiguous: false, candidates: [] };
    }
    return {
      node: "",
      ambiguous: true,
      candidates: ["UFCS_CURR", "PPS_CURR", "VOOC_CURR", "WIRED_FCC", "WIRED_ICL", "CHG_DISABLE"]
    };
  }
  function formatVoterConclusion(parsed) {
    if (!parsed || !parsed.node) {
      return {
        tone: "warn",
        headline: "节点未知，尚未读取有效选票",
        subline: "请在上方选择具体控制节点重新采集。"
      };
    }
    var totalN = typeof parsed.totalCount === "number" ? parsed.totalCount : parsed.voters ? parsed.voters.length : 0;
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
      var names = parsed.winners.slice(0, 2).map(function(w) {
        return w.label;
      }).join(" / ");
      return {
        tone: "info",
        headline: parsed.winners.length + " 条同为最低值（" + (parsed.effectiveValText || "—") + "）· " + countTail,
        subline: names + (parsed.winners.length > 2 ? " 等" : "") + "并列生效，未指定唯一来源。"
      };
    }
    var winLabel = parsed.effectiveClientLabel || (parsed.winners && parsed.winners[0] ? parsed.winners[0].label : "内核策略");
    return {
      tone: "ok",
      headline: winLabel + "限制为 " + (parsed.effectiveValText || "—") + " · " + countTail,
      subline: "仲裁方式：" + (parsed.voteTypeText || "未知") + "（未启用票已置灰排在列表末尾）。"
    };
  }
  function buildPendingItems(d, recentChanges, ctx) {
    d = d || {};
    recentChanges = Array.isArray(recentChanges) ? recentChanges : [];
    ctx = ctx || {};
    var chargeOn = d.CFG_CHARGE_ENABLE !== "0";
    var items = [];
    var rebootFeatures = [];
    var volCfg = Math.round(Number(d.CFG_MEDIA_VOLUME_STEPS));
    var volAct = Math.round(Number(d.MEDIA_VOLUME_ACTIVE));
    if (volumePendingState(volCfg, volAct, d.MEDIA_VOLUME_PROP_MANAGED === "1")) {
      rebootFeatures.push({
        label: "媒体音量阶数",
        pageId: "features:volume",
        detail: volCfg === 0 ? "已保存恢复原厂（当前 " + volAct + " 阶）" : "已保存 " + volCfg + " 阶（当前 " + volAct + " 阶）"
      });
    }
    if (d.ZRAM_LZ4KDS_BUILTIN_ENABLED === "1" && d.ZRAM_LZ4KDS_BUILTIN_REBOOT_PENDING === "1") {
      rebootFeatures.push({ label: "内置 LZ4KDS 侧载", pageId: "features:zram", detail: "preinit 已写入，重启后加载" });
    }
    for (var ri = 0;ri < recentChanges.length; ri++) {
      var rc = recentChanges[ri];
      if (rc && rc.stage === "saved_pending_reboot" && rc.label) {
        var existsRb = rebootFeatures.some(function(x) {
          return x.label === rc.label;
        });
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
        detail: rebootFeatures.map(function(x) {
          return x.label;
        }).join("、") + " 已保存，重启设备后统一生效。",
        pageId: "diag:logs",
        actionLabel: "前往重启"
      });
    }
    if (chargeOn) {
      var replugLabels = [];
      for (var pi = 0;pi < recentChanges.length; pi++) {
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
          title: replugLabels.length === 1 ? replugLabels[0] + "需重新拔插" : replugLabels[0] + "等 " + replugLabels.length + " 项需重插",
          detail: "重新拔插充电线后触发新协议握手，生效后自动消除此提示。",
          pageId: "charging:proto",
          actionLabel: "查看协议"
        });
      }
    }
    for (var fi = 0;fi < recentChanges.length; fi++) {
      var fc = recentChanges[fi];
      if (!fc || fc.stage !== "write_failed" && fc.stage !== "saved_apply_failed")
        continue;
      if (!chargeOn && fc.domain === "charging")
        continue;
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
  function parseCsvTimestampMs(filename) {
    var m = /-([0-9]{9,13})\.csv/.exec(String(filename || ""));
    if (!m)
      return 0;
    var n = Number(m[1]);
    if (!isFinite(n) || n <= 0)
      return 0;
    return n < 1000000000000 ? n * 1000 : n;
  }
  function groupCsvSessionsByDate(sessions, nowMs) {
    var list = Array.isArray(sessions) ? sessions : [];
    var now = nowMs ? new Date(nowMs) : new Date;
    var todayStart = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
    var yesterdayStart = todayStart - 86400000;
    var groups = [];
    var map = {};
    for (var i = 0;i < list.length; i++) {
      var item = list[i];
      var ts = item.tsMs || parseCsvTimestampMs(item.name);
      var label = "更早记录";
      if (ts > 0) {
        var d = new Date(ts);
        var dayStart = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
        if (dayStart >= todayStart)
          label = "今天";
        else if (dayStart >= yesterdayStart)
          label = "昨天";
        else
          label = d.getFullYear() + "-" + pad2Num(d.getMonth() + 1) + "-" + pad2Num(d.getDate());
      }
      if (!map[label]) {
        map[label] = { label, items: [] };
        groups.push(map[label]);
      }
      map[label].items.push(item);
    }
    return groups;
  }
  function buildBatteryHistorySeries(sessions, range, metric, nowMs) {
    var list = Array.isArray(sessions) ? sessions : [];
    var now = nowMs || Date.now();
    var cutoff = 0;
    if (range === "30d")
      cutoff = now - 30 * 86400000;
    else if (range === "90d")
      cutoff = now - 90 * 86400000;
    var pts = [];
    for (var i = 0;i < list.length; i++) {
      var s = list[i];
      if (!s)
        continue;
      var ts = s.tsMs || parseCsvTimestampMs(s.name);
      if (cutoff > 0 && ts > 0 && ts < cutoff)
        continue;
      var val = NaN;
      if (metric === "temp")
        val = Number(s.peakTempC);
      else if (metric === "vbat")
        val = Number(s.peakVbatV);
      else
        val = Number(s.estCapMah);
      if (!isFinite(val) || val <= 0)
        continue;
      var dt = ts > 0 ? new Date(ts) : null;
      var label = dt ? pad2Num(dt.getMonth() + 1) + "/" + pad2Num(dt.getDate()) : "#" + (i + 1);
      pts.push({ tsMs: ts, label, value: val, name: s.name || "" });
    }
    pts.sort(function(a, b) {
      return (a.tsMs || 0) - (b.tsMs || 0);
    });
    return pts;
  }
  function formatHealthTextReport(d, sessions, sampleAtMs) {
    d = d || {};
    var th = formatTrueHealthSummary(d);
    var dispSoh = d.HEALTH_SOH && d.HEALTH_SOH !== "0" ? d.HEALTH_SOH + "%" : d.BATT_SOH && d.BATT_SOH !== "0" ? d.BATT_SOH + "%" : "";
    var cycle = String(d.BATT_CYCLE || d.HEALTH_CYCLE || "").trim();
    var fcc = d.HEALTH_FCC || d.BATT_FCC || "";
    var coeffOk = d.BATT_TERM_COEFF_OK === "1";
    var hasCore = !!(dispSoh || fcc || coeffOk && d.BATT_RAW_SOH);
    if (!hasCore) {
      return {
        ready: false,
        text: "当前缺少必要的电池健康度或容量读数，暂不生成估算摘要；请刷新状态或接入设备后重试。"
      };
    }
    var lines = [
      "【梦华萤律 · 电池健康只读摘要】",
      "采样时间：" + (sampleAtMs ? formatClockHm(sampleAtMs) : "—") + (d.DEVICE_MODEL ? " · 机型：" + d.DEVICE_MODEL : ""),
      "系统表显健康度：" + (dispSoh || "—") + (cycle ? " · 循环 " + cycle + " 次" : ""),
      "模型反推健康度：" + (coeffOk && th.rawSohText !== "—" ? th.rawSohText : "暂不能估算（未匹配设备树补偿表）"),
      "容量对比：设计 " + th.designCapText + " / 表显满充 " + (fcc ? fcc + " mAh" : "—") + " / 模型反推 " + (coeffOk ? th.rawFccText : "—")
    ];
    if (th.qmaxText !== "—")
      lines.push("化学容量 Qmax：" + th.qmaxText);
    if (th.csvTrendText !== "—")
      lines.push("CSV 会话库仑积分参考：" + th.csvTrendText);
    if (th.cellsText !== "—")
      lines.push((Number(d.CELL_SERIES) === 1 ? "电芯电压：" : "双电芯电压：") + th.cellsText);
    if (th.fvDecText !== "—")
      lines.push("浮充下调量 FV_DEC：" + th.fvDecText);
    var validSessions = Array.isArray(sessions) ? sessions.length : 0;
    if (validSessions > 0)
      lines.push("已统计本地会话数：" + validSessions + " 份（各口径独立展示，不强取均值）");
    return { ready: true, text: lines.join(`
`) };
  }

  // webroot-src/js/ui-core.js
  var toastTimer = null;
  var layerBackStack = [];
  var layerBackPending = null;
  var layerBackPendingTimer = 0;
  var layerBackQuietSkip = 0;
  var layerBackClosers = null;
  var layerBackGuards = {};
  var layerBackQuietCbs = [];
  function registerLayerBackGuard(id, fn) {
    layerBackGuards[id] = typeof fn === "function" ? fn : null;
  }
  function peekLayerBackId() {
    return layerBackStack.length ? layerBackStack[layerBackStack.length - 1].id : null;
  }
  function runLayerBackGuard(id) {
    var g = layerBackGuards[id];
    if (typeof g !== "function")
      return false;
    try {
      return g() === true;
    } catch (e) {
      return false;
    }
  }
  function afterLayerBackQuiet(fn) {
    if (typeof fn !== "function")
      return;
    if (layerBackQuietSkip <= 0) {
      fn();
      return;
    }
    layerBackQuietCbs.push(fn);
  }
  function flushLayerBackQuietCbs() {
    while (layerBackQuietSkip <= 0 && layerBackQuietCbs.length) {
      var cb = layerBackQuietCbs.shift();
      try {
        cb();
      } catch (e) {}
    }
  }
  function clearLayerBackPending() {
    layerBackPending = null;
    if (layerBackPendingTimer) {
      clearTimeout(layerBackPendingTimer);
      layerBackPendingTimer = 0;
    }
  }
  function layerBackPush(id) {
    var hasHistory = false;
    try {
      if (typeof history !== "undefined" && history && typeof history.pushState === "function") {
        history.pushState({ mhtLayer: id }, "");
        hasHistory = true;
      }
    } catch (e) {
      hasHistory = false;
    }
    layerBackStack.push({ id, hasHistory });
    syncNativeBackIntercept();
  }
  function layerBackRequestClose(id) {
    if (!layerBackStack.length)
      return false;
    var top = layerBackStack[layerBackStack.length - 1];
    if (!top || top.id !== id)
      return false;
    if (!top.hasHistory) {
      layerBackStack.pop();
      syncNativeBackIntercept();
      return false;
    }
    if (layerBackPending === id)
      return true;
    if (layerBackPending)
      clearLayerBackPending();
    layerBackPending = id;
    layerBackPendingTimer = setTimeout(function() {
      if (layerBackPending !== id)
        return;
      clearLayerBackPending();
      if (layerBackStack.length && layerBackStack[layerBackStack.length - 1].id === id) {
        layerBackStack.pop();
      }
      var fn = layerBackClosers && layerBackClosers[id];
      if (typeof fn === "function") {
        try {
          fn();
        } catch (e) {}
      }
    }, 120);
    try {
      history.back();
      return true;
    } catch (e) {
      clearLayerBackPending();
      layerBackStack.pop();
      return false;
    }
  }
  function layerBackDropQuiet(id) {
    clearLayerBackPending();
    if (layerBackStack.length && layerBackStack[layerBackStack.length - 1].id === id) {
      var item = layerBackStack.pop();
      if (item && item.hasHistory) {
        layerBackQuietSkip++;
        try {
          history.back();
        } catch (e) {
          layerBackQuietSkip = Math.max(0, layerBackQuietSkip - 1);
        }
      }
      syncNativeBackIntercept();
      return;
    }
    for (var i = layerBackStack.length - 1;i >= 0; i--) {
      if (layerBackStack[i].id === id) {
        layerBackStack.splice(i, 1);
        break;
      }
    }
    syncNativeBackIntercept();
  }
  function bindLayerBack(closers) {
    layerBackClosers = closers || null;
    window.addEventListener("popstate", function() {
      clearLayerBackPending();
      if (layerBackQuietSkip > 0) {
        layerBackQuietSkip--;
        if (layerBackQuietSkip <= 0)
          flushLayerBackQuietCbs();
        syncNativeBackIntercept();
        return;
      }
      var item = layerBackStack.pop();
      syncNativeBackIntercept();
      if (!item || !item.id)
        return;
      if (runLayerBackGuard(item.id)) {
        setTimeout(syncNativeBackIntercept, 40);
        return;
      }
      var fn = layerBackClosers && layerBackClosers[item.id];
      if (typeof fn === "function")
        fn();
      setTimeout(syncNativeBackIntercept, 40);
    });
    window.__menghuaHandleBack = function() {
      if (layerBackStack.length && runLayerBackGuard(layerBackStack[layerBackStack.length - 1].id))
        return true;
      if (!layerBackStack.length && state.subpage && runLayerBackGuard("subpage"))
        return true;
      if (layerBackStack.length) {
        var top = layerBackStack[layerBackStack.length - 1];
        if (top && layerBackRequestClose(top.id))
          return true;
        if (top && layerBackStack.length && layerBackStack[layerBackStack.length - 1] === top) {
          layerBackStack.pop();
        }
        var fn = top && layerBackClosers && layerBackClosers[top.id];
        if (typeof fn === "function") {
          fn();
          return true;
        }
      }
      var fallbacks = [
        ["modalBackdrop", "modal"],
        ["cropModal", "cropModal"],
        ["optionSheet", "optionSheet"],
        ["searchSheet", "searchSheet"],
        ["pendingSheet", "pendingSheet"],
        ["homeEditSheet", "homeEditSheet"],
        ["ruleEditSheet", "ruleEdit"],
        ["appPickerSheet", "appPicker"],
        ["presetSheet", "presetSheet"],
        ["shareSheet", "shareSheet"],
        ["voterSheet", "voterSheet"],
        ["healthSheet", "healthSheet"],
        ["csvSheet", "csvSheet"],
        ["csvModalBackdrop", "csvModal"]
      ];
      for (var i = 0;i < fallbacks.length; i++) {
        var el = $(fallbacks[i][0]);
        if (el && !el.hidden) {
          var cfn = layerBackClosers && layerBackClosers[fallbacks[i][1]];
          if (typeof cfn === "function") {
            cfn();
            return true;
          }
        }
      }
      if (state.subpage && layerBackClosers && typeof layerBackClosers.subpage === "function") {
        layerBackClosers.subpage();
        return true;
      }
      if (state.tab && state.tab !== "overview") {
        switchTab("overview");
        return true;
      }
      return false;
    };
  }
  function dSvgRect(svg) {
    try {
      return svg.getBoundingClientRect();
    } catch (e) {
      return { left: 0, width: 0 };
    }
  }
  function toast(msg) {
    var el = $("toast");
    if (!el)
      return;
    el.textContent = msg;
    el.classList.add("show");
    if (toastTimer)
      clearTimeout(toastTimer);
    toastTimer = setTimeout(function() {
      el.classList.remove("show");
    }, 2800);
  }
  var OVERLAY_SHEETS = {
    csvModalBackdrop: ".csv-modal-sheet",
    modalBackdrop: ".miuix-dialog",
    csvSheet: ".mx-sheet",
    healthSheet: ".mx-sheet",
    voterSheet: ".mx-sheet",
    appPickerSheet: ".mx-sheet",
    ruleEditSheet: ".mx-sheet",
    wizardLayer: ".wizard-card",
    shareSheet: ".mx-sheet",
    presetSheet: ".mx-sheet",
    searchSheet: ".mx-sheet",
    pendingSheet: ".mx-sheet",
    homeEditSheet: ".mx-sheet",
    optionSheet: ".mx-sheet",
    cropModal: ".crop-dialog"
  };
  function syncNativeBackIntercept() {
    try {
      var ksu = typeof window !== "undefined" ? window.ksu : null;
      if (!ksu || typeof ksu.syncBackIntercept !== "function")
        return;
      var intercept = layerBackStack.length > 0 || !!state.subpage || !!(state.tab && state.tab !== "overview") || overlayAnyOpen();
      ksu.syncBackIntercept(!!intercept, state.predBack !== false);
    } catch (e) {}
  }
  function overlayIsOpen(id) {
    var el = $(id);
    return !!(el && !el.hidden);
  }
  function overlayAnyOpen() {
    var ids = Object.keys(OVERLAY_SHEETS);
    for (var i = 0;i < ids.length; i++) {
      if (overlayIsOpen(ids[i]))
        return true;
    }
    return false;
  }
  var modalFocusStack = [];
  var modalBgSaved = null;
  var FOCUSABLE_SELECTOR = 'button:not([disabled]), [href], input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
  function getBackgroundRoots() {
    var out = [];
    var ids = ["app", "saveBar", "backTopBtn"];
    for (var i = 0;i < ids.length; i++) {
      var el = $(ids[i]);
      if (el)
        out.push(el);
    }
    if (typeof document !== "undefined" && typeof document.querySelector === "function") {
      var nav = document.querySelector(".floating-nav");
      if (nav)
        out.push(nav);
    }
    return out;
  }
  function setElemInert(el, on) {
    if (!el || typeof el.setAttribute !== "function")
      return;
    if (on) {
      el.setAttribute("inert", "");
      el.setAttribute("aria-hidden", "true");
      try {
        el.inert = true;
      } catch (e) {}
    } else {
      if (typeof el.removeAttribute === "function") {
        el.removeAttribute("inert");
        el.removeAttribute("aria-hidden");
      }
      try {
        el.inert = false;
      } catch (e) {}
    }
  }
  function lockBackgroundRoots() {
    if (modalBgSaved)
      return;
    var roots = getBackgroundRoots();
    modalBgSaved = [];
    for (var i = 0;i < roots.length; i++) {
      var r = roots[i];
      modalBgSaved.push({
        el: r,
        hadInert: !!(r.hasAttribute && r.hasAttribute("inert")),
        prevAria: r.getAttribute ? r.getAttribute("aria-hidden") : null
      });
      setElemInert(r, true);
    }
  }
  function unlockBackgroundRoots() {
    if (!modalBgSaved)
      return;
    for (var i = 0;i < modalBgSaved.length; i++) {
      var rec = modalBgSaved[i];
      if (!rec.el)
        continue;
      if (!rec.hadInert) {
        if (typeof rec.el.removeAttribute === "function")
          rec.el.removeAttribute("inert");
        try {
          rec.el.inert = false;
        } catch (e) {}
      }
      if (rec.prevAria === null) {
        if (typeof rec.el.removeAttribute === "function")
          rec.el.removeAttribute("aria-hidden");
      } else if (typeof rec.el.setAttribute === "function") {
        rec.el.setAttribute("aria-hidden", rec.prevAria);
      }
    }
    modalBgSaved = null;
  }
  function isVisibleFocusable(el, root) {
    if (!el || el.hidden || el.disabled)
      return false;
    if (el.getAttribute && (el.getAttribute("aria-hidden") === "true" || el.getAttribute("tabindex") === "-1"))
      return false;
    var cur = el;
    while (cur && cur !== root) {
      if (cur.hidden)
        return false;
      cur = cur.parentNode;
    }
    return true;
  }
  function getFocusableElements(overlayEl) {
    if (!overlayEl || typeof overlayEl.querySelectorAll !== "function")
      return [];
    var nodes = overlayEl.querySelectorAll(FOCUSABLE_SELECTOR);
    var out = [];
    for (var i = 0;i < nodes.length; i++) {
      if (isVisibleFocusable(nodes[i], overlayEl))
        out.push(nodes[i]);
    }
    return out;
  }
  function focusIntoOverlay(overlayEl) {
    if (!overlayEl)
      return;
    var list = getFocusableElements(overlayEl);
    var target = null;
    if (list.length) {
      for (var i = 0;i < list.length; i++) {
        if (list[i].hasAttribute && (list[i].hasAttribute("data-close") || list[i].id === "modalCancel" || list[i].id === "csvModalClose")) {
          target = list[i];
          break;
        }
      }
      if (!target)
        target = list[0];
    } else if (typeof overlayEl.querySelector === "function") {
      target = overlayEl.querySelector('[role="dialog"], h2, h3') || overlayEl;
      if (target && typeof target.setAttribute === "function" && (!target.hasAttribute || !target.hasAttribute("tabindex"))) {
        target.setAttribute("tabindex", "-1");
      }
    }
    if (target && typeof target.focus === "function") {
      try {
        target.focus({ preventScroll: true });
      } catch (e) {
        try {
          target.focus();
        } catch (e2) {}
      }
    }
  }
  function pushModalFocus(overlayEl) {
    if (!overlayEl)
      return;
    var existingIdx = -1;
    for (var i = 0;i < modalFocusStack.length; i++) {
      if (modalFocusStack[i].overlay === overlayEl) {
        existingIdx = i;
        break;
      }
    }
    if (existingIdx >= 0) {
      if (existingIdx !== modalFocusStack.length - 1) {
        var prevTop = modalFocusStack[modalFocusStack.length - 1];
        if (prevTop && prevTop.overlay)
          setElemInert(prevTop.overlay, true);
        var moved = modalFocusStack.splice(existingIdx, 1)[0];
        modalFocusStack.push(moved);
      }
      setElemInert(overlayEl, false);
      focusIntoOverlay(overlayEl);
      return;
    }
    if (modalFocusStack.length === 0) {
      lockBackgroundRoots();
    } else {
      var curTop = modalFocusStack[modalFocusStack.length - 1];
      if (curTop && curTop.overlay)
        setElemInert(curTop.overlay, true);
    }
    var opener = typeof document !== "undefined" && document.activeElement ? document.activeElement : null;
    modalFocusStack.push({ overlay: overlayEl, opener });
    setElemInert(overlayEl, false);
    focusIntoOverlay(overlayEl);
  }
  function popModalFocus(overlayEl) {
    var idx = -1;
    if (overlayEl) {
      for (var i = modalFocusStack.length - 1;i >= 0; i--) {
        if (modalFocusStack[i].overlay === overlayEl) {
          idx = i;
          break;
        }
      }
    } else if (modalFocusStack.length) {
      idx = modalFocusStack.length - 1;
    }
    if (idx < 0) {
      if (modalFocusStack.length === 0 && !overlayAnyOpen())
        unlockBackgroundRoots();
      return;
    }
    var removed = modalFocusStack.splice(idx, 1)[0];
    if (modalFocusStack.length > 0) {
      var nextTop = modalFocusStack[modalFocusStack.length - 1];
      if (nextTop && nextTop.overlay)
        setElemInert(nextTop.overlay, false);
    } else {
      unlockBackgroundRoots();
    }
    var opener = removed && removed.opener;
    if (opener && typeof opener.focus === "function" && !opener.disabled && !opener.hidden) {
      var connected = opener.isConnected !== false;
      if (connected) {
        try {
          opener.focus({ preventScroll: true });
        } catch (e) {
          try {
            opener.focus();
          } catch (e2) {}
        }
      }
    }
  }
  function pruneHiddenModalFocus() {
    var changed = false;
    for (var i = modalFocusStack.length - 1;i >= 0; i--) {
      var ov = modalFocusStack[i].overlay;
      if (!ov || ov.hidden) {
        modalFocusStack.splice(i, 1);
        changed = true;
      }
    }
    if (modalFocusStack.length > 0) {
      setElemInert(modalFocusStack[modalFocusStack.length - 1].overlay, false);
    } else if (changed || !overlayAnyOpen()) {
      unlockBackgroundRoots();
    }
  }
  document.addEventListener("keydown", function(e) {
    if (!e || e.key !== "Tab" || !modalFocusStack.length)
      return;
    var top = modalFocusStack[modalFocusStack.length - 1];
    if (!top || !top.overlay || top.overlay.hidden)
      return;
    var list = getFocusableElements(top.overlay);
    if (!list.length) {
      e.preventDefault();
      return;
    }
    var first = list[0];
    var last = list[list.length - 1];
    var active = document.activeElement;
    var inside = top.overlay.contains ? top.overlay.contains(active) : false;
    if (e.shiftKey) {
      if (!inside || active === first) {
        e.preventDefault();
        if (typeof last.focus === "function")
          last.focus();
      }
    } else {
      if (!inside || active === last) {
        e.preventDefault();
        if (typeof first.focus === "function")
          first.focus();
      }
    }
  });
  function syncScrollLock() {
    var anyOpen = overlayAnyOpen();
    if (document.documentElement && document.documentElement.classList) {
      document.documentElement.classList.toggle("modal-open", !!anyOpen);
    }
    if (document.body && document.body.classList) {
      document.body.classList.toggle("modal-open", !!anyOpen);
    }
    pruneHiddenModalFocus();
  }
  document.addEventListener("touchmove", function(e) {
    if (!overlayAnyOpen())
      return;
    var t = e.target;
    var ids = Object.keys(OVERLAY_SHEETS);
    for (var i = 0;i < ids.length; i++) {
      var el = $(ids[i]);
      if (!el || el.hidden)
        continue;
      var sheet = el.querySelector(OVERLAY_SHEETS[ids[i]]);
      if (sheet && sheet.contains(t))
        return;
    }
    if (e.cancelable)
      e.preventDefault();
  }, { passive: false });
  var optionSheet = {
    layer: null,
    sheet: null,
    title: null,
    subtitle: null,
    options: null,
    busy: false,
    timer: 0,
    onSelect: null,
    triggerId: ""
  };
  function optionCheckIcon() {
    var span = document.createElement("span");
    span.className = "mx-opt__check";
    var svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("viewBox", "0 0 26 26");
    svg.setAttribute("aria-hidden", "true");
    var path = document.createElementNS("http://www.w3.org/2000/svg", "path");
    path.setAttribute("d", "M5.061 13.464 L10.725 18.943 L20.429 7.429");
    path.setAttribute("fill", "none");
    path.setAttribute("stroke", "currentColor");
    path.setAttribute("stroke-width", "3.25");
    path.setAttribute("stroke-linecap", "round");
    path.setAttribute("stroke-linejoin", "round");
    path.setAttribute("pathLength", "1");
    svg.appendChild(path);
    span.appendChild(svg);
    return span;
  }
  function ensureOptionSheetLayer() {
    if (optionSheet.layer)
      return optionSheet.layer;
    var layer = document.createElement("div");
    layer.className = "mx-sheet-layer";
    layer.id = "optionSheet";
    layer.hidden = true;
    var dim = document.createElement("div");
    dim.className = "mx-sheet-dim";
    dim.setAttribute("data-close", "");
    layer.appendChild(dim);
    var sheet = document.createElement("div");
    sheet.className = "mx-sheet";
    sheet.setAttribute("role", "dialog");
    sheet.setAttribute("aria-modal", "true");
    sheet.setAttribute("aria-labelledby", "optionSheetTitle");
    layer.appendChild(sheet);
    var title = document.createElement("h2");
    title.className = "mx-sheet__title";
    title.id = "optionSheetTitle";
    sheet.appendChild(title);
    var subtitle = document.createElement("p");
    subtitle.className = "mx-sheet__sub";
    subtitle.id = "optionSheetSubtitle";
    subtitle.hidden = true;
    sheet.appendChild(subtitle);
    var options = document.createElement("div");
    options.className = "mx-sheet__options";
    options.id = "optionSheetOptions";
    options.setAttribute("role", "listbox");
    sheet.appendChild(options);
    var actions = document.createElement("div");
    actions.className = "mx-sheet__actions";
    var cancel = document.createElement("button");
    cancel.type = "button";
    cancel.className = "mx-btn";
    cancel.setAttribute("data-close", "");
    cancel.textContent = "取消";
    actions.appendChild(cancel);
    sheet.appendChild(actions);
    layer.addEventListener("click", function(e) {
      if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close"))
        closeOptionSheet();
    });
    document.body.appendChild(layer);
    optionSheet.layer = layer;
    optionSheet.sheet = sheet;
    optionSheet.title = title;
    optionSheet.subtitle = subtitle;
    optionSheet.options = options;
    return layer;
  }
  function isOptionSheetOpen() {
    return !!(optionSheet.layer && !optionSheet.layer.hidden);
  }
  function openOptionSheet(opts) {
    opts = opts || {};
    if (optionSheet.busy)
      return;
    var layer = ensureOptionSheetLayer();
    var sheet = optionSheet.sheet;
    optionSheet.onSelect = typeof opts.onSelect === "function" ? opts.onSelect : null;
    optionSheet.triggerId = opts.triggerId ? String(opts.triggerId) : "";
    optionSheet.title.textContent = String(opts.title == null ? "" : opts.title);
    var subText = String(opts.subtitle == null ? "" : opts.subtitle);
    optionSheet.subtitle.textContent = subText;
    optionSheet.subtitle.hidden = !subText;
    var list = optionSheet.options;
    list.textContent = "";
    var items = Array.isArray(opts.options) ? opts.options : [];
    var cur = String(opts.current == null ? "" : opts.current);
    for (var i = 0;i < items.length; i++) {
      (function(item) {
        var value = String(item && item.value != null ? item.value : "");
        var btn = document.createElement("button");
        btn.type = "button";
        btn.className = "mx-opt";
        btn.setAttribute("role", "option");
        btn.setAttribute("data-v", value);
        btn.setAttribute("aria-selected", value === cur ? "true" : "false");
        if (item && item.disabled) {
          btn.disabled = true;
          btn.setAttribute("aria-disabled", "true");
        }
        btn.appendChild(optionCheckIcon());
        var text = document.createElement("span");
        text.className = "mx-opt__text";
        var titleEl = document.createElement("span");
        titleEl.className = "mx-opt__title";
        titleEl.textContent = String(item && item.label != null ? item.label : value);
        text.appendChild(titleEl);
        var desc = String(item && item.desc != null ? item.desc : "");
        if (desc) {
          var summary = document.createElement("span");
          summary.className = "mx-opt__summary";
          summary.textContent = desc;
          text.appendChild(summary);
        }
        btn.appendChild(text);
        var badge = String(item && item.badge != null ? item.badge : "");
        if (badge) {
          var b = document.createElement("span");
          b.className = "mx-opt__badge";
          b.textContent = badge;
          btn.appendChild(b);
        }
        btn.addEventListener("click", function() {
          if (btn.disabled)
            return;
          var chosen = value;
          closeOptionSheet();
          if (optionSheet.onSelect) {
            try {
              optionSheet.onSelect(chosen);
            } catch (e) {}
          }
        });
        list.appendChild(btn);
      })(items[i]);
    }
    if (optionSheet.timer) {
      clearTimeout(optionSheet.timer);
      optionSheet.timer = 0;
    }
    layer.classList.remove("is-open");
    sheet.classList.remove("is-in", "is-out");
    var wasHidden = layer.hidden;
    layer.hidden = false;
    if (wasHidden)
      layerBackPush("optionSheet");
    var trig = optionSheet.triggerId ? $(optionSheet.triggerId) : null;
    if (trig)
      trig.setAttribute("aria-expanded", "true");
    syncScrollLock();
    pushModalFocus(layer);
    var started = false;
    function startAnim() {
      if (started)
        return;
      started = true;
      layer.classList.add("is-open");
      sheet.classList.add("is-in");
      var sel = list.querySelector('[aria-selected="true"]');
      if (sel && sel.scrollIntoView)
        sel.scrollIntoView({ block: "center" });
    }
    requestAnimationFrame(function() {
      requestAnimationFrame(startAnim);
    });
    optionSheet.timer = setTimeout(startAnim, 32);
  }
  function closeOptionSheet() {
    var layer = optionSheet.layer;
    if (!layer || layer.hidden || optionSheet.busy)
      return;
    if (layerBackRequestClose("optionSheet"))
      return;
    optionSheet.busy = true;
    if (optionSheet.timer) {
      clearTimeout(optionSheet.timer);
      optionSheet.timer = 0;
    }
    var sheet = optionSheet.sheet;
    sheet.classList.remove("is-in");
    sheet.classList.add("is-out");
    layer.classList.remove("is-open");
    var trig = optionSheet.triggerId ? $(optionSheet.triggerId) : null;
    if (trig)
      trig.setAttribute("aria-expanded", "false");
    setTimeout(function() {
      layer.hidden = true;
      sheet.classList.remove("is-out");
      optionSheet.busy = false;
      popModalFocus(layer);
      syncScrollLock();
    }, 270);
  }
  function openModal(title, body, onConfirm, opts) {
    opts = opts || {};
    $("modalTitle").textContent = title;
    $("modalBody").textContent = body;
    var confirmBtn = $("modalConfirm");
    var cancelBtn = $("modalCancel");
    if (confirmBtn) {
      confirmBtn.textContent = opts.confirmText || "确认";
      confirmBtn.disabled = false;
      confirmBtn.classList.toggle("danger", !!opts.confirmDanger);
      confirmBtn.classList.toggle("primary", !opts.confirmDanger);
    }
    if (cancelBtn)
      cancelBtn.textContent = opts.cancelText || "取消";
    runtime.modalBusy = false;
    runtime.modalCallback = onConfirm || null;
    var mb = $("modalBackdrop");
    var wasHidden = mb.hidden;
    mb.hidden = false;
    if (wasHidden)
      layerBackPush("modal");
    syncScrollLock();
    pushModalFocus(mb);
  }
  function closeModal(opts) {
    var mb = $("modalBackdrop");
    if (!mb || mb.hidden) {
      runtime.modalCallback = null;
      return;
    }
    if (opts && opts.immediate) {
      layerBackDropQuiet("modal");
    } else if (layerBackRequestClose("modal")) {
      return;
    }
    mb.hidden = true;
    runtime.modalCallback = null;
    popModalFocus(mb);
    syncScrollLock();
  }
  function setSwitch(id, on) {
    var el = $(id);
    if (!el)
      return;
    el.classList.toggle("on", !!on);
    el.setAttribute("aria-checked", on ? "true" : "false");
  }
  var TAB_NAMES = ["overview", "charging", "features", "diag", "settings"];
  var TAB_ORDER = { overview: 0, charging: 1, features: 2, diag: 3, settings: 4 };
  var curIdx = 0;
  var baseX = 0;
  var slideTimer = 0;
  var slideListener = null;
  function clearSlideWait() {
    if (slideTimer) {
      clearTimeout(slideTimer);
      slideTimer = 0;
    }
    if (slideListener) {
      var track = $("mxTrack");
      if (track)
        track.removeEventListener("transitionend", slideListener);
      slideListener = null;
    }
  }
  function afterSlide(fn) {
    clearSlideWait();
    var track = $("mxTrack");
    var done = false;
    function run(e) {
      if (e && e.target !== track)
        return;
      if (done)
        return;
      done = true;
      clearSlideWait();
      fn();
    }
    slideListener = run;
    if (track)
      track.addEventListener("transitionend", run);
    slideTimer = setTimeout(function() {
      run();
    }, 460);
  }
  var diagActivate = null;
  function setDiagActivate(fn) {
    diagActivate = fn;
  }
  function trackBasePct(idx) {
    return -(idx * (100 / TAB_NAMES.length));
  }
  function applyTab(i) {
    i = Math.max(0, Math.min(TAB_NAMES.length - 1, i));
    curIdx = i;
    var tab = TAB_NAMES[i];
    var track = $("mxTrack");
    if (track) {
      baseX = trackBasePct(i);
      track.style.transform = "translate3d(" + baseX + "%,0,0)";
    }
    var panels = document.querySelectorAll(".tab-panel");
    for (var k = 0;k < panels.length; k++) {
      var on = k === i;
      panels[k].classList.toggle("active", on);
      if (on) {
        panels[k].removeAttribute("aria-hidden");
        panels[k].removeAttribute("inert");
      } else {
        panels[k].setAttribute("aria-hidden", "true");
        panels[k].setAttribute("inert", "");
      }
    }
    var navs = document.querySelectorAll(".nav-item");
    for (var j = 0;j < navs.length; j++) {
      navs[j].classList.toggle("active", navs[j].getAttribute("data-tab") === tab);
    }
    state.tab = tab;
    if (typeof state.syncBackTop === "function")
      state.syncBackTop();
    syncNativeBackIntercept();
    clearSlideWait();
    if (tab === "diag") {
      afterSlide(function() {
        if (typeof diagActivate === "function")
          diagActivate();
      });
    }
  }
  function initTabs() {
    applyTab(TAB_ORDER[state.tab] !== undefined ? TAB_ORDER[state.tab] : 0);
  }
  function switchTab(tab) {
    if (TAB_ORDER[tab] === undefined || state.tab === tab)
      return;
    applyTab(TAB_ORDER[tab]);
  }
  function recalcBase() {
    syncViewportZoomFlags();
    var track = $("mxTrack");
    if (!track)
      return;
    baseX = trackBasePct(curIdx);
    track.style.transform = "translate3d(" + baseX + "%,0,0)";
  }
  window.addEventListener("resize", recalcBase);
  function bindSwipe() {
    var wrap = $("mxSwipe"), track = $("mxTrack");
    if (!wrap || !track)
      return;
    var N = TAB_NAMES.length, sx = 0, sy = 0, dx = 0, axis = null, dragging = false, raf2 = 0;
    function paint() {
      raf2 = 0;
      track.style.transform = "translate3d(calc(" + trackBasePct(curIdx) + "% + " + dx.toFixed(1) + "px),0,0)";
    }
    function sched() {
      if (!raf2)
        raf2 = requestAnimationFrame(paint);
    }
    wrap.addEventListener("touchstart", function(e) {
      if (state.subpage)
        return;
      if (state.pageSwipeMode === "off")
        return;
      if (e.touches.length !== 1)
        return;
      if (e.target && e.target.closest && e.target.closest('input[type="range"], [data-no-swipe]'))
        return;
      sx = e.touches[0].clientX;
      sy = e.touches[0].clientY;
      dx = 0;
      axis = null;
      dragging = true;
      track.classList.add("is-dragging");
      baseX = trackBasePct(curIdx);
      if (raf2) {
        cancelAnimationFrame(raf2);
        raf2 = 0;
      }
      track.style.transform = "translate3d(" + baseX + "%,0,0)";
    }, { passive: true });
    wrap.addEventListener("touchmove", function(e) {
      if (!dragging || e.touches.length !== 1)
        return;
      if (state.pageSwipeMode === "off") {
        dragging = false;
        return;
      }
      if (axis === "v")
        return;
      var z = isFinite(state.uiZoom) && state.uiZoom > 0 ? state.uiZoom : 1;
      var mx = (e.touches[0].clientX - sx) / z, my = (e.touches[0].clientY - sy) / z;
      if (axis === null) {
        var amx = Math.abs(mx), amy = Math.abs(my);
        var crossLock = state.pageSwipeMode !== "normal";
        var minH = crossLock ? 11 : 6;
        var ratio = crossLock ? 1.32 : 1;
        if (amy > 6 && amy * ratio >= amx) {
          axis = "v";
          return;
        }
        if (amx <= minH || amx < amy * ratio)
          return;
        axis = "h";
      }
      if (e.cancelable)
        e.preventDefault();
      var d = mx;
      if (curIdx === 0 && d > 0 || curIdx === N - 1 && d < 0)
        d /= 3;
      dx = d;
      sched();
    }, { passive: false });
    function end() {
      if (!dragging)
        return;
      dragging = false;
      axis = null;
      if (raf2) {
        cancelAnimationFrame(raf2);
        raf2 = 0;
      }
      track.classList.remove("is-dragging");
      var activePanel = $("tab-" + TAB_NAMES[curIdx]);
      var w = activePanel && activePanel.offsetWidth || wrap.clientWidth || 360;
      var ratioTh = state.pageSwipeMode === "normal" ? 0.15 : 0.22;
      var capTh = state.pageSwipeMode === "normal" ? 68 : 96;
      var th = w ? Math.min(w * ratioTh, capTh) : 64;
      var next = curIdx;
      if (dx < -th && curIdx < N - 1)
        next = curIdx + 1;
      else if (dx > th && curIdx > 0)
        next = curIdx - 1;
      dx = 0;
      track.style.transform = "translate3d(" + trackBasePct(curIdx) + "%,0,0)";
      if (next !== curIdx)
        applyTab(next);
    }
    wrap.addEventListener("touchend", end, { passive: true });
    wrap.addEventListener("touchcancel", end, { passive: true });
  }
  function findActiveSubpageView() {
    if (!state.subpage)
      return null;
    return document.querySelector('.subpage-view[data-subpage="' + state.subpage + '"]:not([hidden])');
  }
  function clearSubpageInlineTransform(el) {
    if (!el)
      return;
    el.classList.remove("is-edge-swiping", "is-edge-rebound");
    el.style.transform = "";
    el.style.opacity = "";
  }
  function bindEdgeBackSwipe() {
    var appEl = $("app");
    if (!appEl)
      return;
    var sx = 0, sy = 0, dx = 0, edgeSide = 0, axis = null, activeView = null;
    appEl.addEventListener("touchstart", function(e) {
      if (state.edgeBack === false || !state.subpage || overlayAnyOpen())
        return;
      if (e.touches.length !== 1)
        return;
      if (e.target && e.target.closest && e.target.closest('input[type="range"], [data-no-swipe], .crop-canvas, #csvDetailSvg'))
        return;
      var x = e.touches[0].clientX;
      var vw = window.innerWidth || document.documentElement.clientWidth || 393;
      var z = isFinite(state.uiZoom) && state.uiZoom > 0 ? state.uiZoom : 1;
      var leftZone = 44 * z;
      var rightZone = 34 * z;
      if (x <= leftZone)
        edgeSide = 1;
      else if (x >= vw - rightZone)
        edgeSide = -1;
      else
        return;
      var view = findActiveSubpageView();
      if (!view) {
        edgeSide = 0;
        return;
      }
      sx = x;
      sy = e.touches[0].clientY;
      dx = 0;
      axis = null;
      activeView = view;
    }, { passive: true });
    appEl.addEventListener("touchmove", function(e) {
      if (!activeView || !edgeSide || e.touches.length !== 1)
        return;
      if (axis === "v")
        return;
      var z = isFinite(state.uiZoom) && state.uiZoom > 0 ? state.uiZoom : 1;
      var mx = (e.touches[0].clientX - sx) / z;
      var my = (e.touches[0].clientY - sy) / z;
      if (axis === null) {
        var amx = Math.abs(mx), amy = Math.abs(my);
        if (amy > 7 && amy >= amx) {
          axis = "v";
          activeView = null;
          edgeSide = 0;
          return;
        }
        if (amx < 9 || amx < amy * 1.15)
          return;
        if (edgeSide === 1 && mx < 0 || edgeSide === -1 && mx > 0) {
          axis = "v";
          activeView = null;
          edgeSide = 0;
          return;
        }
        axis = "h";
        activeView.classList.remove("is-entering", "is-edge-rebound");
        activeView.classList.add("is-edge-swiping");
      }
      if (e.cancelable)
        e.preventDefault();
      var travel = edgeSide === 1 ? Math.max(0, mx) : Math.max(0, -mx);
      dx = travel;
      var w = activeView.clientWidth || 360;
      var prog = Math.min(1, travel / w);
      var shift = edgeSide === 1 ? travel : travel * 0.55;
      var sc = state.predBack !== false ? 1 - prog * 0.05 : 1;
      activeView.style.transform = "translate3d(" + shift.toFixed(1) + "px, 0, 0) scale(" + sc.toFixed(4) + ")";
      activeView.style.opacity = String(Math.max(0.52, 1 - prog * 0.42));
    }, { passive: false });
    function finishEdgeSwipe() {
      if (!activeView) {
        edgeSide = 0;
        axis = null;
        return;
      }
      var view = activeView;
      var moved = dx;
      var wasHoriz = axis === "h";
      activeView = null;
      edgeSide = 0;
      axis = null;
      dx = 0;
      if (!wasHoriz)
        return;
      var w = view.clientWidth || 360;
      var th = Math.min(w * 0.21, 82);
      if (moved >= th) {
        clearSubpageInlineTransform(view);
        if (typeof hooks.requestSubpageBack === "function") {
          hooks.requestSubpageBack();
        }
      } else {
        view.classList.remove("is-edge-swiping");
        view.classList.add("is-edge-rebound");
        view.style.transform = "translate3d(0, 0, 0) scale(1)";
        view.style.opacity = "1";
        setTimeout(function() {
          clearSubpageInlineTransform(view);
        }, 230);
      }
    }
    appEl.addEventListener("touchend", finishEdgeSwipe, { passive: true });
    appEl.addEventListener("touchcancel", finishEdgeSwipe, { passive: true });
  }
  (function bindNavPress() {
    var items = document.querySelectorAll(".nav-item");
    for (var i = 0;i < items.length; i++) {
      (function(btn) {
        function on() {
          btn.classList.add("is-pressed");
        }
        function off() {
          btn.classList.remove("is-pressed");
        }
        btn.addEventListener("pointerdown", on, { passive: true });
        ["pointerup", "pointercancel", "pointerleave", "blur"].forEach(function(t) {
          btn.addEventListener(t, off, { passive: true });
        });
      })(items[i]);
    }
  })();
  function tryFullscreen() {
    try {
      if (document.fullscreenElement)
        return;
      var el = document.documentElement;
      if (!el.requestFullscreen)
        return;
      var pr = el.requestFullscreen({ navigationUI: "hide" });
      if (pr && pr.catch)
        pr.catch(function() {});
    } catch (e) {}
  }
  function isResolvedDarkTheme() {
    var root = document.documentElement;
    var mode = root ? root.getAttribute("data-theme") || "auto" : "auto";
    var prefersDark = !!(typeof window !== "undefined" && window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches);
    return mode === "dark" || mode !== "light" && prefersDark;
  }
  var uiPrefsSyncTimer = 0;
  function collectUiPrefsSnapshot() {
    var out = {
      v: 3,
      uiStyle: readUiPref(UI_STYLE_KEY, "miuix"),
      themeMode: readUiPref(UI_THEME_KEY, "auto"),
      amoledDark: readUiPref("mht_amoled_dark", "0"),
      accent: readUiPref(ACCENT_KEY, TEMPO_MINT_LIGHT),
      themePreset: readUiPref(UI_THEME_PRESET_KEY, UI_THEME_PRESET_DEFAULT),
      subcardStyle: readUiPref(UI_SUBCARD_STYLE_KEY, "pearl"),
      predBack: readUiPref(UI_PRED_BACK_KEY, "1"),
      edgeBack: readUiPref(UI_EDGE_BACK_KEY, "1"),
      pageSwipeMode: readUiPref(UI_PAGE_SWIPE_KEY, "cross_lock"),
      uiZoom: readUiPref(UI_ZOOM_KEY, "100"),
      ignoreHomeWarn: readUiPref(UI_IGNORE_WARN_KEY, "0"),
      fontScaleMode: readUiPref(UI_FONT_SCALE_KEY, "system"),
      uiDensity: readUiPref(UI_DENSITY_KEY, "expert")
    };
    try {
      var fRaw = readUiPref(UI_FAVORITES_KEY, "");
      if (fRaw)
        out.favorites = JSON.parse(fRaw);
    } catch (e) {}
    try {
      var hRaw = readUiPref(UI_HOME_CONFIG_KEY, "");
      if (hRaw)
        out.homeConfig = JSON.parse(hRaw);
    } catch (e) {}
    try {
      var cRaw = readUiPref(UI_THEME_COMBOS_KEY, "");
      if (cRaw)
        out.themeCombos = JSON.parse(cRaw);
    } catch (e) {}
    return out;
  }
  function scheduleUiPrefsSync() {
    if (!hasKsu())
      return;
    if (uiPrefsSyncTimer)
      clearTimeout(uiPrefsSyncTimer);
    uiPrefsSyncTimer = setTimeout(function() {
      uiPrefsSyncTimer = 0;
      writeModuleUiPrefs(collectUiPrefsSnapshot()).catch(function() {});
    }, 350);
  }
  function applyThemeMode(mode, notify, skipSync) {
    var next = mode === "light" || mode === "dark" ? mode : "auto";
    if (next === "auto")
      document.documentElement.removeAttribute("data-theme");
    else
      document.documentElement.setAttribute("data-theme", next);
    writeUiPref(UI_THEME_KEY, next);
    var segs = document.querySelectorAll(".theme-seg-btn");
    for (var i = 0;i < segs.length; i++) {
      var on = segs[i].getAttribute("data-theme-mode") === next;
      segs[i].classList.toggle("active", on);
      segs[i].setAttribute("aria-pressed", on ? "true" : "false");
    }
    if (notify) {
      toast(next === "auto" ? "已跟随系统外观" : next === "dark" ? "已切换到暗色主题" : "已切换到亮色主题");
    }
    refreshAccentForTheme();
    syncNativeSystemBars();
    if (!skipSync)
      scheduleUiPrefsSync();
    try {
      window.dispatchEvent(new CustomEvent("mht:appearance-change"));
    } catch (e) {}
  }
  function applyAmoledDark(on, opts) {
    opts = opts || {};
    var isOn = !!on;
    writeUiPref("mht_amoled_dark", isOn ? "1" : "0");
    var root = document.documentElement;
    if (root)
      root.classList.toggle("amoled-dark", isOn);
    setSwitch("amoledDarkSwitch", isOn);
    if (typeof hooks.onAmoledApplied === "function") {
      try {
        hooks.onAmoledApplied(isOn);
      } catch (e) {}
    }
    syncNativeSystemBars();
    if (!opts.skipSync)
      scheduleUiPrefsSync();
  }
  function syncNativeSystemBars() {
    try {
      var ksu = window.ksu;
      if (!ksu || typeof ksu.syncSystemBars !== "function")
        return;
      var root = document.documentElement;
      var isDark = isResolvedDarkTheme();
      var isAmoled = root.classList.contains("amoled-dark");
      ksu.syncSystemBars(!!isDark, !!isAmoled);
    } catch (e) {}
  }
  function initTheme() {
    var saved = "auto";
    saved = readUiPref(UI_THEME_KEY, "auto");
    applyThemeMode(saved, false, true);
    try {
      if (window.matchMedia) {
        var mq = window.matchMedia("(prefers-color-scheme: dark)");
        var onScheme = function() {
          refreshAccentForTheme();
          syncNativeSystemBars();
        };
        if (mq.addEventListener)
          mq.addEventListener("change", onScheme);
        else if (mq.addListener)
          mq.addListener(onScheme);
      }
      window.addEventListener("mht:appearance-change", function() {
        syncNativeSystemBars();
      });
    } catch (e) {}
    var segs = document.querySelectorAll(".theme-seg-btn");
    for (var i = 0;i < segs.length; i++) {
      segs[i].addEventListener("click", function() {
        applyThemeMode(this.getAttribute("data-theme-mode"), true);
      });
    }
  }
  function getUiStyle() {
    var s = document.documentElement.getAttribute("data-ui-style");
    return UI_STYLE_ORDER.indexOf(s) >= 0 ? s : "miuix";
  }
  function applyUiStyle(style, notify, skipSync) {
    var next = UI_STYLE_ORDER.indexOf(style) >= 0 ? style : "miuix";
    document.documentElement.setAttribute("data-ui-style", next);
    writeUiPref(UI_STYLE_KEY, next);
    try {
      window.dispatchEvent(new Event("resize"));
    } catch (e) {}
    var segs = document.querySelectorAll(".style-seg-btn[data-ui-style]");
    for (var i = 0;i < segs.length; i++) {
      var on = segs[i].getAttribute("data-ui-style") === next;
      segs[i].classList.toggle("active", on);
      segs[i].setAttribute("aria-pressed", on ? "true" : "false");
    }
    if (notify)
      toast("界面风格：" + UI_STYLE_LABELS[next]);
    syncNativeSystemBars();
    syncBottomSafePad();
    if (!skipSync)
      scheduleUiPrefsSync();
    try {
      window.dispatchEvent(new CustomEvent("mht:appearance-change"));
    } catch (e) {}
  }
  function initUiStyle() {
    var segs = document.querySelectorAll(".style-seg-btn[data-ui-style]");
    for (var i = 0;i < segs.length; i++) {
      segs[i].addEventListener("click", function() {
        applyUiStyle(this.getAttribute("data-ui-style"), true);
      });
    }
    applyUiStyle(getUiStyle(), false, true);
  }
  function isHexColor(v) {
    return typeof v === "string" && /^#[0-9a-fA-F]{6}$/.test(v);
  }
  function hexToRgb(hex) {
    return {
      r: parseInt(hex.slice(1, 3), 16),
      g: parseInt(hex.slice(3, 5), 16),
      b: parseInt(hex.slice(5, 7), 16)
    };
  }
  function readableOn(hex) {
    var c = hexToRgb(hex);
    var lum = (0.299 * c.r + 0.587 * c.g + 0.114 * c.b) / 255;
    return lum > 0.56 ? "#0b1a1e" : "#ffffff";
  }
  function mixRgbWithWhite(hex, ratio) {
    var c = hexToRgb(hex);
    var r = Math.round(c.r * ratio + 255 * (1 - ratio));
    var g = Math.round(c.g * ratio + 255 * (1 - ratio));
    var b = Math.round(c.b * ratio + 255 * (1 - ratio));
    var toHex = function(n) {
      var s = Math.max(0, Math.min(255, n)).toString(16);
      return s.length === 1 ? "0" + s : s;
    };
    return "#" + toHex(r) + toHex(g) + toHex(b);
  }
  function syncPresetButtons(presetId) {
    var pBtns = document.querySelectorAll(".theme-preset-btn[data-theme-preset]");
    for (var i = 0;i < pBtns.length; i++) {
      var on = pBtns[i].getAttribute("data-theme-preset") === presetId;
      pBtns[i].classList.toggle("active", on);
      pBtns[i].setAttribute("aria-pressed", on ? "true" : "false");
    }
  }
  function isTempoMintHex(hex) {
    var h = String(hex || "").toLowerCase();
    return h === TEMPO_MINT_LIGHT || h === TEMPO_MINT_DARK || h === "#0b6b68" || h === "#5ce6cc";
  }
  function resolveSavedThemePreset() {
    var rawPreset = "";
    try {
      rawPreset = localStorage.getItem(UI_THEME_PRESET_KEY) || "";
    } catch (e) {}
    if (rawPreset === "tempo_mint")
      return "tempo_mint";
    if (rawPreset === "default")
      return "default";
    var rawAccent = "";
    try {
      rawAccent = (localStorage.getItem(ACCENT_KEY) || "").toLowerCase();
    } catch (e) {}
    if (rawAccent && isHexColor(rawAccent) && !isTempoMintHex(rawAccent)) {
      return "default";
    }
    return UI_THEME_PRESET_DEFAULT;
  }
  function refreshAccentForTheme() {
    var preset = resolveSavedThemePreset();
    if (preset === "tempo_mint") {
      applyThemePreset("tempo_mint", false, true);
    } else {
      applyAccent(getAccent(), false, true);
    }
  }
  function applyThemePreset(presetId, notify, skipSync) {
    var pid = presetId === "default" ? "default" : "tempo_mint";
    state.themePreset = pid;
    writeUiPref(UI_THEME_PRESET_KEY, pid);
    var root = document.documentElement;
    if (pid === "tempo_mint") {
      root.setAttribute("data-theme-preset", "tempo_mint");
      var dark = isResolvedDarkTheme();
      var effHex = dark ? TEMPO_MINT_DARK : TEMPO_MINT_LIGHT;
      var c = hexToRgb(effHex);
      root.style.setProperty("--accent-base", effHex);
      root.style.setProperty("--accent-rgb", c.r + "," + c.g + "," + c.b);
      root.style.setProperty("--md-primary", effHex);
      root.style.setProperty("--md-on-primary", dark ? "#061830" : "#ffffff");
      root.style.setProperty("--mx-on-primary", dark ? "#061830" : "#ffffff");
      writeUiPref(ACCENT_KEY, TEMPO_MINT_LIGHT);
      syncPresetButtons("tempo_mint");
      var sws = document.querySelectorAll(".accent-swatch[data-accent]");
      for (var i = 0;i < sws.length; i++) {
        var isMint = isTempoMintHex(sws[i].getAttribute("data-accent"));
        sws[i].classList.toggle("active", isMint);
        sws[i].setAttribute("aria-pressed", isMint ? "true" : "false");
      }
      var picker = $("accentColor");
      if (picker)
        picker.value = effHex;
      var hexIn = $("accentHex");
      if (hexIn && document.activeElement !== hexIn)
        hexIn.value = effHex.toUpperCase();
      var tip = $("accentTip");
      if (tip) {
        tip.textContent = "已启用默认招牌主题「萤律青」：亮色流萤晴空翡翠金（#0EA8A6）/ 深色琉璃宝蓝蝶翼（#4AE6FF），不覆盖保护语义色。";
      }
      if (notify)
        toast("已切换主题方案：萤律青");
      if (!skipSync)
        scheduleUiPrefsSync();
      try {
        window.dispatchEvent(new CustomEvent("mht:appearance-change"));
      } catch (e) {}
      return;
    }
    root.removeAttribute("data-theme-preset");
    syncPresetButtons("default");
    applyAccent(ACCENT_DEFAULT, notify, skipSync);
  }
  function applyAccent(hex, notify, skipSync) {
    var next = isHexColor(hex) ? hex.toLowerCase() : ACCENT_DEFAULT;
    var isMintHex = isTempoMintHex(next);
    if (isMintHex && !skipSync) {
      applyThemePreset("tempo_mint", notify, skipSync);
      return;
    }
    var root = document.documentElement;
    if (!isMintHex) {
      root.removeAttribute("data-theme-preset");
      state.themePreset = "default";
      writeUiPref(UI_THEME_PRESET_KEY, "default");
      syncPresetButtons(next === ACCENT_DEFAULT ? "default" : "");
    }
    var c = hexToRgb(next);
    var dark = isResolvedDarkTheme();
    var btnBgForContrast = dark ? mixRgbWithWhite(next, 0.72) : next;
    var onPrimary = readableOn(btnBgForContrast);
    root.style.setProperty("--accent-base", next);
    root.style.setProperty("--accent-rgb", c.r + "," + c.g + "," + c.b);
    root.style.setProperty("--md-primary", dark ? btnBgForContrast : next);
    root.style.setProperty("--md-on-primary", onPrimary);
    root.style.setProperty("--mx-on-primary", onPrimary);
    writeUiPref(ACCENT_KEY, next);
    var sws = document.querySelectorAll(".accent-swatch[data-accent]");
    for (var i = 0;i < sws.length; i++) {
      var on = String(sws[i].getAttribute("data-accent")).toLowerCase() === next;
      sws[i].classList.toggle("active", on);
      sws[i].setAttribute("aria-pressed", on ? "true" : "false");
    }
    var picker = $("accentColor");
    if (picker && picker.value.toLowerCase() !== next)
      picker.value = next;
    var hexIn = $("accentHex");
    if (hexIn && document.activeElement !== hexIn)
      hexIn.value = next.toUpperCase();
    var tip = $("accentTip");
    if (tip) {
      tip.textContent = next === ACCENT_DEFAULT ? "点击色块快速切换，也可用取色器或输入 #RRGGBB 自定义；当前使用默认蓝。" : "点击色块快速切换，也可用取色器或输入 #RRGGBB 自定义；当前 " + next.toUpperCase() + "。";
    }
    if (notify)
      toast("强调色已更新：" + next.toUpperCase());
    if (!skipSync)
      scheduleUiPrefsSync();
    try {
      window.dispatchEvent(new CustomEvent("mht:appearance-change"));
    } catch (e) {}
  }
  function getAccent() {
    var v = "";
    v = readUiPref(ACCENT_KEY, "");
    return isHexColor(v) ? v.toLowerCase() : ACCENT_DEFAULT;
  }
  function initAccent() {
    var sws = document.querySelectorAll(".accent-swatch[data-accent]");
    for (var i = 0;i < sws.length; i++) {
      sws[i].addEventListener("click", function() {
        var val = this.getAttribute("data-accent");
        if (isTempoMintHex(val)) {
          applyThemePreset("tempo_mint", true);
        } else {
          applyAccent(val, true);
        }
      });
    }
    var presetBtns = document.querySelectorAll(".theme-preset-btn[data-theme-preset]");
    for (var pi = 0;pi < presetBtns.length; pi++) {
      presetBtns[pi].addEventListener("click", function() {
        applyThemePreset(this.getAttribute("data-theme-preset"), true);
      });
    }
    onEl("accentApplyBtn", "click", function() {
      var hexIn = $("accentHex");
      var raw = hexIn ? String(hexIn.value || "").trim() : "";
      if (raw && raw.charAt(0) !== "#")
        raw = "#" + raw;
      if (!isHexColor(raw)) {
        toast("请输入有效的 #RRGGBB 颜色值");
        if (hexIn)
          hexIn.focus();
        return;
      }
      applyAccent(raw, true);
    });
    onEl("accentResetBtn", "click", function() {
      applyThemePreset("tempo_mint", true);
    });
    onEl("accentColor", "input", function() {
      applyAccent(this.value, false);
    });
    var hexIn = $("accentHex");
    if (hexIn) {
      hexIn.addEventListener("keydown", function(e) {
        if (e.key === "Enter") {
          e.preventDefault();
          if ($("accentApplyBtn"))
            $("accentApplyBtn").click();
        }
      });
    }
    var savedPreset = resolveSavedThemePreset();
    if (savedPreset === "tempo_mint") {
      applyThemePreset("tempo_mint", false, true);
    } else {
      syncPresetButtons(getAccent() === ACCENT_DEFAULT ? "default" : "");
      applyAccent(getAccent(), false, true);
    }
  }
  function syncViewportZoomFlags() {
    var root = typeof document !== "undefined" ? document.documentElement : null;
    if (!root || typeof root.setAttribute !== "function")
      return;
    var z = state.uiZoom && isFinite(state.uiZoom) && state.uiZoom > 0 ? state.uiZoom : 1;
    var effFont = computeEffectiveFontScale(state.fontScaleMode || "system", state.hostFontScale);
    var rawW = typeof window !== "undefined" && window.innerWidth > 0 ? window.innerWidth : root.clientWidth > 0 ? root.clientWidth : 393;
    var effW = rawW / z;
    if (effW <= 390)
      root.setAttribute("data-compact-390", "1");
    else if (typeof root.removeAttribute === "function")
      root.removeAttribute("data-compact-390");
    if (effW <= 360)
      root.setAttribute("data-compact-360", "1");
    else if (typeof root.removeAttribute === "function")
      root.removeAttribute("data-compact-360");
    root.setAttribute("data-font-scale-large", effFont >= 1.15 ? "1" : "0");
  }
  function applyFontScaleMode(mode, notify, skipSync) {
    var next = mode === "100" || mode === "115" || mode === "130" ? mode : "system";
    state.fontScaleMode = next;
    writeUiPref(UI_FONT_SCALE_KEY, next);
    var eff = computeEffectiveFontScale(next, state.hostFontScale);
    var root = document.documentElement;
    if (root) {
      root.setAttribute("data-font-scale-mode", next);
      if (root.style && typeof root.style.setProperty === "function") {
        root.style.setProperty("--ui-font-scale", String(eff));
      }
    }
    syncViewportZoomFlags();
    var btns = document.querySelectorAll(".font-scale-btn[data-font-scale]");
    for (var i = 0;i < btns.length; i++) {
      var on = btns[i].getAttribute("data-font-scale") === next;
      btns[i].classList.toggle("active", on);
      btns[i].setAttribute("aria-pressed", on ? "true" : "false");
    }
    var tip = $("fontScaleTip");
    if (tip) {
      var pct = Math.round(eff * 100);
      tip.textContent = next === "system" ? "当前跟随系统字号（实测比例 " + pct + "%，已防止 WebView 二次叠加放大）。" : "当前固定字号比例 " + pct + "%；窄屏大字下自动折行并切换单列防裁切。";
    }
    syncBottomSafePad();
    if (notify) {
      toast(next === "system" ? "字号已设为跟随系统" : "字号已设为 " + next + "%");
    }
    if (!skipSync)
      scheduleUiPrefsSync();
  }
  function initFontScale() {
    var f = getShellFeatures();
    state.hostFontScale = f && isFinite(f.hostFontScale) && f.hostFontScale > 0 ? f.hostFontScale : 1;
    var saved = readUiPref(UI_FONT_SCALE_KEY, "system");
    applyFontScaleMode(saved, false, true);
    var btns = document.querySelectorAll(".font-scale-btn[data-font-scale]");
    for (var i = 0;i < btns.length; i++) {
      btns[i].addEventListener("click", function() {
        applyFontScaleMode(this.getAttribute("data-font-scale"), true);
      });
    }
    window.__onHostFontScaleChange = function(scale) {
      var n = Number(scale);
      if (!isFinite(n) || n <= 0)
        return;
      state.hostFontScale = n;
      if (state.fontScaleMode === "system") {
        applyFontScaleMode("system", false, true);
      }
    };
  }
  function applyUiDensity(mode, notify, skipSync) {
    var next = mode === "simple" ? "simple" : "expert";
    state.uiDensity = next;
    writeUiPref(UI_DENSITY_KEY, next);
    if (document.documentElement) {
      document.documentElement.setAttribute("data-density", next);
    }
    var btns = document.querySelectorAll(".density-seg-btn[data-density]");
    for (var i = 0;i < btns.length; i++) {
      var on = btns[i].getAttribute("data-density") === next;
      btns[i].classList.toggle("active", on);
      btns[i].setAttribute("aria-pressed", on ? "true" : "false");
    }
    var tip = $("densityTip");
    if (tip) {
      tip.textContent = next === "simple" ? "简洁模式：收敛纯技术细节与长段指引，保护告警与失败回执始终保持可见。" : "专家模式（默认）：完整呈现首页四宫格遥测、功能落地总览与详细技术参数。";
    }
    if (notify) {
      toast(next === "simple" ? "已切换为简洁模式" : "已切换为专家模式");
    }
    if (!skipSync)
      scheduleUiPrefsSync();
    try {
      window.dispatchEvent(new CustomEvent("mht:density-change", { detail: { density: next } }));
    } catch (e) {}
  }
  function initDensity() {
    var saved = readUiPref(UI_DENSITY_KEY, "expert");
    applyUiDensity(saved, false, true);
    var btns = document.querySelectorAll(".density-seg-btn[data-density]");
    for (var i = 0;i < btns.length; i++) {
      btns[i].addEventListener("click", function() {
        applyUiDensity(this.getAttribute("data-density"), true);
      });
    }
  }
  function applySubcardStyle(mode, notify, skipSync) {
    var next = mode === "immersive" ? "immersive" : "pearl";
    state.subcardStyle = next;
    writeUiPref(UI_SUBCARD_STYLE_KEY, next);
    var root = document.documentElement;
    if (root) {
      if (next === "immersive")
        root.setAttribute("data-subcard-style", "immersive");
      else
        root.removeAttribute("data-subcard-style");
    }
    var btns = document.querySelectorAll(".subcard-style-btn[data-subcard-style]");
    for (var i = 0;i < btns.length; i++) {
      var on = btns[i].getAttribute("data-subcard-style") === next;
      btns[i].classList.toggle("active", on);
      btns[i].setAttribute("aria-pressed", on ? "true" : "false");
    }
    if (notify) {
      toast(next === "immersive" ? "小卡风格：沉浸融合（融入大卡渐变）" : "小卡风格：白底描边（默认）");
    }
    if (!skipSync)
      scheduleUiPrefsSync();
    try {
      window.dispatchEvent(new CustomEvent("mht:appearance-change"));
    } catch (e) {}
  }
  function initSubcardStyle() {
    var saved = readUiPref(UI_SUBCARD_STYLE_KEY, "pearl");
    applySubcardStyle(saved, false, true);
    var btns = document.querySelectorAll(".subcard-style-btn[data-subcard-style]");
    for (var i = 0;i < btns.length; i++) {
      btns[i].addEventListener("click", function() {
        applySubcardStyle(this.getAttribute("data-subcard-style"), true);
      });
    }
  }
  function syncZoomSliderRatio(pct) {
    var inp = $("uiZoomRange");
    if (!inp)
      return;
    if (String(inp.value) !== String(pct))
      inp.value = String(pct);
    var ratio = Math.max(0, Math.min(1, (pct - 75) / 50)).toFixed(4);
    inp.style.setProperty("--range-ratio", ratio);
    if (inp.parentElement && inp.parentElement.style) {
      inp.parentElement.style.setProperty("--range-ratio", ratio);
    }
  }
  function applyPredBack(on, notify, skipSync) {
    var flag = on !== false && on !== "0" && on !== 0;
    state.predBack = flag;
    writeUiPref(UI_PRED_BACK_KEY, flag ? "1" : "0");
    setSwitch("predBackSwitch", flag);
    syncNativeBackIntercept();
    if (notify)
      toast(flag ? "已开启预测性返回手势" : "已关闭预测性返回手势");
    if (!skipSync)
      scheduleUiPrefsSync();
  }
  function applyEdgeBack(on, notify, skipSync) {
    var flag = on !== false && on !== "0" && on !== 0;
    state.edgeBack = flag;
    writeUiPref(UI_EDGE_BACK_KEY, flag ? "1" : "0");
    setSwitch("edgeBackSwitch", flag);
    if (notify)
      toast(flag ? "已开启边缘横移返回手势" : "已关闭边缘横移返回手势");
    if (!skipSync)
      scheduleUiPrefsSync();
  }
  function applyPageSwipeMode(mode, notify, skipSync) {
    var next = mode === "normal" || mode === "off" ? mode : "cross_lock";
    state.pageSwipeMode = next;
    writeUiPref(UI_PAGE_SWIPE_KEY, next);
    var labelEl = $("pageSwipeModeVal");
    if (labelEl)
      labelEl.textContent = PAGE_SWIPE_LABELS[next] || "跨轴拦截";
    if (notify)
      toast("页面切换手势：" + (PAGE_SWIPE_LABELS[next] || "跨轴拦截"));
    if (!skipSync)
      scheduleUiPrefsSync();
  }
  function applyUiZoom(pctRaw, notify, skipSync) {
    var n = Math.round(Number(pctRaw) / 5) * 5;
    if (!isFinite(n) || n < 75 || n > 125)
      n = 100;
    var z = n / 100;
    state.uiZoom = z;
    writeUiPref(UI_ZOOM_KEY, String(n));
    var root = document.documentElement;
    if (root && root.style) {
      root.style.setProperty("--ui-zoom", String(z));
      root.style.zoom = n === 100 ? "" : String(z);
    }
    var valEl = $("uiZoomVal");
    if (valEl)
      valEl.textContent = n + "%";
    syncZoomSliderRatio(n);
    recalcBase();
    syncBottomSafePad();
    if (notify)
      toast("界面缩放已设为 " + n + "%");
    if (!skipSync)
      scheduleUiPrefsSync();
  }
  function applyIgnoreHomeWarn(on, notify, skipSync) {
    var flag = on === true || on === "1" || on === 1;
    state.ignoreHomeWarn = flag;
    writeUiPref(UI_IGNORE_WARN_KEY, flag ? "1" : "0");
    var root = document.documentElement;
    if (root) {
      if (flag)
        root.setAttribute("data-ignore-home-warn", "1");
      else
        root.removeAttribute("data-ignore-home-warn");
    }
    setSwitch("ignoreHomeWarnSwitch", flag);
    if (notify) {
      toast(flag ? "已隐藏主页警告横幅（诊断页仍可查看）" : "已恢复显示主页警告提示");
    }
    if (!skipSync)
      scheduleUiPrefsSync();
    try {
      window.dispatchEvent(new CustomEvent("mht:home-warn-change", { detail: { ignore: flag } }));
    } catch (e) {}
  }
  function initInteractionGestures() {
    applyPredBack(readUiPref(UI_PRED_BACK_KEY, "1") !== "0", false, true);
    applyEdgeBack(readUiPref(UI_EDGE_BACK_KEY, "1") !== "0", false, true);
    applyPageSwipeMode(readUiPref(UI_PAGE_SWIPE_KEY, "cross_lock"), false, true);
    applyUiZoom(readUiPref(UI_ZOOM_KEY, "100"), false, true);
    applyIgnoreHomeWarn(readUiPref(UI_IGNORE_WARN_KEY, "0") === "1", false, true);
    onEl("predBackSwitch", "click", function() {
      applyPredBack(!state.predBack, true);
    });
    onEl("edgeBackSwitch", "click", function() {
      applyEdgeBack(!state.edgeBack, true);
    });
    onEl("ignoreHomeWarnSwitch", "click", function() {
      applyIgnoreHomeWarn(!state.ignoreHomeWarn, true);
    });
    onEl("pageSwipeModeBtn", "click", function() {
      openOptionSheet({
        title: "页面切换手势",
        subtitle: "设置底部 5 个主页之间的左右滑动翻页方式",
        triggerId: "pageSwipeModeBtn",
        current: state.pageSwipeMode || "cross_lock",
        options: [
          { value: "cross_lock", label: "跨轴拦截", badge: "推荐", desc: "严格区分上下滚动与左右滑页，刷列表不误切页" },
          { value: "normal", label: "灵敏滑动", desc: "降低触发阈值与横向角度限制，单手轻拨即可翻页" },
          { value: "off", label: "关闭手势", desc: "禁用左右滑动翻页，仅点击底部导航栏切换" }
        ],
        onSelect: function(val) {
          applyPageSwipeMode(val, true);
        }
      });
    });
    onEl("uiZoomQuickBtn", "click", function() {
      openOptionSheet({
        title: "界面缩放",
        subtitle: "调整全局显示比例（卡片、图标与排版同步等比缩放）",
        triggerId: "uiZoomQuickBtn",
        current: String(Math.round((state.uiZoom || 1) * 100)),
        options: [
          { value: "80", label: "80%", desc: "紧凑高密度视野，一屏呈现更多卡片" },
          { value: "85", label: "85%", desc: "偏紧凑显示比例" },
          { value: "90", label: "90%", desc: "适度微缩显示比例" },
          { value: "95", label: "95%", desc: "轻微紧凑比例" },
          { value: "100", label: "100%", badge: "默认", desc: "标准原始界面比例" },
          { value: "110", label: "110%", desc: "适度放大全局界面与控件" },
          { value: "120", label: "120%", desc: "大尺寸全局界面与触控热区" }
        ],
        onSelect: function(val) {
          applyUiZoom(val, true);
        }
      });
    });
    var zoomRange = $("uiZoomRange");
    if (zoomRange) {
      zoomRange.addEventListener("input", function() {
        applyUiZoom(this.value, false, true);
      });
      zoomRange.addEventListener("change", function() {
        applyUiZoom(this.value, true, false);
      });
    }
    function findPredictiveTarget() {
      var openSheet = document.querySelector(".mx-sheet-layer.is-open .mx-sheet.is-in");
      if (openSheet)
        return openSheet;
      var openDlg = document.querySelector(".modal-backdrop:not([hidden]) .miuix-dialog, .modal-backdrop:not([hidden]) .csv-modal-sheet");
      if (openDlg)
        return openDlg;
      return findActiveSubpageView();
    }
    window.__menghuaSyncBackState = syncNativeBackIntercept;
    window.__onPredictiveBackProgress = function(progress, edge) {
      if (state.predBack === false)
        return;
      var el = findPredictiveTarget();
      if (!el)
        return;
      var p = Math.max(0, Math.min(1, Number(progress) || 0));
      var sign = Number(edge) === 1 ? -1 : 1;
      var tx = sign * p * 26;
      var sc = 1 - p * 0.055;
      el.classList.add("is-edge-swiping");
      el.style.transform = "translate3d(" + tx.toFixed(1) + "px, 0, 0) scale(" + sc.toFixed(4) + ")";
    };
    window.__onPredictiveBackCancel = function() {
      var el = findPredictiveTarget();
      if (!el)
        return;
      el.classList.remove("is-edge-swiping");
      el.classList.add("is-edge-rebound");
      el.style.transform = "";
      el.style.opacity = "";
      setTimeout(function() {
        el.classList.remove("is-edge-rebound");
      }, 220);
    };
    window.__onPredictiveBackReset = function() {
      var el = findPredictiveTarget();
      if (!el)
        return;
      clearSubpageInlineTransform(el);
    };
  }
  async function syncUiPrefsFromModule() {
    if (!hasKsu())
      return false;
    if (readUiPref(UI_PREFS_MIGRATED_KEY, "") === "1")
      return false;
    var res = await readModuleUiPrefs();
    if (!res || !res.ok)
      return false;
    writeUiPref(UI_PREFS_MIGRATED_KEY, "1");
    if (!res.exists || !res.prefs) {
      scheduleUiPrefsSync();
      return false;
    }
    var p = res.prefs;
    if (p.uiStyle === "miuix" || p.uiStyle === "material")
      applyUiStyle(p.uiStyle, false, true);
    if (p.themeMode === "auto" || p.themeMode === "light" || p.themeMode === "dark")
      applyThemeMode(p.themeMode, false, true);
    if (p.amoledDark === "1" || p.amoledDark === "0")
      applyAmoledDark(p.amoledDark === "1", { skipSync: true });
    var isLegacyDefaultOnly = (!p.v || Number(p.v) < 3) && p.themePreset === "default" && String(p.accent || "").toLowerCase() === ACCENT_DEFAULT;
    if (p.themePreset === "tempo_mint" || isLegacyDefaultOnly || isTempoMintHex(p.accent)) {
      applyThemePreset("tempo_mint", false, true);
    } else if (typeof p.accent === "string" && isHexColor(p.accent)) {
      applyAccent(p.accent, false, true);
    }
    if (p.fontScaleMode === "system" || p.fontScaleMode === "100" || p.fontScaleMode === "115" || p.fontScaleMode === "130") {
      applyFontScaleMode(p.fontScaleMode, false, true);
    }
    if (p.uiDensity === "simple" || p.uiDensity === "expert") {
      applyUiDensity(p.uiDensity, false, true);
    }
    if (p.subcardStyle === "pearl" || p.subcardStyle === "immersive") {
      applySubcardStyle(p.subcardStyle, false, true);
    }
    if (p.predBack === "1" || p.predBack === "0") {
      applyPredBack(p.predBack === "1", false, true);
    }
    if (p.edgeBack === "1" || p.edgeBack === "0") {
      applyEdgeBack(p.edgeBack === "1", false, true);
    }
    if (p.pageSwipeMode === "cross_lock" || p.pageSwipeMode === "normal" || p.pageSwipeMode === "off") {
      applyPageSwipeMode(p.pageSwipeMode, false, true);
    }
    if (p.uiZoom) {
      applyUiZoom(p.uiZoom, false, true);
    }
    if (p.ignoreHomeWarn === "1" || p.ignoreHomeWarn === "0") {
      applyIgnoreHomeWarn(p.ignoreHomeWarn === "1", false, true);
    }
    if (Array.isArray(p.favorites)) {
      writeUiPref(UI_FAVORITES_KEY, JSON.stringify(p.favorites));
      state.favorites = p.favorites;
    }
    if (p.homeConfig && typeof p.homeConfig === "object") {
      writeUiPref(UI_HOME_CONFIG_KEY, JSON.stringify(p.homeConfig));
      state.homeConfig = p.homeConfig;
    }
    if (Array.isArray(p.themeCombos)) {
      writeUiPref(UI_THEME_COMBOS_KEY, JSON.stringify(p.themeCombos));
      state.themeCombos = p.themeCombos;
    }
    return true;
  }
  function syncBottomSafePad() {
    var root = document.documentElement;
    if (!root || !root.style || typeof root.style.setProperty !== "function")
      return;
    var sb = $("saveBar");
    var sbH = 0;
    var z = state.uiZoom && isFinite(state.uiZoom) && state.uiZoom > 0 ? state.uiZoom : 1;
    if (sb && root.classList && root.classList.contains("has-save-bar")) {
      var rect = typeof sb.getBoundingClientRect === "function" ? sb.getBoundingClientRect() : null;
      var measured = rect && rect.height ? Math.ceil(rect.height) : sb.offsetHeight || 68;
      sbH = Math.max(60, Math.ceil(measured / z));
    }
    root.style.setProperty("--save-bar-h", sbH + "px");
    var kbInset = 0;
    try {
      if (typeof window !== "undefined" && window.visualViewport) {
        var vv = window.visualViewport;
        var diff = Math.round((window.innerHeight || 0) - (vv.height || 0) - (vv.offsetTop || 0));
        if (diff > 60)
          kbInset = Math.round(diff / z);
      }
    } catch (e) {}
    root.style.setProperty("--kb-inset", kbInset + "px");
  }
  function bindBottomSafePadWatchers() {
    syncBottomSafePad();
    window.addEventListener("resize", syncBottomSafePad, { passive: true });
    try {
      if (window.visualViewport) {
        window.visualViewport.addEventListener("resize", syncBottomSafePad, { passive: true });
        window.visualViewport.addEventListener("scroll", syncBottomSafePad, { passive: true });
      }
    } catch (e) {}
    document.addEventListener("focusin", function(e) {
      var t = e && e.target;
      if (!t || t.tagName !== "INPUT" && t.tagName !== "TEXTAREA")
        return;
      setTimeout(function() {
        syncBottomSafePad();
        if (typeof t.scrollIntoView === "function") {
          try {
            t.scrollIntoView({ block: "nearest", behavior: "smooth" });
          } catch (err) {}
        }
      }, 180);
    });
  }
  function createInlineNotice(level, text, action) {
    var wrap = document.createElement("div");
    wrap.className = "inline-notice inline-notice--" + (level || "info");
    wrap.setAttribute("role", level === "danger" || level === "warn" ? "alert" : "status");
    var icon = document.createElement("span");
    icon.className = "inline-notice__ico";
    icon.setAttribute("aria-hidden", "true");
    icon.textContent = level === "danger" ? "!" : level === "warn" ? "⚠" : level === "ok" ? "✓" : "i";
    var body = document.createElement("span");
    body.className = "inline-notice__text";
    body.textContent = String(text || "");
    wrap.appendChild(icon);
    wrap.appendChild(body);
    if (action && action.label && typeof action.onClick === "function") {
      var btn = document.createElement("button");
      btn.type = "button";
      btn.className = "inline-notice__btn";
      btn.textContent = action.label;
      btn.addEventListener("click", function(ev) {
        ev.stopPropagation();
        action.onClick();
      });
      wrap.appendChild(btn);
    }
    return wrap;
  }
  function setFieldError(inputOrId, msg) {
    var inp = typeof inputOrId === "string" ? $(inputOrId) : inputOrId;
    if (!inp)
      return;
    var field = inp.closest ? inp.closest(".field") : inp.parentNode;
    if (!field)
      return;
    var errEl = field.querySelector ? field.querySelector(".field-error") : null;
    var text = String(msg || "").trim();
    if (!text) {
      if (errEl)
        errEl.hidden = true;
      inp.classList && inp.classList.remove("is-invalid");
      if (typeof inp.removeAttribute === "function")
        inp.removeAttribute("aria-invalid");
      return;
    }
    if (!errEl) {
      errEl = document.createElement("small");
      errEl.className = "field-error";
      errEl.setAttribute("role", "alert");
      field.appendChild(errEl);
    }
    errEl.textContent = "!" + " " + text;
    errEl.hidden = false;
    inp.classList && inp.classList.add("is-invalid");
    if (typeof inp.setAttribute === "function")
      inp.setAttribute("aria-invalid", "true");
  }
  function setFieldDraftDiff(inputOrId, text) {
    var inp = typeof inputOrId === "string" ? $(inputOrId) : inputOrId;
    if (!inp)
      return;
    var field = inp.closest ? inp.closest(".field") : inp.parentNode;
    if (!field)
      return;
    var diffEl = field.querySelector ? field.querySelector(".field-draft-diff") : null;
    var clean = String(text || "").trim();
    if (!clean) {
      if (diffEl)
        diffEl.hidden = true;
      return;
    }
    if (!diffEl) {
      diffEl = document.createElement("small");
      diffEl.className = "field-draft-diff";
      field.appendChild(diffEl);
    }
    diffEl.textContent = clean;
    diffEl.hidden = false;
  }
  function bindBackTop() {
    var btn = $("backTopBtn");
    if (!btn)
      return;
    var THRESHOLD = 200;
    var ticking = false;
    var idleTimer = null;
    function armIdle() {
      if (idleTimer)
        clearTimeout(idleTimer);
      btn.classList.remove("is-idle");
      if (btn.classList.contains("is-visible")) {
        idleTimer = setTimeout(function() {
          btn.classList.add("is-idle");
        }, 1600);
      }
    }
    function currentPanel() {
      return $("tab-" + state.tab);
    }
    function badgeShift(p) {
      var vw = window.innerWidth || 0;
      var vh = window.innerHeight || 0;
      if (!vw || !vh || !p)
        return 0;
      var btnRect = { left: vw - 12 - 36, right: vw - 12, top: vh - 78 - 36, bottom: vh - 78 };
      var badges = p.querySelectorAll(".badge");
      for (var i = 0;i < badges.length; i++) {
        var el = badges[i];
        if (el.hidden)
          continue;
        var r = el.getBoundingClientRect();
        if (r.width <= 0 || r.height <= 0)
          continue;
        if (rectsIntersect(btnRect, { left: r.left, right: r.right, top: r.top, bottom: r.bottom }, 6)) {
          return 52;
        }
      }
      return 0;
    }
    function sync() {
      ticking = false;
      var p = currentPanel();
      var scrollTop = p ? p.scrollTop || 0 : 0;
      var maxScroll = p ? Math.max(0, (p.scrollHeight || 0) - (p.clientHeight || 0)) : 0;
      document.documentElement.classList.toggle("is-scrolled", scrollTop > 8);
      var nearBottom = maxScroll >= 110 && scrollTop >= Math.min(THRESHOLD, Math.max(76, maxScroll - 28));
      var show = scrollTop > THRESHOLD || nearBottom;
      btn.hidden = false;
      btn.classList.toggle("is-visible", show);
      btn.style.setProperty("--back-top-shift", (show ? badgeShift(p) : 0) + "px");
      if (show)
        armIdle();
      else {
        if (idleTimer) {
          clearTimeout(idleTimer);
          idleTimer = null;
        }
        btn.classList.remove("is-idle");
      }
    }
    function onScroll() {
      if (ticking)
        return;
      ticking = true;
      requestAnimationFrame(sync);
    }
    var panels = document.querySelectorAll(".tab-panel");
    for (var i = 0;i < panels.length; i++) {
      panels[i].addEventListener("scroll", onScroll, { passive: true });
    }
    btn.addEventListener("click", function() {
      var p = currentPanel();
      if (!p)
        return;
      try {
        p.scrollTo({ top: 0, behavior: "smooth" });
      } catch (e) {
        p.scrollTop = 0;
      }
    });
    state.syncBackTop = sync;
    sync();
  }
  setBridgeToast(toast);

  // webroot-src/js/sharecode.js
  var SHARE_PREFIX = "MHT1:";
  var SHARE_MAX_LEN = 1024;
  var SHARE_FIELD_RULES = {
    THERMAL_TARGET: { code: "T", kind: "int", min: 300, max: 500, label: "目标平衡温度", unit: "°C", scale: 10 },
    DERATE_FLOOR_MA: { code: "DF", kind: "int", min: 300, max: 2000, label: "温控最低电流", unit: "mA" },
    ENGAGE_MAX_TEMP: { code: "TX", kind: "int", min: 350, max: 495, label: "高温退回阈值", unit: "°C", scale: 10 },
    ENGAGE_RESUME_TEMP: { code: "TR", kind: "int", min: 300, max: 494, label: "高温恢复阈值", unit: "°C", scale: 10 },
    UFCS_CAP_MAX: { code: "C", kind: "int", min: 500, max: 13700, label: "UFCS 电流封顶", unit: "mA" },
    PPS_CAP_MAX: { code: "P", kind: "int", min: 500, max: 6000, label: "PPS 电流封顶", unit: "mA" },
    SVOOC_CAP_MAX: { code: "SV", kind: "int", min: 500, max: 12700, label: "SVOOC 电流封顶", unit: "mA" },
    SOC_CV_ONLY: { code: "SC", kind: "int", min: 0, max: 100, label: "CV_ONLY SOC 门限", unit: "%" },
    VBAT_CV_ONLY: { code: "VC", kind: "int", min: 4000, max: 4600, label: "CV_ONLY 电压门限", unit: "mV" },
    MAX_REENGAGE: { code: "MR", kind: "int", min: 0, max: 10, label: "重接管次数" },
    KP: { code: "KP", kind: "int", min: 0, max: 100, label: "比例增益 KP" },
    KI: { code: "KI", kind: "int", min: 0, max: 100, label: "积分增益 KI" },
    KD: { code: "KD", kind: "int", min: 0, max: 100, label: "微分增益 KD" },
    TERM_CURR: { code: "TI", kind: "int", min: 100, max: 3000, label: "截止电流", unit: "mA" },
    TERM_SOC: { code: "TS", kind: "int", min: 90, max: 100, label: "截止 SOC", unit: "%" },
    TERM_COUNT: { code: "TN", kind: "int", min: 1, max: 10, label: "连续确认次数" },
    FULL_HOOK_MAX_TEMP: { code: "FT", kind: "int", min: 300, max: 495, label: "满充票温度阀", unit: "°C", scale: 10 },
    LADDER_MV_MARGIN: { code: "LV", kind: "int", min: 0, max: 40, label: "阶梯抬压余量", unit: "mV" },
    RAMP_COARSE_MA: { code: "RC", kind: "int", min: 0, max: 2000, label: "粗调步长", unit: "mA" },
    RAMP_COARSE_BELOW_PCT: { code: "RP", kind: "int", min: 0, max: 100, label: "粗调启用阈值", unit: "%cap" },
    GAUGE_RATE: { code: "GR", kind: "int", min: 100, max: 1000, label: "电量计刷新", unit: "ms" },
    VOTABLE_DIV: { code: "VD", kind: "int", min: 1, max: 10, label: "Votable 写入分频" },
    UFCS_ENABLE: { code: "U", kind: "bool", label: "UFCS 协议" },
    VOOC_ENABLE: { code: "V", kind: "bool", label: "SVOOC/VOOC 协议" },
    PPS_ENABLE: { code: "PP", kind: "bool", label: "PPS 协议" },
    PPS_5A_ENABLE: { code: "PA", kind: "bool", label: "5A PPS 策略" },
    FULL_HOOK_ENABLE: { code: "FH", kind: "bool", label: "满充票拦截" },
    LADDER_HOOK_ENABLE: { code: "LH", kind: "bool", label: "阶梯末档改写" },
    TOUCH_ENABLE: { code: "TC", kind: "bool", label: "触控优化" },
    TOUCH_AUTO_SWITCH: { code: "TA", kind: "bool", label: "按应用切换采样率" },
    BRIGHT_SCREEN_CAP_ENABLE: { code: "B", kind: "bool", label: "突破亮屏限流" },
    BRIGHT_SCREEN_CAP_MAX: { code: "BM", kind: "int", min: 500, max: 13700, label: "亮屏上限", unit: "mA" },
    SCREEN_OFF_CAP_MAX: { code: "BO", kind: "int", min: 500, max: 13700, label: "息屏上限", unit: "mA" },
    TOUCH_RATE: { code: "TH", kind: "int", min: 60, max: 1000, label: "触控采样率", unit: "Hz" },
    TOUCH_RATE_GLOBAL: { code: "TG", kind: "int", min: 60, max: 1000, label: "全局触控档位", unit: "Hz" },
    MEDIA_VOLUME_STEPS: { code: "MV", kind: "media", label: "媒体音量总阶数" },
    ZRAM_ENABLE: { code: "Z", kind: "bool", label: "ZRAM" },
    ZRAM_ALGO: { code: "ZA", kind: "algo", label: "ZRAM 压缩算法" },
    ZRAM_SIZE_MB: { code: "ZS", kind: "int", min: 512, max: 32768, label: "ZRAM 容量", unit: "MB" },
    LOW_BATT_HOLD_ENABLE: { code: "LB", kind: "bool", label: "防超级省电" },
    LOW_BATT_HOLD_MODE: { code: "LM", kind: "enum", values: ["native", "dumpsys"], label: "防超级省电方式" }
  };
  var SHARE_ORDER = [
    "THERMAL_TARGET",
    "DERATE_FLOOR_MA",
    "ENGAGE_MAX_TEMP",
    "ENGAGE_RESUME_TEMP",
    "UFCS_CAP_MAX",
    "PPS_CAP_MAX",
    "SVOOC_CAP_MAX",
    "RAMP_COARSE_MA",
    "RAMP_COARSE_BELOW_PCT",
    "BRIGHT_SCREEN_CAP_ENABLE",
    "BRIGHT_SCREEN_CAP_MAX",
    "SCREEN_OFF_CAP_MAX",
    "UFCS_ENABLE",
    "VOOC_ENABLE",
    "PPS_ENABLE",
    "PPS_5A_ENABLE",
    "FULL_HOOK_ENABLE",
    "LADDER_HOOK_ENABLE",
    "TOUCH_ENABLE",
    "TOUCH_AUTO_SWITCH",
    "TOUCH_RATE",
    "TOUCH_RATE_GLOBAL",
    "MEDIA_VOLUME_STEPS",
    "ZRAM_ENABLE",
    "ZRAM_SIZE_MB",
    "ZRAM_ALGO",
    "LOW_BATT_HOLD_ENABLE",
    "LOW_BATT_HOLD_MODE",
    "SOC_CV_ONLY",
    "VBAT_CV_ONLY",
    "MAX_REENGAGE",
    "KP",
    "KI",
    "KD",
    "TERM_CURR",
    "TERM_SOC",
    "TERM_COUNT",
    "FULL_HOOK_MAX_TEMP",
    "LADDER_MV_MARGIN",
    "GAUGE_RATE",
    "VOTABLE_DIV"
  ];
  var SHARE_DEFAULTS = {
    THERMAL_TARGET: 500,
    DERATE_FLOOR_MA: 910,
    ENGAGE_MAX_TEMP: 495,
    ENGAGE_RESUME_TEMP: 480,
    UFCS_CAP_MAX: 13700,
    PPS_CAP_MAX: 5000,
    SVOOC_CAP_MAX: 9100,
    RAMP_COARSE_MA: 500,
    RAMP_COARSE_BELOW_PCT: 85,
    BRIGHT_SCREEN_CAP_ENABLE: 1,
    BRIGHT_SCREEN_CAP_MAX: 8000,
    SCREEN_OFF_CAP_MAX: 13700,
    UFCS_ENABLE: 1,
    VOOC_ENABLE: 1,
    PPS_ENABLE: 1,
    PPS_5A_ENABLE: 1,
    FULL_HOOK_ENABLE: 1,
    LADDER_HOOK_ENABLE: 1,
    TOUCH_ENABLE: 1,
    TOUCH_AUTO_SWITCH: 0,
    TOUCH_RATE: 360,
    TOUCH_RATE_GLOBAL: "",
    MEDIA_VOLUME_STEPS: 30,
    ZRAM_ENABLE: 0,
    ZRAM_SIZE_MB: 16384,
    ZRAM_ALGO: "zstd",
    LOW_BATT_HOLD_ENABLE: 0,
    LOW_BATT_HOLD_MODE: "native",
    SOC_CV_ONLY: 85,
    VBAT_CV_ONLY: 4560,
    MAX_REENGAGE: 3,
    KP: 2,
    KI: 1,
    KD: 6,
    TERM_CURR: 1100,
    TERM_SOC: 100,
    TERM_COUNT: 3,
    FULL_HOOK_MAX_TEMP: 495,
    LADDER_MV_MARGIN: 15,
    GAUGE_RATE: 1000,
    VOTABLE_DIV: 1
  };
  var SHARE_RESTRICTED_FIELDS = {
    CHARGE_ENABLE: 1,
    GAUGE_TERM_VOLTAGE: 1,
    SHUTDOWN_TERM_ENABLE: 1,
    GAUGE_SHUTDOWN_VOLTAGE: 1,
    SHUTDOWN_ENABLE: 1,
    SHUTDOWN_VOLTAGE: 1,
    SETPOINT: 1,
    PPS_SETPOINT: 1,
    FV_TARGET: 1,
    WARN_ZONE: 1,
    STOP_ZONE: 1,
    VOLT_MAX: 1,
    HARD_RED: 1,
    FAILSAFE: 1,
    FAILSAFE_HOLD_TICKS: 1,
    FAILSAFE_RECOVER_MV: 1,
    SHELL_TEMP_INJECT: 1,
    SHELL_TEMP_INJECT_VAL: 1,
    BYPASS_FORCE_BUCK: 1,
    TIMER_RESET_ENABLE: 1,
    TIMER_RESET_INTERVAL: 1,
    TIMER_RESET_SOC: 1,
    TIMER_RESET_MAX: 1,
    TIMER_RESET_PULSE_MS: 1,
    TIMER_RESET_VBAT_MARGIN: 1,
    PPS_55W_KO_ENABLE: 1,
    PPS_55W_UNLOCK: 1,
    DISPLAY_OC_RESTORE_ENABLE: 1,
    DISPLAY_OC_TARGET_HZ: 1,
    DISPLAY_OC_STEP_HZ: 1,
    DISPLAY_OC_TRIGGER: 1,
    DISPLAY_OC_DELAY_MS: 1,
    DISPLAY_OC_STEP_GAP_MS: 1,
    CHARGE_LIMIT_ENABLE: 1,
    CHARGE_LIMIT_SOC: 1,
    CHARGE_LIMIT_HYST: 1,
    CHARGE_LIMIT_MODE: 1,
    NIGHT_MODE_ENABLE: 1,
    NIGHT_START_HM: 1,
    NIGHT_END_HM: 1,
    NIGHT_THERMAL_TARGET: 1,
    NIGHT_CAP_MAX: 1,
    APP_CHARGE_ENABLE: 1,
    APP_CHARGE_GENTLE_THERMAL: 1,
    APP_CHARGE_CAP_MA: 1,
    APP_CHARGE_BYPASS_MIN_SOC: 1
  };
  var SHARE_KEY_ALIASES = {
    CAP_MAX: "UFCS_CAP_MAX"
  };
  function normalizeShareKey(key) {
    var k = String(key == null ? "" : key);
    return Object.prototype.hasOwnProperty.call(SHARE_KEY_ALIASES, k) ? SHARE_KEY_ALIASES[k] : k;
  }
  var SHARE_CODE_TO_KEY = function() {
    var m = {};
    var ks = Object.keys(SHARE_FIELD_RULES);
    for (var i = 0;i < ks.length; i++)
      m[SHARE_FIELD_RULES[ks[i]].code] = ks[i];
    return m;
  }();
  function isShareKey(key) {
    var k = normalizeShareKey(key);
    return typeof key === "string" && Object.prototype.hasOwnProperty.call(SHARE_FIELD_RULES, k);
  }
  function formatScaledBound(v) {
    var n = Number(v);
    var ip = Math.floor(n / 10);
    var dec = n - ip * 10;
    return ip + "." + dec;
  }
  function shareKeyByCode(code) {
    return typeof code === "string" && Object.prototype.hasOwnProperty.call(SHARE_CODE_TO_KEY, code) ? SHARE_CODE_TO_KEY[code] : "";
  }
  function validateShareValue(key, value) {
    key = normalizeShareKey(key);
    if (!isShareKey(key))
      return { ok: false, error: "字段不在白名单" };
    var rule = SHARE_FIELD_RULES[key];
    if (rule.kind === "bool") {
      if (value !== 0 && value !== 1)
        return { ok: false, error: "需为 0 或 1" };
      return { ok: true, value };
    }
    if (rule.kind === "int" || rule.kind === "media") {
      if (typeof value !== "number" || !isFinite(value) || Math.floor(value) !== value) {
        return { ok: false, error: "需为整数" };
      }
      if (rule.kind === "media") {
        if (!(value === 0 || value >= 5 && value <= 100)) {
          return { ok: false, error: "需为 0 或 5–100" };
        }
      } else if (value < rule.min || value > rule.max) {
        var rangeText = rule.scale === 10 ? formatScaledBound(rule.min) + "–" + formatScaledBound(rule.max) + (rule.unit || "") : rule.min + "–" + rule.max;
        return { ok: false, error: "超出范围 " + rangeText };
      }
      return { ok: true, value };
    }
    if (rule.kind === "enum") {
      if (typeof value !== "string" || rule.values.indexOf(value) < 0) {
        return { ok: false, error: "需为 " + rule.values.join(" / ") };
      }
      return { ok: true, value };
    }
    if (rule.kind === "algo") {
      if (typeof value !== "string" || !/^[A-Za-z0-9_-]{1,24}$/.test(value)) {
        return { ok: false, error: "仅允许字母/数字/_/-，最长 24" };
      }
      return { ok: true, value };
    }
    return { ok: false, error: "未知字段类型" };
  }
  function normalizeCurrent(key, raw) {
    var rule = SHARE_FIELD_RULES[key];
    if (!rule)
      return;
    if (raw === undefined || raw === null || raw === "")
      return;
    if (rule.kind === "bool" || rule.kind === "int" || rule.kind === "media") {
      var n = Number(raw);
      return isFinite(n) ? n : undefined;
    }
    return String(raw);
  }
  function collectShareValues(cfg) {
    var out = {};
    var keys = Object.keys(SHARE_FIELD_RULES);
    for (var i = 0;i < keys.length; i++) {
      var key = keys[i];
      if (!cfg)
        continue;
      var raw = cfg["CFG_" + key];
      if ((raw === undefined || raw === null || raw === "") && key === "UFCS_CAP_MAX") {
        raw = cfg.CFG_CAP_MAX;
      }
      if (raw === undefined || raw === null || raw === "")
        continue;
      var rule = SHARE_FIELD_RULES[key];
      var v;
      if (rule.kind === "bool" || rule.kind === "int" || rule.kind === "media")
        v = Number(raw);
      else
        v = String(raw);
      var r = validateShareValue(key, v);
      if (r.ok)
        out[key] = r.value;
    }
    return out;
  }
  function encodeFieldValue(key, value) {
    var rule = SHARE_FIELD_RULES[key];
    if (!rule)
      return "";
    if (rule.kind === "bool")
      return rule.code + (value ? "1" : "0");
    if (rule.kind === "enum")
      return rule.code + (value === "dumpsys" ? "2" : "1");
    if (rule.kind === "algo")
      return rule.code + "=" + value;
    var n = Number(value);
    if (rule.scale === 10) {
      var ip = Math.floor(n / 10);
      var dec = n - ip * 10;
      return rule.code + ip + (dec ? "." + dec : "");
    }
    return rule.code + String(n);
  }
  function collectEncodedEntries(values) {
    var src = values || {};
    var entries = [];
    var i, k, r;
    for (i = 0;i < SHARE_ORDER.length; i++) {
      k = SHARE_ORDER[i];
      if (!Object.prototype.hasOwnProperty.call(src, k))
        continue;
      r = validateShareValue(k, src[k]);
      if (!r.ok)
        continue;
      if (r.value === SHARE_DEFAULTS[k])
        continue;
      entries.push({ key: k, value: r.value });
    }
    if (!entries.length) {
      var fb = ["THERMAL_TARGET", "UFCS_CAP_MAX", "PPS_CAP_MAX", "BRIGHT_SCREEN_CAP_ENABLE"];
      for (i = 0;i < fb.length; i++) {
        k = fb[i];
        var v = Object.prototype.hasOwnProperty.call(src, k) ? src[k] : SHARE_DEFAULTS[k];
        r = validateShareValue(k, v);
        entries.push({ key: k, value: r.ok ? r.value : SHARE_DEFAULTS[k] });
      }
    }
    return entries;
  }
  function encodeShareValues(values) {
    var entries = collectEncodedEntries(values);
    var parts = [];
    for (var i = 0;i < entries.length; i++) {
      parts.push(encodeFieldValue(entries[i].key, entries[i].value));
    }
    return SHARE_PREFIX + parts.join(",");
  }
  function summarizeShareValues(values) {
    var entries = collectEncodedEntries(values);
    var out = [];
    for (var i = 0;i < entries.length; i++) {
      var k = entries[i].key;
      var rule = SHARE_FIELD_RULES[k];
      out.push({
        key: k,
        code: rule.code,
        label: rule.label,
        value: entries[i].value,
        text: formatShareValue(k, entries[i].value)
      });
    }
    return out;
  }
  function effValue(cfg, values, key) {
    if (Object.prototype.hasOwnProperty.call(values, key))
      return Number(values[key]);
    if (!cfg)
      return;
    var raw = cfg["CFG_" + key];
    if (raw === undefined || raw === null || raw === "")
      return;
    var n = Number(raw);
    return isFinite(n) ? n : undefined;
  }
  function validateCrossKeys(cfg, values) {
    var u = effValue(cfg, values, "UFCS_ENABLE");
    var v = effValue(cfg, values, "VOOC_ENABLE");
    var p = effValue(cfg, values, "PPS_ENABLE");
    if (u === 0 && v === 0 && p === 0)
      return "UFCS / VOOC / PPS 不能同时关闭";
    var mx = effValue(cfg, values, "ENGAGE_MAX_TEMP");
    var rs = effValue(cfg, values, "ENGAGE_RESUME_TEMP");
    if (mx !== undefined && rs !== undefined && rs >= mx)
      return "恢复阈值必须小于高温退回阈值";
    var lad = effValue(cfg, values, "LADDER_HOOK_ENABLE");
    var pps = effValue(cfg, values, "PPS_SETPOINT");
    if (lad === 0 && pps !== undefined && pps > 4490)
      return "阶梯钩子关闭时 PPS_SETPOINT 需 ≤4490mV";
    return "";
  }
  function shareFieldError(key, msg) {
    var rule = SHARE_FIELD_RULES[key];
    return (rule ? rule.label + " (" + rule.code + ")" : key) + "：" + msg;
  }
  function parseShareNumber(key, raw) {
    var rule = SHARE_FIELD_RULES[key];
    if (rule.scale === 10) {
      if (!/^\d{2}(?:\.\d)?$/.test(raw)) {
        return { ok: false, error: shareFieldError(key, "温度需为 2 位整数或 1 位小数（如 45 / 45.5）") };
      }
      var dot = raw.indexOf(".");
      var ip = parseInt(dot >= 0 ? raw.slice(0, dot) : raw, 10);
      var dec = dot >= 0 ? parseInt(raw.slice(dot + 1), 10) : 0;
      var val = ip * 10 + dec;
      var vr = validateShareValue(key, val);
      if (!vr.ok)
        return { ok: false, error: shareFieldError(key, vr.error) };
      return { ok: true, value: val };
    }
    if (!/^\d+$/.test(raw))
      return { ok: false, error: shareFieldError(key, "需为整数") };
    var n = parseInt(raw, 10);
    var r = validateShareValue(key, n);
    if (!r.ok)
      return { ok: false, error: shareFieldError(key, r.error) };
    return { ok: true, value: n };
  }
  function decodeCodeValue(key, raw) {
    var rule = SHARE_FIELD_RULES[key];
    if (rule.kind === "bool") {
      if (raw !== "0" && raw !== "1")
        return { ok: false, error: shareFieldError(key, "需为 0 或 1") };
      return { ok: true, value: raw === "1" ? 1 : 0 };
    }
    if (rule.kind === "enum") {
      if (raw === "1")
        return { ok: true, value: "native" };
      if (raw === "2")
        return { ok: true, value: "dumpsys" };
      return { ok: false, error: shareFieldError(key, "仅支持 1=原生策略 / 2=电量伪装") };
    }
    if (rule.kind === "algo") {
      var ar = validateShareValue(key, raw);
      if (!ar.ok)
        return { ok: false, error: shareFieldError(key, ar.error) };
      return { ok: true, value: raw };
    }
    return parseShareNumber(key, raw);
  }
  function parseSegment(seg) {
    var m = /^([A-Z]{1,3})=?([A-Za-z0-9_.-]+)$/.exec(seg);
    if (m) {
      var ck = shareKeyByCode(m[1]);
      if (ck) {
        var dr = decodeCodeValue(ck, m[2]);
        if (!dr.ok)
          return { kind: "error", error: dr.error };
        return { kind: "value", key: ck, value: dr.value };
      }
    }
    m = /^([A-Z][A-Z0-9_]*)=([A-Za-z0-9_.-]+)$/.exec(seg);
    if (m) {
      var fk = normalizeShareKey(m[1]);
      if (isShareKey(fk)) {
        var fr = decodeCodeValue(fk, m[2]);
        if (!fr.ok)
          return { kind: "error", error: fr.error };
        return { kind: "value", key: fk, value: fr.value };
      }
      if (Object.prototype.hasOwnProperty.call(SHARE_RESTRICTED_FIELDS, fk)) {
        return { kind: "ignored", key: fk, reason: "受限字段，已忽略" };
      }
      return { kind: "ignored", key: fk, reason: "未知字段，已忽略" };
    }
    if (/^[A-Z]{1,3}[A-Za-z0-9_-]*$/.test(seg)) {
      return { kind: "ignored", key: seg, reason: "未知字段，已忽略" };
    }
    return { kind: "error", error: "分享码片段无效：" + seg };
  }
  function parseShareCode(text, cfg) {
    var s = String(text == null ? "" : text).trim();
    if (!s)
      return { ok: false, error: "请粘贴配置分享码" };
    if (s.length > SHARE_MAX_LEN)
      return { ok: false, error: "分享码过长（上限 " + SHARE_MAX_LEN + " 字符）" };
    if (s.indexOf(SHARE_PREFIX) !== 0)
      return { ok: false, error: "分享码前缀无效（需以 " + SHARE_PREFIX + " 开头）" };
    var body = s.slice(SHARE_PREFIX.length);
    if (!body)
      return { ok: false, error: "分享码内容为空" };
    if (/[\s;`$|&<>()'"\\]/.test(body))
      return { ok: false, error: "分享码包含空格或非法字符" };
    if (!/^[A-Za-z0-9_,.=-]+$/.test(body))
      return { ok: false, error: "分享码包含非法字符" };
    var segs = body.split(",");
    var values = {};
    var ignored = [];
    var ignoredSeen = {};
    var seen = {};
    for (var i = 0;i < segs.length; i++) {
      var seg = segs[i];
      if (!seg)
        return { ok: false, error: "分享码包含空片段" };
      var pr = parseSegment(seg);
      if (pr.kind === "error")
        return { ok: false, error: pr.error };
      if (pr.kind === "ignored") {
        if (!Object.prototype.hasOwnProperty.call(ignoredSeen, pr.key)) {
          ignoredSeen[pr.key] = 1;
          ignored.push({ key: pr.key, reason: pr.reason });
        }
        continue;
      }
      if (Object.prototype.hasOwnProperty.call(seen, pr.key)) {
        return { ok: false, error: "重复字段：" + shareFieldError(pr.key, "已出现多次") };
      }
      seen[pr.key] = 1;
      values[pr.key] = pr.value;
    }
    if (!Object.keys(values).length)
      return { ok: false, error: "分享码不包含可导入的白名单字段" };
    var crossErr = validateCrossKeys(cfg, values);
    if (crossErr)
      return { ok: false, error: crossErr };
    var changes = [];
    var vkeys = Object.keys(values).sort();
    for (var j = 0;j < vkeys.length; j++) {
      var key = vkeys[j];
      var cur = cfg ? cfg["CFG_" + key] : undefined;
      var curNorm = normalizeCurrent(key, cur);
      if (curNorm !== values[key]) {
        changes.push({ key, from: curNorm, to: values[key] });
      }
    }
    var pairs = [];
    for (var n = 0;n < changes.length; n++) {
      pairs.push(changes[n].key + "=" + changes[n].to);
    }
    return { ok: true, values, changes, ignored, pairs };
  }
  function formatShareValue(key, value) {
    var rule = SHARE_FIELD_RULES[key];
    if (!rule)
      return String(value);
    if (rule.kind === "bool")
      return value ? "开" : "关";
    if (rule.kind === "enum") {
      if (value === "native")
        return "原生策略";
      if (value === "dumpsys")
        return "电量伪装";
      return String(value);
    }
    if (value === undefined || value === null || value === "")
      return "—";
    if (rule.scale === 10) {
      var n = Number(value);
      var ip = Math.floor(n / 10);
      var dec = n - ip * 10;
      return ip + (dec ? "." + dec : ".0") + (rule.unit || "");
    }
    return String(value) + (rule.unit || "");
  }

  // webroot-src/js/presets.js
  var PRESET_FIELDS = [
    "THERMAL_TARGET",
    "DERATE_FLOOR_MA",
    "UFCS_CAP_MAX",
    "PPS_CAP_MAX",
    "SVOOC_CAP_MAX",
    "RAMP_COARSE_MA",
    "RAMP_COARSE_BELOW_PCT",
    "BRIGHT_SCREEN_CAP_ENABLE",
    "BRIGHT_SCREEN_CAP_MAX",
    "SCREEN_OFF_CAP_MAX"
  ];
  var PRESETS = [
    {
      id: "daily",
      name: "日常均衡",
      tag: "默认",
      desc: "平衡充电速度与机身温度，常规温控目标与平滑斜坡",
      values: {
        THERMAL_TARGET: 500,
        DERATE_FLOOR_MA: 910,
        UFCS_CAP_MAX: 13700,
        PPS_CAP_MAX: 5000,
        SVOOC_CAP_MAX: 9100,
        RAMP_COARSE_MA: 500,
        RAMP_COARSE_BELOW_PCT: 85,
        BRIGHT_SCREEN_CAP_ENABLE: 1,
        BRIGHT_SCREEN_CAP_MAX: 8000,
        SCREEN_OFF_CAP_MAX: 13700
      }
    },
    {
      id: "turbo",
      name: "极速快充",
      tag: "应急",
      desc: "在安全红线内适度放宽温控目标与电流上限，缩短 0–80% 时间",
      values: {
        THERMAL_TARGET: 500,
        DERATE_FLOOR_MA: 910,
        UFCS_CAP_MAX: 13700,
        PPS_CAP_MAX: 5000,
        SVOOC_CAP_MAX: 1e4,
        RAMP_COARSE_MA: 700,
        RAMP_COARSE_BELOW_PCT: 90,
        BRIGHT_SCREEN_CAP_ENABLE: 1,
        BRIGHT_SCREEN_CAP_MAX: 1e4,
        SCREEN_OFF_CAP_MAX: 13700
      }
    },
    {
      id: "gentle",
      name: "低温护电池",
      tag: "护电池",
      desc: "收紧温控目标与最大充电电流，降低电芯高热损耗",
      values: {
        THERMAL_TARGET: 410,
        DERATE_FLOOR_MA: 910,
        UFCS_CAP_MAX: 8000,
        PPS_CAP_MAX: 4000,
        SVOOC_CAP_MAX: 6000,
        RAMP_COARSE_MA: 300,
        RAMP_COARSE_BELOW_PCT: 80,
        BRIGHT_SCREEN_CAP_ENABLE: 1,
        BRIGHT_SCREEN_CAP_MAX: 4500,
        SCREEN_OFF_CAP_MAX: 13700
      }
    },
    {
      id: "gaming",
      name: "边玩边充",
      tag: "游戏",
      desc: "开启温和亮屏快充上限并配合偏低温控目标，兼顾控温与保电",
      values: {
        THERMAL_TARGET: 390,
        DERATE_FLOOR_MA: 910,
        UFCS_CAP_MAX: 12000,
        PPS_CAP_MAX: 4500,
        SVOOC_CAP_MAX: 7000,
        RAMP_COARSE_MA: 400,
        RAMP_COARSE_BELOW_PCT: 85,
        BRIGHT_SCREEN_CAP_ENABLE: 1,
        BRIGHT_SCREEN_CAP_MAX: 3500,
        SCREEN_OFF_CAP_MAX: 13700
      }
    }
  ];
  function presetById(id) {
    for (var i = 0;i < PRESETS.length; i++) {
      if (PRESETS[i].id === id)
        return PRESETS[i];
    }
    return null;
  }
  function presetCfgRaw(cfg, key) {
    var raw = cfg ? cfg["CFG_" + key] : undefined;
    if ((raw === undefined || raw === null || raw === "") && key === "UFCS_CAP_MAX" && cfg) {
      raw = cfg.CFG_CAP_MAX;
    }
    return raw;
  }
  function matchPreset(cfg) {
    if (!cfg)
      return null;
    for (var i = 0;i < PRESETS.length; i++) {
      var p = PRESETS[i];
      var ok = true;
      for (var j = 0;j < PRESET_FIELDS.length; j++) {
        var key = PRESET_FIELDS[j];
        var raw = presetCfgRaw(cfg, key);
        if (raw === undefined || raw === null || raw === "") {
          ok = false;
          break;
        }
        if (Number(raw) !== p.values[key]) {
          ok = false;
          break;
        }
      }
      if (ok)
        return p;
    }
    return null;
  }
  function buildPresetChanges(preset, cfg) {
    var changes = [];
    if (!preset || !cfg)
      return { changes, pairs: [] };
    for (var i = 0;i < PRESET_FIELDS.length; i++) {
      var key = PRESET_FIELDS[i];
      var raw = presetCfgRaw(cfg, key);
      var cur = raw === undefined || raw === null || raw === "" ? undefined : Number(raw);
      if (cur !== preset.values[key]) {
        changes.push({ key, from: cur, to: preset.values[key] });
      }
    }
    var pairs = [];
    for (var j = 0;j < changes.length; j++) {
      pairs.push(changes[j].key + "=" + changes[j].to);
    }
    return { changes, pairs };
  }
  function validatePreset(preset) {
    if (!preset || !preset.values)
      return { ok: false, error: "预设定义缺失" };
    for (var i = 0;i < PRESET_FIELDS.length; i++) {
      var key = PRESET_FIELDS[i];
      if (!Object.prototype.hasOwnProperty.call(preset.values, key)) {
        return { ok: false, error: "缺少字段 " + key };
      }
      var r = validateShareValue(key, preset.values[key]);
      if (!r.ok)
        return { ok: false, error: key + ": " + r.error };
    }
    return { ok: true, error: "" };
  }

  // webroot-src/js/touch.js
  var iconLoadQueue = [];
  var iconLoadRaf = 0;
  var appSearchSeq = 0;
  function insertLoadNotice(box, key, level, msg, retry) {
    if (!box)
      return;
    var old = box.querySelector('[data-load-err-for="' + key + '"]');
    if (old && old.parentNode)
      old.parentNode.removeChild(old);
    var notice = createInlineNotice(level || "danger", msg, {
      label: "重试",
      onClick: retry || function() {}
    });
    notice.setAttribute("data-load-err-for", key);
    box.insertBefore(notice, box.firstChild);
  }
  function clearLoadNotice(box, key) {
    if (!box)
      return;
    var old = box.querySelector('[data-load-err-for="' + key + '"]');
    if (old && old.parentNode)
      old.parentNode.removeChild(old);
  }
  function flushIconLoadQueue() {
    iconLoadRaf = 0;
    var batch = 6;
    while (batch > 0 && iconLoadQueue.length > 0) {
      batch--;
      var task = iconLoadQueue.shift();
      if (!task || !task.slot || !task.slot.isConnected)
        continue;
      var uri = getShellAppIcon(task.pkg);
      if (uri && uri.indexOf("data:image/") === 0) {
        task.slot.textContent = "";
        var img = document.createElement("img");
        img.className = "app-picker-icon";
        img.alt = "";
        img.decoding = "async";
        img.src = uri;
        task.slot.appendChild(img);
        task.slot.classList.add("has-img");
      }
    }
    if (iconLoadQueue.length > 0) {
      iconLoadRaf = requestAnimationFrame(flushIconLoadQueue);
    }
  }
  function attachAppIconSlot(hostRow, pkg, label) {
    if (!hostRow || !pkg)
      return null;
    var f = getShellFeatures();
    if (!f || !f.appIcons)
      return null;
    var slot = document.createElement("span");
    slot.className = "app-icon-slot";
    slot.setAttribute("aria-hidden", "true");
    var seed = String(label || pkg.split(".").pop() || "?").trim();
    slot.textContent = seed ? seed.slice(0, 1).toUpperCase() : "?";
    hostRow.appendChild(slot);
    iconLoadQueue.push({ slot, pkg });
    if (!iconLoadRaf) {
      iconLoadRaf = requestAnimationFrame(flushIconLoadQueue);
    }
    return slot;
  }
  function setEmptyTip(box, text) {
    if (!box)
      return;
    box.textContent = "";
    var tip = document.createElement("div");
    tip.className = "sess-empty";
    tip.textContent = text;
    box.appendChild(tip);
  }
  function renderTouchRate(rate, available, enabled, observedRate) {
    var group = $("touchRateGroup");
    if (!group)
      return;
    var isPreset = rate === 120 || rate === 240 || rate === 360;
    var showCustom = state.touchCustomOpen || !isPreset;
    var btns = group.querySelectorAll("[data-touch-rate]");
    for (var i = 0;i < btns.length; i++) {
      var v = btns[i].getAttribute("data-touch-rate");
      var active = v === "custom" ? showCustom : !showCustom && Number(v) === rate;
      btns[i].classList.toggle("active", active);
      btns[i].setAttribute("aria-pressed", active ? "true" : "false");
      btns[i].disabled = !available;
    }
    var row = $("touchCustomRow");
    if (row)
      row.hidden = !showCustom;
    var input = $("inTouchRate");
    if (input) {
      input.disabled = !available;
      if (document.activeElement !== input)
        input.value = String(rate);
    }
    var applyBtn = $("touchRateApplyBtn");
    if (applyBtn)
      applyBtn.disabled = !available;
    var target = $("touchRateTarget");
    if (target)
      target.textContent = enabled ? rate + "Hz" : rate + "Hz（未启用）";
    var cur = $("touchRateCurrent");
    if (cur) {
      var obs = observedRate === undefined || observedRate === null || observedRate === "" ? rate : num(observedRate, rate);
      var appliedOk = !state.status || state.status.TOUCH_APPLIED !== "0";
      if (!available)
        cur.textContent = "未检测到 touchHidlTest";
      else if (!enabled)
        cur.textContent = obs + "Hz（已关闭）";
      else
        cur.textContent = obs + "Hz" + (appliedOk ? "" : "（下发未完成）");
    }
  }
  function renderTouchAuto(d) {
    var on = d.CFG_TOUCH_AUTO_SWITCH === "1";
    setSwitch("touchAutoSwitch", on);
    var g = num(d.CFG_TOUCH_RATE_GLOBAL, num(d.CFG_TOUCH_RATE, 360));
    var cur = $("touchGlobalCurrent");
    if (cur)
      cur.textContent = on ? "全局目标 " + g + "Hz" : "未启用";
    var grp = $("touchGlobalGroup");
    if (grp) {
      var btns = grp.querySelectorAll("[data-touch-global]");
      for (var i = 0;i < btns.length; i++) {
        var v = num(btns[i].getAttribute("data-touch-global"), 0);
        btns[i].classList.toggle("active", v === g);
      }
      grp.style.opacity = on ? "" : "0.5";
    }
    renderTouchRulesVisibility(on);
    updateTouchAutoState(on, num(state.touchRuleCount, 0), g);
  }
  function updateTouchAutoState(on, ruleCount, globalRate) {
    var el = $("touchAutoState");
    if (!el)
      return;
    if (!on) {
      el.textContent = "关闭";
      el.className = "touch-auto-state off";
      return;
    }
    var parts = ["自动"];
    if (ruleCount > 0)
      parts.push(ruleCount + " 条规则");
    parts.push(globalRate + "Hz");
    el.textContent = parts.join(" · ");
    el.className = "touch-auto-state on";
  }
  function renderTouchRulesVisibility(autoOn) {
    var blk = $("touchRulesBlock");
    if (!blk)
      return;
    blk.style.opacity = autoOn ? "" : "0.55";
    blk.style.pointerEvents = autoOn ? "" : "none";
  }
  function renderTouchRules(kv) {
    var list = $("touchRulesList");
    var cnt = $("touchRulesCount");
    if (!list)
      return;
    var n = num(kv.RULE_COUNT, 0);
    state.touchRuleCount = n;
    if (cnt)
      cnt.textContent = n > 0 ? n + " 条" : "暂无";
    if (state.status) {
      updateTouchAutoState(state.status.CFG_TOUCH_AUTO_SWITCH === "1", n, num(state.status.CFG_TOUCH_RATE_GLOBAL, num(state.status.CFG_TOUCH_RATE, 360)));
    }
    list.textContent = "";
    if (n === 0) {
      var p = document.createElement("p");
      p.className = "touch-tip";
      p.textContent = "暂无规则。点下方「选择应用」挑选（常见应用自动带名称，其他显示包名）。";
      list.appendChild(p);
      return;
    }
    for (var i = 1;i <= n; i++) {
      var pkg = kv["RULE_" + i + "_PKG"] || "";
      var rate = kv["RULE_" + i + "_RATE"] || "";
      if (!pkg)
        continue;
      var itemWrap = document.createElement("div");
      itemWrap.className = "touch-rule-item";
      itemWrap.setAttribute("data-rule-pkg", pkg);
      var row = document.createElement("div");
      row.className = "touch-rule-row";
      var mainBtn = document.createElement("button");
      mainBtn.type = "button";
      mainBtn.className = "touch-rule-main";
      var _al = typeof appLabel === "function" ? appLabel(pkg) : "";
      mainBtn.setAttribute("aria-label", "编辑 " + (_al || pkg) + " 采样率（当前 " + rate + "Hz）");
      var textBox = document.createElement("span");
      textBox.className = "touch-rule-text";
      var titleEl = document.createElement("span");
      titleEl.className = "touch-rule-name";
      titleEl.textContent = _al || pkg;
      textBox.appendChild(titleEl);
      if (_al) {
        var pkgEl = document.createElement("span");
        pkgEl.className = "touch-rule-pkg";
        pkgEl.textContent = pkg;
        textBox.appendChild(pkgEl);
      }
      var badge = document.createElement("span");
      badge.className = "touch-rule-rate";
      badge.textContent = rate + "Hz";
      attachAppIconSlot(mainBtn, pkg, _al);
      mainBtn.appendChild(textBox);
      mainBtn.appendChild(badge);
      (function(p, r) {
        mainBtn.addEventListener("click", function() {
          openRuleEdit(p, r);
        });
      })(pkg, rate);
      var del = document.createElement("button");
      del.type = "button";
      del.className = "touch-rule-del";
      del.textContent = "删除";
      del.setAttribute("data-rule-del", pkg);
      del.setAttribute("aria-label", "删除 " + (_al || pkg) + " 触控规则");
      row.appendChild(mainBtn);
      row.appendChild(del);
      itemWrap.appendChild(row);
      var errMsg = state.touchDelErrors && state.touchDelErrors[pkg];
      if (errMsg) {
        var errNotice = createInlineNotice("danger", "删除失败，规则仍保留：" + errMsg, {
          label: "重试",
          onClick: function() {}
        });
        errNotice.classList.add("touch-rule-error");
        var rBtn = errNotice.querySelector(".inline-notice__btn");
        if (rBtn)
          rBtn.setAttribute("data-rule-del-retry", pkg);
        itemWrap.appendChild(errNotice);
      }
      list.appendChild(itemWrap);
    }
  }
  function setTouchRuleDeleteError(pkg, msg) {
    if (!pkg)
      return;
    if (!state.touchDelErrors)
      state.touchDelErrors = {};
    state.touchDelErrors[pkg] = String(msg || "操作未成功");
  }
  function clearTouchRuleDeleteError(pkg) {
    if (!pkg || !state.touchDelErrors)
      return;
    delete state.touchDelErrors[pkg];
  }
  function updateTouchSelectedPreview(pkg, label) {
    var el = $("touchRuleSelectedName");
    if (!el)
      return;
    var nm = String(label || "").trim();
    if (!nm && pkg)
      nm = appLabel(pkg);
    state.touchSelectedName = nm;
    if (nm && pkg) {
      el.textContent = "已选应用：" + nm + "（" + pkg + "）";
      el.hidden = false;
    } else {
      el.textContent = "";
      el.hidden = true;
    }
  }
  async function loadTouchRules() {
    try {
      var res = await execAsync(sh("touch_rules list"));
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        var list = $("touchRulesList");
        insertLoadNotice(list, "touchRules", "danger", "读取触控规则失败：" + formatCmdError(res, kv, "读取失败") + "（原列表已保留）", function() {
          loadTouchRules();
        });
        return null;
      }
      renderTouchRules(kv);
      return kv;
    } catch (e) {
      var list2 = $("touchRulesList");
      insertLoadNotice(list2, "touchRules", "danger", "读取触控规则异常（原列表已保留）", function() {
        loadTouchRules();
      });
      return null;
    }
  }
  function isForeignAliasLabel(pkg, label) {
    if (!label)
      return false;
    for (var other in APP_ALIAS) {
      if (!APP_ALIAS.hasOwnProperty(other) || other === pkg)
        continue;
      if (APP_ALIAS[other] === label)
        return true;
    }
    return false;
  }
  function appLabel(pkg) {
    if (!pkg)
      return "";
    var saved = state.appNames && state.appNames[pkg];
    var builtin = APP_ALIAS[pkg] || "";
    if (saved) {
      if (builtin && saved !== builtin && isForeignAliasLabel(pkg, saved)) {
        return builtin;
      }
      return saved;
    }
    return builtin;
  }
  async function loadAppNames() {
    try {
      var res = await execAsync(sh("touch_names list"));
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        state.appNamesFailed = true;
        insertLoadNotice($("touchRulesList"), "appNames", "warn", "应用名称读取失败，已保留现有名称（规则列表不受影响）", function() {
          loadAppNames();
        });
        state.appNames = state.appNames || {};
        return state.appNames;
      }
      var n = num(kv.NAME_COUNT, 0);
      var map = {};
      for (var i = 1;i <= n; i++) {
        var p = kv["NAME_" + i + "_PKG"] || "";
        var v = kv["NAME_" + i + "_VAL"] || "";
        if (p)
          map[p] = v;
      }
      state.appNames = map;
      state.appNamesFailed = false;
      clearLoadNotice($("touchRulesList"), "appNames");
      return map;
    } catch (e) {
      state.appNamesFailed = true;
      insertLoadNotice($("touchRulesList"), "appNames", "warn", "应用名称读取异常，已保留现有名称（规则列表不受影响）", function() {
        loadAppNames();
      });
      state.appNames = state.appNames || {};
      return state.appNames;
    }
  }
  async function rememberAppName(pkg, name) {
    pkg = String(pkg || "").replace(/[\r\n]+/g, "").trim();
    name = String(name || "").replace(/[\r\n]+/g, "").trim();
    if (!pkg || !name)
      return;
    if (state.appNames && state.appNames[pkg] === name)
      return;
    try {
      await execAsync(sh("touch_names setname " + shQuote(pkg) + " " + shQuote(name)));
      if (!state.appNames)
        state.appNames = {};
      state.appNames[pkg] = name;
    } catch (e) {}
  }
  async function fetchApps(keyword) {
    var kw = String(keyword || "").trim();
    var query = kw;
    if (kw) {
      var aliases = aliasMatch(kw);
      if (aliases.length) {
        query = [kw].concat(aliases.slice(0, 32)).join("|");
      }
    }
    var cmd = query ? "touch_apps " + shQuote(query) + " 80" : "touch_apps";
    var res = await execAsync(sh(cmd));
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      throw new Error(formatCmdError(res, kv, "搜索应用失败"));
    }
    var n = num(kv.APP_COUNT, 0);
    var out = [];
    for (var i = 1;i <= n; i++) {
      var raw = String(kv["APP_" + i] || "").replace(/[\r\n]+/g, "");
      if (!raw)
        continue;
      var seg = raw.split("|");
      var pkg = String(seg[0] || "").replace(/[\r\n]+/g, "").trim();
      if (!pkg)
        continue;
      var label = String(seg[1] || "").replace(/[\r\n]+/g, "").trim();
      out.push({ pkg, label, sys: (seg[2] || "3").trim() === "1" });
    }
    return out;
  }
  function aliasMatch(kw) {
    var out = [];
    if (!kw)
      return out;
    var k = kw.toLowerCase();
    var seen = {};
    for (var pkg in APP_ALIAS) {
      if (!APP_ALIAS.hasOwnProperty(pkg))
        continue;
      if (APP_ALIAS[pkg].toLowerCase().indexOf(k) >= 0) {
        seen[pkg] = 1;
        out.push(pkg);
      }
    }
    if (state.appNames) {
      for (var sp in state.appNames) {
        if (!state.appNames.hasOwnProperty(sp) || seen[sp])
          continue;
        var sv = appLabel(sp);
        if (sv && sv.toLowerCase().indexOf(k) >= 0) {
          seen[sp] = 1;
          out.push(sp);
        }
      }
    }
    return out;
  }
  var APP_PICK_TARGET = "inTouchRulePkg";
  var APP_PICK_CB = null;
  function renderAppRows(list, keyword) {
    var box = $("appPickerList");
    if (!box)
      return;
    box.textContent = "";
    var kw = String(keyword || "").trim().toLowerCase();
    var aliasSet = {};
    var aliases = aliasMatch(kw);
    for (var ai = 0;ai < aliases.length; ai++)
      aliasSet[aliases[ai]] = 1;
    var seen = {};
    var front = [];
    var rest = [];
    for (var j = 0;j < list.length; j++) {
      var it = list[j];
      var pk = typeof it === "string" ? it : it.pkg;
      if (!pk || seen[pk])
        continue;
      seen[pk] = 1;
      var rowItem = { pkg: pk, label: typeof it === "string" ? "" : it.label || "", sys: typeof it === "string" ? false : !!it.sys };
      if (aliasSet[pk])
        front.push(rowItem);
      else
        rest.push(rowItem);
    }
    var merged = front.concat(rest);
    if (!merged.length) {
      var e = document.createElement("div");
      e.className = "sess-empty";
      e.textContent = kw ? "没有匹配的应用" : "没有可用的应用";
      box.appendChild(e);
      return;
    }
    for (var k = 0;k < merged.length; k++) {
      var item = merged[k];
      var p = item.pkg;
      var labelText = item.label || appLabel(p);
      var row = document.createElement("button");
      row.type = "button";
      row.className = "app-picker-item";
      row.setAttribute("data-pkg", p);
      if (labelText)
        row.setAttribute("aria-label", labelText + "（" + p + "）");
      var nm = document.createElement("span");
      nm.className = "app-picker-name";
      nm.textContent = labelText || p.split(".").pop();
      var pg = document.createElement("span");
      pg.className = "app-picker-pkg";
      pg.textContent = p;
      attachAppIconSlot(row, p, labelText);
      row.appendChild(nm);
      row.appendChild(pg);
      (function(pkg, initialLabel) {
        row.addEventListener("click", function() {
          var inp = $(APP_PICK_TARGET);
          if (inp)
            inp.value = pkg;
          var known = initialLabel || appLabel(pkg);
          if (known)
            rememberAppName(pkg, known);
          if (APP_PICK_TARGET === "inTouchRulePkg") {
            updateTouchSelectedPreview(pkg, known);
          }
          var cb = APP_PICK_CB;
          APP_PICK_CB = null;
          if (cb) {
            closeAppPickerQuiet();
            try {
              cb(pkg, known);
            } catch (e) {}
          } else {
            closeAppPicker();
          }
          toast("已选择：" + (known ? known + "（" + pkg + "）" : pkg));
        });
      })(p, labelText);
      box.appendChild(row);
    }
  }
  function doAppSearch(kw) {
    var box = $("appPickerList");
    var mySeq = ++appSearchSeq;
    setEmptyTip(box, "搜索中…");
    fetchApps(kw).then(function(list) {
      if (mySeq !== appSearchSeq)
        return;
      renderAppRows(list, kw);
    }).catch(function(e) {
      if (mySeq !== appSearchSeq)
        return;
      var msg = e && e.message ? e.message : "搜索应用失败";
      var hasRows = !!(box && box.querySelector(".app-picker-item"));
      if (!hasRows)
        setEmptyTip(box, msg);
      insertLoadNotice(box, "appSearch", "danger", msg + (hasRows ? "（已保留上次结果）" : ""), function() {
        doAppSearch($("appPickerSearch") ? $("appPickerSearch").value : "");
      });
    });
  }
  function openAppPicker(targetId, onPick) {
    APP_PICK_TARGET = typeof targetId === "string" && targetId ? targetId : "inTouchRulePkg";
    APP_PICK_CB = typeof onPick === "function" ? onPick : null;
    var layer = $("appPickerSheet");
    if (!layer)
      return;
    var sheet = layer.querySelector(".mx-sheet");
    if (!sheet)
      return;
    var box = $("appPickerList");
    setEmptyTip(box, "加载中…");
    var inp = $("appPickerSearch");
    if (inp)
      inp.value = "";
    var wasHidden = layer.hidden;
    layer.classList.remove("is-open");
    sheet.classList.remove("is-in", "is-out");
    layer.hidden = false;
    if (wasHidden)
      layerBackPush("appPicker");
    if (typeof syncScrollLock === "function")
      syncScrollLock();
    pushModalFocus(layer);
    var started = false;
    function anim() {
      if (started)
        return;
      started = true;
      layer.classList.add("is-open");
      sheet.classList.add("is-in");
    }
    requestAnimationFrame(function() {
      requestAnimationFrame(anim);
    });
    setTimeout(anim, 32);
    doAppSearch("");
  }
  function closeAppPicker() {
    var layer = $("appPickerSheet");
    if (!layer || layer.hidden)
      return;
    if (layerBackRequestClose("appPicker"))
      return;
    APP_PICK_CB = null;
    var sheet = layer.querySelector(".mx-sheet");
    if (sheet) {
      sheet.classList.remove("is-in");
      sheet.classList.add("is-out");
    }
    layer.classList.remove("is-open");
    setTimeout(function() {
      layer.hidden = true;
      if (sheet)
        sheet.classList.remove("is-out");
      popModalFocus(layer);
      if (typeof syncScrollLock === "function")
        syncScrollLock();
    }, 240);
  }
  function closeAppPickerQuiet() {
    var layer = $("appPickerSheet");
    if (!layer || layer.hidden)
      return;
    layerBackDropQuiet("appPicker");
    var sheet = layer.querySelector(".mx-sheet");
    layer.hidden = true;
    layer.classList.remove("is-open");
    if (sheet)
      sheet.classList.remove("is-in", "is-out");
    popModalFocus(layer);
    syncScrollLock();
  }
  var RULE_EDIT = { pkg: "", rate: 0 };
  function openRuleEdit(pkg, rate) {
    RULE_EDIT.pkg = pkg;
    RULE_EDIT.rate = num(rate, 120);
    var layer = $("ruleEditSheet");
    if (!layer)
      return;
    var sheet = layer.querySelector(".mx-sheet");
    if (!sheet)
      return;
    var t = $("ruleEditTitle");
    if (t)
      t.textContent = "修改采样率";
    var p = $("ruleEditPkg");
    if (p)
      p.textContent = (appLabel(pkg) ? appLabel(pkg) + " · " : "") + pkg;
    var grp = $("ruleEditRates");
    if (grp) {
      grp.textContent = "";
      var opts = [120, 180, 240, 300, 360];
      for (var i = 0;i < opts.length; i++) {
        (function(v) {
          var b = document.createElement("button");
          b.type = "button";
          b.className = "chip-btn" + (v === RULE_EDIT.rate ? " active" : "");
          b.textContent = v + "Hz";
          b.addEventListener("click", function() {
            RULE_EDIT.rate = v;
            var all = grp.querySelectorAll(".chip-btn");
            for (var k = 0;k < all.length; k++)
              all[k].classList.toggle("active", all[k] === b);
          });
          grp.appendChild(b);
        })(opts[i]);
      }
    }
    var wasHidden = layer.hidden;
    layer.classList.remove("is-open");
    sheet.classList.remove("is-in", "is-out");
    layer.hidden = false;
    if (wasHidden)
      layerBackPush("ruleEdit");
    if (typeof syncScrollLock === "function")
      syncScrollLock();
    pushModalFocus(layer);
    var started = false;
    function anim2() {
      if (started)
        return;
      started = true;
      layer.classList.add("is-open");
      sheet.classList.add("is-in");
    }
    requestAnimationFrame(function() {
      requestAnimationFrame(anim2);
    });
    setTimeout(anim2, 32);
  }
  function closeRuleEdit() {
    var layer = $("ruleEditSheet");
    if (!layer || layer.hidden)
      return;
    if (layerBackRequestClose("ruleEdit"))
      return;
    var sheet = layer.querySelector(".mx-sheet");
    if (sheet) {
      sheet.classList.remove("is-in");
      sheet.classList.add("is-out");
    }
    layer.classList.remove("is-open");
    setTimeout(function() {
      layer.hidden = true;
      if (sheet)
        sheet.classList.remove("is-out");
      popModalFocus(layer);
      if (typeof syncScrollLock === "function")
        syncScrollLock();
    }, 240);
  }

  // webroot-src/js/tuning.js
  var FORM_LIMITS = {
    UFCS_CAP_MAX: { min: 500, max: 13700 },
    PPS_CAP_MAX: { min: 500, max: 6000 },
    SVOOC_CAP_MAX: { min: 500, max: 12700 },
    ENGAGE_MAX_TEMP: { min: 350, max: 495 },
    ENGAGE_RESUME_TEMP: { min: 300, max: 494 },
    FULL_HOOK_MAX_TEMP: { min: 300, max: 495 },
    GAUGE_SHUTDOWN_VOLTAGE: { min: 2600, max: 3100 },
    GAUGE_TERM_VOLTAGE: { min: 2600, max: 3100 },
    SHELL_TEMP_INJECT_VAL: { min: 350, max: 450 },
    DISPLAY_OC_DELAY_MS: { min: 200, max: 3000 },
    DISPLAY_OC_STEP_GAP_MS: { min: 50, max: 1000 },
    CHARGE_LIMIT_SOC: { min: 70, max: 95 },
    CHARGE_LIMIT_HYST: { min: 1, max: 10 },
    NIGHT_THERMAL_TARGET: { min: 300, max: 500 },
    NIGHT_CAP_MAX: { min: 0, max: 9100 },
    NIGHT_HOLD_SOC: { min: 0, max: 95 },
    APP_CHARGE_GENTLE_THERMAL: { min: 300, max: 500 },
    APP_CHARGE_CAP_MA: { min: 1000, max: 9100 },
    APP_CHARGE_BYPASS_MIN_SOC: { min: 10, max: 90 },
    PD_WIRED_ICL_MA: { min: 1000, max: 3000 },
    PD_WIRED_FCC_MA: { min: 1000, max: 4500 },
    CSV_MAX_FILES: { min: 10, max: 500 },
    LOG_BUDGET_MB: { min: 5, max: 200 }
  };
  function readNumInput(id, label, scale, confKey) {
    var el = $(id);
    if (!el)
      return null;
    var failField = function(msg) {
      setFieldError(el, msg);
      toast(msg);
      try {
        el.scrollIntoView({ block: "center", behavior: "smooth" });
      } catch (e) {}
      try {
        el.focus();
      } catch (e2) {}
      return null;
    };
    var raw = String(el.value || "").trim();
    if (!raw)
      return failField("请填写有效数值: " + label);
    var n = Number(raw);
    if (!isFinite(n))
      return failField("数值格式无效: " + label);
    var val = Math.round(n * (scale || 1));
    if (!isFinite(val) || val < 0 || val > 1e9)
      return failField("数值超出允许范围: " + label);
    if (confKey === "NIGHT_HOLD_SOC") {
      var hyEl = $("inChargeLimitHyst");
      var hyRaw = hyEl ? String(hyEl.value || "").trim() : "";
      var hyNum = hyRaw !== "" ? Number(hyRaw) : Number(state.status && state.status.CFG_CHARGE_LIMIT_HYST);
      if (!isFinite(hyNum))
        hyNum = 3;
      var nhErr = nightHoldSocError(n, hyNum);
      if (nhErr)
        return failField(nhErr);
      setFieldError(el, "");
      return val;
    }
    var lim = confKey && FORM_LIMITS[confKey];
    if (lim) {
      if (val < lim.min || val > lim.max) {
        var rangeTxt = scale === 10 ? (lim.min / 10).toFixed(1) + "–" + (lim.max / 10).toFixed(1) + "°C" : lim.min + "–" + lim.max;
        return failField(label + " 超出允许范围 (" + rangeTxt + ")");
      }
      setFieldError(el, "");
      return val;
    }
    var mn = el.min !== "" ? Number(el.min) : NaN;
    var mx = el.max !== "" ? Number(el.max) : NaN;
    if (isFinite(mn) && n < mn)
      return failField(label + " 不能小于 " + el.min);
    if (isFinite(mx) && n > mx)
      return failField(label + " 不能大于 " + el.max);
    setFieldError(el, "");
    return val;
  }
  function syncFsRecoverMax(warnMv) {
    var fsEl = $("inFsRecover");
    if (!fsEl)
      return;
    var w = num(warnMv, 4500);
    if (w < 4200 || w > 4580)
      w = 4500;
    fsEl.max = String(w);
  }
  function fmtZramSize(mb) {
    var v = num(mb, 0) / 1024;
    if (!isFinite(v) || v <= 0)
      return "—";
    return (v >= 10 ? (Math.round(v * 10) / 10).toFixed(v % 1 ? 1 : 0) : v.toFixed(1)) + "G";
  }
  function renderVolumeControls(d) {
    var cfg = Math.round(num(d.CFG_MEDIA_VOLUME_STEPS, 30));
    var active = Math.round(num(d.MEDIA_VOLUME_ACTIVE, 0));
    var managed = d.MEDIA_VOLUME_PROP_MANAGED === "1";
    var presets = [0, 30, 50];
    var isPreset = presets.indexOf(cfg) >= 0;
    var showCustom = state.volumeCustomOpen || !isPreset && cfg !== 0;
    if (showCustom)
      state.volumeCustomOpen = true;
    var volPending = volumePendingState(cfg, active, managed);
    var volName = cfg === 0 ? "原厂" : cfg === 30 ? "适中" : cfg === 50 ? "均衡" : cfg + " 阶";
    var btns = $("volumeStepsGroup") ? $("volumeStepsGroup").querySelectorAll(".chip-btn") : [];
    for (var i = 0;i < btns.length; i++) {
      var v = btns[i].getAttribute("data-vol-steps");
      var on = v === "custom" ? showCustom : !showCustom && String(cfg) === v;
      btns[i].classList.toggle("active", on);
      btns[i].setAttribute("aria-pressed", on ? "true" : "false");
    }
    if ($("volumeCustomRow"))
      $("volumeCustomRow").hidden = !showCustom;
    var inVol = $("inVolumeSteps");
    if (inVol && document.activeElement !== inVol && showCustom && !(inVol.dataset && inVol.dataset.userEdited)) {
      inVol.value = cfg >= 5 ? String(cfg) : "";
    }
    if ($("volumeCurrent")) {
      $("volumeCurrent").textContent = active > 0 ? "当前系统 " + active + " 阶" : "当前系统未知";
    }
    if ($("volumePill")) {
      var pill = $("volumePill");
      pill.className = "badge";
      if (cfg === 0) {
        if (volPending) {
          pill.className = "badge warn";
          pill.textContent = "待重启恢复原厂 · 当前 " + active + " 阶";
        } else {
          pill.textContent = "原厂";
        }
      } else if (!volPending && active === cfg && managed) {
        pill.textContent = volName + " · 已生效";
      } else if (active > 0) {
        pill.className = "badge warn";
        pill.textContent = "待重启 · 当前 " + active + " 阶";
      } else {
        pill.className = "badge warn";
        pill.textContent = volName + " · 待重启";
      }
    }
    if ($("volumeTip")) {
      if (cfg === 0) {
        $("volumeTip").textContent = volPending ? "已保存恢复原厂（移除模块 system.prop），重启后生效；当前系统仍为 " + active + " 阶。" : "当前为原厂：不做修改（不写 system.prop），沿用系统默认 15 阶；选择下方档位即由模块接管。";
      } else if (!volPending && active === cfg && managed) {
        $("volumeTip").textContent = "已生效：" + (cfg === 30 || cfg === 50 ? volName + "（" + cfg + " 阶）" : "总档位 " + cfg) + "，系统属性 ro.config.media_vol_steps=" + (cfg - 1) + "。修改后需重启才会切换。";
      } else {
        $("volumeTip").textContent = "已保存为 " + (cfg === 30 || cfg === 50 ? volName + "（" + cfg + " 阶）" : cfg + " 阶") + "（写入属性值 " + (cfg - 1) + "），重启后生效；当前系统仍为 " + (active > 0 ? active + " 阶" : "未知") + "。";
      }
    }
  }
  function renderZramControls(d) {
    var en = d.CFG_ZRAM_ENABLE === "1";
    var supported = d.ZRAM_SUPPORTED === "1";
    var size = Math.round(num(d.CFG_ZRAM_SIZE_MB, 16384));
    var active = d.ZRAM_ACTIVE === "1";
    var managed = d.ZRAM_MANAGED === "1";
    var activeMb = Math.round(num(d.ZRAM_SIZE_ACTIVE_MB, 0));
    var activeAlgo = String(d.ZRAM_ALGO_ACTIVE || "");
    var cfgAlgo = String(d.CFG_ZRAM_ALGO || "zstd");
    var presets = [10240, 12288, 16384, 20480, 24576];
    var isPreset = presets.indexOf(size) >= 0;
    setSwitch("zramSwitch", en);
    if ($("zramSwitch"))
      $("zramSwitch").disabled = !supported;
    if (!isPreset)
      state.zramCustomOpen = true;
    if ($("zramCustomRow"))
      $("zramCustomRow").hidden = !state.zramCustomOpen;
    var inSize = $("inZramSize");
    if (inSize && document.activeElement !== inSize && state.zramCustomOpen) {
      inSize.value = size >= 256 ? String(size) : "";
    }
    var btns = $("zramSizeGroup") ? $("zramSizeGroup").querySelectorAll(".chip-btn") : [];
    for (var i = 0;i < btns.length; i++) {
      var v = btns[i].getAttribute("data-zram-mb");
      var on = v === "custom" ? !isPreset : String(size) === v;
      btns[i].classList.toggle("active", on);
    }
    if ($("zramSizeCurrent")) {
      $("zramSizeCurrent").textContent = size + " MB · " + fmtZramSize(size);
    }
    if ($("zramNodePill")) {
      var np = $("zramNodePill");
      np.className = "node-pill";
      if (!supported) {
        np.classList.add("offline");
        np.textContent = "内核不支持";
      } else if (!en) {
        np.classList.add("offline");
        np.textContent = "已关闭";
      } else if (active && managed) {
        np.classList.add("ok");
        np.textContent = "运行中";
      } else {
        np.classList.add("warn");
        np.textContent = "等待应用";
      }
    }
    if ($("zramPill")) {
      var zp = $("zramPill");
      zp.className = "badge";
      if (!supported) {
        zp.textContent = "不可用";
      } else if (!en) {
        zp.textContent = active ? "未接管 · 当前 " + fmtZramSize(activeMb) : "已关闭";
      } else if (active && managed) {
        zp.textContent = fmtZramSize(activeMb) + " · " + (activeAlgo || "—");
      } else {
        zp.textContent = "已启用 · 待应用";
      }
    }
    var algos = String(d.ZRAM_AVAILABLE_ALGOS || "").trim().split(/\s+/).filter(Boolean);
    var uniqAlgos = [];
    var seenAlgo = {};
    for (var ai = 0;ai < algos.length; ai++) {
      if (!algos[ai] || seenAlgo[algos[ai]])
        continue;
      seenAlgo[algos[ai]] = 1;
      uniqAlgos.push(algos[ai]);
    }
    if ($("zramAlgoValue"))
      $("zramAlgoValue").textContent = cfgAlgo || "—";
    if ($("zramAlgoSummary")) {
      var algoSummary = uniqAlgos.length ? "支持 " + uniqAlgos.length + " 种" + (activeAlgo ? " · 当前运行 " + activeAlgo : "") : "来自本机内核支持列表";
      $("zramAlgoSummary").textContent = algoSummary;
    }
    var extConflict = d.ZRAM_LZ4KDS_CONFLICT === "1";
    var extId = String(d.ZRAM_LZ4KDS_EXT_ID || "").trim();
    var bState = zramLz4kdsState(d);
    var badge = $("zramLz4kdsBadge");
    if (badge) {
      var badgeOn = d.ZRAM_LZ4KDS_DETECTED === "1" || d.ZRAM_LZ4KDS_BUILTIN_ENABLED === "1";
      badge.hidden = !badgeOn;
      if (badgeOn) {
        badge.textContent = extConflict ? "外部模块 " + (extId || "lz4kds") : d.ZRAM_LZ4KDS_BUILTIN_ENABLED === "1" ? "内置 LZ4KDS 侧载" : "lz4kds 已检测";
      }
    }
    var warn = $("zramLz4kdsWarn");
    if (warn) {
      warn.hidden = !extConflict;
      if (extConflict) {
        var wt = $("zramLz4kdsWarnText");
        if (wt)
          wt.textContent = "检测到外部独立模块 " + (extId || "lz4kds") + " 正在接管 ZRAM，梦华萤律已自动让渡（不双加载）。";
        var disableBtn = $("zramDisableToolBtn");
        if (disableBtn)
          disableBtn.hidden = !extId;
      }
    }
    var bPill = $("zramBuiltinState");
    if (bPill) {
      bPill.className = "node-pill";
      if (bState.tone && bState.tone !== "offline")
        bPill.classList.add(bState.tone);
      bPill.textContent = bState.label;
    }
    var bHint = $("zramBuiltinHint");
    if (bHint) {
      bHint.textContent = bState.key === "unsupported" ? "当前环境不支持内置 LZ4KDS 侧载：" + (bState.reason || "条件不满足") + "，请使用本机内核原厂算法。" : bState.key === "pending" ? "已自动写入 preinit，重启后生效；切回原厂算法或关闭 ZRAM 总开关会自动清理并重启还原原厂。" : bState.key === "active" ? "内置 LZ4KDS 内核侧载运行中；容量与算法调整会自动联动 preinit，关闭或切原厂算法自动清理。" : "本机已通过 6 项软门禁：开启 ZRAM 并选择 lz4kds / lz4kd 即可自动启用侧载（需重启生效）。";
    }
    var metrics = $("zramMetrics");
    if (metrics) {
      var ratioTxt = formatZramRatio(d.ZRAM_MM_ORIG_BYTES, d.ZRAM_MM_COMPR_BYTES);
      var usedTxt = formatMiB(d.ZRAM_MM_MEM_USED_BYTES);
      var savedTxt = formatMiB(d.ZRAM_SDDC_SAVED_BYTES);
      var codec = String(d.ZRAM_LZ4KDS_SELFTEST_CODEC == null ? "" : d.ZRAM_LZ4KDS_SELFTEST_CODEC).trim();
      var io = String(d.ZRAM_LZ4KDS_SELFTEST_IO == null ? "" : d.ZRAM_LZ4KDS_SELFTEST_IO).trim();
      var holders = String(d.ZRAM_LZ4KDS_DOWNSTREAM_HOLDERS || "").trim();
      var holderList = holders ? holders.split(",").map(function(s) {
        return s.trim();
      }).filter(Boolean) : [];
      var hasSddc = d.ZRAM_SDDC_PRESENT === "1" || savedTxt !== "—" || codec !== "" || io !== "" || holderList.length > 0 || d.ZRAM_LZ4KDS_DOWNSTREAM_OK === "1";
      metrics.hidden = !supported && ratioTxt === "—" && usedTxt === "—";
      if ($("zramRatio"))
        $("zramRatio").textContent = ratioTxt;
      if ($("zramUsed"))
        $("zramUsed").textContent = usedTxt;
      var sddcBox = $("zramSddcMetrics");
      if (sddcBox)
        sddcBox.hidden = !hasSddc;
      if (hasSddc) {
        if ($("zramSddcSaved"))
          $("zramSddcSaved").textContent = savedTxt;
        if ($("zramSddcDetail"))
          $("zramSddcDetail").textContent = "别名 " + Math.round(num(d.ZRAM_SDDC_ALIASES, 0)) + " · 增量 " + Math.round(num(d.ZRAM_SDDC_DELTAS, 0)) + " · 失败 " + Math.round(num(d.ZRAM_SDDC_DECODE_FAIL, 0));
        var stEl = $("zramSelftest");
        if (stEl) {
          var cs = zramSelftestItemState(codec);
          var is = zramSelftestItemState(io);
          var stMode = zramSelftestState(codec, io);
          var fmtPart = function(stCode, rawVal) {
            if (stCode === "ok")
              return "通过";
            if (stCode === "unrun")
              return "未执行";
            return "失败 " + (rawVal || "?");
          };
          if (cs === "ok" && is === "ok") {
            stEl.textContent = "通过 (0/0)";
          } else if (cs === "unrun" && is === "unrun") {
            stEl.textContent = "未执行";
          } else if (stMode === "bad") {
            stEl.textContent = "异常（编解码" + fmtPart(cs, codec) + " / I/O " + fmtPart(is, io) + "）";
          } else {
            stEl.textContent = "部分完成（编解码" + fmtPart(cs, codec) + " / I/O " + fmtPart(is, io) + "）";
          }
          stEl.classList.toggle("is-bad", stMode === "bad");
        }
        if ($("zramDownstream")) {
          var dsOk = d.ZRAM_LZ4KDS_DOWNSTREAM_OK === "1";
          $("zramDownstream").textContent = (dsOk ? "正常" : "未就绪") + (holderList.length ? "（" + holderList.length + " 模块）" : "");
        }
        if ($("zramHoldersRow")) {
          $("zramHoldersRow").hidden = holderList.length === 0;
        }
        if ($("zramDownstreamHolders") && holderList.length > 0) {
          $("zramDownstreamHolders").textContent = holderList.join(" · ");
        }
      }
      if ($("zramNodegradeTip")) {
        $("zramNodegradeTip").hidden = !/^(y|1)$/i.test(String(d.ZRAM_LZ4KDS_NODEGRADE || "").trim());
      }
    }
    if ($("zramAlgoTip")) {
      if (!supported) {
        $("zramAlgoTip").textContent = "未检测到 zram0 或内核未启用 ZRAM，无法读取压缩算法列表。";
      } else {
        var listTxt = algos.length ? algos.join(" · ") : "读取失败";
        var runTxt = active ? "当前运行 " + (activeAlgo || "—") + " / " + fmtZramSize(activeMb) : "当前未挂载 swap";
        $("zramAlgoTip").textContent = "本机内核支持：" + listTxt + "；" + runTxt + "。配置值不可用时会自动回退。";
      }
    }
  }
  function renderProtoPreset(d) {
    var cur = String(d.PROTO_PRESET_ACTIVE || "auto");
    if ($("protoPresetValue"))
      $("protoPresetValue").textContent = protoPresetLabel(cur);
    var pill = $("protoPresetPill");
    if (pill) {
      pill.className = "node-pill";
      if (cur === "auto") {
        pill.classList.add("offline");
        pill.textContent = "自动";
      } else {
        pill.classList.add("warn");
        pill.textContent = "仅本次";
      }
    }
    if ($("protoPresetHint")) {
      $("protoPresetHint").textContent = cur === "auto" ? "自动协商全部已启用协议；选择后仅本次生效，拔线 4s 自动还原，不写入配置。" : "当前仅限 " + protoPresetLabel(cur) + " · 仅本次生效 · 拔线 4s 自动还原（不写入配置）";
    }
  }
  function renderChargeLimitControls(d) {
    var on = d.CFG_CHARGE_LIMIT_ENABLE === "1";
    setSwitch("chargeLimitSwitch", on);
    var mode = d.CFG_CHARGE_LIMIT_MODE === "suspend" ? "suspend" : "plc_or_suspend";
    if ($("chargeLimitModeValue")) {
      $("chargeLimitModeValue").textContent = mode === "suspend" ? "直接安全停充" : "优先 PLC 旁路";
    }
    var tempOn = d.TEMP_FULL_ONCE_ACTIVE === "1";
    var btn = $("tempFullBtn");
    if (btn)
      btn.textContent = tempOn ? "取消本次临时充满" : "本次临时充满 100%";
    if ($("tempFullState")) {
      $("tempFullState").textContent = tempOn ? "生效中 · 拔线自动还原" : "未启用";
      $("tempFullState").className = "node-pill " + (tempOn ? "ok" : "offline");
    }
    if ($("chargeLimitHint")) {
      var limInfo = effectiveChargeLimitInfo(d);
      var limSocShown = limInfo.soc > 0 ? limInfo.soc : Math.round(num(d.CFG_CHARGE_LIMIT_SOC, 85));
      var isHoldingNight = d.NIGHT_HOLD_ACTIVE === "1" || (d.CTL_PHASE === "charge_limit" || d.CHARGE_LIMIT_ACT_MODE === "suspend_mmi" || d.CHARGE_LIMIT_ACT_MODE === "plc_passthrough") && limInfo.source === "night_hold";
      $("chargeLimitHint").textContent = "停充阈值 " + limSocShown + "%，回差 " + Math.round(num(d.CFG_CHARGE_LIMIT_HYST, 3)) + "%；" + (isHoldingNight ? "当前夜间暂缓停充：已达 " + limSocShown + "% 保护线（至 " + String(d.CFG_NIGHT_END_HM || "07:00") + " 自动放开充满 · 非故障）" : d.CHARGE_LIMIT_ACT_MODE === "suspend_mmi" ? "当前停充中（已达您设定的 " + limSocShown + "% 停充保护线，非故障）" : d.CHARGE_LIMIT_ACT_MODE === "plc_passthrough" ? "当前 PLC 旁路让渡" : limInfo.source === "night_hold" ? "当前未触发停充（夜间充至 " + limSocShown + "% 时暂缓）" : "当前未触发停充") + "。临时充满不改配置，拔线自动还原。";
    }
  }
  var nightHoldGroupBound = false;
  var NIGHT_HOLD_PRESETS = [0, 75, 80, 85, 90];
  function syncNightHoldChips() {
    var group = $("nightHoldGroup");
    var el = $("inNightHoldSoc");
    if (!group || !el)
      return;
    var raw = String(el.value || "").trim();
    var v = raw === "" ? NaN : Number(raw);
    var btns = group.querySelectorAll("[data-night-hold]");
    for (var i = 0;i < btns.length; i++) {
      var key = btns[i].getAttribute("data-night-hold");
      var on = key === "custom" ? !isFinite(v) || NIGHT_HOLD_PRESETS.indexOf(Math.round(v)) < 0 : isFinite(v) && Math.round(v) === Number(key);
      btns[i].classList.toggle("active", on);
      btns[i].setAttribute("aria-pressed", on ? "true" : "false");
    }
  }
  function bindNightHoldGroupOnce() {
    if (nightHoldGroupBound)
      return;
    var group = $("nightHoldGroup");
    if (!group)
      return;
    nightHoldGroupBound = true;
    group.addEventListener("click", function(e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-night-hold]") : null;
      if (!btn || !group.contains(btn))
        return;
      var key = btn.getAttribute("data-night-hold");
      var inp = $("inNightHoldSoc");
      if (!inp)
        return;
      if (key === "custom") {
        try {
          inp.focus();
          inp.select();
        } catch (e2) {}
        return;
      }
      var vv = Number(key);
      if (!isFinite(vv) || vv !== 0 && (vv < 70 || vv > 95))
        return;
      inp.value = String(vv);
      setFieldError(inp, "");
      syncNightHoldChips();
      try {
        inp.dispatchEvent(new Event("input", { bubbles: true }));
      } catch (e3) {}
    });
    var inp2 = $("inNightHoldSoc");
    if (inp2) {
      inp2.addEventListener("input", function() {
        setFieldError(this, "");
        syncNightHoldChips();
      });
    }
  }
  function renderNightModeControls(d) {
    var on = d.CFG_NIGHT_MODE_ENABLE === "1";
    setSwitch("nightModeSwitch", on);
    var sEl = $("inNightStart");
    var eEl = $("inNightEnd");
    if (sEl && document.activeElement !== sEl)
      sEl.value = String(d.CFG_NIGHT_START_HM || "23:00");
    if (eEl && document.activeElement !== eEl)
      eEl.value = String(d.CFG_NIGHT_END_HM || "07:00");
    var holdEl = $("inNightHoldSoc");
    if (holdEl && document.activeElement !== holdEl && !state.dirty) {
      var holdRaw = d.CFG_NIGHT_HOLD_SOC;
      var holdNum = Number(holdRaw);
      holdEl.value = holdRaw !== undefined && holdRaw !== null && String(holdRaw).trim() !== "" && isFinite(holdNum) ? String(Math.round(holdNum)) : "0";
    }
    bindNightHoldGroupOnce();
    syncNightHoldChips();
    var summary = formatNightWindowSummary(d);
    var pill = $("nightModePill");
    if (pill) {
      pill.className = "node-pill" + (summary.tone === "ok" ? " ok" : summary.tone === "offline" ? " offline" : "");
      pill.textContent = summary.pillText;
    }
    var winBar = $("nightWindowBar");
    if (winBar) {
      winBar.textContent = "设定时段：" + summary.windowText;
    }
    if ($("nightModeHint")) {
      $("nightModeHint").textContent = summary.hint;
    }
  }
  function renderAppChargeControls(d) {
    var on = d.CFG_APP_CHARGE_ENABLE === "1";
    setSwitch("appChargeSwitch", on);
    if ($("appChargeRuleCount")) {
      $("appChargeRuleCount").textContent = "共 " + Math.round(num(d.APP_CHARGE_RULE_COUNT, 0)) + " 条规则";
    }
    if ($("appChargeHint")) {
      $("appChargeHint").textContent = d.APP_CHARGE_ACTIVE === "1" ? "生效中：" + (d.APP_CHARGE_FG_PKG || "未知应用") + " · " + appChargeProfileLabel(d.APP_CHARGE_PROFILE) : "仅前台应用命中规则时生效；切出、息屏或停服自动恢复默认策略。";
    }
    if ($("appChargeProfileValue")) {
      $("appChargeProfileValue").textContent = appChargeProfileLabel(state.appChargeProfile || "gentle");
    }
  }
  async function loadAppChargeRules() {
    try {
      var res = await execAsync(sh("app_charge_rules list"));
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        var host = $("appChargeRulesList");
        if (host) {
          var old = host.querySelector('[data-load-err-for="appChargeRules"]');
          if (old && old.parentNode)
            old.parentNode.removeChild(old);
          var notice = createInlineNotice("danger", "读取前台应用充电规则失败：" + formatCmdError(res, kv, "读取失败") + "（原列表已保留）", {
            label: "重试",
            onClick: function() {
              loadAppChargeRules();
            }
          });
          notice.setAttribute("data-load-err-for", "appChargeRules");
          host.insertBefore(notice, host.firstChild);
        }
        return null;
      }
      renderAppChargeRules(kv);
      return kv;
    } catch (e) {
      var host2 = $("appChargeRulesList");
      if (host2) {
        var old2 = host2.querySelector('[data-load-err-for="appChargeRules"]');
        if (old2 && old2.parentNode)
          old2.parentNode.removeChild(old2);
        var notice2 = createInlineNotice("danger", "读取前台应用充电规则异常（原列表已保留）", {
          label: "重试",
          onClick: function() {
            loadAppChargeRules();
          }
        });
        notice2.setAttribute("data-load-err-for", "appChargeRules");
        host2.insertBefore(notice2, host2.firstChild);
      }
      return null;
    }
  }
  function renderAppChargeRules(kv) {
    var host = $("appChargeRulesList");
    if (!host)
      return;
    host.textContent = "";
    var n = Math.round(num(kv && kv.RULE_COUNT, 0));
    for (var i = 1;i <= n; i++) {
      var pkg = String(kv && kv["RULE_" + i + "_PKG"] || "").trim();
      var prof = String(kv && kv["RULE_" + i + "_PROFILE"] || "default");
      if (!pkg)
        continue;
      var row = document.createElement("div");
      row.className = "app-rule-row";
      var name = state.appNames && state.appNames[pkg] || appLabel(pkg) || "";
      attachAppIconSlot(row, pkg, name);
      var info = document.createElement("span");
      info.className = "app-rule-info";
      info.textContent = (name ? name + "（" + pkg + "）" : pkg) + " · " + appChargeProfileLabel(prof);
      var del = document.createElement("button");
      del.type = "button";
      del.className = "miuix-btn neutral small";
      del.setAttribute("data-del-pkg", pkg);
      del.textContent = "删除";
      row.appendChild(info);
      row.appendChild(del);
      host.appendChild(row);
    }
    if (!host.childNodes.length) {
      var empty = document.createElement("div");
      empty.className = "empty-tip";
      empty.textContent = "暂无规则";
      host.appendChild(empty);
    }
  }
  function renderBrightCap(d) {
    var on = d.CFG_BRIGHT_SCREEN_CAP_ENABLE === "1";
    setSwitch("brightCapSwitch", on);
    var a1 = $("inBrightCapMax");
    if (a1)
      a1.disabled = !on;
    var a2 = $("inScreenOffCap");
    if (a2)
      a2.disabled = !on;
    var blk = $("brightCapBlock");
    if (blk) {
      blk.style.opacity = on ? "" : "0.55";
      blk.style.pointerEvents = on ? "" : "none";
    }
  }
  function renderShellInjectControls(d) {
    var on = d.CFG_SHELL_TEMP_INJECT === "1";
    setSwitch("shellInjectSwitch", on);
    var valEl = $("inShellInjectVal");
    if (valEl)
      valEl.disabled = !on;
    var stateKey = String(d.SHELL_INJECT_STATE || "");
    var stateText = SHELL_INJECT_STATE_TEXT[stateKey] || (stateKey || "—");
    var nodeOk = d.SHELL_INJECT_NODE_OK === "1";
    var active = d.SHELL_INJECT_ACTIVE === "1";
    var pill = $("shellInjectPill");
    if (pill) {
      pill.className = "node-pill";
      if (!nodeOk) {
        pill.classList.add("warn");
        pill.textContent = "节点不可用";
      } else if (!on) {
        pill.classList.add("offline");
        pill.textContent = "已关闭";
      } else if (active) {
        pill.classList.add("ok");
        pill.textContent = "注入中";
      } else if (stateKey === "ext_low_yield") {
        pill.classList.add("warn");
        pill.textContent = stateText;
      } else if (stateKey === "ht_restored" || stateKey === "bypass_restored") {
        pill.classList.add("warn");
        pill.textContent = stateText;
      } else {
        pill.classList.add("offline");
        pill.textContent = stateText;
      }
    }
    if ($("shellInjectState"))
      $("shellInjectState").textContent = stateText;
    if ($("shellInjectGate")) {
      var gate = num(d.SHELL_INJECT_GATE_TEMP, 0);
      $("shellInjectGate").textContent = gate > 0 ? (gate / 10).toFixed(1) + "°C" : "—";
    }
    if ($("shellInjectNode"))
      $("shellInjectNode").textContent = shellInjectNodeText(d);
    if ($("shellInjectActive"))
      $("shellInjectActive").textContent = active ? "1 · 生效中" : "0 · 未生效";
  }
  function renderBypassBuckControls(d) {
    var on = d.CFG_BYPASS_FORCE_BUCK === "1";
    setSwitch("bypassForceBuckSwitch", on);
    var nodeOk = d.PLC_FORCE_BUCK_NODE_OK === "1";
    var active = d.BYPASS_FORCE_BUCK === "1";
    var pill = $("bypassForceBuckPill");
    if (pill) {
      pill.className = "node-pill";
      if (!nodeOk) {
        pill.classList.add("warn");
        pill.textContent = "节点不可用";
      } else if (!on) {
        pill.classList.add("offline");
        pill.textContent = "已关闭";
      } else if (active) {
        pill.classList.add("ok");
        pill.textContent = "旁路生效中";
      } else {
        pill.classList.add("warn");
        pill.textContent = "待旁路触发";
      }
    }
    if ($("bypassBuckState")) {
      $("bypassBuckState").textContent = on ? active ? "已开启 · 生效中" : "已开启 · 待触发" : "已关闭";
    }
    if ($("bypassBuckNode"))
      $("bypassBuckNode").textContent = nodeOk ? "节点可用" : "节点不可用";
  }
  function jierongAdviceText(d) {
    var soh = num(d.HEALTH_SOH, num(d.BATT_SOH, 0));
    if (!(soh > 0))
      return "";
    var termEn = d.CFG_SHUTDOWN_TERM_ENABLE === "1";
    if (soh < 80) {
      return "电量计健康度 " + Math.round(soh) + "%，电池老化明显：建议软件关机电压不低于 2900mV，并保持「电量计截止电压」原厂（关闭高级开关）。";
    }
    if (soh < 90) {
      return "电量计健康度 " + Math.round(soh) + "%：建议软件关机电压 2800–2900mV，不建议低于 2800mV" + (termEn ? "；如非必要，关闭「电量计截止电压」高级开关更稳妥。" : "。");
    }
    return "电量计健康度 " + Math.round(soh) + "%，状态良好：2800mV 为常用推荐值，仍不建议低于 2800mV。";
  }
  function formatFieldValue(intVal, scale) {
    return scale === 10 ? (intVal / 10).toFixed(1) : String(intVal);
  }
  function fillTuningForm(d) {
    var baseline = {};
    for (var i = 0;i < FORM_FIELDS.length; i++) {
      var f = FORM_FIELDS[i];
      var confKey = f[0], inputId = f[1], scale = f[3], defVal = f[4];
      var rawCfg = d["CFG_" + confKey];
      if (confKey === "UFCS_CAP_MAX" && (rawCfg === undefined || rawCfg === null || rawCfg === "") && d.CFG_CAP_MAX !== undefined && d.CFG_CAP_MAX !== "") {
        rawCfg = d.CFG_CAP_MAX;
      }
      var intVal = Math.round(num(rawCfg, defVal));
      baseline[confKey] = intVal;
      var el = $(inputId);
      if (el)
        el.value = formatFieldValue(intVal, scale);
    }
    state.formBaseline = baseline;
    syncFsRecoverMax(baseline.WARN_ZONE);
    setDirty(false);
  }
  function restoreAllFieldsFromBaseline() {
    var base = state.formBaseline;
    if (!base)
      return;
    for (var i = 0;i < FORM_FIELDS.length; i++) {
      var f = FORM_FIELDS[i];
      var el = $(f[1]);
      if (el && base[f[0]] !== undefined) {
        el.value = formatFieldValue(base[f[0]], f[3]);
      }
    }
    syncFsRecoverMax(base.WARN_ZONE);
  }
  function syncBaselineFromPairs(pairs) {
    if (!pairs || !pairs.length)
      return;
    var kvMap = {};
    for (var i = 0;i < pairs.length; i++) {
      var eq = pairs[i].indexOf("=");
      if (eq > 0)
        kvMap[pairs[i].slice(0, eq)] = pairs[i].slice(eq + 1);
    }
    if (state.status) {
      for (var k in kvMap) {
        if (kvMap.hasOwnProperty(k)) {
          state.status["CFG_" + k] = kvMap[k];
        }
      }
    }
    if (!state.formBaseline)
      return;
    for (var j = 0;j < FORM_FIELDS.length; j++) {
      var f = FORM_FIELDS[j];
      var confKey = f[0];
      if (kvMap.hasOwnProperty(confKey)) {
        state.formBaseline[confKey] = Math.round(num(kvMap[confKey], f[4]));
      }
    }
    if (kvMap.hasOwnProperty("WARN_ZONE")) {
      syncFsRecoverMax(state.formBaseline.WARN_ZONE);
    }
  }
  function syncFormInputsFromPairs(pairs) {
    if (!pairs || !pairs.length)
      return;
    var kvMap = {};
    for (var i = 0;i < pairs.length; i++) {
      var eq = pairs[i].indexOf("=");
      if (eq > 0)
        kvMap[pairs[i].slice(0, eq)] = pairs[i].slice(eq + 1);
    }
    for (var j = 0;j < FORM_FIELDS.length; j++) {
      var f = FORM_FIELDS[j];
      var confKey = f[0];
      if (!kvMap.hasOwnProperty(confKey))
        continue;
      var el = $(f[1]);
      if (!el || document.activeElement === el)
        continue;
      el.value = formatFieldValue(Math.round(num(kvMap[confKey], f[4])), f[3]);
    }
    if (kvMap.hasOwnProperty("WARN_ZONE")) {
      syncFsRecoverMax(Math.round(num(kvMap.WARN_ZONE, 4500)));
    }
  }
  function restoreHvFieldsFromBaseline() {
    var base = state.formBaseline;
    if (!base)
      return;
    for (var i = 0;i < FORM_FIELDS.length; i++) {
      var f = FORM_FIELDS[i];
      if (!f[5])
        continue;
      var el = $(f[1]);
      if (el && base[f[0]] !== undefined) {
        el.value = formatFieldValue(base[f[0]], f[3]);
      }
    }
    syncFsRecoverMax(base.WARN_ZONE);
  }
  function countDirtyFields() {
    var base = state.formBaseline;
    if (!base)
      return 0;
    var count = 0;
    for (var i = 0;i < FORM_FIELDS.length; i++) {
      var f = FORM_FIELDS[i];
      if (f[5] && !state.hvUnlocked)
        continue;
      var el = $(f[1]);
      if (!el)
        continue;
      var raw = String(el.value || "").trim();
      if (!raw) {
        count++;
        continue;
      }
      var n = Number(raw);
      if (!isFinite(n)) {
        count++;
        continue;
      }
      var curInt = Math.round(n * f[3]);
      if (curInt !== base[f[0]])
        count++;
    }
    return count;
  }
  function syncFormDraftHints() {
    var base = state.formBaseline;
    if (!base)
      return;
    for (var i = 0;i < FORM_FIELDS.length; i++) {
      var f = FORM_FIELDS[i];
      var confKey = f[0], inputId = f[1], scale = f[3];
      var el = $(inputId);
      if (!el)
        continue;
      if (f[5] && !state.hvUnlocked) {
        setFieldDraftDiff(el, "");
        continue;
      }
      var raw = String(el.value || "").trim();
      var origStr = formatFieldValue(base[confKey], scale);
      var n = Number(raw);
      var dirty = !raw || !isFinite(n) || Math.round(n * scale) !== base[confKey];
      if (!dirty) {
        setFieldDraftDiff(el, "");
        continue;
      }
      var meta = getSettingMeta(confKey);
      var unit = meta && meta.unit ? meta.unit : "";
      var timing = applyTimingLabel(meta ? meta.applyTiming : "instant");
      setFieldDraftDiff(el, "草稿：原 " + origStr + unit + " → " + (raw || "空") + unit + " · " + timing);
    }
  }
  function isFormDirty() {
    return countDirtyFields() > 0;
  }
  function setDirty(on) {
    state.dirty = !!on;
    var cnt = on ? Math.max(1, countDirtyFields()) : 0;
    var sb = $("saveBar");
    if (sb)
      sb.classList.toggle("dirty", !!on);
    if (document.documentElement && document.documentElement.classList) {
      document.documentElement.classList.toggle("has-save-bar", !!on);
    }
    if ($("dirtyText"))
      $("dirtyText").textContent = on ? "待应用 " + cnt + " 项修改" : "参数已同步";
    if ($("discardBtn")) {
      $("discardBtn").disabled = !on;
      $("discardBtn").textContent = on ? "放弃修改" : "撤销";
    }
    if ($("saveConfBtn")) {
      $("saveConfBtn").disabled = !on;
      $("saveConfBtn").textContent = on ? "应用 " + cnt + " 项" : "应用参数";
    }
    syncFormDraftHints();
    syncBottomSafePad();
  }
  async function applyConfPairs(pairs, opts) {
    opts = opts || {};
    if (!opts.quiet)
      setBusy(true);
    runtime.mutationGen++;
    try {
      var quotedPairs = [];
      for (var pi = 0;pi < pairs.length; pi++) {
        if (!isValidConfPair(pairs[pi])) {
          toast("无效的参数格式: " + pairs[pi]);
          if (opts.onRollback)
            opts.onRollback();
          return false;
        }
        quotedPairs.push(shQuote(pairs[pi]));
      }
      var res = await execAsync(sh("set_conf " + quotedPairs.join(" ")));
      var kv = parseKV(res.out);
      if (isCmdOk(res, kv)) {
        syncBaselineFromPairs(pairs);
        syncFormInputsFromPairs(pairs);
        setDirty(isFormDirty());
        if (state.status) {
          for (var si = 0;si < pairs.length; si++) {
            var se = pairs[si].indexOf("=");
            if (se > 0) {
              var sk = pairs[si].slice(0, se);
              var sv = pairs[si].slice(se + 1);
              state.status["CFG_" + sk] = sv;
            }
          }
          renderPresets(state.status);
        }
        var outcome = summarizeWriteOutcome(kv, state.status, {
          successMsg: opts.successMsg,
          formatSize: fmtZramSize
        });
        toast(outcome.message);
        if (typeof hooks.recordRecentChange === "function") {
          var firstKey = pairs.length ? pairs[0].split("=")[0] : "";
          var meta0 = getSettingMeta(firstKey);
          var isFeatureKey = /^(ZRAM_|TOUCH_|MEDIA_VOLUME_|DISPLAY_OC_|GAUGE_|SHUTDOWN_|LOW_BATT_)/.test(firstKey);
          hooks.recordRecentChange({
            label: opts.changeLabel || (meta0 ? meta0.title : pairs.length > 1 ? "批量配置（" + pairs.length + " 项）" : firstKey),
            stage: outcome.stage,
            summary: outcome.message,
            pageId: meta0 && meta0.pageId || state.subpage || "",
            domain: isFeatureKey ? "feature" : "charging"
          });
        }
        if (!opts.keepDirty)
          setDirty(isFormDirty());
        var statusOk = await hooks.loadStatus(true);
        if (statusOk === false)
          toast("配置已提交，但最新状态读取失败，请手动刷新");
        if (typeof hooks.refreshConfTxn === "function") {
          try {
            hooks.refreshConfTxn();
          } catch (e) {}
        }
        return true;
      } else {
        var errTxt = formatCmdError(res, kv, "保存失败");
        toast(errTxt);
        if (typeof hooks.recordRecentChange === "function") {
          var fKey = pairs.length ? pairs[0].split("=")[0] : "";
          var fMeta = getSettingMeta(fKey);
          var fIsFeat = /^(ZRAM_|TOUCH_|MEDIA_VOLUME_|DISPLAY_OC_|GAUGE_|SHUTDOWN_|LOW_BATT_)/.test(fKey);
          hooks.recordRecentChange({
            label: opts.changeLabel || (fMeta ? fMeta.title : "配置保存"),
            stage: "write_failed",
            summary: errTxt,
            pageId: fMeta && fMeta.pageId || state.subpage || "",
            domain: fIsFeat ? "feature" : "charging"
          });
        }
        if (opts.onRollback)
          opts.onRollback();
        if (opts.revertOnFail)
          await hooks.loadStatus(true);
        return false;
      }
    } finally {
      if (!opts.quiet)
        setBusy(false);
    }
  }
  function renderPresets(d) {
    var badges = [$("presetCurrent"), $("chargingPresetBadge")];
    var dirVal = $("dirPresetVal");
    var btns = document.querySelectorAll("[data-preset]");
    if (!d) {
      for (var bi0 = 0;bi0 < badges.length; bi0++) {
        if (badges[bi0]) {
          badges[bi0].className = "badge";
          badges[bi0].textContent = "—";
        }
      }
      if (dirVal) {
        dirVal.textContent = "—";
        dirVal.classList.remove("is-ok", "is-warn", "is-muted");
      }
      for (var n = 0;n < btns.length; n++) {
        btns[n].classList.remove("active");
        btns[n].setAttribute("aria-pressed", "false");
      }
      return;
    }
    var matched = matchPreset(d);
    var dirty = !!state.dirty;
    for (var bi = 0;bi < badges.length; bi++) {
      var badge = badges[bi];
      if (!badge)
        continue;
      badge.className = "badge";
      if (dirty) {
        badge.classList.add("warn");
        badge.textContent = "自定义 · 有未保存更改";
      } else if (matched) {
        badge.classList.add("ok");
        badge.textContent = "当前：" + matched.name;
      } else {
        badge.textContent = "自定义";
      }
    }
    if (dirVal) {
      dirVal.classList.remove("is-ok", "is-warn", "is-muted");
      if (dirty) {
        dirVal.textContent = "有未保存更改";
        dirVal.classList.add("is-warn");
      } else if (matched) {
        dirVal.textContent = matched.name;
        dirVal.classList.add("is-ok");
      } else {
        dirVal.textContent = "自定义";
        dirVal.classList.add("is-muted");
      }
    }
    for (var i = 0;i < btns.length; i++) {
      var id = btns[i].getAttribute("data-preset");
      var on = !dirty && !!matched && matched.id === id;
      btns[i].classList.toggle("active", on);
      btns[i].setAttribute("aria-pressed", on ? "true" : "false");
      var tagEl = btns[i].querySelector(".preset-card__state");
      if (tagEl)
        tagEl.textContent = on ? "当前" : "";
    }
  }
  function openPresetSheet() {
    var layer = $("presetSheet");
    if (!layer)
      return;
    var sheet = layer.querySelector(".mx-sheet");
    if (!sheet)
      return;
    renderPresets(state.status || null);
    var wasHidden = layer.hidden;
    layer.classList.remove("is-open");
    sheet.classList.remove("is-in", "is-out");
    layer.hidden = false;
    if (wasHidden)
      layerBackPush("presetSheet");
    var trig = $("presetSheetTrigger");
    if (trig)
      trig.setAttribute("aria-expanded", "true");
    syncScrollLock();
    pushModalFocus(layer);
    var started = false;
    function anim() {
      if (started)
        return;
      started = true;
      layer.classList.add("is-open");
      sheet.classList.add("is-in");
    }
    requestAnimationFrame(function() {
      requestAnimationFrame(anim);
    });
    setTimeout(anim, 32);
  }
  function closePresetSheet() {
    var layer = $("presetSheet");
    if (!layer || layer.hidden)
      return;
    if (layerBackRequestClose("presetSheet"))
      return;
    var sheet = layer.querySelector(".mx-sheet");
    if (sheet) {
      sheet.classList.remove("is-in");
      sheet.classList.add("is-out");
    }
    layer.classList.remove("is-open");
    var trig = $("presetSheetTrigger");
    if (trig)
      trig.setAttribute("aria-expanded", "false");
    setTimeout(function() {
      layer.hidden = true;
      if (sheet)
        sheet.classList.remove("is-out");
      popModalFocus(layer);
      syncScrollLock();
    }, 240);
  }
  function requestApplyPreset(id) {
    var preset = presetById(id);
    if (!preset)
      return;
    if (state.busy)
      return;
    if (!state.status) {
      toast("状态尚未加载，请稍后重试");
      return;
    }
    var vp = validatePreset(preset);
    if (!vp.ok) {
      toast("预设定义无效：" + vp.error);
      return;
    }
    var diff = buildPresetChanges(preset, state.status);
    if (!diff.changes.length) {
      toast("当前已是「" + preset.name + "」预设");
      return;
    }
    var parts = [];
    for (var i = 0;i < diff.changes.length; i++) {
      var c = diff.changes[i];
      var rule = SHARE_FIELD_RULES[c.key];
      parts.push((rule ? rule.label : c.key) + "：" + formatShareValue(c.key, c.from) + " → " + formatShareValue(c.key, c.to));
    }
    openModal("应用预设：" + preset.name, "将一次性原子写入以下参数（不触碰 FAILSAFE / 高温退回 / 过压保护 / 协议开关）：" + parts.join("；"), function() {
      enqueueMutation(function() {
        return applyConfPairs(diff.pairs, { successMsg: "已应用预设：" + preset.name }).then(function(ok) {
          if (ok)
            closePresetSheet();
          return ok;
        });
      });
    });
  }
  var shareState = { mode: "export", parsed: null };
  function showShareError(msg) {
    var el = $("shareError");
    if (!el)
      return;
    el.textContent = msg || "";
    el.hidden = !msg;
  }
  function renderShareExportSummary(values) {
    var box = $("shareExportSummary");
    if (!box)
      return;
    box.textContent = "";
    var items = values ? summarizeShareValues(values) : [];
    if (!items.length) {
      box.hidden = true;
      return;
    }
    box.hidden = false;
    var title = document.createElement("div");
    title.className = "share-export-summary-title";
    title.textContent = "本次导出 " + items.length + " 项（仅差量，默认值不写入）";
    box.appendChild(title);
    for (var i = 0;i < items.length; i++) {
      var row = document.createElement("div");
      row.className = "share-export-summary-row";
      row.textContent = items[i].label + " (" + items[i].code + ") = " + items[i].text;
      box.appendChild(row);
    }
  }
  function resetSharePreview() {
    var box = $("sharePreview");
    if (!box)
      return;
    box.textContent = "";
    box.hidden = true;
  }
  function invalidateShareParse() {
    shareState.parsed = null;
    var confirmBtn = $("shareConfirmBtn");
    if (confirmBtn) {
      confirmBtn.hidden = true;
      confirmBtn.disabled = true;
    }
    showShareError("");
    resetSharePreview();
  }
  function openShareSheet(mode) {
    var layer = $("shareSheet");
    if (!layer)
      return;
    var sheet = layer.querySelector(".mx-sheet");
    if (!sheet)
      return;
    var m = mode === "import" ? "import" : "export";
    shareState.mode = m;
    shareState.parsed = null;
    var title = $("shareSheetTitle");
    if (title)
      title.textContent = m === "import" ? "导入配置分享码" : "导出配置分享码";
    var tabExp = $("shareExportBtn");
    var tabImp = $("shareImportBtn");
    if (tabExp) {
      tabExp.classList.toggle("active", m === "export");
      tabExp.setAttribute("aria-selected", m === "export" ? "true" : "false");
    }
    if (tabImp) {
      tabImp.classList.toggle("active", m === "import");
      tabImp.setAttribute("aria-selected", m === "import" ? "true" : "false");
    }
    var exportBox = $("shareExportBox");
    var importBox = $("shareImportBox");
    if (exportBox)
      exportBox.hidden = m !== "export";
    if (importBox)
      importBox.hidden = m !== "import";
    var copyBtn = $("shareCopyBtn");
    var readBtn = $("shareReadClipboardBtn");
    var parseBtn = $("shareParseBtn");
    var confirmBtn = $("shareConfirmBtn");
    if (copyBtn)
      copyBtn.hidden = m !== "export";
    if (readBtn)
      readBtn.hidden = m !== "import";
    if (parseBtn)
      parseBtn.hidden = m !== "import";
    if (confirmBtn) {
      confirmBtn.hidden = true;
      confirmBtn.disabled = true;
    }
    var input = $("shareCodeInput");
    if (input && m === "import")
      input.value = "";
    var out = $("shareCodeOutput");
    if (out)
      out.value = m === "export" && state.status ? encodeShareValues(collectShareValues(state.status)) : "";
    renderShareExportSummary(m === "export" && state.status ? collectShareValues(state.status) : null);
    showShareError("");
    resetSharePreview();
    if (m === "export" && !state.status)
      showShareError("状态尚未加载，无法导出分享码");
    var wasHidden = layer.hidden;
    if (!wasHidden)
      return;
    layer.classList.remove("is-open");
    sheet.classList.remove("is-in", "is-out");
    layer.hidden = false;
    layerBackPush("shareSheet");
    var trig = $("shareSheetTrigger");
    if (trig)
      trig.setAttribute("aria-expanded", "true");
    syncScrollLock();
    pushModalFocus(layer);
    var started = false;
    function anim() {
      if (started)
        return;
      started = true;
      layer.classList.add("is-open");
      sheet.classList.add("is-in");
    }
    requestAnimationFrame(function() {
      requestAnimationFrame(anim);
    });
    setTimeout(anim, 32);
  }
  function closeShareSheet() {
    var layer = $("shareSheet");
    if (!layer || layer.hidden)
      return;
    if (layerBackRequestClose("shareSheet"))
      return;
    var sheet = layer.querySelector(".mx-sheet");
    if (sheet) {
      sheet.classList.remove("is-in");
      sheet.classList.add("is-out");
    }
    layer.classList.remove("is-open");
    var trig = $("shareSheetTrigger");
    if (trig)
      trig.setAttribute("aria-expanded", "false");
    setTimeout(function() {
      layer.hidden = true;
      if (sheet)
        sheet.classList.remove("is-out");
      popModalFocus(layer);
      syncScrollLock();
    }, 240);
  }
  function copyShareCode() {
    var out = $("shareCodeOutput");
    var code = out ? String(out.value || "") : "";
    if (!code) {
      toast("暂无可复制的分享码");
      return;
    }
    var fallback = function() {
      if (out) {
        try {
          out.focus();
          out.select();
        } catch (e) {}
      }
      toast("已选中分享码，请手动复制");
    };
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(code).then(function() {
          toast("分享码已复制到剪贴板");
        }, fallback);
        return;
      }
    } catch (e) {}
    fallback();
  }
  function readShareFromClipboard() {
    var inp = $("shareCodeInput");
    var fallback = function() {
      try {
        if (inp)
          inp.focus();
      } catch (e) {}
      toast("当前壳限制自动读剪贴板，请长按输入框直接粘贴");
    };
    var native = readShellClipboard();
    if (native && native.supported) {
      var text = String(native.text == null ? "" : native.text);
      if (!text.trim()) {
        toast("剪贴板为空");
        return;
      }
      if (inp)
        inp.value = text.trim();
      invalidateShareParse();
      toast("已读取剪贴板");
      return;
    }
    try {
      if (navigator.clipboard && navigator.clipboard.readText) {
        navigator.clipboard.readText().then(function(t) {
          var v = String(t || "").trim();
          if (!v) {
            toast("剪贴板为空");
            return;
          }
          if (inp)
            inp.value = v;
          invalidateShareParse();
          toast("已读取剪贴板");
        }, fallback);
        return;
      }
    } catch (e) {}
    fallback();
  }
  function renderSharePreview(res) {
    var box = $("sharePreview");
    if (!box)
      return;
    box.textContent = "";
    box.hidden = false;
    var title = document.createElement("div");
    title.className = "share-preview-title";
    title.textContent = "差异预览（" + res.changes.length + " 项变更）";
    box.appendChild(title);
    for (var i = 0;i < res.changes.length; i++) {
      var c = res.changes[i];
      var rule = SHARE_FIELD_RULES[c.key];
      var row = document.createElement("div");
      row.className = "share-preview-row";
      var keyEl = document.createElement("span");
      keyEl.className = "share-preview-key";
      keyEl.textContent = (rule ? rule.label : c.key) + " (" + (rule && rule.code ? rule.code : c.key) + ")";
      var valEl = document.createElement("span");
      valEl.className = "share-preview-val";
      var oldEl = document.createElement("span");
      oldEl.className = "share-old";
      oldEl.textContent = formatShareValue(c.key, c.from);
      var arrow = document.createElement("span");
      arrow.className = "share-arrow";
      arrow.textContent = " → ";
      var newEl = document.createElement("b");
      newEl.textContent = formatShareValue(c.key, c.to);
      valEl.appendChild(oldEl);
      valEl.appendChild(arrow);
      valEl.appendChild(newEl);
      row.appendChild(keyEl);
      row.appendChild(valEl);
      box.appendChild(row);
    }
    if (res.ignored.length) {
      var sub = document.createElement("div");
      sub.className = "share-preview-title";
      sub.textContent = "已忽略字段（" + res.ignored.length + "）";
      box.appendChild(sub);
      for (var j = 0;j < res.ignored.length; j++) {
        var ig = res.ignored[j];
        var line = document.createElement("div");
        line.className = "share-preview-ignored";
        line.textContent = ig.key + "：" + ig.reason;
        box.appendChild(line);
      }
    }
  }
  function parseShareInput() {
    var inp = $("shareCodeInput");
    var confirmBtn = $("shareConfirmBtn");
    shareState.parsed = null;
    showShareError("");
    resetSharePreview();
    if (confirmBtn) {
      confirmBtn.hidden = true;
      confirmBtn.disabled = true;
    }
    if (!state.status) {
      showShareError("状态尚未加载，请稍后重试");
      return;
    }
    var res = parseShareCode(inp ? inp.value : "", state.status);
    if (!res.ok) {
      showShareError(res.error);
      return;
    }
    shareState.parsed = res;
    renderSharePreview(res);
    if (!res.changes.length) {
      showShareError("分享码中的参数与当前配置一致，无需导入");
      return;
    }
    if (confirmBtn) {
      confirmBtn.hidden = false;
      confirmBtn.disabled = false;
    }
  }
  function confirmShareImport() {
    var res = shareState.parsed;
    if (!res || !res.pairs.length) {
      toast("请先解析分享码");
      return;
    }
    var btn = $("shareConfirmBtn");
    if (btn)
      btn.disabled = true;
    var pairs = res.pairs.slice();
    enqueueMutation(function() {
      return applyConfPairs(pairs, { successMsg: "已导入分享码配置（" + pairs.length + " 项）" }).then(function(ok) {
        if (ok) {
          shareState.parsed = null;
          closeShareSheet();
        } else if (btn) {
          btn.disabled = false;
        }
        return ok;
      }, function(err) {
        if (btn)
          btn.disabled = false;
        throw err;
      });
    });
  }
  function ppsUnlockStatText(raw) {
    var st = parsePpsUnlockStat(raw);
    if (!st)
      return String(raw || "").trim() || "—";
    return "scan " + (st.scanOk ? "✓" : "✗") + " / captured " + (st.captured ? "✓" : "✗") + " / active " + (st.active ? "✓" : "✗") + " / canary " + (st.canary ? "✗" : "✓") + " · 原 " + st.origMa + " → 当前 " + st.curMa + " / 目标 " + st.targetMa + " mA · 改写 " + st.patched;
  }
  function renderPps55w(d) {
    var st = pps55wViewState(d);
    var sw = $("pps5aSwitch");
    setSwitch("pps5aSwitch", st.enabled);
    if (sw)
      sw.disabled = !st.canActivate || st.key === "master_off";
    if ($("pps5aPill")) {
      var pill = $("pps5aPill");
      pill.className = "node-pill";
      if (st.tone === "ok")
        pill.classList.add("ok");
      else if (st.tone === "warn")
        pill.classList.add("warn");
      else
        pill.classList.add("offline");
      pill.textContent = st.label;
    }
    if ($("pps5awHint")) {
      if (st.key === "master_off") {
        $("pps5awHint").textContent = "充电接管总开关已关闭，55W PPS 当前未接管；重新开启总开关后自动恢复。";
      } else if (!st.canActivate) {
        $("pps5awHint").textContent = "当前环境暂不支持激活 55W PPS，将自动以原厂 3A（约 33W）安全充电。";
      } else if (st.key === "limited") {
        $("pps5awHint").textContent = "55W PPS 已开启，但" + st.sub + "；待温控或场景条件放开后自动恢复 5A 满血档。";
      } else if (st.key === "active") {
        $("pps5awHint").textContent = "55W PPS 已激活运行中；按温度档自动限流：<41°C 5A / 41–42.9°C 3A / ≥43°C 2A（系统图标可能仍显示 33W，以实际功率为准）。";
      } else if (st.key === "ready") {
        $("pps5awHint").textContent = "已开启且可以激活 55W PPS；接入支持 5A 的 PPS 充电器与线材后自动触发，并按温度档安全限流。";
      } else {
        $("pps5awHint").textContent = "本机可以激活 55W PPS（约 55W）；当前已关闭，PPS 充电将保持原厂 3A（约 33W）。";
      }
    }
  }
  function renderPdWiredBoost(d) {
    var st = pdWiredBoostViewState(d);
    var sw = $("pdBoostSwitch");
    setSwitch("pdBoostSwitch", st.enabled);
    if (sw)
      sw.disabled = d.CFG_CHARGE_ENABLE === "0";
    var pill = $("pdBoostPill");
    if (pill) {
      pill.className = "node-pill";
      if (st.tone === "ok")
        pill.classList.add("ok");
      else if (st.tone === "warn" || st.tone === "danger")
        pill.classList.add("warn");
      else
        pill.classList.add("offline");
      pill.textContent = st.pillText;
    }
    if ($("pdBoostHint"))
      $("pdBoostHint").textContent = st.hint;
    var dis = !st.enabled || d.CFG_CHARGE_ENABLE === "0";
    var icl = $("inPdWiredIcl");
    if (icl)
      icl.disabled = dis;
    var fcc = $("inPdWiredFcc");
    if (fcc)
      fcc.disabled = dis;
    var blk = $("pdBoostFields");
    if (blk) {
      blk.style.opacity = dis ? "0.55" : "";
      blk.style.pointerEvents = dis ? "none" : "";
    }
  }
  function displayOcResultText(code) {
    var c = String(code || "").trim();
    if (!c)
      return "—";
    if (c === "ok")
      return "成功";
    if (c === "warn:verify_mismatch")
      return "已发送（实测档位与目标不一致）";
    if (c.indexOf("skip:") === 0)
      return "已跳过：" + (DISPLAY_OC_SKIP_TEXT[c] || c);
    if (c.indexOf("err:") === 0)
      return "失败：" + c;
    return c;
  }
  function renderDisplayOc(d) {
    var maxHz = num(d.DISPLAY_MAX_HZ, 0);
    var activeHz = num(d.DISPLAY_ACTIVE_HZ, 0);
    var supported = parseHzCsv(d.DISPLAY_SUPPORTED_HZ);
    var over = maxHz > 120;
    if ($("displayOcBadge")) {
      var badge = $("displayOcBadge");
      badge.className = "badge";
      if (over) {
        badge.classList.add("ok");
        badge.textContent = "已检测 " + maxHz + "Hz";
      } else {
        badge.textContent = "未检测到超频";
      }
    }
    if ($("displayOcHint")) {
      $("displayOcHint").textContent = over ? "已检测到 " + maxHz + "Hz 超频档位（兼容 DTBO OC / KO OC），支持：" + (supported.length ? supported.join(" / ") + " Hz" : maxHz + " Hz") + "；解锁/亮屏后自动逐级跳板恢复" : "当前未检测到 >120Hz 档位，可先点刷新档位";
    }
    var targetCfg = num(d.CFG_DISPLAY_OC_TARGET_HZ, 0);
    var stepCfg = num(d.CFG_DISPLAY_OC_STEP_HZ, 130);
    var trigCfg = d.CFG_DISPLAY_OC_TRIGGER === "wake" ? "wake" : "unlock";
    if ($("displayOcTargetValue")) {
      $("displayOcTargetValue").textContent = targetCfg > 0 ? targetCfg + " Hz" : "自动最高档" + (over ? " (" + maxHz + "Hz)" : "");
    }
    if ($("displayOcStepValue")) {
      $("displayOcStepValue").textContent = stepCfg > 0 ? stepCfg + " Hz" + (stepCfg === 130 ? "（推荐）" : "") : "单发目标档（不跳板）";
    }
    if ($("displayOcTriggerValue"))
      $("displayOcTriggerValue").textContent = trigCfg === "wake" ? "亮屏即触发" : "解锁后（推荐）";
    setSwitch("displayOcSwitch", d.CFG_DISPLAY_OC_RESTORE_ENABLE === "1");
    if ($("displayOcMax"))
      $("displayOcMax").textContent = maxHz > 0 ? maxHz + " Hz" : "—";
    if ($("displayOcActive"))
      $("displayOcActive").textContent = activeHz > 0 ? activeHz + " Hz" : "—";
    if ($("displayOcSupported"))
      $("displayOcSupported").textContent = supported.length ? supported.join(", ") + " Hz" : "—";
    if ($("displayOcRunning")) {
      var running = d.DISPLAY_OC_RUNNING === "1";
      var pid = num(d.DISPLAY_OC_PID, 0);
      $("displayOcRunning").textContent = running ? "运行中 (PID " + pid + ")" : "未运行";
    }
    if ($("displayOcPid"))
      $("displayOcPid").textContent = num(d.DISPLAY_OC_PID, 0) > 0 ? String(d.DISPLAY_OC_PID) : "—";
    if ($("displayOcLastResult"))
      $("displayOcLastResult").textContent = displayOcResultText(d.DISPLAY_OC_LAST_RESULT);
    if ($("displayOcLastTs"))
      $("displayOcLastTs").textContent = d.DISPLAY_OC_LAST_TS || "—";
    if ($("displayOcKickCount"))
      $("displayOcKickCount").textContent = String(num(d.DISPLAY_OC_KICK_COUNT, 0));
  }

  // webroot-src/js/subpages.js
  var TAB_INDEX_ID = {
    overview: "overviewIndex",
    charging: "chargingIndex",
    features: "featuresIndex",
    diag: "diagIndex",
    settings: "settingsIndex"
  };
  var TAB_STAGE_ID = {
    overview: "overviewStage",
    charging: "chargingStage",
    features: "featuresStage",
    diag: "diagStage",
    settings: "settingsStage"
  };
  var MANAGED_TABS = ["overview", "charging", "features", "diag", "settings"];
  function fmtSizeShort(mb) {
    var v = num(mb, 0) / 1024;
    if (!isFinite(v) || v <= 0)
      return "—";
    return (v >= 10 ? (Math.round(v * 10) / 10).toFixed(v % 1 ? 1 : 0) : v.toFixed(1)) + "G";
  }
  function buildGuideCard(key, meta) {
    var details = document.createElement("details");
    details.className = "miuix-card collapsible guide-card";
    details.setAttribute("data-guide-for", key);
    var sum = document.createElement("summary");
    sum.className = "card-head accordion-head guide-head";
    var left = document.createElement("div");
    left.className = "guide-head-left";
    var titleRow = document.createElement("div");
    titleRow.className = "guide-title-row";
    var title = document.createElement("b");
    title.textContent = "\uD83D\uDCA1 如何设置";
    titleRow.appendChild(title);
    if (meta.badge) {
      var pill = document.createElement("span");
      pill.className = "guide-badge";
      pill.textContent = meta.badge;
      titleRow.appendChild(pill);
    }
    left.appendChild(titleRow);
    var reg = getPageMeta(key);
    var sub = document.createElement("small");
    sub.className = "guide-head-sub";
    sub.textContent = reg && reg.shortHint ? reg.shortHint : "点击展开白话说明、推荐配置与生效机制";
    left.appendChild(sub);
    var chev = document.createElement("span");
    chev.className = "accordion-chev";
    chev.setAttribute("aria-hidden", "true");
    chev.textContent = "▾";
    sum.appendChild(left);
    sum.appendChild(chev);
    details.appendChild(sum);
    var body = document.createElement("div");
    body.className = "guide-body";
    var rows = [
      ["做什么用", meta.guide.what],
      ["推荐怎么配", meta.guide.recommend],
      ["生效机制", meta.guide.effect]
    ];
    for (var i = 0;i < rows.length; i++) {
      var item = document.createElement("div");
      item.className = "guide-row";
      var k = document.createElement("span");
      k.className = "guide-row-label";
      k.textContent = rows[i][0];
      var v = document.createElement("p");
      v.className = "guide-row-text";
      v.textContent = rows[i][1];
      item.appendChild(k);
      item.appendChild(v);
      body.appendChild(item);
    }
    details.appendChild(body);
    return details;
  }
  function mountGuideCards() {
    for (var i = 0;i < SUBPAGE_KEYS.length; i++) {
      var key = SUBPAGE_KEYS[i];
      var meta = SUBPAGE_META[key];
      var view = document.querySelector('.subpage-view[data-subpage="' + key + '"]');
      if (!view || !meta)
        continue;
      if (view.querySelector(".guide-card"))
        continue;
      view.insertBefore(buildGuideCard(key, meta), view.firstChild);
    }
  }
  function syncTopbar() {
    var key = state.subpage;
    var meta = key ? SUBPAGE_META[key] : null;
    var app = $("app");
    var mainBar = $("topbarMain");
    var subBar = $("topbarSubpage");
    var titleEl = $("subpageTitle");
    if (app)
      app.classList.toggle("is-subpage", !!meta);
    if (mainBar)
      mainBar.hidden = !!meta;
    if (subBar)
      subBar.hidden = !meta;
    if (titleEl && meta) {
      var titleText = meta.title;
      if (key === "features:zram" && !isPkr110Device(state.status || {})) {
        titleText = "ZRAM 内存压缩";
      }
      titleEl.textContent = titleText;
    }
    if (typeof hooks.syncSubpageFav === "function") {
      try {
        hooks.syncSubpageFav(key);
      } catch (e) {}
    }
  }
  function hideAllStages(restoreTab) {
    for (var i = 0;i < MANAGED_TABS.length; i++) {
      var t = MANAGED_TABS[i];
      var idxEl = $(TAB_INDEX_ID[t]);
      var stageEl = $(TAB_STAGE_ID[t]);
      if (idxEl)
        idxEl.hidden = false;
      if (stageEl) {
        stageEl.hidden = true;
        var views = stageEl.querySelectorAll(".subpage-view");
        for (var j = 0;j < views.length; j++) {
          views[j].hidden = true;
          views[j].classList.remove("is-entering", "is-edge-swiping", "is-edge-rebound");
          views[j].style.transform = "";
          views[j].style.opacity = "";
        }
      }
      if (restoreTab && restoreTab === t) {
        var panel = $("tab-" + t);
        var savedY = state.subpageScroll && state.subpageScroll[t] || 0;
        if (panel)
          panel.scrollTop = savedY;
      }
    }
  }
  function isSubpageOpen() {
    return !!(state.subpage && SUBPAGE_META[state.subpage]);
  }
  function openSubpage(key, opts) {
    opts = opts || {};
    var meta = SUBPAGE_META[key];
    if (!meta)
      return false;
    var targetTab = meta.tab;
    var alreadyInSubpage = isSubpageOpen();
    if (state.tab !== targetTab) {
      switchTab(targetTab);
    }
    var panel = $("tab-" + targetTab);
    if (!alreadyInSubpage && panel) {
      state.subpageScroll[targetTab] = panel.scrollTop || 0;
    }
    hideAllStages(null);
    var idxEl = $(TAB_INDEX_ID[targetTab]);
    var stageEl = $(TAB_STAGE_ID[targetTab]);
    var view = stageEl ? stageEl.querySelector('.subpage-view[data-subpage="' + key + '"]') : null;
    if (!idxEl || !stageEl || !view)
      return false;
    idxEl.hidden = true;
    stageEl.hidden = false;
    view.hidden = false;
    view.classList.remove("is-entering");
    if (!opts.noAnim) {
      view.offsetWidth;
      view.classList.add("is-entering");
    }
    if (panel)
      panel.scrollTop = 0;
    state.subpage = key;
    syncTopbar();
    if (!alreadyInSubpage) {
      layerBackPush("subpage");
    }
    if (typeof hooks.onSubpageOpen === "function") {
      try {
        hooks.onSubpageOpen(key);
      } catch (e) {}
    }
    if (typeof state.syncBackTop === "function")
      state.syncBackTop();
    return true;
  }
  function closeSubpageDom() {
    var prevKey = state.subpage;
    if (!prevKey) {
      syncTopbar();
      return;
    }
    var prevMeta = SUBPAGE_META[prevKey];
    state.subpage = null;
    hideAllStages(prevMeta ? prevMeta.tab : null);
    syncTopbar();
    syncNativeBackIntercept();
    if (typeof state.syncBackTop === "function")
      state.syncBackTop();
    var retEl = state.subpageReturnEl;
    state.subpageReturnEl = null;
    if (retEl && typeof retEl.focus === "function" && document.contains(retEl)) {
      try {
        retEl.focus({ preventScroll: true });
      } catch (e) {
        try {
          retEl.focus();
        } catch (e2) {}
      }
    }
  }
  function confirmLeaveIfDirty(onProceed) {
    if (!state.dirty) {
      if (typeof onProceed === "function")
        onProceed();
      return;
    }
    openModal("存在未应用的修改", "当前页面有尚未点击「应用」的参数草稿。是否放弃草稿并离开？", function() {
      if (typeof hooks.discardDrafts === "function") {
        try {
          hooks.discardDrafts();
        } catch (e) {}
      }
      if (typeof onProceed === "function")
        afterLayerBackQuiet(onProceed);
    }, { confirmText: "放弃并离开", cancelText: "留在此页" });
  }
  function closeSubpage() {
    if (!isSubpageOpen())
      return;
    if (layerBackRequestClose("subpage"))
      return;
    closeSubpageDom();
  }
  function requestSubpageBack() {
    if (!isSubpageOpen())
      return;
    confirmLeaveIfDirty(function() {
      closeSubpage();
    });
  }
  function guardSubpageLeave() {
    if (!isSubpageOpen() || !state.dirty)
      return false;
    if (peekLayerBackId() !== "subpage")
      layerBackPush("subpage");
    confirmLeaveIfDirty(function() {
      closeSubpage();
    });
    return true;
  }
  function handleSubpageBackClick() {
    requestSubpageBack();
  }
  function exitSubpageQuiet() {
    if (!isSubpageOpen())
      return;
    closeSubpageDom();
    layerBackDropQuiet("subpage");
  }
  function toggleSubpageGuide() {
    if (!isSubpageOpen())
      return;
    var key = state.subpage;
    var meta = SUBPAGE_META[key];
    var guide = document.querySelector('.guide-card[data-guide-for="' + key + '"]');
    if (!guide)
      return;
    guide.open = !guide.open;
    if (guide.open && meta) {
      var panel = $("tab-" + meta.tab);
      if (panel) {
        try {
          panel.scrollTo({ top: 0, behavior: "smooth" });
        } catch (e) {
          panel.scrollTop = 0;
        }
      }
    }
  }
  function setDirVal(id, text, tone, subText) {
    var el = $(id);
    if (!el)
      return;
    el.textContent = text || "—";
    el.classList.remove("is-ok", "is-warn", "is-muted");
    if (tone === "ok")
      el.classList.add("is-ok");
    else if (tone === "warn")
      el.classList.add("is-warn");
    else if (tone === "muted")
      el.classList.add("is-muted");
    var subEl = $(id + "Sub");
    if (subEl) {
      subEl.textContent = subText || "";
      subEl.hidden = !subText;
    }
  }
  function renderSubpageSummaries(d) {
    if (!d)
      return;
    var matched = matchPreset(d);
    if (state.dirty)
      setDirVal("dirPresetVal", "有未保存更改", "warn");
    else if (matched)
      setDirVal("dirPresetVal", matched.name, "ok");
    else
      setDirVal("dirPresetVal", "自定义", "muted");
    var th = (num(d.CFG_THERMAL_TARGET, 500) / 10).toFixed(1) + "°C";
    var brightOn = d.CFG_BRIGHT_SCREEN_CAP_ENABLE === "1";
    var brightMa = Math.round(num(d.CFG_BRIGHT_SCREEN_CAP_MAX, 8000));
    var brightTxt = brightMa % 1000 === 0 ? brightMa / 1000 + "A" : brightMa + "mA";
    setDirVal("dirChargingThermalVal", th + " · " + (brightOn ? "亮屏 " + brightTxt : "亮屏原厂"), brightOn ? "ok" : "");
    var protos = [];
    if (d.CFG_UFCS_ENABLE !== "0")
      protos.push("UFCS");
    if (d.CFG_VOOC_ENABLE !== "0")
      protos.push("SVOOC");
    if (d.CFG_PPS_ENABLE !== "0")
      protos.push("PPS");
    var protoShort = protos.length === 3 ? "三协议" : protos.length ? protos.join("/") : "无";
    var p55 = pps55wViewState(d);
    var ppsTag = p55.key === "master_off" ? "未接管" : p55.key === "limited" ? "受限" : p55.key === "active" ? "55W 已激活" : p55.key === "ready" ? "55W 可激活" : p55.key === "off" ? "55W 未开启" : "33W";
    var pdSt = pdWiredBoostViewState(d);
    setDirVal("dirChargingProtoVal", protoShort + " · " + ppsTag + (pdSt.dirTag ? " · " + pdSt.dirTag : ""), p55.key === "master_off" ? "muted" : p55.key === "limited" ? "warn" : p55.tone === "ok" || pdSt.active ? "ok" : "");
    if (d.TEMP_FULL_ONCE_ACTIVE === "1") {
      setDirVal("dirChargingLimitVal", "临时充满 100%", "ok");
    } else if (d.CFG_CHARGE_LIMIT_ENABLE === "1") {
      var limSoc = Math.round(num(d.CFG_CHARGE_LIMIT_SOC, 85));
      var limMode = d.CFG_CHARGE_LIMIT_MODE === "suspend" ? "安全停充" : "优先旁路";
      var actTag = d.CHARGE_LIMIT_ACT_MODE === "suspend_mmi" ? "停充中 · " : d.CHARGE_LIMIT_ACT_MODE === "plc_passthrough" ? "旁路中 · " : "";
      setDirVal("dirChargingLimitVal", actTag + limSoc + "% · " + limMode, "ok");
    } else {
      setDirVal("dirChargingLimitVal", "已关闭", "muted");
    }
    if (d.CFG_NIGHT_MODE_ENABLE === "1") {
      var ns = String(d.CFG_NIGHT_START_HM || "23:00");
      var ne = String(d.CFG_NIGHT_END_HM || "07:00");
      var nt = (num(d.CFG_NIGHT_THERMAL_TARGET, 380) / 10).toFixed(1) + "°C";
      setDirVal("dirChargingNightVal", (d.NIGHT_MODE_ACTIVE === "1" ? "生效中 · " : "") + ns + "–" + ne + " · " + nt, "ok");
    } else {
      setDirVal("dirChargingNightVal", "已关闭", "muted");
    }
    if (d.CFG_APP_CHARGE_ENABLE === "1") {
      var cnt = Math.round(num(d.APP_CHARGE_RULE_COUNT, 0));
      setDirVal("dirChargingAppVal", d.APP_CHARGE_ACTIVE === "1" ? "前台命中中" : "已开启 · " + cnt + " 条规则", "ok");
    } else {
      setDirVal("dirChargingAppVal", "已关闭", "muted");
    }
    var uCap = Math.round(num(d.CFG_UFCS_CAP_MAX || d.CFG_CAP_MAX, 13700));
    var hookTxt = d.HOOK_LOADED === "1" ? "KO 钩子就绪" : "用户态降级";
    setDirVal("dirChargingExpertVal", (state.hvUnlocked ? "高压已解锁 · " : "") + hookTxt + " · " + (uCap / 1000).toFixed(1) + "A", state.hvUnlocked ? "warn" : "");
    var isPkr110 = isPkr110Device(d);
    var zramDirTitle = $("dirFeaturesZramTitle");
    if (zramDirTitle)
      zramDirTitle.textContent = isPkr110 ? "ZRAM 与 LZ4KDS 内存压缩" : "ZRAM 内存压缩";
    var zramDirSummary = $("dirFeaturesZramSummary");
    if (zramDirSummary) {
      zramDirSummary.textContent = isPkr110 ? "内存压缩容量、算法与内置 LZ4KDS 侧载" : "内存压缩容量与本机内核支持算法";
    }
    var bState = zramLz4kdsState(d);
    var isSddcDefer = d.ZRAM_LZ4KDS_CONFLICT_KIND === "sddc" || d.ZRAM_LZ4KDS_DEFER_SOURCE === "sddc";
    if (d.ZRAM_LZ4KDS_CONFLICT === "1") {
      setDirVal("dirFeaturesZramVal", isSddcDefer ? "SDDC 已激活 · 已让渡" : "外挂接管 · 已让渡", "warn", "");
    } else if (bState.key === "active") {
      setDirVal("dirFeaturesZramVal", fmtSizeShort(d.ZRAM_SIZE_ACTIVE_MB || d.CFG_ZRAM_SIZE_MB) + " · 内置 LZ4KDS", "ok", "");
    } else if (bState.key === "pending") {
      setDirVal("dirFeaturesZramVal", "待重启生效", "warn", "已写入内置 LZ4KDS，重启后加载");
    } else if (d.CFG_ZRAM_ENABLE === "1") {
      var zMb = d.ZRAM_ACTIVE === "1" ? d.ZRAM_SIZE_ACTIVE_MB : d.CFG_ZRAM_SIZE_MB;
      var zAl = String(d.ZRAM_ALGO_ACTIVE || d.CFG_ZRAM_ALGO || "zstd");
      var zSub = d.ZRAM_ACTIVE === "1" && d.ZRAM_MANAGED !== "1" ? "目标 " + fmtSizeShort(d.CFG_ZRAM_SIZE_MB) + " / " + (d.CFG_ZRAM_ALGO || "—") + "，重新应用后重建" : "";
      setDirVal("dirFeaturesZramVal", fmtSizeShort(zMb) + " · " + zAl, zSub ? "warn" : "ok", zSub);
    } else {
      setDirVal("dirFeaturesZramVal", "已关闭", "muted", "");
    }
    var maxHz = num(d.DISPLAY_MAX_HZ, 0);
    var ocOn = d.CFG_DISPLAY_OC_RESTORE_ENABLE === "1";
    var ocTgt = num(d.CFG_DISPLAY_OC_TARGET_HZ, 0);
    if (ocOn) {
      var hzLabel = ocTgt > 0 ? ocTgt + "Hz" : maxHz > 120 ? maxHz + "Hz" : "自动";
      setDirVal("dirFeaturesDisplayOcVal", "已开启 · " + hzLabel, "ok");
    } else if (maxHz > 120) {
      setDirVal("dirFeaturesDisplayOcVal", maxHz + "Hz · 未开启", "muted");
    } else {
      setDirVal("dirFeaturesDisplayOcVal", "未开启", "muted");
    }
    if (d.CFG_TOUCH_ENABLE !== "0") {
      var tr = Math.round(num(d.CFG_TOUCH_RATE, 360));
      var autoTxt = d.CFG_TOUCH_AUTO_SWITCH === "1" ? " · 按应用" : "";
      setDirVal("dirFeaturesTouchVal", tr + "Hz" + autoTxt, "ok");
    } else {
      setDirVal("dirFeaturesTouchVal", "已关闭", "muted");
    }
    var volCfg = Math.round(num(d.CFG_MEDIA_VOLUME_STEPS, 30));
    var volAct = Math.round(num(d.MEDIA_VOLUME_ACTIVE, 0));
    var volPending = volumePendingState(volCfg, volAct, d.MEDIA_VOLUME_PROP_MANAGED === "1");
    if (volCfg === 0) {
      if (volPending)
        setDirVal("dirFeaturesVolumeVal", "待重启恢复原厂", "warn", "当前 " + volAct + " 阶，重启后恢复原厂");
      else
        setDirVal("dirFeaturesVolumeVal", "原厂", "muted", "");
    } else if (!volPending) {
      setDirVal("dirFeaturesVolumeVal", volCfg + " 阶 · 已生效", "ok", "");
    } else {
      setDirVal("dirFeaturesVolumeVal", volAct > 0 ? "当前 " + volAct + " 阶" : volCfg + " 阶 · 待重启", "warn", volAct > 0 ? "当前 " + volAct + " 阶，重启后目标 " + volCfg + " 阶" : "已保存 " + volCfg + " 阶，重启后生效");
    }
    var sd = resolveShutdownView(d);
    if (sd.on) {
      var termTag = d.CFG_SHUTDOWN_TERM_ENABLE === "1" ? " · 含截止" : "";
      var sdTxt = sd.mv + "mV" + (sd.real ? " · 实读" : "") + (sd.mismatch ? "（目标 " + sd.cfgMv + "）" : "") + termTag;
      setDirVal("dirFeaturesJierongVal", sdTxt, sd.real && !sd.mismatch ? "ok" : "warn");
    } else if (sd.real) {
      setDirVal("dirFeaturesJierongVal", "未强制 · 实读 " + sd.mv + "mV", "muted");
    } else {
      setDirVal("dirFeaturesJierongVal", "已关闭", "muted");
    }
    if (d.CFG_LOW_BATT_HOLD_ENABLE === "1") {
      var psMode = d.CFG_LOW_BATT_HOLD_MODE === "dumpsys" ? "电量伪装" : "原生策略";
      setDirVal("dirFeaturesSuperPsVal", psMode + " · 已开启", "ok");
    } else {
      setDirVal("dirFeaturesSuperPsVal", "已关闭", "muted");
    }
    var curPreset = String(d.PROTO_PRESET_ACTIVE || "auto");
    if ($("protoPresetValue"))
      $("protoPresetValue").textContent = protoPresetLabel(curPreset);
    if (d.RUN_MODE === "disabled") {
      setDirVal("dirDiagHooksVal", "充电接管已停用", "muted");
    } else if (d.RUN_MODE === "failsafe") {
      var isFsBreaker = d.FAILSAFE_MODE === "breaker" || d.CTL_PHASE === "failsafe_latched" || d.LIMIT_CODE === "failsafe_breaker";
      setDirVal("dirDiagHooksVal", isFsBreaker ? "过压熔断交还" : "过压锁存", "warn");
    } else if (d.RUN_MODE === "watchdog") {
      setDirVal("dirDiagHooksVal", "看门狗熔断", "warn");
    } else if (d.RUN_MODE === "user_fallback") {
      setDirVal("dirDiagHooksVal", "用户态降级", "warn");
    } else if (d.RUN_MODE === "ko_ready" || d.RUN_MODE === "ko") {
      setDirVal("dirDiagHooksVal", "KO 钩子就绪", "ok");
    } else if (d.HOOK_LOADED === "1") {
      setDirVal("dirDiagHooksVal", "KO 钩子就绪", "ok");
    } else if (d.RUN_MODE) {
      setDirVal("dirDiagHooksVal", String(d.RUN_MODE), "");
    }
    var svcRunning = num(d.SVC_PID, 0) > 0;
    var zwRunning = num(d.ZW_PID, 0) > 0;
    if (zwRunning) {
      setDirVal("dirDiagLogsVal", "控充活跃中", "ok");
    } else if (svcRunning) {
      setDirVal("dirDiagLogsVal", "守护运行中", "ok");
    } else if (d.PHASE === "stopped" || d.CTL_PHASE === "stopped") {
      setDirVal("dirDiagLogsVal", "服务已停用", "warn");
    } else {
      setDirVal("dirDiagLogsVal", "守护未运行", "muted");
    }
  }
  function initSubpages() {
    mountGuideCards();
    syncTopbar();
    registerLayerBackGuard("subpage", guardSubpageLeave);
    for (var i = 0;i < MANAGED_TABS.length; i++) {
      var idxEl = $(TAB_INDEX_ID[MANAGED_TABS[i]]);
      if (!idxEl)
        continue;
      idxEl.addEventListener("click", function(e) {
        var btn = e.target && e.target.closest ? e.target.closest("[data-open-subpage]") : null;
        if (!btn)
          return;
        var key = btn.getAttribute("data-open-subpage");
        if (key)
          openSubpage(key);
      });
    }
    var backBtn = $("subpageBackBtn");
    if (backBtn)
      backBtn.addEventListener("click", handleSubpageBackClick);
    var guideBtn = $("subpageGuideBtn");
    if (guideBtn)
      guideBtn.addEventListener("click", toggleSubpageGuide);
  }

  // webroot-src/js/v360-pure.js
  var TIMELINE_MAX_LINES = 64;
  var TIMELINE_MAX_VISIBLE = 12;
  function parseTimelineLine(line) {
    var raw = String(line == null ? "" : line).trim();
    if (!raw)
      return null;
    var seg = raw.split("|");
    if (seg.length < 8)
      return null;
    var ts = Number(seg[0]);
    var powerMw = Number(seg[5]);
    var temp01 = Number(seg[6]);
    var soc = Number(seg[7]);
    var event = String(seg[1] || "").trim();
    if (!isFinite(ts) || ts <= 0)
      return null;
    if (!TIMELINE_EVENT_MAP[event])
      return null;
    return {
      ts,
      event,
      phase: String(seg[2] || "").trim(),
      reason: String(seg[3] || "").trim(),
      proto: String(seg[4] || "").trim(),
      powerW: isFinite(powerMw) ? powerMw / 1000 : NaN,
      tempC: isFinite(temp01) ? temp01 / 10 : NaN,
      soc: isFinite(soc) ? soc : NaN
    };
  }
  function parseReasonTimelineKv(kv) {
    var out = [];
    if (!kv)
      return out;
    var n = Math.round(Number(kv.TL_COUNT));
    if (!isFinite(n) || n <= 0)
      return out;
    if (n > TIMELINE_MAX_LINES)
      n = TIMELINE_MAX_LINES;
    for (var i = 1;i <= n; i++) {
      var item = parseTimelineLine(kv["TL_" + i]);
      if (item)
        out.push(item);
    }
    out.sort(function(a, b) {
      return b.ts - a.ts;
    });
    return out;
  }
  function timelineSignature(d) {
    d = d || {};
    return [d.CTL_PHASE || "", d.LIMIT_CODE || "", d.PROTO || "", d.WIRED_ONLINE || ""].join("|");
  }
  function timelineReasonText(code) {
    var k = String(code == null ? "" : code).trim();
    if (!k)
      return "";
    if (Object.prototype.hasOwnProperty.call(TIMELINE_REASON_MAP, k))
      return TIMELINE_REASON_MAP[k];
    if (Object.prototype.hasOwnProperty.call(NOTE_EVENT_MAP, k))
      return NOTE_EVENT_MAP[k];
    if (PHASE_MAP[k])
      return PHASE_MAP[k].text;
    return k;
  }
  function timelinePhaseText(code) {
    var k = String(code == null ? "" : code).trim();
    if (!k)
      return "";
    return PHASE_MAP[k] ? PHASE_MAP[k].text : k;
  }
  function timelineProtoText(code) {
    var k = String(code == null ? "" : code).trim();
    if (!k)
      return "";
    return PROTO_MAP[k] || k;
  }
  function formatTimelinePower(w) {
    if (!isFinite(w))
      return "—";
    return (w >= 0 ? "+" : "") + w.toFixed(1) + " W";
  }
  function formatTimelineMetrics(it) {
    if (!it)
      return "";
    var bits = [];
    bits.push(formatTimelinePower(it.powerW));
    if (isFinite(it.tempC))
      bits.push(it.tempC.toFixed(1) + "°C");
    if (isFinite(it.soc))
      bits.push(Math.round(it.soc) + "%");
    return bits.join(" · ");
  }
  function computeHealthCredibility(d) {
    d = d || {};
    var coeffOk = d.BATT_TERM_COEFF_OK === "1";
    var tableMatch = String(d.BATT_TERM_TABLE_MATCH || "").trim();
    var vbatSrc = String(d.BATT_TERM_VBAT_SRC || "").trim();
    var rawSoh = Number(d.BATT_RAW_SOH);
    var capped = d.BATT_RAW_SOH_CAPPED === "1";
    var qmax = Number(d.BATT_QMAX_MAH);
    var csvSamples = Number(d.CSV_EST_SAMPLES);
    var hasRaw = isFinite(rawSoh) && rawSoh > 0;
    var estimatedSrc = vbatSrc === "config" || vbatSrc === "default_3100";
    var basis = [];
    var limits = [];
    if (coeffOk) {
      if (tableMatch === "exact_model")
        basis.push({ tone: "ok", text: "设备树补偿表精确匹配" });
      else if (tableMatch === "single_fallback")
        basis.push({ tone: "warn", text: "单表回退匹配（未精确命中机型）" });
      else if (tableMatch === "consensus_fallback")
        basis.push({ tone: "warn", text: "多机型共识回退匹配" });
      else if (tableMatch === "none")
        limits.push({ tone: "danger", text: "未匹配设备树补偿表" });
      else
        limits.push({ tone: "warn", text: "补偿表匹配方式未知（旧后端）" });
    } else {
      limits.push({ tone: "danger", text: "未读取到设备树补偿表，无法反推原始值" });
    }
    if (capped)
      limits.push({ tone: "warn", text: "表显封顶 100% 呈下界区间" });
    if (estimatedSrc) {
      limits.push({ tone: "warn", text: vbatSrc === "default_3100" ? "按默认 3100mV 估算档位" : "按配置截止电压估算档位" });
    } else if (vbatSrc === "votable") {
      basis.push({ tone: "ok", text: "截止电压取自实时选票" });
    } else if (vbatSrc === "sysfs") {
      basis.push({ tone: "ok", text: "截止电压取自 sysfs 实读" });
    }
    if (!(qmax > 0))
      limits.push({ tone: "muted", text: "缺少 Qmax" });
    else
      basis.push({ tone: "ok", text: "Qmax 独立口径可用" });
    if (!(csvSamples > 0))
      limits.push({ tone: "muted", text: "缺少有效 CSV 样本" });
    else
      basis.push({ tone: "ok", text: "CSV 库仑积分样本 " + Math.round(csvSamples) + " 份" });
    var grade = "C";
    if (coeffOk && hasRaw && tableMatch !== "none") {
      grade = tableMatch === "exact_model" && !capped && !estimatedSrc ? "A" : "B";
    }
    var gradeText = grade === "A" ? "A 级 · 高可信" : grade === "B" ? "B 级 · 参考级" : "C 级 · 受限";
    var summary = grade === "A" ? "补偿表精确命中且读数完整，模型反推值可直接参考。" : grade === "B" ? "反推口径成立，但存在回退匹配 / 估算档位 / 表显封顶限制，仅作参考区间。" : "缺少补偿表或原始读数不足，仅展示系统表显值，不做反推。";
    return {
      grade,
      gradeText,
      gradeCls: grade.toLowerCase(),
      summary,
      basis,
      limits,
      capped,
      coeffOk
    };
  }
  function healthShareFilename(now) {
    var d = now ? new Date(now) : new Date;
    function p2(n) {
      return n < 10 ? "0" + n : String(n);
    }
    return "menghua-tempo-health-" + d.getFullYear() + p2(d.getMonth() + 1) + p2(d.getDate()) + "-" + p2(d.getHours()) + p2(d.getMinutes()) + ".png";
  }
  var COMPARE_MIN_ROWS = 20;
  var COMPARE_MAX_PICK = 3;
  function isComparableSession(s) {
    return !!s && Number(s.rows) >= COMPARE_MIN_ROWS;
  }
  function sessionSocRange(points) {
    var lo = Infinity, hi = -Infinity;
    var list = Array.isArray(points) ? points : [];
    for (var i = 0;i < list.length; i++) {
      var soc = Number(list[i].soc);
      if (!isFinite(soc))
        continue;
      if (soc < lo)
        lo = soc;
      if (soc > hi)
        hi = soc;
    }
    if (!isFinite(lo) || !isFinite(hi))
      return { startSoc: NaN, endSoc: NaN };
    return { startSoc: lo, endSoc: hi };
  }
  function computeOverlapRange(sessions) {
    var list = Array.isArray(sessions) ? sessions : [];
    var lo = -Infinity, hi = Infinity;
    var count = 0;
    for (var i = 0;i < list.length; i++) {
      var s = list[i];
      if (!s)
        continue;
      var a = Number(s.startSoc), b = Number(s.endSoc);
      if (!isFinite(a) || !isFinite(b))
        continue;
      count++;
      if (a > lo)
        lo = a;
      if (b < hi)
        hi = b;
    }
    if (count < 2 || !isFinite(lo) || !isFinite(hi) || hi <= lo) {
      return { ok: false, startSoc: NaN, endSoc: NaN };
    }
    return { ok: true, startSoc: lo, endSoc: hi };
  }
  function compareMetricValue(pt, metric) {
    if (!pt)
      return NaN;
    if (metric === "temp")
      return Number(pt.temp);
    if (metric === "vbat")
      return Number(pt.vbat) / 1000;
    return Number(pt.power);
  }
  function clipPointsToSoc(points, lo, hi) {
    var out = [];
    var list = Array.isArray(points) ? points : [];
    for (var i = 0;i < list.length; i++) {
      var soc = Number(list[i].soc);
      if (!isFinite(soc))
        continue;
      if (soc < lo || soc > hi)
        continue;
      out.push(list[i]);
    }
    return out;
  }
  var BOOKMARK_KIND_MAP = {
    proto_switch: "协议切换",
    thermal_derate: "温控降流",
    cv_taper: "CV 拐点",
    charge_limit: "停充"
  };
  function bookmarkKindLabel(kind) {
    var k = String(kind == null ? "" : kind).trim();
    return BOOKMARK_KIND_MAP[k] || k || "事件";
  }
  function parseBookmarks(kv) {
    var out = [];
    if (!kv)
      return out;
    var n = Math.round(Number(kv.BOOKMARK_COUNT));
    if (!isFinite(n) || n <= 0)
      return out;
    if (n > 12)
      n = 12;
    for (var i = 1;i <= n; i++) {
      var raw = String(kv["BOOKMARK_" + i] || "").trim();
      if (!raw)
        continue;
      var seg = raw.split("|");
      if (seg.length < 4)
        continue;
      var soc = Number(seg[1]);
      out.push({
        ts: Number(seg[0]) || 0,
        soc: isFinite(soc) ? soc : NaN,
        kind: String(seg[2] || "").trim(),
        detail: seg.slice(3).join("|").trim()
      });
    }
    return out;
  }
  function tempSessionItemLabel(key) {
    var k = String(key == null ? "" : key).trim();
    if (!k)
      return "";
    if (k === "temp_full")
      return "临时充满";
    if (k === "charge_limit_hold")
      return "停充保持";
    if (k === "night_hold")
      return "夜间暂缓停充保持";
    if (k === "app_charge_bypass")
      return "应用旁路";
    if (k.indexOf("proto_") === 0) {
      var preset = k.slice(6);
      var label = PROTO_PRESET_LABELS[preset] || preset;
      return "临时协议 · " + label;
    }
    return k;
  }
  function parseTempSessionItems(raw) {
    var arr = String(raw == null ? "" : raw).split(",");
    var out = [];
    for (var i = 0;i < arr.length; i++) {
      var k = arr[i].trim();
      if (k && out.indexOf(k) < 0)
        out.push(k);
    }
    return out;
  }
  function formatStorageBytes(n) {
    var v = Number(n);
    if (!isFinite(v) || v < 0)
      return "—";
    if (v < 1024)
      return Math.round(v) + " B";
    if (v < 1024 * 1024)
      return (v / 1024).toFixed(1) + " KB";
    if (v < 1024 * 1024 * 1024)
      return (v / (1024 * 1024)).toFixed(1) + " MB";
    return (v / (1024 * 1024 * 1024)).toFixed(2) + " GB";
  }
  function storageBudgetPercent(totalBytes, budgetMb) {
    var t = Number(totalBytes);
    var mb = Number(budgetMb);
    if (!isFinite(t) || t <= 0 || !isFinite(mb) || mb <= 0)
      return 0;
    var pct = t / (mb * 1024 * 1024) * 100;
    if (!isFinite(pct) || pct < 0)
      return 0;
    return Math.min(100, Math.round(pct));
  }
  function numOr(v, fb) {
    if (v === "" || v === null || v === undefined)
      return fb;
    var n = Number(v);
    return isFinite(n) ? n : fb;
  }
  function parseSvoocStat(d) {
    var raw = String(d && d.SVOOC_STAT || "").trim();
    var parts = raw ? raw.split(/\s+/) : [];
    if (parts.length < 3) {
      return { valid: false, currOk: false, fullOk: false, warmOk: false, raw, txbuffKnown: false, txbuffOk: false, warmAct: false, currPatched: false };
    }
    var txIdx = parts.length >= 19 ? 16 : parts.length === 18 ? 15 : -1;
    var txKnown = txIdx >= 0 && /^[01]$/.test(parts[txIdx] || "");
    return {
      valid: true,
      currOk: parts[0] === "1",
      fullOk: parts[1] === "1",
      warmOk: parts[2] === "1",
      raw,
      txbuffKnown: txKnown,
      txbuffOk: txKnown && parts[txIdx] === "1",
      warmAct: parts.length > 9 && parts[9] === "1",
      currPatched: parts.length > 6 && parts[6] === "1"
    };
  }
  function parseTfgState(d) {
    var raw = String(d && d.TFG_STAT || "").trim();
    var tfgT = numOr(d && d.TFG_TEMP, -1);
    var fresh = !(d && d.TFG_FRESH === "0");
    var derating = !!(d && d.TFG_DERATING === "1");
    var deratingKnown = !!(d && (d.TFG_DERATING === "0" || d.TFG_DERATING === "1"));
    if (raw) {
      var parts = raw.split(/\s+/);
      if (parts.length >= 3) {
        var ok = parts[0] === "1";
        var temp01 = Number(parts[1]);
        var seq = Number(parts[2]);
        if (!ok || !isFinite(seq) || seq <= 0 || !isFinite(temp01) || temp01 < 0) {
          return { sampled: false, fresh: false, derating: false, deratingKnown, temp: -1, seq: 0, raw };
        }
        return { sampled: true, fresh, derating, deratingKnown, temp: temp01, seq, raw };
      }
    }
    if (tfgT > 0)
      return { sampled: true, fresh, derating, deratingKnown, temp: tfgT, seq: 0, raw };
    return { sampled: false, fresh: false, derating: false, deratingKnown, temp: -1, seq: 0, raw };
  }

  // webroot-src/js/sessions.js
  var csvScrubEls = null;
  var csvReadoutEls = null;
  var csvSheetBusy = false;
  var csvSheetTimer = null;
  var csvLoadGen = 0;
  var lastCsvListKey = null;
  var csvFilter = defaultCsvFilter();
  var csvFilterBound = false;
  var SVG_NS = "http://www.w3.org/2000/svg";
  function svgNode(name, attrs, text) {
    var el = document.createElementNS(SVG_NS, name);
    if (attrs) {
      for (var k in attrs) {
        if (attrs.hasOwnProperty(k))
          el.setAttribute(k, String(attrs[k]));
      }
    }
    if (text !== undefined && text !== null)
      el.textContent = String(text);
    return el;
  }
  function svgClear(el) {
    while (el.firstChild)
      el.removeChild(el.firstChild);
  }
  function svgEmptyText(el, x, y, msg) {
    svgClear(el);
    el.appendChild(svgNode("text", {
      x,
      y,
      "text-anchor": "middle",
      fill: "var(--mx-text-muted)",
      "font-size": 12
    }, msg));
  }
  function svgCheckIcon() {
    var span = document.createElement("span");
    span.className = "mx-opt__check";
    var svg = svgNode("svg", { viewBox: "0 0 26 26", "aria-hidden": "true" });
    svg.appendChild(svgNode("path", {
      d: "M5.061 13.464 L10.725 18.943 L20.429 7.429",
      fill: "none",
      stroke: "currentColor",
      "stroke-width": "3.25",
      "stroke-linecap": "round",
      "stroke-linejoin": "round",
      pathLength: "1"
    }));
    span.appendChild(svg);
    return span;
  }
  function svgTrashIcon() {
    var svg = svgNode("svg", {
      viewBox: "0 0 24 24",
      fill: "none",
      stroke: "currentColor",
      "stroke-width": "2",
      "stroke-linecap": "round",
      "stroke-linejoin": "round",
      "aria-hidden": "true"
    });
    svg.appendChild(svgNode("polyline", { points: "3 6 5 6 21 6" }));
    svg.appendChild(svgNode("path", { d: "M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6" }));
    svg.appendChild(svgNode("path", { d: "M10 11v6" }));
    svg.appendChild(svgNode("path", { d: "M14 11v6" }));
    svg.appendChild(svgNode("path", { d: "M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2" }));
    return svg;
  }
  function renderCsvStatsCells(pairs) {
    var statsHost = $("csvStats");
    if (!statsHost)
      return;
    statsHost.textContent = "";
    for (var i = 0;i < pairs.length; i++) {
      var cell = document.createElement("div");
      cell.className = "csv-stat-cell";
      var sp = document.createElement("span");
      sp.textContent = pairs[i][0];
      var b = document.createElement("b");
      b.textContent = pairs[i][1];
      cell.appendChild(sp);
      cell.appendChild(b);
      statsHost.appendChild(cell);
    }
  }
  function resetCsvUiEmpty(msg) {
    csvLoadGen++;
    state.csvDetail = null;
    state.csvPoints = [];
    renderCsvStatsCells([
      ["采样点数", "—"],
      ["峰值功率", "—"],
      ["峰值温度", "—"],
      ["协议与计时", "—"]
    ]);
    if ($("csvSvg")) {
      svgEmptyText($("csvSvg"), 170, 62, msg || "暂无充电会话记录");
    }
  }
  function updateCsvActionButtons(hasCsv) {
    if ($("exportCsvBtn"))
      $("exportCsvBtn").disabled = !hasCsv;
    if ($("deleteCsvBtn"))
      $("deleteCsvBtn").disabled = !hasCsv;
  }
  function renderCsvSelectFromLinesRaw(csvLines, key) {
    var sel = $("csvSelect");
    var prevVal = sel.value;
    if (key === lastCsvListKey && sel.options.length > 0) {
      updateCsvActionButtons(!!prevVal);
      return prevVal;
    }
    lastCsvListKey = key;
    sel.textContent = "";
    for (var j = 0;j < csvLines.length; j++) {
      var parts = csvLines[j].slice(4).split("|");
      var opt = document.createElement("option");
      opt.value = parts[0];
      opt.textContent = parts[0] + " (" + (parts[1] || 0) + " 行)";
      sel.appendChild(opt);
    }
    if (csvLines.length > 0) {
      if (prevVal) {
        for (var k = 0;k < sel.options.length; k++) {
          if (sel.options[k].value === prevVal) {
            sel.value = prevVal;
            break;
          }
        }
      }
      updateCsvActionButtons(true);
      return sel.value;
    }
    var emptyOpt = document.createElement("option");
    emptyOpt.value = "";
    emptyOpt.textContent = "暂无充电 CSV 记录";
    sel.appendChild(emptyOpt);
    updateCsvActionButtons(false);
    resetCsvUiEmpty();
    return "";
  }
  function fillCsvFilterChipGroup(host, presets, activeValue, attr) {
    if (!host)
      return;
    host.textContent = "";
    for (var i = 0;i < presets.length; i++) {
      var p = presets[i];
      var btn = document.createElement("button");
      btn.type = "button";
      btn.className = "chip-btn" + (p.value === activeValue ? " active" : "");
      btn.textContent = p.label;
      btn.setAttribute(attr, p.value);
      btn.setAttribute("aria-pressed", p.value === activeValue ? "true" : "false");
      host.appendChild(btn);
    }
  }
  function renderCsvFilterControls(prefix, baseList, filter, matchedCount) {
    var base = Array.isArray(baseList) ? baseList : [];
    var f = filter || defaultCsvFilter();
    var months = extractSessionMonths(base, 6);
    var monthSet = {};
    for (var mi = 0;mi < months.length; mi++)
      monthSet[months[mi].value] = true;
    if (String(f.range || "").indexOf("month:") === 0 && !monthSet[f.range])
      f.range = "all";
    var rangePresets = CSV_RANGE_PRESETS.slice();
    for (var mj = 0;mj < months.length; mj++) {
      rangePresets.push({ value: months[mj].value, label: months[mj].label });
    }
    fillCsvFilterChipGroup($(prefix + "FilterRange"), rangePresets, f.range, "data-csv-range");
    fillCsvFilterChipGroup($(prefix + "FilterProto"), CSV_PROTO_PRESETS, f.proto, "data-csv-proto");
    var countEl = $(prefix + "FilterCount");
    if (countEl)
      countEl.textContent = csvFilterCountText(matchedCount, base.length);
  }
  function syncCsvFilterInput(prefix, filter) {
    var input = $(prefix + "FilterSearch");
    if (input)
      input.value = String(filter && filter.query != null ? filter.query : "");
  }
  function bindCsvFilterEvents(prefix, filter, onChange) {
    var search = $(prefix + "FilterSearch");
    if (search && search.getAttribute("data-csv-filter-bound") !== "1") {
      search.setAttribute("data-csv-filter-bound", "1");
      search.addEventListener("input", function() {
        filter.query = String(this.value || "");
        if (typeof onChange === "function")
          onChange();
      });
    }
    var rangeHost = $(prefix + "FilterRange");
    if (rangeHost && rangeHost.getAttribute("data-csv-filter-bound") !== "1") {
      rangeHost.setAttribute("data-csv-filter-bound", "1");
      rangeHost.addEventListener("click", function(e) {
        var btn = e.target && e.target.closest ? e.target.closest("[data-csv-range]") : null;
        if (!btn || !rangeHost.contains(btn))
          return;
        filter.range = btn.getAttribute("data-csv-range") || "all";
        if (typeof onChange === "function")
          onChange();
      });
    }
    var protoHost = $(prefix + "FilterProto");
    if (protoHost && protoHost.getAttribute("data-csv-filter-bound") !== "1") {
      protoHost.setAttribute("data-csv-filter-bound", "1");
      protoHost.addEventListener("click", function(e) {
        var btn = e.target && e.target.closest ? e.target.closest("[data-csv-proto]") : null;
        if (!btn || !protoHost.contains(btn))
          return;
        filter.proto = btn.getAttribute("data-csv-proto") || "all";
        if (typeof onChange === "function")
          onChange();
      });
    }
  }
  function createCsvFilterEmptyButton(onClear) {
    var btn = document.createElement("button");
    btn.type = "button";
    btn.className = "csv-filter-empty";
    btn.textContent = "无匹配的充电会话，点此清空筛选";
    btn.addEventListener("click", function() {
      if (typeof onClear === "function")
        onClear();
    });
    return btn;
  }
  function appendCsvOptionContent(btn, it) {
    var optText = document.createElement("span");
    optText.className = "mx-opt__text";
    var optTitle = document.createElement("span");
    optTitle.className = "mx-opt__title";
    optTitle.textContent = it && it.name != null ? String(it.name) : "";
    var optSummary = document.createElement("span");
    optSummary.className = "mx-opt__summary";
    optSummary.textContent = csvSessionSummary(it);
    optText.appendChild(optTitle);
    optText.appendChild(optSummary);
    var note = it && it.userNote != null ? String(it.userNote).trim() : "";
    if (note) {
      var chip = document.createElement("span");
      chip.className = "csv-note-chip";
      chip.textContent = "\uD83D\uDCDD " + note;
      optText.appendChild(chip);
    }
    btn.appendChild(optText);
  }
  function renderCsvOptions() {
    var box = $("csvOptions");
    if (!box)
      return;
    box.textContent = "";
    var all = Array.isArray(state.csvSessionsCache) ? state.csvSessionsCache : [];
    var matched = filterCsvSessions(all, csvFilter, Date.now());
    renderCsvFilterControls("csv", all, csvFilter, matched.length);
    if (!all.length)
      return;
    if (!matched.length) {
      box.appendChild(createCsvFilterEmptyButton(function() {
        resetCsvFilter(csvFilter);
        syncCsvFilterInput("csv", csvFilter);
        renderCsvOptions();
      }));
      return;
    }
    var sel = $("csvSelect");
    var current = sel ? sel.value : "";
    var groups = groupCsvSessionsByDate(matched);
    for (var gi = 0;gi < groups.length; gi++) {
      var grp = groups[gi];
      var gHead = document.createElement("div");
      gHead.className = "csv-date-group-head";
      gHead.textContent = grp.label + "（" + grp.items.length + " 份）";
      box.appendChild(gHead);
      for (var i = 0;i < grp.items.length; i++) {
        var it = grp.items[i];
        var nm = it.name;
        var rowWrap = document.createElement("div");
        rowWrap.className = "mx-opt-row";
        var btn = document.createElement("button");
        btn.type = "button";
        btn.className = "mx-opt";
        btn.setAttribute("role", "option");
        btn.setAttribute("data-v", nm);
        btn.setAttribute("aria-selected", nm === current ? "true" : "false");
        btn.appendChild(svgCheckIcon());
        appendCsvOptionContent(btn, it);
        btn.addEventListener("click", function() {
          var v = this.getAttribute("data-v");
          var s = $("csvSelect");
          if (s)
            s.value = v;
          markCsvSelected();
          closeCsvSheet();
          loadCsvData(v);
        });
        var delBtn = document.createElement("button");
        delBtn.type = "button";
        delBtn.className = "mx-opt__del";
        delBtn.setAttribute("data-del", nm);
        delBtn.setAttribute("aria-label", "删除 " + nm);
        delBtn.setAttribute("title", "删除此记录");
        delBtn.appendChild(svgTrashIcon());
        delBtn.addEventListener("click", function(ev) {
          ev.stopPropagation();
          var targetFile = this.getAttribute("data-del");
          requestDeleteCsv(targetFile);
        });
        rowWrap.appendChild(btn);
        rowWrap.appendChild(delBtn);
        box.appendChild(rowWrap);
      }
    }
  }
  function updateCsvSessionNote(name, note) {
    var list = Array.isArray(state.csvSessionsCache) ? state.csvSessionsCache : [];
    for (var i = 0;i < list.length; i++) {
      if (list[i] && list[i].name === name) {
        list[i].userNote = String(note == null ? "" : note);
        break;
      }
    }
  }
  function bindCsvFilterBar() {
    if (csvFilterBound)
      return;
    bindCsvFilterEvents("csv", csvFilter, function() {
      renderCsvOptions();
    });
    csvFilterBound = true;
  }
  function syncCsvSheet(csvLines, metaLines, current) {
    var list = parseCsvSessionLines(csvLines.concat(metaLines || []));
    var i;
    state.csvSessionsCache = list;
    renderCsvOptions();
    var lbl = $("csvSelectValue");
    if (lbl)
      lbl.textContent = current || "暂无会话";
    var sm = $("csvSelectSummary");
    if (sm) {
      var cur = null;
      for (i = 0;i < list.length; i++)
        if (list[i].name === current)
          cur = list[i];
      sm.textContent = cur ? (cur.rows || 0) + " 条采样 · 共 " + list.length + " 份会话" : "暂无充电会话记录；插入充电器持续充电后自动生成首条记录";
    }
    return current || "";
  }
  function markCsvSelected() {
    var sel = $("csvSelect");
    var cur = sel ? sel.value : "";
    var box = $("csvOptions");
    if (!box)
      return;
    var opts = box.querySelectorAll(".mx-opt");
    for (var i = 0;i < opts.length; i++) {
      opts[i].setAttribute("aria-selected", opts[i].getAttribute("data-v") === cur ? "true" : "false");
    }
    if ($("csvSelectValue"))
      $("csvSelectValue").textContent = cur || "—";
  }
  function openCsvSheet() {
    if (csvSheetBusy)
      return;
    var layer = $("csvSheet");
    var all = Array.isArray(state.csvSessionsCache) ? state.csvSessionsCache : [];
    if (!layer || !$("csvOptions") || !all.length) {
      toast("暂无充电会话记录");
      return;
    }
    resetCsvFilter(csvFilter);
    syncCsvFilterInput("csv", csvFilter);
    renderCsvOptions();
    var sheet = layer.querySelector(".mx-sheet");
    var wasHidden = layer.hidden;
    if (csvSheetTimer) {
      clearTimeout(csvSheetTimer);
      csvSheetTimer = null;
    }
    layer.classList.remove("is-open");
    sheet.classList.remove("is-in", "is-out");
    markCsvSelected();
    layer.hidden = false;
    if (wasHidden)
      layerBackPush("csvSheet");
    $("csvSelectTrigger").setAttribute("aria-expanded", "true");
    syncScrollLock();
    pushModalFocus(layer);
    var started = false;
    function startAnim() {
      if (started)
        return;
      started = true;
      layer.classList.add("is-open");
      sheet.classList.add("is-in");
      var cur = $("csvOptions").querySelector('[aria-selected="true"]');
      if (cur && cur.scrollIntoView)
        cur.scrollIntoView({ block: "center" });
    }
    requestAnimationFrame(function() {
      requestAnimationFrame(startAnim);
    });
    csvSheetTimer = setTimeout(startAnim, 32);
  }
  function closeCsvSheet() {
    var layer = $("csvSheet");
    if (!layer || layer.hidden || csvSheetBusy)
      return;
    if (layerBackRequestClose("csvSheet"))
      return;
    csvSheetBusy = true;
    if (csvSheetTimer) {
      clearTimeout(csvSheetTimer);
      csvSheetTimer = null;
    }
    var sheet = layer.querySelector(".mx-sheet");
    sheet.classList.remove("is-in");
    sheet.classList.add("is-out");
    layer.classList.remove("is-open");
    setTimeout(function() {
      layer.hidden = true;
      sheet.classList.remove("is-out");
      if ($("csvSelectTrigger"))
        $("csvSelectTrigger").setAttribute("aria-expanded", "false");
      csvSheetBusy = false;
      popModalFocus(layer);
      syncScrollLock();
    }, 270);
  }
  function renderCsvSelectFromLines(lines) {
    var csvLines = [];
    var metaLines = [];
    for (var i = 0;i < lines.length; i++) {
      if (lines[i].indexOf("CSV=") === 0)
        csvLines.push(lines[i]);
      else if (lines[i].indexOf("CSVMETA=") === 0)
        metaLines.push(lines[i]);
    }
    var key = csvLines.join(`
`) + `
--
` + metaLines.join(`
`);
    var sel = $("csvSelect");
    var unchanged = key === lastCsvListKey && sel && sel.options.length > 0;
    var v = renderCsvSelectFromLinesRaw(csvLines, key);
    if (!unchanged) {
      syncCsvSheet(csvLines, metaLines, v);
    } else {
      markCsvSelected();
    }
    return v;
  }
  function pad22(n) {
    return n < 10 ? "0" + n : String(n);
  }
  function fmtClock(tsSec, withDate) {
    var t = Number(tsSec);
    if (!isFinite(t) || t <= 0)
      return "—";
    if (t < 1e9)
      return fmtDuration(Math.round(t));
    var d = new Date(t * 1000);
    if (isNaN(d.getTime()))
      return "—";
    var hm = pad22(d.getHours()) + ":" + pad22(d.getMinutes()) + ":" + pad22(d.getSeconds());
    return withDate ? pad22(d.getMonth() + 1) + "-" + pad22(d.getDate()) + " " + hm : hm;
  }
  function fmtDuration(sec) {
    var s = Math.max(0, Math.round(Number(sec) || 0));
    var h = Math.floor(s / 3600);
    var m = Math.floor(s % 3600 / 60);
    var r = s % 60;
    if (h > 0)
      return h + "h " + pad22(m) + "m";
    if (m > 0)
      return m + "m " + pad22(r) + "s";
    return r + "s";
  }
  function resolveCsvSeries(kv) {
    var cand = kv && kv.CELL_SERIES;
    if (cand === undefined || cand === null || cand === "") {
      cand = state.status && state.status.CELL_SERIES;
    }
    var n = Number(cand);
    return n === 1 || n === 2 ? n : 2;
  }
  function parseCsvPoints(rows, series) {
    var s = series === 1 || series === 2 ? series : 2;
    var out = [];
    for (var i = 0;i < rows.length; i++) {
      var c = rows[i].split(",");
      var s0 = String(c[0] || "").trim(), s1 = String(c[1] || "").trim(), s2 = String(c[2] || "").trim();
      if (!/^[0-9]+(\.[0-9]+)?$/.test(s0) || !/^[0-9]+$/.test(s1) || !/^[0-9]+$/.test(s2))
        continue;
      if (Number(s2) <= 0)
        continue;
      var vb = num(c[2], 0);
      var ib = Math.abs(num(c[3], 0));
      out.push({
        ts: num(c[0], 0),
        soc: num(c[1], 0),
        vbat: vb,
        ibat: ib,
        temp: num(c[4], 0) / 10,
        vbus: num(c[5], 0),
        chgtype: String(c[6] || "").trim(),
        target: num(c[7], 0),
        note: c.length > 8 ? c.slice(8).join(",").trim() : "",
        power: s * vb * ib / 1e6
      });
    }
    return out;
  }
  function renderCsvBookmarks() {
    var box = $("csvBookmarks");
    if (!box)
      return;
    var detail = state.csvDetail;
    var list = detail && Array.isArray(detail.bookmarks) ? detail.bookmarks : [];
    box.textContent = "";
    if (!list.length) {
      box.hidden = true;
      return;
    }
    box.removeAttribute("hidden");
    var head = document.createElement("span");
    head.className = "csv-bm-head";
    head.textContent = "自动事件书签";
    box.appendChild(head);
    for (var i = 0;i < list.length; i++) {
      var bm = list[i];
      var chip = document.createElement("span");
      chip.className = "csv-bm-chip";
      var bits = [bm.ts > 0 ? fmtClock(bm.ts, false).slice(0, 5) : "—"];
      if (isFinite(bm.soc))
        bits.push(Math.round(bm.soc) + "%");
      bits.push(bookmarkKindLabel(bm.kind));
      if (bm.detail)
        bits.push(bm.detail);
      chip.textContent = bits.join(" · ");
      box.appendChild(chip);
    }
  }
  function syncCsvNoteInput() {
    var input = $("csvNoteInput");
    if (!input)
      return;
    if (document.activeElement === input)
      return;
    var detail = state.csvDetail;
    input.value = detail && detail.userNote ? detail.userNote : "";
  }
  function saveCsvNote() {
    var detail = state.csvDetail;
    var input = $("csvNoteInput");
    if (!detail || !detail.file) {
      toast("暂无可保存备注的会话");
      return;
    }
    if (!isValidCsvName(detail.file)) {
      toast("无效的记录文件名");
      return;
    }
    var note = input ? String(input.value || "").replace(/[\r\n]+/g, " ").trim() : "";
    if (note.length > 80) {
      toast("备注最多 80 个字符，请精简后再保存");
      return;
    }
    enqueueMutation(async function() {
      setBusy(true);
      try {
        var res = await execAsync(shArgs(["csv_note_set", detail.file, note]), 12000);
        var kv = parseKV(res.out);
        if (!isCmdOk(res, kv)) {
          toast(formatCmdError(res, kv, "保存备注失败"));
          return;
        }
        detail.userNote = kv.NOTE !== undefined ? String(kv.NOTE || "") : note;
        if (input)
          input.value = detail.userNote;
        updateCsvSessionNote(detail.file, detail.userNote);
        renderCsvOptions();
        toast(detail.userNote ? "备注已保存" : "备注已清空");
      } finally {
        setBusy(false);
      }
    });
  }
  function getSeriesVal(pt, key) {
    if (key === "power")
      return pt.power;
    if (key === "current")
      return pt.ibat;
    if (key === "temp")
      return pt.temp;
    if (key === "soc")
      return pt.soc;
    return pt.vbat / 1000;
  }
  function createKvCell(label, valueText, subText) {
    var cell = document.createElement("div");
    cell.className = "kv-cell";
    var sp = document.createElement("span");
    sp.textContent = label;
    var b = document.createElement("b");
    b.textContent = valueText;
    cell.appendChild(sp);
    cell.appendChild(b);
    if (subText) {
      var sm = document.createElement("small");
      sm.textContent = subText;
      cell.appendChild(sm);
    }
    return cell;
  }
  function renderCsvDetailKpis(kv, points) {
    var grid = $("csvDetailGrid");
    if (!grid)
      return;
    grid.textContent = "";
    var proto = PROTO_MAP[kv.PROTO] || (kv.PROTO || "—");
    var durS = num(kv.DURATION_S, 0);
    var startSoc = num(kv.START_SOC, points.length ? points[0].soc : 0);
    var endSoc = num(kv.END_SOC, points.length ? points[points.length - 1].soc : 0);
    var dSoc = endSoc - startSoc;
    var ah = num(kv.CHARGE_AH, 0).toFixed(3);
    var wh = num(kv.CHARGE_WH, 0).toFixed(2);
    var minV = (num(kv.MIN_VBAT_MV, 0) / 1000).toFixed(2);
    var maxV = (num(kv.MAX_VBAT_MV, 0) / 1000).toFixed(2);
    var peakVbus = (num(kv.PEAK_VBUS_MV, 0) / 1000).toFixed(1);
    var fccRaw = kv.EST_FCC_AH || "NA";
    var fccVal = fccRaw !== "NA" ? "~" + fccRaw + " Ah" : "样本不足";
    var cvSocRaw = kv.CV_ONLY_SOC || "NA";
    var cvShort = cvSocRaw !== "NA" ? cvSocRaw + "%" : "—";
    var badRows = num(kv.BAD_ROWS, 0);
    grid.appendChild(createKvCell("充电耗时", fmtDuration(durS), proto + " · " + valOr(kv.ROWS, points.length) + " 采样点"));
    grid.appendChild(createKvCell("电量变化", startSoc + "% → " + endSoc + "%", "净充入 " + (dSoc >= 0 ? "+" : "") + dSoc + "%"));
    grid.appendChild(createKvCell("充入容量", ah + " Ah", "能量 " + wh + " Wh"));
    grid.appendChild(createKvCell("峰值功率", valOr(kv.PEAK_W, "0.0") + " W", "峰值电流 " + valOr(kv.PEAK_MA, "0") + " mA"));
    grid.appendChild(createKvCell("温度区间", valOr(kv.MIN_T, "0.0") + " – " + valOr(kv.PEAK_T, "0.0") + " ℃", minV + "–" + maxV + "V · VBUS ≤" + peakVbus + "V"));
    grid.appendChild(createKvCell("等效满充容量", fccVal, "保护 " + valOr(kv.PROTECT_HITS, 0) + " · TR " + valOr(kv.TIMER_DONE, 0) + " · CV " + cvShort + (badRows > 0 ? " · 跳 " + badRows : "")));
  }
  function niceCeil(v, steps) {
    for (var i = 0;i < steps.length; i++) {
      if (v <= steps[i])
        return steps[i];
    }
    var m = steps[steps.length - 1];
    return Math.ceil(v / m) * m;
  }
  function buildScrubOverlay(svg) {
    var g = document.createElementNS("http://www.w3.org/2000/svg", "g");
    g.setAttribute("id", "csvScrubGroup");
    var line = document.createElementNS("http://www.w3.org/2000/svg", "line");
    line.setAttribute("stroke", "var(--mx-text-muted)");
    line.setAttribute("stroke-width", "1.2");
    line.setAttribute("stroke-dasharray", "3 2");
    line.style.display = "none";
    g.appendChild(line);
    var dots = {};
    for (var i = 0;i < CSV_SERIES_META.length; i++) {
      var k = CSV_SERIES_META[i].key;
      var cir = document.createElementNS("http://www.w3.org/2000/svg", "circle");
      cir.setAttribute("r", "3.6");
      cir.setAttribute("fill", CSV_SERIES_META[i].color);
      cir.setAttribute("stroke", "var(--mx-surface)");
      cir.setAttribute("stroke-width", "1.5");
      cir.style.display = "none";
      g.appendChild(cir);
      dots[k] = cir;
    }
    svg.appendChild(g);
    csvScrubEls = { g, line, dots };
  }
  function syncSeriesChipsUi() {
    var bar = $("csvSeriesBar");
    if (!bar)
      return;
    var btns = bar.querySelectorAll(".series-chip");
    for (var i = 0;i < btns.length; i++) {
      var k = btns[i].getAttribute("data-series");
      btns[i].classList.toggle("active", !!state.csvSeries[k]);
    }
  }
  function buildReadoutDom() {
    var box = $("csvDetailReadout");
    if (!box)
      return;
    box.textContent = "";
    var top = document.createElement("div");
    top.className = "readout-top";
    var timeEl = document.createElement("span");
    var noteEl = document.createElement("span");
    noteEl.className = "readout-note";
    noteEl.hidden = true;
    top.appendChild(timeEl);
    top.appendChild(noteEl);
    var metrics = document.createElement("div");
    metrics.className = "readout-metrics";
    var vals = {};
    var spec = [["power", "功率(包)", "W"], ["ibat", "电流", "mA"], ["vbat", "单芯电压", "V"], ["temp", "温度", "°C"], ["vbus", "VBUS", "V"], ["target", "目标电流", "mA"]];
    for (var i = 0;i < spec.length; i++) {
      var wrap = document.createElement("span");
      var em = document.createElement("span");
      em.className = "ro-k";
      em.textContent = spec[i][1] + " ";
      var b = document.createElement("b");
      wrap.appendChild(em);
      wrap.appendChild(b);
      metrics.appendChild(wrap);
      vals[spec[i][0]] = b;
    }
    box.appendChild(top);
    box.appendChild(metrics);
    csvReadoutEls = { box, timeEl, noteEl, vals };
  }
  function tempBucketDomain(points) {
    var lo = Infinity, hi = -Infinity;
    for (var i = 0;i < points.length; i++) {
      var v = points[i].temp;
      if (v < lo)
        lo = v;
      if (v > hi)
        hi = v;
    }
    if (!isFinite(lo) || !isFinite(hi))
      return { lo: 20, hi: 60 };
    var a2 = Math.floor(lo / 20) * 20, b2 = Math.ceil(hi / 20) * 20;
    if (b2 - a2 < 20)
      b2 = a2 + 20;
    return { lo: a2, hi: b2 };
  }
  function renderCsvDetailChart() {
    var svg = $("csvDetailSvg");
    if (!svg)
      return;
    var detail = state.csvDetail;
    var points = detail ? detail.points : [];
    var kv = detail ? detail.kv : {};
    if (!points.length) {
      runtime.csvDetailPlot = null;
      csvScrubEls = null;
      svgEmptyText(svg, 180, 102, "该会话暂无有效采样点");
      updateCsvScrubVisual();
      return;
    }
    var active = [];
    for (var si = 0;si < CSV_SERIES_META.length; si++) {
      if (state.csvSeries[CSV_SERIES_META[si].key])
        active.push(CSV_SERIES_META[si]);
    }
    if (!active.length)
      active.push(CSV_SERIES_META[0]);
    var W = 360, H = 198, padL = 21, padR = 10, padT = 27, padB = 20;
    var plotW = W - padL - padR, plotH = H - padT - padB;
    var maxP = 0, maxI = 0;
    for (var k = 0;k < points.length; k++) {
      if (points[k].power > maxP)
        maxP = points[k].power;
      if (points[k].ibat > maxI)
        maxI = points[k].ibat;
    }
    maxP = Math.max(maxP, num(kv.PEAK_W, 0));
    var axP = niceCeil(maxP * 1.06, [20, 30, 40, 60, 80, 100, 120, 140, 160, 200]);
    var domains = {
      temp: tempBucketDomain(points),
      soc: { lo: 0, hi: 100 },
      vbat: { lo: 2.8, hi: 5 },
      current: { lo: 0, hi: niceCeil(Math.max(1000, maxI * 1.05), [2000, 4000, 6000, 8000, 1e4, 12000, 14000]) }
    };
    var t0 = points[0].ts, t1 = points[points.length - 1].ts;
    var useTs = points.length > 1 && t1 > t0 && t0 > 0;
    var px = [], ysArr = {};
    for (var aj = 0;aj < active.length; aj++)
      ysArr[active[aj].key] = [];
    for (var p2 = 0;p2 < points.length; p2++) {
      var pt = points[p2];
      var rx = points.length === 1 ? 0.5 : useTs ? (pt.ts - t0) / (t1 - t0) : p2 / (points.length - 1);
      rx = Math.max(0, Math.min(1, rx));
      var x = padL + rx * plotW;
      px.push(x);
      for (var aj2 = 0;aj2 < active.length; aj2++) {
        var mm = active[aj2], val, ry;
        if (mm.key === "power") {
          val = pt.power;
          ry = val / axP;
        } else {
          var d = domains[mm.key] || { lo: 0, hi: 1 };
          val = getSeriesVal(pt, mm.key);
          ry = (val - d.lo) / (d.hi - d.lo || 1);
        }
        ry = Math.max(0, Math.min(1, ry));
        var yy2 = mm.key === "power" ? H - padB - ry * plotH : padT + (1 - ry) * plotH * 0.92;
        ysArr[mm.key].push(yy2);
      }
    }
    runtime.csvDetailPlot = { W, H, padL, padR, padT, padB, active, px, ys: ysArr, rect: null };
    svgClear(svg);
    for (var g2 = 0;g2 <= 4; g2++) {
      var gy = padT + g2 / 4 * plotH;
      svg.appendChild(svgNode("line", {
        x1: padL,
        y1: gy.toFixed(1),
        x2: W - padR,
        y2: gy.toFixed(1),
        stroke: "var(--mx-border)",
        "stroke-width": 1
      }));
    }
    if (state.csvSeries.power) {
      for (var gl = 0;gl <= 4; gl++) {
        var lv = axP * (4 - gl) / 4;
        svg.appendChild(svgNode("text", {
          x: padL - 4,
          y: (padT + gl / 4 * plotH + 3).toFixed(1),
          "text-anchor": "end",
          fill: "var(--mx-text-muted)",
          "font-size": 9
        }, Math.round(lv)));
      }
      svg.appendChild(svgNode("text", {
        x: 2,
        y: 9,
        "text-anchor": "start",
        fill: "var(--mx-text-muted)",
        "font-size": 9,
        "font-weight": 600
      }, "功率 W"));
    }
    for (var ci = 0;ci < active.length; ci++) {
      var m2 = active[ci];
      var xs2 = px, ys2 = ysArr[m2.key];
      var n2 = xs2.length;
      if (n2 === 0)
        continue;
      if (n2 === 1) {
        svg.appendChild(svgNode("circle", {
          cx: xs2[0].toFixed(1),
          cy: ys2[0].toFixed(1),
          r: 2,
          fill: m2.color
        }));
        continue;
      }
      var dpath = "M" + xs2[0].toFixed(1) + "," + ys2[0].toFixed(1);
      for (var ii = 0;ii < n2 - 1; ii++) {
        var p0x = ii > 0 ? xs2[ii - 1] : xs2[ii];
        var p0y = ii > 0 ? ys2[ii - 1] : ys2[ii];
        var p1x = xs2[ii], p1y = ys2[ii];
        var p2x = xs2[ii + 1], p2y = ys2[ii + 1];
        var p3x = ii + 2 < n2 ? xs2[ii + 2] : p2x;
        var p3y = ii + 2 < n2 ? ys2[ii + 2] : p2y;
        var c1x = p1x + (p2x - p0x) / 6;
        var c1y = p1y + (p2y - p0y) / 6;
        var c2x = p2x - (p3x - p1x) / 6;
        var c2y = p2y - (p3y - p1y) / 6;
        dpath += " C" + c1x.toFixed(1) + "," + c1y.toFixed(1) + " " + c2x.toFixed(1) + "," + c2y.toFixed(1) + " " + p2x.toFixed(1) + "," + p2y.toFixed(1);
      }
      svg.appendChild(svgNode("path", {
        d: dpath,
        fill: "none",
        stroke: m2.color,
        "stroke-width": m2.key === "power" ? 1.7 : 1.2,
        "stroke-linejoin": "round",
        "stroke-linecap": "round"
      }));
    }
    var placed = [];
    for (var ti = 0;ti < active.length; ti++) {
      var mm2 = active[ti];
      var hiIdx = -1, loIdx = -1, hiV = -Infinity, loV = Infinity;
      for (var qi = 0;qi < points.length; qi++) {
        var qv = getSeriesVal(points[qi], mm2.key);
        if (qv > hiV) {
          hiV = qv;
          hiIdx = qi;
        }
        if (qv < loV) {
          loV = qv;
          loIdx = qi;
        }
      }
      var tagAt = function(idx2, isMax) {
        if (idx2 < 0 || ysArr[mm2.key][idx2] === undefined)
          return;
        var yy = ysArr[mm2.key][idx2];
        var v = getSeriesVal(points[idx2], mm2.key);
        var txt = mm2.key === "power" ? v.toFixed(1) + "W" : mm2.key === "current" ? Math.round(v) + "mA" : mm2.key === "temp" ? v.toFixed(1) + "℃" : mm2.key === "soc" ? Math.round(v) + "%" : v.toFixed(3) + "V";
        svg.appendChild(svgNode("circle", {
          cx: px[idx2].toFixed(1),
          cy: yy.toFixed(1),
          r: 2.4,
          fill: mm2.color
        }));
        var tx = Math.max(padL + 20, Math.min(W - padR - 18, px[idx2]));
        var topL = padT + 4, botL = H - padB + 2;
        var ty = isMax ? yy - 5 : yy + 9;
        for (var attempt = 0;attempt < 4; attempt++) {
          var clash = false;
          for (var qq = 0;qq < placed.length; qq++) {
            if (Math.abs(placed[qq].y - ty) < 8 && Math.abs(placed[qq].x - tx) < 46) {
              clash = true;
              break;
            }
          }
          if (!clash)
            break;
          ty += isMax ? -9 : 9;
        }
        if (ty > botL)
          ty = yy - 5;
        if (ty < topL)
          ty = yy + 9;
        ty = Math.max(topL, Math.min(botL, ty));
        placed.push({ x: tx, y: ty });
        svg.appendChild(svgNode("text", {
          x: tx.toFixed(1),
          y: ty.toFixed(1),
          "text-anchor": "middle",
          fill: mm2.color,
          "font-size": 8,
          "font-weight": 700
        }, txt));
      };
      tagAt(hiIdx, true);
      if (loIdx !== hiIdx)
        tagAt(loIdx, false);
    }
    var xShort = t1 - t0 < 120;
    var fmtX = function(ts) {
      var s = fmtClock(ts, false);
      return xShort ? s : s.slice(0, 5);
    };
    svg.appendChild(svgNode("text", {
      x: padL,
      y: H - 5,
      "text-anchor": "start",
      fill: "var(--mx-text-muted)",
      "font-size": 9.5
    }, fmtX(t0)));
    if (points.length > 2) {
      var midTs = useTs ? t0 + (t1 - t0) * 0.5 : points[Math.floor(points.length / 2)].ts;
      svg.appendChild(svgNode("text", {
        x: (padL + plotW / 2).toFixed(1),
        y: H - 5,
        "text-anchor": "middle",
        fill: "var(--mx-text-muted)",
        "font-size": 9.5
      }, fmtX(midTs)));
    }
    svg.appendChild(svgNode("text", {
      x: W - padR,
      y: H - 5,
      "text-anchor": "end",
      fill: "var(--mx-text-muted)",
      "font-size": 9.5
    }, fmtX(t1)));
    if ($("csvAxisNote")) {
      var parts = [];
      if (state.csvSeries.power)
        parts.push("功率 0–" + axP + "W");
      if (state.csvSeries.current) {
        var hiI = Math.round(domains.current.hi);
        var iTxt = hiI >= 1000 ? (hiI / 1000).toFixed(hiI % 1000 === 0 ? 0 : 1) + "A" : hiI + "mA";
        parts.push("电流 0–" + iTxt);
      }
      if (state.csvSeries.temp)
        parts.push("温度 " + domains.temp.lo + "–" + domains.temp.hi + "℃");
      if (state.csvSeries.soc)
        parts.push("SOC 0–100%");
      if (state.csvSeries.vbat)
        parts.push("单芯 2.8–5.0V");
      $("csvAxisNote").textContent = "量程：" + parts.join(" · ");
    }
    buildScrubOverlay(svg);
  }
  function updateCsvScrubVisual() {
    var els = csvScrubEls;
    if (!els) {
      renderCsvDetailReadout();
      return;
    }
    var plot = runtime.csvDetailPlot;
    var idx = state.csvScrubIdx;
    if (!plot || idx === null || idx < 0 || idx >= plot.px.length) {
      els.line.style.display = "none";
      for (var dk in els.dots)
        if (els.dots.hasOwnProperty(dk))
          els.dots[dk].style.display = "none";
      renderCsvDetailReadout();
      return;
    }
    var xv = plot.px[idx];
    els.line.setAttribute("x1", xv.toFixed(1));
    els.line.setAttribute("x2", xv.toFixed(1));
    els.line.setAttribute("y1", plot.padT);
    els.line.setAttribute("y2", plot.H - plot.padB);
    els.line.style.display = "";
    var act = {};
    for (var i = 0;i < plot.active.length; i++)
      act[plot.active[i].key] = 1;
    for (var k2 in els.dots) {
      if (!els.dots.hasOwnProperty(k2))
        continue;
      if (act[k2] && plot.ys[k2] && plot.ys[k2][idx] !== undefined) {
        els.dots[k2].setAttribute("cx", xv.toFixed(1));
        els.dots[k2].setAttribute("cy", plot.ys[k2][idx].toFixed(1));
        els.dots[k2].style.display = "";
      } else {
        els.dots[k2].style.display = "none";
      }
    }
    renderCsvDetailReadout();
  }
  function friendlyNote(note) {
    var raw = String(note || "").trim();
    if (!raw)
      return "";
    var out = [];
    if (NOTE_EVENT_MAP[raw]) {
      return NOTE_EVENT_MAP[raw];
    }
    for (var k in NOTE_EVENT_MAP) {
      if (NOTE_EVENT_MAP.hasOwnProperty(k) && raw.indexOf(k) === 0 && (raw.length === k.length || /[\s:(]/.test(raw.charAt(k.length)))) {
        out.push(NOTE_EVENT_MAP[k]);
        break;
      }
    }
    var mAdj = /adj=(-?\d+)/.exec(raw);
    var mErr = /err=(-?\d+)/.exec(raw);
    if (mAdj)
      out.push("每拍调整 " + (Number(mAdj[1]) > 0 ? "+" : "") + mAdj[1] + "%");
    if (mErr)
      out.push("电压误差 " + mErr[1] + " mV");
    if (out.length)
      return out.join(" · ");
    return raw;
  }
  function renderCsvDetailReadout() {
    if (!csvReadoutEls)
      buildReadoutDom();
    var R = csvReadoutEls;
    if (!R)
      return;
    var detail = state.csvDetail;
    var idx = state.csvScrubIdx;
    if (!detail || !detail.points.length || idx === null || idx < 0 || idx >= detail.points.length) {
      R.box.classList.remove("active");
      R.timeEl.textContent = "触摸图表查看详细数据";
      R.noteEl.hidden = true;
      for (var z in R.vals)
        if (R.vals.hasOwnProperty(z))
          R.vals[z].textContent = "—";
      return;
    }
    var pt = detail.points[idx];
    R.box.classList.add("active");
    R.timeEl.textContent = fmtClock(pt.ts, false) + " · SOC " + pt.soc + "% · " + (PROTO_MAP[pt.chgtype] || (pt.chgtype || "—"));
    if (pt._nf === undefined)
      pt._nf = friendlyNote(pt.note);
    R.noteEl.textContent = pt._nf;
    R.noteEl.hidden = !pt._nf;
    R.vals.power.textContent = pt.power.toFixed(1);
    R.vals.ibat.textContent = pt.ibat;
    R.vals.vbat.textContent = (pt.vbat / 1000).toFixed(3);
    R.vals.temp.textContent = pt.temp.toFixed(1);
    R.vals.vbus.textContent = (pt.vbus / 1000).toFixed(2);
    R.vals.target.textContent = pt.target;
  }
  function openCsvModal() {
    var detail = state.csvDetail;
    if (!detail) {
      toast("暂无可分析的 CSV 会话");
      return;
    }
    var kv = detail.kv || {};
    var proto = PROTO_MAP[kv.PROTO] || (kv.PROTO || "—");
    var sClock = fmtClock(kv.START_TS, true);
    var eClock = fmtClock(kv.END_TS, false);
    $("csvModalKicker").textContent = "会话分析 · " + proto;
    if (sClock !== "—") {
      $("csvModalTitle").textContent = sClock + " – " + eClock;
      $("csvModalSub").textContent = detail.file;
    } else {
      $("csvModalTitle").textContent = detail.file;
      $("csvModalSub").textContent = fmtDuration(num(kv.DURATION_S, 0)) + " · " + valOr(kv.ROWS, detail.points.length) + " 采样点";
    }
    state.csvScrubIdx = null;
    syncSeriesChipsUi();
    renderCsvDetailKpis(kv, detail.points);
    renderCsvBookmarks();
    syncCsvNoteInput();
    try {
      renderCsvDetailChart();
    } catch (e) {
      runtime.csvDetailPlot = null;
    }
    var bd = $("csvModalBackdrop");
    var wasHidden = bd.hidden;
    bd.hidden = false;
    if (wasHidden)
      layerBackPush("csvModal");
    syncScrollLock();
    pushModalFocus(bd);
  }
  function closeCsvModal() {
    var bd = $("csvModalBackdrop");
    if (!bd || bd.hidden)
      return;
    if (layerBackRequestClose("csvModal"))
      return;
    if (bd)
      bd.hidden = true;
    runtime.csvScrubbing = false;
    runtime.scrubPending = false;
    if (runtime.csvDetailPlot)
      runtime.csvDetailPlot.rect = null;
    popModalFocus(bd);
    syncScrollLock();
  }
  function scrubCsvAtClientX(clientX) {
    if (!runtime.csvDetailPlot || !runtime.csvDetailPlot.px || !runtime.csvDetailPlot.px.length)
      return;
    var svg = $("csvDetailSvg");
    if (!svg)
      return;
    var rect = runtime.csvDetailPlot.rect;
    if (!rect || !rect.width) {
      rect = dSvgRect(svg);
      runtime.csvDetailPlot.rect = rect;
    }
    if (!rect.width)
      return;
    var svgX = (clientX - rect.left) / rect.width * runtime.csvDetailPlot.W;
    var bestIdx = 0;
    var bestDist = Infinity;
    var pxs = runtime.csvDetailPlot.px;
    for (var i = 0;i < pxs.length; i++) {
      var d = Math.abs(pxs[i] - svgX);
      if (d < bestDist) {
        bestDist = d;
        bestIdx = i;
      }
    }
    if (state.csvScrubIdx !== bestIdx) {
      state.csvScrubIdx = bestIdx;
      updateCsvScrubVisual();
    }
  }
  async function loadCsvData(filename) {
    if (!filename)
      return false;
    if (!isValidCsvName(filename)) {
      toast("无效的记录文件名");
      return false;
    }
    var myGen = ++csvLoadGen;
    var res = await execAsync(sh("csv_read " + shQuote(filename)));
    if (myGen !== csvLoadGen)
      return false;
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      resetCsvUiEmpty("读取充电记录失败");
      toast(formatCmdError(res, kv, "读取充电记录失败"));
      return false;
    }
    var protoLabel = PROTO_MAP[kv.PROTO] || (kv.PROTO || "—");
    renderCsvStatsCells([
      ["采样点数", String(kv.ROWS || 0) + " 点"],
      ["峰值功率", String(kv.PEAK_W || "0.0") + " W"],
      ["峰值温度", String(kv.PEAK_T || "0.0") + " °C"],
      ["协议与计时", protoLabel + " · 重置 " + String(kv.TIMER_DONE || 0)]
    ]);
    var rows = String(kv._BODY || "").trim().split(/\r?\n/).filter(Boolean);
    var points = parseCsvPoints(rows, resolveCsvSeries(kv));
    state.csvDetail = {
      file: filename,
      kv,
      points,
      bookmarks: parseBookmarks(kv),
      userNote: String(kv.USER_NOTE || "").trim()
    };
    state.csvPoints = points;
    renderCsvChart(points);
    var modal = $("csvModalBackdrop");
    if (modal && !modal.hidden) {
      openCsvModal();
    }
    return true;
  }
  function requestDeleteCsv(filename) {
    if (state.busy)
      return;
    if (!filename || !isValidCsvName(filename)) {
      toast("暂无可删除的 CSV 记录");
      return;
    }
    openModal("删除充电记录", "确认永久删除 " + filename + "？此操作不可撤销。", function() {
      enqueueMutation(async function() {
        setBusy(true);
        try {
          var res = await execAsync(sh("csv_delete " + shQuote(filename)));
          var kv = parseKV(res.out);
          if (!isCmdOk(res, kv)) {
            toast(formatCmdError(res, kv, "删除记录失败"));
            return;
          }
          var sel = $("csvSelect");
          var curSelected = sel && sel.value || (state.csvDetail ? state.csvDetail.file : "");
          var isCurrent = filename === curSelected || !!(state.csvDetail && state.csvDetail.file === filename);
          lastCsvListKey = null;
          if (isCurrent) {
            closeCsvModal();
            closeCsvSheet();
            if (sel)
              sel.value = "";
            resetCsvUiEmpty();
            updateCsvActionButtons(false);
            if ($("csvSelectValue"))
              $("csvSelectValue").textContent = "—";
            if ($("csvSelectSummary"))
              $("csvSelectSummary").textContent = "暂无充电会话记录";
            await hooks.loadDiag(true);
          } else {
            var ok = await hooks.loadDiag(false);
            if (ok) {
              var nowSel = sel ? sel.value : "";
              if (!nowSel) {
                closeCsvModal();
                closeCsvSheet();
              } else if (nowSel !== curSelected) {
                await loadCsvData(nowSel);
              }
            }
          }
          toast("已删除记录: " + filename);
        } finally {
          setBusy(false);
        }
      });
    });
  }
  function renderCsvChart(points) {
    var svg = $("csvSvg");
    if (!svg)
      return;
    if (!points.length) {
      svgEmptyText(svg, 170, 62, "该会话暂无有效采样点");
      return;
    }
    var W = 340, H = 120, padL = 8, padR = 8, padT = 10, padB = 12;
    var pwrs = [], vbats = [], temps = [];
    for (var i = 0;i < points.length; i++) {
      pwrs.push(points[i].power);
      vbats.push(points[i].vbat / 1000);
      temps.push(points[i].temp);
    }
    var maxP = Math.max(10, Math.max.apply(null, pwrs) * 1.1);
    var minV = 3.2, maxV = 4.65;
    var minT = 20, maxT = 60;
    function mkLine(arr, lo, hi, color) {
      var pts = [];
      for (var j = 0;j < arr.length; j++) {
        var x = padL + (arr.length === 1 ? 0.5 : j / (arr.length - 1)) * (W - padL - padR);
        var ratio = (arr[j] - lo) / (hi - lo || 1);
        ratio = Math.max(0, Math.min(1, ratio));
        var y = H - padB - ratio * (H - padT - padB);
        pts.push(x.toFixed(1) + "," + y.toFixed(1));
      }
      return svgNode("polyline", {
        points: pts.join(" "),
        fill: "none",
        stroke: color,
        "stroke-width": 2,
        "stroke-linejoin": "round",
        "stroke-linecap": "round"
      });
    }
    svgClear(svg);
    svg.appendChild(svgNode("line", {
      x1: padL,
      y1: H - padB,
      x2: W - padR,
      y2: H - padB,
      stroke: "var(--mx-divider)",
      "stroke-width": 1
    }));
    svg.appendChild(mkLine(vbats, minV, maxV, "var(--mx-green)"));
    svg.appendChild(mkLine(temps, minT, maxT, "var(--mx-amber)"));
    svg.appendChild(mkLine(pwrs, 0, maxP, "var(--mx-primary)"));
  }

  // webroot-src/js/csv-compare.js
  var SVG_NS2 = "http://www.w3.org/2000/svg";
  var COMPARE_COLORS = ["var(--mx-primary)", "var(--mx-amber)", "var(--mx-green)"];
  var COMPARE_METRIC_META = {
    power: { label: "功率", unit: "W", dec: 1 },
    temp: { label: "温度", unit: "°C", dec: 1 },
    vbat: { label: "电压", unit: "V", dec: 3 }
  };
  var COMPARE_MIN_ROWS2 = 20;
  var cmpSelected = [];
  var cmpMetric = "power";
  var cmpSessions = [];
  var cmpBusy = false;
  var cmpFilter = defaultCsvFilter();
  function svgNode2(name, attrs, text) {
    var el = document.createElementNS(SVG_NS2, name);
    if (attrs) {
      for (var k in attrs) {
        if (Object.prototype.hasOwnProperty.call(attrs, k))
          el.setAttribute(k, String(attrs[k]));
      }
    }
    if (text !== undefined && text !== null)
      el.textContent = String(text);
    return el;
  }
  function svgClear2(el) {
    while (el.firstChild)
      el.removeChild(el.firstChild);
  }
  function svgCheckIcon2() {
    var span = document.createElement("span");
    span.className = "mx-opt__check";
    var svg = svgNode2("svg", { viewBox: "0 0 26 26", "aria-hidden": "true" });
    svg.appendChild(svgNode2("path", {
      d: "M5.061 13.464 L10.725 18.943 L20.429 7.429",
      fill: "none",
      stroke: "currentColor",
      "stroke-width": "3.25",
      "stroke-linecap": "round",
      "stroke-linejoin": "round"
    }));
    span.appendChild(svg);
    return span;
  }
  function renderCompareOptions() {
    var box = $("csvCompareOptions");
    if (!box)
      return;
    box.textContent = "";
    var all = Array.isArray(state.csvSessionsCache) ? state.csvSessionsCache : [];
    var comparable = all.filter(isComparableSession);
    var filtered = filterCsvSessions(comparable, cmpFilter, Date.now());
    renderCsvFilterControls("csvCompare", comparable, cmpFilter, filtered.length);
    if (!comparable.length) {
      var empty = document.createElement("div");
      empty.className = "empty-tip";
      empty.textContent = "暂无可对比的会话（需采样 ≥" + COMPARE_MIN_ROWS2 + " 条）";
      box.appendChild(empty);
      return;
    }
    if (!filtered.length) {
      box.appendChild(createCsvFilterEmptyButton(function() {
        resetCsvFilter(cmpFilter);
        syncCsvFilterInput("csvCompare", cmpFilter);
        renderCompareOptions();
      }));
      return;
    }
    var list = [];
    for (var i = 0;i < filtered.length && list.length < 30; i++)
      list.push(filtered[i]);
    for (var j = 0;j < list.length; j++) {
      var it = list[j];
      var picked = cmpSelected.indexOf(it.name) >= 0;
      var row = document.createElement("div");
      row.className = "mx-opt-row";
      var btn = document.createElement("button");
      btn.type = "button";
      btn.className = "mx-opt";
      btn.setAttribute("role", "checkbox");
      btn.setAttribute("aria-checked", picked ? "true" : "false");
      btn.setAttribute("data-cmp-file", it.name);
      btn.appendChild(svgCheckIcon2());
      appendCsvOptionContent(btn, it);
      btn.addEventListener("click", function() {
        var nm = this.getAttribute("data-cmp-file");
        if (!nm)
          return;
        var idx = cmpSelected.indexOf(nm);
        if (idx >= 0) {
          cmpSelected.splice(idx, 1);
        } else {
          if (cmpSelected.length >= COMPARE_MAX_PICK) {
            toast("最多同时对比 " + COMPARE_MAX_PICK + " 份会话");
            return;
          }
          cmpSelected.push(nm);
        }
        this.setAttribute("aria-checked", cmpSelected.indexOf(nm) >= 0 ? "true" : "false");
      });
      row.appendChild(btn);
      box.appendChild(row);
    }
  }
  function openCompareSheet() {
    var layer = $("csvCompareSheet");
    if (!layer)
      return;
    var all = Array.isArray(state.csvSessionsCache) ? state.csvSessionsCache : [];
    var valid = all.filter(isComparableSession);
    if (valid.length < 2) {
      toast("至少需要 2 份有效会话（采样 ≥" + COMPARE_MIN_ROWS2 + " 条）才能对比");
      return;
    }
    cmpSelected = cmpSelected.filter(function(nm) {
      for (var i = 0;i < valid.length; i++)
        if (valid[i].name === nm)
          return true;
      return false;
    });
    resetCsvFilter(cmpFilter);
    syncCsvFilterInput("csvCompare", cmpFilter);
    renderCompareOptions();
    var sheet = layer.querySelector(".mx-sheet");
    layer.hidden = false;
    layerBackPush("csvCompareSheet");
    layer.classList.add("is-open");
    if (sheet)
      sheet.classList.add("is-in");
    syncScrollLock();
    pushModalFocus(layer);
  }
  function hideCompareSheetDom() {
    var layer = $("csvCompareSheet");
    if (!layer)
      return;
    var sheet = layer.querySelector(".mx-sheet");
    layer.hidden = true;
    layer.classList.remove("is-open");
    if (sheet)
      sheet.classList.remove("is-in");
  }
  function closeCompareSheet() {
    var layer = $("csvCompareSheet");
    if (!layer || layer.hidden)
      return;
    if (layerBackRequestClose("csvCompareSheet"))
      return;
    hideCompareSheetDom();
    popModalFocus(layer);
    syncScrollLock();
  }
  function hideCompareSheetQuiet() {
    var layer = $("csvCompareSheet");
    if (!layer || layer.hidden)
      return;
    layerBackDropQuiet("csvCompareSheet");
    hideCompareSheetDom();
    popModalFocus(layer);
  }
  function openCompareModal() {
    var bd = $("csvCompareModal");
    if (!bd)
      return;
    bd.hidden = false;
    layerBackPush("csvCompareModal");
    syncScrollLock();
    pushModalFocus(bd);
    renderCompareChart();
  }
  function closeCompareModal() {
    var bd = $("csvCompareModal");
    if (!bd || bd.hidden)
      return;
    if (layerBackRequestClose("csvCompareModal"))
      return;
    bd.hidden = true;
    popModalFocus(bd);
    syncScrollLock();
  }
  function renderCompareLegend(lo, hi) {
    var box = $("csvCompareLegend");
    if (!box)
      return;
    box.textContent = "";
    for (var i = 0;i < cmpSessions.length; i++) {
      var s = cmpSessions[i];
      var item = document.createElement("span");
      item.className = "cc-legend-item";
      var dot = document.createElement("i");
      dot.className = "cc-legend-dot";
      dot.style.background = COMPARE_COLORS[i % COMPARE_COLORS.length];
      item.appendChild(dot);
      var txt = document.createElement("span");
      txt.textContent = s.name + "（SOC " + Math.round(s.startSoc) + "–" + Math.round(s.endSoc) + "%）";
      item.appendChild(txt);
      box.appendChild(item);
    }
    if (isFinite(lo) && isFinite(hi)) {
      var note = document.createElement("span");
      note.className = "cc-legend-range";
      note.textContent = "重叠区间 " + Math.round(lo) + "–" + Math.round(hi) + "%";
      box.appendChild(note);
    }
  }
  function renderCompareChart() {
    var svg = $("csvCompareSvg");
    var emptyEl = $("csvCompareEmpty");
    var subEl = $("csvCompareSub");
    if (!svg)
      return;
    svgClear2(svg);
    if (!cmpSessions.length) {
      svg.setAttribute("hidden", "");
      if (emptyEl) {
        emptyEl.hidden = false;
        emptyEl.textContent = "请先勾选 2–3 份会话";
      }
      renderCompareLegend(NaN, NaN);
      return;
    }
    var ov = computeOverlapRange(cmpSessions);
    if (!ov.ok) {
      svg.setAttribute("hidden", "");
      if (emptyEl) {
        emptyEl.hidden = false;
        var parts = [];
        for (var i = 0;i < cmpSessions.length; i++) {
          parts.push(cmpSessions[i].name + "（" + Math.round(cmpSessions[i].startSoc) + "–" + Math.round(cmpSessions[i].endSoc) + "%）");
        }
        emptyEl.textContent = "所选会话 SOC 区间没有公共重叠，无法同轴对比：" + parts.join("；");
      }
      if (subEl)
        subEl.textContent = "所选会话无公共重叠 SOC 区间";
      renderCompareLegend(NaN, NaN);
      return;
    }
    var metric = COMPARE_METRIC_META[cmpMetric] ? cmpMetric : "power";
    var meta = COMPARE_METRIC_META[metric];
    var W = 360, H = 198, padL = 34, padR = 10, padT = 16, padB = 24;
    var plotW = W - padL - padR, plotH = H - padT - padB;
    var series = [];
    var lo = Infinity, hi = -Infinity;
    for (var si = 0;si < cmpSessions.length; si++) {
      var pts = clipPointsToSoc(cmpSessions[si].points, ov.startSoc, ov.endSoc);
      if (pts.length < 2)
        continue;
      var vals = [];
      for (var pi = 0;pi < pts.length; pi++) {
        var v = compareMetricValue(pts[pi], metric);
        if (!isFinite(v))
          continue;
        vals.push({ soc: Number(pts[pi].soc), value: v });
        if (v < lo)
          lo = v;
        if (v > hi)
          hi = v;
      }
      if (vals.length >= 2)
        series.push({ name: cmpSessions[si].name, vals, color: COMPARE_COLORS[si % COMPARE_COLORS.length] });
    }
    if (!series.length) {
      svg.setAttribute("hidden", "");
      if (emptyEl) {
        emptyEl.hidden = false;
        emptyEl.textContent = "重叠区间内有效采样点不足，无法绘制曲线";
      }
      renderCompareLegend(ov.startSoc, ov.endSoc);
      return;
    }
    svg.removeAttribute("hidden");
    if (emptyEl)
      emptyEl.hidden = true;
    if (Math.abs(hi - lo) < 0.000001) {
      hi = lo + (metric === "vbat" ? 0.1 : metric === "temp" ? 2 : 5);
    }
    var span = hi - lo;
    var socSpan = ov.endSoc - ov.startSoc || 1;
    for (var g = 0;g <= 4; g++) {
      var gy = padT + g / 4 * plotH;
      svg.appendChild(svgNode2("line", {
        x1: padL,
        y1: gy.toFixed(1),
        x2: W - padR,
        y2: gy.toFixed(1),
        stroke: "var(--mx-border)",
        "stroke-width": 1
      }));
      svg.appendChild(svgNode2("text", {
        x: padL - 4,
        y: (gy + 3).toFixed(1),
        "text-anchor": "end",
        fill: "var(--mx-text-muted)",
        "font-size": 8
      }, (lo + span * (4 - g) / 4).toFixed(meta.dec)));
    }
    for (var li = 0;li < series.length; li++) {
      var s = series[li];
      var dpath = "";
      for (var k = 0;k < s.vals.length; k++) {
        var x = padL + (s.vals[k].soc - ov.startSoc) / socSpan * plotW;
        var y = padT + plotH * (1 - (s.vals[k].value - lo) / span);
        dpath += (k === 0 ? "M" : " L") + x.toFixed(1) + "," + y.toFixed(1);
      }
      svg.appendChild(svgNode2("path", {
        d: dpath,
        fill: "none",
        stroke: s.color,
        "stroke-width": 1.9,
        "stroke-linejoin": "round",
        "stroke-linecap": "round"
      }));
    }
    svg.appendChild(svgNode2("text", {
      x: padL,
      y: H - 6,
      "text-anchor": "start",
      fill: "var(--mx-text-muted)",
      "font-size": 9
    }, Math.round(ov.startSoc) + "%"));
    svg.appendChild(svgNode2("text", {
      x: padL + plotW / 2,
      y: H - 6,
      "text-anchor": "middle",
      fill: "var(--mx-text-muted)",
      "font-size": 9
    }, Math.round((ov.startSoc + ov.endSoc) / 2) + "%"));
    svg.appendChild(svgNode2("text", {
      x: W - padR,
      y: H - 6,
      "text-anchor": "end",
      fill: "var(--mx-text-muted)",
      "font-size": 9
    }, Math.round(ov.endSoc) + "%"));
    if (subEl) {
      subEl.textContent = "重叠 SOC 区间 " + Math.round(ov.startSoc) + "–" + Math.round(ov.endSoc) + "% · 指标 " + meta.label + "（" + meta.unit + "）· " + series.length + " 份会话";
    }
    renderCompareLegend(ov.startSoc, ov.endSoc);
  }
  async function runCompare() {
    if (cmpBusy)
      return;
    if (cmpSelected.length < 2) {
      toast("请至少勾选 2 份会话");
      return;
    }
    if (cmpSelected.length > COMPARE_MAX_PICK) {
      toast("最多同时对比 " + COMPARE_MAX_PICK + " 份会话");
      return;
    }
    cmpBusy = true;
    try {
      var loaded = [];
      for (var i = 0;i < cmpSelected.length; i++) {
        var bn = cmpSelected[i];
        var res = await execAsync(sh("csv_read " + shQuote(bn)), 15000);
        var kv = parseKV(res.out);
        if (!isCmdOk(res, kv)) {
          toast(formatCmdError(res, kv, "读取会话失败"));
          return;
        }
        var rows = String(kv._BODY || "").trim().split(/\r?\n/).filter(Boolean);
        var pts = parseCsvPoints(rows, resolveCsvSeries(kv));
        if (pts.length < 2) {
          toast("会话 " + bn + " 有效采样不足，无法对比");
          return;
        }
        var rg = sessionSocRange(pts);
        loaded.push({
          name: bn,
          points: pts,
          startSoc: rg.startSoc,
          endSoc: rg.endSoc
        });
      }
      cmpSessions = loaded;
      hideCompareSheetQuiet();
      openCompareModal();
    } finally {
      cmpBusy = false;
    }
  }
  function bindCsvCompare() {
    bindCsvFilterEvents("csvCompare", cmpFilter, function() {
      renderCompareOptions();
    });
    var openBtn = $("csvCompareOpenBtn");
    if (openBtn)
      openBtn.addEventListener("click", openCompareSheet);
    var runBtn = $("csvCompareRunBtn");
    if (runBtn)
      runBtn.addEventListener("click", function() {
        runCompare();
      });
    var sheet = $("csvCompareSheet");
    if (sheet) {
      sheet.addEventListener("click", function(e) {
        var t = e.target;
        if (t && t.hasAttribute && t.hasAttribute("data-close"))
          closeCompareSheet();
      });
    }
    var closeBtn = $("csvCompareClose");
    if (closeBtn)
      closeBtn.addEventListener("click", closeCompareModal);
    var modal = $("csvCompareModal");
    if (modal) {
      modal.addEventListener("click", function(e) {
        if (e.target === modal)
          closeCompareModal();
      });
    }
    var metricBtns = document.querySelectorAll("[data-cmp-metric]");
    for (var i = 0;i < metricBtns.length; i++) {
      metricBtns[i].addEventListener("click", function() {
        var m = this.getAttribute("data-cmp-metric");
        if (!COMPARE_METRIC_META[m])
          return;
        cmpMetric = m;
        for (var k = 0;k < metricBtns.length; k++) {
          var on = metricBtns[k].getAttribute("data-cmp-metric") === m;
          metricBtns[k].classList.toggle("active", on);
          metricBtns[k].setAttribute("aria-pressed", on ? "true" : "false");
        }
        renderCompareChart();
      });
    }
  }

  // webroot-src/js/storage.js
  var storageBusy = false;
  function setStat(id, text) {
    var el = $(id);
    if (el)
      el.textContent = text;
  }
  function renderStorageStats(kv) {
    kv = kv || {};
    var over = kv.OVER_BUDGET === "1";
    var budgetMb = num(kv.CFG_LOG_BUDGET_MB, 0);
    var maxFiles = num(kv.CFG_CSV_MAX_FILES, 0);
    setStat("storageCsvStat", num(kv.CSV_COUNT, 0) + " 份 · " + formatStorageBytes(num(kv.CSV_BYTES, 0)));
    setStat("storageLogStat", formatStorageBytes(num(kv.LOG_BYTES, 0)));
    setStat("storageExportStat", num(kv.EXPORT_COUNT, 0) + " 份 · " + formatStorageBytes(num(kv.EXPORT_BYTES, 0)));
    setStat("storageTotalStat", formatStorageBytes(num(kv.TOTAL_BYTES, 0)));
    var fill = $("storageBudgetFill");
    var pct = storageBudgetPercent(num(kv.TOTAL_BYTES, 0), budgetMb);
    if (fill)
      fill.style.width = pct + "%";
    var bar = $("storageBudgetBar");
    if (bar)
      bar.classList.toggle("is-over", over);
    var tip = $("storageBudgetTip");
    if (tip) {
      var bits = [];
      if (budgetMb > 0)
        bits.push("日志预算 " + budgetMb + " MB");
      if (maxFiles > 0)
        bits.push("会话保留上限 " + maxFiles + " 份");
      if (bits.length)
        bits.push(over ? "已超出预算，可一键清理旧文件" : "当前在预算内");
      tip.textContent = bits.length ? bits.join(" · ") : "预算未配置";
    }
    var pruneBtn = $("storagePruneBtn");
    if (pruneBtn)
      pruneBtn.disabled = false;
  }
  function renderStorageUnsupported() {
    setStat("storageCsvStat", "—");
    setStat("storageLogStat", "—");
    setStat("storageExportStat", "—");
    setStat("storageTotalStat", "—");
    var fill = $("storageBudgetFill");
    if (fill)
      fill.style.width = "0%";
    var tip = $("storageBudgetTip");
    if (tip)
      tip.textContent = "当前后端尚未提供存储统计（需升级到带 storage_stats 的主控）";
    var pruneBtn = $("storagePruneBtn");
    if (pruneBtn)
      pruneBtn.disabled = true;
  }
  async function loadStorageStats() {
    var res = await execAsync(sh("storage_stats"), 12000);
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      renderStorageUnsupported();
      return false;
    }
    renderStorageStats(kv);
    return true;
  }
  function doPrune() {
    if (storageBusy) {
      toast("存储清理正在执行，请稍候再试");
      return;
    }
    openModal("按预算清理旧文件", "将按修改时间由旧到新清理超出预算的历史充电 CSV 与导出压缩包；当前会话、配置、备份与备注文件不会被触碰。是否继续？", function() {
      if (storageBusy)
        return;
      storageBusy = true;
      setBusy(true);
      (async function() {
        try {
          var res = await execAsync(sh("storage_prune"), 25000);
          var kv = parseKV(res.out);
          if (!isCmdOk(res, kv)) {
            toast(formatCmdError(res, kv, "清理旧文件失败"));
            return;
          }
          var prunedCsv = num(kv.PRUNED_CSV, 0);
          var prunedExp = num(kv.PRUNED_EXPORT, 0);
          var freed = formatStorageBytes(num(kv.FREED_BYTES, 0));
          toast("已清理 CSV " + prunedCsv + " 份、导出包 " + prunedExp + " 份，释放 " + freed);
          await loadStorageStats();
          if (typeof hooks.loadDiag === "function") {
            try {
              await hooks.loadDiag(false);
            } catch (e) {}
          }
        } finally {
          storageBusy = false;
          setBusy(false);
        }
      })();
    }, { confirmText: "开始清理", cancelText: "取消", confirmDanger: true });
  }
  function bindStorage() {
    var refreshBtn = $("storageRefreshBtn");
    if (refreshBtn)
      refreshBtn.addEventListener("click", function() {
        loadStorageStats();
      });
    var pruneBtn = $("storagePruneBtn");
    if (pruneBtn)
      pruneBtn.addEventListener("click", function() {
        if (state.busy)
          return;
        doPrune();
      });
  }

  // webroot-src/js/v360-w2-pure.js
  var TXN_MAX_ITEMS = 64;
  function parseConfPair(pair) {
    var raw = String(pair == null ? "" : pair);
    var eq = raw.indexOf("=");
    if (eq <= 0)
      return null;
    return { key: raw.slice(0, eq).trim(), value: raw.slice(eq + 1).trim() };
  }
  function parseConfPairList(pairs) {
    var out = [];
    var list = Array.isArray(pairs) ? pairs : [];
    for (var i = 0;i < list.length; i++) {
      var p = parseConfPair(list[i]);
      if (p)
        out.push(p);
    }
    return out;
  }
  function confFieldMeta(key, formFields) {
    var list = Array.isArray(formFields) ? formFields : [];
    for (var i = 0;i < list.length; i++) {
      if (list[i] && list[i][0] === key)
        return list[i];
    }
    return null;
  }
  function formatConfValue(key, raw, formFields, metaResolver) {
    if (raw === undefined || raw === null || raw === "")
      return "—";
    var n = Number(raw);
    var field = confFieldMeta(key, formFields);
    var scale = field ? Number(field[3]) : 1;
    if (!isFinite(scale) || scale <= 0)
      scale = 1;
    var meta = typeof metaResolver === "function" ? metaResolver(key) : getSettingMeta(key);
    var unit = meta && meta.unit ? String(meta.unit) : "";
    if (!isFinite(n))
      return String(raw) + unit;
    var shown = scale === 1 ? n : Math.round(n / scale * 100) / 100;
    return String(shown) + unit;
  }
  function buildConfDiffItems(pairs, baseline, formFields, metaResolver) {
    var out = [];
    var base = baseline || {};
    var parsed = parseConfPairList(pairs);
    for (var i = 0;i < parsed.length; i++) {
      var key = parsed[i].key;
      var meta = typeof metaResolver === "function" ? metaResolver(key) : getSettingMeta(key);
      var label = meta && meta.title ? String(meta.title) : key;
      out.push({
        key,
        label,
        oldText: formatConfValue(key, base[key], formFields, metaResolver),
        newText: formatConfValue(key, parsed[i].value, formFields, metaResolver)
      });
    }
    return out;
  }
  function parseConfTxnInfo(kv) {
    kv = kv || {};
    var n = Math.round(Number(kv.TXN_COUNT));
    if (!isFinite(n) || n < 0)
      n = 0;
    if (n > TXN_MAX_ITEMS)
      n = TXN_MAX_ITEMS;
    var conflictRaw = String(kv.CONFLICT_KEYS == null ? "" : kv.CONFLICT_KEYS);
    var conflictKeys = [];
    var cparts = conflictRaw.split(/[,\s]+/);
    for (var c = 0;c < cparts.length; c++) {
      var ck = cparts[c].trim();
      if (ck && conflictKeys.indexOf(ck) < 0)
        conflictKeys.push(ck);
    }
    var items = [];
    for (var i = 1;i <= n; i++) {
      var raw = String(kv["TXN_" + i] == null ? "" : kv["TXN_" + i]).trim();
      if (!raw)
        continue;
      var seg = raw.split("|");
      if (seg.length < 2)
        continue;
      var key = seg[0].trim();
      if (!key)
        continue;
      items.push({
        key,
        old: seg.length > 1 ? String(seg[1]) : "",
        new: seg.length > 2 ? seg.slice(2).join("|") : ""
      });
    }
    return {
      hasTxn: kv.HAS_TXN === "1" && n > 0,
      epoch: Number(kv.TXN_EPOCH) || 0,
      count: n,
      conflict: kv.TXN_CONFLICT === "1",
      conflictKeys,
      items
    };
  }
  var OWNERSHIP_IDS = ["charging", "pps55w", "zram", "touch", "jierong", "low_batt", "volume", "display_oc"];
  var OWNERSHIP_NAMES = {
    charging: "充电接管",
    pps55w: "55W PPS",
    zram: "ZRAM 内存压缩",
    touch: "触控采样率",
    jierong: "电池解容",
    low_batt: "防超级省电",
    volume: "媒体音量",
    display_oc: "高刷恢复"
  };
  var OWNERSHIP_TARGETS = {
    charging: { tab: "charging", subpage: "charging:thermal", card: "chargeEnableCard" },
    pps55w: { tab: "charging", subpage: "charging:proto", card: "protoCard" },
    zram: { tab: "features", subpage: "features:zram", card: "zramCard" },
    touch: { tab: "features", subpage: "features:touch", card: "touchCard" },
    jierong: { tab: "features", subpage: "features:jierong", card: "jierongCard" },
    low_batt: { tab: "features", subpage: "features:super_ps", card: "superPsCard" },
    volume: { tab: "features", subpage: "features:volume", card: "volumeCard" },
    display_oc: { tab: "features", subpage: "features:display_oc", card: "displayOcCard" }
  };
  var OWNERSHIP_OBSERVED_LABELS = {
    ok: "已接管",
    idle: "空闲",
    off: "未启用",
    deferred: "延后生效",
    degraded: "降级",
    conflict: "冲突",
    unknown: "未知"
  };
  function ownershipOwnerLabel(owner) {
    var o = String(owner == null ? "" : owner).trim();
    if (!o || o === "none")
      return "未接管";
    if (o === "tempo" || o === "module")
      return "本模块";
    if (o === "builtin")
      return "内置";
    if (o.indexOf("external:") === 0) {
      var id = o.slice("external:".length).trim();
      return id ? "外部 (" + id + ")" : "外部模块";
    }
    if (o === "stock" || o === "factory")
      return "原厂";
    return o;
  }
  function ownershipObservedLabel(observed) {
    var o = String(observed == null ? "" : observed).trim();
    if (!o)
      return "未知";
    return OWNERSHIP_OBSERVED_LABELS[o] || o;
  }
  function ownershipObservedTone(observed) {
    var o = String(observed == null ? "" : observed).trim();
    if (o === "ok")
      return "ok";
    if (o === "deferred")
      return "info";
    if (o === "degraded")
      return "warn";
    if (o === "conflict")
      return "danger";
    return "muted";
  }
  function ownershipWarnings(rec) {
    var out = [];
    if (!rec)
      return out;
    if (rec.cleanupPending)
      out.push("待清理");
    if (rec.restoreUnconfirmed)
      out.push("还原未确认");
    return out;
  }
  function ownershipState(rec) {
    rec = rec || {};
    var warnings = ownershipWarnings(rec);
    var observed = String(rec.observed == null ? "" : rec.observed).trim();
    if (observed === "ok")
      return { tone: "ok", text: "已接管", warnings };
    if (observed === "idle")
      return { tone: "muted", text: "空闲", warnings };
    if (observed === "off")
      return { tone: "muted", text: "未启用", warnings };
    if (observed === "deferred")
      return { tone: "info", text: "延后生效", warnings };
    if (observed === "degraded")
      return { tone: "warn", text: "降级", warnings };
    if (observed === "conflict")
      return { tone: "danger", text: "冲突", warnings };
    if (observed) {
      return { tone: ownershipObservedTone(observed), text: ownershipObservedLabel(observed), warnings };
    }
    if (rec.requested === "1" && rec.applied === "1")
      return { tone: "ok", text: "已接管", warnings };
    if (rec.requested === "1")
      return { tone: "info", text: "待应用", warnings };
    return { tone: "muted", text: "未接管", warnings };
  }
  function parseOwnershipKv(kv) {
    kv = kv || {};
    var n = Math.round(Number(kv.OWN_COUNT));
    if (!isFinite(n) || n <= 0)
      n = 0;
    if (n > OWNERSHIP_IDS.length)
      n = OWNERSHIP_IDS.length;
    var items = [];
    var seen = {};
    for (var i = 1;i <= n; i++) {
      var raw = String(kv["OWN_" + i] == null ? "" : kv["OWN_" + i]).trim();
      if (!raw)
        continue;
      var seg = raw.split("|");
      if (seg.length < 8)
        continue;
      var id = String(seg[0] || "").trim();
      if (!id || seen[id])
        continue;
      seen[id] = 1;
      items.push({
        id,
        requested: String(seg[1] || "").trim(),
        applied: String(seg[2] || "").trim(),
        observed: String(seg[3] || "").trim(),
        cleanupPending: String(seg[4] || "").trim() === "1",
        restoreUnconfirmed: String(seg[5] || "").trim() === "1",
        owner: String(seg[6] || "").trim(),
        note: seg.slice(7).join("|").trim()
      });
    }
    return { count: items.length, items };
  }
  function parsePreflightKv(kv) {
    kv = kv || {};
    var n = Math.round(Number(kv.PF_ITEM_COUNT));
    if (!isFinite(n) || n < 0)
      n = 0;
    if (n > 32)
      n = 32;
    var items = [];
    for (var i = 1;i <= n; i++) {
      var raw = String(kv["PF_ITEM_" + i] == null ? "" : kv["PF_ITEM_" + i]).trim();
      if (!raw)
        continue;
      var seg = raw.split("|");
      if (seg.length < 3)
        continue;
      var id = String(seg[0] || "").trim();
      if (!id)
        continue;
      items.push({
        id,
        status: String(seg[1] || "").trim() || "info",
        label: String(seg[2] || "").trim() || id,
        detail: seg.length > 3 ? seg.slice(3).join("|").trim() : ""
      });
    }
    return {
      ready: kv.PF_READY === "1",
      warnCount: Math.max(0, Math.round(Number(kv.PF_WARN_COUNT)) || 0),
      count: items.length,
      items
    };
  }
  function preflightSummary(kv) {
    if (!kv || kv.PF_READY === undefined)
      return { text: "未检测", tone: "", ready: false, warnCount: 0, count: 0 };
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
  function preflightStatusTone(status) {
    var s = String(status == null ? "" : status).trim();
    if (s === "ok")
      return "ok";
    if (s === "warn")
      return "warn";
    return "info";
  }
  var TOUCH_RATE_PRESETS = [120, 240, 360];
  var AW_CHARGE_OPTIONS = ["gentle", "cap", "bypass"];
  var AW_CHARGE_LABELS = {
    gentle: "温和控温",
    cap: "强力限流",
    bypass: "优先旁路"
  };
  function awChargeLabel(profile) {
    var k = String(profile == null ? "" : profile).trim();
    if (!k)
      return "不设";
    if (Object.prototype.hasOwnProperty.call(AW_CHARGE_LABELS, k))
      return AW_CHARGE_LABELS[k];
    return k;
  }
  function parseTouchRulesKv(kv) {
    kv = kv || {};
    var n = Math.round(Number(kv.RULE_COUNT));
    if (!isFinite(n) || n < 0)
      n = 0;
    if (n > 512)
      n = 512;
    var out = [];
    for (var i = 1;i <= n; i++) {
      var pkg = String(kv["RULE_" + i + "_PKG"] == null ? "" : kv["RULE_" + i + "_PKG"]).trim();
      if (!pkg)
        continue;
      var rate = Number(kv["RULE_" + i + "_RATE"]);
      out.push({ pkg, rate: isFinite(rate) && rate > 0 ? Math.round(rate) : null });
    }
    return out;
  }
  function parseAppChargeRulesKv(kv) {
    kv = kv || {};
    var n = Math.round(Number(kv.RULE_COUNT));
    if (!isFinite(n) || n < 0)
      n = 0;
    if (n > 512)
      n = 512;
    var out = [];
    for (var i = 1;i <= n; i++) {
      var pkg = String(kv["RULE_" + i + "_PKG"] == null ? "" : kv["RULE_" + i + "_PKG"]).trim();
      if (!pkg)
        continue;
      var prof = String(kv["RULE_" + i + "_PROFILE"] == null ? "" : kv["RULE_" + i + "_PROFILE"]).trim();
      out.push({ pkg, profile: prof || null });
    }
    return out;
  }
  function mergeAppRules(touchRules, chargeRules, appNames) {
    var names = appNames || {};
    var order = [];
    var map = {};
    function slot(pkg) {
      if (!pkg)
        return null;
      if (!map[pkg]) {
        map[pkg] = { pkg, name: "", touchRate: null, chargeProfile: null };
        order.push(pkg);
      }
      return map[pkg];
    }
    var tl = Array.isArray(touchRules) ? touchRules : [];
    for (var i = 0;i < tl.length; i++) {
      var t = tl[i];
      if (!t || !t.pkg)
        continue;
      var ts = slot(String(t.pkg).trim());
      if (ts && t.rate !== null && t.rate !== undefined && isFinite(Number(t.rate))) {
        ts.touchRate = Math.round(Number(t.rate));
      }
    }
    var cl = Array.isArray(chargeRules) ? chargeRules : [];
    for (var j = 0;j < cl.length; j++) {
      var c = cl[j];
      if (!c || !c.pkg)
        continue;
      var cs = slot(String(c.pkg).trim());
      if (cs && c.profile)
        cs.chargeProfile = String(c.profile).trim();
    }
    var out = [];
    for (var k = 0;k < order.length; k++) {
      var item = map[order[k]];
      item.name = Object.prototype.hasOwnProperty.call(names, item.pkg) && names[item.pkg] ? String(names[item.pkg]) : "";
      out.push(item);
    }
    return out;
  }
  function validateTouchRate(raw) {
    var s = String(raw == null ? "" : raw).trim();
    if (!/^\d{1,4}$/.test(s))
      return null;
    var n = Number(s);
    if (!isFinite(n) || n < 60 || n > 1000)
      return null;
    return n;
  }
  var BUNDLE_REPRO_MAX_CHARS = 1500;
  var BUNDLE_REPRO_MAX_BYTES = 1800;
  function codePointByteLength(cp) {
    if (cp < 128)
      return 1;
    if (cp < 2048)
      return 2;
    if (cp < 65536)
      return 3;
    return 4;
  }
  function buildReproNote(parts) {
    parts = parts || {};
    var lines = [];
    function add(label, value) {
      var v = String(value == null ? "" : value).replace(/\r\n?/g, `
`).trim();
      if (!v)
        return;
      lines.push(label + "：" + v);
    }
    add("问题现象与复现步骤", parts.symptom);
    add("充电器/线材型号", parts.charger);
    add("是否修改 DTBO", parts.dtbo);
    return lines.join(`
`);
  }
  function truncateReproNote(text, maxChars, maxBytes) {
    var s = String(text == null ? "" : text);
    var charLimit = maxChars === undefined || maxChars === null ? BUNDLE_REPRO_MAX_CHARS : Number(maxChars);
    var byteLimit = maxBytes === undefined || maxBytes === null ? BUNDLE_REPRO_MAX_BYTES : Number(maxBytes);
    if (!isFinite(charLimit) || charLimit < 0)
      charLimit = BUNDLE_REPRO_MAX_CHARS;
    if (!isFinite(byteLimit) || byteLimit < 0)
      byteLimit = BUNDLE_REPRO_MAX_BYTES;
    var out = "";
    var chars = 0;
    var bytes = 0;
    var truncated = false;
    for (var i = 0;i < s.length; i++) {
      var cp = s.codePointAt(i);
      var step = cp > 65535 ? 2 : 1;
      var cb = codePointByteLength(cp);
      if (chars + 1 > charLimit || bytes + cb > byteLimit) {
        truncated = true;
        break;
      }
      out += String.fromCodePoint(cp);
      chars++;
      bytes += cb;
      if (step === 2)
        i++;
    }
    return { text: out, truncated, chars, bytes };
  }
  var B64_ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  function utf8Bytes(str) {
    var s = String(str == null ? "" : str);
    var out = [];
    for (var i = 0;i < s.length; i++) {
      var cp = s.codePointAt(i);
      if (cp > 65535)
        i++;
      if (cp < 128) {
        out.push(cp);
      } else if (cp < 2048) {
        out.push(192 | cp >> 6, 128 | cp & 63);
      } else if (cp < 65536) {
        out.push(224 | cp >> 12, 128 | cp >> 6 & 63, 128 | cp & 63);
      } else {
        out.push(240 | cp >> 18, 128 | cp >> 12 & 63, 128 | cp >> 6 & 63, 128 | cp & 63);
      }
    }
    return out;
  }
  function encodeUtf8Base64(str) {
    var bytes = utf8Bytes(str);
    var out = "";
    for (var i = 0;i < bytes.length; i += 3) {
      var b0 = bytes[i];
      var b1 = i + 1 < bytes.length ? bytes[i + 1] : -1;
      var b2 = i + 2 < bytes.length ? bytes[i + 2] : -1;
      out += B64_ALPHABET.charAt(b0 >> 2);
      out += B64_ALPHABET.charAt((b0 & 3) << 4 | (b1 >= 0 ? b1 >> 4 : 0));
      out += b1 >= 0 ? B64_ALPHABET.charAt((b1 & 15) << 2 | (b2 >= 0 ? b2 >> 6 : 0)) : "=";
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
  function parseRedactRules(raw) {
    var s = String(raw == null ? "" : raw).trim();
    if (!s)
      return [];
    if (/^\d+$/.test(s))
      return [s + " 条脱敏规则"];
    var parts = s.split(/[,;|、，]+/);
    var out = [];
    for (var i = 0;i < parts.length; i++) {
      var token = parts[i].trim();
      if (!token)
        continue;
      var lower = token.toLowerCase();
      var label = Object.prototype.hasOwnProperty.call(REDACT_RULE_LABELS, lower) ? REDACT_RULE_LABELS[lower] : token;
      if (out.indexOf(label) < 0)
        out.push(label);
    }
    return out;
  }
  function parseBundlePreviewKv(kv) {
    kv = kv || {};
    var files = Math.max(0, Math.round(Number(kv.PREVIEW_FILES)) || 0);
    var estBytes = Math.max(0, Math.round(Number(kv.PREVIEW_EST_BYTES)) || 0);
    var csvCount = Math.max(0, Math.round(Number(kv.PREVIEW_CSV_COUNT)) || 0);
    var redactRules = parseRedactRules(kv.PREVIEW_REDACT_RULES);
    var items = [];
    var re = /^PREVIEW_ITEM_(\d+)$/;
    for (var key in kv) {
      if (!Object.prototype.hasOwnProperty.call(kv, key))
        continue;
      if (!re.test(key))
        continue;
      var raw = String(kv[key] == null ? "" : kv[key]).trim();
      if (!raw)
        continue;
      var seg = raw.split("|");
      if (seg.length < 3)
        continue;
      var path = String(seg[0] || "").trim();
      if (!path)
        continue;
      var bytes = Number(seg[1]);
      items.push({
        path,
        bytes: isFinite(bytes) && bytes >= 0 ? Math.round(bytes) : 0,
        category: seg.length > 3 ? seg.slice(2).join("|").trim() : String(seg[2] || "").trim()
      });
    }
    return { files, estBytes, csvCount, redactRules, items };
  }

  // webroot-src/js/v353-w5-pure.js
  var CAPABILITY_LEVEL_TEXT = {
    verified: "真机深度支持",
    probed: "通用探测可用",
    experimental: "实验/受限",
    unsupported: "本机不支持/未启用"
  };
  var CAPABILITY_ORDER = [
    { id: "cvchg_ko", label: "5-KMI 内核恒压控充钩子" },
    { id: "pps_55w", label: "55W PPS 满血解锁" },
    { id: "batt_health", label: "硅碳电池真健康反推" },
    { id: "shell_escort", label: "三路门控壳温智能护航" },
    { id: "zram_lz4kds", label: "ZRAM 与内置 LZ4KDS + SDDC" },
    { id: "touch_rate", label: "触控采样率与 24811 固件覆盖" },
    { id: "uv_jierong", label: "电池低压解容" },
    { id: "low_batt", label: "1% 防超级省电策略" }
  ];
  var TILE_BINDING_META = [
    { value: "bright_cap", label: "亮屏快充开关" },
    { value: "preset:daily", label: "日常均衡" },
    { value: "preset:turbo", label: "极速快充" },
    { value: "preset:gentle", label: "低温护电池" },
    { value: "preset:gaming", label: "边玩边充" }
  ];
  var TILE_BINDING_LABELS = {
    bright_cap: "亮屏快充开关",
    charge_limit: "停充保护开关",
    "preset:daily": "日常均衡",
    "preset:turbo": "极速快充",
    "preset:gentle": "低温护电池",
    "preset:gaming": "边玩边充"
  };
  function bindingItem(value, label) {
    return { value, label };
  }
  function tileBindingLabel(mode) {
    var key = String(mode == null ? "" : mode);
    return Object.prototype.hasOwnProperty.call(TILE_BINDING_LABELS, key) ? TILE_BINDING_LABELS[key] : "";
  }
  function resolveAvailableTileBindings(features) {
    var out = [];
    for (var i = 0;i < TILE_BINDING_META.length; i++) {
      out.push(bindingItem(TILE_BINDING_META[i].value, TILE_BINDING_META[i].label));
      if (i === 0 && features && features.tileChargeLimit === true) {
        out.push(bindingItem("charge_limit", TILE_BINDING_LABELS["charge_limit"]));
      }
    }
    return out;
  }
  function kvText(v) {
    return String(v == null ? "" : v).trim();
  }
  function kvOn(v) {
    return kvText(v) === "1";
  }
  function kmiExperimental(kmi) {
    return kmi.indexOf("6.1-") >= 0 || kmi.indexOf("6.18-") >= 0;
  }
  function kmiProduction(kmi) {
    return kmi.indexOf("6.6-") === 0 || kmi.indexOf("6.12-") === 0;
  }
  function isFlagshipDevice(kv) {
    if (kvText(kv.DEVICE_TIER) === "flagship_pkr110")
      return true;
    return kvText(kv.DEVICE_MODEL).toUpperCase().indexOf("PKR110") >= 0;
  }
  function hasStatusSnapshot(kv) {
    if (!kv || typeof kv !== "object")
      return false;
    return kvText(kv.DEVICE_MODEL) !== "" || kvText(kv.DEVICE_TIER) !== "" || kvText(kv.KMI_KEY) !== "" || kvText(kv.HOOK_LOADED) !== "";
  }
  function resultItem(def, level, evidence) {
    return {
      id: def.id,
      label: def.label,
      level,
      levelText: CAPABILITY_LEVEL_TEXT[level] || CAPABILITY_LEVEL_TEXT.unsupported,
      evidence
    };
  }
  function evalCvchgKo(kv, flagship) {
    var kmi = kvText(kv.KMI_KEY);
    var loaded = kvOn(kv.HOOK_LOADED);
    var abi = kvText(kv.KO_ABI);
    var reason = kvText(kv.HOOK_FAIL_REASON);
    var chargeOn = kvText(kv.CFG_CHARGE_ENABLE) !== "0";
    var evidence;
    var level;
    if (loaded) {
      if (kmiExperimental(kmi)) {
        level = "experimental";
      } else if (kmiProduction(kmi)) {
        level = flagship ? "verified" : "probed";
      } else {
        level = "experimental";
      }
      evidence = "KMI " + (kmi || "未上报") + " · HOOK_LOADED=1 · ko_abi=" + (abi || "未上报");
      if (kmiExperimental(kmi))
        evidence += " · 实验 KMI 档";
      else if (!kmiProduction(kmi))
        evidence += " · KMI 未列入生产矩阵";
    } else if (chargeOn) {
      level = "experimental";
      evidence = "KMI " + (kmi || "未上报") + " · HOOK_LOADED=0" + (reason && reason !== "none" ? "（" + reason + "）" : "") + " · 充控已开，降级用户态控流";
    } else {
      level = "unsupported";
      evidence = "KMI " + (kmi || "未上报") + " · HOOK_LOADED=0 · 充电接管已关闭（CFG_CHARGE_ENABLE=0）";
    }
    return { level, evidence };
  }
  function evalPps55w(kv, flagship) {
    var dtbo = kvText(kv.DTBO_PPS_5A);
    var unlockable = kvOn(kv.POLICY_PPS_55W_UNLOCKABLE);
    var stat = parsePpsUnlockStat(kv.PPS_UNLOCK_STAT);
    var scanOk = !!(stat && stat.scanOk);
    if (dtbo === "1") {
      return { level: "verified", evidence: "DTBO_PPS_5A=1 · 修改版 DTBO 原生 5A PPS" };
    }
    if (unlockable) {
      if (scanOk) {
        return {
          level: flagship ? "verified" : "probed",
          evidence: "POLICY_PPS_55W_UNLOCKABLE=1 · Hook G scan_ok=1（免改 DTBO）" + (flagship ? "" : " · 通用机型按探测支持")
        };
      }
      return {
        level: "experimental",
        evidence: "POLICY_PPS_55W_UNLOCKABLE=1 · Hook G scan_ok=0（未扫描通过，暂按 3A 上限）"
      };
    }
    return {
      level: "unsupported",
      evidence: "POLICY_PPS_55W_UNLOCKABLE=0 · 受限于机型/固件 3A 上限（DTBO_PPS_5A=" + (dtbo || "unknown") + "）"
    };
  }
  function evalBattHealth(kv) {
    var coeffOk = kvOn(kv.BATT_TERM_COEFF_OK);
    var match = kvText(kv.BATT_TERM_TABLE_MATCH);
    if (!coeffOk) {
      return {
        level: "unsupported",
        evidence: "BATT_TERM_COEFF_OK=0" + (match ? " · 匹配=" + match : "") + " · 仅基础表显"
      };
    }
    if (match === "exact_model") {
      return { level: "verified", evidence: "BATT_TERM_TABLE_MATCH=exact_model · BATT_TERM_COEFF_OK=1" };
    }
    if (match === "single_fallback" || match === "consensus_fallback") {
      return {
        level: "probed",
        evidence: "BATT_TERM_TABLE_MATCH=" + match + " · BATT_TERM_COEFF_OK=1（兜底系数）"
      };
    }
    return {
      level: "unsupported",
      evidence: "BATT_TERM_TABLE_MATCH=" + (match || "未上报") + " · 无可用 DT 截止系数表，仅基础表显"
    };
  }
  function evalShellEscort(kv) {
    var n = Number(kvText(kv.SHELL_INJECT_TZ_COUNT));
    if (!isFinite(n) || n < 0)
      n = 0;
    n = Math.floor(n);
    var nodeOk = kvOn(kv.SHELL_INJECT_NODE_OK);
    var level = n >= 3 ? "verified" : n >= 1 ? "probed" : "unsupported";
    var evidence = "已识别 " + n + " 路门控温区 · SHELL_INJECT_NODE_OK=" + (nodeOk ? "1" : "0") + (n === 0 && nodeOk ? "（节点可用但未检出温控区）" : "");
    return { level, evidence };
  }
  function evalZramLz4kds(kv, flagship) {
    var algo = kvText(kv.ZRAM_ALGO_ACTIVE) || "未启用";
    var detected = kvOn(kv.ZRAM_LZ4KDS_DETECTED);
    if (flagship) {
      return {
        level: "verified",
        evidence: "当前算法 " + algo + " · 内置 c17/c16 双变体 LZ4KDS+SDDC 侧载通道" + (detected ? " · 已检出内置 LZ4KDS" : "")
      };
    }
    return {
      level: "probed",
      evidence: "当前算法 " + algo + " · 内置 LZ4KDS 硬锁仅 PKR110，通用系统 ZRAM 容量/算法管理可用" + (detected ? " · 已检出 LZ4KDS" : "")
    };
  }
  function evalTouchRate(kv, flagship) {
    var avail = kvOn(kv.TOUCH_AVAILABLE);
    if (flagship) {
      return { level: "verified", evidence: "touchHidlTest + 24811 固件 XML 双通道（PKR110）" };
    }
    if (avail) {
      return { level: "probed", evidence: "TOUCH_AVAILABLE=1 · 通用 HIDL 通道（默认关闭防误触）" };
    }
    return {
      level: "unsupported",
      evidence: "TOUCH_AVAILABLE=" + (kvText(kv.TOUCH_AVAILABLE) || "0") + " · 未检测到可用触控采样率通道"
    };
  }
  function evalUvJierong(kv, flagship) {
    var cells = kvText(kv.CELL_SERIES);
    var effMv = kvText(kv.EFF_SHUTDOWN_VOLTAGE);
    var src = kvText(kv.EFF_SHUTDOWN_VOLTAGE_SRC);
    var enabled = kvText(kv.EFF_SHUTDOWN_ENABLE);
    var verified = flagship && cells === "2";
    var evidence = "CELL_SERIES=" + (cells || "未上报") + " · EFF_SHUTDOWN_VOLTAGE=" + (effMv ? effMv + " mV" : "未上报") + (src ? "（" + src + "）" : "") + (verified ? " · 2S 双电芯可解容" : " · 按 1S/2S 探测，默认安全关闭");
    if (enabled === "0")
      evidence += " · 当前关闭（EFF_SHUTDOWN_ENABLE=0）";
    return { level: verified ? "verified" : "probed", evidence };
  }
  function evalLowBatt(kv) {
    var nativeApplied = kvOn(kv.SUPER_PS_NATIVE_APPLIED);
    var legacyApplied = kvOn(kv.LOW_BATT_APPLIED);
    var applied = nativeApplied || legacyApplied;
    var enabled = kvOn(kv.CFG_LOW_BATT_HOLD_ENABLE);
    var mode = kvText(kv.CFG_LOW_BATT_HOLD_MODE) === "dumpsys" ? "dumpsys" : "native";
    var pid = Number(kvText(kv.LOW_BATT_PID));
    if (!isFinite(pid) || pid < 0)
      pid = 0;
    pid = Math.floor(pid);
    var level;
    if (applied)
      level = "verified";
    else if (enabled && mode === "native")
      level = "probed";
    else if (enabled && mode === "dumpsys" && pid > 1)
      level = "probed";
    else if (enabled)
      level = "experimental";
    else
      level = "unsupported";
    var evidence = "CFG_LOW_BATT_HOLD_MODE=" + mode + " · CFG_LOW_BATT_HOLD_ENABLE=" + (enabled ? "1" : "0") + " · SUPER_PS_NATIVE_APPLIED=" + (nativeApplied ? "1" : "0");
    if (kv.LOW_BATT_APPLIED !== undefined)
      evidence += " · LOW_BATT_APPLIED=" + (legacyApplied ? "1" : "0");
    evidence += " · LOW_BATT_PID=" + (pid > 1 ? String(pid) : "—");
    return { level, evidence };
  }
  function deviceLineText(kv, flagship) {
    var modelRaw = kvText(kv.DEVICE_MODEL);
    var model = flagship ? "一加 Ace 5 Pro（PKR110）" : modelRaw || "欧加通用机型";
    var kmi = kvText(kv.KMI_KEY) || "未上报";
    var cells = kvText(kv.CELL_SERIES);
    var cellTxt = cells === "1" ? "1S 单电芯" : cells === "2" ? "2S 双电芯" : "拓扑未上报";
    return "机型 " + model + " · 内核 " + kmi + " · 电芯 " + cellTxt;
  }
  function evaluateTier(kv, flagship) {
    if (flagship) {
      return { tier: "flagship", tierText: "旗舰深度定制 · PKR110", tierBadge: "ok" };
    }
    var kmi = kvText(kv.KMI_KEY);
    var hookDown = kvText(kv.HOOK_LOADED) !== "1" && kvText(kv.CFG_CHARGE_ENABLE) !== "0";
    if (kmiExperimental(kmi) || kvOn(kv.KO_FALLBACK) || hookDown) {
      return { tier: "experimental", tierText: "实验 KMI / 用户态降级", tierBadge: "warn" };
    }
    return { tier: "generic", tierText: "欧加通用 · DT 自动标定", tierBadge: "info" };
  }
  function evaluateCapabilityMatrix(statusKv) {
    if (!hasStatusSnapshot(statusKv)) {
      return {
        ready: false,
        tier: "",
        tierText: "等待状态同步…",
        tierBadge: "",
        deviceLine: "等待状态同步…",
        items: []
      };
    }
    var kv = statusKv;
    var flagship = isFlagshipDevice(kv);
    var tierInfo = evaluateTier(kv, flagship);
    var evals = {
      cvchg_ko: evalCvchgKo(kv, flagship),
      pps_55w: evalPps55w(kv, flagship),
      batt_health: evalBattHealth(kv),
      shell_escort: evalShellEscort(kv),
      zram_lz4kds: evalZramLz4kds(kv, flagship),
      touch_rate: evalTouchRate(kv, flagship),
      uv_jierong: evalUvJierong(kv, flagship),
      low_batt: evalLowBatt(kv)
    };
    var items = [];
    for (var i = 0;i < CAPABILITY_ORDER.length; i++) {
      var def = CAPABILITY_ORDER[i];
      var res = evals[def.id] || { level: "unsupported", evidence: "未上报" };
      items.push(resultItem(def, res.level, res.evidence));
    }
    return {
      ready: true,
      tier: tierInfo.tier,
      tierText: tierInfo.tierText,
      tierBadge: tierInfo.tierBadge,
      deviceLine: deviceLineText(kv, flagship),
      items
    };
  }

  // webroot-src/js/governance.js
  var govNav = null;
  var confDiffPending = null;
  var confDiffSkipSession = false;
  var txnBusy = false;
  var txnInfo = null;
  var txnSupported = null;
  var ownershipBusy = false;
  var preflightBusy = false;
  var preflightLoaded = false;
  var runtimeStatsBusy = false;
  var compatDiffBusy = false;
  var compatAckBusy = false;
  var compatDiffLoaded = false;
  function el(tag, cls, text) {
    var node = document.createElement(tag);
    if (cls)
      node.className = cls;
    if (text !== undefined && text !== null)
      node.textContent = text;
    return node;
  }
  function setSheetOpen(layer, id, open) {
    if (!layer)
      return;
    var sheet = layer.querySelector(".mx-sheet");
    if (open) {
      var wasHidden = layer.hidden;
      layer.hidden = false;
      if (wasHidden)
        layerBackPush(id);
      layer.classList.add("is-open");
      if (sheet)
        sheet.classList.add("is-in");
      syncScrollLock();
      pushModalFocus(layer);
    } else {
      layer.hidden = true;
      layer.classList.remove("is-open");
      if (sheet)
        sheet.classList.remove("is-in");
      popModalFocus(layer);
      syncScrollLock();
    }
  }
  function renderConfDiffItems(items) {
    var host = $("confDiffList");
    if (!host)
      return;
    host.textContent = "";
    for (var i = 0;i < items.length; i++) {
      var it = items[i];
      var row = el("div", "conf-diff-row");
      row.appendChild(el("span", "conf-diff-key", it.label + "（" + it.key + "）"));
      var val = el("span", "conf-diff-val");
      val.appendChild(el("span", "conf-diff-old", it.oldText));
      var arrow = el("span", "conf-diff-arrow", " → ");
      arrow.setAttribute("aria-hidden", "true");
      val.appendChild(arrow);
      val.appendChild(el("span", "conf-diff-new", it.newText));
      row.appendChild(val);
      host.appendChild(row);
    }
  }
  function requestConfSave(pairs, run) {
    if (typeof run !== "function")
      return;
    if (confDiffSkipSession) {
      run();
      return;
    }
    var layer = $("confDiffSheet");
    if (!layer) {
      run();
      return;
    }
    var items = buildConfDiffItems(pairs, state.formBaseline || {}, FORM_FIELDS, getSettingMeta);
    if (!items.length) {
      run();
      return;
    }
    renderConfDiffItems(items);
    var skip = $("confDiffSkip");
    if (skip)
      skip.checked = false;
    confDiffPending = run;
    setSheetOpen(layer, "confDiffSheet", true);
  }
  function hideConfDiffSheetQuiet() {
    var layer = $("confDiffSheet");
    if (!layer || layer.hidden)
      return;
    layerBackDropQuiet("confDiffSheet");
    var sheet = layer.querySelector(".mx-sheet");
    layer.hidden = true;
    layer.classList.remove("is-open");
    if (sheet)
      sheet.classList.remove("is-in");
    popModalFocus(layer);
    syncScrollLock();
  }
  function closeConfDiffSheet() {
    var layer = $("confDiffSheet");
    if (!layer || layer.hidden)
      return;
    if (layerBackRequestClose("confDiffSheet"))
      return;
    confDiffPending = null;
    setSheetOpen(layer, "confDiffSheet", false);
  }
  function confirmConfDiff() {
    var run = confDiffPending;
    var skip = $("confDiffSkip");
    var skipNow = !!(skip && skip.checked);
    confDiffPending = null;
    hideConfDiffSheetQuiet();
    if (skipNow)
      confDiffSkipSession = true;
    if (typeof run === "function")
      run();
  }
  function renderConfTxn(info) {
    var row = $("confUndoRow");
    var infoEl = $("confUndoInfo");
    var btn = $("confUndoBtn");
    if (!row)
      return;
    if (!info || !info.hasTxn) {
      row.hidden = true;
      return;
    }
    row.hidden = false;
    if (infoEl) {
      infoEl.textContent = "最近一次保存事务：" + info.count + " 项" + (info.conflict ? "（磁盘值已被外部修改，撤销前会自动校验）" : "");
    }
    if (btn) {
      btn.disabled = false;
      btn.textContent = "撤销上次保存（" + info.count + " 项）";
    }
  }
  function renderConfTxnUnsupported() {
    var row = $("confUndoRow");
    var infoEl = $("confUndoInfo");
    var btn = $("confUndoBtn");
    if (!row)
      return;
    row.hidden = false;
    if (infoEl)
      infoEl.textContent = "当前后端尚未提供保存事务撤销（需升级带 conf_txn_info / conf_undo 的主控）";
    if (btn) {
      btn.disabled = true;
      btn.textContent = "撤销上次保存";
    }
  }
  async function refreshConfTxn() {
    if (txnBusy)
      return false;
    txnBusy = true;
    try {
      var res = await execAsync(sh("conf_txn_info"), 1e4);
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        txnSupported = false;
        txnInfo = null;
        renderConfTxnUnsupported();
        return false;
      }
      txnSupported = true;
      txnInfo = parseConfTxnInfo(kv);
      renderConfTxn(txnInfo);
      return true;
    } catch (e) {
      txnSupported = false;
      txnInfo = null;
      renderConfTxnUnsupported();
      return false;
    } finally {
      txnBusy = false;
    }
  }
  async function doConfUndo() {
    if (txnBusy) {
      toast("事务撤销正在执行，请稍候再试");
      return;
    }
    txnBusy = true;
    setBusy(true);
    try {
      var res = await execAsync(sh("conf_undo"), 15000);
      var kv = parseKV(res.out);
      if (isCmdOk(res, kv)) {
        var undone = num(kv.UNDONE_COUNT, 0);
        var msg = "已撤销上次保存（" + undone + " 项）";
        if (kv.NEED_REBOOT === "1")
          msg += "；部分项需重启后生效";
        toast(msg);
        if (typeof hooks.loadStatus === "function") {
          try {
            await hooks.loadStatus(true);
          } catch (e2) {}
        }
        txnBusy = false;
        await refreshConfTxn();
        return;
      }
      var code = String(kv && (kv.CODE || kv.ERR) || "");
      if (code === "undo_conflict") {
        var keys = String(kv && kv.CONFLICT_KEYS || "").split(/[,\s]+/).filter(function(k) {
          return !!k;
        });
        toast(keys.length ? "撤销已中止：以下键已被外部修改，未做任何改动：" + keys.join("、") : "撤销已中止：配置已被外部修改，未做任何改动");
      } else if (code === "no_txn") {
        toast("没有可撤销的保存事务");
      } else {
        toast(formatCmdError(res, kv, "撤销保存失败"));
      }
      txnBusy = false;
      await refreshConfTxn();
    } catch (e) {
      txnBusy = false;
      toast("撤销保存失败：" + (e && e.message || e));
    } finally {
      setBusy(false);
    }
  }
  function requestConfUndo() {
    if (txnBusy) {
      toast("事务撤销正在执行，请稍候再试");
      return;
    }
    var count = txnInfo && txnInfo.count ? txnInfo.count : 0;
    openModal("撤销上次保存", "将把最近一次配置保存涉及的 " + count + " 个键恢复为保存前的值；若磁盘值已被外部修改，本次撤销会自动中止，不会盲覆。是否继续？", function() {
      doConfUndo();
    }, { confirmText: "撤销保存", cancelText: "取消", confirmDanger: true });
  }
  function ownerLabelText(owner) {
    var o = String(owner == null ? "" : owner).trim();
    if (o === "external:oc_daemon")
      return "外部高刷守护";
    return ownershipOwnerLabel(owner);
  }
  function ownershipOrder(items) {
    var out = [];
    var used = {};
    for (var i = 0;i < OWNERSHIP_IDS.length; i++) {
      var id = OWNERSHIP_IDS[i];
      for (var j = 0;j < items.length; j++) {
        if (items[j].id === id) {
          out.push(items[j]);
          used[id] = 1;
          break;
        }
      }
    }
    for (var k = 0;k < items.length; k++) {
      if (!used[items[k].id])
        out.push(items[k]);
    }
    return out;
  }
  function renderOwnership(data) {
    var badge = $("ownershipBadge");
    var host = $("ownershipList");
    if (badge) {
      badge.className = "badge";
      badge.textContent = data.count + " 个子系统";
    }
    if (!host)
      return;
    host.textContent = "";
    var rows = ownershipOrder(data.items || []);
    if (!rows.length) {
      host.appendChild(el("div", "empty-tip", "当前后端未返回接管归属数据"));
      return;
    }
    for (var i = 0;i < rows.length; i++) {
      var rec = rows[i];
      var name = OWNERSHIP_NAMES[rec.id] || rec.id;
      var ownerText = ownerLabelText(rec.owner);
      var st = ownershipState(rec);
      var warns = ownershipWarnings(rec);
      var btn = el("button", "own-row");
      btn.type = "button";
      btn.setAttribute("data-own-id", rec.id);
      var aria = name + "，归属 " + ownerText + "，状态 " + st.text + (warns.length ? "，" + warns.join("、") : "") + "，点击前往对应设置";
      btn.setAttribute("aria-label", aria);
      if (rec.note)
        btn.setAttribute("title", rec.note);
      var main = el("span", "own-main");
      main.appendChild(el("span", "own-name", name));
      main.appendChild(el("span", "own-owner", ownerText));
      btn.appendChild(main);
      var end = el("span", "own-end");
      end.appendChild(el("span", "own-pill is-" + st.tone, st.text));
      if (warns.length) {
        var warnBox = el("span", "own-warns");
        for (var w = 0;w < warns.length; w++)
          warnBox.appendChild(el("span", "own-warn", warns[w]));
        end.appendChild(warnBox);
      }
      btn.appendChild(end);
      host.appendChild(btn);
    }
  }
  function renderOwnershipUnsupported() {
    var badge = $("ownershipBadge");
    var host = $("ownershipList");
    if (badge) {
      badge.className = "badge";
      badge.textContent = "当前后端不支持";
    }
    if (!host)
      return;
    host.textContent = "";
    host.appendChild(el("div", "empty-tip", "当前后端尚未提供接管归属总表（需升级带 ownership 命令的主控）"));
  }
  async function refreshOwnership() {
    if (ownershipBusy)
      return false;
    ownershipBusy = true;
    var btn = $("ownershipRefreshBtn");
    if (btn)
      btn.disabled = true;
    try {
      var res = await execAsync(sh("ownership"), 12000);
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        renderOwnershipUnsupported();
        return false;
      }
      var data = parseOwnershipKv(kv);
      renderOwnership(data);
      return true;
    } catch (e) {
      renderOwnershipUnsupported();
      return false;
    } finally {
      ownershipBusy = false;
      if (btn)
        btn.disabled = false;
    }
  }
  function renderPreflightBadge(sum) {
    var badge = $("preflightBadge");
    if (!badge)
      return;
    badge.className = "badge" + (sum && sum.tone ? " " + sum.tone : "");
    badge.textContent = sum ? sum.text : "未检测";
  }
  function renderPreflight(data, sum) {
    renderPreflightBadge(sum);
    var host = $("preflightList");
    if (!host)
      return;
    host.textContent = "";
    var items = data.items || [];
    if (!items.length) {
      host.appendChild(el("div", "empty-tip", "当前后端未返回资产盘点明细"));
      return;
    }
    for (var i = 0;i < items.length; i++) {
      var it = items[i];
      var tone = preflightStatusTone(it.status);
      var row = el("div", "pf-row");
      row.setAttribute("data-pf-id", it.id);
      row.appendChild(el("span", "pf-dot is-" + tone));
      var text = el("span", "pf-text");
      text.appendChild(el("span", "pf-label", it.label));
      if (it.detail)
        text.appendChild(el("span", "pf-detail", it.detail));
      row.appendChild(text);
      host.appendChild(row);
    }
  }
  function renderPreflightUnsupported() {
    renderPreflightBadge({ text: "未检测", tone: "" });
    var host = $("preflightList");
    if (!host)
      return;
    host.textContent = "";
    host.appendChild(el("div", "empty-tip", "当前后端尚未提供升级前资产自检（需升级带 preflight_audit 命令的主控）"));
  }
  async function runPreflightAudit() {
    if (preflightBusy)
      return false;
    preflightBusy = true;
    var btn = $("preflightRefreshBtn");
    if (btn)
      btn.disabled = true;
    try {
      var res = await execAsync(sh("preflight_audit"), 12000);
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        preflightLoaded = true;
        renderPreflightUnsupported();
        return false;
      }
      preflightLoaded = true;
      var data = parsePreflightKv(kv);
      renderPreflight(data, preflightSummary(kv));
      return true;
    } catch (e) {
      preflightLoaded = true;
      renderPreflightUnsupported();
      return false;
    } finally {
      preflightBusy = false;
      if (btn)
        btn.disabled = false;
    }
  }
  function hideRuntimeStatsCard() {
    var card = $("runtimeStatsCard");
    if (card)
      card.hidden = true;
  }
  function rtMetric(label, value) {
    var sp = el("span", "rt-metric");
    sp.appendChild(document.createTextNode(label + " "));
    sp.appendChild(el("b", "", String(value == null ? 0 : value)));
    return sp;
  }
  function renderRuntimeStats(data) {
    var card = $("runtimeStatsCard");
    var host = $("runtimeStatsList");
    if (!card || !host)
      return;
    var rows = data && Array.isArray(data.rows) ? data.rows : [];
    if (!rows.length) {
      hideRuntimeStatsCard();
      return;
    }
    var badge = $("runtimeStatsBadge");
    if (badge) {
      badge.className = "badge rt-badge";
      badge.textContent = runtimeBadgeText(data);
    }
    host.textContent = "";
    for (var i = 0;i < rows.length; i++) {
      var rec = rows[i];
      var row = el("div", "rt-row");
      var head = el("div", "rt-head");
      head.appendChild(el("span", "rt-name", rec.label || rec.id));
      head.appendChild(el("span", "rt-pill " + (rec.running ? "is-run" : "is-idle"), rec.running ? "运行中 PID " + (rec.pid || "—") : "待机零进程"));
      row.appendChild(head);
      var metrics = el("div", "rt-metrics");
      metrics.appendChild(rtMetric("唤醒/巡检", rec.metricA));
      metrics.appendChild(rtMetric("零 fork/幂等跳过", rec.metricB));
      metrics.appendChild(rtMetric("写节点/动作", rec.metricC));
      row.appendChild(metrics);
      if (rec.note)
        row.appendChild(el("div", "rt-note", rec.note));
      host.appendChild(row);
    }
    card.hidden = false;
  }
  async function refreshRuntimeStats() {
    if (runtimeStatsBusy)
      return false;
    runtimeStatsBusy = true;
    var btn = $("runtimeStatsRefreshBtn");
    if (btn)
      btn.disabled = true;
    try {
      var res = await execAsync(sh("runtime_stats"), 1e4);
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        hideRuntimeStatsCard();
        return false;
      }
      var data = parseRuntimeStatsKv(kv);
      if (!data.rows.length) {
        hideRuntimeStatsCard();
        return false;
      }
      renderRuntimeStats(data);
      return true;
    } catch (e) {
      hideRuntimeStatsCard();
      return false;
    } finally {
      runtimeStatsBusy = false;
      if (btn)
        btn.disabled = false;
    }
  }
  function hideCompatDiffCard() {
    var card = $("compatDiffCard");
    if (card)
      card.hidden = true;
  }
  function renderCompatBadge(badge) {
    var node = $("compatDiffBadge");
    if (!node)
      return;
    node.className = "badge compat-badge" + (badge && badge.tone ? " " + badge.tone : "");
    node.textContent = badge && badge.text ? badge.text : "待比对";
  }
  function createCompatRow(it) {
    var status = it && it.status ? it.status : "changed";
    var row = el("div", "compat-row is-" + status);
    var head = el("div", "compat-row-head");
    head.appendChild(el("span", "compat-name", it.label || it.id));
    if (status !== "unchanged") {
      head.appendChild(el("span", "compat-pill is-" + status, compatStatusLabel(status)));
    }
    row.appendChild(head);
    if (status === "unchanged") {
      row.appendChild(el("div", "compat-same", "✓ 与基线一致（" + (it.curVal || "—") + "）"));
      return row;
    }
    var vals = el("div", "compat-vals");
    vals.appendChild(el("span", "compat-vals-old", it.prevVal || "—"));
    vals.appendChild(document.createTextNode(" → "));
    vals.appendChild(el("span", "compat-vals-cur", it.curVal || "—"));
    row.appendChild(vals);
    if (it.note)
      row.appendChild(el("div", "compat-note", "恢复建议：" + it.note));
    return row;
  }
  function renderCompatDiff(data) {
    var card = $("compatDiffCard");
    var host = $("compatDiffList");
    if (!card || !host)
      return;
    card.hidden = false;
    renderCompatBadge(compatDiffBadge(data));
    var ver = $("compatVersionBar");
    if (ver)
      ver.textContent = compatVersionLine(data);
    var ack = $("compatDiffAckBtn");
    if (ack)
      ack.hidden = !(data && data.otaPendingAck === true);
    card.classList.toggle("is-regressed", !!(data && data.regressedCount > 0));
    host.textContent = "";
    var items = data && Array.isArray(data.items) ? data.items : [];
    if (!items.length) {
      host.appendChild(el("div", "empty-tip", "当前后端尚未提供兼容差异明细"));
    } else {
      for (var i = 0;i < items.length; i++)
        host.appendChild(createCompatRow(items[i]));
    }
    card.open = compatDiffShouldExpand(data);
  }
  async function refreshCompatDiff() {
    if (compatDiffBusy)
      return false;
    compatDiffBusy = true;
    var btn = $("compatDiffRefreshBtn");
    if (btn)
      btn.disabled = true;
    try {
      var res = await execAsync(sh("compat_diff"), 12000);
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        hideCompatDiffCard();
        return false;
      }
      if (kv.DIFF_COUNT === undefined && kv.HAS_BASELINE === undefined) {
        hideCompatDiffCard();
        return false;
      }
      var data = parseCompatDiffKv(kv);
      compatDiffLoaded = true;
      renderCompatDiff(data);
      return true;
    } catch (e) {
      hideCompatDiffCard();
      return false;
    } finally {
      compatDiffBusy = false;
      if (btn)
        btn.disabled = false;
    }
  }
  async function ackCompatBaseline() {
    if (compatAckBusy)
      return;
    compatAckBusy = true;
    var btn = $("compatDiffAckBtn");
    if (btn)
      btn.disabled = true;
    try {
      var res = await execAsync(sh("ota_ack"), 15000);
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        toast(formatCmdError(res, kv, "确认新系统基线失败"));
        return;
      }
      toast("已确认新系统基线");
      await refreshCompatDiff();
      if (typeof hooks.loadStatus === "function") {
        try {
          await hooks.loadStatus(true);
        } catch (e2) {}
      }
    } catch (e) {
      toast("确认新系统基线失败，请稍后重试");
    } finally {
      compatAckBusy = false;
      if (btn)
        btn.disabled = false;
    }
  }
  var CAPABILITY_LEVEL_SET = {
    verified: "verified",
    probed: "probed",
    experimental: "experimental",
    unsupported: "unsupported"
  };
  function capabilityLevelTone(level) {
    return CAPABILITY_LEVEL_SET[level] || "unsupported";
  }
  function renderCapabilityRow(it) {
    var row = el("div", "cap-row");
    row.setAttribute("data-cap-id", it.id);
    var head = el("div", "cap-head");
    head.appendChild(el("span", "cap-name", it.label));
    head.appendChild(el("span", "cap-pill is-" + capabilityLevelTone(it.level), it.levelText));
    row.appendChild(head);
    row.appendChild(el("div", "cap-evidence", it.evidence));
    return row;
  }
  function renderCapabilityTierCard(statusKv) {
    var card = $("capabilityTierCard");
    if (!card)
      return;
    if (!card.open && state.subpage !== "settings:update")
      return;
    var data = evaluateCapabilityMatrix(statusKv);
    var badge = $("capabilityTierBadge");
    if (badge) {
      badge.className = "badge cap-badge" + (data.ready && data.tierBadge ? " " + data.tierBadge : "");
      badge.textContent = data.ready ? data.tierText : "等待状态同步…";
    }
    var bar = $("capabilityDeviceBar");
    if (bar)
      bar.textContent = data.ready ? data.deviceLine : "等待状态同步…";
    var host = $("capabilityTierList");
    if (!host)
      return;
    host.textContent = "";
    if (!data.ready) {
      host.appendChild(el("div", "empty-tip", "等待状态同步…"));
      return;
    }
    for (var i = 0;i < data.items.length; i++)
      host.appendChild(renderCapabilityRow(data.items[i]));
  }
  function bindGovernance(opts) {
    opts = opts || {};
    govNav = typeof opts.jumpToCard === "function" ? opts.jumpToCard : null;
    var confirmBtn = $("confDiffConfirm");
    if (confirmBtn)
      confirmBtn.addEventListener("click", confirmConfDiff);
    var diffLayer = $("confDiffSheet");
    if (diffLayer) {
      diffLayer.addEventListener("click", function(e) {
        if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close"))
          closeConfDiffSheet();
      });
    }
    var undoBtn = $("confUndoBtn");
    if (undoBtn)
      undoBtn.addEventListener("click", requestConfUndo);
    var ownRefresh = $("ownershipRefreshBtn");
    if (ownRefresh)
      ownRefresh.addEventListener("click", function() {
        refreshOwnership();
      });
    var ownList = $("ownershipList");
    if (ownList) {
      ownList.addEventListener("click", function(e) {
        var btn = e.target && e.target.closest ? e.target.closest("[data-own-id]") : null;
        if (!btn || !ownList.contains(btn))
          return;
        var id = btn.getAttribute("data-own-id") || "";
        var target = OWNERSHIP_TARGETS[id];
        if (target && govNav) {
          try {
            govNav(target.tab, target.subpage, target.card);
          } catch (err) {}
        }
      });
    }
    var pfRefresh = $("preflightRefreshBtn");
    if (pfRefresh)
      pfRefresh.addEventListener("click", function() {
        runPreflightAudit();
      });
    var pfCard = $("preflightCard");
    if (pfCard) {
      pfCard.addEventListener("toggle", function() {
        if (pfCard.open && !preflightLoaded)
          runPreflightAudit();
      });
    }
    var rtRefresh = $("runtimeStatsRefreshBtn");
    if (rtRefresh)
      rtRefresh.addEventListener("click", function() {
        refreshRuntimeStats();
      });
    var cdRefresh = $("compatDiffRefreshBtn");
    if (cdRefresh)
      cdRefresh.addEventListener("click", function() {
        refreshCompatDiff();
      });
    var cdAck = $("compatDiffAckBtn");
    if (cdAck)
      cdAck.addEventListener("click", function() {
        ackCompatBaseline();
      });
    var cdCard = $("compatDiffCard");
    if (cdCard) {
      cdCard.addEventListener("toggle", function() {
        if (cdCard.open && !compatDiffLoaded)
          refreshCompatDiff();
      });
    }
    var capCard = $("capabilityTierCard");
    if (capCard) {
      capCard.addEventListener("toggle", function() {
        if (capCard.open)
          renderCapabilityTierCard(state.statusFailed ? null : state.status);
      });
    }
  }

  // webroot-src/js/app-workbench.js
  var aw = {
    kvTouch: null,
    kvCharge: null,
    merged: [],
    current: null,
    busy: false,
    lastFailed: false
  };
  function el2(tag, cls, text) {
    var node = document.createElement(tag);
    if (cls)
      node.className = cls;
    if (text !== undefined && text !== null)
      node.textContent = text;
    return node;
  }
  function renderAppWorkbench() {
    var host = $("appWorkbenchList");
    var countEl = $("appWorkbenchCount");
    var dirVal = $("dirFeaturesAppWorkbenchVal");
    var touchList = aw.kvTouch ? parseTouchRulesKv(aw.kvTouch) : [];
    var chargeList = aw.kvCharge ? parseAppChargeRulesKv(aw.kvCharge) : [];
    aw.merged = mergeAppRules(touchList, chargeList, state.appNames || {});
    if (countEl)
      countEl.textContent = aw.merged.length ? aw.merged.length + " 个应用" : "暂无规则";
    if (dirVal)
      dirVal.textContent = aw.merged.length ? aw.merged.length + " 个应用" : "—";
    if (!host)
      return;
    host.textContent = "";
    if (!aw.merged.length) {
      var tip = el2("div", "empty-tip", aw.lastFailed ? "读取应用规则失败，请点「刷新列表」重试" : "暂无应用规则。点「新增应用规则」从本机应用中选择，一次设定触控采样率与前台充电策略。");
      host.appendChild(tip);
      return;
    }
    for (var i = 0;i < aw.merged.length; i++) {
      var item = aw.merged[i];
      var pkg = item.pkg;
      var name = item.name || appLabel(pkg) || "";
      var card = el2("button", "awb-card");
      card.type = "button";
      card.setAttribute("data-aw-pkg", pkg);
      card.setAttribute("aria-label", "编辑 " + (name || pkg) + " 的统一应用规则");
      attachAppIconSlot(card, pkg, name);
      var main = el2("span", "awb-main");
      main.appendChild(el2("span", "awb-name", name || pkg));
      main.appendChild(el2("span", "awb-pkg", pkg));
      card.appendChild(main);
      var badges = el2("span", "awb-badges");
      var tb = item.touchRate ? item.touchRate + "Hz" : "未设";
      badges.appendChild(el2("span", "awb-badge " + (item.touchRate ? "is-set" : "is-unset"), "触控 " + tb));
      var cb = item.chargeProfile ? awChargeLabel(item.chargeProfile) : "未设";
      badges.appendChild(el2("span", "awb-badge " + (item.chargeProfile ? "is-set" : "is-unset"), "充电 " + cb));
      card.appendChild(badges);
      host.appendChild(card);
    }
  }
  async function refreshAppWorkbench() {
    var tr = await loadTouchRules();
    var cr = await loadAppChargeRules();
    if (tr)
      aw.kvTouch = tr;
    if (cr)
      aw.kvCharge = cr;
    aw.lastFailed = !tr && !cr;
    renderAppWorkbench();
    return aw.merged;
  }
  function findMerged(pkg) {
    for (var i = 0;i < aw.merged.length; i++) {
      if (aw.merged[i].pkg === pkg)
        return aw.merged[i];
    }
    return null;
  }
  function syncWorkbenchChips() {
    var cur = aw.current;
    if (!cur)
      return;
    var tgroup = $("awTouchRates");
    if (tgroup) {
      var tbtns = tgroup.querySelectorAll("[data-aw-touch]");
      for (var i = 0;i < tbtns.length; i++) {
        tbtns[i].classList.toggle("active", tbtns[i].getAttribute("data-aw-touch") === cur.touchChoice);
      }
    }
    var cgroup = $("awChargeProfiles");
    if (cgroup) {
      var cbtns = cgroup.querySelectorAll("[data-aw-charge]");
      for (var j = 0;j < cbtns.length; j++) {
        cbtns[j].classList.toggle("active", cbtns[j].getAttribute("data-aw-charge") === cur.chargeChoice);
      }
    }
    var wrap = $("awTouchCustomWrap");
    if (wrap) {
      if (cur.touchChoice === "custom")
        wrap.removeAttribute("hidden");
      else
        wrap.setAttribute("hidden", "");
    }
  }
  function setSheetOpen2(layer, id, open) {
    if (!layer)
      return;
    var sheet = layer.querySelector(".mx-sheet");
    if (open) {
      var wasHidden = layer.hidden;
      layer.hidden = false;
      if (wasHidden)
        layerBackPush(id);
      layer.classList.remove("is-open");
      if (sheet)
        sheet.classList.remove("is-in", "is-out");
      layer.classList.add("is-open");
      if (sheet)
        sheet.classList.add("is-in");
      syncScrollLock();
      pushModalFocus(layer);
    } else {
      layer.hidden = true;
      layer.classList.remove("is-open");
      if (sheet)
        sheet.classList.remove("is-in", "is-out");
      popModalFocus(layer);
      syncScrollLock();
    }
  }
  function openWorkbenchSheet(pkg) {
    pkg = String(pkg || "").trim();
    if (!pkg)
      return;
    var layer = $("appWorkbenchSheet");
    if (!layer)
      return;
    var existing = findMerged(pkg);
    var touchRate = existing ? existing.touchRate : null;
    var chargeProfile = existing ? existing.chargeProfile : null;
    var touchChoice = "none";
    if (touchRate !== null && touchRate !== undefined) {
      touchChoice = TOUCH_RATE_PRESETS.indexOf(touchRate) >= 0 ? String(touchRate) : "custom";
    }
    var chargeChoice = chargeProfile && AW_CHARGE_OPTIONS.indexOf(chargeProfile) >= 0 ? chargeProfile : "none";
    aw.current = {
      pkg,
      origTouchRate: touchRate,
      origChargeProfile: chargeProfile,
      touchChoice,
      chargeChoice
    };
    var name = existing && existing.name ? existing.name : appLabel(pkg);
    var title = $("awSheetTitle");
    if (title)
      title.textContent = existing ? "编辑应用规则" : "新增应用规则";
    var pkgEl = $("awSheetPkg");
    if (pkgEl)
      pkgEl.textContent = (name ? name + " · " : "") + pkg;
    var custom = $("awTouchCustom");
    if (custom) {
      custom.value = touchChoice === "custom" && touchRate ? String(touchRate) : "";
      custom.disabled = touchChoice !== "custom";
    }
    syncWorkbenchChips();
    setSheetOpen2(layer, "appWorkbenchSheet", true);
  }
  function hideWorkbenchSheetQuiet() {
    var layer = $("appWorkbenchSheet");
    if (!layer || layer.hidden)
      return;
    layerBackDropQuiet("appWorkbenchSheet");
    var sheet = layer.querySelector(".mx-sheet");
    layer.hidden = true;
    layer.classList.remove("is-open");
    if (sheet)
      sheet.classList.remove("is-in", "is-out");
    popModalFocus(layer);
    syncScrollLock();
  }
  function closeWorkbenchSheet() {
    var layer = $("appWorkbenchSheet");
    if (!layer || layer.hidden)
      return;
    if (layerBackRequestClose("appWorkbenchSheet"))
      return;
    aw.current = null;
    setSheetOpen2(layer, "appWorkbenchSheet", false);
  }
  function selectedTouchRate() {
    var cur = aw.current;
    if (!cur || cur.touchChoice === "none")
      return { ok: true, value: null };
    if (cur.touchChoice === "custom") {
      var inp = $("awTouchCustom");
      var v = validateTouchRate(inp ? inp.value : "");
      if (v === null)
        return { ok: false, value: null };
      return { ok: true, value: v };
    }
    var preset = Number(cur.touchChoice);
    if (!isFinite(preset) || preset < 60 || preset > 1000)
      return { ok: false, value: null };
    return { ok: true, value: Math.round(preset) };
  }
  function selectedChargeProfile() {
    var cur = aw.current;
    if (!cur || cur.chargeChoice === "none")
      return null;
    return cur.chargeChoice;
  }
  function saveWorkbench() {
    var cur = aw.current;
    if (!cur || aw.busy)
      return;
    var pkg = cur.pkg;
    var t = selectedTouchRate();
    if (!t.ok) {
      toast("自定义采样率需为 60–1000 的整数");
      return;
    }
    var newTouch = t.value;
    var newCharge = selectedChargeProfile();
    var cmds = [];
    if (newTouch !== cur.origTouchRate) {
      if (newTouch === null)
        cmds.push({ argv: ["touch_rules", "del", pkg], label: "清除触控规则" });
      else
        cmds.push({ argv: ["touch_rules", "add", pkg, String(newTouch)], label: "触控 " + newTouch + "Hz" });
    }
    if (newCharge !== cur.origChargeProfile) {
      if (newCharge === null)
        cmds.push({ argv: ["app_charge_rules", "del", pkg], label: "清除充电规则" });
      else
        cmds.push({ argv: ["app_charge_rules", "add", pkg, newCharge], label: "充电 " + awChargeLabel(newCharge) });
    }
    if (!cmds.length) {
      toast("没有需要保存的改动");
      return;
    }
    aw.busy = true;
    enqueueMutation(async function() {
      try {
        for (var i = 0;i < cmds.length; i++) {
          var res = await execAsync(shArgs(cmds[i].argv), 12000);
          var kv = parseKV(res.out);
          if (!isCmdOk(res, kv)) {
            toast(formatCmdError(res, kv, "保存失败"));
            return;
          }
        }
        var labels = [];
        for (var j = 0;j < cmds.length; j++)
          labels.push(cmds[j].label);
        toast("已保存：" + labels.join("；"));
        hideWorkbenchSheetQuiet();
        aw.current = null;
        await refreshAppWorkbench();
        if (typeof hooks.loadStatus === "function") {
          try {
            await hooks.loadStatus(true);
          } catch (e2) {}
        }
      } finally {
        aw.busy = false;
      }
    });
  }
  function bindAppWorkbench() {
    var refreshBtn = $("appWorkbenchRefreshBtn");
    if (refreshBtn)
      refreshBtn.addEventListener("click", function() {
        refreshAppWorkbench();
      });
    var addBtn = $("appWorkbenchAddBtn");
    if (addBtn) {
      addBtn.addEventListener("click", function() {
        if (aw.busy)
          return;
        openAppPicker("inAppWorkbenchPkg", function(pkg) {
          openWorkbenchSheet(pkg);
        });
      });
    }
    var list = $("appWorkbenchList");
    if (list) {
      list.addEventListener("click", function(e) {
        var card = e.target && e.target.closest ? e.target.closest("[data-aw-pkg]") : null;
        if (!card || !list.contains(card))
          return;
        openWorkbenchSheet(card.getAttribute("data-aw-pkg"));
      });
    }
    var tgroup = $("awTouchRates");
    if (tgroup) {
      tgroup.addEventListener("click", function(e) {
        var btn = e.target && e.target.closest ? e.target.closest("[data-aw-touch]") : null;
        if (!btn || !tgroup.contains(btn) || !aw.current)
          return;
        aw.current.touchChoice = btn.getAttribute("data-aw-touch") || "none";
        var custom = $("awTouchCustom");
        if (custom)
          custom.disabled = aw.current.touchChoice !== "custom";
        syncWorkbenchChips();
        if (aw.current.touchChoice === "custom" && custom && custom.focus) {
          try {
            custom.focus();
          } catch (err) {}
        }
      });
    }
    var cgroup = $("awChargeProfiles");
    if (cgroup) {
      cgroup.addEventListener("click", function(e) {
        var btn = e.target && e.target.closest ? e.target.closest("[data-aw-charge]") : null;
        if (!btn || !cgroup.contains(btn) || !aw.current)
          return;
        aw.current.chargeChoice = btn.getAttribute("data-aw-charge") || "none";
        syncWorkbenchChips();
      });
    }
    var saveBtn = $("awSaveBtn");
    if (saveBtn)
      saveBtn.addEventListener("click", saveWorkbench);
    var sheet = $("appWorkbenchSheet");
    if (sheet) {
      sheet.addEventListener("click", function(e) {
        if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close"))
          closeWorkbenchSheet();
      });
    }
  }

  // webroot-src/js/bundle-preview.js
  var previewLoaded = false;
  var previewBusy = false;
  function el3(tag, cls, text) {
    var node = document.createElement(tag);
    if (cls)
      node.className = cls;
    if (text !== undefined && text !== null)
      node.textContent = text;
    return node;
  }
  function fieldValue(id) {
    var node = $(id);
    return node ? String(node.value || "") : "";
  }
  function currentRepro() {
    var note = buildReproNote({
      symptom: fieldValue("bundleReproSymptom"),
      charger: fieldValue("bundleReproCharger"),
      dtbo: fieldValue("bundleReproDtbo")
    });
    var r = truncateReproNote(note, BUNDLE_REPRO_MAX_CHARS, BUNDLE_REPRO_MAX_BYTES);
    return { text: r.text, truncated: r.truncated, chars: r.chars, bytes: r.bytes };
  }
  function getBundleExportArgs() {
    var args = [];
    var csv = $("bundleCsvToggle");
    if (csv && !csv.checked)
      args.push("--no-csv");
    var repro = currentRepro();
    if (repro.text)
      args.push("--repro-b64", encodeUtf8Base64(repro.text));
    return args;
  }
  function isBundleReproTruncated() {
    return currentRepro().truncated;
  }
  function updateReproCounter() {
    var counter = $("bundleReproCount");
    if (!counter)
      return;
    var repro = currentRepro();
    var text = "复现说明 " + repro.chars + " / " + BUNDLE_REPRO_MAX_CHARS + " 字符 · " + repro.bytes + " / " + BUNDLE_REPRO_MAX_BYTES + " 字节";
    if (repro.truncated)
      text += "（超出上限，导出时将自动截断）";
    counter.textContent = text;
    counter.classList.toggle("is-over", !!repro.truncated);
  }
  function renderPreview(data) {
    var summary = $("bundlePreviewSummary");
    if (summary) {
      summary.textContent = "拟打包 " + data.files + " 个文件 · 预估 " + formatStorageBytes(data.estBytes) + " · 充电记录 CSV " + data.csvCount + " 份";
    }
    var redact = $("bundlePreviewRedact");
    if (redact) {
      redact.textContent = "";
      for (var r = 0;r < data.redactRules.length; r++) {
        redact.appendChild(el3("span", "chip bp-chip", "脱敏 · " + data.redactRules[r]));
      }
      if (!data.redactRules.length)
        redact.appendChild(el3("span", "chip bp-chip", "脱敏规则未报告"));
    }
    var host = $("bundlePreviewList");
    if (!host)
      return;
    host.textContent = "";
    if (!data.items.length) {
      host.appendChild(el3("div", "empty-tip", "清单为空：当前没有可打包的文件"));
      return;
    }
    for (var i = 0;i < data.items.length; i++) {
      var it = data.items[i];
      var row = el3("div", "bp-row");
      row.appendChild(el3("span", "bp-path", it.path));
      row.appendChild(el3("span", "bp-cat", it.category || "—"));
      row.appendChild(el3("span", "bp-size", formatStorageBytes(it.bytes)));
      host.appendChild(row);
    }
  }
  function renderPreviewUnsupported() {
    var summary = $("bundlePreviewSummary");
    if (summary)
      summary.textContent = "当前后端尚未提供诊断包预览（需升级带 diag_bundle_preview 的主控）；导出按钮仍可使用。";
    var redact = $("bundlePreviewRedact");
    if (redact)
      redact.textContent = "";
    var host = $("bundlePreviewList");
    if (host) {
      host.textContent = "";
      host.appendChild(el3("div", "empty-tip", "无法读取导出清单预览"));
    }
  }
  async function refreshBundlePreview() {
    if (previewBusy)
      return false;
    previewBusy = true;
    var btn = $("bundlePreviewBtn");
    if (btn) {
      btn.disabled = true;
      btn.textContent = "正在预览…";
    }
    try {
      var csv = $("bundleCsvToggle");
      var argv = ["diag_bundle_preview"];
      if (csv && !csv.checked)
        argv.push("--no-csv");
      var res = await execAsync(shArgs(argv), 20000);
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        renderPreviewUnsupported();
        return false;
      }
      previewLoaded = true;
      renderPreview(parseBundlePreviewKv(kv));
      return true;
    } catch (e) {
      renderPreviewUnsupported();
      return false;
    } finally {
      previewBusy = false;
      if (btn) {
        btn.disabled = false;
        btn.textContent = "预览导出清单";
      }
    }
  }
  function bindBundlePreview() {
    var slot = document.querySelector('[data-slot="bundle-preview"]');
    if (!slot)
      return;
    slot.removeAttribute("hidden");
    var btn = $("bundlePreviewBtn");
    if (btn)
      btn.addEventListener("click", function() {
        refreshBundlePreview();
      });
    var csv = $("bundleCsvToggle");
    if (csv) {
      csv.addEventListener("change", function() {
        updateReproCounter();
        if (previewLoaded)
          refreshBundlePreview();
      });
    }
    var ids = ["bundleReproSymptom", "bundleReproCharger", "bundleReproDtbo"];
    for (var i = 0;i < ids.length; i++) {
      var node = $(ids[i]);
      if (node)
        node.addEventListener("input", updateReproCounter);
    }
    updateReproCounter();
  }

  // webroot-src/js/timeline.js
  var SVG_NS3 = "http://www.w3.org/2000/svg";
  var timelineItems = [];
  var timelineExpanded = false;
  var lastTimelineSig = "";
  var timelineAttempted = false;
  var timelineInflight = false;
  var timelineRenderedKey = "";
  function svgChevron() {
    var svg = document.createElementNS(SVG_NS3, "svg");
    svg.setAttribute("class", "mx-chevron");
    svg.setAttribute("width", "10");
    svg.setAttribute("height", "16");
    svg.setAttribute("viewBox", "0 0 10 16");
    svg.setAttribute("fill", "currentColor");
    svg.setAttribute("aria-hidden", "true");
    var path = document.createElementNS(SVG_NS3, "path");
    path.setAttribute("fill-rule", "evenodd");
    path.setAttribute("clip-rule", "evenodd");
    path.setAttribute("d", "M1.65 1.469C1.929 1.19 2.381 1.19 2.66 1.469L8.721 7.53C9 7.809 9 8.261 8.721 8.54L2.66 14.601C2.381 14.88 1.929 14.88 1.65 14.601C1.371 14.322 1.371 13.87 1.65 13.591L7.205 8.035L1.65 2.479C1.371 2.2 1.371 1.748 1.65 1.469Z");
    svg.appendChild(path);
    return svg;
  }
  function pad23(n) {
    return n < 10 ? "0" + n : String(n);
  }
  function fmtHm(tsSec) {
    var t = Number(tsSec);
    if (!isFinite(t) || t <= 0)
      return "—";
    var d = new Date(t * 1000);
    if (isNaN(d.getTime()))
      return "—";
    return pad23(d.getHours()) + ":" + pad23(d.getMinutes());
  }
  function timelineLatestSummary(it) {
    if (!it)
      return "";
    var ev = TIMELINE_EVENT_MAP[it.event];
    var bits = [fmtHm(it.ts), ev ? ev.text : it.event];
    var reason = timelineReasonText(it.reason);
    if (reason)
      bits.push(reason);
    bits.push(formatTimelineMetrics(it));
    return bits.join(" · ");
  }
  function buildItemNode(it) {
    var li = document.createElement("li");
    li.className = "rt-item" + (it.event === "boot" || it.event === "disconnect" ? " rt-item--sep" : "");
    var head = document.createElement("div");
    head.className = "rt-item-head";
    var timeEl = document.createElement("time");
    timeEl.className = "rt-time";
    timeEl.textContent = fmtHm(it.ts);
    head.appendChild(timeEl);
    var ev = TIMELINE_EVENT_MAP[it.event] || { text: it.event, cls: "info" };
    var badge = document.createElement("span");
    badge.className = "rt-badge rt-badge--" + ev.cls;
    badge.textContent = ev.text;
    head.appendChild(badge);
    var phaseTxt = timelinePhaseText(it.phase);
    if (phaseTxt) {
      var ph = document.createElement("span");
      ph.className = "rt-phase";
      ph.textContent = phaseTxt;
      head.appendChild(ph);
    }
    li.appendChild(head);
    var detailBits = [];
    var reasonTxt = timelineReasonText(it.reason);
    if (reasonTxt)
      detailBits.push("限流原因：" + reasonTxt);
    var protoTxt = timelineProtoText(it.proto);
    if (protoTxt)
      detailBits.push("协议：" + protoTxt);
    if (detailBits.length) {
      var meta = document.createElement("span");
      meta.className = "rt-meta";
      meta.textContent = detailBits.join(" · ");
      li.appendChild(meta);
    }
    var metrics = document.createElement("span");
    metrics.className = "rt-metrics";
    metrics.textContent = formatTimelineMetrics(it);
    li.appendChild(metrics);
    return li;
  }
  function buildTimelineCard(items) {
    var card = document.createElement("section");
    card.className = "rt-card";
    card.setAttribute("aria-label", "功率变化轨迹");
    var toggle = document.createElement("button");
    toggle.type = "button";
    toggle.className = "rt-toggle";
    toggle.setAttribute("aria-expanded", timelineExpanded ? "true" : "false");
    toggle.setAttribute("aria-controls", "rtList");
    var title = document.createElement("span");
    title.className = "rt-toggle-title";
    title.textContent = "查看功率变化轨迹 (" + items.length + ")";
    toggle.appendChild(title);
    var latest = document.createElement("span");
    latest.className = "rt-toggle-latest";
    latest.textContent = timelineLatestSummary(items[0]);
    toggle.appendChild(latest);
    toggle.appendChild(svgChevron());
    toggle.addEventListener("click", function() {
      timelineExpanded = !timelineExpanded;
      renderReasonTimeline();
      if (timelineExpanded)
        refreshReasonTimeline(true);
    });
    card.appendChild(toggle);
    var list = document.createElement("ol");
    list.className = "rt-list";
    list.setAttribute("id", "rtList");
    if (!timelineExpanded)
      list.setAttribute("hidden", "");
    var limit = Math.min(items.length, TIMELINE_MAX_VISIBLE);
    for (var i = 0;i < limit; i++)
      list.appendChild(buildItemNode(items[i]));
    if (items.length > TIMELINE_MAX_VISIBLE) {
      var more = document.createElement("li");
      more.className = "rt-more";
      more.textContent = "仅展示最近 " + TIMELINE_MAX_VISIBLE + " 条（共 " + items.length + " 条）";
      list.appendChild(more);
    }
    card.appendChild(list);
    return card;
  }
  function renderReasonTimeline() {
    var slot = document.querySelector('[data-slot="reason-timeline"]');
    if (!slot)
      return;
    if (!timelineItems.length) {
      timelineRenderedKey = "";
      slot.textContent = "";
      slot.hidden = true;
      return;
    }
    slot.removeAttribute("hidden");
    var key = timelineItems.map(function(it) {
      return it.ts + ":" + it.event + ":" + it.reason;
    }).join(",") + "|" + (timelineExpanded ? "1" : "0");
    if (key === timelineRenderedKey && slot.firstChild)
      return;
    timelineRenderedKey = key;
    slot.textContent = "";
    slot.appendChild(buildTimelineCard(timelineItems));
  }
  async function refreshReasonTimeline(force) {
    if (timelineInflight)
      return false;
    var slot = document.querySelector('[data-slot="reason-timeline"]');
    if (!slot)
      return false;
    timelineInflight = true;
    try {
      var res = await execAsync(shArgs(["reason_timeline", "16"]), 12000);
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        timelineItems = [];
        renderReasonTimeline();
        return false;
      }
      timelineItems = parseReasonTimelineKv(kv);
      renderReasonTimeline();
      return true;
    } catch (e) {
      timelineItems = [];
      renderReasonTimeline();
      return false;
    } finally {
      timelineInflight = false;
    }
  }
  function maybeRefreshReasonTimeline(d) {
    if (!d || state.statusFailed)
      return;
    if (state.tab !== "overview")
      return;
    var sig = timelineSignature(d);
    if (sig === lastTimelineSig && timelineAttempted)
      return;
    lastTimelineSig = sig;
    timelineAttempted = true;
    refreshReasonTimeline(false);
  }

  // webroot-src/js/temp-session.js
  var lastCardKey = "";
  async function clearTempSession() {
    if (state.busy)
      return;
    setBusy(true);
    try {
      var res = await execAsync(sh("temp_session_clear"), 15000);
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        toast(formatCmdError(res, kv, "恢复默认策略失败"));
        return;
      }
      var cleared = parseTempSessionItems(kv.CLEARED_ITEMS);
      var remain = parseTempSessionItems(kv.REMAINING_ITEMS);
      var msg = cleared.length ? "已清除临时项：" + cleared.map(tempSessionItemLabel).join("、") : "本次没有可清除的临时项";
      if (remain.length)
        msg += "；保留持久规则（不改动）：" + remain.map(tempSessionItemLabel).join("、");
      toast(msg);
      if (typeof hooks.loadStatus === "function") {
        try {
          await hooks.loadStatus(true);
        } catch (e) {}
      }
    } finally {
      setBusy(false);
    }
  }
  function buildCard(d, items) {
    var card = document.createElement("section");
    card.className = "miuix-card ts-card";
    var head = document.createElement("div");
    head.className = "card-head";
    var headText = document.createElement("div");
    var h2 = document.createElement("h2");
    h2.textContent = "本次充电临时策略";
    headText.appendChild(h2);
    var p = document.createElement("p");
    p.textContent = "仅本次插电会话生效，拔线或手动恢复后自动回到默认策略";
    headText.appendChild(p);
    head.appendChild(headText);
    var badge = document.createElement("span");
    badge.className = "badge";
    badge.textContent = "仅本次生效";
    head.appendChild(badge);
    card.appendChild(head);
    var sid = String(d.CHARGE_SESSION_ID || "").trim();
    var meta = document.createElement("p");
    meta.className = "touch-tip ts-session-id";
    meta.textContent = "会话 ID：" + (sid || "—");
    card.appendChild(meta);
    var pills = document.createElement("div");
    pills.className = "ts-pills";
    pills.setAttribute("role", "list");
    for (var i = 0;i < items.length; i++) {
      var pill = document.createElement("span");
      pill.className = "ts-pill";
      pill.setAttribute("role", "listitem");
      pill.textContent = tempSessionItemLabel(items[i]);
      pills.appendChild(pill);
    }
    card.appendChild(pills);
    var actions = document.createElement("div");
    actions.className = "card-actions";
    var btn = document.createElement("button");
    btn.type = "button";
    btn.id = "tempSessionClearBtn";
    btn.className = "miuix-btn neutral small";
    btn.textContent = "一键恢复默认策略";
    btn.setAttribute("aria-label", "一键清除本次充电临时策略并恢复默认");
    btn.addEventListener("click", function() {
      clearTempSession();
    });
    actions.appendChild(btn);
    card.appendChild(actions);
    return card;
  }
  function renderTempSessionCard(d) {
    var slot = document.querySelector('[data-slot="temp-session-card"]');
    if (!slot)
      return;
    var active = !!(d && d.TEMP_SESSION_ACTIVE === "1");
    if (!active) {
      lastCardKey = "";
      slot.textContent = "";
      slot.hidden = true;
      return;
    }
    var items = parseTempSessionItems(d.TEMP_SESSION_ITEMS);
    var key = String(d.CHARGE_SESSION_ID || "") + "|" + items.join(",");
    slot.removeAttribute("hidden");
    if (key === lastCardKey && slot.firstChild)
      return;
    lastCardKey = key;
    slot.textContent = "";
    slot.appendChild(buildCard(d, items));
  }

  // webroot-src/js/overview.js
  var polling = false;
  var statusGen = 0;
  var lastNoticeKey = null;
  function touchXmlText(d) {
    var modelKnown = !!(d && (d.DEVICE_MODEL || d.DEVICE_TIER));
    var xmlCapable = modelKnown && isPkr110Device(d);
    return xmlCapable ? "触控 XML 在开机时按开关状态挂载。" : "当前机型不挂载 24811 静态触控 XML（仅 PKR110 适配）。";
  }
  function syncStatusErrorNotice(msg) {
    var host = $("notices");
    if (!host)
      return;
    var old = host.querySelector('[data-load-err-for="status"]');
    if (old && old.parentNode)
      old.parentNode.removeChild(old);
    if (!msg)
      return;
    var n = createInlineNotice("danger", "状态读取失败：" + msg + "（旧数值已隐藏）", {
      label: "重试",
      onClick: function() {
        loadStatus(true);
      }
    });
    n.setAttribute("data-load-err-for", "status");
    host.appendChild(n);
  }
  function markSubpageSummariesFailed() {
    var els = document.querySelectorAll('[id^="dir"][id$="Val"]');
    for (var i = 0;i < els.length; i++) {
      els[i].textContent = "读取失败";
      els[i].classList.remove("is-ok", "is-warn", "is-muted");
      els[i].classList.add("is-warn");
      var sub = $(els[i].id + "Sub");
      if (sub) {
        sub.textContent = "";
        sub.hidden = true;
      }
    }
  }
  function updateProtoRowNodeState(pillId, enabled, disActive, disVal, isHt) {
    var el = $(pillId);
    if (!el)
      return;
    var forcedOff = disActive === "1" && disVal === "1";
    el.className = "node-pill";
    if (forcedOff) {
      el.classList.add("warn");
      el.textContent = enabled ? "节点仍禁用(待同步)" : "节点已禁用";
    } else if (!enabled && isHt) {
      el.classList.add("warn");
      el.textContent = "高温放行(延迟生效)";
    } else if (!enabled) {
      el.classList.add("offline");
      el.textContent = "节点未禁用(待同步)";
    } else {
      el.classList.add("ok");
      el.textContent = "节点已放行";
    }
  }
  function updateHookNodePill(pillId, cfgOn, kernelOn, hookLoaded, isHt, koDegraded) {
    var el = $(pillId);
    if (!el)
      return;
    el.className = "node-pill";
    if (!hookLoaded) {
      el.classList.add("offline");
      el.textContent = "模块未加载";
    } else if (koDegraded) {
      el.classList.add("offline");
      el.textContent = "钩子已降级";
    } else if (kernelOn) {
      if (cfgOn) {
        el.classList.add("ok");
        el.textContent = "内核生效中";
      } else {
        el.classList.add("warn");
        el.textContent = "待释放关闭";
      }
    } else if (cfgOn && isHt) {
      el.classList.add("warn");
      el.textContent = "高温已暂关";
    } else if (cfgOn) {
      el.classList.add("offline");
      el.textContent = "待接管启用";
    } else {
      el.classList.add("offline");
      el.textContent = "未启用";
    }
  }
  function addNotice(kind, text, onClick) {
    var host = $("notices");
    if (!host)
      return;
    var box = document.createElement("div");
    box.className = "notice " + kind;
    var ico = document.createElement("div");
    ico.className = "notice-ico";
    var sp = document.createElement("span");
    sp.textContent = kind === "ok" ? "✓" : kind === "danger" ? "!" : "i";
    ico.appendChild(sp);
    var msg = document.createElement("div");
    msg.textContent = text;
    box.appendChild(ico);
    box.appendChild(msg);
    if (typeof onClick === "function") {
      box.classList.add("is-clickable");
      box.setAttribute("role", "button");
      box.tabIndex = 0;
      box.addEventListener("click", onClick);
      box.addEventListener("keydown", function(ev) {
        if (ev.key === "Enter" || ev.key === " ") {
          ev.preventDefault();
          onClick();
        }
      });
    }
    host.appendChild(box);
  }
  function parseFullStat(d) {
    var p = String(d && d.FULL_STAT || "").trim().split(/\s+/);
    return {
      seen: p.length >= 1 ? num(p[0], 0) : 0,
      blocked: p.length >= 2 ? num(p[1], 0) : 0,
      kprobeOk: p.length >= 3 ? p[2] !== "0" : true
    };
  }
  function fullBlocked(d) {
    return String(parseFullStat(d).blocked);
  }
  function parseWarmStat(d) {
    var p = String(d && d.WARM_STAT || "").trim().split(/\s+/);
    if (p.length < 11) {
      return { valid: false, uOk: false, uCap: false, uAct: false, uOrig: 0, pOk: false, pCap: false, pAct: false, pOrig: 0, calls: 0, patched: 0, skipped: 0 };
    }
    return {
      valid: true,
      uOk: p[0] === "1",
      uCap: p[1] === "1",
      uAct: p[2] === "1",
      uOrig: num(p[3], 0),
      pOk: p[4] === "1",
      pCap: p[5] === "1",
      pAct: p[6] === "1",
      pOrig: num(p[7], 0),
      calls: num(p[8], 0),
      patched: num(p[9], 0),
      skipped: num(p[10], 0)
    };
  }
  function updateWarmNodePill(pillId, d, isHt) {
    var el = $(pillId);
    if (!el)
      return;
    el.className = "node-pill";
    if (!d || d.HOOK_LOADED !== "1") {
      el.classList.add("offline");
      el.textContent = "模块未加载";
      return;
    }
    if (d.KO_FALLBACK === "1") {
      el.classList.add("offline");
      el.textContent = "钩子已降级";
      return;
    }
    var ws = parseWarmStat(d);
    if (ws.valid && !ws.uOk && !ws.pOk) {
      el.classList.add("warn");
      el.textContent = "探针未注册";
    } else if (d.WARM_HOOK === "1") {
      el.classList.add("ok");
      el.textContent = ws.uAct || ws.pAct ? "已升至 49.5°C" : "已开启待捕获";
    } else if (isHt) {
      el.classList.add("warn");
      el.textContent = "高温已恢复";
    } else {
      el.classList.add("offline");
      el.textContent = "待插电自动启用";
    }
  }
  function renderKvTwoLine(el, mainText, subText) {
    if (!el)
      return;
    el.textContent = "";
    el.appendChild(document.createTextNode(mainText || "—"));
    if (subText) {
      var sub = document.createElement("small");
      sub.className = "kv-sub";
      sub.textContent = subText;
      el.appendChild(sub);
    }
  }
  function hookFailReasonText(reason) {
    var k = String(reason || "none");
    if (k === "none")
      return "";
    return HOOK_FAIL_TEXT[k] || HOOK_FAIL_TEXT.unknown;
  }
  function kmiStatusReasonText(status) {
    var k = String(status || "");
    if (k === "uname_spoof_suspect")
      return HOOK_FAIL_TEXT.susfs_uname_spoof;
    if (k === "nonstandard_kmi")
      return HOOK_FAIL_TEXT.nonstandard_kmi;
    if (k === "unknown")
      return "无法识别内核 KMI：uname -r 与 /proc/version 均无法解析出标准 GKI KMI。当前模块内置多 KMI 内核模块（GKI 6.6 / 6.12，实验性 6.1 / 6.18），请确认运行官方 GKI 内核；模块已 fail-closed 降级用户态控流，不会盲插 KO。";
    return "";
  }
  function isTfgDeratingActive(tfgInfo) {
    if (!tfgInfo || !tfgInfo.sampled || !tfgInfo.fresh)
      return false;
    if (tfgInfo.deratingKnown)
      return tfgInfo.derating;
    return tfgInfo.temp >= 720;
  }
  function renderDiagHookStates(d, hookLoaded) {
    var kmi = String(d.KMI_STATUS || "unknown");
    var kmiLabel = KMI_STATUS_TEXT[kmi] || KMI_STATUS_TEXT.unknown;
    renderKvTwoLine($("kmiState"), kmiLabel, "KMI_KEY " + (d.KMI_KEY || "—") + " · HOOK_LOADED " + (hookLoaded ? "1" : "0") + " · KO_FALLBACK " + (d.KO_FALLBACK || "0"));
    var reason = String(d.HOOK_FAIL_REASON || "none");
    var reasonShort = reason === "none" ? "未发现钩子失败" : HOOK_FAIL_SHORT[reason] || HOOK_FAIL_SHORT.unknown;
    var reasonLong = reason === "none" ? "HOOK_FAIL_REASON=none" : (HOOK_FAIL_TEXT[reason] || HOOK_FAIL_TEXT.unknown) + " (" + reason + ")";
    renderKvTwoLine($("hookFailState"), reasonShort, reasonLong);
    var rawAbi = String(d.KO_ABI || d.CVCHG_KO_ABI || "").trim();
    var validAbi = /^\d+$/.test(rawAbi) && Number(rawAbi) > 0;
    var targetAbi = String(d.KO_TARGET_ABI || "10").trim() || "10";
    renderKvTwoLine($("hookAbiState"), hookLoaded ? validAbi ? "ko_abi=" + rawAbi : "ko_abi=未知" : "未加载", hookLoaded ? validAbi ? "KMI " + (d.KMI_KEY || "—") : "实读无效 · 目标 ABI " + targetAbi + " · KMI " + (d.KMI_KEY || "—") : "目标 ABI " + targetAbi + " · 等待加载");
    var tfgInfo = parseTfgState(d);
    var tfgMain = !tfgInfo.sampled ? "未采样" : (tfgInfo.temp / 10).toFixed(1) + "°C" + (!tfgInfo.fresh ? "（样本陈旧 >15s）" : "");
    var tfgSub = !tfgInfo.sampled ? tfgInfo.raw ? "探针未就绪 · 无有效采样" : "探针未就绪 · TFG_STAT 为空" : "探针就绪 · 采样 #" + (tfgInfo.seq > 0 ? tfgInfo.seq : "—");
    renderKvTwoLine($("tfgState"), tfgMain, tfgSub);
    if ($("tfgState"))
      $("tfgState").title = tfgInfo.raw || "TFG_STAT 为空";
    var svs = parseSvoocStat(d);
    var svMain = svs.valid ? "SVOOC 加速 · curr " + (svs.currOk ? "✓" : "✗") + " / full " + (svs.fullOk ? "✓" : "✗") + " / warm " + (svs.warmOk ? "✓" : "✗") : "SVOOC 状态不可用";
    var svSub = "IBUS " + num(d.SVOOC_IBUS_MA, 0) + "mA · INIT " + num(d.SVOOC_INIT_CAP_MA, 0) + "mA · txbuff " + (svs.txbuffKnown ? svs.txbuffOk ? "✓" : "✗" : "—") + " · " + (svs.warmAct ? "活跃" : "待机") + (svs.currPatched ? " · 电流已改写" : "");
    renderKvTwoLine($("svoocState"), svMain, svSub);
    if ($("svoocState"))
      $("svoocState").title = svs.raw || "svooc_stat 为空";
    var siState = String(d.SHELL_INJECT_STATE || "");
    var siText = SHELL_INJECT_STATE_TEXT[siState] || (siState || "—");
    renderKvTwoLine($("diagShellInjectState"), siText, "ACTIVE " + (d.SHELL_INJECT_ACTIVE || "0") + " · NODE " + (d.SHELL_INJECT_NODE_OK || "0") + " · GATE " + (num(d.SHELL_INJECT_GATE_TEMP, 0) / 10).toFixed(1) + "°C");
    var bbOn = d.CFG_BYPASS_FORCE_BUCK === "1";
    var bbActive = d.BYPASS_FORCE_BUCK === "1";
    var bbNode = d.PLC_FORCE_BUCK_NODE_OK === "1";
    renderKvTwoLine($("diagBypassBuckState"), bbOn ? bbActive ? "已开启 · 生效中" : "已开启 · 待触发" : "已关闭", "NODE " + (bbNode ? "可用" : "不可用") + " · ACTIVE " + (bbActive ? "1" : "0"));
    var koErr = String(d.KO_LAST_ERR || "").trim();
    renderKvTwoLine($("koLastErrState"), koErr || "无", koErr ? "最近一次 KO 加载/解析错误" : "KO_LAST_ERR 为空");
    var canaryTripped = d.SVOOC_CANARY === "1";
    renderKvTwoLine($("svoocCanaryState"), canaryTripped ? "已熔断" : "正常", canaryTripped ? "SVOOC 内核金丝雀已熔断，已自动回退保护" : "SVOOC_CANARY=0");
    if ($("svoocCanaryAlert"))
      $("svoocCanaryAlert").hidden = !canaryTripped;
    renderKvTwoLine($("ppsUnlockStatState"), ppsUnlockStatText(d.PPS_UNLOCK_STAT), "");
  }
  function renderModuleStatus(d) {
    renderFeatureOverview(d);
  }
  function setOvTile(id, tone, mainText, subText) {
    var el = $(id);
    if (!el)
      return;
    el.className = "ov-tile" + (tone ? " " + tone : "");
    var m = $(id + "Main"), s = $(id + "Sub");
    if (m)
      m.textContent = mainText || "—";
    if (s)
      s.textContent = subText || "";
  }
  function renderFeatureOverview(d) {
    var svcPill = $("ovSvcPill");
    if (svcPill) {
      var svcUp = num(d.SVC_PID, 0) > 0;
      var zwUp = num(d.ZW_PID, 0) > 0;
      svcPill.className = "badge is-tappable " + (svcUp ? "ok" : "warn");
      var chargeOnNow = d.CFG_CHARGE_ENABLE !== "0";
      svcPill.textContent = svcUp ? zwUp && chargeOnNow ? "守护活跃 · 控充中 ›" : "守护运行中 ›" : "服务未运行 ›";
    }
    var isPkr110 = isPkr110Device(d);
    var lzTitleEl = $("ovLz4kdsTitle");
    if (lzTitleEl)
      lzTitleEl.textContent = isPkr110 ? "LZ4KDS 内存压缩" : "ZRAM 内存压缩";
    var bState = zramLz4kdsState(d);
    var ratioTxt = formatZramRatio(d.ZRAM_MM_ORIG_BYTES, d.ZRAM_MM_COMPR_BYTES);
    var savedTxt = formatMiB(d.ZRAM_SDDC_SAVED_BYTES);
    var isSddcDefer = d.ZRAM_LZ4KDS_CONFLICT_KIND === "sddc" || d.ZRAM_LZ4KDS_DEFER_SOURCE === "sddc";
    if (d.ZRAM_LZ4KDS_CONFLICT === "1") {
      setOvTile("ovLz4kds", "warn", isSddcDefer ? "SDDC 已激活 · 已让渡" : "外挂接管 · 已让渡", (isSddcDefer ? "当前 ZRAM 已激活 SDDC" : d.ZRAM_LZ4KDS_EXT_ID || "独立模块") + (ratioTxt !== "—" ? " · " + ratioTxt : ""));
    } else if (isPkr110 && bState.key === "active") {
      var sub1 = (savedTxt !== "—" ? "省 " + savedTxt : fmtZramSize(d.ZRAM_SIZE_ACTIVE_MB || d.CFG_ZRAM_SIZE_MB)) + (ratioTxt !== "—" ? " (" + ratioTxt + ")" : "");
      setOvTile("ovLz4kds", "ok", "内置生效 · " + (d.ZRAM_ALGO_ACTIVE || "lz4kds"), sub1);
    } else if (isPkr110 && bState.key === "pending") {
      setOvTile("ovLz4kds", "warn", "已写入 · 待重启", "重启后生效内置 LZ4KDS");
    } else if (d.CFG_ZRAM_ENABLE === "1") {
      var algo = String(d.ZRAM_ALGO_ACTIVE || d.CFG_ZRAM_ALGO || "zstd");
      setOvTile("ovLz4kds", "ok", (isPkr110 ? "原厂 " : "") + algo + (ratioTxt !== "—" ? " (" + ratioTxt + ")" : ""), fmtZramSize(d.ZRAM_SIZE_ACTIVE_MB || d.CFG_ZRAM_SIZE_MB));
    } else {
      var defaultAlgo = String(d.ZRAM_ALGO_ACTIVE || "").trim();
      var defaultMb = fmtZramSize(d.ZRAM_SIZE_ACTIVE_MB);
      var universalSub = !isPkr110 && defaultAlgo && defaultMb !== "—" ? "系统默认 " + defaultMb + " · " + defaultAlgo + (ratioTxt !== "—" ? " (" + ratioTxt + ")" : "") : ratioTxt !== "—" ? "系统默认 · " + ratioTxt : isPkr110 ? "点击配置 ZRAM / LZ4KDS" : "点击配置 ZRAM 容量与算法";
      setOvTile("ovLz4kds", "offline", "未启用", universalSub);
    }
    var offTiles = chargeOffTileStates(d);
    if (offTiles) {
      for (var oti = 0;oti < offTiles.length; oti++) {
        var ot = offTiles[oti];
        setOvTile(ot.id, ot.tone, ot.mainText, ot.subText);
      }
    } else {
      var p55 = pps55wViewState(d);
      setOvTile("ovPps55w", p55.tone, p55.label, p55.sub);
      var limOn = d.CFG_CHARGE_LIMIT_ENABLE === "1";
      var nightOn = d.CFG_NIGHT_MODE_ENABLE === "1";
      if (d.TEMP_FULL_ONCE_ACTIVE === "1") {
        setOvTile("ovLimitNight", "ok", "临时充满 100%", "本次忽略停充 · 拔线还原");
      } else if (limOn || nightOn) {
        var parts = [];
        var nightEndHm = String(d.CFG_NIGHT_END_HM || "07:00").trim() || "07:00";
        var holdRaw = Number(d.CFG_NIGHT_HOLD_SOC);
        var holdSoc = nightOn && isFinite(holdRaw) && holdRaw >= 70 && holdRaw <= 95 ? Math.round(holdRaw) : 0;
        var holdActive = d.NIGHT_HOLD_ACTIVE === "1" || (d.CTL_PHASE === "charge_limit" || d.CHARGE_LIMIT_ACT_MODE === "suspend_mmi" || d.CHARGE_LIMIT_ACT_MODE === "plc_passthrough") && String(d.EFF_CHARGE_LIMIT_SOURCE || "") === "night_hold";
        if (limOn)
          parts.push("停充 " + Math.round(num(d.CFG_CHARGE_LIMIT_SOC, 85)) + "%");
        if (nightOn)
          parts.push("夜间 " + String(d.CFG_NIGHT_START_HM || "23:00"));
        if (holdSoc > 0)
          parts.push("夜间停充 " + holdSoc + "%（" + nightEndHm + " 放开）");
        var actSub = holdActive && holdSoc > 0 ? "夜间暂缓停充生效中 · " + nightEndHm + " 放开充满" : d.CHARGE_LIMIT_ACT_MODE === "suspend_mmi" ? "停充生效中" : d.CHARGE_LIMIT_ACT_MODE === "plc_passthrough" ? "PLC 旁路让渡中" : d.NIGHT_MODE_ACTIVE === "1" ? "夜间慢充生效中" + (holdSoc > 0 ? " · " + nightEndHm + " 放开充满" : "") : "已就绪 · 按条件触发";
        setOvTile("ovLimitNight", "ok", parts.join(" · "), actSub);
      } else {
        setOvTile("ovLimitNight", "offline", "未开启", "按需配置停充与夜间慢充");
      }
      var preset = String(d.PROTO_PRESET_ACTIVE || "auto");
      var appOn = d.CFG_APP_CHARGE_ENABLE === "1";
      var appCnt = Math.round(num(d.APP_CHARGE_RULE_COUNT, 0));
      if (preset !== "auto") {
        setOvTile("ovAppProto", "warn", "仅本次 · " + protoPresetLabel(preset), appOn ? "前台联动 " + appCnt + " 条规则" : "拔线 4s 自动还原");
      } else if (appOn) {
        setOvTile("ovAppProto", "ok", d.APP_CHARGE_ACTIVE === "1" ? "命中 · " + appChargeProfileLabel(d.APP_CHARGE_PROFILE) : "前台联动 · " + appCnt + " 条", "协议协商：自动");
      } else {
        setOvTile("ovAppProto", "offline", "自动协商", "前台联动未开启");
      }
      var thVal = (num(d.CFG_THERMAL_TARGET, 500) / 10).toFixed(1) + "°C";
      var brOn = d.CFG_BRIGHT_SCREEN_CAP_ENABLE === "1";
      var brMa = Math.round(num(d.CFG_BRIGHT_SCREEN_CAP_MAX, 8000));
      var brLabel = brOn ? "亮屏 " + (brMa % 1000 === 0 ? brMa / 1000 + "A" : brMa + "mA") : "亮屏原厂";
      setOvTile("ovThermalBright", "ok", thVal + " · " + brLabel, "息屏上限 " + Math.round(num(d.CFG_SCREEN_OFF_CAP_MAX, 13700)) + " mA");
    }
    var tOn = d.CFG_TOUCH_ENABLE !== "0";
    var tTxt = tOn ? Math.round(num(d.CFG_TOUCH_RATE, 360)) + "Hz" : "触控关";
    var vCfg = Math.round(num(d.CFG_MEDIA_VOLUME_STEPS, 30));
    var vTxt = vCfg === 0 ? "音量原厂" : "音量 " + vCfg + "阶";
    var jOn = d.CFG_SHUTDOWN_ENABLE !== "0";
    var jTxt = jOn ? "解容 " + Math.round(num(d.CFG_GAUGE_SHUTDOWN_VOLTAGE, 2800)) + "mV" : "解容关";
    var pOn = d.CFG_LOW_BATT_HOLD_ENABLE === "1";
    var pTxt = pOn ? "防省电开" : "防省电关";
    var anySysOn = tOn || vCfg > 0 || jOn || pOn;
    setOvTile("ovSysQuick", anySysOn ? "ok" : "offline", tTxt + " · " + vTxt, jTxt + " · " + pTxt);
  }
  function ladderStateText(d, compact) {
    if (!d || d.HOOK_LOADED !== "1")
      return compact ? "未加载" : "模块未加载";
    var p = (d.PUC_STAT || "").split(/\s+/);
    if (p.length >= 8) {
      if (p[3] === "1")
        return compact ? "已停写 (需重置)" : "已停写（校验失败，需重置）";
      if (p[2] === "0")
        return compact ? "未注册" : "未注册（锚点解析失败）";
    }
    if (d.LADDER_HOOK === "1")
      return compact ? "生效中" : "内核生效中";
    if (d.CFG_LADDER_HOOK_ENABLE !== "0")
      return compact ? "待接管启用" : "已配置（待接管启用）";
    return "未启用";
  }
  function renderNotices(d) {
    var hasK = hasKsu();
    var isHt = d.CTL_PHASE === "high_temp" || d.HT_HOLD === "1";
    var isBypass = d.CTL_PHASE === "bypass" || d.PLC_BYPASS === "1";
    var key = [
      hasK ? 1 : 0,
      d.MOD_DISABLED || "",
      d.HOOK_LOADED || "",
      d.KO_FALLBACK || "",
      d.LADDER_HOOK || "",
      d.FULL_HOOK || "",
      d.WARM_HOOK || "",
      d.CFG_FULL_HOOK_ENABLE || "",
      d.CFG_LADDER_HOOK_ENABLE || "",
      d.CTL_PHASE || "",
      d.HT_HOLD || "",
      d.PLC_BYPASS || "",
      d.ZW_PID || "",
      d.CFG_UFCS_ENABLE || "",
      d.CFG_VOOC_ENABLE || "",
      d.CFG_PPS_ENABLE || "",
      d.PROTO_PRESET_ACTIVE || "",
      d.WIRED_ONLINE || "",
      d.CHARGE_TYPE || "",
      d.CFG_THERMAL_TARGET || "",
      d.CFG_ENGAGE_MAX_TEMP || "",
      d.CFG_ENGAGE_RESUME_TEMP || "",
      d.CFG_FAILSAFE_RECOVER_MV || "",
      d.CFG_TOUCH_ENABLE || "",
      d.CFG_TOUCH_RATE || "",
      d.TOUCH_AVAILABLE || "",
      d.TOUCH_APPLIED || "",
      d.TOUCH_LOOP_PID || "",
      d.CFG_MEDIA_VOLUME_STEPS || "",
      d.MEDIA_VOLUME_ACTIVE || "",
      d.MEDIA_VOLUME_PROP_MANAGED || "",
      d.CFG_ZRAM_ENABLE || "",
      d.CFG_ZRAM_ALGO || "",
      d.ZRAM_SUPPORTED || "",
      d.ZRAM_ACTIVE || "",
      d.ZRAM_MANAGED || "",
      d.ZRAM_ALGO_ACTIVE || "",
      d.ZRAM_LZ4KDS_DETECTED || "",
      d.ZRAM_LZ4KDS_CONFLICT || "",
      d.ZRAM_LZ4KDS_CONFLICT_KIND || "",
      d.ZRAM_LZ4KDS_DEFER_SOURCE || "",
      d.ZRAM_LZ4KDS_EXT_ID || "",
      d.ZRAM_LZ4KDS_BUILTIN_ENABLED || "",
      d.ZRAM_LZ4KDS_BUILTIN_ACTIVE || "",
      d.ZRAM_LZ4KDS_BUILTIN_REBOOT_PENDING || "",
      d.ZRAM_SIZE_OUT_OF_RANGE_MB || "",
      d.RUN_MODE || "",
      d.RUN_MODE_REASON || "",
      d.WATCHDOG_ACTIVE || "",
      d.WATCHDOG_COOLDOWN_REMAIN_SEC || "",
      d.TFG_TEMP || "",
      d.TFG_STAT || "",
      d.TFG_FRESH || "",
      d.TFG_DERATING || "",
      d.KO_ABI || "",
      d.FAILSAFE_MODE || "",
      d.TOUCH_RESTORE_FAILED || "",
      d.TOUCH_NOTE || "",
      d.SVOOC_STAT || "",
      d.SHELL_INJECT_STATE || "",
      d.SHELL_INJECT_ACTIVE || "",
      d.SHELL_INJECT_NODE_OK || "",
      d.BYPASS_FORCE_BUCK || "",
      d.PLC_FORCE_BUCK_ACTIVE || "",
      d.PLC_FORCE_BUCK_NODE_OK || "",
      d.KMI_STATUS || "",
      d.HOOK_FAIL_REASON || "",
      d.CFG_CHARGE_ENABLE || "",
      d.CONFLICT_PENDING_COUNT || "",
      d.CFG_SHELL_TEMP_INJECT || "",
      d.CFG_BYPASS_FORCE_BUCK || "",
      d.MMI_BIND_MOUNTED || "",
      d.CFG_CHARGE_LIMIT_ENABLE || "",
      d.CFG_NIGHT_MODE_ENABLE || "",
      d.CFG_NIGHT_HOLD_SOC || "",
      state.ignoreHomeWarn ? "1" : "0"
    ].join("|");
    if (key === lastNoticeKey)
      return;
    lastNoticeKey = key;
    var host = $("notices");
    host.textContent = "";
    if (state.ignoreHomeWarn) {
      return;
    }
    if (!hasK) {
      addNotice("warn", "当前处于浏览器预览或非 KernelSU 环境，无法执行 root 读取与控制操作。");
      return;
    }
    if (d.MOD_DISABLED === "1") {
      addNotice("warn", "模块在 KernelSU 中处于禁用状态。");
    }
    var chargeOn = d.CFG_CHARGE_ENABLE !== "0";
    var fastProtoOn = d.CFG_UFCS_ENABLE === "1" || d.CFG_PPS_ENABLE === "1";
    if (d.CFG_CHARGE_ENABLE !== "0" && !isHt && fastProtoOn) {
      if (d.KO_FALLBACK === "1" || d.HOOK_LOADED !== "1") {
        var effTh = (num(d.EFF_THERMAL_TARGET, 430) / 10).toFixed(1);
        var effPps = num(d.EFF_PPS_SETPOINT, 4550);
        addNotice("warn", "已进入用户态安全降级（内核钩子不可用）：温控目标 " + effTh + "°C，PPS 目标 " + effPps + "mV，UFCS 目标 ≤4500mV；满充票拦截/阶梯改写/WARM 扩展关闭。");
      } else if (d.CFG_FULL_HOOK_ENABLE !== "1") {
        addNotice("warn", "满充票拦截未开启，PPS/UFCS 可能在原厂满充阈值附近误判满充而掉回 5V。");
      }
    }
    if (chargeOn) {
      var hookReason = String(d.HOOK_FAIL_REASON || "none");
      if (hookReason !== "none") {
        addNotice("warn", hookFailReasonText(hookReason));
      } else if (d.KMI_STATUS && d.KMI_STATUS !== "ok") {
        var kmiText = kmiStatusReasonText(d.KMI_STATUS);
        if (kmiText)
          addNotice("warn", kmiText);
      }
      var tfgInfoN = parseTfgState(d);
      if (isTfgDeratingActive(tfgInfoN)) {
        addNotice("warn", "保护板温度 T_FG " + (tfgInfoN.temp / 10).toFixed(1) + "°C，已进入 72.0–77.5°C 软降流区间；请降低负载或暂停快充，避免接近 80.0°C 原厂硬切断。");
      }
      if (d.CFG_SHELL_TEMP_INJECT === "1" && d.SHELL_INJECT_NODE_OK !== "1") {
        addNotice("warn", "门控壳温注入已开启，但未检测到 shell_back 节点，当前不可用。");
      }
      if (d.MMI_BIND_MOUNTED === "1" && (d.CFG_CHARGE_LIMIT_ENABLE === "1" || d.CFG_NIGHT_MODE_ENABLE === "1" && Number(d.CFG_NIGHT_HOLD_SOC) >= 70)) {
        addNotice("warn", "检测到 mmi_charging_enable 被外部模块（如 Extreme GT AB 锁频开关）只读挂载遮蔽：游戏 PLC 旁路下仍可正常让渡，日常非旁路待机将暂时无法暂停充电。");
      }
      if (d.CFG_BYPASS_FORCE_BUCK === "1" && d.PLC_FORCE_BUCK_NODE_OK !== "1") {
        addNotice("warn", "系统旁路供电增强已开启，但未检测到 PLC_FORCE_BUCK 节点，当前不可用。");
      }
      if (isHt) {
        var mxT = (num(d.CFG_ENGAGE_MAX_TEMP, 495) / 10).toFixed(1);
        var rsT = (num(d.CFG_ENGAGE_RESUME_TEMP, 480) / 10).toFixed(1);
        addNotice("warn", "当前已触发高温退回（≥" + mxT + "°C），强控节点已清零且关闭内核钩子，完全交还原厂；降温至 " + rsT + "°C 以下自动恢复。");
      }
      if (isBypass) {
        addNotice("warn", "检测到系统旁路充电（PLC）已开启，强控节点与内核钩子已自动释放交还原厂；关闭旁路供电后自动恢复接管。");
      }
    }
    if (d.CFG_TOUCH_ENABLE === "1" && d.TOUCH_AVAILABLE !== "1") {
      addNotice("warn", "未检测到 touchHidlTest，触控采样率写入不可用；" + touchXmlText(d));
    } else if (d.CFG_TOUCH_ENABLE === "1" && d.TOUCH_AVAILABLE === "1" && num(d.TOUCH_LOOP_PID, 0) === 0) {
      addNotice("warn", "触控采样服务未运行，请重启模块服务或设备后再试。");
    }
    var volCfgN = Math.round(num(d.CFG_MEDIA_VOLUME_STEPS, 30));
    var volActiveN = Math.round(num(d.MEDIA_VOLUME_ACTIVE, 0));
    if (volumePendingState(volCfgN, volActiveN, d.MEDIA_VOLUME_PROP_MANAGED === "1")) {
      addNotice("warn", volCfgN === 0 ? "媒体音量已保存恢复原厂，当前系统仍为 " + volActiveN + " 阶；重启后生效。" : "媒体音量已保存为 " + volCfgN + " 阶，当前系统仍为 " + volActiveN + " 阶；重启后生效。");
    }
    if (d.CFG_ZRAM_ENABLE === "1" && d.ZRAM_SUPPORTED !== "1") {
      addNotice("warn", "ZRAM 已启用但未检测到可用的 /sys/block/zram0，当前内核或设备不支持 ZRAM 接管。");
    } else if (d.CFG_ZRAM_ENABLE === "1" && d.ZRAM_SUPPORTED === "1" && d.ZRAM_ACTIVE !== "1") {
      addNotice("warn", "ZRAM 已启用但 swap 未挂载，请重启设备或重新应用配置。");
    }
    var zramOorMb = Math.round(num(d.ZRAM_SIZE_OUT_OF_RANGE_MB, 0));
    if (zramOorMb > 0) {
      addNotice("warn", "检测到旧版 ZRAM 容量配置（" + zramOorMb + " MB）低于安全下限 512 MB，已暂停自动重建；请前往「功能 → ZRAM」重新确认 512–32768 MB 容量 ›", function() {
        openSubpage("features:zram");
      });
    }
    var isSddcDeferN = d.ZRAM_LZ4KDS_CONFLICT_KIND === "sddc" || d.ZRAM_LZ4KDS_DEFER_SOURCE === "sddc";
    if (d.ZRAM_LZ4KDS_CONFLICT === "1") {
      var extId = String(d.ZRAM_LZ4KDS_EXT_ID || "").trim();
      if (isSddcDeferN) {
        addNotice("warn", "检测到当前 ZRAM 已激活 SDDC 压缩，梦华萤律已自动让渡并跳过重建；如需改由本模块管理，请先停用对应驱动或重启恢复原厂。");
      } else {
        addNotice("warn", "检测到外部独立模块 " + (extId || "lz4kds") + " 正在接管 ZRAM，梦华萤律已自动让渡（不双加载）；如需改由本模块管理，请先关闭该模块。");
      }
    } else if (d.ZRAM_LZ4KDS_BUILTIN_ENABLED === "1" && d.ZRAM_LZ4KDS_BUILTIN_REBOOT_PENDING === "1") {
      addNotice("info", "内置 LZ4KDS 侧载已写入，重启后生效。");
    } else if (d.CFG_ZRAM_ENABLE === "1" && d.ZRAM_MANAGED !== "1" && d.ZRAM_ACTIVE === "1") {
      addNotice("warn", "ZRAM 当前运行参数与配置不一致（配置 " + fmtZramSize(num(d.CFG_ZRAM_SIZE_MB, 0)) + " / " + (d.CFG_ZRAM_ALGO || "—") + "），重新应用后会重建。");
    }
    if (chargeOn) {
      var fsMode = String(d.FAILSAFE_MODE || "").trim().toLowerCase();
      if (fsMode === "latch" || fsMode === "" && d.CTL_PHASE === "failsafe") {
        var recMv = num(d.CFG_FAILSAFE_RECOVER_MV, 4200);
        addNotice("danger", "已触发 FAILSAFE 过压锁存停充保护（CHG_DISABLE=1），需单芯电压回落至 " + recMv + "mV 以下或物理拔线恢复。");
      } else if (fsMode === "breaker" || fsMode === "" && d.CTL_PHASE === "failsafe_latched") {
        addNotice("danger", "已触发 FAILSAFE 过压保护熔断并退回原厂接管（已释放 CHG_DISABLE 不再强制停充），本次插电不再重接管，拔线后重置。");
      }
    }
    var conflictPending = num(d.CONFLICT_PENDING_COUNT, 0);
    if (conflictPending > 0) {
      addNotice("warn", "检测到 " + conflictPending + " 项冲突模块已自动避让暂关对应功能，点击确认处理 ›", function() {
        openSubpage("diag:conflicts");
      });
    }
    if (chargeOn && (d.RUN_MODE === "watchdog" || d.WATCHDOG_ACTIVE === "1")) {
      var wdBase = String(d.RUN_MODE_REASON || "").trim() || "看门狗熔断：控制器连续异常退出，已回退原厂并冷却中。";
      var wdSec = Math.round(num(d.WATCHDOG_COOLDOWN_REMAIN_SEC, 0));
      if (wdSec > 0 && !/\d+\s*(秒|s\b)/i.test(wdBase)) {
        wdBase += "（剩余冷却约 " + wdSec + " 秒）";
      }
      addNotice("danger", wdBase);
    }
    var presetAct = String(d.PROTO_PRESET_ACTIVE || "auto");
    var effUfcsEn = presetAct === "auto" ? d.CFG_UFCS_ENABLE !== "0" : presetAct === "ufcs";
    var effVoocEn = presetAct === "auto" ? d.CFG_VOOC_ENABLE !== "0" : presetAct === "svooc";
    var effPpsEn = presetAct === "auto" ? d.CFG_PPS_ENABLE !== "0" : presetAct === "pps";
    var protoConflict = chargeOn && d.WIRED_ONLINE === "1" && (d.CHARGE_TYPE === "15" && !effUfcsEn || d.CHARGE_TYPE === "14" && !effVoocEn || d.CHARGE_TYPE === "8" && !effPpsEn);
    if (protoConflict) {
      var curProtoName = PROTO_MAP[d.CHARGE_TYPE] || "type=" + d.CHARGE_TYPE;
      var srcLabel = presetAct !== "auto" ? "本次协议预设（" + protoPresetLabel(presetAct) + "）" : "配置";
      if (isHt) {
        addNotice("warn", "当前协议与" + srcLabel + "不一致，需重新拔插生效（当前 " + curProtoName + "；高温退回原厂期间配置将在降温恢复后生效）。");
      } else if (presetAct === "auto") {
        addNotice("warn", "当前协议与配置不一致（当前仍为 " + curProtoName + "）；为避免掉回 5V 涓流已暂缓禁用当前协议，重新拔插充电线后按配置切换。");
      } else {
        addNotice("warn", "当前协议与" + srcLabel + "不一致，需重新拔插生效（当前仍为 " + curProtoName + "）。");
      }
    }
  }
  function livePush(d) {
    var online = d.WIRED_ONLINE === "1";
    if (typeof state.liveWasOnline === "boolean" && state.liveWasOnline !== online) {
      state.liveBuf.length = 0;
    }
    state.liveWasOnline = online;
    var now = Date.now();
    var mw = num(d.PACK_MW, 0);
    var ibatRaw = num(d.IBAT_MA, 0);
    if (mw === 0 && ibatRaw !== 0) {
      var vbatMv = num(d.VBAT_MV, 0);
      if (vbatMv > 0)
        mw = Math.abs(vbatMv * ibatRaw / 1000);
    }
    var isDisch = !online && mw > 0 || ibatRaw > 0 && mw > 0;
    var signedW = isDisch ? -(mw / 1000) : mw / 1000;
    var pt = {
      ts: now,
      power: signedW,
      discharging: isDisch,
      ibat: ibatRaw,
      temp: num(d.BATT_TEMP, 0) / 10,
      soc: num(d.UI_SOC, 0),
      online
    };
    var buf = state.liveBuf;
    buf.push(pt);
    var cutoff = now - 10 * 60 * 1000;
    while (buf.length > 0 && buf[0].ts < cutoff)
      buf.shift();
    while (buf.length > LIVE_MAX)
      buf.shift();
  }
  function liveRender() {
    var svg = $("liveSvg");
    if (!svg)
      return;
    var buf = state.liveBuf;
    var nowEl = $("liveChartNow");
    var rangeEl = $("liveChartRange");
    var hintEl = $("liveChartHint");
    var curOnline = !!(state.status && state.status.WIRED_ONLINE === "1");
    while (svg.firstChild)
      svg.removeChild(svg.firstChild);
    var wrap = $("liveChartWrap");
    if (buf.length < 1) {
      if (wrap)
        wrap.classList.remove("is-empty");
      if (nowEl)
        nowEl.textContent = "— W";
      if (rangeEl)
        rangeEl.textContent = curOnline ? "等待首个样本" : "实时放电 · 采集中";
      if (hintEl)
        hintEl.textContent = curOnline ? "实时充电 · 最近 10 分钟" : "实时放电 · 最近 10 分钟";
      return;
    }
    if (wrap)
      wrap.classList.remove("is-empty");
    var W = 340, H = 76, padT = 8, padB = 8;
    var vals = [];
    for (var i = 0;i < buf.length; i++)
      vals.push(buf[i].power);
    var hi = Math.max.apply(null, vals);
    var lo = Math.min.apply(null, vals);
    var span = hi - lo;
    if (span < 1) {
      span = 1;
    }
    var top, bot;
    if (hi <= 0 && lo < 0) {
      top = Math.min(0, hi + span * 0.2);
      bot = lo - span * 0.2;
      if (top - bot < 0.2) {
        top = hi + 0.5;
        bot = lo - 0.5;
      }
    } else {
      top = Math.max(hi + span * 0.1, lo < 0 && hi >= 0 ? 0.5 : hi + span * 0.1);
      bot = lo < 0 ? lo - span * 0.1 : Math.max(0, lo - span * 0.1);
    }
    var rng = top - bot || 1;
    var pts = [];
    if (buf.length === 1) {
      var y0 = padT + (1 - (buf[0].power - bot) / rng) * (H - padT - padB);
      pts.push([0, y0]);
      pts.push([W, y0]);
    } else {
      for (var j = 0;j < buf.length; j++) {
        var x = j / (buf.length - 1) * W;
        var y = padT + (1 - (buf[j].power - bot) / rng) * (H - padT - padB);
        pts.push([x, y]);
      }
    }
    var NS = "http://www.w3.org/2000/svg";
    function el(name, attrs) {
      var e = document.createElementNS(NS, name);
      for (var k in attrs) {
        if (attrs.hasOwnProperty(k))
          e.setAttribute(k, attrs[k]);
      }
      return e;
    }
    var defs = el("defs", {});
    var grad = el("linearGradient", { id: "liveGrad", x1: "0", y1: "0", x2: "0", y2: "1" });
    grad.appendChild(el("stop", { offset: "0%", "stop-color": "currentColor", "stop-opacity": "0.28" }));
    grad.appendChild(el("stop", { offset: "100%", "stop-color": "currentColor", "stop-opacity": "0" }));
    defs.appendChild(grad);
    svg.appendChild(defs);
    var zeroY = H;
    if (bot < 0 && top > 0) {
      zeroY = padT + (1 - (0 - bot) / rng) * (H - padT - padB);
      svg.appendChild(el("line", {
        x1: "0",
        y1: zeroY.toFixed(1),
        x2: String(W),
        y2: zeroY.toFixed(1),
        stroke: "var(--mx-text-muted)",
        "stroke-width": "1",
        "stroke-dasharray": "3 3",
        opacity: "0.7"
      }));
    }
    var line = pts.map(function(p, idx) {
      return (idx === 0 ? "M" : "L") + p[0].toFixed(1) + " " + p[1].toFixed(1);
    }).join(" ");
    svg.appendChild(el("path", {
      d: line + " L" + W + " " + zeroY.toFixed(1) + " L0 " + zeroY.toFixed(1) + " Z",
      fill: "url(#liveGrad)",
      stroke: "none"
    }));
    svg.appendChild(el("path", {
      d: line,
      fill: "none",
      stroke: "currentColor",
      "stroke-width": "1.8",
      "stroke-linejoin": "round",
      "stroke-linecap": "round",
      "vector-effect": "non-scaling-stroke"
    }));
    var last = pts[pts.length - 1];
    svg.appendChild(el("circle", { cx: last[0].toFixed(1), cy: last[1].toFixed(1), r: "2.6", fill: "currentColor" }));
    var lastPt = buf[buf.length - 1];
    var lastDisch = !!(lastPt.discharging || lastPt.power < -0.05);
    var dischSuffix = curOnline ? " W（净放电）" : " W（放电）";
    if (nowEl)
      nowEl.textContent = lastPt.power.toFixed(1) + (lastDisch ? dischSuffix : " W");
    if (rangeEl) {
      var spanMin = Math.max(1, Math.round((lastPt.ts - buf[0].ts) / 60000));
      if (buf.length === 1) {
        rangeEl.textContent = curOnline ? "已采首点 · 2.5s 实时更新" : "实时放电 · 2.5s 动态更新";
      } else if (!curOnline && hi <= 0) {
        rangeEl.textContent = "放电 " + Math.abs(hi).toFixed(1) + "–" + Math.abs(lo).toFixed(1) + " W · 跨度 " + spanMin + " 分钟";
      } else {
        rangeEl.textContent = lo < 0 ? "峰值 " + hi.toFixed(1) + " W · 最低 " + lo.toFixed(1) + " W · 跨度 " + spanMin + " 分钟" : "峰值 " + hi.toFixed(1) + " W · 跨度 " + spanMin + " 分钟";
      }
    }
    if (hintEl) {
      hintEl.textContent = curOnline ? "实时充电 · 最近 10 分钟" : "实时放电 · 最近 10 分钟";
    }
  }
  function renderHealth(d) {
    var soh = d.BATT_SOH;
    if ($("healthSoh"))
      $("healthSoh").textContent = soh && soh !== "0" ? soh : "—";
    var cycleVal = String(d.BATT_CYCLE || d.HEALTH_CYCLE || "").trim();
    if ($("healthCycle"))
      $("healthCycle").textContent = cycleVal || "—";
    if ($("healthCutoff")) {
      var _sd = resolveShutdownView(d);
      var _cutT = num(d.CFG_GAUGE_TERM_VOLTAGE, _sd.mv);
      var _cutTermEn = d.CFG_SHUTDOWN_TERM_ENABLE === "1";
      $("healthCutoff").textContent = _sd.on ? _sd.mv + " / " + (_cutTermEn ? _cutT : "原厂") : _sd.real ? "未强制 / 实读 " + _sd.mv : "未强制";
    }
  }
  function renderChargeLimit(d) {
    var bar = $("chargeLimitBar");
    if (!bar)
      return;
    var r = resolveHeroPrimaryReason(d);
    bar.hidden = !r.visible;
    if (!r.visible) {
      bar.removeAttribute("data-primary-key");
      return;
    }
    bar.className = "charge-limit-bar level-" + r.level;
    bar.setAttribute("data-primary-key", r.targetKey || "");
    var tagEl = $("chargeLimitLabel");
    if (tagEl)
      tagEl.textContent = r.tag || "限流";
    var textEl = $("chargeLimitText");
    if (textEl) {
      textEl.textContent = r.extraCount > 0 ? r.text + "（另有 " + r.extraCount + " 项策略）" : r.text || "—";
    }
    var voterEl = $("chargeLimitVoter");
    if (voterEl) {
      voterEl.textContent = r.voterText || "";
      voterEl.hidden = !r.voterText;
    }
    var vBtn = $("chargeLimitVotersBtn");
    if (vBtn)
      vBtn.hidden = !r.showVotersBtn;
    var clickable = !!r.targetKey;
    bar.classList.toggle("is-tappable", clickable);
    if (clickable) {
      bar.setAttribute("role", "button");
      bar.setAttribute("tabindex", "0");
    } else {
      bar.removeAttribute("role");
      bar.removeAttribute("tabindex");
    }
  }
  function renderStrategyReason(d) {
    var bar = $("strategyReasonBar");
    if (!bar)
      return;
    bar.textContent = "";
    var primary = resolveHeroPrimaryReason(d);
    if (primary.visible) {
      bar.hidden = true;
      return;
    }
    var items = buildReasonItems(d);
    if (!items.length) {
      bar.hidden = true;
      return;
    }
    for (var i = 0;i < items.length; i++) {
      var it = items[i];
      var pill = document.createElement("button");
      pill.type = "button";
      pill.className = "reason-pill is-tappable reason-pill--" + (it.tone || "info");
      pill.setAttribute("data-reason", it.key || "");
      var label = document.createElement("span");
      label.className = "reason-pill__label";
      label.textContent = it.label || "";
      var detail = document.createElement("span");
      detail.className = "reason-pill__detail";
      detail.textContent = it.detail || "";
      pill.appendChild(label);
      pill.appendChild(detail);
      bar.appendChild(pill);
    }
    bar.hidden = false;
  }
  function renderJierongDiag(d) {
    var sdView = resolveShutdownView(d);
    if ($("jierongEff")) {
      $("jierongEff").textContent = sdView.mv + " mV（" + (sdView.real ? "实读" : "配置回退") + (sdView.mismatch ? " · 目标 " + sdView.cfgMv : "") + "）";
    }
    var v0 = num(d.UV_ORIG_VBAT0_MV, 0);
    var v1 = num(d.UV_ORIG_VBAT1_MV, 0);
    if ($("jierongOrig")) {
      $("jierongOrig").textContent = v0 > 0 || v1 > 0 ? (v0 > 0 ? v0 : "—") + " / " + (v1 > 0 ? v1 : "—") + " mV" : "—";
    }
    var conflict = String(d.UV_CONFLICT || "none");
    if ($("jierongConflict")) {
      $("jierongConflict").textContent = conflict === "none" ? "无" : "检测到 " + conflict + " 同时启用，建议仅保留一侧";
    }
    var guardOn = d.UV_LOW_VBAT_GUARD === "1";
    if ($("jierongGuard")) {
      var reason = String(d.UV_GUARD_REASON || "").trim();
      $("jierongGuard").textContent = guardOn ? "生效中" + (reason ? "：" + reason : "") : "未触发";
    }
  }
  function renderOtaAlert(d) {
    var card = $("otaCard");
    if (!card)
      return;
    var on = d.OTA_ALERT === "1";
    card.hidden = !on;
    if (!on)
      return;
    var compatLink = $("otaCompatLink");
    if (compatLink && compatLink.getAttribute("data-bound") !== "1") {
      compatLink.setAttribute("data-bound", "1");
      compatLink.addEventListener("click", function() {
        if (typeof hooks.jumpToCard === "function") {
          try {
            hooks.jumpToCard("settings", "settings:update", "compatDiffCard");
            return;
          } catch (e) {}
        }
        openSubpage("settings:update", { noAnim: true });
      });
    }
    var lines = $("otaLines");
    if (lines) {
      lines.textContent = "";
      var addLine = function(label, value, cls) {
        var row = document.createElement("div");
        row.className = "ota-line" + (cls ? " " + cls : "");
        var lb = document.createElement("span");
        lb.className = "ota-line-label";
        lb.textContent = label;
        var vl = document.createElement("span");
        vl.className = "ota-line-val";
        vl.textContent = value;
        row.appendChild(lb);
        row.appendChild(vl);
        lines.appendChild(row);
      };
      var prevB = String(d.OTA_PREV_BUILD || "未知");
      var curB = String(d.OTA_CUR_BUILD || "未知");
      var prevK = String(d.OTA_PREV_KERNEL || "未知");
      var curK = String(d.OTA_CUR_KERNEL || "未知");
      addLine("系统版本", prevB + " → " + curB);
      addLine("内核", prevK + " → " + curK);
      var ko = String(d.OTA_KO_STATUS || "");
      var koText = ko === "ok" ? "内核钩子正常" : ko === "kmi_mismatch" ? "KMI 不匹配，已降级纯用户态" : "钩子探针异常，已降级纯用户态";
      addLine("内核钩子", koText, ko === "ok" ? "is-ok" : "is-warn");
      var rev = d.OTA_DTBO_REVERTED === "1";
      addLine("DTBO 解锁", rev ? "检测到解锁项被系统还原，建议补刷修改版 DTBO" : "未见回退", rev ? "is-warn" : "is-ok");
      if (d.OTA_SUPER_PS_WARN === "1") {
        addLine("防超级省电", "原生策略备份来自旧系统，建议重新应用或恢复", "is-warn");
      }
    }
    var toolBtn = $("otaToolBtn");
    if (toolBtn) {
      var reverted = d.OTA_DTBO_REVERTED === "1";
      toolBtn.hidden = !reverted;
      toolBtn.textContent = d.DTBO_TOOL_INSTALLED === "1" ? "打开萤律 DTBO 补刷" : "下载萤律 DTBO";
    }
    var badge = $("otaBadge");
    if (badge) {
      badge.className = "badge danger";
      badge.textContent = "待确认";
    }
    var sub = $("otaSub");
    if (sub) {
      var parts = [];
      if (d.OTA_PREV_BUILD !== d.OTA_CUR_BUILD)
        parts.push("系统版本已变化");
      if (d.OTA_PREV_KERNEL !== d.OTA_CUR_KERNEL)
        parts.push("内核已变化");
      sub.textContent = parts.length ? "检测到" + parts.join("、") + "，已自动检查模块兼容性" : "检测到系统环境变化，已自动检查模块兼容性";
    }
  }
  function openDtboToolbox() {
    var installed = !!(state.status && state.status.DTBO_TOOL_INSTALLED === "1");
    if (!installed) {
      toast("未安装萤律 DTBO，已打开下载页");
      openExternal(DTBO_REPO_URL, DTBO_REPO_URL, "萤律 DTBO");
      return;
    }
    var cmd = "am start -n " + shQuote(DTBO_TOOL_PKG + "/.MainActivity") + " --es from " + shQuote("mht_ota") + " 2>&1";
    execAsync(cmd, 8000).then(function(r) {
      var outErr = String(r && r.out || "") + String(r && r.err || "");
      if (r && r.code === 0 && !/Error|Exception|does not exist|Unable to find|Activity class/i.test(outErr)) {
        toast("已打开萤律 DTBO");
        return;
      }
      toast("无法拉起萤律 DTBO，已改用浏览器");
      openExternal(DTBO_REPO_URL, DTBO_REPO_URL, "萤律 DTBO");
    })["catch"](function() {
      toast("无法拉起萤律 DTBO，已改用浏览器");
      openExternal(DTBO_REPO_URL, DTBO_REPO_URL, "萤律 DTBO");
    });
  }
  function ackOta() {
    if (state.busy)
      return;
    setBusy(true);
    execAsync(sh("ota_ack"), 15000).then(function(r) {
      var kv = parseKV(r.out);
      setBusy(false);
      if (isCmdOk(r, kv)) {
        toast("已忽略本次系统版本");
        loadStatus(true).catch(function() {});
        return;
      }
      toast("操作失败，请稍后重试");
    })["catch"](function() {
      setBusy(false);
      toast("操作失败，请稍后重试");
    });
  }
  function renderStatus(d, opts) {
    opts = opts || {};
    d.CFG_UFCS_ENABLE = d.CFG_UFCS_ENABLE === "0" ? "0" : "1";
    d.CFG_VOOC_ENABLE = d.CFG_VOOC_ENABLE === "0" ? "0" : "1";
    d.CFG_PPS_ENABLE = d.CFG_PPS_ENABLE === "0" ? "0" : "1";
    d.CFG_FULL_HOOK_ENABLE = d.CFG_FULL_HOOK_ENABLE === "1" ? "1" : "0";
    d.CFG_LADDER_HOOK_ENABLE = d.CFG_LADDER_HOOK_ENABLE === "1" ? "1" : "0";
    d.CFG_PPS_5A_ENABLE = d.CFG_PPS_5A_ENABLE === "0" ? "0" : "1";
    d.CFG_SHUTDOWN_ENABLE = d.CFG_SHUTDOWN_ENABLE === "0" ? "0" : "1";
    d.CFG_SHUTDOWN_TERM_ENABLE = d.CFG_SHUTDOWN_TERM_ENABLE === "1" ? "1" : "0";
    d.CFG_CHARGE_ENABLE = d.CFG_CHARGE_ENABLE === "0" ? "0" : "1";
    d.CFG_LOW_BATT_HOLD_MODE = d.CFG_LOW_BATT_HOLD_MODE === "dumpsys" ? "dumpsys" : "native";
    d.CFG_TOUCH_ENABLE = d.CFG_TOUCH_ENABLE === "0" ? "0" : "1";
    var isHt = d.CTL_PHASE === "high_temp" || d.HT_HOLD === "1";
    var isBypass = d.CTL_PHASE === "bypass" || d.PLC_BYPASS === "1";
    var tfgInfo = parseTfgState(d);
    var tfgT = tfgInfo.sampled ? tfgInfo.temp : -1;
    var svs = parseSvoocStat(d);
    if (!opts.cached) {
      state.status = d;
      state.statusFailed = false;
      state.statusErrorText = "";
      state.lastStatusAt = Date.now();
      if (!state.statusLoadedOnce) {
        state.statusLoadedOnce = true;
        if (document.documentElement && document.documentElement.classList) {
          document.documentElement.classList.remove("is-initial-loading");
        }
      }
    }
    if ($("aboutVersion"))
      $("aboutVersion").textContent = d.MOD_VERSION || "—";
    var fgAppName = d.APP_CHARGE_ACTIVE === "1" && d.APP_CHARGE_FG_PKG ? appLabel(d.APP_CHARGE_FG_PKG) || d.APP_CHARGE_FG_PKG : "";
    var sc = resolveOverviewScenario(d, { fgAppName, lastProtection: state.lastProtection });
    if (sc.isProtection && sc.protectionLabel) {
      state.lastProtection = { label: sc.protectionLabel, timeText: formatClockHm(state.lastStatusAt) };
    }
    var ph = PHASE_MAP[d.CTL_PHASE] || { text: d.CTL_PHASE || "未知", cls: "offline" };
    var pill = $("phasePill");
    pill.className = "status-pill " + (sc.pillCls || ph.cls || "");
    $("phaseText").textContent = sc.pillText || ph.text;
    renderNotices(d);
    renderChargeLimit(d);
    renderStrategyReason(d);
    renderOtaAlert(d);
    $("heroPower").textContent = sc.powerText;
    $("heroKicker").textContent = sc.kicker;
    var ecoDtboSt = $("ecoDtboStatus");
    if (ecoDtboSt) {
      ecoDtboSt.textContent = d.DTBO_PPS_5A === "1" ? "已刷 5A DTBO" : "未刷入（日常免装）";
    }
    var ecoLzSt = $("ecoLz4kdsStatus");
    if (ecoLzSt) {
      ecoLzSt.textContent = d.ZRAM_LZ4KDS_CONFLICT === "1" ? "外挂接管中（" + (d.ZRAM_LZ4KDS_EXT_ID || "独立仓") + "）" : d.ZRAM_LZ4KDS_BUILTIN_ACTIVE === "1" ? "已启用内置方案" : isPkr110Device(d) ? "与内置二选一" : "仅限 PKR110";
    }
    var diagSumTitle = $("diagSummaryTitle");
    var diagSumDesc = $("diagSummaryDesc");
    var diagSumBadge = $("diagSummaryBadge");
    if (diagSumTitle && diagSumDesc && diagSumBadge) {
      var svcUpD = num(d.SVC_PID, 0) > 0;
      var confCntD = Math.round(num(d.CONFLICT_PENDING_COUNT, 0));
      var chargeOnD = d.CFG_CHARGE_ENABLE !== "0";
      if (!svcUpD) {
        diagSumBadge.className = "badge warn";
        diagSumBadge.textContent = "服务未运行";
        diagSumTitle.textContent = "后台服务未在运行";
        diagSumDesc.textContent = "点击下方「日志、诊断包与维护重置」检查日志或重启控制服务。";
      } else if (confCntD > 0) {
        diagSumBadge.className = "badge warn";
        diagSumBadge.textContent = confCntD + " 项冲突";
        diagSumTitle.textContent = "发现 " + confCntD + " 项模块冲突待裁决";
        diagSumDesc.textContent = "本模块已自动避让冲突域，前往「冲突模块一键体检」确认保留方案。";
      } else if (chargeOnD && (d.KO_FALLBACK === "1" || d.HOOK_LOADED !== "1")) {
        diagSumBadge.className = "badge warn";
        diagSumBadge.textContent = "用户态降级";
        diagSumTitle.textContent = "充电内核钩子未加载，已安全降级用户态";
        diagSumDesc.textContent = "可在「进程、内核钩子与控制节点」查看 KMI 核验与钩子归因。";
      } else {
        diagSumBadge.className = "badge ok";
        diagSumBadge.textContent = "状态良好";
        diagSumTitle.textContent = chargeOnD ? "守护进程与控充引擎运行正常" : "独立功能守护运行正常（模块控充已关闭）";
        diagSumDesc.textContent = "随时可查看下方历史充电曲线，或按需导出脱敏诊断包排查细节。";
      }
    }
    var chgIdx = $("chargingIndex");
    if (chgIdx)
      chgIdx.classList.toggle("is-master-off", d.CFG_CHARGE_ENABLE === "0");
    var chgOwner = $("chargeControlOwner");
    if (chgOwner) {
      chgOwner.textContent = d.CFG_CHARGE_ENABLE === "0" ? "当前控制方：系统原厂充电管理" : "当前控制方：梦华萤律控充引擎";
    }
    var protoName = d.CHARGE_TYPE === "6" ? pdWiredBoostViewState(d).protoLabel : PROTO_MAP[d.CHARGE_TYPE] || "协议 " + d.CHARGE_TYPE;
    $("protoChip").textContent = "协议 " + protoName;
    $("socChip").textContent = "真实电量 " + (d.BATT_SOC || "—") + "%";
    var svoocActive = d.CHARGE_TYPE === "14" || d.SVOOC_WARM_HOOK === "1" || d.SVOOC_FULL_HOOK === "1";
    var svoocIbus = num(d.SVOOC_IBUS_MA, 0);
    if ($("svoocChip")) {
      var scEl = $("svoocChip");
      scEl.hidden = !svoocActive;
      scEl.className = "chip is-tappable" + (svoocActive ? " accent" : "");
      scEl.textContent = svoocActive ? "SVOOC " + (svoocIbus > 0 ? svoocIbus + "mA" : "加速") : "SVOOC —";
      scEl.title = svs.raw || "SVOOC 状态为空";
    }
    var hookLoaded0 = d.HOOK_LOADED === "1";
    var koFb0 = d.KO_FALLBACK === "1";
    if (!hookLoaded0) {
      $("hookChip").textContent = "钩子 未加载";
    } else if (isHt) {
      $("hookChip").textContent = "钩子 高温退回";
    } else if (isBypass) {
      $("hookChip").textContent = "钩子 旁路让渡";
    } else if (koFb0) {
      $("hookChip").textContent = "钩子 已降级";
    } else {
      var activeHooks = [];
      if (d.WARM_HOOK === "1")
        activeHooks.push("WARM");
      if (d.SVOOC_WARM_HOOK === "1")
        activeHooks.push("SVOOC温控");
      if (d.SVOOC_FULL_HOOK === "1")
        activeHooks.push("SVOOC满充");
      if (d.LADDER_HOOK === "1")
        activeHooks.push("阶梯");
      if (d.FULL_HOOK === "1")
        activeHooks.push("满充(" + fullBlocked(d) + ")");
      if (isTfgDeratingActive(tfgInfo))
        activeHooks.push("T_FG降流");
      if (activeHooks.length === 1 && d.WARM_HOOK === "1") {
        $("hookChip").textContent = "WARM 49.5°C";
      } else if (activeHooks.length > 0) {
        $("hookChip").textContent = "钩子 " + activeHooks.join("·");
      } else if (d.CFG_FULL_HOOK_ENABLE === "1" || d.CFG_LADDER_HOOK_ENABLE === "1") {
        $("hookChip").textContent = "钩子 待接管";
      } else {
        $("hookChip").textContent = "钩子 自动待机";
      }
    }
    var uiSoc = Math.max(0, Math.min(100, num(d.UI_SOC, 0)));
    $("socRing").style.setProperty("--soc", String(uiSoc));
    $("socRingVal").textContent = d.UI_SOC || "—";
    $("ibatVal").textContent = d.IBAT_MA || "—";
    var bt = (num(d.BATT_TEMP, 0) / 10).toFixed(1);
    var st = (num(d.SHELL_TEMP, 0) / 10).toFixed(1);
    $("tempVal").textContent = bt + "/" + st;
    if ($("tfgVal"))
      $("tfgVal").textContent = tfgInfo.sampled ? (tfgInfo.temp / 10).toFixed(1) : "—";
    if ($("tfgTile"))
      $("tfgTile").classList.toggle("is-warn", isTfgDeratingActive(tfgInfo));
    var adpMw = num(d.ADAPTER_POWER, 0);
    var adpW = adpMw > 0 ? (adpMw / 1000).toFixed(1) : "—";
    $("vbusVal").textContent = d.VBUS_MV || "—";
    if ($("vbusUnit"))
      $("vbusUnit").textContent = "mV";
    if ($("adpPowerVal"))
      $("adpPowerVal").textContent = adpW;
    var hasDynCeil = d.DYN_CEILING && num(d.DYN_CEILING, 0) > 0;
    var effCeil = hasDynCeil ? d.DYN_CEILING : "—";
    $("capVal").textContent = d.DYN_CAP || "—";
    $("targetVal").textContent = d.LAST_TARGET_MA || "0";
    $("targetUnit").textContent = " mA";
    $("curveCeilBadge").textContent = hasDynCeil ? "温限 " + effCeil + " mA" : "温限 —";
    if ($("thermalTemp"))
      $("thermalTemp").textContent = bt;
    if ($("thermalTargetVal"))
      $("thermalTargetVal").textContent = (num(d.CFG_THERMAL_TARGET, 450) / 10).toFixed(1);
    if ($("thermalCeil"))
      $("thermalCeil").textContent = effCeil;
    var _bfOn = d.CFG_BRIGHT_SCREEN_CAP_ENABLE === "1";
    var _bfMax = num(d.CFG_BRIGHT_SCREEN_CAP_MAX, 8000);
    var _bfVal = $("brightFccVal");
    var _bfUnit = $("brightFccUnit");
    if (_bfVal)
      _bfVal.textContent = _bfOn ? String(_bfMax) : "原厂";
    if (_bfUnit)
      _bfUnit.textContent = _bfOn ? "mA · 已接管" : "7~9W 限流中";
    if ($("thermalEngage")) {
      $("thermalEngage").textContent = (num(d.CFG_ENGAGE_MAX_TEMP, 495) / 10).toFixed(1);
    }
    var thermalActive = hasDynCeil || d.CTL_PHASE === "engaged" || d.CTL_PHASE === "cv_only" || d.CTL_PHASE === "hard_red" || d.CTL_PHASE === "emerg";
    var hasThermalPred = d.THERMAL_PRED !== undefined && d.THERMAL_PRED !== "" && isFinite(Number(d.THERMAL_PRED)) && (thermalActive || num(d.THERMAL_PRED, 0) !== 0);
    if ($("thermalPred"))
      $("thermalPred").textContent = hasThermalPred ? (num(d.THERMAL_PRED, 0) / 10).toFixed(1) : "—";
    var ufcsOn = d.CFG_UFCS_ENABLE === "1";
    var voocOn = d.CFG_VOOC_ENABLE === "1";
    var ppsOn = d.CFG_PPS_ENABLE === "1";
    setSwitch("ufcsSwitch", ufcsOn);
    setSwitch("voocSwitch", voocOn);
    setSwitch("ppsSwitch", ppsOn);
    $("ufcsSwitch").disabled = false;
    $("voocSwitch").disabled = false;
    $("ppsSwitch").disabled = false;
    updateProtoRowNodeState("ufcsNodePill", ufcsOn, d.UFCS_DIS_ACTIVE, d.UFCS_DIS_VAL, isHt);
    updateProtoRowNodeState("voocNodePill", voocOn, d.VOOC_DIS_ACTIVE, d.VOOC_DIS_VAL, isHt);
    updateProtoRowNodeState("ppsNodePill", ppsOn, d.PPS_DIS_ACTIVE, d.PPS_DIS_VAL, isHt);
    setSwitch("shutdownSwitch", d.CFG_SHUTDOWN_ENABLE === "1");
    setSwitch("chargeEnableSwitch", d.CFG_CHARGE_ENABLE !== "0");
    if ($("chargeEnablePill")) {
      var ceEl = $("chargeEnablePill");
      ceEl.className = "node-pill";
      if (d.CFG_CHARGE_ENABLE === "0") {
        ceEl.classList.add("offline");
        ceEl.textContent = "已停用";
      } else if (d.RUN_MODE === "disabled") {
        ceEl.classList.add("offline");
        ceEl.textContent = "已停用";
      } else {
        ceEl.classList.add("ok");
        ceEl.textContent = "接管中";
      }
    }
    if ($("chargeEnableHint")) {
      $("chargeEnableHint").textContent = d.CFG_CHARGE_ENABLE === "0" ? "当前仅运行独立功能（ZRAM / 触控 / 高刷 / 解容），充电节点已释放" : "关闭后自动释放充电节点并停止 cvchg.ko，可随时重新开启";
    }
    var _sdView = resolveShutdownView(d);
    if ($("shutdownPill")) {
      var sdEl = $("shutdownPill");
      sdEl.className = "node-pill";
      if (_sdView.on) {
        sdEl.classList.add(_sdView.real && !_sdView.mismatch ? "ok" : "warn");
        sdEl.textContent = _sdView.mv + " mV" + (_sdView.real ? "" : " · 实读回退") + (_sdView.mismatch ? "（目标 " + _sdView.cfgMv + "）" : "");
      } else {
        sdEl.classList.add("offline");
        sdEl.textContent = _sdView.real ? "未强制 · 实读 " + _sdView.mv + " mV" : "未强制（原厂）";
      }
    }
    var _termEn = d.CFG_SHUTDOWN_TERM_ENABLE === "1";
    setSwitch("shutdownTermSwitch", _termEn);
    if ($("shutdownTermPill")) {
      var stEl = $("shutdownTermPill");
      stEl.className = "node-pill";
      if (_termEn && d.CFG_SHUTDOWN_ENABLE === "1") {
        stEl.classList.add("ok");
        stEl.textContent = num(d.CFG_GAUGE_TERM_VOLTAGE, 2800) + " mV";
      } else if (_termEn) {
        stEl.classList.add("offline");
        stEl.textContent = "解容未启用";
      } else {
        stEl.classList.add("offline");
        stEl.textContent = "未强制（原厂）";
      }
    }
    if ($("jierongAdvice"))
      $("jierongAdvice").textContent = jierongAdviceText(d);
    renderJierongDiag(d);
    var lowBattOn = d.CFG_LOW_BATT_HOLD_ENABLE === "1";
    var lowBattPid = num(d.LOW_BATT_PID, 0);
    var superMode = d.CFG_LOW_BATT_HOLD_MODE === "dumpsys" ? "dumpsys" : "native";
    var nativeApplied = d.SUPER_PS_NATIVE_APPLIED === "1";
    var backupExists = d.SUPER_PS_BACKUP_EXISTS === "1";
    setSwitch("lowBattSwitch", lowBattOn);
    if ($("superPsModeHint")) {
      $("superPsModeHint").textContent = superMode === "native" ? "原生策略" : "电量伪装";
    }
    var smBtns = $("superPsModeGroup") ? $("superPsModeGroup").querySelectorAll(".chip-btn") : [];
    for (var _si = 0;_si < smBtns.length; _si++) {
      smBtns[_si].classList.toggle("active", smBtns[_si].getAttribute("data-super-mode") === superMode);
    }
    if ($("lowBattPill")) {
      var lbEl = $("lowBattPill");
      lbEl.className = "node-pill";
      if (!lowBattOn) {
        lbEl.classList.add("offline");
        lbEl.textContent = "已关闭";
      } else if (superMode === "native") {
        if (nativeApplied) {
          lbEl.classList.add("ok");
          lbEl.textContent = "原生策略已生效";
        } else {
          lbEl.classList.add("warn");
          lbEl.textContent = "原生策略待生效";
        }
      } else if (lowBattPid > 1) {
        lbEl.classList.add("ok");
        lbEl.textContent = "伪装守护运行中";
      } else {
        lbEl.classList.add("warn");
        lbEl.textContent = "待重启生效";
      }
    }
    if ($("superPsBackupPill")) {
      var sbEl = $("superPsBackupPill");
      sbEl.className = "node-pill";
      if (backupExists) {
        sbEl.classList.add("ok");
        sbEl.textContent = "已备份";
      } else {
        sbEl.classList.add("offline");
        sbEl.textContent = "未备份";
      }
    }
    var touchOn = d.CFG_TOUCH_ENABLE === "1";
    var touchAvail = d.TOUCH_AVAILABLE === "1";
    var touchApplied = d.TOUCH_APPLIED === "1";
    var touchLoop = num(d.TOUCH_LOOP_PID, 0) > 0;
    var touchCfgRate = num(d.CFG_TOUCH_RATE, 360);
    var touchEffRate = num(d.TOUCH_RATE, touchCfgRate);
    setSwitch("touchSwitch", touchOn);
    renderBrightCap(d);
    renderShellInjectControls(d);
    renderBypassBuckControls(d);
    renderTouchAuto(d);
    renderTouchRate(touchCfgRate, touchAvail, touchOn, touchEffRate);
    var touchRestoreFail = !touchOn && (d.TOUCH_RESTORE_FAILED === "1" || d.TOUCH_NOTE === "restore_failed");
    if ($("touchNodePill")) {
      var tpEl = $("touchNodePill");
      tpEl.className = "node-pill";
      if (!touchAvail) {
        tpEl.classList.add("offline");
        tpEl.textContent = "缺少 touchHidlTest";
      } else if (touchRestoreFail) {
        tpEl.classList.add("warn");
        tpEl.textContent = "恢复 120Hz 失败 · 待重试";
      } else if (!touchOn) {
        tpEl.classList.add("offline");
        tpEl.textContent = "已关闭 · 原厂 120Hz";
      } else if (touchApplied && touchLoop) {
        tpEl.classList.add("ok");
        tpEl.textContent = "写入中 · " + touchEffRate + "Hz";
      } else if (touchLoop) {
        tpEl.classList.add("warn");
        tpEl.textContent = "写入异常";
      } else {
        tpEl.classList.add("warn");
        tpEl.textContent = "采样服务未运行";
      }
    }
    if ($("touchPill")) {
      var tpill = $("touchPill");
      tpill.className = "badge";
      if (!touchAvail)
        tpill.textContent = "不可用";
      else if (touchRestoreFail)
        tpill.textContent = "恢复失败";
      else if (!touchOn)
        tpill.textContent = "已关闭";
      else
        tpill.textContent = touchEffRate + " Hz";
    }
    if ($("touchTip")) {
      var touchXml = touchXmlText(d);
      var touchMismatch = touchEffRate !== touchCfgRate;
      if (!touchAvail) {
        $("touchTip").textContent = "未检测到 touchHidlTest，采样率写入不可用；" + touchXml;
      } else if (touchRestoreFail) {
        $("touchTip").textContent = "触控优化已关闭，但立即恢复原厂 120Hz 失败；请重新切换开关重试或重启手机恢复。";
      } else if (!touchOn) {
        $("touchTip").textContent = "已关闭采样率写入，恢复原厂 120Hz 并关闭游戏增强位；" + touchXml;
      } else {
        $("touchTip").textContent = "当前下发 " + touchEffRate + "Hz；" + touchXml + (touchMismatch ? " 当前下发与全局目标不一致（可能命中应用规则或等待写入）。" : "");
      }
    }
    var hookLoaded = d.HOOK_LOADED === "1";
    var koDegraded = d.KO_FALLBACK === "1";
    var hookUsable = hookLoaded && !koDegraded;
    var cfgLadderOn = d.CFG_LADDER_HOOK_ENABLE === "1";
    var cfgFullOn = d.CFG_FULL_HOOK_ENABLE === "1";
    setSwitch("ladderSwitch", cfgLadderOn);
    setSwitch("fullHookSwitch", cfgFullOn);
    $("ladderSwitch").disabled = !hookUsable;
    $("fullHookSwitch").disabled = !hookUsable;
    if ($("ladderResetBtn"))
      $("ladderResetBtn").disabled = !hookUsable;
    updateHookNodePill("ladderNodePill", cfgLadderOn, d.LADDER_HOOK === "1", hookLoaded, isHt, koDegraded);
    updateHookNodePill("fullHookNodePill", cfgFullOn, d.FULL_HOOK === "1", hookLoaded, isHt, koDegraded);
    updateWarmNodePill("warmNodePill", d, isHt);
    if ($("ladderResetHint"))
      $("ladderResetHint").textContent = ladderStateText(d, false);
    var svcUp = num(d.SVC_PID, 0) > 0;
    var zwUp = num(d.ZW_PID, 0) > 0;
    var cwUp = num(d.CW_PID, 0) > 0;
    $("svcSummary").textContent = (svcUp ? "守护运行中" : "守护未运行") + " · " + (zwUp ? "控制器接管线程活跃" : cwUp ? "Netlink 等待插电" : "控制器空闲");
    var clearBtn = $("clearNodesBtn");
    var clearHint = $("clearNodesHint");
    if (clearBtn) {
      clearBtn.disabled = zwUp;
      clearBtn.title = zwUp ? "充电中请先停止接管" : "";
    }
    if (clearHint)
      clearHint.hidden = !zwUp;
    var runMode = d.RUN_MODE || (koDegraded ? "user_fallback" : hookLoaded ? "ko_ready" : "user_fallback");
    var isFsBreaker = d.FAILSAFE_MODE === "breaker" || d.CTL_PHASE === "failsafe_latched" || d.LIMIT_CODE === "failsafe_breaker";
    var runModeText = runMode === "failsafe" && isFsBreaker ? "FAILSAFE 熔断交还" : {
      ko_ready: "内核钩子 (KO)",
      ko: "内核钩子 (KO)",
      user_fallback: "用户态降级",
      failsafe: "FAILSAFE 锁存",
      watchdog: "看门狗熔断",
      disabled: "充电接管已停用"
    }[runMode] || runMode;
    var protSub = String(d.RUN_MODE_REASON || "").trim();
    if (isFsBreaker && (!protSub || protSub.indexOf("CHG_DISABLE=1") >= 0)) {
      protSub = "已触发过压熔断并交还原厂接管（本次插电不再重接管，拔线重置）";
    }
    var pfCnt = num(d.PROT_FAILSAFE_COUNT, 0);
    var pdCnt = num(d.PROT_DROP_COUNT, 0);
    if (!protSub && (pfCnt > 0 || pdCnt > 0))
      protSub = "保护触发 FAILSAFE " + pfCnt + " · 掉压 " + pdCnt;
    renderKvTwoLine($("runModeState"), runModeText, protSub);
    $("pidSvc").textContent = svcUp ? d.SVC_PID : "未运行";
    $("pidZw").textContent = zwUp ? d.ZW_PID : "未运行";
    $("pidCw").textContent = cwUp ? d.CW_PID : "空闲";
    var soh = String(d.BATT_SOH || "").trim();
    var hasRm = d.BATT_RM !== undefined && d.BATT_RM !== "" && isFinite(Number(d.BATT_RM)) && Number(d.BATT_RM) >= 0;
    var rm = hasRm ? Math.round(Number(d.BATT_RM)) : -1;
    var fcc = num(d.BATT_FCC, 0);
    var capText = fcc > 0 ? rm >= 0 ? rm + " / " + fcc + " mAh" : fcc + " mAh" : "";
    if (soh && soh !== "0") {
      renderKvTwoLine($("battSoh"), soh + "%", capText);
    } else {
      renderKvTwoLine($("battSoh"), capText || "—", "");
    }
    var ws = parseWarmStat(d);
    if (!hookLoaded) {
      renderKvTwoLine($("warmState"), "未加载", "");
    } else if (koDegraded) {
      renderKvTwoLine($("warmState"), "钩子已降级", "用户态控充");
    } else if (ws.valid && !ws.uOk && !ws.pOk) {
      renderKvTwoLine($("warmState"), "探针未注册", "见 dmesg");
    } else if (d.WARM_HOOK === "1") {
      var wMain = ws.uAct || ws.pAct ? "生效中 (49.5°C)" : "已开启 · 待捕获";
      var wSub = "";
      if (ws.uAct && ws.pAct) {
        wSub = "UFCS/PPS · 改写 " + ws.patched;
      } else if (ws.uAct) {
        wSub = "UFCS" + (ws.uOrig > 0 ? " 原" + (ws.uOrig / 10).toFixed(1) + "°C" : "") + " · " + ws.patched + "次";
      } else if (ws.pAct) {
        wSub = "PPS" + (ws.pOrig > 0 ? " 原" + (ws.pOrig / 10).toFixed(1) + "°C" : "") + " · " + ws.patched + "次";
      } else {
        wSub = ws.uOk && ws.pOk ? "UFCS/PPS 就绪" : ws.uOk ? "UFCS 就绪" : "PPS 就绪";
      }
      renderKvTwoLine($("warmState"), wMain, wSub);
    } else {
      var wIdleMain = isHt ? "高温恢复原厂" : "待机 (原厂)";
      var origT = ws.uOrig || ws.pOrig;
      var wIdleSub = origT > 0 ? "原值 " + (origT / 10).toFixed(1) + "°C · 改写 " + ws.patched : (ws.uOk && ws.pOk ? "UFCS/PPS 就绪" : ws.uOk ? "UFCS 就绪" : ws.pOk ? "PPS 就绪" : "就绪") + (ws.patched > 0 ? " · 改写 " + ws.patched : "");
      renderKvTwoLine($("warmState"), wIdleMain, wIdleSub);
    }
    var fs = parseFullStat(d);
    if (!hookLoaded) {
      renderKvTwoLine($("fullHookState"), "未加载", "");
    } else if (koDegraded) {
      renderKvTwoLine($("fullHookState"), "钩子已降级", "用户态控充");
    } else if (!fs.kprobeOk) {
      renderKvTwoLine($("fullHookState"), "未注册", "");
    } else {
      var fMain = d.FULL_HOOK === "1" ? "生效中" : isHt ? "高温暂关" : cfgFullOn ? "待接管启用" : "未启用";
      renderKvTwoLine($("fullHookState"), fMain, "已拦截 " + fs.blocked + " 次");
    }
    renderKvTwoLine($("ladderState"), koDegraded ? "钩子已降级" : ladderStateText(d, true), koDegraded ? "用户态控充 · 阶梯改写不可用" : hookLoaded ? "改写 " + (d.PUC_PATCHED || "0") + " · 跳过 " + (d.PUC_SKIPPED || "0") : "");
    var dropCnt = num(d.DROP_COUNT, 0);
    var maxRe = num(d.CFG_MAX_REENGAGE, 3);
    var dropSub = d.CTL_PHASE === "drop_latched" ? "已熔断（降温/5min 恢复）" : d.CTL_PHASE === "bus_drop" ? "掉 5V 释放中" : dropCnt > 0 ? "已触发重接管保护" : zwUp ? "本次会话正常" : "待机";
    renderKvTwoLine($("dropState"), dropCnt + " / " + maxRe + " 次", dropSub);
    renderDiagHookStates(d, hookLoaded);
    renderModuleStatus(d);
    renderProtoPreset(d);
    renderChargeLimitControls(d);
    renderTempSessionCard(d);
    renderNightModeControls(d);
    renderAppChargeControls(d);
    renderVolumeControls(d);
    renderZramControls(d);
    renderPps55w(d);
    renderPdWiredBoost(d);
    renderDisplayOc(d);
    livePush(d);
    liveRender();
    renderHealth(d);
    maybeRefreshReasonTimeline(d);
    var activeEl = document.activeElement;
    var chgPanel = $("tab-charging");
    var featPanel = $("tab-features");
    var editingTuning = !!(activeEl && activeEl.tagName === "INPUT" && (chgPanel && chgPanel.contains(activeEl) || featPanel && featPanel.contains(activeEl)));
    if (!state.dirty && !editingTuning) {
      fillTuningForm(d);
    }
    renderPresets(d);
    renderSubpageSummaries(d);
    if (typeof hooks.refreshPending === "function") {
      try {
        hooks.refreshPending(d);
      } catch (e) {}
    }
    if (typeof hooks.applyHomeLayout === "function") {
      try {
        hooks.applyHomeLayout(d);
      } catch (e) {}
    }
    if (state.subpage === "overview:battery_detail" && typeof hooks.renderBatteryDetail === "function") {
      try {
        hooks.renderBatteryDetail(d);
      } catch (e) {}
    }
    if (typeof window !== "undefined" && typeof window.__menghuaShellSync === "function") {
      try {
        window.__menghuaShellSync();
      } catch (e) {}
    }
  }
  function renderStatusFailure(msg) {
    state.statusFailed = true;
    state.statusErrorText = msg || "读取设备状态失败";
    state.statusLoadedOnce = true;
    if (document.documentElement && document.documentElement.classList) {
      document.documentElement.classList.remove("is-initial-loading");
    }
    var failSc = resolveOverviewScenario(null, { readFailed: true, lastProtection: state.lastProtection });
    var pill = $("phasePill");
    if (pill)
      pill.className = "status-pill " + (hasKsu() ? failSc.pillCls : "offline");
    var ptext = $("phaseText");
    if (ptext)
      ptext.textContent = hasKsu() ? failSc.pillText : "预览模式";
    if (hasKsu()) {
      if ($("heroPower"))
        $("heroPower").textContent = "—";
      if ($("heroKicker"))
        $("heroKicker").textContent = failSc.kicker;
      var clearIds = ["ibatVal", "tempVal", "targetVal", "thermalCeil", "socRingVal", "socChip", "protoChip", "hookChip", "svoocChip", "healthSoh", "healthCycle", "healthCutoff", "battSoh"];
      for (var ci = 0;ci < clearIds.length; ci++) {
        if ($(clearIds[ci]))
          $(clearIds[ci]).textContent = "—";
      }
    }
    var limitBar = $("chargeLimitBar");
    if (limitBar)
      limitBar.hidden = true;
    renderOtaAlert({});
    renderNotices({});
    markSubpageSummariesFailed();
    syncStatusErrorNotice(state.statusErrorText);
    return false;
  }
  async function loadStatus(force) {
    if (runtime.csvScrubbing)
      return;
    if (polling && !force)
      return;
    polling = true;
    var myStatusGen = ++statusGen;
    var startMutGen = runtime.mutationGen;
    try {
      var res = await execAsync(sh("status"));
      if (myStatusGen !== statusGen || startMutGen !== runtime.mutationGen)
        return;
      var kv = parseKV(res.out);
      if (isCmdOk(res, kv)) {
        renderStatus(kv);
        return true;
      } else {
        return renderStatusFailure(formatCmdError(res, kv, "读取设备状态失败"));
      }
    } catch (e) {
      return renderStatusFailure("状态读取异常");
    } finally {
      if (myStatusGen === statusGen)
        polling = false;
    }
  }
  function closeHealthSheet() {
    var layer = $("healthSheet");
    if (!layer || layer.hidden)
      return;
    if (layerBackRequestClose("healthSheet"))
      return;
    var sheet = layer.querySelector(".mx-sheet");
    if (sheet) {
      sheet.classList.remove("is-in");
      sheet.classList.add("is-out");
    }
    layer.classList.remove("is-open");
    setTimeout(function() {
      layer.hidden = true;
      if (sheet)
        sheet.classList.remove("is-out");
      popModalFocus(layer);
      syncScrollLock();
    }, 240);
  }

  // webroot-src/js/health-card.js
  var shareDataUrl = "";
  var shareBase64 = "";
  var shareBuilt = false;
  var latestHealthData = {};
  function pad24(n) {
    return n < 10 ? "0" + n : String(n);
  }
  function fmtDateCn(d) {
    d = d || new Date;
    return d.getFullYear() + "-" + pad24(d.getMonth() + 1) + "-" + pad24(d.getDate()) + " " + pad24(d.getHours()) + ":" + pad24(d.getMinutes());
  }
  function renderHealthBasis(d, failed) {
    var slot = document.querySelector('[data-slot="health-model-basis"]');
    if (!slot)
      return;
    if (failed) {
      slot.textContent = "";
      slot.hidden = true;
      return;
    }
    var c = computeHealthCredibility(d);
    slot.removeAttribute("hidden");
    slot.textContent = "";
    var card = document.createElement("div");
    card.className = "hb-card hb-card--" + c.gradeCls;
    var head = document.createElement("div");
    head.className = "hb-head";
    var badge = document.createElement("span");
    badge.className = "hb-grade hb-grade--" + c.gradeCls;
    badge.textContent = c.gradeText;
    head.appendChild(badge);
    var sum = document.createElement("span");
    sum.className = "hb-summary";
    sum.textContent = c.summary;
    head.appendChild(sum);
    card.appendChild(head);
    var chips = document.createElement("div");
    chips.className = "hb-chips";
    var all = c.basis.concat(c.limits);
    for (var i = 0;i < all.length; i++) {
      var chip = document.createElement("span");
      chip.className = "hb-chip hb-chip--" + all[i].tone;
      chip.textContent = all[i].text;
      chips.appendChild(chip);
    }
    if (chips.firstChild)
      card.appendChild(chips);
    var note = document.createElement("p");
    note.className = "hb-note";
    note.textContent = "口径说明：只读展示，多来源单独列示、不强取均值，也不预测剩余寿命。";
    card.appendChild(note);
    slot.appendChild(card);
  }
  function cssVar(name, fallback) {
    try {
      var v = getComputedStyle(document.documentElement).getPropertyValue(name);
      v = v ? String(v).trim() : "";
      return v || fallback;
    } catch (e) {
      return fallback;
    }
  }
  function isDarkTheme() {
    var root = document.documentElement;
    if (!root)
      return false;
    if (root.getAttribute("data-theme") === "dark")
      return true;
    if (root.classList && root.classList.contains("amoled-dark"))
      return true;
    return false;
  }
  function themePalette() {
    var dark = isDarkTheme();
    var preset = document.documentElement && document.documentElement.getAttribute("data-theme-preset") || "tempo_mint";
    var mint = preset === "tempo_mint";
    return {
      dark,
      bg: cssVar("--mx-bg", dark ? "#0d1117" : "#f5f7fa"),
      surface: cssVar("--mx-surface", dark ? "#161b22" : "#ffffff"),
      text: cssVar("--mx-text", dark ? "#f2f5f8" : "#12161c"),
      textSec: cssVar("--mx-text-sec", dark ? "#a9b3bf" : "#5b6672"),
      border: cssVar("--mx-border", dark ? "#2a323c" : "#e2e7ee"),
      primary: cssVar("--mx-primary", mint ? "#0ea8a6" : "#3482ff"),
      green: cssVar("--mx-green", "#12a150"),
      amber: cssVar("--mx-amber", "#d98b00"),
      danger: cssVar("--mx-red", "#d93a3a"),
      gradFrom: mint ? dark ? "#0b6b78" : "#0ea8a6" : dark ? "#1b3f86" : "#2f6fd0",
      gradTo: mint ? dark ? "#1d4f8a" : "#37d6c4" : dark ? "#2b5fae" : "#63a4ff"
    };
  }
  function roundRect(ctx, x, y, w, h, r) {
    var rr = Math.max(0, Math.min(r, w / 2, h / 2));
    ctx.beginPath();
    ctx.moveTo(x + rr, y);
    ctx.lineTo(x + w - rr, y);
    ctx.arcTo(x + w, y, x + w, y + rr, rr);
    ctx.lineTo(x + w, y + h - rr);
    ctx.arcTo(x + w, y + h, x + w - rr, y + h, rr);
    ctx.lineTo(x + rr, y + h);
    ctx.arcTo(x, y + h, x, y + h - rr, rr);
    ctx.lineTo(x, y + rr);
    ctx.arcTo(x, y, x + rr, y, rr);
    ctx.closePath();
  }
  function fontStr(size, weight) {
    return (weight || 500) + " " + size + 'px "Noto Sans SC", "HarmonyOS Sans SC", "Microsoft YaHei", "PingFang SC", sans-serif';
  }
  function clipText(ctx, text, maxWidth) {
    var s = String(text == null ? "" : text);
    if (ctx.measureText(s).width <= maxWidth)
      return s;
    var ell = "…";
    while (s.length > 1 && ctx.measureText(s + ell).width > maxWidth)
      s = s.slice(0, -1);
    return s + ell;
  }
  function buildHealthModel(d) {
    var th = formatTrueHealthSummary(d);
    var dispSohRaw = d.HEALTH_SOH && d.HEALTH_SOH !== "0" ? d.HEALTH_SOH : d.BATT_SOH && d.BATT_SOH !== "0" ? d.BATT_SOH : "";
    var coeffOk = d.BATT_TERM_COEFF_OK === "1";
    var rawSohNum = Number(d.BATT_RAW_SOH);
    var capped = d.BATT_RAW_SOH_CAPPED === "1";
    var dispSohNum = Number(dispSohRaw);
    var modelSoh = "暂不能估算";
    if (coeffOk && isFinite(rawSohNum) && rawSohNum > 0) {
      modelSoh = capped && isFinite(dispSohNum) && dispSohNum >= 100 ? rawSohNum.toFixed(1) + "%–100%" : rawSohNum.toFixed(1) + "%";
    }
    var cred = computeHealthCredibility(d);
    var dispFcc = d.HEALTH_FCC || d.BATT_FCC;
    return {
      th,
      cred,
      dispSoh: dispSohRaw ? dispSohRaw + "%" : "—",
      modelSoh,
      dispFcc: dispFcc ? dispFcc + " mAh" : "—",
      rawFcc: coeffOk ? th.rawFccText : "暂不能估算",
      designCap: th.designCapText,
      cycle: String(d.BATT_CYCLE || d.HEALTH_CYCLE || "").trim(),
      cells: th.cellsText,
      fvDec: th.fvDecText,
      qmax: th.qmaxText,
      csvTrend: th.csvTrendText,
      model: String(d.DEVICE_MODEL || "").trim()
    };
  }
  function buildTrendPoints() {
    var sessions = Array.isArray(state.csvSessionsCache) ? state.csvSessionsCache : [];
    var pts = buildBatteryHistorySeries(sessions, "all", "cap");
    if (!pts.length)
      return [];
    return pts.slice(Math.max(0, pts.length - 12));
  }
  function drawHealthShareCanvas(d, opts) {
    opts = opts || {};
    var model = buildHealthModel(d || {});
    var trend = buildTrendPoints();
    var pal = themePalette();
    var W = 720;
    var pad = 40;
    var innerW = W - pad * 2;
    var headerH = 132;
    var metaH = 54;
    var secA = 168;
    var secB = 150;
    var secC = 140;
    var secD = 150;
    var trendH = trend.length > 1 ? 176 : 96;
    var footH = 72;
    var gap = 16;
    var H = headerH + metaH + secA + secB + secC + secD + trendH + footH + gap * 6 + 24;
    var dpr = Math.min(2, Math.max(1, Number(window.devicePixelRatio) || 1));
    var canvas = document.createElement("canvas");
    canvas.width = Math.round(W * dpr);
    canvas.height = Math.round(H * dpr);
    canvas.style.width = W + "px";
    canvas.style.height = H + "px";
    var ctx = canvas.getContext("2d");
    if (!ctx)
      return canvas;
    ctx.scale(dpr, dpr);
    ctx.fillStyle = pal.bg;
    ctx.fillRect(0, 0, W, H);
    var grad = ctx.createLinearGradient(0, 0, W, headerH);
    grad.addColorStop(0, pal.gradFrom);
    grad.addColorStop(1, pal.gradTo);
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, W, headerH);
    ctx.fillStyle = "#ffffff";
    ctx.font = fontStr(34, 700);
    ctx.fillText("梦华萤律 · 电池体检", pad, 62);
    ctx.font = fontStr(17, 400);
    ctx.fillText("纯本机离线生成 · 只读数据", pad, 94);
    ctx.textAlign = "right";
    ctx.font = fontStr(15, 500);
    ctx.fillText(fmtDateCn(new Date), W - pad, 62);
    ctx.font = fontStr(15, 600);
    ctx.fillText(model.cred.gradeText, W - pad, 94);
    ctx.textAlign = "left";
    var y = headerH + 14;
    ctx.fillStyle = pal.textSec;
    ctx.font = fontStr(15, 500);
    var metaLine = (model.model ? "机型 " + model.model : "机型 —") + (model.cycle ? " · 循环 " + model.cycle + " 次" : "");
    ctx.fillText(clipText(ctx, metaLine, innerW), pad, y + 22);
    y += metaH + gap;
    function sectionBox(h, title) {
      roundRect(ctx, pad, y, innerW, h, 18);
      ctx.fillStyle = pal.surface;
      ctx.fill();
      ctx.lineWidth = 1;
      ctx.strokeStyle = pal.border;
      ctx.stroke();
      ctx.fillStyle = pal.text;
      ctx.font = fontStr(18, 700);
      ctx.fillText(title, pad + 20, y + 32);
    }
    function statPair(x, label, value, sub, accent) {
      ctx.fillStyle = pal.textSec;
      ctx.font = fontStr(14, 500);
      ctx.fillText(label, x, y + 66);
      ctx.fillStyle = accent || pal.text;
      ctx.font = fontStr(28, 700);
      ctx.fillText(clipText(ctx, value, innerW / 2 - 40), x, y + 104);
      if (sub) {
        ctx.fillStyle = pal.textSec;
        ctx.font = fontStr(13, 400);
        ctx.fillText(clipText(ctx, sub, innerW / 2 - 40), x, y + 128);
      }
    }
    sectionBox(secA, "健康度对照（表显 vs 模型反推）");
    statPair(pad + 20, "系统表显 SOH", model.dispSoh, model.cycle ? "已完成 " + model.cycle + " 次循环" : "系统电量计表显", pal.text);
    statPair(pad + innerW / 2 + 8, "模型反推 SOH", model.modelSoh, model.cred.capped ? "表显封顶 100% 呈下界区间" : "扣除设备树正向补偿", pal.primary);
    y += secA + gap;
    sectionBox(secB, "容量对照（设计 / 表显 FCC / 模型反推）");
    ctx.fillStyle = pal.textSec;
    ctx.font = fontStr(14, 500);
    ctx.fillText("设计容量", pad + 20, y + 66);
    ctx.fillText("表显满充 FCC", pad + 20, y + 96);
    ctx.fillText("模型反推 FCC", pad + 20, y + 126);
    ctx.fillStyle = pal.text;
    ctx.font = fontStr(15, 600);
    ctx.fillText(clipText(ctx, model.designCap, innerW - 200), pad + 150, y + 66);
    ctx.fillText(clipText(ctx, model.dispFcc, innerW - 200), pad + 150, y + 96);
    ctx.fillStyle = pal.primary;
    ctx.fillText(clipText(ctx, model.rawFcc, innerW - 200), pad + 150, y + 126);
    y += secB + gap;
    sectionBox(secC, "双电芯与浮充下调");
    ctx.fillStyle = pal.textSec;
    ctx.font = fontStr(14, 500);
    ctx.fillText("电芯电压", pad + 20, y + 66);
    ctx.fillText("浮充下调量 (FV_DEC)", pad + 20, y + 100);
    ctx.fillStyle = pal.text;
    ctx.font = fontStr(15, 600);
    ctx.fillText(clipText(ctx, model.cells, innerW - 220), pad + 190, y + 66);
    ctx.fillText(clipText(ctx, model.fvDec, innerW - 220), pad + 190, y + 100);
    y += secC + gap;
    sectionBox(secD, "交叉参考（独立口径，不取均值）");
    ctx.fillStyle = pal.textSec;
    ctx.font = fontStr(14, 500);
    ctx.fillText("电池化学容量 Qmax", pad + 20, y + 66);
    ctx.fillText("CSV 库仑积分", pad + 20, y + 102);
    ctx.fillStyle = pal.text;
    ctx.font = fontStr(15, 600);
    ctx.fillText(clipText(ctx, model.qmax, innerW - 220), pad + 200, y + 66);
    ctx.fillText(clipText(ctx, model.csvTrend, innerW - 220), pad + 200, y + 102);
    y += secD + gap;
    sectionBox(trendH, "历史趋势（有效会话估算容量）");
    if (trend.length > 1) {
      var chartX = pad + 24, chartY = y + 50, chartW = innerW - 48, chartH = trendH - 78;
      var vals = trend.map(function(p) {
        return p.value;
      });
      var mn = Math.min.apply(null, vals), mx = Math.max.apply(null, vals);
      if (mx - mn < 1) {
        mn -= 100;
        mx += 100;
      }
      ctx.strokeStyle = pal.border;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(chartX, chartY + chartH);
      ctx.lineTo(chartX + chartW, chartY + chartH);
      ctx.stroke();
      ctx.beginPath();
      for (var i = 0;i < trend.length; i++) {
        var px = chartX + chartW * i / (trend.length - 1);
        var py = chartY + chartH * (1 - (vals[i] - mn) / (mx - mn));
        if (i === 0)
          ctx.moveTo(px, py);
        else
          ctx.lineTo(px, py);
      }
      ctx.strokeStyle = pal.primary;
      ctx.lineWidth = 2.5;
      ctx.stroke();
      ctx.fillStyle = pal.textSec;
      ctx.font = fontStr(12, 500);
      ctx.fillText(trend[0].label, chartX, y + trendH - 12);
      ctx.textAlign = "right";
      ctx.fillText(trend[trend.length - 1].label, chartX + chartW, y + trendH - 12);
      ctx.textAlign = "left";
      ctx.fillText(Math.round(mn) + "–" + Math.round(mx) + " mAh", chartX, chartY - 6);
    } else {
      ctx.fillStyle = pal.textSec;
      ctx.font = fontStr(14, 500);
      ctx.fillText("暂无满足条件的有效会话样本", pad + 20, y + 66);
    }
    y += trendH + gap;
    ctx.fillStyle = pal.textSec;
    ctx.font = fontStr(13, 400);
    ctx.fillText("本图由梦华萤律在本机离线生成，仅作只读体检记录，不含序列号等隐私信息。", pad, y + 26);
    ctx.fillText("模型反推与 Qmax / CSV 库仑积分分列展示，不代表剩余寿命预测。", pad, y + 48);
    return canvas;
  }
  function downloadPng(dataUrl, filename) {
    try {
      var a = document.createElement("a");
      a.href = dataUrl;
      a.download = filename;
      a.rel = "noopener";
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      return true;
    } catch (e) {
      return false;
    }
  }
  function refreshShareButtons() {
    var dl = document.getElementById("healthShareDownloadBtn");
    if (dl)
      dl.disabled = !shareDataUrl;
    var nb = document.getElementById("healthShareNativeBtn");
    if (nb)
      nb.hidden = !getShellFeatures().shareImage;
  }
  function ensureShareBuilt() {
    var slot = document.querySelector('[data-slot="health-share-image"]');
    if (!slot)
      return null;
    slot.removeAttribute("hidden");
    if (shareBuilt && slot.firstChild)
      return slot;
    shareBuilt = true;
    slot.textContent = "";
    var card = document.createElement("div");
    card.className = "hs-card";
    var head = document.createElement("div");
    head.className = "hs-head";
    var title = document.createElement("b");
    title.textContent = "电池体检长图";
    head.appendChild(title);
    var sub = document.createElement("span");
    sub.className = "hs-sub";
    sub.textContent = "纯本机离屏绘制 720px 长图，可预览 / 下载 / 调起系统分享";
    head.appendChild(sub);
    card.appendChild(head);
    var row = document.createElement("div");
    row.className = "hs-actions";
    function mkBtn(id, label, cls) {
      var b = document.createElement("button");
      b.type = "button";
      b.id = id;
      b.className = "miuix-btn " + cls;
      b.textContent = label;
      row.appendChild(b);
      return b;
    }
    var genBtn = mkBtn("healthShareGenBtn", "生成并分享电池体检长图", "primary small");
    mkBtn("healthSharePreviewBtn", "轻预览", "neutral small");
    var dlBtn = mkBtn("healthShareDownloadBtn", "下载 PNG", "neutral small");
    dlBtn.disabled = true;
    var nativeBtn = mkBtn("healthShareNativeBtn", "系统分享", "tinted small");
    nativeBtn.hidden = true;
    card.appendChild(row);
    var tip = document.createElement("p");
    tip.className = "touch-tip";
    tip.id = "healthShareTip";
    tip.textContent = "尚未生成长图；生成后可在此预览或保存。";
    card.appendChild(tip);
    var prevWrap = document.createElement("div");
    prevWrap.className = "hs-preview";
    prevWrap.id = "healthSharePreview";
    prevWrap.hidden = true;
    var img = document.createElement("img");
    img.id = "healthShareImg";
    img.alt = "电池体检长图预览";
    prevWrap.appendChild(img);
    card.appendChild(prevWrap);
    slot.appendChild(card);
    function generate() {
      if (state.statusFailed) {
        toast("状态读取失败，请先刷新后再生成体检长图");
        return null;
      }
      var data = state.status || latestHealthData || {};
      var canvas = drawHealthShareCanvas(data, {});
      try {
        shareDataUrl = canvas.toDataURL("image/png");
        shareBase64 = shareDataUrl.replace(/^data:image\/png;base64,/, "");
      } catch (e) {
        shareDataUrl = "";
        shareBase64 = "";
        toast("本机 WebView 不支持导出 PNG，无法生成长图");
        return null;
      }
      if (img)
        img.src = shareDataUrl;
      prevWrap.hidden = false;
      refreshShareButtons();
      tip.textContent = "长图已生成（" + healthShareFilename() + "）";
      return { dataUrl: shareDataUrl, b64: shareBase64, filename: healthShareFilename() };
    }
    function doShare(gen) {
      if (!gen)
        return;
      if (getShellFeatures().shareImage) {
        var r = shareShellImageBase64(gen.b64, gen.filename, "梦华萤律 · 电池体检");
        if (r === "ok") {
          toast("已唤起系统分享面板");
          return;
        }
        toast("系统分享不可用，已改为下载 PNG");
        downloadPng(gen.dataUrl, gen.filename);
        return;
      }
      if (downloadPng(gen.dataUrl, gen.filename))
        toast("已保存体检长图到下载目录");
      else
        toast("当前环境不支持保存图片，请长按预览图另存");
    }
    genBtn.addEventListener("click", function() {
      var gen = generate();
      if (gen)
        doShare(gen);
    });
    var prevBtn = document.getElementById("healthSharePreviewBtn");
    if (prevBtn)
      prevBtn.addEventListener("click", function() {
        generate();
      });
    dlBtn.addEventListener("click", function() {
      if (!shareDataUrl)
        return;
      if (downloadPng(shareDataUrl, healthShareFilename()))
        toast("已保存体检长图到下载目录");
      else
        toast("当前环境不支持保存图片，请长按预览图另存");
    });
    nativeBtn.addEventListener("click", function() {
      if (!shareBase64)
        return;
      var r = shareShellImageBase64(shareBase64, healthShareFilename(), "梦华萤律 · 电池体检");
      if (r === "ok")
        toast("已唤起系统分享面板");
      else {
        toast("系统分享不可用，已改为下载 PNG");
        downloadPng(shareDataUrl, healthShareFilename());
      }
    });
    refreshShareButtons();
    return slot;
  }
  function renderHealthShareArea(d, failed) {
    var slot = document.querySelector('[data-slot="health-share-image"]');
    if (!slot)
      return;
    if (failed) {
      slot.textContent = "";
      slot.hidden = true;
      shareBuilt = false;
      shareDataUrl = "";
      shareBase64 = "";
      return;
    }
    latestHealthData = d || {};
    ensureShareBuilt();
    refreshShareButtons();
  }

  // webroot-src/js/battery-detail.js
  var SVG_NS4 = "http://www.w3.org/2000/svg";
  var bdCsvLoadPromise = null;
  var bdCsvListSynced = false;
  function svgEl(tag, attrs, text) {
    var el = document.createElementNS(SVG_NS4, tag);
    if (attrs) {
      for (var k in attrs) {
        if (Object.prototype.hasOwnProperty.call(attrs, k))
          el.setAttribute(k, String(attrs[k]));
      }
    }
    if (text !== undefined && text !== null)
      el.textContent = String(text);
    return el;
  }
  function setText(id, val) {
    var el = $(id);
    if (!el)
      return;
    el.textContent = val === "" || val === undefined || val === null ? "—" : String(val);
  }
  function copyPlainText(text, okMsg) {
    if (!text)
      return;
    var fallback = function() {
      try {
        var ta = document.createElement("textarea");
        ta.value = text;
        ta.style.position = "fixed";
        ta.style.opacity = "0";
        document.body.appendChild(ta);
        ta.select();
        var ok = document.execCommand("copy");
        document.body.removeChild(ta);
        toast(ok ? okMsg || "已复制" : "复制失败，请手动长按复制");
      } catch (e) {
        toast("复制失败，请手动长按复制");
      }
    };
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(function() {
          toast(okMsg || "已复制");
        }, fallback);
        return;
      }
    } catch (e) {}
    fallback();
  }
  function renderTrendChart() {
    var svg = $("bdTrendSvg");
    var emptyEl = $("bdTrendEmpty");
    var metaEl = $("bdTrendMeta");
    if (!svg)
      return;
    while (svg.firstChild)
      svg.removeChild(svg.firstChild);
    var range = state.batteryTrendRange || "30d";
    var metric = state.batteryTrendMetric || "cap";
    var sessions = Array.isArray(state.csvSessionsCache) ? state.csvSessionsCache : [];
    var pts = buildBatteryHistorySeries(sessions, range, metric);
    var rangeLabel = range === "30d" ? "近 30 天" : range === "90d" ? "近 90 天" : "全部记录";
    var unit = metric === "temp" ? "°C" : metric === "vbat" ? "V" : "mAh";
    var metricLabel = metric === "temp" ? "峰值温度" : metric === "vbat" ? "峰值电压" : "估算容量";
    if (!pts.length) {
      svg.setAttribute("hidden", "");
      if (emptyEl) {
        emptyEl.hidden = false;
        emptyEl.textContent = "暂无可比较的记录（" + rangeLabel + " · " + metricLabel + "）";
      }
      if (metaEl)
        metaEl.textContent = "完成有效完整充电会话后，将自动沉淀可对比的历史样本。";
      return;
    }
    svg.removeAttribute("hidden");
    if (emptyEl)
      emptyEl.hidden = true;
    var W = 320, H = 112, padL = 38, padR = 12, padT = 14, padB = 22;
    var plotW = W - padL - padR;
    var plotH = H - padT - padB;
    var vals = pts.map(function(p) {
      return p.value;
    });
    var minV = Math.min.apply(null, vals);
    var maxV = Math.max.apply(null, vals);
    if (Math.abs(maxV - minV) < 0.000001) {
      minV = Math.max(0, minV - (metric === "vbat" ? 0.1 : metric === "temp" ? 2 : 100));
      maxV = maxV + (metric === "vbat" ? 0.1 : metric === "temp" ? 2 : 100);
    }
    var span = maxV - minV;
    var fmtTick = function(v) {
      return metric === "vbat" ? v.toFixed(2) : metric === "temp" ? v.toFixed(1) : String(Math.round(v));
    };
    svg.appendChild(svgEl("line", { x1: padL, y1: padT, x2: W - padR, y2: padT, stroke: "var(--mx-border)", "stroke-dasharray": "3 3" }));
    svg.appendChild(svgEl("line", { x1: padL, y1: H - padB, x2: W - padR, y2: H - padB, stroke: "var(--mx-border)" }));
    svg.appendChild(svgEl("text", { x: padL - 4, y: padT + 4, "text-anchor": "end", fill: "var(--mx-text-muted)", "font-size": 9 }, fmtTick(maxV)));
    svg.appendChild(svgEl("text", { x: padL - 4, y: H - padB, "text-anchor": "end", fill: "var(--mx-text-muted)", "font-size": 9 }, fmtTick(minV)));
    var color = metric === "temp" ? "var(--mx-amber)" : metric === "vbat" ? "var(--mx-green)" : "var(--mx-primary)";
    var coords = [];
    for (var i = 0;i < pts.length; i++) {
      var x = pts.length === 1 ? padL + plotW / 2 : padL + plotW * i / (pts.length - 1);
      var y = padT + plotH * (1 - (pts[i].value - minV) / span);
      coords.push([x, y, pts[i]]);
    }
    if (coords.length > 1) {
      var dStr = "M " + coords.map(function(c) {
        return c[0].toFixed(1) + " " + c[1].toFixed(1);
      }).join(" L ");
      svg.appendChild(svgEl("path", { d: dStr, fill: "none", stroke: color, "stroke-width": 2.2, "stroke-linecap": "round", "stroke-linejoin": "round" }));
    }
    for (var j = 0;j < coords.length; j++) {
      svg.appendChild(svgEl("circle", { cx: coords[j][0].toFixed(1), cy: coords[j][1].toFixed(1), r: 3.2, fill: color }));
    }
    svg.appendChild(svgEl("text", { x: padL, y: H - 5, "text-anchor": "start", fill: "var(--mx-text-muted)", "font-size": 9 }, pts[0].label));
    if (pts.length > 1) {
      svg.appendChild(svgEl("text", { x: W - padR, y: H - 5, "text-anchor": "end", fill: "var(--mx-text-muted)", "font-size": 9 }, pts[pts.length - 1].label));
    }
    var latest = pts[pts.length - 1];
    if (metaEl) {
      metaEl.textContent = rangeLabel + "共 " + pts.length + " 份样本 · 最新 " + fmtTick(latest.value) + " " + unit + "（范围 " + fmtTick(Math.min.apply(null, vals)) + "–" + fmtTick(Math.max.apply(null, vals)) + " " + unit + "）";
    }
  }
  function syncBdErrorNotice(failed) {
    var view = document.querySelector('.subpage-view[data-subpage="overview:battery_detail"]');
    if (!view)
      return;
    var old = view.querySelector('[data-load-err-for="battery"]');
    if (!failed) {
      if (old && old.parentNode)
        old.parentNode.removeChild(old);
      return;
    }
    if (old)
      return;
    var notice = createInlineNotice("warn", "设备状态读取失败，电池实时详情暂不可用（旧读数已隐藏，恢复后自动刷新）", {
      label: "重试",
      onClick: function() {
        if (typeof hooks.loadStatus === "function")
          hooks.loadStatus(true);
      }
    });
    notice.setAttribute("data-load-err-for", "battery");
    view.insertBefore(notice, view.firstChild);
  }
  function ensureBdSessionsLoaded() {
    if (Array.isArray(state.csvSessionsCache) && state.csvSessionsCache.length > 0 || bdCsvListSynced) {
      return Promise.resolve(true);
    }
    if (bdCsvLoadPromise)
      return bdCsvLoadPromise;
    bdCsvLoadPromise = execAsync(sh("diag"), 15000).then(function(res) {
      var kv = parseKV(res && res.out);
      if (!isCmdOk(res, kv))
        return false;
      var headLines = String(res && res.out || "").split(/\r?\n---BEGIN---(?:\r?\n|$)/)[0].split(/\r?\n/);
      state.csvSessionsCache = parseCsvSessionLines(headLines);
      bdCsvListSynced = true;
      if (state.subpage === "overview:battery_detail") {
        renderBatteryDetail(state.statusFailed ? {} : state.status || {});
      }
      return true;
    }, function() {
      return false;
    }).then(function(ok) {
      bdCsvLoadPromise = null;
      return ok;
    });
    return bdCsvLoadPromise;
  }
  function renderBatteryDetail(d) {
    var failed = !!state.statusFailed;
    d = failed ? {} : d || state.status || {};
    syncBdErrorNotice(failed);
    var th = formatTrueHealthSummary(d);
    var dispSohRaw = d.HEALTH_SOH && d.HEALTH_SOH !== "0" ? d.HEALTH_SOH : d.BATT_SOH && d.BATT_SOH !== "0" ? d.BATT_SOH : "";
    var dispSohNum = Number(dispSohRaw);
    var coeffOk = d.BATT_TERM_COEFF_OK === "1";
    var rawSohNum = Number(d.BATT_RAW_SOH);
    var capped = d.BATT_RAW_SOH_CAPPED === "1";
    setText("bdDispSoh", dispSohRaw ? dispSohRaw + "%" : "—");
    var cycleTxt = String(d.BATT_CYCLE || d.HEALTH_CYCLE || "").trim();
    setText("bdDispSohSub", cycleTxt ? "已完成 " + cycleTxt + " 次循环" : "系统电量计表显值");
    if (coeffOk && isFinite(rawSohNum) && rawSohNum > 0) {
      if (capped && isFinite(dispSohNum) && dispSohNum >= 100) {
        setText("bdModelSoh", rawSohNum.toFixed(1) + "%–100%");
        setText("bdModelSohSub", "系统表显已封顶 100%，呈下界估算区间");
      } else {
        setText("bdModelSoh", rawSohNum.toFixed(1) + "%");
        var sohOff = Number(d.BATT_TERM_SOH_OFFSET);
        setText("bdModelSohSub", isFinite(sohOff) && sohOff !== 0 ? "已扣除表显正向补偿 " + (sohOff > 0 ? "+" : "") + Math.round(sohOff) + "%" : "当前档位无补偿偏移，与表显一致");
      }
    } else {
      setText("bdModelSoh", "暂不能估算");
      setText("bdModelSohSub", "当前设备未匹配设备树补偿表或读数不完整");
    }
    setText("bdDesignCap", th.designCapText);
    var dispFcc = d.HEALTH_FCC || d.BATT_FCC || "";
    setText("bdDispFcc", dispFcc ? dispFcc + " mAh" : "—");
    setText("bdRawFcc", coeffOk ? th.rawFccText : "暂不能估算");
    var deltaTxt = "—";
    var dispFccNum = Number(dispFcc);
    var rawFccNum = Number(d.BATT_RAW_FCC);
    if (coeffOk && d.BATT_FCC_ACTUAL_DELTA !== undefined && d.BATT_FCC_ACTUAL_DELTA !== "" && isFinite(Number(d.BATT_FCC_ACTUAL_DELTA))) {
      var dn = Math.round(Number(d.BATT_FCC_ACTUAL_DELTA));
      deltaTxt = (dn > 0 ? "+" : "") + dn + " mAh";
    } else if (coeffOk && isFinite(dispFccNum) && dispFccNum > 0 && isFinite(rawFccNum) && rawFccNum > 0) {
      var diffFcc = Math.round(dispFccNum - rawFccNum);
      deltaTxt = (diffFcc > 0 ? "+" : "") + diffFcc + " mAh";
    }
    setText("bdActualDelta", deltaTxt);
    setText("bdModelBasisText", th.explainText);
    var coeffStr = [];
    if (d.BATT_TERM_SOH_OFFSET !== undefined && d.BATT_TERM_SOH_OFFSET !== "")
      coeffStr.push("SOH 静态系数 " + d.BATT_TERM_SOH_OFFSET + "%");
    if (d.BATT_TERM_FCC_OFFSET !== undefined && d.BATT_TERM_FCC_OFFSET !== "")
      coeffStr.push("FCC 静态系数 " + d.BATT_TERM_FCC_OFFSET + " mAh");
    if (d.BATT_TERM_VBAT_UV && num(d.BATT_TERM_VBAT_UV, 0) > 0)
      coeffStr.push("对应截止电压 " + Math.round(num(d.BATT_TERM_VBAT_UV, 0) / 1000) + " mV");
    setText("bdStaticCoeffLine", coeffStr.length ? coeffStr.join(" · ") : "未读取到设备树静态系数档位");
    var sampleTime = state.lastStatusAt ? formatClockHm(state.lastStatusAt) : "—";
    setText("bdQmaxVal", th.qmaxText);
    setText("bdQmaxMeta", th.qmaxText !== "—" ? "电量计化学容量 · 采样 " + sampleTime : "当前内核未暴露 Qmax 节点");
    setText("bdCsvRefVal", th.csvTrendText);
    var estSamples = Math.round(num(d.CSV_EST_SAMPLES, 0));
    setText("bdCsvRefMeta", estSamples > 0 ? "基于近 " + estSamples + " 份有效满充会话库仑积分（与 Qmax 独立参考，不强取均值）" : "暂无满足 ΔSOC ≥ 20% 的有效历史充电会话");
    var isSingle = Number(d.CELL_SERIES) === 1;
    setText("bdCellsTitle", isSingle ? "电池电压与浮充下调" : "双电芯电压与浮充下调");
    setText("bdCell1Label", isSingle ? "电芯电压" : "电芯一电压");
    var cell2Box = $("bdCell2Cell");
    var cellDiffBox = $("bdCellDiffCell");
    if (cell2Box)
      cell2Box.hidden = isSingle;
    if (cellDiffBox)
      cellDiffBox.hidden = isSingle;
    var c1 = Number(d.CELL1_MV);
    var c2 = Number(d.CELL2_MV);
    var hasC1 = d.CELL1_MV !== undefined && d.CELL1_MV !== "" && isFinite(c1) && c1 > 0;
    var hasC2 = d.CELL2_MV !== undefined && d.CELL2_MV !== "" && isFinite(c2) && c2 > 0;
    setText("bdCell1", hasC1 ? Math.round(c1) + " mV" : "—");
    setText("bdCell2", hasC2 ? Math.round(c2) + " mV" : "—");
    if (hasC1 && hasC2) {
      var diffMv = d.CELL_DIFF_MV !== undefined && d.CELL_DIFF_MV !== "" && isFinite(Number(d.CELL_DIFF_MV)) ? Math.round(Number(d.CELL_DIFF_MV)) : Math.abs(Math.round(c1 - c2));
      setText("bdCellDiff", diffMv + " mV（实时读数）");
    } else {
      setText("bdCellDiff", "暂无压差");
    }
    setText("bdFvDec", th.fvDecText);
    setText("bdRmVal", d.HEALTH_RM ? d.HEALTH_RM + " mAh" : d.BATT_RM ? d.BATT_RM + " mAh" : "—");
    var cutView = resolveShutdownView(d);
    setText("bdCutoffVal", cutView.on ? cutView.mv + " mV（" + (cutView.real ? "实读" : "配置目标") + (cutView.mismatch ? " · 目标 " + cutView.cfgMv : "") + "）" : cutView.real ? "未强制（实读 " + cutView.mv + " mV）" : "未强制");
    setText("bdManuVal", d.HEALTH_MANU || "—");
    renderTrendChart();
    var report = formatHealthTextReport(d, state.csvSessionsCache, state.lastStatusAt);
    setText("bdSummaryPreview", report.text);
    var copyBtn = $("bdCopySummaryBtn");
    if (copyBtn)
      copyBtn.disabled = failed || !report.ready;
    renderHealthBasis(d, failed);
    renderHealthShareArea(d, failed);
  }
  function openBatteryDetail(triggerEl) {
    state.subpageReturnEl = triggerEl || document.activeElement || null;
    renderBatteryDetail(state.statusFailed ? {} : state.status || {});
    openSubpage("overview:battery_detail");
    ensureBdSessionsLoaded();
  }
  function bindBatteryDetail() {
    var rangeBtns = document.querySelectorAll("[data-bd-range]");
    for (var i = 0;i < rangeBtns.length; i++) {
      rangeBtns[i].addEventListener("click", function() {
        var r = this.getAttribute("data-bd-range") || "30d";
        state.batteryTrendRange = r;
        for (var k = 0;k < rangeBtns.length; k++) {
          var on = rangeBtns[k].getAttribute("data-bd-range") === r;
          rangeBtns[k].classList.toggle("active", on);
          rangeBtns[k].setAttribute("aria-pressed", on ? "true" : "false");
        }
        renderTrendChart();
      });
    }
    var metricBtns = document.querySelectorAll("[data-bd-metric]");
    for (var j = 0;j < metricBtns.length; j++) {
      metricBtns[j].addEventListener("click", function() {
        var m = this.getAttribute("data-bd-metric") || "cap";
        state.batteryTrendMetric = m;
        for (var k2 = 0;k2 < metricBtns.length; k2++) {
          var on2 = metricBtns[k2].getAttribute("data-bd-metric") === m;
          metricBtns[k2].classList.toggle("active", on2);
          metricBtns[k2].setAttribute("aria-pressed", on2 ? "true" : "false");
        }
        renderTrendChart();
      });
    }
    onEl("bdCopySummaryBtn", "click", function() {
      if (state.statusFailed) {
        toast("状态读取失败，请先刷新后再生成摘要");
        return;
      }
      var report = formatHealthTextReport(state.status || {}, state.csvSessionsCache, state.lastStatusAt);
      if (!report.ready) {
        toast("缺少必要读数，暂不复制估算摘要");
        return;
      }
      copyPlainText(report.text, "已复制本地电池健康摘要");
    });
  }

  // webroot-src/js/wallpaper.js
  var WP_BLUR_KEY = "mht_wp_blur";
  var WP_SCRIM_KEY = "mht_wp_scrim";
  var WP_CARD_ALPHA_KEY = "mht_wp_card_alpha";
  var WP_GLASS_KEY = "mht_wp_glass";
  var WP_AMOLED_KEY = "mht_amoled_dark";
  var WP_PROG_BLUR_KEY = "mht_prog_blur";
  var WP_HI_CONTRAST_KEY = "mht_wp_hi_contrast";
  var HERO_STYLE_KEY = "mht_hero_style";
  var HERO_SCRIM_KEY = "mht_hero_scrim";
  var MAX_SIDE = 1440;
  var HERO_MAX_SIDE = 1080;
  var TARGET_B64_MAX = 690 * 1024;
  var CHUNK_LEN = 48 * 1024;
  var wpState = {
    exists: false,
    mtime: 0,
    heroExists: false,
    heroMtime: 0,
    blur: 4,
    scrim: 28,
    cardAlpha: 62,
    glass: true,
    amoled: false,
    progBlur: true,
    highContrast: false,
    heroStyle: "classic",
    heroScrim: 42,
    section: "color",
    uploading: false
  };
  function cropUiZoom() {
    var z = parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom"));
    return isFinite(z) && z > 0 ? z : 1;
  }
  var cropState = {
    open: false,
    slot: "bg",
    img: null,
    ratio: 9 / 19.5,
    frameW: 220,
    frameH: 460,
    baseScale: 1,
    zoom: 1,
    offsetX: 0,
    offsetY: 0,
    dragging: false,
    pinching: false,
    lastX: 0,
    lastY: 0,
    pinchDist: 0,
    pinchZoom: 1
  };
  function clampInt(v, lo, hi, def) {
    var n = parseInt(v, 10);
    if (!isFinite(n))
      return def;
    return Math.max(lo, Math.min(hi, n));
  }
  function syncRangeFill(input) {
    if (!input)
      return;
    var mn = Number(input.min || 0);
    var mx = Number(input.max || 100);
    var val = Number(input.value || 0);
    var ratio = mx > mn ? (val - mn) / (mx - mn) : 0;
    ratio = Math.max(0, Math.min(1, ratio));
    var ratioStr = ratio.toFixed(4);
    input.style.setProperty("--range-ratio", ratioStr);
    if (input.parentElement && input.parentElement.classList && input.parentElement.classList.contains("wp-range-wrap")) {
      input.parentElement.style.setProperty("--range-ratio", ratioStr);
    }
  }
  function setBgUrl(elId, url) {
    var el = $(elId);
    if (!el)
      return;
    el.style.backgroundImage = url ? 'url("' + url + '")' : "";
  }
  function syncAppearanceSummary() {
    var root = document.documentElement;
    var style = root.getAttribute("data-ui-style") === "material" ? "Material 3" : "MIUIX";
    var th = root.getAttribute("data-theme");
    var thText = th === "dark" ? wpState.amoled ? "纯黑" : "暗色" : th === "light" ? "亮色" : wpState.amoled ? "跟随 · 纯黑" : "跟随系统";
    var extras = [];
    if (wpState.exists)
      extras.push("壁纸");
    if (wpState.heroExists)
      extras.push("状态卡图");
    var summary = style + " · " + thText + (extras.length ? " · " + extras.join("+") : "");
    var dirVal = $("dirSettingsAppearanceVal");
    if (dirVal) {
      dirVal.textContent = summary;
      dirVal.classList.remove("is-ok", "is-warn", "is-muted");
      if (wpState.exists || wpState.heroExists)
        dirVal.classList.add("is-ok");
    }
    var prevTitle = $("themePreviewTitle");
    if (prevTitle)
      prevTitle.textContent = "预览 · " + style;
    var prevSub = $("themePreviewSub");
    if (prevSub)
      prevSub.textContent = thText + (wpState.exists ? " · 卡片 " + wpState.cardAlpha + "%" : " · 默认底色");
  }
  function applyVisualVars() {
    var root = document.documentElement;
    var subPct = wpState.highContrast ? Math.max(54, Math.round(wpState.cardAlpha * 0.78)) : Math.max(18, Math.round(wpState.cardAlpha * 0.56));
    var navPct = Math.min(88, Math.max(42, wpState.cardAlpha + 8));
    root.style.setProperty("--wp-blur", wpState.blur + "px");
    root.style.setProperty("--wp-scrim", (wpState.scrim / 100).toFixed(2));
    root.style.setProperty("--wp-card-pct", wpState.cardAlpha + "%");
    root.style.setProperty("--wp-sub-pct", subPct + "%");
    root.style.setProperty("--wp-nav-pct", navPct + "%");
    root.style.setProperty("--hero-scrim", (wpState.heroScrim / 100).toFixed(2));
    root.classList.toggle("has-wallpaper", !!wpState.exists);
    root.classList.toggle("wp-glass", !!wpState.exists && !!wpState.glass);
    syncNativeSystemBars();
    root.classList.toggle("prog-blur", !!wpState.progBlur);
    root.classList.toggle("wp-high-contrast", !!wpState.exists && !!wpState.highContrast);
    root.classList.toggle("has-hero-bg", !!wpState.heroExists);
    root.classList.toggle("hero-immersive", !!wpState.heroExists && wpState.heroStyle === "immersive");
    var layer = $("wpLayer");
    if (layer)
      layer.hidden = !wpState.exists;
    var heroBg = $("heroBgLayer");
    if (heroBg)
      heroBg.hidden = !wpState.heroExists;
    var blurIn = $("wpBlurRange");
    if (blurIn) {
      if (blurIn.value !== String(wpState.blur))
        blurIn.value = String(wpState.blur);
      syncRangeFill(blurIn);
    }
    if ($("wpBlurVal"))
      $("wpBlurVal").textContent = wpState.blur + "px";
    var scrimIn = $("wpScrimRange");
    if (scrimIn) {
      if (scrimIn.value !== String(wpState.scrim))
        scrimIn.value = String(wpState.scrim);
      syncRangeFill(scrimIn);
    }
    if ($("wpScrimVal"))
      $("wpScrimVal").textContent = wpState.scrim + "%";
    var alphaIn = $("wpCardAlphaRange");
    if (alphaIn) {
      if (alphaIn.value !== String(wpState.cardAlpha))
        alphaIn.value = String(wpState.cardAlpha);
      syncRangeFill(alphaIn);
    }
    if ($("wpCardAlphaVal"))
      $("wpCardAlphaVal").textContent = wpState.cardAlpha + "%";
    var heroScrimIn = $("heroScrimRange");
    if (heroScrimIn) {
      if (heroScrimIn.value !== String(wpState.heroScrim))
        heroScrimIn.value = String(wpState.heroScrim);
      syncRangeFill(heroScrimIn);
    }
    if ($("heroScrimVal"))
      $("heroScrimVal").textContent = wpState.heroScrim + "%";
    setSwitch("wpGlassSwitch", wpState.glass);
    setSwitch("progBlurSwitch", wpState.progBlur);
    setSwitch("wpHighContrastSwitch", wpState.highContrast);
    var clearBtn = $("wpClearBtn");
    if (clearBtn)
      clearBtn.disabled = !wpState.exists || wpState.uploading;
    var sysBtn = $("wpUseSysBtn");
    if (sysBtn)
      sysBtn.disabled = wpState.uploading;
    var optsBox = $("wpAdjustBlock");
    if (optsBox)
      optsBox.hidden = !wpState.exists;
    var heroClearBtn = $("heroBgClearBtn");
    if (heroClearBtn)
      heroClearBtn.disabled = !wpState.heroExists || wpState.uploading;
    var heroSysBtn = $("heroBgUseSysBtn");
    if (heroSysBtn)
      heroSysBtn.disabled = wpState.uploading;
    var heroOptsBox = $("heroBgAdjustBlock");
    if (heroOptsBox)
      heroOptsBox.hidden = !wpState.heroExists;
    var hBtns = document.querySelectorAll("[data-hero-style]");
    for (var i = 0;i < hBtns.length; i++) {
      var on = hBtns[i].getAttribute("data-hero-style") === wpState.heroStyle;
      hBtns[i].classList.toggle("active", on);
      hBtns[i].setAttribute("aria-pressed", on ? "true" : "false");
    }
    var wpUrl = wpState.exists ? "custom_wallpaper.jpg?v=" + wpState.mtime : "";
    var heroUrl = wpState.heroExists ? "custom_hero_bg.jpg?v=" + wpState.heroMtime : "";
    setBgUrl("wpLayerImg", wpUrl);
    setBgUrl("miniPhoneBg", wpUrl);
    setBgUrl("heroBgImg", heroUrl);
    setBgUrl("miniPhoneHero", heroUrl);
    syncAppearanceSummary();
  }
  var THEME_SECTIONS = ["color", "bg", "hero", "gesture", "detail", "combo"];
  function setThemeSection(sec) {
    wpState.section = THEME_SECTIONS.indexOf(sec) >= 0 ? sec : "color";
    var pills = document.querySelectorAll("[data-theme-sec]");
    for (var i = 0;i < pills.length; i++) {
      var on = pills[i].getAttribute("data-theme-sec") === wpState.section;
      pills[i].classList.toggle("active", on);
      pills[i].setAttribute("aria-selected", on ? "true" : "false");
    }
    var panes = document.querySelectorAll("[data-theme-pane]");
    for (var j = 0;j < panes.length; j++) {
      panes[j].hidden = panes[j].getAttribute("data-theme-pane") !== wpState.section;
    }
  }
  function getTargetAspect(slot) {
    if (slot === "hero") {
      var card = document.querySelector(".hero-card");
      if (card && card.clientWidth > 120 && card.clientHeight > 80) {
        return Math.max(1, Math.min(2.2, card.clientWidth / card.clientHeight));
      }
      return 1.48;
    }
    var vw = window.innerWidth || 390;
    var vh = window.innerHeight || 850;
    return Math.max(0.36, Math.min(0.85, vw / vh));
  }
  function clampCropOffset() {
    if (!cropState.img)
      return;
    var scale = cropState.baseScale * cropState.zoom;
    var drawW = cropState.img.naturalWidth * scale;
    var drawH = cropState.img.naturalHeight * scale;
    var maxX = Math.max(0, (drawW - cropState.frameW) / 2);
    var maxY = Math.max(0, (drawH - cropState.frameH) / 2);
    cropState.offsetX = Math.max(-maxX, Math.min(maxX, cropState.offsetX));
    cropState.offsetY = Math.max(-maxY, Math.min(maxY, cropState.offsetY));
  }
  function renderCropCanvas() {
    var canvas = $("cropCanvas");
    if (!canvas || !cropState.img)
      return;
    var dpr = Math.min(2, window.devicePixelRatio || 1);
    var w = Math.round(cropState.frameW);
    var h = Math.round(cropState.frameH);
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
      canvas.style.width = w + "px";
      canvas.style.height = h + "px";
    }
    var ctx = canvas.getContext("2d");
    if (!ctx)
      return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    clampCropOffset();
    var scale = cropState.baseScale * cropState.zoom;
    var drawW = cropState.img.naturalWidth * scale;
    var drawH = cropState.img.naturalHeight * scale;
    var x = (w - drawW) / 2 + cropState.offsetX;
    var y = (h - drawH) / 2 + cropState.offsetY;
    ctx.drawImage(cropState.img, x, y, drawW, drawH);
    ctx.strokeStyle = "rgba(255, 255, 255, 0.34)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(w / 3, 0);
    ctx.lineTo(w / 3, h);
    ctx.moveTo(w * 2 / 3, 0);
    ctx.lineTo(w * 2 / 3, h);
    ctx.moveTo(0, h / 3);
    ctx.lineTo(w, h / 3);
    ctx.moveTo(0, h * 2 / 3);
    ctx.lineTo(w, h * 2 / 3);
    ctx.stroke();
    var zoomIn = $("cropZoomRange");
    if (zoomIn) {
      var zVal = Math.round(cropState.zoom * 100);
      if (zoomIn.value !== String(zVal))
        zoomIn.value = String(zVal);
      syncRangeFill(zoomIn);
    }
    if ($("cropZoomVal"))
      $("cropZoomVal").textContent = cropState.zoom.toFixed(2) + "x";
  }
  function layoutCropFrame() {
    var stage = $("cropStage");
    var maxW = Math.min(300, Math.max(200, (stage && stage.clientWidth || window.innerWidth - 64) - 16));
    var maxH = Math.min(390, Math.max(210, Math.round((window.innerHeight || 780) * 0.48)));
    var ratio = cropState.ratio;
    var fw = maxW;
    var fh = fw / ratio;
    if (fh > maxH) {
      fh = maxH;
      fw = fh * ratio;
    }
    cropState.frameW = Math.max(120, Math.round(fw));
    cropState.frameH = Math.max(120, Math.round(fh));
    if (cropState.img) {
      var iw = cropState.img.naturalWidth || 1;
      var ih = cropState.img.naturalHeight || 1;
      cropState.baseScale = Math.max(cropState.frameW / iw, cropState.frameH / ih);
    }
  }
  function closeCropModal() {
    var layer = $("cropModal");
    if (!layer || layer.hidden)
      return;
    if (layerBackRequestClose("cropModal"))
      return;
    cropState.open = false;
    cropState.img = null;
    cropState.dragging = false;
    cropState.pinching = false;
    layer.hidden = true;
    popModalFocus(layer);
    syncScrollLock();
  }
  function openCropperWithImage(img, slot) {
    if (!(img && img.naturalWidth > 0 && img.naturalHeight > 0)) {
      toast("图片尺寸无效");
      return;
    }
    cropState.slot = slot === "hero" ? "hero" : "bg";
    cropState.img = img;
    cropState.ratio = getTargetAspect(cropState.slot);
    cropState.zoom = 1;
    cropState.offsetX = 0;
    cropState.offsetY = 0;
    var titleEl = $("cropModalTitle");
    if (titleEl)
      titleEl.textContent = cropState.slot === "hero" ? "裁剪首页状态卡背景" : "裁剪全局背景壁纸";
    var ratioEl = $("cropRatioBadge");
    if (ratioEl) {
      if (cropState.slot === "hero") {
        ratioEl.textContent = "状态卡比例 " + cropState.ratio.toFixed(2) + ":1";
      } else {
        ratioEl.textContent = "屏幕比例 9:" + (9 / cropState.ratio).toFixed(1);
      }
    }
    var layer = $("cropModal");
    if (!layer)
      return;
    var wasHidden = layer.hidden;
    layer.hidden = false;
    cropState.open = true;
    if (wasHidden)
      layerBackPush("cropModal");
    syncScrollLock();
    pushModalFocus(layer);
    requestAnimationFrame(function() {
      layoutCropFrame();
      renderCropCanvas();
    });
  }
  function openCropperWithFile(file, slot) {
    if (!file || wpState.uploading)
      return;
    var reader = new FileReader;
    reader.onerror = function() {
      toast("读取图片失败");
    };
    reader.onload = function() {
      var img = new Image;
      img.onerror = function() {
        toast("图片解码失败，请选择有效 JPG / PNG / WebP");
      };
      img.onload = function() {
        openCropperWithImage(img, slot);
      };
      img.src = String(reader.result || "");
    };
    reader.readAsDataURL(file);
  }
  function cleanupSystemStageQuiet() {
    execAsync(sh("wallpaper clear_sys_stage"), 8000).catch(function() {});
  }
  function mimeFromStageName(name) {
    var s = String(name || "").toLowerCase();
    if (s.endsWith(".png"))
      return "image/png";
    if (s.endsWith(".webp"))
      return "image/webp";
    return "image/jpeg";
  }
  function loadImageSrc(src) {
    return new Promise(function(resolve, reject) {
      var img = new Image;
      img.onload = function() {
        resolve(img);
      };
      img.onerror = function() {
        reject(new Error("img_decode_failed"));
      };
      img.src = src;
    });
  }
  async function readSystemStageViaChunks(fileName) {
    var parts = [];
    var offset = 0;
    var chunkSize = 192 * 1024;
    for (var guard = 0;guard < 160; guard++) {
      var res = await execAsync(sh("wallpaper read_sys_chunk " + shQuote(fileName) + " " + offset + " " + chunkSize), 15000);
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        throw new Error(formatCmdError(res, kv, "读取系统壁纸数据失败"));
      }
      if (kv.DATA)
        parts.push(kv.DATA);
      offset = parseInt(kv.NEXT_OFFSET, 10) || offset + chunkSize;
      if (kv.EOF === "1")
        break;
    }
    if (!parts.length)
      throw new Error("系统壁纸内容为空");
    return "data:" + mimeFromStageName(fileName) + ";base64," + parts.join("");
  }
  async function importSystemWallpaper(slot) {
    if (wpState.uploading)
      return;
    wpState.uploading = true;
    setBusy(true);
    applyVisualVars();
    try {
      var res = await execAsync(sh("wallpaper stage_sys"), 15000);
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv) || !kv.SYS_WP_PATH) {
        toast(formatCmdError(res, kv, "未检测到系统静态桌面壁纸（动态壁纸暂不支持直接读取），请手动选图"));
        return;
      }
      var fileName = String(kv.SYS_WP_PATH);
      var stageUrl = fileName + "?v=" + (kv.SYS_WP_MTIME || Date.now());
      var isLiveFallback = kv.SYS_WP_MODE === "live_fallback";
      var img = null;
      try {
        img = await loadImageSrc(stageUrl);
      } catch (_directErr) {
        try {
          var dataUrl = await readSystemStageViaChunks(fileName);
          img = await loadImageSrc(dataUrl);
        } catch (_chunkErr) {
          img = null;
        }
      } finally {
        cleanupSystemStageQuiet();
      }
      if (!img) {
        toast("系统壁纸解码失败，请点击「选择并裁剪」手动选图");
        return;
      }
      openCropperWithImage(img, slot);
      if (isLiveFallback) {
        toast("当前桌面为动态壁纸，已提取静态画面供裁剪");
      }
    } finally {
      wpState.uploading = false;
      setBusy(false);
      applyVisualVars();
    }
  }
  function exportCroppedJpegBase64() {
    if (!cropState.img)
      throw new Error("未加载待裁剪图片");
    clampCropOffset();
    var scale = cropState.baseScale * cropState.zoom;
    var drawW = cropState.img.naturalWidth * scale;
    var drawH = cropState.img.naturalHeight * scale;
    var originX = (cropState.frameW - drawW) / 2 + cropState.offsetX;
    var originY = (cropState.frameH - drawH) / 2 + cropState.offsetY;
    var sx = Math.max(0, -originX / scale);
    var sy = Math.max(0, -originY / scale);
    var sw = Math.min(cropState.img.naturalWidth - sx, cropState.frameW / scale);
    var sh = Math.min(cropState.img.naturalHeight - sy, cropState.frameH / scale);
    var maxSide = cropState.slot === "hero" ? HERO_MAX_SIDE : MAX_SIDE;
    var outW = cropState.ratio >= 1 ? maxSide : Math.round(maxSide * cropState.ratio);
    var outH = cropState.ratio >= 1 ? Math.round(maxSide / cropState.ratio) : maxSide;
    var capScale = Math.min(1, sw / Math.max(1, outW), sh / Math.max(1, outH));
    if (capScale < 1 && capScale > 0.25) {
      outW = Math.max(240, Math.round(outW * capScale));
      outH = Math.max(240, Math.round(outH * capScale));
    }
    var outCanvas = document.createElement("canvas");
    outCanvas.width = outW;
    outCanvas.height = outH;
    var ctx = outCanvas.getContext("2d");
    if (!ctx)
      throw new Error("浏览器不支持 Canvas 裁剪");
    ctx.drawImage(cropState.img, sx, sy, sw, sh, 0, 0, outW, outH);
    var qualities = [0.88, 0.8, 0.72, 0.62, 0.52];
    var dataUrl = "";
    for (var i = 0;i < qualities.length; i++) {
      dataUrl = outCanvas.toDataURL("image/jpeg", qualities[i]);
      if (dataUrl.length <= TARGET_B64_MAX)
        break;
    }
    var idx = dataUrl.indexOf(";base64,");
    if (idx < 0)
      throw new Error("裁剪编码失败");
    var b64 = dataUrl.slice(idx + 8);
    if (b64.length > 980 * 1024) {
      throw new Error("裁剪后图片体积仍超过限制，请换一张分辨率更适中的图片");
    }
    return { b64, width: outW, height: outH };
  }
  async function uploadSlotBase64(b64, slot) {
    var prefix = slot === "hero" ? "hero_" : "";
    var first = b64.slice(0, CHUNK_LEN);
    var res = await execAsync(sh("wallpaper " + prefix + "chunk_begin " + shQuote(first)), 15000);
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv))
      throw new Error(formatCmdError(res, kv, "上传图片初始化失败"));
    for (var pos = CHUNK_LEN;pos < b64.length; pos += CHUNK_LEN) {
      var piece = b64.slice(pos, pos + CHUNK_LEN);
      res = await execAsync(sh("wallpaper " + prefix + "chunk_append " + shQuote(piece)), 15000);
      kv = parseKV(res.out);
      if (!isCmdOk(res, kv))
        throw new Error(formatCmdError(res, kv, "上传图片分片失败"));
    }
    res = await execAsync(sh("wallpaper " + prefix + "chunk_commit"), 15000);
    kv = parseKV(res.out);
    if (!isCmdOk(res, kv))
      throw new Error(formatCmdError(res, kv, "保存图片失败"));
    return kv;
  }
  async function commitCropSelection() {
    if (!cropState.open || !cropState.img || wpState.uploading)
      return;
    var slot = cropState.slot;
    wpState.uploading = true;
    setBusy(true);
    var btn = $("cropApplyBtn");
    if (btn) {
      btn.disabled = true;
      btn.textContent = "保存中…";
    }
    try {
      var comp = exportCroppedJpegBase64();
      var kv = await uploadSlotBase64(comp.b64, slot);
      if (slot === "hero") {
        wpState.heroExists = true;
        wpState.heroMtime = parseInt(kv.HERO_BG_MTIME, 10) || Date.now();
        var hkb = Math.max(1, Math.round((parseInt(kv.HERO_BG_SIZE, 10) || 0) / 1024));
        if ($("heroBgStatusTip")) {
          $("heroBgStatusTip").textContent = "已应用状态卡背景（" + comp.width + "×" + comp.height + " · 约 " + hkb + " KB，覆盖升级自动保留）。";
        }
        toast("首页状态卡背景已应用");
      } else {
        wpState.exists = true;
        wpState.mtime = parseInt(kv.WALLPAPER_MTIME, 10) || Date.now();
        var kb = Math.max(1, Math.round((parseInt(kv.WALLPAPER_SIZE, 10) || 0) / 1024));
        if ($("wpStatusTip")) {
          $("wpStatusTip").textContent = "已应用壁纸（" + comp.width + "×" + comp.height + " · 约 " + kb + " KB，覆盖升级自动保留）。";
        }
        toast("自定义壁纸已裁剪并应用");
      }
      closeCropModal();
      applyVisualVars();
    } catch (e) {
      toast(e && e.message ? e.message : "裁剪保存失败");
    } finally {
      wpState.uploading = false;
      setBusy(false);
      if (btn) {
        btn.disabled = false;
        btn.textContent = "确认裁剪并应用";
      }
      applyVisualVars();
    }
  }
  function bindCropCanvasGestures() {
    var canvas = $("cropCanvas");
    if (!canvas)
      return;
    function dist2(t1, t2) {
      var dx = t1.clientX - t2.clientX;
      var dy = t1.clientY - t2.clientY;
      return Math.sqrt(dx * dx + dy * dy);
    }
    canvas.addEventListener("touchstart", function(e) {
      if (!cropState.open || !cropState.img)
        return;
      if (e.touches.length === 1) {
        cropState.dragging = true;
        cropState.pinching = false;
        cropState.lastX = e.touches[0].clientX;
        cropState.lastY = e.touches[0].clientY;
      } else if (e.touches.length === 2) {
        cropState.dragging = false;
        cropState.pinching = true;
        cropState.pinchDist = dist2(e.touches[0], e.touches[1]) || 1;
        cropState.pinchZoom = cropState.zoom;
      }
    }, { passive: true });
    canvas.addEventListener("touchmove", function(e) {
      if (!cropState.open || !cropState.img)
        return;
      if (e.cancelable)
        e.preventDefault();
      if (cropState.dragging && e.touches.length === 1) {
        var nx = e.touches[0].clientX;
        var ny = e.touches[0].clientY;
        var z = cropUiZoom();
        cropState.offsetX += (nx - cropState.lastX) / z;
        cropState.offsetY += (ny - cropState.lastY) / z;
        cropState.lastX = nx;
        cropState.lastY = ny;
        renderCropCanvas();
      } else if (cropState.pinching && e.touches.length === 2) {
        var d = dist2(e.touches[0], e.touches[1]);
        var nextZoom = cropState.pinchZoom * (d / cropState.pinchDist);
        cropState.zoom = Math.max(1, Math.min(3, nextZoom));
        renderCropCanvas();
      }
    }, { passive: false });
    function endTouch() {
      cropState.dragging = false;
      cropState.pinching = false;
    }
    canvas.addEventListener("touchend", endTouch, { passive: true });
    canvas.addEventListener("touchcancel", endTouch, { passive: true });
    canvas.addEventListener("mousedown", function(e) {
      if (!cropState.open || !cropState.img)
        return;
      cropState.dragging = true;
      cropState.lastX = e.clientX;
      cropState.lastY = e.clientY;
    });
    window.addEventListener("mousemove", function(e) {
      if (!cropState.dragging || !cropState.open)
        return;
      var z = cropUiZoom();
      cropState.offsetX += (e.clientX - cropState.lastX) / z;
      cropState.offsetY += (e.clientY - cropState.lastY) / z;
      cropState.lastX = e.clientX;
      cropState.lastY = e.clientY;
      renderCropCanvas();
    });
    window.addEventListener("mouseup", function() {
      cropState.dragging = false;
    });
  }
  async function refreshWallpaperStatus() {
    var res = await execAsync(sh("wallpaper status"), 1e4);
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv))
      return false;
    wpState.exists = kv.WALLPAPER_EXISTS === "1";
    wpState.mtime = parseInt(kv.WALLPAPER_MTIME, 10) || Date.now();
    if ($("wpStatusTip")) {
      if (wpState.exists) {
        var kb = Math.max(1, Math.round((parseInt(kv.WALLPAPER_SIZE, 10) || 0) / 1024));
        $("wpStatusTip").textContent = "当前已启用全局壁纸（约 " + kb + " KB，覆盖升级自动保留）。";
      } else {
        $("wpStatusTip").textContent = "未设置全局壁纸；选图后可按屏幕比例精准裁剪并保存到模块目录。";
      }
    }
    wpState.heroExists = kv.HERO_BG_EXISTS === "1";
    wpState.heroMtime = parseInt(kv.HERO_BG_MTIME, 10) || Date.now();
    if ($("heroBgStatusTip")) {
      if (wpState.heroExists) {
        var hkb = Math.max(1, Math.round((parseInt(kv.HERO_BG_SIZE, 10) || 0) / 1024));
        $("heroBgStatusTip").textContent = "当前已启用状态卡独立背景（约 " + hkb + " KB，覆盖升级自动保留）。";
      } else {
        $("heroBgStatusTip").textContent = "未设置首页状态卡背景图；可单独选图裁剪装点充放电主卡片。";
      }
    }
    applyVisualVars();
    return true;
  }
  async function clearSlot(slot) {
    var isHero = slot === "hero";
    if ((isHero ? !wpState.heroExists : !wpState.exists) || wpState.uploading)
      return;
    wpState.uploading = true;
    setBusy(true);
    try {
      var cmd = isHero ? "wallpaper hero_clear" : "wallpaper clear";
      var res = await execAsync(sh(cmd), 1e4);
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        toast(formatCmdError(res, kv, "清除图片失败"));
        return;
      }
      if (isHero) {
        wpState.heroExists = false;
        wpState.heroMtime = 0;
        if ($("heroBgStatusTip"))
          $("heroBgStatusTip").textContent = "已清除首页状态卡背景图，恢复主题默认卡片。";
        toast("状态卡背景图已清除");
      } else {
        wpState.exists = false;
        wpState.mtime = 0;
        if ($("wpStatusTip"))
          $("wpStatusTip").textContent = "已清除全局壁纸，恢复主题默认背景。";
        toast("自定义壁纸已清除");
      }
      applyVisualVars();
    } finally {
      wpState.uploading = false;
      setBusy(false);
      applyVisualVars();
    }
  }
  function initWallpaper() {
    wpState.blur = clampInt(readUiPref(WP_BLUR_KEY, "4"), 0, 24, 4);
    wpState.scrim = clampInt(readUiPref(WP_SCRIM_KEY, "28"), 0, 85, 28);
    wpState.cardAlpha = clampInt(readUiPref(WP_CARD_ALPHA_KEY, "62"), 25, 95, 62);
    wpState.glass = readUiPref(WP_GLASS_KEY, "1") !== "0";
    wpState.amoled = readUiPref(WP_AMOLED_KEY, "0") === "1";
    hooks.onAmoledApplied = function(on) {
      wpState.amoled = !!on;
      syncAppearanceSummary();
    };
    applyAmoledDark(wpState.amoled, { skipSync: true });
    wpState.progBlur = readUiPref(WP_PROG_BLUR_KEY, "1") !== "0";
    wpState.highContrast = readUiPref(WP_HI_CONTRAST_KEY, "0") === "1";
    wpState.heroStyle = readUiPref(HERO_STYLE_KEY, "classic") === "immersive" ? "immersive" : "classic";
    wpState.heroScrim = clampInt(readUiPref(HERO_SCRIM_KEY, "42"), 15, 80, 42);
    setThemeSection("color");
    applyVisualVars();
    var pills = document.querySelectorAll("[data-theme-sec]");
    for (var i = 0;i < pills.length; i++) {
      pills[i].addEventListener("click", function() {
        setThemeSection(this.getAttribute("data-theme-sec"));
      });
    }
    onEl("wpPickBtn", "click", function() {
      var inp = $("wpFileInput");
      if (!inp || wpState.uploading)
        return;
      inp.value = "";
      inp.click();
    });
    onEl("wpFileInput", "change", function() {
      var f = this.files && this.files[0];
      if (f)
        openCropperWithFile(f, "bg");
    });
    onEl("wpUseSysBtn", "click", function() {
      importSystemWallpaper("bg");
    });
    onEl("wpClearBtn", "click", function() {
      clearSlot("bg");
    });
    onEl("heroBgPickBtn", "click", function() {
      var inp = $("heroBgFileInput");
      if (!inp || wpState.uploading)
        return;
      inp.value = "";
      inp.click();
    });
    onEl("heroBgFileInput", "change", function() {
      var f = this.files && this.files[0];
      if (f)
        openCropperWithFile(f, "hero");
    });
    onEl("heroBgUseSysBtn", "click", function() {
      importSystemWallpaper("hero");
    });
    onEl("heroBgClearBtn", "click", function() {
      clearSlot("hero");
    });
    var hBtns = document.querySelectorAll("[data-hero-style]");
    for (var j = 0;j < hBtns.length; j++) {
      hBtns[j].addEventListener("click", function() {
        wpState.heroStyle = this.getAttribute("data-hero-style") === "immersive" ? "immersive" : "classic";
        writeUiPref(HERO_STYLE_KEY, wpState.heroStyle);
        applyVisualVars();
      });
    }
    onEl("wpBlurRange", "input", function() {
      wpState.blur = clampInt(this.value, 0, 24, 4);
      writeUiPref(WP_BLUR_KEY, String(wpState.blur));
      applyVisualVars();
    });
    onEl("wpScrimRange", "input", function() {
      wpState.scrim = clampInt(this.value, 0, 85, 28);
      writeUiPref(WP_SCRIM_KEY, String(wpState.scrim));
      applyVisualVars();
    });
    onEl("wpCardAlphaRange", "input", function() {
      wpState.cardAlpha = clampInt(this.value, 25, 95, 62);
      writeUiPref(WP_CARD_ALPHA_KEY, String(wpState.cardAlpha));
      applyVisualVars();
    });
    onEl("heroScrimRange", "input", function() {
      wpState.heroScrim = clampInt(this.value, 15, 80, 42);
      writeUiPref(HERO_SCRIM_KEY, String(wpState.heroScrim));
      applyVisualVars();
    });
    onEl("wpGlassSwitch", "click", function() {
      wpState.glass = !wpState.glass;
      writeUiPref(WP_GLASS_KEY, wpState.glass ? "1" : "0");
      applyVisualVars();
    });
    onEl("amoledDarkSwitch", "click", function() {
      applyAmoledDark(!wpState.amoled);
    });
    onEl("progBlurSwitch", "click", function() {
      wpState.progBlur = !wpState.progBlur;
      writeUiPref(WP_PROG_BLUR_KEY, wpState.progBlur ? "1" : "0");
      applyVisualVars();
    });
    onEl("wpHighContrastSwitch", "click", function() {
      wpState.highContrast = !wpState.highContrast;
      writeUiPref(WP_HI_CONTRAST_KEY, wpState.highContrast ? "1" : "0");
      applyVisualVars();
    });
    onEl("cropZoomRange", "input", function() {
      cropState.zoom = Math.max(1, Math.min(3, Number(this.value || 100) / 100));
      renderCropCanvas();
    });
    onEl("cropResetBtn", "click", function() {
      cropState.zoom = 1;
      cropState.offsetX = 0;
      cropState.offsetY = 0;
      renderCropCanvas();
    });
    onEl("cropCancelBtn", "click", closeCropModal);
    onEl("cropApplyBtn", "click", commitCropSelection);
    onEl("cropModal", "click", function(e) {
      if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close"))
        closeCropModal();
    });
    bindCropCanvasGestures();
    window.addEventListener("mht:appearance-change", syncAppearanceSummary);
    refreshWallpaperStatus().catch(function() {});
  }

  // webroot-src/js/search.js
  var TAB_LABELS = {
    overview: "状态",
    charging: "充电",
    features: "功能",
    diag: "诊断",
    settings: "设置"
  };
  var searchBusy = false;
  var searchTimer = null;
  function highlightTargetElement(elId) {
    if (!elId)
      return;
    setTimeout(function() {
      var el = $(elId);
      if (!el)
        return;
      var themePane = el.closest && el.closest("[data-theme-pane]");
      if (themePane) {
        setThemeSection(themePane.getAttribute("data-theme-pane"));
      }
      for (var anc = el;anc; anc = anc.parentElement) {
        if (anc.tagName === "DETAILS" && anc.open === false)
          anc.open = true;
      }
      var row = el.closest && (el.closest(".gesture-row") || el.closest(".gesture-zoom-block") || el.closest(".miuix-row") || el.closest(".field") || el.closest(".setting-block") || el.closest(".miuix-card")) || el;
      try {
        row.scrollIntoView({ block: "center", behavior: "smooth" });
      } catch (e) {}
      row.classList.remove("search-hit-pulse");
      row.offsetWidth;
      row.classList.add("search-hit-pulse");
      setTimeout(function() {
        row.classList.remove("search-hit-pulse");
      }, 1800);
    }, 240);
  }
  function jumpToSearchResult(item) {
    closeSearchSheet();
    if (!item || !item.pageId)
      return;
    var proceed = function() {
      if (!openSubpage(item.pageId)) {
        if (isSubpageOpen())
          exitSubpageQuiet();
        switchTab(item.pageId);
      }
      if (item.targetElId) {
        highlightTargetElement(item.targetElId);
      }
    };
    if (isSubpageOpen() && state.dirty)
      confirmLeaveIfDirty(proceed);
    else
      proceed();
  }
  function renderSearchSuggestions(container, terms) {
    var wrap = document.createElement("div");
    wrap.className = "search-suggest-chips";
    for (var i = 0;i < terms.length; i++) {
      var btn = document.createElement("button");
      btn.type = "button";
      btn.className = "chip-btn";
      btn.textContent = terms[i];
      btn.addEventListener("click", function(word) {
        return function() {
          var inp = $("globalSearchInput");
          if (inp) {
            inp.value = word;
            renderSearchResults(word);
            try {
              inp.focus();
            } catch (e) {}
          }
        };
      }(terms[i]));
      wrap.appendChild(btn);
    }
    container.appendChild(wrap);
  }
  function renderSearchResults(query) {
    var list = $("globalSearchResults");
    if (!list)
      return;
    list.textContent = "";
    var q = String(query == null ? "" : query).trim();
    if (!q) {
      var favs = Array.isArray(state.favorites) ? state.favorites : [];
      if (favs.length > 0) {
        var favHead = document.createElement("div");
        favHead.className = "search-sec-label";
        favHead.textContent = "已收藏常用功能";
        list.appendChild(favHead);
        for (var fi = 0;fi < favs.length; fi++) {
          var pm = getPageMeta(favs[fi]);
          if (!pm)
            continue;
          var fBtn = document.createElement("button");
          fBtn.type = "button";
          fBtn.className = "search-res-row";
          var fMain = document.createElement("span");
          fMain.className = "search-res-main";
          var fTitle = document.createElement("b");
          fTitle.textContent = "★ " + pm.title;
          var fSub = document.createElement("small");
          fSub.textContent = (TAB_LABELS[pm.tab] || pm.tab) + " › " + pm.shortHint;
          fMain.appendChild(fTitle);
          fMain.appendChild(fSub);
          fBtn.appendChild(fMain);
          fBtn.addEventListener("click", function(pid) {
            return function() {
              jumpToSearchResult({ pageId: pid });
            };
          }(pm.id));
          list.appendChild(fBtn);
        }
      }
      var sugHead = document.createElement("div");
      sugHead.className = "search-sec-label";
      sugHead.textContent = "快速直达关键词";
      list.appendChild(sugHead);
      renderSearchSuggestions(list, suggestSearchTerms(""));
      var tip = document.createElement("p");
      tip.className = "touch-tip";
      tip.textContent = "支持搜中文白话（电流、旁路、夜间、压缩、健康度）与技术缩写（ICL / FCC / 144 / Qmax / KMI）。";
      list.appendChild(tip);
      return;
    }
    var hits = searchRegistry(q, { deviceStatus: state.status || null });
    if (!hits.length) {
      var empty = document.createElement("div");
      empty.className = "search-empty";
      var ep = document.createElement("p");
      ep.textContent = "未找到与「" + q + "」匹配的页面或设置项，可试试相近词：";
      empty.appendChild(ep);
      renderSearchSuggestions(empty, suggestSearchTerms(q));
      list.appendChild(empty);
      return;
    }
    var shown = hits.slice(0, 24);
    for (var i = 0;i < shown.length; i++) {
      var item = shown[i];
      var pageMeta = getPageMeta(item.pageId);
      var tabName = pageMeta ? TAB_LABELS[pageMeta.tab] || pageMeta.tab : "";
      var pathTxt = item.kind === "page" ? tabName + " › 二级页" : tabName + " › " + (pageMeta ? pageMeta.title : item.pageId);
      var btn = document.createElement("button");
      btn.type = "button";
      btn.className = "search-res-row";
      var main = document.createElement("span");
      main.className = "search-res-main";
      var title = document.createElement("b");
      title.textContent = item.title;
      var sub = document.createElement("small");
      sub.textContent = pathTxt + (item.techName ? " · " + item.techName : "");
      main.appendChild(title);
      main.appendChild(sub);
      var tag = document.createElement("span");
      tag.className = "search-res-tag";
      tag.textContent = item.kind === "page" ? "页面" : "设置项";
      btn.appendChild(main);
      btn.appendChild(tag);
      btn.addEventListener("click", function(target) {
        return function() {
          jumpToSearchResult(target);
        };
      }(item));
      list.appendChild(btn);
    }
  }
  function openSearchSheet() {
    var layer = $("searchSheet");
    if (!layer || searchBusy)
      return;
    var sheet = layer.querySelector(".mx-sheet");
    if (!sheet)
      return;
    if (searchTimer) {
      clearTimeout(searchTimer);
      searchTimer = null;
    }
    var wasHidden = layer.hidden;
    layer.classList.remove("is-open");
    sheet.classList.remove("is-in", "is-out");
    layer.hidden = false;
    if (wasHidden)
      layerBackPush("searchSheet");
    syncScrollLock();
    pushModalFocus(layer);
    var inp = $("globalSearchInput");
    if (inp)
      inp.value = "";
    renderSearchResults("");
    var started = false;
    function startAnim() {
      if (started)
        return;
      started = true;
      layer.classList.add("is-open");
      sheet.classList.add("is-in");
      if (inp) {
        try {
          inp.focus();
        } catch (e) {}
      }
    }
    requestAnimationFrame(function() {
      requestAnimationFrame(startAnim);
    });
    searchTimer = setTimeout(startAnim, 32);
  }
  function closeSearchSheet() {
    var layer = $("searchSheet");
    if (!layer || layer.hidden || searchBusy)
      return;
    if (layerBackRequestClose("searchSheet"))
      return;
    searchBusy = true;
    if (searchTimer) {
      clearTimeout(searchTimer);
      searchTimer = null;
    }
    var sheet = layer.querySelector(".mx-sheet");
    if (sheet) {
      sheet.classList.remove("is-in");
      sheet.classList.add("is-out");
    }
    layer.classList.remove("is-open");
    setTimeout(function() {
      layer.hidden = true;
      if (sheet)
        sheet.classList.remove("is-out");
      searchBusy = false;
      popModalFocus(layer);
      syncScrollLock();
    }, 240);
  }
  function bindGlobalSearch() {
    onEl("btnGlobalSearch", "click", openSearchSheet);
    onEl("globalSearchInput", "input", function() {
      renderSearchResults(this.value);
    });
    var layer = $("searchSheet");
    if (layer) {
      layer.addEventListener("click", function(e) {
        if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close")) {
          closeSearchSheet();
        }
      });
    }
  }

  // webroot-src/js/personalize.js
  var HOME_CARD_CATALOG = [
    { id: "featureOverviewCard", label: "功能落地总览（6 宫格）" },
    { id: "healthCard", label: "电池核心" },
    { id: "chargeCard", label: "充电通道" },
    { id: "thermalCard", label: "智能温控" }
  ];
  var HOME_QUICK_ACTION_POOL = [
    { id: "preset", label: "切换场景", isBoost: true, desc: "打开一键场景预设" },
    { id: "temp_full", label: "临时充满", isBoost: true, desc: "前往本次临时充满 100% 设置" },
    { id: "limit", label: "停充设置", isBoost: false, desc: "调整停充阈值与旁路" },
    { id: "night", label: "夜间慢充", isBoost: false, desc: "配置分时段慢充窗口" },
    { id: "battery", label: "电池详情", isBoost: false, desc: "查看真健康度与历史趋势" },
    { id: "display_oc", label: "高刷恢复", isBoost: false, desc: "管理与测试超频高刷恢复" },
    { id: "diag_logs", label: "日志与诊断", isBoost: false, desc: "导出脱敏诊断包与服务维护" }
  ];
  function defaultHomeConfig() {
    return {
      showQuickActions: false,
      quickActions: ["preset", "temp_full", "limit"],
      cards: HOME_CARD_CATALOG.map(function(c) {
        return { id: c.id, visible: true };
      })
    };
  }
  function normalizeHomeConfig(raw) {
    var def = defaultHomeConfig();
    if (!raw || typeof raw !== "object")
      return def;
    var showQuick = !!raw.showQuickActions;
    var qa = Array.isArray(raw.quickActions) ? raw.quickActions.filter(function(id) {
      return HOME_QUICK_ACTION_POOL.some(function(a) {
        return a.id === id;
      });
    }).slice(0, 3) : def.quickActions.slice();
    if (!qa.length)
      qa = def.quickActions.slice();
    var seen = {};
    var cards = [];
    if (Array.isArray(raw.cards)) {
      for (var i = 0;i < raw.cards.length; i++) {
        var item = raw.cards[i];
        if (!item || !item.id || seen[item.id])
          continue;
        if (!HOME_CARD_CATALOG.some(function(c) {
          return c.id === item.id;
        }))
          continue;
        seen[item.id] = 1;
        cards.push({ id: item.id, visible: item.visible !== false });
      }
    }
    for (var j = 0;j < HOME_CARD_CATALOG.length; j++) {
      var cid = HOME_CARD_CATALOG[j].id;
      if (!seen[cid])
        cards.push({ id: cid, visible: true });
    }
    return { showQuickActions: showQuick, quickActions: qa, cards };
  }
  function loadJsonPref(key, fallback) {
    try {
      var raw = readUiPref(key, "");
      if (!raw)
        return fallback;
      var parsed = JSON.parse(raw);
      return parsed !== null && parsed !== undefined ? parsed : fallback;
    } catch (e) {
      return fallback;
    }
  }
  function saveJsonPref(key, val) {
    try {
      writeUiPref(key, JSON.stringify(val));
    } catch (e) {}
    scheduleUiPrefsSync();
  }
  function recordRecentChange(entry) {
    if (!entry)
      return;
    var list = Array.isArray(state.recentChanges) ? state.recentChanges : [];
    list.unshift({
      ts: formatClockHm(Date.now()),
      label: String(entry.label || "参数变更"),
      stage: String(entry.stage || "saved_and_applied"),
      summary: String(entry.summary || ""),
      pageId: String(entry.pageId || ""),
      domain: String(entry.domain || "general")
    });
    if (list.length > 20)
      list.length = 20;
    state.recentChanges = list;
    refreshPendingBadge(state.status || {});
  }
  function refreshPendingBadge(d) {
    var items = buildPendingItems(d || state.status || {}, state.recentChanges || []);
    state.pendingItems = items;
    var btn = $("btnPendingCenter");
    if (btn) {
      btn.hidden = !!state.ignoreHomeWarn || items.length === 0;
      var txt = $("pendingCenterText");
      if (txt)
        txt.textContent = "待处理 " + items.length + " 项";
      var hasDanger = items.some(function(x) {
        return x.level === "danger";
      });
      btn.classList.toggle("is-danger", hasDanger);
    }
    return items;
  }
  function renderPendingSheetBody() {
    var listEl = $("pendingList");
    var recEl = $("recentChangesList");
    var items = refreshPendingBadge(state.status || {});
    if (listEl) {
      listEl.textContent = "";
      if (!items.length) {
        var ok = document.createElement("div");
        ok.className = "empty-tip";
        ok.textContent = "当前没有待处理事项，系统运行状态良好。";
        listEl.appendChild(ok);
      } else {
        for (var i = 0;i < items.length; i++) {
          var it = items[i];
          var row = document.createElement("div");
          row.className = "pending-item pending-item--" + (it.level || "warn");
          var info = document.createElement("div");
          info.className = "pending-item__info";
          var b = document.createElement("b");
          b.textContent = it.title;
          var p = document.createElement("small");
          p.textContent = it.detail;
          info.appendChild(b);
          info.appendChild(p);
          var act = document.createElement("button");
          act.type = "button";
          act.className = "miuix-btn neutral small";
          act.textContent = it.actionLabel || "去处理";
          act.addEventListener("click", function(targetPage) {
            return function() {
              closePendingSheet();
              if (targetPage === "overview") {
                switchTab("overview");
              } else if (targetPage) {
                openSubpage(targetPage);
              }
            };
          }(it.pageId));
          row.appendChild(info);
          row.appendChild(act);
          listEl.appendChild(row);
        }
      }
    }
    if (recEl) {
      recEl.textContent = "";
      var changes = Array.isArray(state.recentChanges) ? state.recentChanges : [];
      if (!changes.length) {
        var empty = document.createElement("div");
        empty.className = "empty-tip";
        empty.textContent = "本次打开期间尚未提交配置修改。";
        recEl.appendChild(empty);
      } else {
        var stageLabel = {
          saved_and_applied: "已立即应用",
          saved_pending_replug: "待重插",
          saved_pending_reboot: "待重启",
          saved_apply_failed: "应用失败",
          write_failed: "保存失败"
        };
        for (var j = 0;j < changes.length; j++) {
          var c = changes[j];
          var cRow = document.createElement("div");
          cRow.className = "recent-change-row";
          var left = document.createElement("div");
          left.className = "recent-change-main";
          var cTitle = document.createElement("b");
          cTitle.textContent = c.label + " · " + c.ts;
          var cDesc = document.createElement("small");
          cDesc.textContent = c.summary || (stageLabel[c.stage] || c.stage);
          left.appendChild(cTitle);
          left.appendChild(cDesc);
          var badge = document.createElement("span");
          var isBad = c.stage === "write_failed" || c.stage === "saved_apply_failed";
          var isPend = c.stage === "saved_pending_reboot" || c.stage === "saved_pending_replug";
          badge.className = "node-pill " + (isBad ? "danger" : isPend ? "warn" : "ok");
          badge.textContent = stageLabel[c.stage] || "已记录";
          cRow.appendChild(left);
          cRow.appendChild(badge);
          recEl.appendChild(cRow);
        }
      }
    }
  }
  var pendingBusy = false;
  var pendingTimer = null;
  function openPendingSheet() {
    var layer = $("pendingSheet");
    if (!layer || pendingBusy)
      return;
    var sheet = layer.querySelector(".mx-sheet");
    if (!sheet)
      return;
    if (pendingTimer) {
      clearTimeout(pendingTimer);
      pendingTimer = null;
    }
    renderPendingSheetBody();
    var wasHidden = layer.hidden;
    layer.classList.remove("is-open");
    sheet.classList.remove("is-in", "is-out");
    layer.hidden = false;
    if (wasHidden)
      layerBackPush("pendingSheet");
    syncScrollLock();
    pushModalFocus(layer);
    var started = false;
    function startAnim() {
      if (started)
        return;
      started = true;
      layer.classList.add("is-open");
      sheet.classList.add("is-in");
    }
    requestAnimationFrame(function() {
      requestAnimationFrame(startAnim);
    });
    pendingTimer = setTimeout(startAnim, 32);
  }
  function closePendingSheet() {
    var layer = $("pendingSheet");
    if (!layer || layer.hidden || pendingBusy)
      return;
    if (layerBackRequestClose("pendingSheet"))
      return;
    pendingBusy = true;
    if (pendingTimer) {
      clearTimeout(pendingTimer);
      pendingTimer = null;
    }
    var sheet = layer.querySelector(".mx-sheet");
    if (sheet) {
      sheet.classList.remove("is-in");
      sheet.classList.add("is-out");
    }
    layer.classList.remove("is-open");
    setTimeout(function() {
      layer.hidden = true;
      if (sheet)
        sheet.classList.remove("is-out");
      pendingBusy = false;
      popModalFocus(layer);
      syncScrollLock();
    }, 240);
  }
  function isPageFavorited(pageId) {
    return Array.isArray(state.favorites) && state.favorites.indexOf(pageId) >= 0;
  }
  function syncSubpageFavButton(pageId) {
    var btn = $("subpageFavBtn");
    if (!btn)
      return;
    var key = pageId || state.subpage;
    var fav = !!(key && isPageFavorited(key));
    btn.classList.toggle("is-fav", fav);
    btn.setAttribute("aria-pressed", fav ? "true" : "false");
    btn.setAttribute("aria-label", fav ? "取消收藏此页面" : "收藏此页面");
    btn.title = fav ? "取消收藏（不影响业务开关）" : "收藏此页面以便搜索置顶";
  }
  function toggleCurrentPageFavorite() {
    var key = state.subpage;
    if (!key)
      return;
    var list = Array.isArray(state.favorites) ? state.favorites.slice() : [];
    var idx = list.indexOf(key);
    var meta = getPageMeta(key);
    var name = meta ? meta.title : key;
    if (idx >= 0) {
      list.splice(idx, 1);
      toast("已取消收藏「" + name + "」（业务开关未变更）");
    } else {
      list.unshift(key);
      if (list.length > 12)
        list.length = 12;
      toast("已收藏「" + name + "」，可在全局搜索首屏快速直达");
    }
    state.favorites = list;
    saveJsonPref(UI_FAVORITES_KEY, list);
    syncSubpageFavButton(key);
  }
  function runQuickAction(actionId) {
    if (actionId === "preset") {
      if (typeof hooks.openPresetSheet === "function")
        hooks.openPresetSheet();
      else
        switchTab("charging");
    } else if (actionId === "temp_full" || actionId === "limit") {
      openSubpage("charging:limit");
    } else if (actionId === "night") {
      openSubpage("charging:night");
    } else if (actionId === "battery") {
      if (typeof hooks.openBatteryDetail === "function")
        hooks.openBatteryDetail($("heroQuickActions"));
      else
        openSubpage("overview:battery_detail");
    } else if (actionId === "display_oc") {
      openSubpage("features:display_oc");
    } else if (actionId === "diag_logs") {
      openSubpage("diag:logs");
    }
  }
  function applyHomeLayout(d) {
    var cfg = normalizeHomeConfig(state.homeConfig);
    state.homeConfig = cfg;
    d = d || state.status || {};
    var bar = $("heroQuickActions");
    if (bar) {
      bar.hidden = !cfg.showQuickActions;
      bar.textContent = "";
      if (cfg.showQuickActions) {
        var phase = String(d.CTL_PHASE || "");
        var blockBoost = d.CFG_CHARGE_ENABLE === "0" || phase === "high_temp" || d.HT_HOLD === "1" || phase === "failsafe" || phase === "failsafe_latched" || d.FAILSAFE_LATCHED === "1";
        for (var i = 0;i < cfg.quickActions.length; i++) {
          var aid = cfg.quickActions[i];
          var meta = null;
          for (var j = 0;j < HOME_QUICK_ACTION_POOL.length; j++) {
            if (HOME_QUICK_ACTION_POOL[j].id === aid) {
              meta = HOME_QUICK_ACTION_POOL[j];
              break;
            }
          }
          if (!meta)
            continue;
          var btn = document.createElement("button");
          btn.type = "button";
          btn.className = "hero-quick-pill";
          btn.textContent = meta.label;
          var disabled = !!(blockBoost && meta.isBoost);
          btn.disabled = disabled;
          btn.title = disabled ? "保护期或未开启模块控充时不可执行提速动作" : meta.desc;
          btn.addEventListener("click", function(id) {
            return function() {
              runQuickAction(id);
            };
          }(meta.id));
          bar.appendChild(btn);
        }
      }
    }
    var host = $("homeCardsContainer");
    if (host) {
      for (var k = 0;k < cfg.cards.length; k++) {
        var c = cfg.cards[k];
        var el = $(c.id);
        if (!el)
          continue;
        el.hidden = !c.visible;
        host.appendChild(el);
      }
    }
  }
  function renderHomeEditSheetBody() {
    var cfg = normalizeHomeConfig(state.homeConfig);
    state.homeConfig = cfg;
    var sw = $("homeQuickShowSwitch");
    if (sw) {
      sw.classList.toggle("on", !!cfg.showQuickActions);
      sw.setAttribute("aria-checked", cfg.showQuickActions ? "true" : "false");
    }
    var qaBox = $("homeQuickActionPick");
    if (qaBox) {
      qaBox.textContent = "";
      for (var i = 0;i < HOME_QUICK_ACTION_POOL.length; i++) {
        var act = HOME_QUICK_ACTION_POOL[i];
        var selected = cfg.quickActions.indexOf(act.id) >= 0;
        var chip = document.createElement("button");
        chip.type = "button";
        chip.className = "chip-btn" + (selected ? " active" : "");
        chip.textContent = act.label;
        chip.setAttribute("aria-pressed", selected ? "true" : "false");
        chip.addEventListener("click", function(aid) {
          return function() {
            var next = cfg.quickActions.slice();
            var idx = next.indexOf(aid);
            if (idx >= 0) {
              if (next.length <= 1) {
                toast("至少保留 1 个快捷动作");
                return;
              }
              next.splice(idx, 1);
            } else {
              if (next.length >= 3)
                next.shift();
              next.push(aid);
            }
            cfg.quickActions = next;
            state.homeConfig = cfg;
            saveJsonPref(UI_HOME_CONFIG_KEY, cfg);
            applyHomeLayout();
            renderHomeEditSheetBody();
          };
        }(act.id));
        qaBox.appendChild(chip);
      }
    }
    var cardList = $("homeCardOrderList");
    if (cardList) {
      cardList.textContent = "";
      for (var j = 0;j < cfg.cards.length; j++) {
        var item = cfg.cards[j];
        var label = item.id;
        for (var m = 0;m < HOME_CARD_CATALOG.length; m++) {
          if (HOME_CARD_CATALOG[m].id === item.id) {
            label = HOME_CARD_CATALOG[m].label;
            break;
          }
        }
        var row = document.createElement("div");
        row.className = "home-edit-row";
        var nameEl = document.createElement("span");
        nameEl.className = "home-edit-name";
        nameEl.textContent = label;
        var ctrls = document.createElement("div");
        ctrls.className = "home-edit-btns";
        var upBtn = document.createElement("button");
        upBtn.type = "button";
        upBtn.className = "about-pill-btn";
        upBtn.textContent = "上移";
        upBtn.disabled = j === 0;
        upBtn.addEventListener("click", function(idx) {
          return function() {
            var arr = cfg.cards.slice();
            var tmp = arr[idx - 1];
            arr[idx - 1] = arr[idx];
            arr[idx] = tmp;
            cfg.cards = arr;
            saveJsonPref(UI_HOME_CONFIG_KEY, cfg);
            applyHomeLayout();
            renderHomeEditSheetBody();
          };
        }(j));
        var dnBtn = document.createElement("button");
        dnBtn.type = "button";
        dnBtn.className = "about-pill-btn";
        dnBtn.textContent = "下移";
        dnBtn.disabled = j === cfg.cards.length - 1;
        dnBtn.addEventListener("click", function(idx) {
          return function() {
            var arr = cfg.cards.slice();
            var tmp = arr[idx + 1];
            arr[idx + 1] = arr[idx];
            arr[idx] = tmp;
            cfg.cards = arr;
            saveJsonPref(UI_HOME_CONFIG_KEY, cfg);
            applyHomeLayout();
            renderHomeEditSheetBody();
          };
        }(j));
        var visBtn = document.createElement("button");
        visBtn.type = "button";
        visBtn.className = "about-pill-btn" + (item.visible ? " about-pill-btn--accent" : "");
        visBtn.textContent = item.visible ? "已显示" : "已隐藏";
        visBtn.addEventListener("click", function(idx) {
          return function() {
            cfg.cards[idx].visible = !cfg.cards[idx].visible;
            saveJsonPref(UI_HOME_CONFIG_KEY, cfg);
            applyHomeLayout();
            renderHomeEditSheetBody();
          };
        }(j));
        ctrls.appendChild(upBtn);
        ctrls.appendChild(dnBtn);
        ctrls.appendChild(visBtn);
        row.appendChild(nameEl);
        row.appendChild(ctrls);
        cardList.appendChild(row);
      }
    }
  }
  var homeEditBusy = false;
  var homeEditTimer = null;
  function openHomeEditSheet() {
    var layer = $("homeEditSheet");
    if (!layer || homeEditBusy)
      return;
    var sheet = layer.querySelector(".mx-sheet");
    if (!sheet)
      return;
    if (homeEditTimer) {
      clearTimeout(homeEditTimer);
      homeEditTimer = null;
    }
    renderHomeEditSheetBody();
    var wasHidden = layer.hidden;
    layer.classList.remove("is-open");
    sheet.classList.remove("is-in", "is-out");
    layer.hidden = false;
    if (wasHidden)
      layerBackPush("homeEditSheet");
    syncScrollLock();
    pushModalFocus(layer);
    var started = false;
    function startAnim() {
      if (started)
        return;
      started = true;
      layer.classList.add("is-open");
      sheet.classList.add("is-in");
    }
    requestAnimationFrame(function() {
      requestAnimationFrame(startAnim);
    });
    homeEditTimer = setTimeout(startAnim, 32);
  }
  function closeHomeEditSheet() {
    var layer = $("homeEditSheet");
    if (!layer || layer.hidden || homeEditBusy)
      return;
    if (layerBackRequestClose("homeEditSheet"))
      return;
    homeEditBusy = true;
    if (homeEditTimer) {
      clearTimeout(homeEditTimer);
      homeEditTimer = null;
    }
    var sheet = layer.querySelector(".mx-sheet");
    if (sheet) {
      sheet.classList.remove("is-in");
      sheet.classList.add("is-out");
    }
    layer.classList.remove("is-open");
    setTimeout(function() {
      layer.hidden = true;
      if (sheet)
        sheet.classList.remove("is-out");
      homeEditBusy = false;
      popModalFocus(layer);
      syncScrollLock();
    }, 240);
  }
  function captureCurrentThemeCombo(name) {
    return {
      id: "combo_" + Date.now(),
      name: String(name || "").trim() || "我的方案 " + ((state.themeCombos ? state.themeCombos.length : 0) + 1),
      uiStyle: readUiPref("mht_ui_style", "miuix"),
      themeMode: readUiPref("mht_theme", "auto"),
      amoledDark: readUiPref("mht_amoled_dark", "0"),
      themePreset: readUiPref("mht_theme_preset", "tempo_mint"),
      subcardStyle: readUiPref("mht_subcard_style", "pearl"),
      accent: readUiPref("mht_accent", "#0ea8a6"),
      fontScaleMode: readUiPref("mht_font_scale", "system"),
      uiDensity: readUiPref("mht_density", "expert"),
      uiZoom: readUiPref("mht_ui_zoom", "100")
    };
  }
  function applyThemeCombo(combo) {
    if (!combo)
      return;
    applyUiStyle(combo.uiStyle || "miuix", false, true);
    applyThemeMode(combo.themeMode || "auto", false, true);
    applyAmoledDark(combo.amoledDark === "1");
    if (combo.themePreset === "tempo_mint") {
      applyThemePreset("tempo_mint", false, true);
    } else {
      applyThemePreset("default", false, true);
      if (combo.accent)
        applyAccent(combo.accent, false, true);
    }
    applySubcardStyle(combo.subcardStyle || "pearl", false, true);
    applyFontScaleMode(combo.fontScaleMode || "system", false, true);
    applyUiDensity(combo.uiDensity || "expert", false, true);
    applyUiZoom(combo.uiZoom || 100, false, true);
    scheduleUiPrefsSync();
    toast("已切换主题方案「" + combo.name + "」（业务配置不受影响）");
  }
  function renderThemeCombos() {
    var list = $("themeComboList");
    if (!list)
      return;
    list.textContent = "";
    var combos = Array.isArray(state.themeCombos) ? state.themeCombos : [];
    if (!combos.length) {
      var empty = document.createElement("p");
      empty.className = "touch-tip";
      empty.textContent = "尚未保存自定义主题组合；可点击上方「保存当前组合」一键备份当前风格、配色与字号比例。";
      list.appendChild(empty);
      return;
    }
    for (var i = 0;i < combos.length; i++) {
      var c = combos[i];
      var row = document.createElement("div");
      row.className = "home-edit-row";
      var info = document.createElement("div");
      info.className = "home-edit-name";
      var b = document.createElement("b");
      b.textContent = c.name;
      var sm = document.createElement("small");
      sm.style.display = "block";
      sm.style.color = "var(--mx-text-sub)";
      sm.textContent = (c.uiStyle === "material" ? "Material 3" : "MIUIX") + " · " + (c.themePreset === "tempo_mint" ? "萤律青" : c.accent || "默认蓝") + (c.subcardStyle === "immersive" ? "（沉浸小卡）" : "") + " · " + (c.fontScaleMode === "system" ? "跟随系统字号" : c.fontScaleMode + "%") + (c.uiZoom && String(c.uiZoom) !== "100" ? " · 缩放 " + c.uiZoom + "%" : "");
      info.appendChild(b);
      info.appendChild(sm);
      var btns = document.createElement("div");
      btns.className = "home-edit-btns";
      var useBtn = document.createElement("button");
      useBtn.type = "button";
      useBtn.className = "about-pill-btn about-pill-btn--accent";
      useBtn.textContent = "应用";
      useBtn.addEventListener("click", function(item) {
        return function() {
          applyThemeCombo(item);
        };
      }(c));
      var delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "about-pill-btn";
      delBtn.textContent = "删除";
      delBtn.addEventListener("click", function(idx) {
        return function() {
          var next = state.themeCombos.slice();
          next.splice(idx, 1);
          state.themeCombos = next;
          saveJsonPref(UI_THEME_COMBOS_KEY, next);
          renderThemeCombos();
          toast("已删除本地主题方案");
        };
      }(i));
      btns.appendChild(useBtn);
      btns.appendChild(delBtn);
      row.appendChild(info);
      row.appendChild(btns);
      list.appendChild(row);
    }
  }
  function initPersonalize() {
    state.favorites = loadJsonPref(UI_FAVORITES_KEY, []);
    if (!Array.isArray(state.favorites))
      state.favorites = [];
    state.homeConfig = normalizeHomeConfig(loadJsonPref(UI_HOME_CONFIG_KEY, null));
    state.themeCombos = loadJsonPref(UI_THEME_COMBOS_KEY, []);
    if (!Array.isArray(state.themeCombos))
      state.themeCombos = [];
    applyHomeLayout(state.status || {});
    renderThemeCombos();
    onEl("btnPendingCenter", "click", openPendingSheet);
    var pLayer = $("pendingSheet");
    if (pLayer) {
      pLayer.addEventListener("click", function(e) {
        if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close"))
          closePendingSheet();
      });
    }
    onEl("subpageFavBtn", "click", toggleCurrentPageFavorite);
    onEl("openHomeEditBtn", "click", openHomeEditSheet);
    var hLayer = $("homeEditSheet");
    if (hLayer) {
      hLayer.addEventListener("click", function(e) {
        if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close"))
          closeHomeEditSheet();
      });
    }
    onEl("homeQuickShowSwitch", "click", function() {
      var cfg = normalizeHomeConfig(state.homeConfig);
      cfg.showQuickActions = !cfg.showQuickActions;
      state.homeConfig = cfg;
      saveJsonPref(UI_HOME_CONFIG_KEY, cfg);
      applyHomeLayout();
      renderHomeEditSheetBody();
    });
    onEl("homeEditResetBtn", "click", function() {
      var def = defaultHomeConfig();
      state.homeConfig = def;
      saveJsonPref(UI_HOME_CONFIG_KEY, def);
      applyHomeLayout();
      renderHomeEditSheetBody();
      toast("已恢复默认首页排布");
    });
    onEl("themeComboSaveBtn", "click", function() {
      var inp = $("themeComboNameInput");
      var combo = captureCurrentThemeCombo(inp ? inp.value : "");
      var next = (Array.isArray(state.themeCombos) ? state.themeCombos : []).slice();
      next.unshift(combo);
      if (next.length > 8)
        next.length = 8;
      state.themeCombos = next;
      if (inp)
        inp.value = "";
      saveJsonPref(UI_THEME_COMBOS_KEY, next);
      renderThemeCombos();
      toast("已保存主题方案「" + combo.name + "」");
    });
    onEl("themeDefaultResetBtn", "click", function() {
      applyThemeCombo({
        name: "默认外观",
        uiStyle: "miuix",
        themeMode: "auto",
        amoledDark: "0",
        themePreset: "tempo_mint",
        subcardStyle: "pearl",
        accent: "#0ea8a6",
        fontScaleMode: "system",
        uiDensity: "expert",
        uiZoom: 100
      });
    });
  }

  // webroot-src/js/diag.js
  var voterState = {
    node: "",
    parsed: null,
    reqGen: 0
  };
  function renderVoterQuickBar(activeNode) {
    var bar = $("voterQuickBar");
    if (!bar)
      return;
    bar.textContent = "";
    var list = VOTABLE_QUICK_NODES.slice();
    if (activeNode && list.indexOf(activeNode) < 0 && isVotableNodeName(activeNode)) {
      list.unshift(activeNode);
    }
    for (var i = 0;i < list.length; i++) {
      var name = list[i];
      var btn = document.createElement("button");
      btn.type = "button";
      btn.className = "voter-quick-chip" + (name === activeNode ? " is-active" : "");
      btn.setAttribute("role", "tab");
      btn.setAttribute("aria-selected", name === activeNode ? "true" : "false");
      btn.textContent = name;
      btn.addEventListener("click", function(targetName) {
        return function() {
          loadNodeVoters(targetName);
        };
      }(name));
      bar.appendChild(btn);
    }
  }
  function renderVoterEmpty(msg, isWarn) {
    var list = $("voterList");
    var sum = $("voterSummaryCard");
    var fb = $("voterForceBanner");
    var concl = $("voterConclusionBanner");
    if (sum)
      sum.hidden = true;
    if (fb)
      fb.hidden = true;
    if (concl)
      concl.hidden = true;
    if (!list)
      return;
    list.textContent = "";
    var tip = document.createElement("div");
    tip.className = isWarn ? "voter-empty-msg is-warn" : "voter-empty-msg";
    tip.textContent = msg;
    list.appendChild(tip);
  }
  function renderVoterResult(parsed) {
    voterState.parsed = parsed;
    var totalN = typeof parsed.totalCount === "number" ? parsed.totalCount : parsed.voters.length;
    var activeN = typeof parsed.activeCount === "number" ? parsed.activeCount : parsed.voters.length;
    if ($("voterSheetTitle"))
      $("voterSheetTitle").textContent = (parsed.node || "节点") + " 实时选票";
    var conclData = formatVoterConclusion(parsed);
    if ($("voterSheetSub")) {
      $("voterSheetSub").textContent = conclData.subline || parsed.voteTypeText + " · " + activeN + " 条有效 / 共 " + totalN + " 条";
    }
    var concl = $("voterConclusionBanner");
    if (concl) {
      concl.hidden = false;
      concl.className = "voter-conclusion-banner tone-" + (conclData.tone || "ok");
      concl.textContent = conclData.headline;
    }
    var sum = $("voterSummaryCard");
    if (sum) {
      sum.hidden = false;
      if ($("voterEffVal"))
        $("voterEffVal").textContent = parsed.effectiveValText || "—";
      if ($("voterWinnerText")) {
        if (parsed.forceActive) {
          $("voterWinnerText").textContent = "强制覆盖 · " + (parsed.forceValText || "—");
        } else if (parsed.isTied && parsed.winners && parsed.winners.length > 1) {
          var preview = parsed.winners.slice(0, 2).map(function(w) {
            return w.label;
          }).join(" / ");
          $("voterWinnerText").textContent = "并列胜出（" + parsed.winners.length + " 项）：" + preview + (parsed.winners.length > 2 ? "…" : "");
        } else if (parsed.effectiveClient) {
          $("voterWinnerText").textContent = parsed.effectiveClientLabel + " (" + parsed.effectiveClient + ")";
        } else if (parsed.winners && parsed.winners.length === 1) {
          $("voterWinnerText").textContent = parsed.winners[0].label + " (" + parsed.winners[0].client + ")";
        } else {
          $("voterWinnerText").textContent = activeN > 0 ? "共 " + activeN + " 条激活票（无单一胜出）" : "无活跃投票";
        }
      }
    }
    var fb = $("voterForceBanner");
    if (fb) {
      if (parsed.forceActive) {
        fb.hidden = false;
        fb.textContent = "当前节点处于强制覆盖态（DEBUG_FORCE_CLIENT = " + (parsed.forceValText || parsed.forceVal || "—") + "），下方普通内核选票已暂被旁路。";
      } else {
        fb.hidden = true;
        fb.textContent = "";
      }
    }
    var list = $("voterList");
    if (!list)
      return;
    list.textContent = "";
    if (!parsed.voters.length) {
      var empty = document.createElement("div");
      empty.className = "voter-empty-msg";
      empty.textContent = "当前没有活跃的投票者（节点处于默认放行/空闲态）。";
      list.appendChild(empty);
      return;
    }
    for (var i = 0;i < parsed.voters.length; i++) {
      var v = parsed.voters[i];
      var row = document.createElement("div");
      row.className = "voter-row" + (v.isWinner ? " is-winner" : "") + (!v.enabled ? " is-disabled" : "");
      var left = document.createElement("div");
      left.className = "voter-row-main";
      var titleLine = document.createElement("div");
      titleLine.className = "voter-row-title";
      var labelEl = document.createElement("span");
      labelEl.className = "voter-row-label";
      labelEl.textContent = v.label;
      titleLine.appendChild(labelEl);
      if (v.isWinner) {
        var badge = document.createElement("span");
        badge.className = "voter-win-tag";
        badge.textContent = parsed.isTied ? "并列胜出" : "当前胜出";
        titleLine.appendChild(badge);
      }
      var codeEl = document.createElement("span");
      codeEl.className = "voter-row-client";
      codeEl.textContent = v.client + (v.enabled ? "" : " · 未激活");
      left.appendChild(titleLine);
      left.appendChild(codeEl);
      var valEl = document.createElement("b");
      valEl.className = "voter-row-val";
      valEl.textContent = v.valText;
      row.appendChild(left);
      row.appendChild(valEl);
      list.appendChild(row);
    }
  }
  async function loadNodeVoters(nodeName) {
    var target = String(nodeName || "").trim();
    if (!isVotableNodeName(target)) {
      target = "UFCS_CURR";
    }
    voterState.node = target;
    voterState.parsed = null;
    var gen = ++voterState.reqGen;
    renderVoterQuickBar(target);
    if ($("voterSheetTitle"))
      $("voterSheetTitle").textContent = target + " 实时选票";
    if ($("voterSheetSub"))
      $("voterSheetSub").textContent = "正在只读采集内核选票…";
    renderVoterEmpty("正在读取 " + target + " 的实时投票者…", false);
    if (!hasKsu()) {
      if ($("voterSheetSub"))
        $("voterSheetSub").textContent = "离线预览模式";
      renderVoterEmpty("当前处于无 KernelSU 离线预览环境，实机打开后可按需读取内核实时选票。", false);
      return false;
    }
    var res = await execAsync(sh("node_voters " + shQuote(target)), 12000);
    if (gen !== voterState.reqGen)
      return false;
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      var code = String(kv && kv.CODE || "").trim();
      if (code === "unknown_cmd") {
        if ($("voterSheetSub"))
          $("voterSheetSub").textContent = "等待后端升级至 V3.3.0";
        renderVoterEmpty("当前运行的模块后端尚未包含 node_voters 子命令；刷入 V3.3.0 主控后端后即可一键透视全部实时选票。", true);
      } else if (code === "node_not_found") {
        if ($("voterSheetSub"))
          $("voterSheetSub").textContent = "节点不可用";
        renderVoterEmpty("当前内核未暴露 " + target + " 投票节点，可点击上方快捷标签查看其他核心节点。", true);
      } else {
        if ($("voterSheetSub"))
          $("voterSheetSub").textContent = "读取失败";
        renderVoterEmpty(formatCmdError(res, kv, "读取实时选票失败"), true);
      }
      return false;
    }
    var parsed = parseNodeVotersKv(kv);
    if (!parsed.node)
      parsed.node = target;
    renderVoterResult(parsed);
    return true;
  }
  function openVoterSheet(nodeName) {
    var layer = $("voterSheet");
    if (!layer)
      return;
    var sheet = layer.querySelector(".mx-sheet");
    if (!sheet)
      return;
    var wasHidden = layer.hidden;
    layer.classList.remove("is-open");
    sheet.classList.remove("is-in", "is-out");
    layer.hidden = false;
    if (wasHidden)
      layerBackPush("voterSheet");
    syncScrollLock();
    pushModalFocus(layer);
    var started = false;
    function startAnim() {
      if (started)
        return;
      started = true;
      layer.classList.add("is-open");
      sheet.classList.add("is-in");
    }
    requestAnimationFrame(function() {
      requestAnimationFrame(startAnim);
    });
    setTimeout(startAnim, 32);
    loadNodeVoters(nodeName || voterState.node || "UFCS_CURR").catch(function() {});
  }
  function closeVoterSheet() {
    var layer = $("voterSheet");
    if (!layer || layer.hidden)
      return;
    if (layerBackRequestClose("voterSheet"))
      return;
    voterState.reqGen++;
    var sheet = layer.querySelector(".mx-sheet");
    if (sheet) {
      sheet.classList.remove("is-in");
      sheet.classList.add("is-out");
    }
    layer.classList.remove("is-open");
    setTimeout(function() {
      layer.hidden = true;
      if (sheet)
        sheet.classList.remove("is-out");
      popModalFocus(layer);
      syncScrollLock();
    }, 240);
  }
  function refreshVoterSheet() {
    if (!voterState.node)
      return;
    loadNodeVoters(voterState.node).then(function(ok) {
      if (ok)
        toast("实时选票已刷新");
    }).catch(function() {});
  }
  function copyVoterSnapshot() {
    if (!voterState.parsed) {
      toast("暂无可复制的选票快照");
      return;
    }
    var text = formatVotersSnapshot(voterState.parsed);
    if (!text) {
      toast("暂无可复制的选票快照");
      return;
    }
    var fallback = function() {
      try {
        var ta = document.createElement("textarea");
        ta.value = text;
        ta.style.position = "fixed";
        ta.style.opacity = "0";
        document.body.appendChild(ta);
        ta.select();
        var ok = document.execCommand("copy");
        document.body.removeChild(ta);
        toast(ok ? "已复制选票排障快照" : "复制失败，请手动截图");
      } catch (e) {
        toast("复制失败，请手动截图");
      }
    };
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(function() {
          toast("已复制选票排障快照");
        }, fallback);
        return;
      }
    } catch (e) {}
    fallback();
  }
  function renderNodesFromLines(lines) {
    var host = $("nodesList");
    var mmiVal = null;
    var favs = [];
    var effMap = {};
    for (var i = 0;i < lines.length; i++) {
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
    function appendNodeRow(name, isForced, metaPrefix, metaBold, metaSuffix, tappable) {
      var row = document.createElement(tappable ? "button" : "div");
      if (tappable) {
        row.type = "button";
        row.setAttribute("data-voter-node", name);
        row.addEventListener("click", function() {
          openVoterSheet(name);
        });
      }
      row.className = "node-item" + (isForced ? " forced" : "") + (tappable ? " is-tappable" : "");
      var nEl = document.createElement("span");
      nEl.className = "node-name";
      nEl.textContent = name;
      var mEl = document.createElement("span");
      mEl.className = "node-meta";
      mEl.appendChild(document.createTextNode(metaPrefix));
      var bEl = document.createElement("b");
      bEl.textContent = metaBold;
      mEl.appendChild(bEl);
      if (metaSuffix)
        mEl.appendChild(document.createTextNode(metaSuffix));
      row.appendChild(nEl);
      row.appendChild(mEl);
      if (tappable) {
        var chev = document.createElement("span");
        chev.className = "node-chev";
        chev.setAttribute("aria-hidden", "true");
        chev.textContent = "›";
        row.appendChild(chev);
      }
      host.appendChild(row);
    }
    if (mmiVal !== null) {
      appendNodeRow("mmi_charging_enable", mmiVal === "0", "当前 ", mmiVal, "", false);
    }
    for (var j = 0;j < favs.length; j++) {
      var n = favs[j];
      var eff = effMap[n.name] || "NA";
      appendNodeRow(n.name, n.fa === "1", "force=", n.fa + ":" + n.fv, " · eff=" + eff, isVotableNodeName(n.name));
    }
    var subEl = $("nodesSubtitle");
    if (subEl && favs.length > 0) {
      subEl.textContent = favs.length + " 个核心强控节点 · 点击查看实时选票";
    }
    if (!host.childNodes.length) {
      var empty = document.createElement("div");
      empty.className = "empty-tip";
      empty.textContent = "未能读取节点信息";
      host.appendChild(empty);
    }
  }
  async function loadDiag(includeCsvChart) {
    var res = await execAsync(sh("diag"));
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      if (hasKsu())
        toast(formatCmdError(res, kv, "加载诊断信息失败"));
      return false;
    }
    var raw = String(res.out || "");
    var split = raw.split(/\r?\n---BEGIN---(?:\r?\n|$)/);
    var headLines = split[0].split(/\r?\n/);
    renderNodesFromLines(headLines);
    var firstCsv = renderCsvSelectFromLines(headLines);
    state.rawLogs = split.length > 1 ? split.slice(1).join(`
---BEGIN---
`) : "(暂无日志)";
    renderLogs();
    if (includeCsvChart && firstCsv) {
      await loadCsvData(firstCsv);
    }
    loadAdvInfo(false).catch(function() {});
    runConflictScan(false).catch(function() {});
    loadStorageStats().catch(function() {});
    return true;
  }
  var conflictBusy = false;
  var CONFLICT_DOMAIN_LABELS = {
    charging: "充电控流",
    shell_temp: "门控壳温注入",
    zram: "ZRAM / LZ4KDS",
    touch: "触控采样率",
    jierong: "电池解容",
    volume: "媒体音量"
  };
  async function resolveConflict(action, id, domains) {
    var res = await execAsync(sh("conflict_resolve " + action + " " + shQuote(id) + " " + shQuote(domains)));
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      toast(formatCmdError(res, kv, "冲突裁决失败"));
      return false;
    }
    toast(kv.REBOOT_REQUIRED === "1" ? "已保存，重启后生效" : "已生效");
    await runConflictScan(false);
    if (hooks && typeof hooks.loadStatus === "function") {
      try {
        await hooks.loadStatus(true);
      } catch (e) {}
    }
    return true;
  }
  function renderConflictReport(kv) {
    var badge = $("conflictBadge");
    var list = $("conflictList");
    if (!list)
      return;
    list.textContent = "";
    var total = Number(kv && kv.CONFLICT_COUNT) || 0;
    var high = Number(kv && kv.HIGH_COUNT) || 0;
    var scanned = Number(kv && kv.SCANNED_MODULES) || 0;
    var scanTime = formatClockHm(Date.now());
    state.lastConflictScanAt = scanTime;
    writeUiPref(UI_CONFLICT_LAST_SCAN_KEY, scanTime);
    if ($("conflictLastScanTip")) {
      $("conflictLastScanTip").textContent = "上次检查时间：" + scanTime + " · 已扫描 " + scanned + " 个模块（只读检测，绝不静默篡改配置）";
    }
    if (badge) {
      badge.className = "badge";
      if (total === 0) {
        badge.classList.add("ok");
        badge.textContent = "无冲突 · 已扫 " + scanned;
      } else if (high > 0) {
        badge.classList.add("danger");
        badge.textContent = high + " 高危 / 共 " + total;
      } else {
        badge.classList.add("warn");
        badge.textContent = total + " 项重叠";
      }
    }
    var dirConf = $("dirDiagConflictsVal");
    if (dirConf) {
      dirConf.classList.remove("is-ok", "is-warn", "is-muted");
      if (total === 0) {
        dirConf.textContent = "无冲突 · " + scanned + " 模块";
        dirConf.classList.add("is-ok");
      } else if (high > 0) {
        dirConf.textContent = high + " 高危 / 共 " + total;
        dirConf.classList.add("is-warn");
      } else {
        dirConf.textContent = total + " 项重叠";
        dirConf.classList.add("is-warn");
      }
    }
    if (total === 0) {
      var okBox = document.createElement("div");
      okBox.className = "conflict-item is-ok";
      var okHead = document.createElement("div");
      okHead.className = "conflict-item-head";
      var okTitle = document.createElement("b");
      okTitle.textContent = "未发现明显冲突模块";
      okHead.appendChild(okTitle);
      var okDesc = document.createElement("p");
      okDesc.textContent = "已只读扫描 " + scanned + " 个其他模块；导出脱敏诊断包时会自动附带完整模块清单（02_state/conflicts.txt）。";
      okBox.appendChild(okHead);
      okBox.appendChild(okDesc);
      list.appendChild(okBox);
      return;
    }
    for (var i = 1;i <= total; i++) {
      var id = String(kv && kv["CONFLICT_" + i + "_ID"] || "").trim();
      var name = String(kv && kv["CONFLICT_" + i + "_NAME"] || id).trim();
      var ver = String(kv && kv["CONFLICT_" + i + "_VERSION"] || "").trim();
      var level = String(kv && kv["CONFLICT_" + i + "_LEVEL"] || "warn").trim();
      var reason = String(kv && kv["CONFLICT_" + i + "_REASON"] || "存在潜在功能重叠").trim();
      var domains = String(kv && kv["CONFLICT_" + i + "_DOMAINS"] || "").trim();
      var yielded = String(kv && kv["CONFLICT_" + i + "_OUR_YIELDED"] || "0") === "1";
      var acked = String(kv && kv["CONFLICT_" + i + "_ACKED"] || "0") === "1";
      if (!id)
        continue;
      var row = document.createElement("div");
      row.className = "conflict-item" + (level === "high" ? " is-high" : "");
      var head = document.createElement("div");
      head.className = "conflict-item-head";
      var title = document.createElement("b");
      title.textContent = name + (name !== id ? " (" + id + ")" : "") + (ver ? " " + ver : "");
      var pill = document.createElement("span");
      pill.className = "node-pill " + (level === "high" ? "warn" : "offline");
      if (acked) {
        pill.className = "node-pill offline";
        pill.textContent = "已确认保留对方";
      } else if (yielded) {
        pill.className = "node-pill warn";
        pill.textContent = "已自动避让";
      } else {
        pill.textContent = level === "high" ? "高危冲突" : "重叠提醒";
      }
      head.appendChild(title);
      head.appendChild(pill);
      var desc = document.createElement("p");
      desc.textContent = reason;
      row.appendChild(head);
      row.appendChild(desc);
      if (domains) {
        var domBox = document.createElement("div");
        domBox.className = "conflict-domains";
        var dl = domains.split(",");
        var domLabels = [];
        for (var di = 0;di < dl.length; di++) {
          var dk = String(dl[di] || "").trim();
          if (!dk)
            continue;
          var label = CONFLICT_DOMAIN_LABELS[dk] || dk;
          domLabels.push(label);
          var b = document.createElement("span");
          b.className = "conflict-domain-badge";
          b.textContent = label;
          domBox.appendChild(b);
        }
        row.appendChild(domBox);
        var actBox = document.createElement("div");
        actBox.className = "conflict-actions";
        var btnDel = document.createElement("button");
        btnDel.type = "button";
        btnDel.className = "miuix-btn primary small";
        btnDel.textContent = "标记卸载该模块并启用本功能";
        btnDel.addEventListener("click", function(idv, domv, namev) {
          return function() {
            openModal("确认标记卸载冲突模块", "仅为该模块写入 disable + remove 标记（绝不删除其文件），重启后由管理器调用其 uninstall.sh 正规卸载；同时开启本模块对应功能：" + namev + "。", function() {
              resolveConflict("uninstall_theirs", idv, domv);
            });
          };
        }(id, domains, domLabels.join(" / ") || domains));
        var btnKeep = document.createElement("button");
        btnKeep.type = "button";
        btnKeep.className = "miuix-btn neutral small";
        btnKeep.textContent = "保留该模块（停用本模块冲突项）";
        btnKeep.addEventListener("click", function(idv, domv) {
          return function() {
            resolveConflict("keep_theirs", idv, domv);
          };
        }(id, domains));
        actBox.appendChild(btnDel);
        actBox.appendChild(btnKeep);
        row.appendChild(actBox);
      }
      list.appendChild(row);
    }
  }
  async function runConflictScan(showToast) {
    if (conflictBusy)
      return false;
    conflictBusy = true;
    var btn = $("conflictScanBtn");
    if (btn) {
      btn.disabled = true;
      btn.textContent = "检测中…";
    }
    try {
      var res = await execAsync(sh("conflicts"));
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        if (showToast && hasKsu())
          toast(formatCmdError(res, kv, "冲突检测失败"));
        return false;
      }
      renderConflictReport(kv);
      if (showToast) {
        var cnt = Number(kv.CONFLICT_COUNT) || 0;
        toast(cnt === 0 ? "冲突检测完成：未发现明显冲突模块" : "冲突检测完成：发现 " + cnt + " 个潜在冲突模块");
      }
      return true;
    } finally {
      conflictBusy = false;
      if (btn) {
        btn.disabled = false;
        btn.textContent = "一键检测冲突模块";
      }
    }
  }
  function setAdvText(id, text) {
    var el = $(id);
    if (!el)
      return;
    var s = String(text == null ? "" : text).trim();
    el.textContent = s || "—";
  }
  function renderAdvInfo(kv) {
    kv = kv || {};
    var proto = String(kv.PROTOCOL_TYPE || "").trim();
    var fast = String(kv.FAST_CHG_TYPE || "").trim();
    var protoBits = [];
    if (proto) {
      if (proto === "0")
        protoBits.push("未握手 / 5V");
      else
        protoBits.push(proto);
    }
    if (fast && fast !== proto && fast !== "0")
      protoBits.push("fast=" + fast);
    if (!protoBits.length && kv.CHARGE_TYPE)
      protoBits.push("type=" + kv.CHARGE_TYPE);
    setAdvText("advProto", protoBits.join(" · "));
    var dirAdv = $("dirDiagAdvVal");
    if (dirAdv) {
      dirAdv.classList.remove("is-ok", "is-warn", "is-muted");
      if (protoBits.length && proto !== "0") {
        dirAdv.textContent = protoBits[0];
        dirAdv.classList.add("is-ok");
      } else {
        dirAdv.textContent = "待插电 / 点击查看";
        dirAdv.classList.add("is-muted");
      }
    }
    var adapterBits = [];
    if (String(kv.ADAPTER_T || "").trim())
      adapterBits.push("适配器 " + String(kv.ADAPTER_T).trim());
    var ap = Number(kv.ADAPTER_POWER_MW);
    if (isFinite(ap) && ap > 0)
      adapterBits.push((ap / 1000).toFixed(1) + "W");
    if (String(kv.EMARK_CABLE_TYPE || "").trim())
      adapterBits.push("线材 " + String(kv.EMARK_CABLE_TYPE).trim());
    var ep = Number(kv.EMARK_POWER_MW);
    if (isFinite(ep) && ep > 0)
      adapterBits.push("eMark " + (ep / 1000).toFixed(1) + "W");
    setAdvText("advAdapter", adapterBits.join(" · "));
    var pdBits = [];
    if (String(kv.PPS_PDO_ACTIVE || "").trim())
      pdBits.push("PPS " + String(kv.PPS_PDO_ACTIVE).trim());
    if (String(kv.UFCS_PDOS || "").trim())
      pdBits.push("UFCS " + String(kv.UFCS_PDOS).trim());
    if (String(kv.PPS_PDOS || "").trim())
      pdBits.push("PPS组 " + String(kv.PPS_PDOS).trim());
    if (String(kv.PD_SOURCE_CAPS || "").trim())
      pdBits.push("PD " + String(kv.PD_SOURCE_CAPS).trim());
    if (!pdBits.length) {
      if (String(kv.UFCS_VOTERS || "").trim())
        pdBits.push("UFCS voters " + String(kv.UFCS_VOTERS).trim());
      if (String(kv.PPS_VOTERS || "").trim())
        pdBits.push("PPS voters " + String(kv.PPS_VOTERS).trim());
    }
    setAdvText("advPdSummary", pdBits.join(" · "));
    var busBits = [];
    if (String(kv.VBUS_MV || "").trim())
      busBits.push(String(kv.VBUS_MV).trim() + " mV");
    if (String(kv.IBAT_RAW_MA || "").trim())
      busBits.push(String(kv.IBAT_RAW_MA).trim() + " mA");
    setAdvText("advBus", busBits.join(" / "));
    var impBits = [];
    if (String(kv.INPUT_R_MOHM || "").trim())
      impBits.push("输入 " + String(kv.INPUT_R_MOHM).trim() + " mΩ");
    if (String(kv.MOS_R_MOHM || "").trim())
      impBits.push("MOS " + String(kv.MOS_R_MOHM).trim() + " mΩ");
    setAdvText("advImpedance", impBits.join(" · "));
  }
  async function loadAdvInfo(refresh) {
    function noticeInCard(key, level, msg, retry) {
      var card = $("advInfoCard");
      if (!card)
        return;
      var old = card.querySelector('[data-load-err-for="' + key + '"]');
      if (old && old.parentNode)
        old.parentNode.removeChild(old);
      if (!msg)
        return;
      var n = createInlineNotice(level || "warn", msg, { label: "重试", onClick: retry || function() {} });
      n.setAttribute("data-load-err-for", key);
      var grid = card.querySelector(".kv-grid");
      if (grid && grid.parentNode)
        grid.parentNode.insertBefore(n, grid);
      else
        card.appendChild(n);
    }
    try {
      var res = await execAsync(sh(refresh ? "adv_info refresh" : "adv_info"));
      var kv = parseKV(res.out);
      if (!isCmdOk(res, kv)) {
        var msg = formatCmdError(res, kv, "读取握手信息失败");
        noticeInCard("advInfo", "warn", "握手信息读取失败：" + msg + "（显示为上次读数）", function() {
          loadAdvInfo(refresh);
        });
        if (hasKsu() && refresh)
          toast(msg);
        return false;
      }
      noticeInCard("advInfo", "", "");
      renderAdvInfo(kv);
      if (kv.ADV_REFRESH_MISS === "1") {
        noticeInCard("advInfoMiss", "warn", "本次实时抓取未命中，显示的是上次握手缓存", function() {
          loadAdvInfo(true);
        });
        var dirAdv = $("dirDiagAdvVal");
        if (dirAdv) {
          dirAdv.classList.remove("is-ok", "is-muted");
          dirAdv.classList.add("is-warn");
          dirAdv.textContent = "上次握手缓存";
        }
      } else {
        noticeInCard("advInfoMiss", "", "");
      }
      return true;
    } catch (e) {
      noticeInCard("advInfo", "warn", "握手信息读取异常（显示为上次读数）", function() {
        loadAdvInfo(refresh);
      });
      return false;
    }
  }
  function triggerLoadDiag(includeCsvChart) {
    if (state.csvLoading)
      return;
    state.csvLoading = true;
    loadDiag(includeCsvChart).then(function(ok) {
      if (ok && includeCsvChart)
        state.csvLoaded = true;
      state.csvLoading = false;
    }, function() {
      state.csvLoading = false;
    });
  }
  async function loadNodes() {
    var res = await execAsync(sh("nodes"));
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      if (hasKsu())
        toast(formatCmdError(res, kv, "读取节点失败"));
      return false;
    }
    renderNodesFromLines(String(res.out || "").split(/\r?\n/));
    return true;
  }
  async function loadLogs() {
    var res = await execAsync(sh("logs 120"));
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      if (hasKsu())
        toast(formatCmdError(res, kv, "读取日志失败"));
      return false;
    }
    state.rawLogs = kv._BODY || "(暂无日志)";
    renderLogs();
    return true;
  }
  function renderLogs() {
    var lines = String(state.rawLogs || "").split(/\r?\n/);
    var f = state.logFilter;
    var filtered = [];
    for (var i = 0;i < lines.length; i++) {
      var l = lines[i];
      if (!l)
        continue;
      if (f === "events") {
        if (/ENGAGE|RE-ENGAGE|CAP |CV_ONLY|CV_UNLATCH|HIGH_TEMP_RELEASE|HIGH_TEMP_HOLD|HIGH_TEMP_BOOT_HOLD|HIGH_TEMP_RESUME|TIMER_RESET|TERMINATE|DONE_FULL_RESUME|WARM_HOOK|FULL_HOOK|LADDER_HOOK|LADDER_MV|BUS_DROP|DROP_RESET|DROP_DECAY|FAILSAFE|HARD_RED|EMERG|PROTO_SWITCH|PROTO_LOST|UFCS_ENABLE|VOOC_ENABLE|PPS_ENABLE|ALL_PROTOCOLS_DISABLED|STOP_AND_CLEAR|TFG_PROTECT|TFG_DERATE|PPS_FLOOR_RELIEF|TR_GRACE_EXIT|SVOOC_TR_LATCH|SVOOC_TR_VERIFY|SVOOC_INIT_CAP|SHELL_INJECT|PLC_BYPASS|PLC_RESUME|SOFT_CAP_LOCK|FAILSAFE_BREAKER|HIGH_R_MODE|IR_DROP_HOLD|LOW_TEMP_HOLD|LOW_TEMP_RELEASE|LOW_TEMP_RESUME|start /.test(l))
          filtered.push(l);
      } else if (f === "warn") {
        if (/FAILSAFE|HARD_RED|EMERG|BUS_DROP|DROP_GATE|drop limit|HIGH_TEMP_RELEASE|HIGH_TEMP_HOLD|HIGH_TEMP_BOOT_HOLD|LADDER_HOOK_DEAD|ALL_PROTOCOLS_DISABLED|STOP_AND_CLEAR|FAIL|ERROR|MISSING|REPLUG|RELEASE_ALL|CLEANUP|PROTO_LOST|TFG_PROTECT|TFG_DERATE|PPS_FLOOR_RELIEF|TR_GRACE_EXIT|SVOOC_TR_LATCH|SHELL_INJECT|FAILSAFE_BREAKER|IR_DROP_HOLD|LOW_TEMP_HOLD/.test(l))
          filtered.push(l);
      } else {
        filtered.push(l);
      }
    }
    $("logPre").textContent = filtered.length ? filtered.join(`
`) : "(当前过滤条件下无日志)";
  }
  var updateInfo = {
    localVersion: "",
    localCode: 0,
    remote: null,
    busy: false,
    cancelled: false,
    apkUrl: "",
    apkSha256: "",
    apkCode: 0,
    dlGen: 0
  };
  function updateErrText(e) {
    var msg = e && e.message || String(e || "");
    return UPDATE_ERR[msg] || msg;
  }
  function parseModulePropText(t) {
    var out = { version: "", versionCode: 0, updateJson: "" };
    var lines = String(t || "").split(/\r?\n/);
    for (var i = 0;i < lines.length; i++) {
      var m = /^([A-Za-z0-9_]+)=(.*)$/.exec(lines[i].trim());
      if (!m)
        continue;
      if (m[1] === "version")
        out.version = m[2].trim();
      else if (m[1] === "versionCode")
        out.versionCode = parseInt(m[2], 10) || 0;
      else if (m[1] === "updateJson")
        out.updateJson = m[2].trim();
    }
    return out;
  }
  function readLocalModuleProp() {
    return execAsync("cat " + shQuote(moduleDir + "/module.prop"), 8000).then(function(r) {
      if (r.code !== 0)
        return null;
      return parseModulePropText(r.out);
    });
  }
  function setUpdateStatus(text, isErr) {
    var el = $("updateStatus");
    if (!el)
      return;
    el.textContent = text;
    if (isErr)
      el.classList.add("err");
    else
      el.classList.remove("err");
  }
  function isSha256Hex(s) {
    return /^[a-fA-F0-9]{64}$/.test(String(s || ""));
  }
  function isAllowedUpdateUrl(u) {
    var s = String(u || "");
    if (!s || /[\s'"\\`$;&|<>()]/.test(s))
      return false;
    try {
      var url = new URL(s);
      if (url.protocol !== "https:")
        return false;
      if (url.username || url.password)
        return false;
      if (url.port && url.port !== "443")
        return false;
      return UPDATE_HOSTS.indexOf(url.hostname.toLowerCase()) >= 0;
    } catch (e) {
      return false;
    }
  }
  function fmtBytes(n) {
    n = Number(n) || 0;
    if (n >= 1048576)
      return (n / 1048576).toFixed(1) + " MB";
    if (n >= 1024)
      return Math.round(n / 1024) + " KB";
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
        navigator.clipboard.writeText(text).then(function() {
          toast("已复制");
        }, fallback);
        return;
      }
    } catch (e) {}
    fallback();
  }
  function fetchWithTimeout(url, ms) {
    if (typeof AbortController === "function") {
      var ctrl = new AbortController;
      var timer = setTimeout(function() {
        ctrl.abort();
      }, ms);
      return fetch(url, { cache: "no-store", signal: ctrl.signal }).then(function(r) {
        clearTimeout(timer);
        return r;
      }, function(e) {
        clearTimeout(timer);
        throw e;
      });
    }
    return Promise.race([
      fetch(url, { cache: "no-store" }),
      new Promise(function(_, reject) {
        setTimeout(function() {
          reject(new Error("timeout"));
        }, ms);
      })
    ]);
  }
  function fetchUpdateJson(urls) {
    var i = 0;
    function next() {
      if (i >= urls.length)
        return Promise.reject(new Error("fetch_failed"));
      var u = urls[i++];
      return fetchWithTimeout(u, 15000).then(function(r) {
        if (!r.ok)
          throw new Error("HTTP " + r.status);
        return r.json();
      }).catch(function() {
        return next();
      });
    }
    return next();
  }
  function hideUpdateChangelog() {
    var box = $("updateChangelog");
    if (box) {
      box.hidden = true;
      box.textContent = "";
    }
  }
  function loadUpdateChangelog(remote) {
    var box = $("updateChangelog");
    if (!box)
      return;
    var u = remote && remote.changelog ? String(remote.changelog) : "";
    if (!u) {
      hideUpdateChangelog();
      return;
    }
    box.hidden = false;
    if (!isAllowedUpdateUrl(u)) {
      box.textContent = "更新说明：" + u;
      return;
    }
    box.textContent = "正在读取更新说明…";
    fetchWithTimeout(u, 1e4).then(function(r) {
      if (!r.ok)
        throw new Error("HTTP " + r.status);
      return r.text();
    }).then(function(t) {
      t = String(t || "").trim();
      if (t.length > 3000)
        t = t.slice(0, 3000) + `
…`;
      box.textContent = t || "更新说明：" + u;
    }).catch(function() {
      box.textContent = "更新说明：" + u;
    });
  }
  var dlPathCache = {};
  function dlPaths(gen) {
    if (dlPathCache[gen])
      return dlPathCache[gen];
    var rnd = Math.floor(Math.random() * 2147483647).toString(36);
    var dir = moduleDir + "/logs/.dl_" + gen + "_" + rnd;
    var p = {
      dir,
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
      'if [ "$DL" = curl ]; then ',
      "TOT=$(curl -fsIL --proto '=https' --proto-redir '=https' --max-redirs 5 --connect-timeout 20 --max-time 30 " + q + ` 2>/dev/null | tr 'A-Z' 'a-z' | awk '/^content-length:/{v=$2} END{gsub(/\\r/,"",v);print v}'); `,
      'echo "$TOT" > ' + shQuote(p.total) + "; ",
      "curl -fL --proto '=https' --proto-redir '=https' --max-redirs 5 --connect-timeout 20 --max-time 600 -o " + shQuote(p.bin) + " " + q + " & CPID=$!; ",
      'elif [ -n "$DL" ]; then ',
      '"$DL" wget -O ' + shQuote(p.bin) + " " + q + " & CPID=$!; ",
      "else echo 127 > " + shQuote(p.rc) + "; exit 127; fi; ",
      'echo "$CPID" > ' + shQuote(p.pid) + "; ",
      'wait "$CPID"; echo $? > ' + shQuote(p.rc) + " ) >/dev/null 2>&1 & ",
      "echo $! > " + shQuote(p.job)
    ].join("");
  }
  function killDownloadProcess(gen) {
    var p = dlPaths(gen);
    return execAsync("J=$(cat " + shQuote(p.job) + " 2>/dev/null); P=$(cat " + shQuote(p.pid) + " 2>/dev/null); " + 'for X in "$P" "$J"; do [ -n "$X" ] && kill "$X" 2>/dev/null; done; ' + "sleep 0.2 2>/dev/null || sleep 1; " + 'for X in "$P" "$J"; do [ -n "$X" ] && kill -9 "$X" 2>/dev/null; done; ' + 'pkill -f "menghua_dl_' + gen + '\\.bin" 2>/dev/null; ' + "rm -rf " + shQuote(p.dir) + "; true", 8000);
  }
  function checkApkUpdate(remote) {
    var btn = $("updateApkBtn");
    var hashEl = $("updateApkHash");
    var appCode = 0;
    try {
      if (window.ksu && typeof window.ksu.appVersionCode === "function") {
        appCode = Number(window.ksu.appVersionCode()) || 0;
      }
    } catch (e) {
      appCode = 0;
    }
    updateInfo.apkUrl = "";
    updateInfo.apkSha256 = "";
    updateInfo.apkCode = 0;
    if (btn) {
      btn.hidden = true;
      btn.title = "";
    }
    if (hashEl) {
      hashEl.hidden = true;
      hashEl.textContent = "";
    }
    if (!appCode || !remote || !remote.apkUrl || !remote.apkSha256)
      return false;
    if (!isSha256Hex(remote.apkSha256) || !isAllowedUpdateUrl(remote.apkUrl))
      return false;
    var apkCode = Number(remote.apkVersionCode) || Number(remote.versionCode) || 0;
    if (!(apkCode > appCode))
      return false;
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
    if (updateInfo.busy)
      return;
    updateInfo.busy = true;
    updateInfo.cancelled = false;
    var checkBtn = $("updateCheckBtn");
    if (checkBtn)
      checkBtn.disabled = true;
    setUpdateStatus("正在检查更新…", false);
    readLocalModuleProp().then(function(local) {
      if (!local)
        throw new Error("read_prop_failed");
      updateInfo.localVersion = local.version || "";
      updateInfo.localCode = local.versionCode || 0;
      if ($("updateCurrent")) {
        $("updateCurrent").textContent = local.version + "（" + local.versionCode + "）";
      }
      if ($("dirSettingsUpdateVal")) {
        $("dirSettingsUpdateVal").textContent = local.version || "—";
      }
      if ($("aboutVersion") && local.version) {
        $("aboutVersion").textContent = local.version + (local.versionCode ? "（" + local.versionCode + "）" : "");
      }
      return fetchUpdateJson(UPDATE_URLS);
    }).then(function(remote) {
      if (!remote || typeof remote.versionCode !== "number" || !remote.version) {
        throw new Error("bad_manifest");
      }
      if (!isSha256Hex(remote.sha256))
        throw new Error("manifest_no_sha256");
      if (!isAllowedUpdateUrl(remote.zipUrl))
        throw new Error("manifest_bad_url");
      updateInfo.remote = remote;
      var hasNew = remote.versionCode > updateInfo.localCode;
      if ($("updateInstallBtn"))
        $("updateInstallBtn").hidden = !hasNew;
      var apkNew = checkApkUpdate(remote);
      if (hasNew) {
        if ($("dirSettingsUpdateVal"))
          $("dirSettingsUpdateVal").textContent = "有新版本 " + remote.version;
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
    }).catch(function(e) {
      setUpdateStatus(updateErrText(e), true);
    }).then(function() {
      updateInfo.busy = false;
      if (checkBtn)
        checkBtn.disabled = false;
    });
  }
  function beginUpdateOp() {
    updateInfo.busy = true;
    updateInfo.cancelled = false;
    updateInfo.dlGen = (updateInfo.dlGen || 0) + 1;
    var cancelBtn = $("updateCancelBtn");
    if (cancelBtn) {
      cancelBtn.hidden = false;
      cancelBtn.disabled = false;
    }
    return updateInfo.dlGen;
  }
  function endUpdateOp(gen, btn) {
    if (updateInfo.dlGen !== gen)
      return;
    updateInfo.busy = false;
    updateInfo.cancelled = false;
    if (btn)
      btn.disabled = false;
    var cancelBtn = $("updateCancelBtn");
    if (cancelBtn) {
      cancelBtn.hidden = true;
      cancelBtn.disabled = false;
    }
  }
  function installUpdate() {
    var remote = updateInfo.remote;
    if (updateInfo.busy || !remote || !remote.zipUrl)
      return;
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
    if (btn)
      btn.disabled = true;
    setUpdateStatus("正在下载 " + remote.version + "…", false);
    var p = dlPaths(gen);
    execAsync(buildDownloadScript(String(remote.zipUrl), p), 15000).then(function() {
      return waitForDownload(600000, gen, remote.version);
    }).then(function() {
      if (cancelBtn)
        cancelBtn.hidden = true;
      setUpdateStatus("下载完成，正在校验…", false);
      return execAsync("sha256sum " + shQuote(p.bin), 15000);
    }).then(function(r) {
      if (r.code !== 0)
        throw new Error("sha_failed");
      var actual = String(r.out || "").trim().split(/\s+/)[0].toLowerCase();
      if (actual !== String(remote.sha256).toLowerCase())
        throw new Error("sha_mismatch");
      setUpdateStatus("校验通过，正在安装…", false);
      return execAsync("if [ -x /data/adb/ksu/bin/ksud ]; then /data/adb/ksu/bin/ksud module install " + shQuote(p.bin) + "; " + "elif command -v ksud >/dev/null 2>&1; then ksud module install " + shQuote(p.bin) + "; " + "elif [ -x /data/adb/magisk/magisk ]; then /data/adb/magisk/magisk --install-module " + shQuote(p.bin) + "; " + "elif command -v magisk >/dev/null 2>&1; then magisk --install-module " + shQuote(p.bin) + "; " + "else echo NO_INSTALLER; exit 3; fi", 120000);
    }).then(function(r) {
      if (r.code !== 0)
        throw new Error("install_failed");
      setUpdateStatus("安装完成，重启手机后生效", false);
      if ($("updateTip"))
        $("updateTip").textContent = "已安装 " + remote.version + "，请重启手机生效。";
      if (btn)
        btn.hidden = true;
    }).catch(function(e) {
      if (updateInfo.dlGen !== gen)
        return;
      setUpdateStatus(updateErrText(e), true);
    }).then(function() {
      return execAsync("rm -rf " + shQuote(p.dir), 8000).catch(function() {});
    }).then(function() {
      endUpdateOp(gen, btn);
    });
  }
  function installApkUpdate() {
    if (updateInfo.busy)
      return;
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
    if (btn)
      btn.disabled = true;
    setUpdateStatus("正在下载 APK…", false);
    var p = dlPaths(gen);
    execAsync(buildDownloadScript(url, p), 15000).then(function() {
      return waitForDownload(600000, gen, "APK");
    }).then(function() {
      setUpdateStatus("APK 下载完成，正在校验…", false);
      return execAsync("sha256sum " + shQuote(p.bin), 15000);
    }).then(function(r) {
      if (r.code !== 0)
        throw new Error("apk_sha_failed");
      var actual = String(r.out || "").trim().split(/\s+/)[0].toLowerCase();
      if (actual !== sha.toLowerCase())
        throw new Error("apk_sha_mismatch");
      setUpdateStatus("APK 校验通过，正在安装…", false);
      return execAsync("SZ=$(wc -c < " + shQuote(p.bin) + " 2>/dev/null | tr -d ' \\t\\r\\n'); " + `case "$SZ" in ''|*[!0-9]*) exit 2 ;; esac; ` + 'pm install -r -S "$SZ" < ' + shQuote(p.bin) + "; RC=$?; " + "rm -rf " + shQuote(p.dir) + "; exit $RC", 120000);
    }).then(function(r) {
      if (r.code !== 0)
        throw new Error("apk_install_failed");
      setUpdateStatus("APK 安装完成，重新打开即可生效", false);
      if (btn)
        btn.hidden = true;
    }).catch(function(e) {
      if (updateInfo.dlGen !== gen)
        return;
      setUpdateStatus(updateErrText(e), true);
    }).then(function() {
      return execAsync("rm -rf " + shQuote(p.dir), 8000).catch(function() {});
    }).then(function() {
      endUpdateOp(gen, btn);
    });
  }
  function cancelUpdate() {
    if (!updateInfo.busy)
      return;
    var gen = updateInfo.dlGen;
    updateInfo.cancelled = true;
    var cancelBtn = $("updateCancelBtn");
    if (cancelBtn)
      cancelBtn.disabled = true;
    setUpdateStatus("正在取消…", false);
    killDownloadProcess(gen);
  }
  function waitForDownload(maxMs, gen, label) {
    var start = Date.now();
    var p = dlPaths(gen);
    return new Promise(function(resolve, reject) {
      function stopped() {
        return updateInfo.cancelled || gen !== updateInfo.dlGen;
      }
      function failStopped() {
        reject(new Error("cancelled"));
      }
      function poll() {
        if (stopped()) {
          failStopped();
          return;
        }
        execAsync("R=''; [ -f " + shQuote(p.rc) + " ] && R=$(cat " + shQuote(p.rc) + " 2>/dev/null); " + "S=0; [ -f " + shQuote(p.bin) + " ] && S=$(wc -c < " + shQuote(p.bin) + " 2>/dev/null); " + "T=''; [ -f " + shQuote(p.total) + " ] && T=$(cat " + shQuote(p.total) + " 2>/dev/null); " + `printf '%s|%s|%s\\n' "$R" "$S" "$T"`, 5000).then(function(r) {
          if (stopped()) {
            failStopped();
            return;
          }
          var parts = String(r.out || "").trim().split("|");
          var rc = parts[0] ? parts[0].trim() : "";
          var done = parseInt(parts[1], 10) || 0;
          var total = parseInt(parts[2], 10) || 0;
          if (rc !== "") {
            if (rc === "0")
              resolve();
            else if (rc === "127")
              reject(new Error("no_downloader"));
            else
              reject(new Error("download_failed"));
            return;
          }
          if (done > 0) {
            var text = "正在下载 " + (label || "") + "… " + fmtBytes(done);
            if (total > 0)
              text += " / " + fmtBytes(total) + "（" + Math.min(100, Math.round(done * 100 / total)) + "%）";
            setUpdateStatus(text, false);
          }
          if (Date.now() - start > maxMs) {
            killDownloadProcess(gen).then(function() {
              reject(new Error("download_timeout"));
            });
            return;
          }
          setTimeout(poll, 1500);
        }).catch(function() {
          if (stopped()) {
            failStopped();
            return;
          }
          if (Date.now() - start > maxMs) {
            killDownloadProcess(gen).then(function() {
              reject(new Error("download_timeout"));
            });
            return;
          }
          setTimeout(poll, 1500);
        });
      }
      setTimeout(poll, 1000);
    });
  }
  function bindUpdate() {
    onEl("updateCheckBtn", "click", checkForUpdates);
    onEl("updateInstallBtn", "click", installUpdate);
    onEl("updateCancelBtn", "click", cancelUpdate);
    onEl("updateApkBtn", "click", installApkUpdate);
    onEl("updateApkHash", "click", function() {
      if (updateInfo.apkSha256)
        copyText(updateInfo.apkSha256);
    });
    readLocalModuleProp().then(function(local) {
      if (!local)
        return;
      updateInfo.localVersion = local.version || "";
      updateInfo.localCode = local.versionCode || 0;
      if ($("updateCurrent")) {
        $("updateCurrent").textContent = local.version + "（" + local.versionCode + "）";
      }
      if ($("dirSettingsUpdateVal")) {
        $("dirSettingsUpdateVal").textContent = local.version || "—";
      }
      if ($("aboutVersion") && local.version) {
        $("aboutVersion").textContent = local.version + (local.versionCode ? "（" + local.versionCode + "）" : "");
      }
    }).catch(function() {});
  }
  var DIAG_BUNDLE_ERR = {
    out_dir_not_found: "导出目录不存在（/sdcard/Download）",
    out_dir_not_writable: "导出目录不可写，请检查存储空间或权限",
    archive_failed: "打包失败（tar 返回错误）",
    archive_empty: "打包结果为空",
    log_dir_unavailable: "模块日志目录不可用",
    tmp_dir_unavailable: "临时目录创建失败",
    mkdir_failed: "创建 Download 导出目录失败",
    rename_failed: "诊断包生成后重命名失败，请检查存储空间或挂载状态",
    redact_failed: "脱敏过滤失败，已中止导出",
    invalid_repro_note: "问题复现说明超出长度上限或编码无效，请精简后重试"
  };
  var diagBundleBusy = false;
  var lastExportedBundlePath = "";
  function syncShareDiagBundleBtn() {
    var row = $("diagShareRow");
    var btn = $("shareDiagBundleBtn");
    if (!row || !btn)
      return;
    var f = getShellFeatures();
    var canShare = !!(lastExportedBundlePath && f && f.shareFile);
    row.hidden = !canShare;
  }
  function shareLastDiagBundle() {
    if (!lastExportedBundlePath) {
      toast("请先点击「一键导出脱敏诊断包」生成文件");
      return false;
    }
    var r = shareShellLocalFile(lastExportedBundlePath, "application/gzip", "分享梦华萤律脱敏诊断包");
    if (r === "ok") {
      toast("正在唤起系统分享面板…");
      return true;
    }
    if (r === "error:file_not_found") {
      toast("导出的诊断包已被移动或清理，请重新导出");
    } else if (r === "error:unsupported") {
      toast("原生系统分享仅在独立「萤律」App 内可用，管理器下请前往 /sdcard/Download 发送");
    } else {
      toast("拉起系统分享失败：" + (r || "error:unknown"));
    }
    return false;
  }
  function fmtBundleSize(n) {
    n = Number(n);
    if (!isFinite(n) || n < 0)
      return "未知大小";
    if (n >= 1048576)
      return (n / 1048576).toFixed(1) + " MB";
    if (n >= 1024)
      return (n / 1024).toFixed(1) + " KB";
    return n + " B";
  }
  function setDiagBundleResult(text, isErr) {
    var box = $("diagBundleResult");
    if (!box)
      return;
    box.textContent = text || "";
    box.hidden = !text;
    if (isErr)
      box.classList.add("err");
    else
      box.classList.remove("err");
  }
  function setDiagBundleBusy(on) {
    var btn = $("exportDiagBundleBtn");
    if (!btn)
      return;
    btn.disabled = !!on;
    btn.textContent = on ? "正在打包…" : "导出脱敏诊断包";
  }
  async function exportDiagBundle() {
    if (diagBundleBusy)
      return false;
    diagBundleBusy = true;
    lastExportedBundlePath = "";
    syncShareDiagBundleBtn();
    setDiagBundleBusy(true);
    setDiagBundleResult("正在打包脱敏诊断包…", false);
    try {
      var exportArgs = getBundleExportArgs();
      if (isBundleReproTruncated())
        toast("复现说明超出长度上限，已自动截断后导出");
      var res = await execAsync(shArgs(["diag_bundle"].concat(exportArgs)), 30000);
      var kv = parseKV(res.out);
      if (isCmdOk(res, kv)) {
        var p = kv.PATH || "";
        lastExportedBundlePath = p;
        setDiagBundleResult("已导出：" + p + `
体积：` + fmtBundleSize(kv.SIZE), false);
        syncShareDiagBundleBtn();
        toast("脱敏诊断包已导出");
        return true;
      }
      var code = String(kv && (kv.ERR || kv.CODE) || "");
      var msg = DIAG_BUNDLE_ERR[code] ? DIAG_BUNDLE_ERR[code] + "（" + code + "）" : formatCmdError(res, kv, "导出脱敏诊断包失败");
      setDiagBundleResult(msg, true);
      toast("脱敏诊断包导出失败");
      return false;
    } catch (e) {
      setDiagBundleResult("导出失败：" + (e && e.message || e), true);
      toast("脱敏诊断包导出失败");
      return false;
    } finally {
      diagBundleBusy = false;
      setDiagBundleBusy(false);
    }
  }
  var wizard = {
    probe: null,
    page: 0,
    total: 5,
    values: {
      chargePreset: "daily",
      pps55wKoOptIn: false,
      pdBoostOptIn: false,
      zramChoice: "keep",
      touchChoice: "keep",
      volumeChoice: "keep",
      uvChoice: "keep",
      apk: "0",
      themePreset: "tempo_mint",
      subcardStyle: "pearl",
      uiStyle: "miuix",
      themeMode: "auto",
      uiDensity: "expert"
    }
  };
  function wizApkAction(p) {
    if (!p || p.PROBE_BUNDLED_APK !== "1")
      return "none";
    var bundled = parseInt(p.PROBE_BUNDLED_VER, 10) || 0;
    if (p.PROBE_APK_INSTALLED !== "1")
      return "install";
    var cur = parseInt(p.PROBE_APK_VERSION, 10) || 0;
    return bundled > cur ? "update" : "current";
  }
  function wizDefaults(p) {
    var action = wizApkAction(p);
    var root = document.documentElement;
    var curStyle = root.getAttribute("data-ui-style") === "material" ? "material" : "miuix";
    var curTheme = root.getAttribute("data-theme") || "auto";
    var curPreset = root.getAttribute("data-theme-preset") === "default" ? "default" : "tempo_mint";
    var curSubcard = root.getAttribute("data-subcard-style") === "immersive" ? "immersive" : "pearl";
    var curDensity = root.getAttribute("data-density") === "simple" ? "simple" : "expert";
    var isFirstRun = !p || p.PROBE_FIRST_RUN_DONE !== "1";
    var st = state.status || {};
    var zDefault = "keep";
    if (isFirstRun && st.CFG_ZRAM_ENABLE !== "1") {
      zDefault = "off";
    }
    wizard.values = {
      chargePreset: "daily",
      pps55wKoOptIn: false,
      pdBoostOptIn: false,
      zramChoice: zDefault,
      touchChoice: "keep",
      volumeChoice: "keep",
      uvChoice: "keep",
      apk: action === "install" || action === "update" ? "1" : "0",
      themePreset: curPreset,
      subcardStyle: curSubcard,
      uiStyle: curStyle,
      themeMode: curTheme === "light" || curTheme === "dark" ? curTheme : "auto",
      uiDensity: curDensity
    };
  }
  function wizConclusion(p, st) {
    st = st || {};
    var tier = detectDeviceTier(p && p.PROBE_MODEL ? p : st);
    var tierLabel = tier === "flagship_pkr110" ? "一加 Ace 5 Pro 深度定制" : "欧加通用适配（内置 LZ4KDS 仅限 PKR110）";
    var kmiOk = p.PROBE_KO_KMI_OK === "1" || !p.PROBE_KO_KMI_OK && (st.RUN_MODE === "ko_ready" || st.HOOK_LOADED === "1");
    var koLoaded = p.PROBE_KO_LOADED === "1" || !p.PROBE_KO_LOADED && st.HOOK_LOADED === "1";
    var hookOk = p.PROBE_HOOK_OK === "1" || !p.PROBE_HOOK_OK && st.HOOK_LOADED === "1" && st.KO_FALLBACK !== "1";
    if (!kmiOk)
      return tierLabel + " · 用户态安全降级（未匹配内置 KMI，KO 不加载）";
    if (koLoaded && !hookOk)
      return tierLabel + " · 用户态降级（KO 探针异常）";
    if (koLoaded)
      return tierLabel + " · 全功能就绪（cvchg.ko 已加载，钩子正常）";
    return tierLabel + " · 全功能就绪（cvchg.ko 可加载，重启后生效）";
  }
  function wizClose() {
    var layer = $("wizardLayer");
    if (layer) {
      layer.hidden = true;
      popModalFocus(layer);
      syncScrollLock();
    }
  }
  function wizMarkDone() {
    return execAsync(sh("first_run_done"), 8000).then(function(r) {
      return isCmdOk(r, parseKV(r.out));
    }, function() {
      return false;
    });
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
    options.forEach(function(o) {
      var b = document.createElement("button");
      b.type = "button";
      b.className = "wizard-opt" + (wizard.values[key] === o.value ? " on" : "");
      b.textContent = o.label;
      b.addEventListener("click", function() {
        wizard.values[key] = o.value;
        var all = grp.querySelectorAll(".wizard-opt");
        for (var i = 0;i < all.length; i++)
          all[i].classList.toggle("on", all[i] === b);
        if (onChange)
          onChange(o.value);
      });
      grp.appendChild(b);
    });
    item.appendChild(grp);
  }
  function wizRender() {
    var body = $("wizardBody");
    if (!body)
      return;
    body.textContent = "";
    var p = wizard.probe || {};
    var st = state.status || {};
    var page = wizard.page;
    var titles = [
      "欢迎使用梦华萤律 · 环境自检",
      "风险与安全红线告知",
      "充电与护电体系导览",
      "性能调校与「萤律」桌面套件",
      "招牌主题、外观风格与社区"
    ];
    if ($("wizardTitle"))
      $("wizardTitle").textContent = titles[page] || "首次设置";
    if ($("wizardStep"))
      $("wizardStep").textContent = page + 1 + " / " + wizard.total;
    if ($("wizardPrev"))
      $("wizardPrev").hidden = page <= 0;
    if ($("wizardNext"))
      $("wizardNext").textContent = page >= wizard.total - 1 ? "完成并进入" : "下一步";
    if ($("wizardSkip"))
      $("wizardSkip").hidden = page >= wizard.total - 1;
    if (page === 0) {
      var tier = detectDeviceTier(p && p.PROBE_MODEL ? p : st);
      var tierShort = tier === "flagship_pkr110" ? "PKR110 旗舰深度定制" : "欧加通用设备树自动标定";
      var lzSupported = st.ZRAM_LZ4KDS_BUILTIN_SUPPORTED === "1";
      var lzConflict = st.ZRAM_LZ4KDS_CONFLICT === "1";
      var lzActive = st.ZRAM_ACTIVE === "1" && /^lz4kd/i.test(String(st.ZRAM_ALGO_ACTIVE || ""));
      var lzTxt = lzActive ? "运行中 · " + Math.round((parseInt(st.ZRAM_SIZE_ACTIVE_MB, 10) || 16384) / 1024) + "G " + (st.ZRAM_ALGO_ACTIVE || "lz4kds") : lzConflict ? "检测到外部 " + (st.ZRAM_LZ4KDS_EXT_ID || "lz4kds") + "（自动让渡）" : tier !== "flagship_pkr110" ? "仅限 PKR110（当前可用原厂算法）" : lzSupported ? "支持双变体侧载（含跨 OTA 自愈）" : "未满足软门禁，可用原厂算法";
      var p55Ok = p.PROBE_DTBO_5A === "1" || st.POLICY_PPS_55W_UNLOCKABLE === "1" && st.KO_FALLBACK !== "1";
      var sohUi = p.PROBE_SOH ? p.PROBE_SOH + "%" : st.HEALTH_SOH ? st.HEALTH_SOH + "%" : st.BATT_SOH ? st.BATT_SOH + "%" : "—";
      var rawSoh = st.BATT_TERM_COEFF_OK === "1" && st.BATT_RAW_SOH ? " · 真健康反推 " + st.BATT_RAW_SOH + "%" : st.BATT_QMAX_MAH ? " · Qmax " + st.BATT_QMAX_MAH + "mAh" : "";
      var hostApkVer = "";
      try {
        if (window.ksu && typeof window.ksu.appVersionCode === "function" && Number(window.ksu.appVersionCode()) > 0) {
          hostApkVer = typeof window.ksu.appVersionName === "function" && window.ksu.appVersionName() ? String(window.ksu.appVersionName()) : "(" + window.ksu.appVersionCode() + ")";
        }
      } catch (e) {}
      var apkStatusTxt = p.PROBE_APK_INSTALLED === "1" ? "已安装「萤律」" + (p.PROBE_APK_NAME || "v" + (p.PROBE_APK_VERSION || "")) : hostApkVer ? "当前运行「萤律」" + hostApkVer : p.PROBE_BUNDLED_APK === "1" ? "未安装（支持一键安装桌面入口）" : "管理器 WebUI 模式";
      var dispHz = st.DISPLAY_MAX_HZ ? "最高 " + st.DISPLAY_MAX_HZ + "Hz" : "标准自适应";
      var touchCh = st.TOUCH_AVAILABLE === "1" ? "就绪（当前 " + (st.CFG_TOUCH_RATE || "240") + "Hz）" : "按需探测";
      var kmiOk = p.PROBE_KO_KMI_OK === "1" || !p.PROBE_KO_KMI_OK && (st.RUN_MODE === "ko_ready" || st.HOOK_LOADED === "1");
      var koLoaded = p.PROBE_KO_LOADED === "1" || !p.PROBE_KO_LOADED && st.HOOK_LOADED === "1";
      var hookOk = p.PROBE_HOOK_OK === "1" || !p.PROBE_HOOK_OK && st.HOOK_LOADED === "1" && st.KO_FALLBACK !== "1";
      var intro = document.createElement("div");
      intro.className = "wizard-concl wizard-intro-banner";
      intro.textContent = "原「梦华 Ace 5 Pro 工具箱」已全面升级为「梦华萤律 · Menghua Tempo」：内置 5-KMI 内核矩阵、真健康透视、选票归因抽屉与萤律青双态主题。";
      body.appendChild(intro);
      var rows = [
        ["机型与适配", (p.PROBE_MODEL || st.DEVICE_MODEL || "—") + " · " + tierShort],
        ["系统与 Root", (p.PROBE_BUILD || (p.PROBE_ANDROID ? "Android " + p.PROBE_ANDROID : "Android Root")) + " · " + (p.PROBE_ROOT || "KernelSU")],
        ["内核 / KMI", (p.PROBE_KMI || st.KMI_KEY || "未识别") + (st.KO_ABI ? " (ko_abi=" + st.KO_ABI + ")" : "")],
        ["cvchg.ko 七钩子", (kmiOk ? "KMI 匹配" : "用户态包络") + " · " + (koLoaded ? "已加载" : "待加载") + " · 探针" + (hookOk ? "正常" : "待就绪")],
        ["55W PPS 路线", p.PROBE_DTBO_5A === "1" ? "修改版 5A DTBO 原生解锁" : p55Ok ? "免改 DTBO Hook G 可激活" : "暂不可用（回落 33W）"],
        ["电池健康透视", "表显 " + sohUi + rawSoh],
        ["内置 LZ4KDS", lzTxt],
        ["高刷与触控", dispHz + " · 触控 " + touchCh],
        ["「萤律」桌面壳", apkStatusTxt]
      ];
      var box = document.createElement("div");
      box.className = "wizard-probe";
      rows.forEach(function(r) {
        var d = document.createElement("div");
        var sp = document.createElement("span");
        sp.textContent = r[0];
        var b = document.createElement("b");
        b.textContent = r[1];
        d.appendChild(sp);
        d.appendChild(b);
        box.appendChild(d);
      });
      body.appendChild(box);
      var c = document.createElement("div");
      c.className = "wizard-concl";
      c.textContent = "自检结论：" + wizConclusion(p, st);
      body.appendChild(c);
    } else if (page === 1) {
      var warns = [
        ["修改版 DTBO 严禁回锁 BL", "如配合「萤律 DTBO」刷入过修改版 DTBO，切勿回锁 Bootloader，否则 AVB 哈希校验失败会直接变砖。"],
        ["切勿随意抬高专家模式高压与温度红线", "默认安全包络支持一加 Ace 5 Pro 深度定制及其他欧加机型运行时标定；无可用 cvchg.ko 时自动降级纯用户态安全包络，严格保留 50°C 高温退回与 FAILSAFE 锁存。"],
        ["零改系统分区，关充控 100% 免打扰", "全部功能仅在运行期生效，卸载即还原；若关闭「充电接管总开关」，主页所有充电与 KO 告警将 100% 静默免打扰，其余独立功能各管各的。"],
        ["内置 LZ4KDS 跨 OTA 自愈与三重熔断", "PKR110 启用内置 lz4kds 时按 CRC 自动选包并在跨 ColorOS 大版本升级后开机自动替换自愈；异常连续 3 次自动熔断回退原厂。"]
      ];
      var list = document.createElement("div");
      list.className = "wizard-risk-list";
      warns.forEach(function(w) {
        var card = document.createElement("div");
        card.className = "wizard-risk-item";
        var h = document.createElement("b");
        h.textContent = "⚠️ " + w[0];
        var t = document.createElement("p");
        t.textContent = w[1];
        card.appendChild(h);
        card.appendChild(t);
        list.appendChild(card);
      });
      body.appendChild(list);
    } else if (page === 2) {
      var itChg = wizItem(body, "选择起步充电温控场景", "与底栏「充电 → 场景预设」、桌面长按快捷方式及下拉「萤律充电」磁贴完全同源，默认「日常均衡」（50.0°C 温控 + 亮屏 8A 快充）：");
      var summaryEl = document.createElement("div");
      summaryEl.className = "wizard-concl";
      var updatePresetPreview = function() {
        var pid = wizard.values.chargePreset === "full" ? "daily" : wizard.values.chargePreset || "daily";
        var pr = presetById(pid) || presetById("daily");
        if (!pr || !pr.values)
          return;
        var pv = pr.values;
        summaryEl.textContent = "将写入「" + pr.name + "」参数：温控目标 " + (pv.THERMAL_TARGET / 10).toFixed(1) + "°C · 亮屏上限 " + (pv.BRIGHT_SCREEN_CAP_ENABLE ? pv.BRIGHT_SCREEN_CAP_MAX + " mA" : "原厂") + " · 息屏上限 " + pv.SCREEN_OFF_CAP_MAX + " mA · UFCS " + pv.UFCS_CAP_MAX + " / PPS " + pv.PPS_CAP_MAX + " / SVOOC " + pv.SVOOC_CAP_MAX + " mA" + (wizard.values.pps55wKoOptIn === true ? " · 开启免 DTBO 55W PPS" : "") + (wizard.values.pdBoostOptIn === true ? " · 开启 9V PD 有线提速" : "") + "。";
      };
      wizOpts(itChg, [
        { label: "日常均衡（默认 · 50°C / 亮屏 8A）", value: "daily" },
        { label: "极速快充（50°C / 亮屏 10A）", value: "turbo" },
        { label: "低温护电池（41°C / 亮屏 4.5A）", value: "gentle" },
        { label: "边玩边充（39°C / 亮屏 3.5A）", value: "gaming" }
      ], "chargePreset", updatePresetPreview);
      var itPps = wizItem(body, "免改 DTBO 55W PPS（Hook G 独立选项）", "原厂 3A DTBO 下运行期安全对齐电芯 OCP 解锁 5A PPS；默认保持当前设置，仅显式选择开启时写入。");
      wizOpts(itPps, [
        { label: "保持当前设置（默认）", value: false },
        { label: "开启免 DTBO 55W PPS", value: true }
      ], "pps55wKoOptIn", updatePresetPreview);
      var itPd = wizItem(body, "固定档 9V PD 有线充电提速（独立选项）", "针对充电宝与普通 9V PD 充电器适度抬升输入/电池电流（≥8V 施密特门控，5V 电脑口绝不介入）：");
      wizOpts(itPd, [
        { label: "保持当前设置（默认）", value: false },
        { label: "开启 9V PD 提速（2200 mA）", value: true }
      ], "pdBoostOptIn", updatePresetPreview);
      updatePresetPreview();
      body.appendChild(summaryEl);
      var tipChg = document.createElement("div");
      tipChg.className = "wizard-concl";
      tipChg.textContent = "导览：自定义停充与旁路、跨午夜夜间慢充、前台应用联动均位于「充电」页；首页点击限流条右侧「选票 ›」可透视实时 Votable 胜出选票，点击电量环可进入独立「电池全部数据」真健康体检页。";
      body.appendChild(tipChg);
    } else if (page === 3) {
      var lzOk = st.ZRAM_LZ4KDS_BUILTIN_SUPPORTED === "1" && st.ZRAM_LZ4KDS_CONFLICT !== "1";
      var curZramDesc = st.ZRAM_ACTIVE === "1" ? "当前生效：" + Math.round((parseInt(st.ZRAM_SIZE_ACTIVE_MB, 10) || 16384) / 1024) + "G · " + (st.ZRAM_ALGO_ACTIVE || "原厂") : "当前未接管（保持系统原厂 ZRAM）";
      var itZ = wizItem(body, "ZRAM 与 LZ4KDS 内存压缩", curZramDesc + "；如需显著提升后台留存可一键开启 16G 压缩：");
      var zOpts = st.CFG_ZRAM_ENABLE === "1" ? [{ label: "保持当前 ZRAM 配置（默认）", value: "keep" }, { label: "关闭 ZRAM 接管", value: "off" }] : [{ label: "暂不接管（保持默认）", value: "off" }];
      zOpts.push({ label: "开启 16G · 原厂算法", value: "stock" });
      if (lzOk)
        zOpts.push({ label: "开启 16G · 内置 LZ4KDS（PKR110 推荐）", value: "lz4kds" });
      wizOpts(itZ, zOpts, "zramChoice");
      var curTouchHz = st.CFG_TOUCH_ENABLE === "0" ? "未开启" : (st.CFG_TOUCH_RATE || "240") + "Hz";
      var itTouch = wizItem(body, "全局触控采样率优化", "当前配置：" + curTouchHz + "（后续还可在「功能 → 触控采样率」按应用单独绑定采样率）：");
      wizOpts(itTouch, [
        { label: "保持当前（" + curTouchHz + "）", value: "keep" },
        { label: "360Hz（电竞跟手）", value: "360" },
        { label: "240Hz（日常均衡）", value: "240" },
        { label: "120Hz（原厂省电）", value: "120" }
      ], "touchChoice");
      var curVol = st.CFG_MEDIA_VOLUME_STEPS && st.CFG_MEDIA_VOLUME_STEPS !== "0" ? st.CFG_MEDIA_VOLUME_STEPS + " 阶" : "原厂阶数";
      var itVol = wizItem(body, "媒体音量细腻度（重启生效）", "当前配置：" + curVol + "；增加阶数可让夜间低音量调节更平滑：");
      wizOpts(itVol, [
        { label: "保持当前（" + curVol + "）", value: "keep" },
        { label: "30 阶（适中推荐）", value: "30" },
        { label: "50 阶（精细微调）", value: "50" },
        { label: "原厂默认", value: "0" }
      ], "volumeChoice");
      var curUv = st.CFG_SHUTDOWN_ENABLE === "0" ? "已关闭" : (st.CFG_GAUGE_SHUTDOWN_VOLTAGE || "2800") + "mV";
      var itUv = wizItem(body, "硅碳电池底压解容", "当前配置：" + curUv + "；适度下探软件关机电压可释放硅碳负极低电量余量：");
      wizOpts(itUv, [
        { label: "保持当前（" + curUv + "）", value: "keep" },
        { label: "开启 2800mV（推荐）", value: "2800" },
        { label: "关闭解容（恢复原厂）", value: "off" }
      ], "uvChoice");
      var action = wizApkAction(p);
      if (action === "install" || action === "update") {
        var itApk = wizItem(body, action === "update" ? "升级「萤律」App 桌面入口" : "安装「萤律」App 桌面入口", action === "update" ? "当前已装 " + (p.PROBE_APK_NAME || p.PROBE_APK_VERSION || "?") + "，内置新版 V2.5.3（" + (p.PROBE_BUNDLED_VER || "20503") + "）支持桌面 2×2 零耗电小组件、长按快捷菜单、插电双按钮通知、拔线小结与预测性返回。" : "一键安装桌面「萤律」App（解锁 2×2 状态小组件、长按图标切档、「萤律充电」磁贴、插电进度通知、拔线战报与诊断包系统分享）；纯管理器用户也可暂不安装。");
        wizOpts(itApk, [{ label: action === "update" ? "一并升级（推荐）" : "一并安装（推荐）", value: "1" }, { label: "暂不安装", value: "0" }], "apk");
      } else if (action === "current") {
        var apkOk = document.createElement("div");
        apkOk.className = "wizard-concl";
        apkOk.textContent = "✓ 「萤律」App 桌面入口（" + (p.PROBE_APK_NAME || "V2.5.3") + "）已就绪：桌面 2×2 小组件、快捷磁贴与实时通知可在「设置 → 『萤律』App 桌面入口」细调。";
        body.appendChild(apkOk);
      }
      var tipFeat = document.createElement("div");
      tipFeat.className = "wizard-concl";
      tipFeat.textContent = "更多性能项：「亮屏/解锁恢复超频高刷」（支持外部超频守护自动让渡与屏下指纹 LHBM 避让）及「1% 防超级省电」均可在底栏「功能」页按需开启。";
      body.appendChild(tipFeat);
    } else {
      var itPreset = wizItem(body, "招牌配色方案（实时预览）", "出厂默认启用专属「萤律青」（亮色流萤晴空翡翠金 × 深色琉璃宝蓝蝶翼），也可切换经典科技蓝：");
      wizOpts(itPreset, [
        { label: "萤律青（默认招牌）", value: "tempo_mint" },
        { label: "默认蓝（经典高对比）", value: "default" }
      ], "themePreset", function(v) {
        applyThemePreset(v, false);
      });
      var itSubcard = wizItem(body, "亮色小卡片底色风格（实时预览）", "白底描边层次清爽分明；沉浸融合让全站小卡、弹层与提醒框晶透融入大卡渐变：");
      wizOpts(itSubcard, [
        { label: "白底描边（默认）", value: "pearl" },
        { label: "沉浸融合（全站通透）", value: "immersive" }
      ], "subcardStyle", function(v) {
        applySubcardStyle(v, false);
      });
      var itStyle = wizItem(body, "界面设计语言", "支持 MIUIX（悬浮毛玻璃）与 Material 3（高对比色阶）实时互切：");
      wizOpts(itStyle, [
        { label: "MIUIX（默认毛玻璃）", value: "miuix" },
        { label: "Material 3", value: "material" }
      ], "uiStyle", function(v) {
        applyUiStyle(v, false);
      });
      var itTheme = wizItem(body, "明暗主题模式", "默认跟随系统日夜切换，也可固定为亮色或暗色：");
      wizOpts(itTheme, [
        { label: "跟随系统", value: "auto" },
        { label: "固定亮色", value: "light" },
        { label: "固定暗色", value: "dark" }
      ], "themeMode", function(v) {
        applyThemeMode(v, false);
      });
      var itDensity = wizItem(body, "信息显示密度", "老玩家推荐默认「专家模式」呈现完整四宫格遥测；偏爱极简可选「简洁模式」（保护告警恒可见）：");
      wizOpts(itDensity, [
        { label: "专家完整仪表（默认）", value: "expert" },
        { label: "简洁清爽模式", value: "simple" }
      ], "uiDensity", function(v) {
        applyUiDensity(v, false);
      });
      var comm = document.createElement("div");
      comm.className = "wizard-concl";
      comm.textContent = "更多个性化：全局壁纸裁剪、首页状态卡背景图、预测性/横移返回手势、75%–125% 全局界面缩放与无视主页警告，均已归入「设置 → 外观与主题」六宫格中心。";
      body.appendChild(comm);
      var qqBtn = document.createElement("button");
      qqBtn.type = "button";
      qqBtn.className = "miuix-btn tinted small";
      qqBtn.style.marginTop = "10px";
      qqBtn.style.width = "100%";
      qqBtn.textContent = "复制 Project MHT QQ 群号（1139289736）";
      qqBtn.addEventListener("click", function() {
        var cBtn = $("copyQqGroupBtn");
        if (cBtn)
          cBtn.click();
        else
          toast("QQ 群号：1139289736");
      });
      body.appendChild(qqBtn);
    }
  }
  var wizSaving = false;
  function wizSyncButtons(saving) {
    var prev = $("wizardPrev"), next = $("wizardNext"), skip = $("wizardSkip");
    if (prev)
      prev.disabled = !!saving;
    if (next) {
      next.disabled = !!saving;
      next.textContent = saving ? "正在保存…" : wizard.page >= wizard.total - 1 ? "完成并进入" : "下一步";
    }
    if (skip)
      skip.disabled = !!saving;
  }
  function wizPrev() {
    if (wizSaving || wizard.page <= 0)
      return;
    wizard.page -= 1;
    wizRender();
  }
  function wizNext() {
    if (wizSaving)
      return;
    if (wizard.page >= wizard.total - 1) {
      wizFinish();
      return;
    }
    wizard.page += 1;
    wizRender();
  }
  function wizBuildPairs() {
    var v = wizard.values;
    var p = wizard.probe || {};
    var pairs = [];
    var presetId = v.chargePreset === "full" ? "daily" : v.chargePreset || "daily";
    var preset = presetById(presetId) || presetById("daily");
    if (preset && preset.values) {
      for (var i = 0;i < PRESET_FIELDS.length; i++) {
        var key = PRESET_FIELDS[i];
        if (Object.prototype.hasOwnProperty.call(preset.values, key)) {
          pairs.push(key + "=" + preset.values[key]);
        }
      }
    }
    if (v.pps55wKoOptIn === true) {
      pairs.push("PPS_5A_ENABLE=1", "PPS_55W_KO_ENABLE=1");
    }
    if (v.pdBoostOptIn === true) {
      pairs.push("PD_WIRED_BOOST_ENABLE=1");
    }
    if (v.zramChoice === "lz4kds") {
      pairs.push("ZRAM_ENABLE=1", "ZRAM_SIZE_MB=16384", "ZRAM_ALGO=lz4kds");
    } else if (v.zramChoice === "stock") {
      var algos = String(p.PROBE_ZRAM_ALGOS || "").split(/\s+/).filter(Boolean);
      var defAlgoRaw = String(p.PROBE_ZRAM_DEFAULT_ALGO || "").trim() || (algos.indexOf("zstd") >= 0 ? "zstd" : algos[0] || "lz4");
      var defAlgo = String(defAlgoRaw).replace(/[^A-Za-z0-9_-]/g, "") || "lz4";
      pairs.push("ZRAM_ENABLE=1", "ZRAM_SIZE_MB=16384", "ZRAM_ALGO=" + defAlgo);
    } else if (v.zramChoice === "off") {
      pairs.push("ZRAM_ENABLE=0");
    }
    if (v.touchChoice === "120" || v.touchChoice === "240" || v.touchChoice === "360") {
      pairs.push("TOUCH_ENABLE=1", "TOUCH_RATE=" + v.touchChoice);
    }
    if (v.volumeChoice === "0" || v.volumeChoice === "30" || v.volumeChoice === "50") {
      pairs.push("MEDIA_VOLUME_STEPS=" + v.volumeChoice);
    }
    if (v.uvChoice === "2800") {
      pairs.push("SHUTDOWN_ENABLE=1", "GAUGE_SHUTDOWN_VOLTAGE=2800");
    } else if (v.uvChoice === "off") {
      pairs.push("SHUTDOWN_ENABLE=0");
    }
    return pairs;
  }
  async function wizFinish() {
    if (wizSaving)
      return;
    wizSaving = true;
    wizSyncButtons(true);
    var pairs = wizBuildPairs();
    var quotedParts = [];
    for (var qi = 0;qi < pairs.length; qi++) {
      if (!isValidConfPair(pairs[qi])) {
        toast("无效的配置项，已取消保存：" + pairs[qi]);
        wizSaving = false;
        if ($("wizardLayer") && !$("wizardLayer").hidden)
          wizSyncButtons(false);
        return;
      }
      quotedParts.push(shQuote(pairs[qi]));
    }
    var quoted = quotedParts.join(" ");
    setBusy(true);
    try {
      var res = await execAsync(sh("set_conf " + quoted), 60000);
      var kv = parseKV(res.out);
      var ok = isCmdOk(res, kv);
      if (!ok) {
        toast(formatCmdError(res, kv, "保存设置失败（草稿已保留，可重试）"));
        return;
      }
      var action = wizApkAction(wizard.probe || {});
      var marked = await wizMarkDone();
      var apkNote = "";
      if (wizard.values.apk === "1" && (action === "install" || action === "update")) {
        var r2 = await execAsync(sh("install_apk"), 120000);
        var kv2 = parseKV(r2.out);
        if (isCmdOk(r2, kv2))
          apkNote = action === "update" ? "；壳子已更新" : "；壳子已安装";
        else
          apkNote = "；壳子安装失败：" + (kv2.DETAIL || kv2.ERR || "未知");
      }
      var statusOk = await hooks.loadStatus(true);
      var outcome = summarizeWriteOutcome(kv, state.status, { successMsg: "首次设置已应用" });
      var groups = [];
      if (outcome.stage === "saved_and_applied")
        groups.push("已立即生效");
      if (outcome.needReplug)
        groups.push("待重新拔插生效");
      if (outcome.needReboot)
        groups.push("待重启生效");
      if (outcome.hasPartialFail)
        groups.push("存在部分失败项");
      if (typeof hooks.recordRecentChange === "function") {
        hooks.recordRecentChange({
          label: "设置向导",
          stage: outcome.stage,
          summary: outcome.message,
          pageId: "charging:thermal",
          domain: "charging"
        });
      }
      var finalMsg = (groups.length ? "[" + groups.join(" / ") + "] " : "") + outcome.message + apkNote;
      if (!marked)
        finalMsg += "；首启标记写入失败，下次可能再次弹出向导";
      if (statusOk === false)
        finalMsg += "；最新状态读取失败，请手动刷新";
      toast(finalMsg);
      if (!outcome.hasPartialFail)
        wizClose();
    } catch (e) {
      toast("保存失败（草稿已保留）：" + (e && e.message || e));
    } finally {
      setBusy(false);
      wizSaving = false;
      if ($("wizardLayer") && !$("wizardLayer").hidden)
        wizSyncButtons(false);
    }
  }
  function wizSkip() {
    if (wizSaving)
      return;
    var skipBtn = $("wizardSkip");
    if (skipBtn && (skipBtn.hidden || skipBtn.disabled))
      return;
    wizMarkDone().then(function(marked) {
      if (!marked) {
        toast("跳过标记写入失败，请稍后重试");
        return;
      }
      wizClose();
      toast("已跳过向导，可随时在「诊断 → 日志、诊断包与维护重置」里重新运行");
    });
  }
  function wizStart(p) {
    wizard.probe = p || {};
    wizDefaults(wizard.probe);
    wizard.page = 0;
    var layer = $("wizardLayer");
    if (!layer)
      return;
    layer.hidden = false;
    syncScrollLock();
    pushModalFocus(layer);
    wizRender();
  }
  function wizProbeAndStart() {
    if (!hasKsu())
      return;
    execAsync(sh("probe"), 15000).then(function(r) {
      var kv = parseKV(r.out);
      if (!isCmdOk(r, kv)) {
        toast("兼容性检测失败");
        return;
      }
      wizStart(kv);
    }).catch(function() {});
  }
  function maybeStartWizard() {
    if (!hasKsu())
      return;
    execAsync(sh("probe"), 15000).then(function(r) {
      var kv = parseKV(r.out);
      if (!isCmdOk(r, kv))
        return;
      if (kv.PROBE_FIRST_RUN_DONE === "1")
        return;
      wizStart(kv);
    }).catch(function() {});
  }
  function requestRerunWizard() {
    openModal("重新运行设置向导", "重新运行并完成向导将覆盖当前场景预设对应的 10 项温控与电流上限参数（不会删除壁纸与自定义应用规则）。确定继续？", function() {
      wizProbeAndStart();
    }, { confirmText: "开始向导", cancelText: "取消" });
  }
  function bindWizard() {
    onEl("wizardPrev", "click", wizPrev);
    onEl("wizardNext", "click", wizNext);
    onEl("wizardSkip", "click", wizSkip);
    onEl("runWizardBtn", "click", requestRerunWizard);
    onEl("settingsRunWizardBtn", "click", requestRerunWizard);
    var lastScan = readUiPref(UI_CONFLICT_LAST_SCAN_KEY, "");
    if (lastScan && $("conflictLastScanTip")) {
      $("conflictLastScanTip").textContent = "上次检查时间：" + lastScan + "（点下方按钮可重新扫描）";
    }
  }

  // webroot-src/js/shell.js
  var shellState = {
    features: null,
    probe: null,
    probeFailed: false,
    probeError: "",
    probeSeq: 0,
    apkBusy: false,
    tileBusy: false,
    liveBusy: false,
    summaryBusy: false,
    pendingPermTarget: "",
    permPending: false,
    pendingLiveIntent: false,
    userLiveBeforePerm: false,
    tileChargeLimit: false
  };
  function detectTileChargeLimit() {
    try {
      if (typeof window !== "undefined" && window.ksu && typeof window.ksu.getShellFeaturesJson === "function") {
        var raw = window.ksu.getShellFeaturesJson();
        var obj = typeof raw === "string" ? JSON.parse(raw) : raw;
        return !!(obj && obj.tileChargeLimit === true);
      }
    } catch (e) {}
    return false;
  }
  function tileFeatureFlags(f) {
    var limit = shellState.tileChargeLimit === true;
    if (f && typeof f.tileChargeLimit === "boolean")
      limit = f.tileChargeLimit;
    return { tileChargeLimit: limit === true };
  }
  function availableTileBindings(f) {
    return resolveAvailableTileBindings(tileFeatureFlags(f || shellState.features));
  }
  function fallbackTileBinding(mode) {
    return tileBindingLabel(mode) ? mode : "bright_cap";
  }
  function updateDirSummary(f, p) {
    var dirShell = $("dirSettingsShellVal");
    if (!dirShell)
      return;
    var supported = !!(f && (f.tile || f.liveNotify));
    dirShell.classList.remove("is-ok", "is-warn", "is-muted");
    if (supported) {
      var want = fallbackTileBinding(f.tileBinding);
      var modeTxt = f.liveNotifyMode === "compact" ? "简洁" : "详细";
      dirShell.textContent = tileBindingLabel(want) + (f.liveNotifyEnabled ? " · 通知(" + modeTxt + ")" : "");
      dirShell.classList.add("is-ok");
      return;
    }
    if (p) {
      var installed = p.PROBE_APK_INSTALLED === "1";
      var bundled = p.PROBE_BUNDLED_APK === "1";
      var curVer = parseInt(p.PROBE_APK_VERSION, 10) || 0;
      var bunVer = parseInt(p.PROBE_BUNDLED_VER, 10) || 0;
      var isLegacyPkg = p.PROBE_APK_PKG === "com.menghua.ace5pro";
      if (installed && bundled && (bunVer > curVer || isLegacyPkg)) {
        dirShell.textContent = "可升级内置版";
        dirShell.classList.add("is-warn");
      } else if (installed) {
        var vName = p.PROBE_APK_NAME || (curVer ? String(curVer) : "");
        dirShell.textContent = "已安装" + (vName ? " " + vName : "");
        dirShell.classList.add("is-ok");
      } else if (bundled) {
        dirShell.textContent = "未装 · 可一键安装";
        dirShell.classList.add("is-muted");
      } else {
        dirShell.textContent = "未安装桌面入口";
        dirShell.classList.add("is-muted");
      }
      return;
    }
    dirShell.textContent = "桌面入口管理";
    dirShell.classList.add("is-muted");
  }
  function renderShellDesktopEntry() {
    var badge = $("shellApkStatusBadge");
    var desc = $("shellApkStatusDesc");
    var installBtn = $("shellInstallApkBtn");
    var uninstallBtn = $("shellUninstallApkBtn");
    var f = shellState.features || getShellFeatures();
    var p = shellState.probe;
    var inApp = !!(f && f.available);
    if (!p) {
      if (badge) {
        badge.className = "badge" + (shellState.probeFailed ? " warn" : inApp ? " ok" : "");
        badge.textContent = shellState.probeFailed ? "检测失败" : inApp ? "当前在 App 内运行" : hasKsu() ? "检测中…" : "离线预览";
      }
      if (desc) {
        desc.textContent = shellState.probeFailed ? shellState.probeError + "（可点击重试或稍后再试）" : inApp ? "当前正在「萤律」独立桌面入口内运行；已启用桌面 2×2 零耗电小组件、长按图标快捷菜单、插电通知双按钮与原生分享。" : "正在检测本机「萤律」桌面入口与模块内置安装包状态…";
      }
      if (installBtn) {
        installBtn.disabled = shellState.apkBusy || !hasKsu();
        installBtn.textContent = shellState.probeFailed ? "重新检测" : inApp ? "重新安装内置版" : "一键安装桌面入口";
      }
      if (uninstallBtn) {
        uninstallBtn.hidden = !inApp;
        uninstallBtn.disabled = shellState.apkBusy || !hasKsu();
      }
      return;
    }
    var installed = p.PROBE_APK_INSTALLED === "1" || inApp;
    var bundled = p.PROBE_BUNDLED_APK === "1";
    var curVer = parseInt(p.PROBE_APK_VERSION, 10) || 0;
    var bunVer = parseInt(p.PROBE_BUNDLED_VER, 10) || 0;
    var vName = p.PROBE_APK_NAME || (curVer ? "#" + curVer : "");
    var isLegacyPkg = p.PROBE_APK_PKG === "com.menghua.ace5pro" && !inApp;
    var hasUpgrade = installed && bundled && (bunVer > curVer || isLegacyPkg);
    if (badge) {
      if (hasUpgrade) {
        badge.className = "badge warn";
        badge.textContent = isLegacyPkg ? "待迁移至萤律新壳" : "可更新 #" + bunVer;
      } else if (installed) {
        badge.className = "badge ok";
        badge.textContent = "已安装" + (vName ? " · " + vName : "");
      } else {
        badge.className = "badge";
        badge.textContent = "未安装";
      }
    }
    if (desc) {
      if (hasUpgrade) {
        desc.textContent = isLegacyPkg ? "检测到旧版桌面壳（com.menghua.ace5pro），点击下方按钮可一键无损安装新版「萤律」并自动清理旧桌面图标。" : "本机当前版本 " + (vName || curVer) + "，模块内置更新版本（#" + bunVer + "），可一键覆盖升级。";
      } else if (installed) {
        desc.textContent = inApp ? "当前正在「萤律」独立 App 内运行；您可随时将「萤律 2×2」小组件添加至桌面，或长按桌面图标秒切临时充满与游戏模式。" : "本机已安装「萤律」桌面入口；从桌面启动或添加桌面 2×2 小组件即可使用磁贴、快捷动作、插电通知与拔线小结。";
      } else if (bundled) {
        desc.textContent = "模块已内置「萤律」桌面入口安装包（无需联网下载），点击下方按钮即可一键安装至桌面；不需要时也可随时一键卸载。";
      } else {
        desc.textContent = "当前模块目录未检出内置 APK 包（apk/menghua_tempo.apk），可从发布页单独安装或刷入完整正式包。";
      }
    }
    if (installBtn) {
      installBtn.hidden = !bundled;
      installBtn.disabled = shellState.apkBusy || !bundled || !hasKsu();
      if (shellState.apkBusy) {
        installBtn.textContent = "正在处理…";
      } else if (hasUpgrade) {
        installBtn.textContent = isLegacyPkg ? "一键升级迁移至「萤律」" : "一键更新至内置新版";
      } else if (installed) {
        installBtn.textContent = "覆盖重装内置桌面入口";
      } else {
        installBtn.textContent = "一键安装桌面入口";
      }
    }
    if (uninstallBtn) {
      uninstallBtn.hidden = !installed;
      uninstallBtn.disabled = shellState.apkBusy || !hasKsu();
    }
    if (shellState.probeFailed) {
      if (badge) {
        badge.className = "badge warn";
        badge.textContent = "刷新失败";
      }
      if (desc)
        desc.textContent = shellState.probeError + "（当前显示上次探测结果）";
    }
  }
  async function refreshShellApkProbe() {
    if (!hasKsu()) {
      renderShellDesktopEntry();
      return null;
    }
    var mySeq = ++shellState.probeSeq;
    try {
      var res = await execAsync(sh("probe"), 1e4);
      if (mySeq !== shellState.probeSeq)
        return null;
      var kv = parseKV(res.out);
      if (isCmdOk(res, kv)) {
        shellState.probeFailed = false;
        shellState.probeError = "";
        shellState.probe = kv;
        renderShellDesktopEntry();
        updateDirSummary(shellState.features || getShellFeatures(), kv);
        return kv;
      }
      shellState.probeFailed = true;
      shellState.probeError = formatCmdError(res, kv, "检测桌面入口失败");
    } catch (e) {
      if (mySeq !== shellState.probeSeq)
        return null;
      shellState.probeFailed = true;
      shellState.probeError = "检测桌面入口异常";
    }
    renderShellDesktopEntry();
    var dir = $("dirSettingsShellVal");
    if (dir) {
      dir.className = "dir-val is-warn";
      dir.textContent = "检测失败，点击重试";
    }
    return null;
  }
  function renderShellIntegration(features) {
    var f = features || getShellFeatures();
    shellState.features = f;
    renderShellDesktopEntry();
    updateDirSummary(f, shellState.probe);
    var nativeBox = $("shellNativeControls");
    var tip = $("shellFallbackTip");
    var supported = !!(f && (f.tile || f.liveNotify));
    if (nativeBox)
      nativeBox.hidden = !supported;
    if (tip)
      tip.hidden = supported;
    if (!supported) {
      return f;
    }
    var want = fallbackTileBinding(f.tileBinding);
    if ($("tileBindingValue"))
      $("tileBindingValue").textContent = tileBindingLabel(want);
    var trig = $("tileBindingTrigger");
    if (trig)
      trig.disabled = !f.tile;
    var sw = $("liveNotifySwitch");
    if (sw) {
      setSwitch("liveNotifySwitch", !!f.liveNotifyEnabled);
      sw.disabled = !f.liveNotify;
    }
    var sumSw = $("plugSummarySwitch");
    if (sumSw) {
      setSwitch("plugSummarySwitch", f.plugSummaryEnabled !== false);
      sumSw.disabled = !f.liveNotify;
    }
    var curMode = f.liveNotifyMode === "compact" ? "compact" : "detailed";
    var mBtns = document.querySelectorAll(".notify-mode-btn[data-notify-mode]");
    for (var mi = 0;mi < mBtns.length; mi++) {
      var mOn = mBtns[mi].getAttribute("data-notify-mode") === curMode;
      mBtns[mi].classList.toggle("active", mOn);
      mBtns[mi].setAttribute("aria-pressed", mOn ? "true" : "false");
      mBtns[mi].disabled = !f.liveNotify;
    }
    var unpluggedTip = $("liveNotifyUnpluggedTip");
    if (unpluggedTip) {
      var plugged = !state.statusFailed && !!(state.status && state.status.WIRED_ONLINE === "1");
      unpluggedTip.hidden = plugged || !f.liveNotifyEnabled;
    }
    return f;
  }
  function bindDesktopEntryActions() {
    var installBtn = $("shellInstallApkBtn");
    if (installBtn) {
      installBtn.addEventListener("click", function() {
        if (shellState.apkBusy || !hasKsu())
          return;
        if (shellState.probeFailed && !shellState.probe) {
          shellState.probeFailed = false;
          renderShellDesktopEntry();
          refreshShellApkProbe();
          return;
        }
        var inApp = !!(shellState.features && shellState.features.available);
        enqueueMutation(async function() {
          shellState.apkBusy = true;
          renderShellDesktopEntry();
          toast(inApp ? "正在覆盖安装内置版（完成后本窗口将自动关闭刷新）…" : "正在静默安装「萤律」桌面入口…");
          try {
            var res = await execAsync(sh("install_apk"), 60000);
            var kv = parseKV(res.out);
            if (isCmdOk(res, kv)) {
              toast("「萤律」桌面入口已安装完成，现在可从系统桌面启动或添加 2×2 小组件");
            } else {
              toast(formatCmdError(res, kv, "安装桌面入口失败"));
            }
          } finally {
            shellState.apkBusy = false;
            await refreshShellApkProbe();
          }
        });
      });
    }
    var uninstallBtn = $("shellUninstallApkBtn");
    if (uninstallBtn) {
      uninstallBtn.addEventListener("click", function() {
        if (shellState.apkBusy || !hasKsu())
          return;
        var inApp = !!(shellState.features && shellState.features.available);
        var msg = inApp ? "当前正在「萤律」App 内打开：确认卸载后本窗口会立即自动关闭，桌面图标与小组件将被移除。模块本体不受任何影响，您随时可在 KernelSU / APatch / Magisk 管理器的 WebUI 中继续使用或重新一键安装。" : "将卸载桌面上的「萤律」App（同时移除桌面小组件、快捷磁贴与充电通知）。主模块本体与后台控流守护完全不受影响，后续随时可在此一键重装。确定卸载？";
        openModal("卸载桌面入口", msg, function() {
          enqueueMutation(async function() {
            shellState.apkBusy = true;
            renderShellDesktopEntry();
            toast("正在卸载桌面入口…");
            try {
              var res = await execAsync(sh("uninstall_apk"), 30000);
              var kv = parseKV(res.out);
              if (isCmdOk(res, kv)) {
                toast("已卸载「萤律」桌面入口（模块本体不受影响）");
              } else {
                toast(formatCmdError(res, kv, "卸载桌面入口失败"));
              }
            } finally {
              shellState.apkBusy = false;
              await refreshShellApkProbe();
            }
          });
        }, { confirmText: "确认卸载", cancelText: "取消", confirmDanger: true });
      });
    }
  }
  function currentBinding() {
    var f = shellState.features;
    return fallbackTileBinding(f && f.tileBinding);
  }
  function bindTileSelect() {
    var trig = $("tileBindingTrigger");
    if (!trig)
      return;
    trig.addEventListener("click", function() {
      if (shellState.tileBusy)
        return;
      var f = shellState.features;
      if (!f || !f.tile) {
        toast("当前壳不支持快捷磁贴绑定");
        return;
      }
      var options = availableTileBindings(f);
      openOptionSheet({
        title: "快捷磁贴绑定",
        subtitle: "下拉通知栏快捷磁贴短按执行的动作",
        options,
        current: currentBinding(),
        triggerId: "tileBindingTrigger",
        onSelect: function(mode) {
          applyTileBinding(mode);
        }
      });
    });
  }
  function applyTileBinding(mode) {
    if (shellState.tileBusy)
      return;
    var want = String(mode == null ? "" : mode);
    var prev = currentBinding();
    var allowed = availableTileBindings(shellState.features);
    var allowedOk = false;
    for (var i = 0;i < allowed.length; i++) {
      if (allowed[i].value === want) {
        allowedOk = true;
        break;
      }
    }
    if (!allowedOk) {
      toast("无效的磁贴绑定");
      return;
    }
    if (want === prev)
      return;
    shellState.tileBusy = true;
    var r = "";
    try {
      r = setShellTileBinding(want);
    } catch (e) {
      r = "error:exception";
    }
    shellState.tileBusy = false;
    if (r === "ok") {
      if (shellState.features)
        shellState.features.tileBinding = want;
      if ($("tileBindingValue"))
        $("tileBindingValue").textContent = tileBindingLabel(want);
      renderShellIntegration(shellState.features);
      toast("磁贴绑定已更新");
    } else {
      toast("磁贴绑定更新失败：" + (r || "error:unknown"));
    }
  }
  function bindLiveNotifySwitch() {
    var sw = $("liveNotifySwitch");
    if (!sw)
      return;
    sw.addEventListener("click", function() {
      if (shellState.liveBusy || shellState.permPending)
        return;
      var f = shellState.features;
      if (!f || !f.liveNotify) {
        setSwitch("liveNotifySwitch", false);
        return;
      }
      if (f.liveNotifyEnabled) {
        shellState.liveBusy = true;
        var r0 = "";
        try {
          r0 = setShellLiveNotify(false);
        } catch (e) {
          r0 = "error:exception";
        }
        shellState.liveBusy = false;
        if (r0 === "ok") {
          f.liveNotifyEnabled = false;
          setSwitch("liveNotifySwitch", false);
          renderShellIntegration(f);
          toast("充电实时通知已关闭");
        } else {
          setSwitch("liveNotifySwitch", true);
          toast("关闭失败：" + (r0 || "error:unknown"));
        }
        return;
      }
      shellState.liveBusy = true;
      shellState.pendingPermTarget = "live";
      shellState.pendingLiveIntent = true;
      shellState.permPending = true;
      setSwitch("liveNotifySwitch", false);
      var r = "";
      try {
        r = setShellLiveNotify(true);
      } catch (e) {
        r = "error:exception";
      }
      shellState.liveBusy = false;
      if (r === "ok") {
        shellState.pendingPermTarget = "";
        shellState.permPending = false;
        f.liveNotifyEnabled = true;
        setSwitch("liveNotifySwitch", true);
        renderShellIntegration(f);
        toast("充电实时通知已开启");
      } else if (r === "need_permission") {
        f.liveNotifyEnabled = false;
        setSwitch("liveNotifySwitch", false);
        toast("请在系统弹窗中授予通知权限");
        setTimeout(function() {
          shellState.permPending = false;
        }, 30000);
      } else {
        shellState.pendingPermTarget = "";
        shellState.permPending = false;
        f.liveNotifyEnabled = false;
        setSwitch("liveNotifySwitch", false);
        toast("开启失败：" + (r || "error:unknown"));
      }
    });
  }
  function bindPlugSummarySwitch() {
    var sw = $("plugSummarySwitch");
    if (!sw)
      return;
    sw.addEventListener("click", function() {
      if (shellState.summaryBusy || shellState.permPending)
        return;
      var f = shellState.features || getShellFeatures();
      if (!f || !f.liveNotify) {
        setSwitch("plugSummarySwitch", false);
        return;
      }
      var curOn = f.plugSummaryEnabled !== false;
      var nextOn = !curOn;
      shellState.summaryBusy = true;
      if (nextOn) {
        shellState.pendingPermTarget = "summary";
        shellState.userLiveBeforePerm = !!f.liveNotifyEnabled;
      }
      var r = "";
      try {
        r = setShellPlugSummary(nextOn);
      } catch (e) {
        r = "error:exception";
      }
      shellState.summaryBusy = false;
      if (r === "ok") {
        shellState.pendingPermTarget = "";
        shellState.permPending = false;
        f.plugSummaryEnabled = nextOn;
        setSwitch("plugSummarySwitch", nextOn);
        toast(nextOn ? "拔线充电小结通知已开启" : "拔线充电小结通知已关闭");
      } else if (r === "need_permission") {
        f.plugSummaryEnabled = false;
        setSwitch("plugSummarySwitch", false);
        toast("请在系统弹窗中授予通知权限");
        shellState.permPending = true;
        setTimeout(function() {
          shellState.permPending = false;
        }, 30000);
      } else if (r === "error:unsupported") {
        shellState.pendingPermTarget = "";
        shellState.permPending = false;
        toast("请更新至最新版「萤律」桌面入口以启用拔线充电小结");
      } else {
        shellState.pendingPermTarget = "";
        shellState.permPending = false;
        setSwitch("plugSummarySwitch", curOn);
        toast("设置拔线小结失败：" + (r || "error:unknown"));
      }
    });
  }
  function bindPermissionCallback() {
    window.__menghuaShellNotifyPerm = function(granted) {
      try {
        var target = shellState.pendingPermTarget;
        var liveBefore = !!shellState.userLiveBeforePerm;
        shellState.pendingPermTarget = "";
        shellState.permPending = false;
        var f = getShellFeatures();
        shellState.features = f;
        if (granted === true) {
          f.notifPermGranted = true;
          if (target === "summary") {
            if (f.liveNotifyEnabled === true && !liveBefore) {
              var rlOff = setShellLiveNotify(false);
              if (rlOff === "ok")
                f.liveNotifyEnabled = false;
            }
            var rsOn = setShellPlugSummary(true);
            f.plugSummaryEnabled = rsOn === "ok";
            toast(rsOn === "ok" ? "通知权限已授予，拔线小结已开启" : "拔线小结开启失败");
          } else if (target === "live") {
            var rlOn = setShellLiveNotify(shellState.pendingLiveIntent !== false);
            f.liveNotifyEnabled = rlOn === "ok" && shellState.pendingLiveIntent !== false;
            toast("通知权限已授予，插电时将自动显示实时通知");
          }
          shellState.features = getShellFeatures();
          renderShellIntegration(shellState.features);
        } else {
          if (target === "summary") {
            setShellPlugSummary(false);
            f.plugSummaryEnabled = false;
          } else if (target === "live") {
            setShellLiveNotify(false);
            f.liveNotifyEnabled = false;
          }
          f.notifPermGranted = false;
          shellState.features = getShellFeatures();
          renderShellIntegration(shellState.features);
          toast("未授予通知权限，可在系统应用设置中开启");
        }
        shellState.pendingLiveIntent = false;
        shellState.userLiveBeforePerm = false;
      } catch (e) {}
    };
  }
  function bindLiveNotifyMode() {
    var btns = document.querySelectorAll(".notify-mode-btn[data-notify-mode]");
    for (var i = 0;i < btns.length; i++) {
      btns[i].addEventListener("click", function() {
        var mode = this.getAttribute("data-notify-mode") === "compact" ? "compact" : "detailed";
        var f = shellState.features || getShellFeatures();
        if (!f || !f.liveNotify) {
          toast("当前外壳版本暂不支持通知模式切换");
          return;
        }
        var prev = f.liveNotifyMode || "detailed";
        if (mode === prev)
          return;
        var r = setShellLiveNotifyMode(mode);
        if (r === "ok") {
          f.liveNotifyMode = mode;
          renderShellIntegration(f);
          toast(mode === "compact" ? "实时通知已切换为简洁模式" : "实时通知已切换为详细模式");
        } else if (r === "error:unsupported") {
          toast("请升级至「萤律」V2.5.3+ 以支持简洁/详细双态通知");
        } else {
          toast("切换通知模式失败：" + (r || "error:unknown"));
        }
      });
    }
  }
  function bindShellIntegration() {
    shellState.tileChargeLimit = detectTileChargeLimit();
    renderShellIntegration();
    bindDesktopEntryActions();
    bindTileSelect();
    bindLiveNotifySwitch();
    bindPlugSummarySwitch();
    bindLiveNotifyMode();
    bindPermissionCallback();
    window.__menghuaShellSync = function() {
      try {
        renderShellIntegration();
      } catch (e) {}
    };
  }

  // webroot-src/js/main.js
  function copyAboutText(val, label) {
    var tipOk = "已复制" + (label ? label + "：" : "：") + val;
    var fallback = function() {
      try {
        var ta = document.createElement("textarea");
        ta.value = val;
        ta.style.position = "fixed";
        ta.style.opacity = "0";
        document.body.appendChild(ta);
        ta.select();
        var ok = document.execCommand("copy");
        document.body.removeChild(ta);
        toast(ok ? tipOk : (label || "内容") + "：" + val + "（请手动复制）");
      } catch (e) {
        toast((label || "内容") + "：" + val + "（请手动复制）");
      }
    };
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(val).then(function() {
          toast(tipOk);
        }, fallback);
        return;
      }
    } catch (e) {}
    fallback();
  }
  function bindAboutLinks() {
    var host = $("settingsIndex");
    if (host) {
      host.addEventListener("click", function(e) {
        var copyBtn = e.target && e.target.closest ? e.target.closest("[data-copy]") : null;
        if (copyBtn && host.contains(copyBtn)) {
          var val = copyBtn.getAttribute("data-copy");
          var copyLabel = copyBtn.getAttribute("data-copy-label") || "";
          if (val)
            copyAboutText(val, copyLabel);
          return;
        }
        var btn = e.target && e.target.closest ? e.target.closest("[data-fallback]") : null;
        if (!btn || !host.contains(btn))
          return;
        var scheme = btn.getAttribute("data-scheme") || btn.getAttribute("data-fallback");
        var fallback = btn.getAttribute("data-fallback");
        var label = btn.getAttribute("data-label") || "外部链接";
        if (!fallback)
          return;
        openExternal(scheme, fallback, label);
      });
    }
    var apkLabel = "WebUI";
    try {
      if (window.ksu && typeof window.ksu.appVersionCode === "function") {
        var vc = Number(window.ksu.appVersionCode()) || 0;
        var vn = typeof window.ksu.appVersionName === "function" ? String(window.ksu.appVersionName() || "") : "";
        if (vc > 0)
          apkLabel = "APK " + (vn ? vn + " (" + vc + ")" : vc);
      }
    } catch (e) {}
    if ($("aboutApkVer"))
      $("aboutApkVer").textContent = apkLabel;
    if ($("aboutApkLine"))
      $("aboutApkLine").textContent = apkLabel;
  }
  function jumpToCard(tab, subpageKey, cardId) {
    var scrollToCard = function() {
      if (subpageKey) {
        openSubpage(subpageKey, { noAnim: true });
      } else if (isSubpageOpen()) {
        exitSubpageQuiet();
      }
      var panel = $("tab-" + tab);
      var card = cardId ? $(cardId) : null;
      if (!panel || !card)
        return;
      var anc = card;
      while (anc) {
        if (anc.tagName === "DETAILS" && anc.open === false)
          anc.open = true;
        anc = anc.parentElement;
      }
      var prect = panel.getBoundingClientRect();
      var rect = card.getBoundingClientRect();
      var target = panel.scrollTop + (rect.top - prect.top) - Math.max(0, (panel.clientHeight - rect.height) / 2);
      if (!(target > 0))
        target = 0;
      try {
        panel.scrollTo({ top: target, behavior: "smooth" });
      } catch (e) {
        panel.scrollTop = target;
      }
      card.classList.remove("jump-flash");
      card.offsetWidth;
      card.classList.add("jump-flash");
      setTimeout(function() {
        card.classList.remove("jump-flash");
      }, 1800);
    };
    if (state.tab !== tab) {
      if (!subpageKey && isSubpageOpen())
        exitSubpageQuiet();
      switchTab(tab);
      afterSlide(scrollToCard);
    } else {
      scrollToCard();
    }
  }
  function bindTappableAction(id, handler) {
    var el = $(id);
    if (!el)
      return;
    el.classList.add("is-tappable");
    if (el.tagName !== "BUTTON") {
      el.setAttribute("role", "button");
      el.setAttribute("tabindex", "0");
      el.addEventListener("keydown", function(e) {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          handler(e);
        }
      });
    }
    el.addEventListener("click", handler);
  }
  function bindCardJumps() {
    bindTappableAction("liveChartWrap", function() {
      var ov = $("tab-overview");
      if (ov)
        state.overviewReturnScroll = ov.scrollTop || 0;
      jumpToCard("diag", null, "csvSessionsCard");
      if (!state.csvLoaded)
        triggerLoadDiag(true);
    });
    bindTappableAction("socRing", function() {
      openBatteryDetail($("socRing"));
    });
    bindTappableAction("heroPowerBox", function() {
      var d = state.status || {};
      var at = state.lastStatusAt ? formatClockHm(state.lastStatusAt) : "—";
      var ib = d.IBAT_MA || "—";
      var cs = cellSeriesLabel(d);
      toast("采样 " + at + " · " + (cs ? cs + " " : "") + "整包功率 · 电池电流 " + ib + " mA（负值充入 / 正值流出）");
    });
    bindTappableAction("protoChip", function() {
      var d = state.status || {};
      if (d.PROTO_PRESET_ACTIVE && d.PROTO_PRESET_ACTIVE !== "auto") {
        jumpToCard("charging", null, "protoPresetCard");
      } else {
        jumpToCard("charging", "charging:proto", "protoCard");
      }
    });
    bindTappableAction("socChip", function() {
      openBatteryDetail($("socChip"));
    });
    bindTappableAction("hookChip", function() {
      jumpToCard("diag", "diag:hooks", "diagHookCard");
    });
    bindTappableAction("svoocChip", function() {
      jumpToCard("diag", "diag:hooks", "diagHookCard");
    });
    bindTappableAction("heroTempTile", function() {
      jumpToCard("charging", "charging:thermal", "thermalTargetCard");
    });
    bindTappableAction("heroIbatTile", function() {
      jumpToCard("diag", "diag:adv", "advInfoCard");
    });
    bindTappableAction("heroTargetTile", function() {
      jumpToCard("charging", "charging:expert", "expertCapsCard");
    });
    bindTappableAction("heroThermalCeilTile", function() {
      jumpToCard("charging", "charging:thermal", "thermalTargetCard");
    });
    bindTappableAction("ovSvcPill", function() {
      var ov = $("tab-overview");
      if (ov)
        state.overviewReturnScroll = ov.scrollTop || 0;
      jumpToCard("diag", "diag:logs", "maintenanceCard");
    });
    bindTappableAction("tfgTile", function() {
      jumpToCard("diag", "diag:hooks", "diagHookCard");
    });
    bindTappableAction("sohTile", function() {
      openBatteryDetail($("sohTile"));
    });
    bindTappableAction("cycleTile", function() {
      openBatteryDetail($("cycleTile"));
    });
    bindTappableAction("cutoffItem", function() {
      jumpToCard("features", "features:jierong", "jierongCard");
    });
    bindTappableAction("brightFccItem", function(e) {
      if (e && typeof e.stopPropagation === "function")
        e.stopPropagation();
      jumpToCard("charging", "charging:thermal", "brightCapCard");
    });
    bindTappableAction("chargeCard", function() {
      jumpToCard("charging", "charging:proto", "protoCard");
    });
    bindTappableAction("thermalCard", function() {
      jumpToCard("charging", "charging:thermal", "thermalTargetCard");
    });
    bindTappableAction("csvChartPreview", function() {
      openCsvModal();
    });
    onEl("ovLz4kds", "click", function() {
      jumpToCard("features", "features:zram", "zramCard");
    });
    onEl("ovPps55w", "click", function() {
      jumpToCard("charging", "charging:proto", "protoCard");
    });
    onEl("ovLimitNight", "click", function() {
      var d = state.status || {};
      if (d.CFG_CHARGE_LIMIT_ENABLE !== "1" && d.CFG_NIGHT_MODE_ENABLE === "1") {
        jumpToCard("charging", "charging:night", "nightModeCard");
      } else {
        jumpToCard("charging", "charging:limit", "chargeLimitCard");
      }
    });
    onEl("ovAppProto", "click", function() {
      var d = state.status || {};
      if (d.PROTO_PRESET_ACTIVE && d.PROTO_PRESET_ACTIVE !== "auto") {
        jumpToCard("charging", null, "protoPresetCard");
      } else {
        jumpToCard("charging", "charging:app", "appChargeCard");
      }
    });
    onEl("ovThermalBright", "click", function() {
      jumpToCard("charging", "charging:thermal", "thermalTargetCard");
    });
    onEl("ovSysQuick", "click", function() {
      if (isSubpageOpen())
        exitSubpageQuiet();
      switchTab("features");
    });
    var reasonBar = $("strategyReasonBar");
    if (reasonBar) {
      var reasonMap = {
        pd_boost: ["charging", "charging:proto", "pdBoostCard"],
        temp_full: ["charging", "charging:limit", "chargeLimitCard"],
        charge_limit: ["charging", "charging:limit", "chargeLimitCard"],
        limit: ["charging", "charging:limit", "chargeLimitCard"],
        night: ["charging", "charging:night", "nightModeCard"],
        app: ["charging", "charging:app", "appChargeCard"],
        proto: ["charging", null, "protoPresetCard"]
      };
      reasonBar.addEventListener("click", function(e) {
        var btn = e.target && e.target.closest ? e.target.closest("[data-reason]") : null;
        if (!btn || !reasonBar.contains(btn))
          return;
        var target = reasonMap[btn.getAttribute("data-reason")];
        if (target)
          jumpToCard(target[0], target[1], target[2]);
      });
    }
  }
  function bindEvents() {
    (function bindDirtyDelegation() {
      function syncDirty() {
        setDirty(isFormDirty());
        renderPresets(state.status || null);
        renderSubpageSummaries(state.status || null);
      }
      var panels = [$("tab-charging"), $("tab-features")];
      for (var p = 0;p < panels.length; p++) {
        if (!panels[p])
          continue;
        panels[p].addEventListener("input", syncDirty, true);
        panels[p].addEventListener("change", syncDirty, true);
      }
    })();
    var navs = document.querySelectorAll(".nav-item");
    for (var i = 0;i < navs.length; i++) {
      navs[i].addEventListener("click", function() {
        var target = this.getAttribute("data-tab");
        if (!target)
          return;
        var doNav = function() {
          if (isSubpageOpen()) {
            if (target === state.tab) {
              closeSubpage();
              return;
            }
            exitSubpageQuiet();
          }
          switchTab(target);
          if (target === "overview" && state.overviewReturnScroll > 0) {
            var ovp = $("tab-overview");
            if (ovp)
              ovp.scrollTop = state.overviewReturnScroll;
            state.overviewReturnScroll = 0;
          }
        };
        if (isSubpageOpen() && state.dirty) {
          confirmLeaveIfDirty(doNav);
          return;
        }
        doNav();
      });
    }
    onEl("refreshBtn", "click", function() {
      if (state.busy)
        return;
      loadStatus(true);
      if (state.tab === "diag")
        loadDiag(true);
      toast("已刷新");
    });
    onEl("rebootBtn", "click", function() {
      openModal("重启设备", "将立即重启设备（用于使 ZRAM 侧载、媒体音量或模块更新生效），确定继续？", function() {
        enqueueMutation(async function() {
          toast("正在重启设备…");
          var res = await execAsync("svc power reboot || reboot", 1e4);
          if (res && res.code !== 0) {
            toast("重启指令执行失败，请手动重启");
          }
        });
      }, { confirmText: "立即重启设备", cancelText: "取消", confirmDanger: true });
    });
    function handleProtoSwitchClick(cfgKey, switchId) {
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var curU = state.status.CFG_UFCS_ENABLE === "0" ? "0" : "1";
        var curV = state.status.CFG_VOOC_ENABLE === "0" ? "0" : "1";
        var curP = state.status.CFG_PPS_ENABLE === "0" ? "0" : "1";
        var prevVal = state.status[cfgKey] === "0" ? "0" : "1";
        var next = prevVal === "1" ? "0" : "1";
        var nextU = cfgKey === "CFG_UFCS_ENABLE" ? next : curU;
        var nextV = cfgKey === "CFG_VOOC_ENABLE" ? next : curV;
        var nextP = cfgKey === "CFG_PPS_ENABLE" ? next : curP;
        if (nextU === "0" && nextV === "0" && nextP === "0") {
          setSwitch(switchId, prevVal === "1");
          toast("至少保留一种快充协议，不能同时关闭 UFCS / VOOC / PPS");
          return;
        }
        setSwitch(switchId, next === "1");
        state.status[cfgKey] = next;
        var confKey = cfgKey.replace(/^CFG_/, "");
        await applyConfPairs([confKey + "=" + next], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          onRollback: function() {
            if (state.status)
              state.status[cfgKey] = prevVal;
            setSwitch(switchId, prevVal === "1");
          }
        });
      });
    }
    onEl("ufcsSwitch", "click", function() {
      handleProtoSwitchClick("CFG_UFCS_ENABLE", "ufcsSwitch");
    });
    onEl("voocSwitch", "click", function() {
      handleProtoSwitchClick("CFG_VOOC_ENABLE", "voocSwitch");
    });
    onEl("ppsSwitch", "click", function() {
      handleProtoSwitchClick("CFG_PPS_ENABLE", "ppsSwitch");
    });
    onEl("pps5aSwitch", "click", function() {
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var cur = pps55wViewState(state.status);
        if (!cur.canActivate)
          return;
        var prev5a = state.status.CFG_PPS_5A_ENABLE === "0" ? "0" : "1";
        var prevKo = state.status.CFG_PPS_55W_KO_ENABLE === "1" ? "1" : "0";
        var dtbo5a = state.status.DTBO_PPS_5A === "1";
        var nextOn = !cur.enabled;
        var pairs = nextOn ? dtbo5a ? ["PPS_5A_ENABLE=1"] : ["PPS_5A_ENABLE=1", "PPS_55W_KO_ENABLE=1"] : ["PPS_5A_ENABLE=0", "PPS_55W_KO_ENABLE=0"];
        setSwitch("pps5aSwitch", nextOn);
        state.status.CFG_PPS_5A_ENABLE = nextOn ? "1" : "0";
        if (!dtbo5a || !nextOn)
          state.status.CFG_PPS_55W_KO_ENABLE = nextOn ? "1" : "0";
        await applyConfPairs(pairs, {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          onRollback: function() {
            if (state.status) {
              state.status.CFG_PPS_5A_ENABLE = prev5a;
              state.status.CFG_PPS_55W_KO_ENABLE = prevKo;
            }
            setSwitch("pps5aSwitch", cur.enabled);
          }
        });
      });
    });
    onEl("pdBoostSwitch", "click", function() {
      enqueueMutation(async function() {
        if (!state.status || state.status.CFG_CHARGE_ENABLE === "0")
          return;
        var prev = state.status.CFG_PD_WIRED_BOOST_ENABLE === "1" ? "1" : "0";
        var next = prev === "1" ? "0" : "1";
        setSwitch("pdBoostSwitch", next === "1");
        state.status.CFG_PD_WIRED_BOOST_ENABLE = next;
        await applyConfPairs(["PD_WIRED_BOOST_ENABLE=" + next], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          onRollback: function() {
            if (state.status)
              state.status.CFG_PD_WIRED_BOOST_ENABLE = prev;
            setSwitch("pdBoostSwitch", prev === "1");
          }
        });
      });
    });
    onEl("shutdownSwitch", "click", function() {
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var prevVal = state.status.CFG_SHUTDOWN_ENABLE === "0" ? "0" : "1";
        var next = prevVal === "1" ? "0" : "1";
        setSwitch("shutdownSwitch", next === "1");
        state.status.CFG_SHUTDOWN_ENABLE = next;
        var pairs = ["SHUTDOWN_ENABLE=" + next];
        var sdRaw = Number(state.status.CFG_GAUGE_SHUTDOWN_VOLTAGE);
        var tmRaw = Number(state.status.CFG_GAUGE_TERM_VOLTAGE);
        if (!isFinite(sdRaw) || sdRaw < 2600 || sdRaw > 3100)
          pairs.push("GAUGE_SHUTDOWN_VOLTAGE=2800");
        if (!isFinite(tmRaw) || tmRaw < 2600 || tmRaw > 3100)
          pairs.push("GAUGE_TERM_VOLTAGE=2800");
        await applyConfPairs(pairs, {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          onRollback: function() {
            if (state.status)
              state.status.CFG_SHUTDOWN_ENABLE = prevVal;
            setSwitch("shutdownSwitch", prevVal === "1");
          }
        });
      });
    });
    onEl("chargeEnableSwitch", "click", function() {
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var prevVal = state.status.CFG_CHARGE_ENABLE === "0" ? "0" : "1";
        var next = prevVal === "1" ? "0" : "1";
        setSwitch("chargeEnableSwitch", next === "1");
        state.status.CFG_CHARGE_ENABLE = next;
        await applyConfPairs(["CHARGE_ENABLE=" + next], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          successMsg: next === "1" ? "已启用充电接管控制（约 3 秒内恢复接管）" : "已关闭充电接管控制：仅停用充电控流与 cvchg.ko，ZRAM / 触控 / 高刷 / 解容等独立功能不受影响",
          onRollback: function() {
            if (state.status)
              state.status.CFG_CHARGE_ENABLE = prevVal;
            setSwitch("chargeEnableSwitch", prevVal === "1");
          }
        });
      });
    });
    onEl("shutdownTermSwitch", "click", function() {
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var prevVal = state.status.CFG_SHUTDOWN_TERM_ENABLE === "1" ? "1" : "0";
        var next = prevVal === "1" ? "0" : "1";
        setSwitch("shutdownTermSwitch", next === "1");
        state.status.CFG_SHUTDOWN_TERM_ENABLE = next;
        await applyConfPairs(["SHUTDOWN_TERM_ENABLE=" + next], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          successMsg: next === "1" ? "已开启高级：同时修改电量计截止电压" : "已关闭：电量计截止电压释放回原厂",
          onRollback: function() {
            if (state.status)
              state.status.CFG_SHUTDOWN_TERM_ENABLE = prevVal;
            setSwitch("shutdownTermSwitch", prevVal === "1");
          }
        });
      });
    });
    onEl("lowBattSwitch", "click", function() {
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var prevVal = state.status.CFG_LOW_BATT_HOLD_ENABLE === "1" ? "1" : "0";
        var next = prevVal === "1" ? "0" : "1";
        var mode = state.status.CFG_LOW_BATT_HOLD_MODE === "dumpsys" ? "dumpsys" : "native";
        setSwitch("lowBattSwitch", next === "1");
        state.status.CFG_LOW_BATT_HOLD_ENABLE = next;
        await applyConfPairs(["LOW_BATT_HOLD_ENABLE=" + next], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          successMsg: next === "1" ? mode === "native" ? "已开启防超级省电（原生策略）" : "已开启防超级省电（电量伪装）" : "已关闭防超级省电",
          onRollback: function() {
            if (state.status)
              state.status.CFG_LOW_BATT_HOLD_ENABLE = prevVal;
            setSwitch("lowBattSwitch", prevVal === "1");
          }
        });
      });
    });
    (function bindSuperPsMode() {
      var group = $("superPsModeGroup");
      if (!group)
        return;
      group.addEventListener("click", function(e) {
        var btn = e.target && e.target.closest ? e.target.closest("[data-super-mode]") : null;
        if (!btn || !group.contains(btn))
          return;
        var mode = btn.getAttribute("data-super-mode");
        if (!mode || !state.status || mode === (state.status.CFG_LOW_BATT_HOLD_MODE === "dumpsys" ? "dumpsys" : "native"))
          return;
        enqueueMutation(async function() {
          var prev = state.status.CFG_LOW_BATT_HOLD_MODE === "dumpsys" ? "dumpsys" : "native";
          state.status.CFG_LOW_BATT_HOLD_MODE = mode;
          renderStatus(state.status, { cached: true });
          await applyConfPairs(["LOW_BATT_HOLD_MODE=" + mode], {
            quiet: true,
            revertOnFail: true,
            keepDirty: true,
            successMsg: mode === "native" ? "已切换为原生策略" : "已切换为电量伪装",
            onRollback: function() {
              if (state.status)
                state.status.CFG_LOW_BATT_HOLD_MODE = prev;
              renderStatus(state.status, { cached: true });
            }
          });
        });
      });
    })();
    onEl("superPsBackupBtn", "click", function() {
      enqueueMutation(async function() {
        var res = await execAsync(sh("super_ps_backup"));
        var kv = parseKV(res.out);
        if (!isCmdOk(res, kv)) {
          toast(formatCmdError(res, kv, "备份策略失败"));
          return;
        }
        toast("已备份当前策略");
        loadStatus(true);
      });
    });
    onEl("superPsRestoreBtn", "click", function() {
      enqueueMutation(async function() {
        var res = await execAsync(sh("super_ps_restore"));
        var kv = parseKV(res.out);
        if (!isCmdOk(res, kv)) {
          toast(formatCmdError(res, kv, "恢复原厂策略失败"));
          return;
        }
        toast("已恢复原厂策略并关闭防超级省电");
        loadStatus(true);
      });
    });
    function applyTouchRate(rate) {
      if (!state.status)
        return;
      var prevRate = num(state.status.CFG_TOUCH_RATE, 360);
      state.status.CFG_TOUCH_RATE = String(rate);
      state.touchCustomOpen = false;
      renderTouchRate(rate, state.status.TOUCH_AVAILABLE === "1", state.status.CFG_TOUCH_ENABLE === "1", num(state.status.TOUCH_RATE, rate));
      enqueueMutation(async function() {
        await applyConfPairs(["TOUCH_RATE=" + rate], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          successMsg: "触控采样率已设置为 " + rate + "Hz",
          onRollback: function() {
            if (state.status)
              state.status.CFG_TOUCH_RATE = String(prevRate);
            renderTouchRate(prevRate, state.status.TOUCH_AVAILABLE === "1", state.status.CFG_TOUCH_ENABLE === "1", num(state.status.TOUCH_RATE, prevRate));
          }
        });
      });
    }
    onEl("touchSwitch", "click", function() {
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var prevVal = state.status.CFG_TOUCH_ENABLE === "0" ? "0" : "1";
        var next = prevVal === "1" ? "0" : "1";
        setSwitch("touchSwitch", next === "1");
        state.status.CFG_TOUCH_ENABLE = next;
        var pairs = ["TOUCH_ENABLE=" + next];
        if (next === "1")
          pairs.push("TOUCH_RATE=" + num(state.status.CFG_TOUCH_RATE, 360));
        var touchXml = isPkr110Device(state.status) && (state.status.DEVICE_MODEL || state.status.DEVICE_TIER) ? "；PKR110 静态触控 XML 需重启后生效" : "；当前机型不挂载 24811 静态触控 XML";
        await applyConfPairs(pairs, {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          successMsg: next === "1" ? state.status.TOUCH_AVAILABLE === "1" ? "触控优化已开启；采样率立即生效" + touchXml : "触控优化已开启；未检测到 touchHidlTest" + touchXml : "触控优化已关闭；已恢复原厂 120Hz" + touchXml,
          onRollback: function() {
            if (state.status)
              state.status.CFG_TOUCH_ENABLE = prevVal;
            setSwitch("touchSwitch", prevVal === "1");
          }
        });
      });
    });
    onEl("brightCapSwitch", "click", function() {
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var prev = state.status.CFG_BRIGHT_SCREEN_CAP_ENABLE === "1" ? "1" : "0";
        var next = prev === "1" ? "0" : "1";
        setSwitch("brightCapSwitch", next === "1");
        state.status.CFG_BRIGHT_SCREEN_CAP_ENABLE = next;
        await applyConfPairs(["BRIGHT_SCREEN_CAP_ENABLE=" + next], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          successMsg: next === "1" ? "亮屏限制已开启；亮屏时电流压到上限值，息屏自动恢复" : "亮屏限制已关闭；电流上限恢复到完整值",
          onRollback: function() {
            if (state.status)
              state.status.CFG_BRIGHT_SCREEN_CAP_ENABLE = prev;
            setSwitch("brightCapSwitch", prev === "1");
          }
        });
        renderBrightCap(state.status || {});
      });
    });
    onEl("shellInjectSwitch", "click", function() {
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var prev = state.status.CFG_SHELL_TEMP_INJECT === "1" ? "1" : "0";
        var next = prev === "1" ? "0" : "1";
        setSwitch("shellInjectSwitch", next === "1");
        state.status.CFG_SHELL_TEMP_INJECT = next;
        await applyConfPairs(["SHELL_TEMP_INJECT=" + next], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          successMsg: next === "1" ? "门控壳温注入已开启；接管期按配置注入壳温" : "门控壳温注入已关闭；恢复原厂壳温",
          onRollback: function() {
            if (state.status)
              state.status.CFG_SHELL_TEMP_INJECT = prev;
            setSwitch("shellInjectSwitch", prev === "1");
          }
        });
      });
    });
    onEl("bypassForceBuckSwitch", "click", function() {
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var prev = state.status.CFG_BYPASS_FORCE_BUCK === "1" ? "1" : "0";
        var next = prev === "1" ? "0" : "1";
        setSwitch("bypassForceBuckSwitch", next === "1");
        state.status.CFG_BYPASS_FORCE_BUCK = next;
        await applyConfPairs(["BYPASS_FORCE_BUCK=" + next], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          successMsg: next === "1" ? "系统旁路供电增强已开启；仅在 ColorOS 旁路充电时生效" : "系统旁路供电增强已关闭",
          onRollback: function() {
            if (state.status)
              state.status.CFG_BYPASS_FORCE_BUCK = prev;
            setSwitch("bypassForceBuckSwitch", prev === "1");
          }
        });
      });
    });
    onEl("touchAutoSwitch", "click", function() {
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var prev = state.status.CFG_TOUCH_AUTO_SWITCH === "1" ? "1" : "0";
        var next = prev === "1" ? "0" : "1";
        setSwitch("touchAutoSwitch", next === "1");
        state.status.CFG_TOUCH_AUTO_SWITCH = next;
        var pairs = ["TOUCH_AUTO_SWITCH=" + next];
        if (next === "1") {
          pairs.push("TOUCH_RATE_GLOBAL=" + num(state.status.CFG_TOUCH_RATE_GLOBAL, num(state.status.CFG_TOUCH_RATE, 360)));
        }
        await applyConfPairs(pairs, {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          successMsg: next === "1" ? "按应用切换已开启；约 2 秒内按规则生效，未命中规则用全局档" : "按应用切换已关闭；恢复单一固定采样率",
          onRollback: function() {
            if (state.status)
              state.status.CFG_TOUCH_AUTO_SWITCH = prev;
            setSwitch("touchAutoSwitch", prev === "1");
          }
        });
        renderTouchAuto(state.status);
      });
    });
    (function bindTouchGlobalGroup() {
      var group = $("touchGlobalGroup");
      if (!group)
        return;
      group.addEventListener("click", function(e) {
        var btn = e.target && e.target.closest ? e.target.closest("[data-touch-global]") : null;
        if (!btn || !group.contains(btn))
          return;
        var v = num(btn.getAttribute("data-touch-global"), 0);
        if (!v)
          return;
        enqueueMutation(async function() {
          var prev = num(state.status ? state.status.CFG_TOUCH_RATE_GLOBAL : 360, 360);
          if (state.status)
            state.status.CFG_TOUCH_RATE_GLOBAL = String(v);
          renderTouchAuto(state.status || {});
          await applyConfPairs(["TOUCH_RATE_GLOBAL=" + v], {
            quiet: true,
            revertOnFail: true,
            keepDirty: true,
            successMsg: "全局档位已设为 " + v + "Hz",
            onRollback: function() {
              if (state.status)
                state.status.CFG_TOUCH_RATE_GLOBAL = String(prev);
              renderTouchAuto(state.status || {});
            }
          });
        });
      });
    })();
    (function bindTouchRuleRate() {
      var grp = $("touchRuleRateGroup");
      if (!grp)
        return;
      grp.addEventListener("click", function(e) {
        var btn = e.target && e.target.closest ? e.target.closest("[data-rule-rate]") : null;
        if (!btn || !grp.contains(btn))
          return;
        state.touchRuleRate = num(btn.getAttribute("data-rule-rate"), 120);
        var all = grp.querySelectorAll("[data-rule-rate]");
        for (var i = 0;i < all.length; i++) {
          all[i].classList.toggle("active", all[i] === btn);
        }
      });
    })();
    onEl("touchRuleFgBtn", "click", function() {
      openAppPicker("inTouchRulePkg");
    });
    onEl("appPickerSearch", "input", function() {
      var kw = this.value;
      if (runtime.appSearchTimer)
        clearTimeout(runtime.appSearchTimer);
      runtime.appSearchTimer = setTimeout(function() {
        doAppSearch(kw);
      }, 320);
    });
    onEl("appPickerSheet", "click", function(e) {
      if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close"))
        closeAppPicker();
    });
    onEl("ruleEditSheet", "click", function(e) {
      if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close"))
        closeRuleEdit();
    });
    onEl("ruleEditSave", "click", function() {
      var pkg = RULE_EDIT.pkg, rate = RULE_EDIT.rate;
      if (!pkg)
        return;
      enqueueMutation(async function() {
        var res = await execAsync(shArgs(["touch_rules", "add", pkg, String(rate)]));
        var kv = parseKV(res.out);
        if (isCmdOk(res, kv)) {
          toast(pkg + " → " + rate + "Hz");
          closeRuleEdit();
          await loadTouchRules();
        } else {
          toast(formatCmdError(res, kv, "保存失败"));
        }
      });
    });
    onEl("touchRuleAddBtn", "click", function() {
      enqueueMutation(async function() {
        var inp = $("inTouchRulePkg");
        var pkg = inp ? String(inp.value || "").trim() : "";
        if (!/^[A-Za-z0-9_.]+$/.test(pkg)) {
          toast("包名格式不对");
          return;
        }
        var rate = state.touchRuleRate || 120;
        var res = await execAsync(shArgs(["touch_rules", "add", pkg, String(rate)]));
        var kv = parseKV(res.out);
        if (isCmdOk(res, kv)) {
          clearTouchRuleDeleteError(pkg);
          toast("已添加 " + pkg + " → " + rate + "Hz");
          if (inp)
            inp.value = "";
          updateTouchSelectedPreview("", "");
          await loadTouchRules();
        } else {
          toast(formatCmdError(res, kv, "添加失败"));
        }
      });
    });
    onEl("inTouchRulePkg", "input", function() {
      var val = String(this.value || "").trim();
      updateTouchSelectedPreview(val, "");
    });
    function execDeleteTouchRule(pkg) {
      if (!pkg)
        return;
      enqueueMutation(async function() {
        var res = await execAsync(shArgs(["touch_rules", "del", pkg]));
        var kv = parseKV(res.out);
        if (isCmdOk(res, kv)) {
          clearTouchRuleDeleteError(pkg);
          toast("已删除 " + pkg);
        } else {
          var errMsg = formatCmdError(res, kv, "删除失败");
          setTouchRuleDeleteError(pkg, errMsg);
          toast("删除失败，规则仍保留：" + errMsg);
        }
        await loadTouchRules();
      });
    }
    $("touchRulesList") && $("touchRulesList").addEventListener("click", function(e) {
      var retryBtn = e.target && e.target.closest ? e.target.closest("[data-rule-del-retry]") : null;
      if (retryBtn) {
        e.stopPropagation();
        execDeleteTouchRule(retryBtn.getAttribute("data-rule-del-retry"));
        return;
      }
      var btn = e.target && e.target.closest ? e.target.closest("[data-rule-del]") : null;
      if (!btn)
        return;
      e.stopPropagation();
      execDeleteTouchRule(btn.getAttribute("data-rule-del"));
    });
    onEl("touchRuleClearBtn", "click", function() {
      enqueueMutation(async function() {
        var res = await execAsync(sh("touch_rules clear"));
        var kv = parseKV(res.out);
        if (isCmdOk(res, kv)) {
          toast("规则已清空");
        } else {
          toast(formatCmdError(res, kv, "清空失败"));
        }
        await loadTouchRules();
      });
    });
    (function bindTouchRateGroup() {
      var group = $("touchRateGroup");
      if (!group)
        return;
      group.addEventListener("click", function(e) {
        var btn = e.target && e.target.closest ? e.target.closest("[data-touch-rate]") : null;
        if (!btn || !group.contains(btn))
          return;
        var v = btn.getAttribute("data-touch-rate");
        if (v === "custom") {
          state.touchCustomOpen = true;
          if (state.status) {
            renderTouchRate(num(state.status.CFG_TOUCH_RATE, 360), state.status.TOUCH_AVAILABLE === "1", state.status.CFG_TOUCH_ENABLE === "1");
          }
          var inp = $("inTouchRate");
          if (inp) {
            inp.focus();
            inp.select();
          }
          return;
        }
        var rate = Number(v);
        if (!isFinite(rate) || rate < 60 || rate > 1000)
          return;
        applyTouchRate(rate);
      });
    })();
    onEl("touchRateApplyBtn", "click", function() {
      var inp = $("inTouchRate");
      if (!inp)
        return;
      var v = parseInt(inp.value, 10);
      if (!isFinite(v) || v < 60 || v > 1000) {
        toast("采样率需为 60–1000 的整数");
        inp.focus();
        return;
      }
      applyTouchRate(v);
    });
    onEl("inTouchRate", "keydown", function(e) {
      if (e.key === "Enter") {
        e.preventDefault();
        if ($("touchRateApplyBtn"))
          $("touchRateApplyBtn").click();
      }
    });
    function applyVolumeSteps(steps) {
      if (!state.status)
        return;
      var prev = Math.round(num(state.status.CFG_MEDIA_VOLUME_STEPS, 30));
      if (steps === prev) {
        toast(steps === 0 ? "媒体音量已是原厂" : "媒体音量已是 " + steps + " 阶");
        return;
      }
      var isPreset = steps === 0 || steps === 30 || steps === 50;
      state.volumeCustomOpen = !isPreset;
      state.status.CFG_MEDIA_VOLUME_STEPS = String(steps);
      renderVolumeControls(state.status);
      enqueueMutation(async function() {
        var ok = await applyConfPairs(["MEDIA_VOLUME_STEPS=" + steps], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true
        });
        if (!ok && state.status) {
          state.status.CFG_MEDIA_VOLUME_STEPS = String(prev);
          renderVolumeControls(state.status);
        } else if (ok) {
          var vinp = $("inVolumeSteps");
          if (vinp && vinp.dataset)
            delete vinp.dataset.userEdited;
        }
      });
    }
    (function bindVolumeGroup() {
      var group = $("volumeStepsGroup");
      if (!group)
        return;
      group.addEventListener("click", function(e) {
        var btn = e.target && e.target.closest ? e.target.closest("[data-vol-steps]") : null;
        if (!btn || !group.contains(btn))
          return;
        var v = btn.getAttribute("data-vol-steps");
        if (v === "custom") {
          state.volumeCustomOpen = true;
          if (state.status)
            renderVolumeControls(state.status);
          var inp = $("inVolumeSteps");
          if (inp) {
            inp.focus();
            inp.select();
          }
          return;
        }
        var steps = Number(v);
        if (!isFinite(steps) || steps !== 0 && (steps < 5 || steps > 100))
          return;
        var vinp2 = $("inVolumeSteps");
        if (vinp2 && vinp2.dataset)
          delete vinp2.dataset.userEdited;
        applyVolumeSteps(steps);
      });
    })();
    onEl("volumeApplyBtn", "click", function() {
      var inp = $("inVolumeSteps");
      if (!inp)
        return;
      var v = parseInt(inp.value, 10);
      if (!isFinite(v) || v < 5 || v > 100) {
        toast("媒体音量总档位需为 5–100 的整数");
        inp.focus();
        return;
      }
      applyVolumeSteps(v);
    });
    onEl("inVolumeSteps", "keydown", function(e) {
      if (e.key === "Enter") {
        e.preventDefault();
        if ($("volumeApplyBtn"))
          $("volumeApplyBtn").click();
      }
    });
    onEl("inVolumeSteps", "input", function() {
      if (this && this.dataset)
        this.dataset.userEdited = "1";
    });
    onEl("zramSwitch", "click", function() {
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var prev = state.status.CFG_ZRAM_ENABLE === "1" ? "1" : "0";
        var next = prev === "1" ? "0" : "1";
        if (next === "1" && state.status.ZRAM_SUPPORTED !== "1") {
          toast("当前内核或设备不支持 ZRAM 接管");
          renderZramControls(state.status);
          return;
        }
        setSwitch("zramSwitch", next === "1");
        state.status.CFG_ZRAM_ENABLE = next;
        renderZramControls(state.status);
        var lzDetected = state.status.ZRAM_LZ4KDS_DETECTED === "1";
        var ok = await applyConfPairs(["ZRAM_ENABLE=" + next], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          successMsg: next === "1" ? lzDetected ? "已检测到独立 lz4kds 内存压缩模块，建议仅在单侧接管，避免开机双重建" : undefined : "ZRAM 已关闭，重启后恢复系统默认"
        });
        if (!ok && state.status) {
          state.status.CFG_ZRAM_ENABLE = prev;
          renderZramControls(state.status);
        }
      });
    });
    function applyZramSize(mb) {
      if (!state.status)
        return;
      var prev = Math.round(num(state.status.CFG_ZRAM_SIZE_MB, 16384));
      if (mb === prev) {
        toast("ZRAM 容量已是 " + fmtZramSize(mb));
        return;
      }
      var enabled = state.status.CFG_ZRAM_ENABLE === "1";
      var isPreset = [10240, 12288, 16384, 20480, 24576].indexOf(mb) >= 0;
      state.zramCustomOpen = !isPreset;
      state.status.CFG_ZRAM_SIZE_MB = String(mb);
      renderZramControls(state.status);
      enqueueMutation(async function() {
        var ok = await applyConfPairs(["ZRAM_SIZE_MB=" + mb], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          successMsg: enabled ? undefined : "ZRAM 容量已保存为 " + fmtZramSize(mb) + "，开启后应用"
        });
        if (!ok && state.status) {
          state.status.CFG_ZRAM_SIZE_MB = String(prev);
          renderZramControls(state.status);
        }
      });
    }
    (function bindZramSizeGroup() {
      var group = $("zramSizeGroup");
      if (!group)
        return;
      group.addEventListener("click", function(e) {
        var btn = e.target && e.target.closest ? e.target.closest("[data-zram-mb]") : null;
        if (!btn || !group.contains(btn))
          return;
        var v = btn.getAttribute("data-zram-mb");
        if (v === "custom") {
          state.zramCustomOpen = true;
          if (state.status)
            renderZramControls(state.status);
          var inp = $("inZramSize");
          if (inp) {
            inp.focus();
            inp.select();
          }
          return;
        }
        var mb = Number(v);
        if (!isFinite(mb) || mb < 512 || mb > 32768)
          return;
        applyZramSize(mb);
      });
    })();
    onEl("zramSizeApplyBtn", "click", function() {
      var inp = $("inZramSize");
      if (!inp)
        return;
      var v = parseInt(inp.value, 10);
      if (!isFinite(v) || v < 512 || v > 32768) {
        toast("ZRAM 容量需为 512–32768 MB 的整数");
        inp.focus();
        return;
      }
      applyZramSize(v);
    });
    onEl("inZramSize", "keydown", function(e) {
      if (e.key === "Enter") {
        e.preventDefault();
        if ($("zramSizeApplyBtn"))
          $("zramSizeApplyBtn").click();
      }
    });
    function applyZramAlgo(val) {
      val = String(val || "");
      if (!/^[A-Za-z0-9_-]{1,24}$/.test(val)) {
        toast("无效的压缩算法名称");
        return;
      }
      if (!state.status || val === state.status.CFG_ZRAM_ALGO)
        return;
      var prev = state.status.CFG_ZRAM_ALGO || "zstd";
      var enabled = state.status.CFG_ZRAM_ENABLE === "1";
      state.status.CFG_ZRAM_ALGO = val;
      enqueueMutation(async function() {
        var ok = await applyConfPairs(["ZRAM_ALGO=" + val], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          successMsg: enabled ? undefined : "压缩算法已保存为 " + val + "，开启后应用"
        });
        if (!ok && state.status) {
          state.status.CFG_ZRAM_ALGO = prev;
          state.zramAlgoSig = "";
          renderZramControls(state.status);
        }
      });
    }
    onEl("zramAlgoTrigger", "click", function() {
      if (!state.status)
        return;
      var raw = String(state.status.ZRAM_AVAILABLE_ALGOS || "").trim();
      var algos = raw ? raw.split(/\s+/).filter(Boolean) : [];
      var seen = {};
      var list = [];
      var isPkr110 = isPkr110Device(state.status);
      var builtinOk = isBuiltinLz4kdsAllowed(state.status);
      if (builtinOk) {
        var builtinAlgos = ["lz4kds", "lz4kd"];
        for (var bi = 0;bi < builtinAlgos.length; bi++) {
          seen[builtinAlgos[bi]] = 1;
          list.push(builtinAlgos[bi]);
        }
      }
      for (var i = 0;i < algos.length; i++) {
        if (!algos[i] || seen[algos[i]])
          continue;
        seen[algos[i]] = 1;
        list.push(algos[i]);
      }
      var cur = String(state.status.CFG_ZRAM_ALGO || "zstd");
      var active = String(state.status.ZRAM_ALGO_ACTIVE || "");
      var options = [];
      for (var j = 0;j < list.length; j++) {
        var nm = list[j];
        var isSidecar = nm === "lz4kds" || nm === "lz4kd";
        var badgeTxt = nm === active ? "当前" : builtinOk && nm === "lz4kds" ? "内置侧载 · 推荐" : builtinOk && nm === "lz4kd" ? "内置侧载" : "";
        options.push({
          value: nm,
          label: nm,
          desc: ZRAM_ALGO_DESC[nm] || (isSidecar ? "内置内核侧载算法（需重启生效）" : "本机内核支持算法"),
          badge: badgeTxt
        });
      }
      if (!isPkr110 && !builtinOk) {
        var sidecarCandidates = ["lz4kds", "lz4kd"];
        for (var si = 0;si < sidecarCandidates.length; si++) {
          var sn = sidecarCandidates[si];
          if (!seen[sn]) {
            options.push({
              value: sn,
              label: sn,
              desc: "仅一加 Ace 5 Pro 支持内置驱动侧载",
              badge: "不可用",
              disabled: true
            });
          }
        }
      }
      if (!seen[cur] && cur !== "lz4kds" && cur !== "lz4kd") {
        options.push({
          value: cur,
          label: cur,
          desc: "配置值 · 本机不支持时自动回退",
          badge: cur === active ? "当前" : ""
        });
      }
      if (!options.length) {
        options.push({ value: cur, label: cur, desc: ZRAM_ALGO_DESC[cur] || "" });
      }
      openOptionSheet({
        title: "ZRAM 压缩算法",
        subtitle: builtinOk ? "选 lz4kds/lz4kd 自动启用内置侧载（需重启）；选原厂算法即时切换并自动清理侧载" : !isPkr110 ? "当前机型不支持内置 LZ4KDS 侧载，保留全部原厂内核支持算法正常切换" : "来自本机内核支持列表；切换后会立即尝试重建 zram0",
        options,
        current: cur,
        triggerId: "zramAlgoTrigger",
        onSelect: function(v) {
          applyZramAlgo(v);
        }
      });
    });
    function setDisplayOcPair(key, val) {
      if (!state.status)
        return;
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var prev = String(state.status["CFG_" + key] || "");
        state.status["CFG_" + key] = String(val);
        renderDisplayOc(state.status);
        var ok = await applyConfPairs([key + "=" + val], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true
        });
        if (!ok && state.status) {
          state.status["CFG_" + key] = prev;
          renderDisplayOc(state.status);
        }
      });
    }
    onEl("displayOcSwitch", "click", function() {
      if (!state.status)
        return;
      var next = state.status.CFG_DISPLAY_OC_RESTORE_ENABLE === "1" ? "0" : "1";
      setDisplayOcPair("DISPLAY_OC_RESTORE_ENABLE", next);
    });
    onEl("displayOcTargetTrigger", "click", function() {
      if (!state.status)
        return;
      var cur = num(state.status.CFG_DISPLAY_OC_TARGET_HZ, 0);
      var supported = parseHzCsv(state.status.DISPLAY_SUPPORTED_HZ);
      var maxHz = num(state.status.DISPLAY_MAX_HZ, 0);
      var options = [{
        value: "0",
        label: "自动最高档",
        desc: maxHz > 120 ? "使用当前检测到的最高档 " + maxHz + "Hz" : "当前未检测到 >120Hz 档位"
      }];
      var seen = { "0": 1 };
      for (var i = 0;i < supported.length; i++) {
        if (supported[i] <= 0 || seen[String(supported[i])])
          continue;
        seen[String(supported[i])] = 1;
        options.push({ value: String(supported[i]), label: supported[i] + " Hz" });
      }
      if (!seen[String(cur)]) {
        options.push({
          value: String(cur),
          label: cur + " Hz",
          desc: supported.length > 0 ? "当前配置值（本机未检测到该档位）" : "当前配置值",
          disabled: supported.length > 0
        });
      }
      openOptionSheet({
        title: "目标刷新率",
        subtitle: "0 = 自动最高档；可选本机已探测到的档位",
        options,
        current: cur,
        triggerId: "displayOcTargetTrigger",
        onSelect: function(v) {
          setDisplayOcPair("DISPLAY_OC_TARGET_HZ", v);
        }
      });
    });
    onEl("displayOcStepTrigger", "click", function() {
      if (!state.status)
        return;
      var cur = num(state.status.CFG_DISPLAY_OC_STEP_HZ, 130);
      var supported = parseHzCsv(state.status.DISPLAY_SUPPORTED_HZ);
      var hasTable = supported.length > 0;
      var cand = {};
      cand[120] = 1;
      cand[130] = 1;
      for (var i = 0;i < supported.length; i++) {
        if (supported[i] > 120)
          cand[supported[i]] = 1;
      }
      if (cur > 0)
        cand[cur] = 1;
      var keys = Object.keys(cand).map(Number).sort(function(a, b) {
        return a - b;
      });
      var options = [{ value: "0", label: "单发目标档（不跳板）" }];
      for (var j = 0;j < keys.length; j++) {
        var hz = keys[j];
        var isSupported = supported.indexOf(hz) >= 0;
        var opt = {
          value: String(hz),
          label: hz + " Hz" + (hz === 130 ? " (推荐)" : ""),
          desc: hz === 130 ? "推荐跳板档" : ""
        };
        if (hasTable && !isSupported) {
          opt.disabled = true;
          opt.desc = "本机当前未检测到该档位";
        }
        options.push(opt);
      }
      openOptionSheet({
        title: "跳板档位",
        subtitle: "先跳到中间档再切目标档；0 = 单发目标档",
        options,
        current: cur,
        triggerId: "displayOcStepTrigger",
        onSelect: function(v) {
          setDisplayOcPair("DISPLAY_OC_STEP_HZ", v);
        }
      });
    });
    onEl("displayOcTriggerTrigger", "click", function() {
      if (!state.status)
        return;
      var cur = state.status.CFG_DISPLAY_OC_TRIGGER === "wake" ? "wake" : "unlock";
      openOptionSheet({
        title: "触发时机",
        subtitle: "轻量边缘触发，不轮询",
        options: [
          { value: "unlock", label: "解锁后（推荐）", desc: "keyguard true→false 边沿触发" },
          { value: "wake", label: "亮屏即触发", desc: "screen_state=2 亮屏边沿触发" }
        ],
        current: cur,
        triggerId: "displayOcTriggerTrigger",
        onSelect: function(v) {
          setDisplayOcPair("DISPLAY_OC_TRIGGER", v);
        }
      });
    });
    onEl("displayOcKickBtn", "click", async function() {
      if (state.busy)
        return;
      setBusy(true);
      try {
        var res = await execAsync(sh("display_oc_kick"));
        var kv = parseKV(res.out);
        var code = String(kv.CODE || "");
        var msg = "";
        var cls = "";
        if (kv.RESULT === "ok" && code === "ok") {
          msg = "已发送刷新率重踢：目标 " + (kv.TARGET_HZ || "—") + "Hz（实际 " + (kv.ACTIVE_HZ || "—") + "Hz）";
          cls = "ok";
        } else if (code === "warn:verify_mismatch") {
          msg = "已发送重踢，但实测档位与目标不一致：" + (kv.DETAIL || "active=" + (kv.ACTIVE_HZ || "—") + " target=" + (kv.TARGET_HZ || "—"));
          cls = "warn";
        } else if (kv.RESULT === "skip" || code.indexOf("skip:") === 0) {
          msg = "已跳过：" + (DISPLAY_OC_SKIP_TEXT[code] || code || "未知原因");
        } else {
          msg = "重踢失败：" + (code || kv.ERR || res.err || "unknown") + (kv.DETAIL ? "（" + kv.DETAIL + "）" : "");
          cls = "danger";
        }
        toast(msg);
        if ($("displayOcKickResult")) {
          $("displayOcKickResult").textContent = msg;
          $("displayOcKickResult").className = "touch-tip" + (cls ? " " + cls : "");
        }
      } finally {
        setBusy(false);
        await loadStatus(true);
      }
    });
    onEl("displayOcProbeBtn", "click", async function() {
      if (state.busy)
        return;
      setBusy(true);
      try {
        var res = await execAsync(sh("display_oc_probe"));
        var kv = parseKV(res.out);
        if (kv.RESULT === "ok")
          toast("档位已刷新");
        else
          toast(DISPLAY_OC_SKIP_TEXT[kv.CODE] || "当前环境不支持档位探测");
      } finally {
        setBusy(false);
        await loadStatus(true);
      }
    });
    function enqueueHookToggle(switchId, cfgKey, confKey, extraPairs) {
      return enqueueMutation(async function() {
        if (!state.status || state.status.HOOK_LOADED !== "1")
          return;
        var prevVal = state.status[cfgKey] === "1" ? "1" : "0";
        var nextVal = prevVal === "1" ? "0" : "1";
        var pairs = [confKey + "=" + nextVal];
        if (extraPairs && extraPairs.length)
          pairs = pairs.concat(extraPairs);
        setSwitch(switchId, nextVal === "1");
        state.status[cfgKey] = nextVal;
        await applyConfPairs(pairs, {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          onRollback: function() {
            if (state.status)
              state.status[cfgKey] = prevVal;
            setSwitch(switchId, prevVal === "1");
          }
        });
      });
    }
    onEl("ladderSwitch", "click", function() {
      if (!state.status || state.status.HOOK_LOADED !== "1")
        return;
      var curOn = state.status.CFG_LADDER_HOOK_ENABLE === "1";
      var curPpsSp = num(state.status.CFG_PPS_SETPOINT, 4550);
      if (curOn && curPpsSp > 4490) {
        openModal("关闭阶梯末档改写", "当前 PPS 恒压目标为 " + curPpsSp + "mV（>4490mV）。关闭阶梯钩子将同步将其降至 4480mV 以避开三方 PPS 4500mV 掉压门限，是否继续？", function() {
          enqueueMutation(async function() {
            if (!state.status || state.status.HOOK_LOADED !== "1")
              return;
            var prevVal = state.status.CFG_LADDER_HOOK_ENABLE === "1" ? "1" : "0";
            if (prevVal === "0")
              return;
            setSwitch("ladderSwitch", false);
            state.status.CFG_LADDER_HOOK_ENABLE = "0";
            var ok = await applyConfPairs(["LADDER_HOOK_ENABLE=0", "PPS_SETPOINT=4480"], {
              quiet: true,
              revertOnFail: true,
              keepDirty: true,
              onRollback: function() {
                if (state.status)
                  state.status.CFG_LADDER_HOOK_ENABLE = prevVal;
                setSwitch("ladderSwitch", prevVal === "1");
              }
            });
            if (ok) {
              if (state.formBaseline)
                state.formBaseline.PPS_SETPOINT = 4480;
              if (state.status)
                state.status.CFG_PPS_SETPOINT = "4480";
              if ($("inPpsSetpoint"))
                $("inPpsSetpoint").value = "4480";
              setDirty(isFormDirty());
            }
          });
        });
        return;
      }
      enqueueHookToggle("ladderSwitch", "CFG_LADDER_HOOK_ENABLE", "LADDER_HOOK_ENABLE");
    });
    onEl("fullHookSwitch", "click", function() {
      enqueueHookToggle("fullHookSwitch", "CFG_FULL_HOOK_ENABLE", "FULL_HOOK_ENABLE");
    });
    onEl("ladderResetBtn", "click", function() {
      if (state.busy)
        return;
      enqueueMutation(async function() {
        setBusy(true);
        runtime.mutationGen++;
        try {
          var res = await execAsync(sh("set_hook reset 1"));
          var kv = parseKV(res.out);
          if (!isCmdOk(res, kv)) {
            toast(formatCmdError(res, kv, "重置阶梯钩子失败"));
            await loadStatus(true);
            return;
          }
          toast("已清除停写标记，拔插充电器后生效");
          await loadStatus(true);
        } finally {
          setBusy(false);
        }
      });
    });
    onEl("restartSvcBtn", "click", function() {
      if (state.busy)
        return;
      openModal("重启控制服务", "将停止当前控制器并清理全部强控节点与内核钩子后重新拉起 service.sh（已启动系统将立即重连监听）。是否继续？", function() {
        enqueueMutation(async function() {
          setBusy(true);
          runtime.mutationGen++;
          try {
            var res = await execAsync(sh("restart_service"));
            var kv = parseKV(res.out);
            if (!isCmdOk(res, kv)) {
              toast(formatCmdError(res, kv, "重启控制服务失败"));
              return;
            }
            toast("服务已重启，正在重新接入监听");
            setTimeout(function() {
              loadStatus(true);
            }, 1500);
          } finally {
            setBusy(false);
          }
        });
      }, { confirmText: "重启控制服务", cancelText: "取消" });
    });
    onEl("stopClearBtn", "click", function() {
      if (state.busy)
        return;
      openModal("停用控充并释放节点", "将停止所有后台服务、清零全部强控 votable 节点与内核钩子并恢复 mmi=1，立即退回原厂充电策略（不卸载模块）。", function() {
        enqueueMutation(async function() {
          setBusy(true);
          runtime.mutationGen++;
          try {
            var res = await execAsync(sh("stop_and_clear"));
            var kv = parseKV(res.out);
            if (!isCmdOk(res, kv)) {
              toast(formatCmdError(res, kv, "停用控充失败"));
              await loadStatus(true);
              return;
            }
            toast("已停用控充并释放全部强控节点");
            await loadStatus(true);
          } finally {
            setBusy(false);
          }
        });
      }, { confirmText: "停用并释放节点", cancelText: "取消", confirmDanger: true });
    });
    onEl("clearNodesBtn", "click", function() {
      if (state.busy)
        return;
      if (state.status && num(state.status.ZW_PID, 0) > 0) {
        toast("充电中请先停止接管");
        return;
      }
      openModal("仅清强控节点 / MMI", "会清空 FV_MAX/CHG_DISABLE 等强制写入节点并释放控制（仅在非充电接管期可用），确定继续？", function() {
        enqueueMutation(async function() {
          setBusy(true);
          runtime.mutationGen++;
          try {
            var res = await execAsync(sh("clear_forces"));
            var kv = parseKV(res.out);
            toast(isCmdOk(res, kv) ? "已清空强控节点" : formatCmdError(res, kv, "清理失败"));
          } finally {
            setBusy(false);
            await loadStatus(true);
          }
        });
      }, { confirmText: "清空强控节点", cancelText: "取消" });
    });
    onEl("resetConfBtn", "click", function() {
      if (state.busy)
        return;
      openModal("恢复默认配置", "将把配置重置为默认性能档：UFCS 4560mV / PPS 4550mV / 55W PPS（5A 开关与免 DTBO 内核补丁默认开启）/ 亮屏快充 8A / 温控目标 50.0°C / 解容 2800mV / 触控 360Hz / 媒体音量 30 阶 / ZRAM 关闭；无可用 cvchg.ko（ko_abi=10）内核钩子时自动降级为 PPS 4480mV、PPS 封顶 3A、温控 43.0°C；触控 XML 与音量档位变更需重启生效。不会删除已设置的自定义壁纸，确认重置？", function() {
        enqueueMutation(async function() {
          setBusy(true);
          runtime.mutationGen++;
          try {
            var res = await execAsync(sh("reset_conf"));
            var kv = parseKV(res.out);
            if (!isCmdOk(res, kv)) {
              toast(formatCmdError(res, kv, "恢复默认配置失败"));
              await loadStatus(true);
              return;
            }
            setDirty(false);
            if (kv.VOLUME_REBOOT_REQUIRED === "1") {
              toast("已恢复默认配置；媒体音量 30 阶将在重启后生效");
            } else if (kv.DEFERRED_HIGH_TEMP === "1") {
              toast("已恢复默认配置；当前处于高温退回原厂状态，降温恢复后自动生效");
            } else if (kv.REPLUG_REQUIRED === "1") {
              toast("已恢复默认配置，请物理重新拔插充电器使其生效");
            } else {
              toast("已恢复默认配置");
            }
            await loadStatus(true);
          } finally {
            setBusy(false);
          }
        });
      }, { confirmText: "恢复默认配置", cancelText: "取消", confirmDanger: true });
    });
    onEl("inWarnZone", "input", function() {
      var w = Number(String(this.value || "").trim());
      if (isFinite(w) && w >= 4200 && w <= 4580) {
        syncFsRecoverMax(Math.round(w));
      }
    });
    onEl("discardBtn", "click", function() {
      restoreAllFieldsFromBaseline();
      setDirty(false);
      loadStatus(true);
      toast("已撤销未保存修改（开关类改动已即时生效，不受撤销影响）");
    });
    onEl("saveConfBtn", "click", function() {
      if (!state.status || state.busy)
        return;
      var base = state.formBaseline || {};
      var vals = {};
      var pairs = [];
      for (var sIdx = 0;sIdx < FORM_FIELDS.length; sIdx++) {
        var f = FORM_FIELDS[sIdx];
        var key = f[0], inputId = f[1], label = f[2], scale = f[3], defVal = f[4], isHv = f[5];
        if (isHv && !state.hvUnlocked) {
          vals[key] = base[key] !== undefined ? base[key] : defVal;
          continue;
        }
        var val = readNumInput(inputId, label, scale, key);
        if (val === null)
          return;
        vals[key] = val;
        if (base[key] === undefined || val !== base[key]) {
          pairs.push(key + "=" + val);
        }
      }
      if (vals.ENGAGE_RESUME_TEMP >= vals.ENGAGE_MAX_TEMP) {
        toast("恢复阈值 RESUME_TEMP 必须小于退回阈值 MAX_TEMP");
        return;
      }
      if (vals.WARN_ZONE >= vals.STOP_ZONE) {
        toast("慢升区 WARN_ZONE (" + vals.WARN_ZONE + "mV) 必须小于停升区 STOP_ZONE (" + vals.STOP_ZONE + "mV)");
        return;
      }
      if (vals.STOP_ZONE >= vals.SETPOINT) {
        toast("停升区 STOP_ZONE (" + vals.STOP_ZONE + "mV) 必须小于目标 SETPOINT (" + vals.SETPOINT + "mV)");
        return;
      }
      if (vals.SETPOINT >= vals.HARD_RED) {
        toast("目标 SETPOINT (" + vals.SETPOINT + "mV) 必须小于硬红线 HARD_RED (" + vals.HARD_RED + "mV)");
        return;
      }
      if (vals.HARD_RED >= vals.FAILSAFE) {
        toast("硬红线 HARD_RED (" + vals.HARD_RED + "mV) 必须小于锁存线 FAILSAFE (" + vals.FAILSAFE + "mV)");
        return;
      }
      if (vals.VOLT_MAX < vals.SETPOINT) {
        toast("急降阈值 VOLT_MAX (" + vals.VOLT_MAX + "mV) 不能小于目标 SETPOINT (" + vals.SETPOINT + "mV)");
        return;
      }
      if (vals.FV_TARGET < vals.SETPOINT) {
        toast("FV 节点上限 FV_TARGET (" + vals.FV_TARGET + "mV) 不能小于目标 SETPOINT (" + vals.SETPOINT + "mV)");
        return;
      }
      if (vals.FAILSAFE_RECOVER_MV > vals.WARN_ZONE) {
        toast("解锁电压 FAILSAFE_RECOVER_MV (" + vals.FAILSAFE_RECOVER_MV + "mV) 不能大于慢升区 WARN_ZONE (" + vals.WARN_ZONE + "mV)");
        return;
      }
      if (vals.NIGHT_CAP_MAX !== undefined && vals.NIGHT_CAP_MAX !== 0 && (vals.NIGHT_CAP_MAX < 1000 || vals.NIGHT_CAP_MAX > 9100)) {
        toast("夜间电流封顶 NIGHT_CAP_MAX 仅允许 0（不限）或 1000–9100 mA");
        return;
      }
      if (state.status.CFG_LADDER_HOOK_ENABLE === "0" && vals.PPS_SETPOINT > 4490) {
        toast("阶梯钩子关闭时 PPS 恒压目标 (" + vals.PPS_SETPOINT + "mV) 不能大于 4490mV");
        return;
      }
      if (pairs.length === 0) {
        setDirty(false);
        toast("没有需要保存的改动");
        return;
      }
      requestConfSave(pairs, function() {
        enqueueMutation(function() {
          return applyConfPairs(pairs);
        });
      });
    });
    onEl("presetSheetTrigger", "click", function() {
      if (state.busy)
        return;
      openPresetSheet();
    });
    onEl("presetSheet", "click", function(e) {
      if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close"))
        closePresetSheet();
    });
    onEl("presetGrid", "click", function(e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-preset]") : null;
      if (!btn || !this.contains(btn))
        return;
      requestApplyPreset(btn.getAttribute("data-preset"));
    });
    onEl("chargingPresetGrid", "click", function(e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-preset]") : null;
      if (!btn || !this.contains(btn))
        return;
      requestApplyPreset(btn.getAttribute("data-preset"));
    });
    onEl("shareSheetTrigger", "click", function() {
      if (state.busy)
        return;
      openShareSheet("export");
    });
    onEl("shareExportBtn", "click", function() {
      if (state.busy)
        return;
      openShareSheet("export");
    });
    onEl("shareImportBtn", "click", function() {
      if (state.busy)
        return;
      openShareSheet("import");
    });
    onEl("shareCopyBtn", "click", function() {
      copyShareCode();
    });
    onEl("shareReadClipboardBtn", "click", readShareFromClipboard);
    onEl("shareParseBtn", "click", parseShareInput);
    onEl("shareConfirmBtn", "click", confirmShareImport);
    onEl("shareCodeInput", "input", invalidateShareParse);
    onEl("shareSheet", "click", function(e) {
      if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close"))
        closeShareSheet();
    });
    onEl("unlockHvSwitch", "click", function() {
      if (state.hvUnlocked) {
        state.hvUnlocked = false;
        setSwitch("unlockHvSwitch", false);
        var hvInputs = $("hvFields").querySelectorAll("input");
        for (var i = 0;i < hvInputs.length; i++)
          hvInputs[i].disabled = true;
        restoreHvFieldsFromBaseline();
        var stillDirty = isFormDirty();
        setDirty(stillDirty);
        renderSubpageSummaries(state.status);
        toast(stillDirty ? "已锁定高压参数并放弃高压改动（其他未保存改动已保留）" : "已锁定高压参数，未保存的高压改动已放弃");
        return;
      }
      openModal("解锁高压保护参数", "修改恒压目标、硬红线电压与过压锁存线直接影响电芯过压保护边界，建议保持默认基线。确认解锁编辑？", function() {
        state.hvUnlocked = true;
        setSwitch("unlockHvSwitch", true);
        var hvInputs = $("hvFields").querySelectorAll("input");
        for (var i = 0;i < hvInputs.length; i++)
          hvInputs[i].disabled = false;
        renderSubpageSummaries(state.status);
      });
    });
    onEl("csvSelect", "change", function() {
      loadCsvData(this.value);
    });
    onEl("csvSelectTrigger", "click", openCsvSheet);
    onEl("csvSelectTrigger", "keydown", function(e) {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        openCsvSheet();
      }
    });
    onEl("csvSheet", "click", function(e) {
      if (e.target.hasAttribute("data-close"))
        closeCsvSheet();
    });
    onEl("healthMoreBtn", "click", function() {
      openBatteryDetail($("healthMoreBtn"));
    });
    onEl("healthSheet", "click", function(e) {
      if (e.target.hasAttribute("data-close"))
        closeHealthSheet();
    });
    onEl("voterSheet", "click", function(e) {
      if (e.target && e.target.hasAttribute && e.target.hasAttribute("data-close"))
        closeVoterSheet();
    });
    onEl("voterRefreshBtn", "click", refreshVoterSheet);
    onEl("voterCopyBtn", "click", copyVoterSnapshot);
    function triggerLimitVoters() {
      var cand = resolveLimitNodeCandidate(state.status);
      if (!cand.ambiguous && cand.node) {
        openVoterSheet(cand.node);
        return;
      }
      openOptionSheet({
        title: "选择要查看的控制节点",
        subtitle: "当前协议无法唯一映射单一限流节点，请手动选择",
        current: "",
        triggerId: "chargeLimitVotersBtn",
        options: cand.candidates.map(function(n) {
          return { value: n, label: n, desc: "查看该节点实时内核选票" };
        }),
        onSelect: function(chosen) {
          openVoterSheet(chosen);
        }
      });
    }
    onEl("chargeLimitVotersBtn", "click", function(e) {
      if (e && typeof e.stopPropagation === "function")
        e.stopPropagation();
      triggerLimitVoters();
    });
    onEl("chargeLimitVotersBtn", "keydown", function(e) {
      if (e && (e.key === "Enter" || e.key === " ")) {
        e.preventDefault();
        e.stopPropagation();
        triggerLimitVoters();
      }
    });
    onEl("csvChartTrigger", "click", openCsvModal);
    onEl("csvChartTrigger", "keydown", function(e) {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        openCsvModal();
      }
    });
    onEl("csvModalClose", "click", closeCsvModal);
    onEl("csvNoteSaveBtn", "click", saveCsvNote);
    onEl("csvModalDelete", "click", function() {
      var fn = state.csvDetail ? state.csvDetail.file : $("csvSelect").value;
      requestDeleteCsv(fn);
    });
    onEl("deleteCsvBtn", "click", function() {
      var sel = $("csvSelect");
      var bn = sel ? sel.value : "";
      if (!bn) {
        toast("暂无可删除的 CSV 记录");
        return;
      }
      requestDeleteCsv(bn);
    });
    onEl("csvModalBackdrop", "click", function(e) {
      if (e.target === $("csvModalBackdrop"))
        closeCsvModal();
    });
    var seriesBtns = $("csvSeriesBar").querySelectorAll(".series-chip");
    for (var sbi = 0;sbi < seriesBtns.length; sbi++) {
      seriesBtns[sbi].addEventListener("click", function() {
        var sk = this.getAttribute("data-series");
        if (!sk)
          return;
        if (state.csvSeries[sk]) {
          var cnt = 0;
          for (var x = 0;x < CSV_SERIES_META.length; x++) {
            if (state.csvSeries[CSV_SERIES_META[x].key])
              cnt++;
          }
          if (cnt <= 1) {
            toast("至少保留 1 条曲线");
            return;
          }
        }
        state.csvSeries[sk] = !state.csvSeries[sk];
        syncSeriesChipsUi();
        try {
          renderCsvDetailChart();
        } catch (e2) {
          runtime.csvDetailPlot = null;
        }
        updateCsvScrubVisual();
      });
    }
    var dSvg = $("csvDetailSvg");
    function flushScrub() {
      runtime.scrubPending = false;
      scrubCsvAtClientX(runtime.scrubX);
    }
    dSvg.addEventListener("pointerdown", function(e) {
      runtime.csvScrubbing = true;
      if (runtime.csvDetailPlot)
        runtime.csvDetailPlot.rect = dSvgRect(dSvg);
      try {
        dSvg.setPointerCapture(e.pointerId);
      } catch (_err) {}
      runtime.scrubX = e.clientX;
      runtime.scrubPending = false;
      scrubCsvAtClientX(runtime.scrubX);
    });
    dSvg.addEventListener("pointermove", function(e) {
      if (!runtime.csvScrubbing)
        return;
      runtime.scrubX = e.clientX;
      if (runtime.scrubPending)
        return;
      runtime.scrubPending = true;
      requestAnimationFrame(flushScrub);
    });
    dSvg.addEventListener("pointerup", function() {
      runtime.csvScrubbing = false;
      if (runtime.scrubPending)
        flushScrub();
    });
    dSvg.addEventListener("pointercancel", function() {
      runtime.csvScrubbing = false;
      runtime.scrubPending = false;
    });
    onEl("csvDetailReadout", "click", function() {
      if (state.csvScrubIdx !== null) {
        state.csvScrubIdx = null;
        updateCsvScrubVisual();
      }
    });
    document.addEventListener("keydown", function(e) {
      if (e.key === "Escape") {
        if ($("modalBackdrop") && !$("modalBackdrop").hidden) {
          closeModal();
          return;
        }
        if ($("cropModal") && !$("cropModal").hidden) {
          closeCropModal();
          return;
        }
        if (isOptionSheetOpen()) {
          closeOptionSheet();
          return;
        }
        if ($("searchSheet") && !$("searchSheet").hidden) {
          closeSearchSheet();
          return;
        }
        if ($("pendingSheet") && !$("pendingSheet").hidden) {
          closePendingSheet();
          return;
        }
        if ($("homeEditSheet") && !$("homeEditSheet").hidden) {
          closeHomeEditSheet();
          return;
        }
        if ($("ruleEditSheet") && !$("ruleEditSheet").hidden) {
          closeRuleEdit();
          return;
        }
        if ($("appPickerSheet") && !$("appPickerSheet").hidden) {
          closeAppPicker();
          return;
        }
        if ($("presetSheet") && !$("presetSheet").hidden) {
          closePresetSheet();
          return;
        }
        if ($("shareSheet") && !$("shareSheet").hidden) {
          closeShareSheet();
          return;
        }
        if ($("voterSheet") && !$("voterSheet").hidden) {
          closeVoterSheet();
          return;
        }
        if ($("healthSheet") && !$("healthSheet").hidden) {
          closeHealthSheet();
          return;
        }
        if ($("csvSheet") && !$("csvSheet").hidden) {
          closeCsvSheet();
          return;
        }
        if ($("csvModalBackdrop") && !$("csvModalBackdrop").hidden) {
          closeCsvModal();
          return;
        }
        if (isSubpageOpen())
          requestSubpageBack();
      }
    });
    onEl("exportCsvBtn", "click", async function() {
      if (state.busy)
        return;
      var sel = $("csvSelect");
      var bn = sel ? sel.value : "";
      if (!bn) {
        toast("暂无可导出的 CSV");
        return;
      }
      if (!isValidCsvName(bn)) {
        toast("无效的记录文件名");
        return;
      }
      setBusy(true);
      try {
        var res = await execAsync(shArgs(["export", "csv", bn]));
        var kv = parseKV(res.out);
        toast(isCmdOk(res, kv) ? "已导出: " + kv.PATH : formatCmdError(res, kv, "导出失败"));
      } finally {
        setBusy(false);
      }
    });
    onEl("reloadNodesBtn", "click", async function() {
      if (await loadNodes())
        toast("节点已刷新");
    });
    onEl("reloadLogBtn", "click", async function() {
      if (await loadLogs())
        toast("日志已刷新");
    });
    onEl("exportLogBtn", "click", async function() {
      if (state.busy)
        return;
      setBusy(true);
      try {
        var res2 = await execAsync(sh("export log"));
        var kv2 = parseKV(res2.out);
        toast(isCmdOk(res2, kv2) ? "已导出: " + kv2.PATH : formatCmdError(res2, kv2, "导出失败"));
      } finally {
        setBusy(false);
      }
    });
    onEl("exportSnapshotBtn", "click", async function() {
      if (state.busy)
        return;
      setBusy(true);
      try {
        var res3 = await execAsync(sh("snapshot"));
        var kv3 = parseKV(res3.out);
        toast(isCmdOk(res3, kv3) ? "已导出诊断快照: " + kv3.PATH : formatCmdError(res3, kv3, "导出快照失败"));
      } finally {
        setBusy(false);
      }
    });
    onEl("exportDiagBundleBtn", "click", function() {
      exportDiagBundle();
    });
    onEl("shareDiagBundleBtn", "click", function() {
      shareLastDiagBundle();
    });
    onEl("conflictScanBtn", "click", function() {
      runConflictScan(true);
    });
    var fBtns = $("logFilters").querySelectorAll(".chip-btn");
    for (var fi = 0;fi < fBtns.length; fi++) {
      fBtns[fi].addEventListener("click", function() {
        for (var x = 0;x < fBtns.length; x++)
          fBtns[x].classList.remove("active");
        this.classList.add("active");
        state.logFilter = this.getAttribute("data-filter");
        renderLogs();
      });
    }
    onEl("modalCancel", "click", closeModal);
    onEl("modalBackdrop", "click", function(e) {
      if (e.target === $("modalBackdrop"))
        closeModal();
    });
    onEl("modalConfirm", "click", function() {
      if (runtime.modalBusy)
        return;
      runtime.modalBusy = true;
      var cb = runtime.modalCallback;
      closeModal({ immediate: true });
      if (cb) {
        try {
          cb();
        } catch (e) {
          console.error(e);
        }
      }
      setTimeout(function() {
        runtime.modalBusy = false;
      }, 200);
    });
    onEl("logWrapBtn", "click", function() {
      var pre = $("logPre");
      if (!pre)
        return;
      var wrapped = pre.classList.toggle("is-wrapped");
      this.classList.toggle("active", wrapped);
      this.textContent = wrapped ? "取消换行" : "自动换行";
    });
    onEl("copyLogBtn", "click", function() {
      var txt = state.rawLogs || ($("logPre") ? $("logPre").textContent : "");
      if (!txt || txt === "加载中…") {
        toast("暂无可复制的日志");
        return;
      }
      copyAboutText(txt, "运行日志");
    });
    onEl("aboutVersion", "click", function() {
      var v = String(this.textContent || "").trim();
      if (v && v !== "—")
        copyAboutText(v, "版本号");
    });
    onEl("chargeLimitBar", "click", function(e) {
      var pKey = this.getAttribute("data-primary-key") || "";
      var code = pKey || String(state.status && state.status.LIMIT_CODE || "");
      if (!code || code === "unplugged")
        return;
      if (e && typeof e.stopPropagation === "function")
        e.stopPropagation();
      if (code === "bright_fcc" || code === "screen_on") {
        jumpToCard("charging", "charging:thermal", "brightCapCard");
      } else if (/pd_boost/i.test(code)) {
        jumpToCard("charging", "charging:proto", "pdBoostCard");
      } else if (code === "dtbo_3a" || code === "proto") {
        jumpToCard("charging", "charging:proto", "protoCard");
      } else if (/thermal|temp|tfg|cool/i.test(code)) {
        jumpToCard("charging", "charging:thermal", "thermalTargetCard");
      } else if (code === "app_bypass" || code === "app_charge" || code === "app") {
        jumpToCard("charging", "charging:app", "appChargeCard");
      } else if (/limit|bypass|plc|suspend|temp_full/i.test(code)) {
        jumpToCard("charging", "charging:limit", "chargeLimitCard");
      } else if (/night/i.test(code)) {
        jumpToCard("charging", "charging:night", "nightModeCard");
      } else if (/failsafe|volt|cv|drop|hard_red|emerg|ko_fallback/i.test(code)) {
        jumpToCard("diag", "diag:hooks", "diagHookCard");
      } else {
        jumpToCard("charging", "charging:proto", "protoCard");
      }
    });
    onEl("chargeLimitBar", "keydown", function(e) {
      if (e.key !== "Enter" && e.key !== " ")
        return;
      var pKey = this.getAttribute("data-primary-key") || "";
      var code = pKey || state.status && state.status.LIMIT_CODE;
      if (code && code !== "unplugged") {
        e.preventDefault();
        this.click();
      }
    });
    onEl("otaToolBtn", "click", openDtboToolbox);
    onEl("otaAckBtn", "click", ackOta);
    onEl("protoPresetTrigger", "click", function() {
      if (!state.status)
        return;
      var cur = String(state.status.PROTO_PRESET_ACTIVE || "auto");
      openOptionSheet({
        title: "本次协议互斥预设",
        subtitle: "仅本次生效 · 拔线 4s 自动还原 · 不写入配置",
        current: cur,
        triggerId: "protoPresetTrigger",
        options: [
          { value: "auto", label: "自动", desc: "按已启用协议正常协商" },
          { value: "ufcs", label: "仅 UFCS", desc: "本次仅允许 UFCS 握手" },
          { value: "pps", label: "仅 PPS", desc: "本次仅允许 PPS 握手" },
          { value: "svooc", label: "仅 SuperVOOC", desc: "本次仅允许 SuperVOOC 握手" }
        ],
        onSelect: function(v) {
          enqueueMutation(async function() {
            if (["auto", "ufcs", "pps", "svooc"].indexOf(v) < 0) {
              toast("无效的协议预设");
              return;
            }
            var res = await execAsync(shArgs(["proto_preset", "set", v]));
            var kv = parseKV(res.out);
            if (!isCmdOk(res, kv)) {
              toast(formatCmdError(res, kv, "设置协议预设失败"));
              return;
            }
            if (kv.DEFERRED_HIGH_TEMP === "1")
              toast("已记录；高温退回原厂期间暂不同步硬件节点");
            else if (kv.ONLINE === "1")
              toast("已生效，请重新插拔充电线触发新协议握手");
            else
              toast("已记录，插入充电线后生效；拔线 4s 自动还原");
            loadStatus(true);
          });
        }
      });
    });
    onEl("chargeLimitSwitch", "click", function() {
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var prev = state.status.CFG_CHARGE_LIMIT_ENABLE === "1" ? "1" : "0";
        var next = prev === "1" ? "0" : "1";
        setSwitch("chargeLimitSwitch", next === "1");
        state.status.CFG_CHARGE_LIMIT_ENABLE = next;
        await applyConfPairs(["CHARGE_LIMIT_ENABLE=" + next], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          onRollback: function() {
            if (state.status)
              state.status.CFG_CHARGE_LIMIT_ENABLE = prev;
            setSwitch("chargeLimitSwitch", prev === "1");
          }
        });
      });
    });
    onEl("chargeLimitModeTrigger", "click", function() {
      if (!state.status)
        return;
      var cur = state.status.CFG_CHARGE_LIMIT_MODE === "suspend" ? "suspend" : "plc_or_suspend";
      openOptionSheet({
        title: "停充模式",
        subtitle: "到达阈值后的处理方式",
        current: cur,
        triggerId: "chargeLimitModeTrigger",
        options: [
          { value: "plc_or_suspend", label: "优先 PLC 旁路", desc: "系统旁路供电可用时让渡，否则安全停充" },
          { value: "suspend", label: "直接安全停充", desc: "写入 mmi_charging_enable=0" }
        ],
        onSelect: function(v) {
          enqueueMutation(async function() {
            if (!state.status)
              return;
            var prev = state.status.CFG_CHARGE_LIMIT_MODE === "suspend" ? "suspend" : "plc_or_suspend";
            state.status.CFG_CHARGE_LIMIT_MODE = v;
            await applyConfPairs(["CHARGE_LIMIT_MODE=" + v], {
              quiet: true,
              revertOnFail: true,
              keepDirty: true,
              onRollback: function() {
                if (state.status)
                  state.status.CFG_CHARGE_LIMIT_MODE = prev;
              }
            });
          });
        }
      });
    });
    onEl("tempFullBtn", "click", function() {
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var cur = state.status.TEMP_FULL_ONCE_ACTIVE === "1";
        var res = await execAsync(sh("charge_limit_temp_full " + (cur ? "0" : "1")));
        var kv = parseKV(res.out);
        if (!isCmdOk(res, kv)) {
          toast(formatCmdError(res, kv, "切换临时充满失败"));
          return;
        }
        toast(cur ? "已取消本次临时充满" : "本次临时充满已开启，拔线自动还原");
        loadStatus(true);
      });
    });
    onEl("nightModeSwitch", "click", function() {
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var prev = state.status.CFG_NIGHT_MODE_ENABLE === "1" ? "1" : "0";
        var next = prev === "1" ? "0" : "1";
        setSwitch("nightModeSwitch", next === "1");
        state.status.CFG_NIGHT_MODE_ENABLE = next;
        await applyConfPairs(["NIGHT_MODE_ENABLE=" + next], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          onRollback: function() {
            if (state.status)
              state.status.CFG_NIGHT_MODE_ENABLE = prev;
            setSwitch("nightModeSwitch", prev === "1");
          }
        });
      });
    });
    function bindNightTime(inputId, confKey) {
      onEl(inputId, "keydown", function(ev) {
        if (ev && ev.key === "Enter") {
          ev.preventDefault();
          this.blur();
        }
      });
      onEl(inputId, "input", function() {
        setFieldError(this, "");
      });
      onEl(inputId, "change", function() {
        if (!state.status)
          return;
        var sEl = $("inNightStart");
        var eEl = $("inNightEnd");
        var s = normalizeHmInput(sEl ? sEl.value : "");
        var e = normalizeHmInput(eEl ? eEl.value : "");
        var vr = validateNightWindow(s, e);
        if (!vr.ok) {
          setFieldError(this, vr.error);
          toast(vr.error);
          this.value = confKey === "NIGHT_START_HM" ? state.status.CFG_NIGHT_START_HM || "23:00" : state.status.CFG_NIGHT_END_HM || "07:00";
          return;
        }
        setFieldError(sEl, "");
        setFieldError(eEl, "");
        var val = confKey === "NIGHT_START_HM" ? s : e;
        this.value = val;
        enqueueMutation(async function() {
          await applyConfPairs([confKey + "=" + val], {
            quiet: true,
            revertOnFail: true,
            keepDirty: true,
            onRollback: function() {
              loadStatus(true);
            }
          });
        });
      });
    }
    bindNightTime("inNightStart", "NIGHT_START_HM");
    bindNightTime("inNightEnd", "NIGHT_END_HM");
    onEl("appChargeSwitch", "click", function() {
      enqueueMutation(async function() {
        if (!state.status)
          return;
        var prev = state.status.CFG_APP_CHARGE_ENABLE === "1" ? "1" : "0";
        var next = prev === "1" ? "0" : "1";
        setSwitch("appChargeSwitch", next === "1");
        state.status.CFG_APP_CHARGE_ENABLE = next;
        await applyConfPairs(["APP_CHARGE_ENABLE=" + next], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          onRollback: function() {
            if (state.status)
              state.status.CFG_APP_CHARGE_ENABLE = prev;
            setSwitch("appChargeSwitch", prev === "1");
          }
        });
      });
    });
    onEl("appChargeRulePickBtn", "click", function() {
      openAppPicker("inAppChargeRulePkg");
    });
    onEl("appChargeProfileTrigger", "click", function() {
      var cur = state.appChargeProfile || "gentle";
      openOptionSheet({
        title: "前台应用充电档位",
        subtitle: "命中后仅在前台且亮屏时生效",
        current: cur,
        triggerId: "appChargeProfileTrigger",
        options: [
          { value: "default", label: "原样", desc: "不改动充电策略" },
          { value: "gentle", label: "温和控温", desc: "降低温控目标" },
          { value: "cap", label: "亮屏限流", desc: "限制充电电流上限" },
          { value: "bypass", label: "优先旁路", desc: "电量达标时优先旁路供电" }
        ],
        onSelect: function(v) {
          state.appChargeProfile = v;
          if ($("appChargeProfileValue"))
            $("appChargeProfileValue").textContent = appChargeProfileLabel(v);
        }
      });
    });
    onEl("appChargeRuleAddBtn", "click", function() {
      enqueueMutation(async function() {
        var inp = $("inAppChargeRulePkg");
        var pkg = inp ? String(inp.value || "").trim() : "";
        if (!/^[A-Za-z0-9_.]{1,128}$/.test(pkg)) {
          toast("请输入合法包名（字母/数字/_/.)");
          return;
        }
        var prof = state.appChargeProfile || "gentle";
        var res = await execAsync(shArgs(["app_charge_rules", "add", pkg, prof]));
        var kv = parseKV(res.out);
        if (!isCmdOk(res, kv)) {
          toast(formatCmdError(res, kv, "保存规则失败"));
          return;
        }
        toast("规则已保存：" + pkg + " · " + appChargeProfileLabel(prof));
        if (inp)
          inp.value = "";
        loadAppChargeRules().catch(function() {});
        loadStatus(true);
      });
    });
    onEl("appChargeRuleClearBtn", "click", function() {
      openModal("清空应用规则", "将删除全部前台应用充电规则，确定继续？", function() {
        enqueueMutation(async function() {
          var res = await execAsync(sh("app_charge_rules clear"));
          var kv = parseKV(res.out);
          if (!isCmdOk(res, kv)) {
            toast(formatCmdError(res, kv, "清空规则失败"));
            return;
          }
          toast("已清空应用规则");
          loadAppChargeRules().catch(function() {});
          loadStatus(true);
        });
      });
    });
    onEl("appChargeRulesList", "click", function(e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-del-pkg]") : null;
      if (!btn)
        return;
      var pkg = btn.getAttribute("data-del-pkg");
      if (!pkg)
        return;
      if (!/^[A-Za-z0-9_.]{1,128}$/.test(pkg)) {
        toast("包名格式无效");
        return;
      }
      enqueueMutation(async function() {
        var res = await execAsync(shArgs(["app_charge_rules", "del", pkg]));
        var kv = parseKV(res.out);
        if (!isCmdOk(res, kv)) {
          toast(formatCmdError(res, kv, "删除规则失败"));
          return;
        }
        toast("已删除规则：" + pkg);
        loadAppChargeRules().catch(function() {});
        loadStatus(true);
      });
    });
    onEl("zramDisableToolBtn", "click", function() {
      enqueueMutation(async function() {
        await applyConfPairs(["ZRAM_ENABLE=0"], {
          quiet: true,
          revertOnFail: true,
          keepDirty: true,
          successMsg: "已关闭本模块 ZRAM 接管"
        });
        loadStatus(true);
      });
    });
    onEl("advRefreshBtn", "click", function() {
      loadAdvInfo(true).catch(function() {});
    });
  }
  document.addEventListener("pointerdown", function once() {
    document.removeEventListener("pointerdown", once);
    tryFullscreen();
  }, { passive: true });
  function syncCapabilityTierCard() {
    try {
      renderCapabilityTierCard(state.statusFailed ? null : state.status);
    } catch (e) {}
  }
  hooks.loadStatus = loadStatus;
  hooks.loadDiag = loadDiag;
  hooks.refreshPending = refreshPendingBadge;
  hooks.applyHomeLayout = applyHomeLayout;
  hooks.renderBatteryDetail = renderBatteryDetail;
  hooks.syncSubpageFav = syncSubpageFavButton;
  hooks.recordRecentChange = recordRecentChange;
  hooks.openPresetSheet = openPresetSheet;
  hooks.openBatteryDetail = openBatteryDetail;
  hooks.requestSubpageBack = requestSubpageBack;
  window.addEventListener("mht:home-warn-change", function() {
    if (state.status)
      renderStatus(state.status, { cached: true });
    refreshPendingBadge(state.status || {});
  });
  hooks.discardDrafts = function() {
    restoreAllFieldsFromBaseline();
    setDirty(false);
    syncFormDraftHints();
    renderPresets(state.status || null);
    renderSubpageSummaries(state.status || null);
  };
  hooks.onSubpageOpen = function(key) {
    if (key === "overview:battery_detail") {
      renderBatteryDetail(state.statusFailed ? {} : state.status || {});
    } else if (key === "diag:adv") {
      loadAdvInfo(false).catch(function() {});
    } else if (key === "diag:hooks") {
      loadNodes().catch(function() {});
      refreshOwnership();
      refreshRuntimeStats();
    } else if (key === "diag:conflicts") {
      runConflictScan(false).catch(function() {});
    } else if (key === "diag:logs") {
      loadLogs().catch(function() {});
      refreshConfTxn();
    } else if (key === "settings:update") {
      runPreflightAudit();
      refreshCompatDiff();
      syncCapabilityTierCard();
    } else if (key === "features:app_workbench") {
      refreshAppWorkbench().catch(function() {});
    } else if (key === "settings:shell") {
      refreshShellApkProbe();
    }
  };
  hooks.refreshConfTxn = refreshConfTxn;
  hooks.jumpToCard = jumpToCard;
  window.__menghuaNavigateTarget = function(target) {
    try {
      if (target === "battery_detail") {
        if (isSubpageOpen())
          exitSubpageQuiet();
        if (state.tab !== "overview") {
          switchTab("overview");
          afterSlide(function() {
            openBatteryDetail($("socRing"));
          });
        } else {
          openBatteryDetail($("socRing"));
        }
      } else if (target === "diag_sessions") {
        jumpToCard("diag", null, "csvSessionsCard");
        if (!state.csvLoaded)
          triggerLoadDiag(true);
      }
    } catch (e) {}
  };
  setDiagActivate(function() {
    if (state.tab !== "diag")
      return;
    if (state.csvLoaded) {
      try {
        renderCsvChart(state.csvPoints || []);
      } catch (e) {}
      loadNodes();
      loadLogs();
    } else {
      triggerLoadDiag(true);
    }
  });
  initUiStyle();
  initTheme();
  initAccent();
  initSubcardStyle();
  initFontScale();
  initDensity();
  initInteractionGestures();
  initWallpaper();
  initTabs();
  initSubpages();
  initPersonalize();
  bindBatteryDetail();
  bindCsvCompare();
  bindCsvFilterBar();
  bindStorage();
  bindGovernance({ jumpToCard });
  bindAppWorkbench();
  bindBundlePreview();
  bindGlobalSearch();
  bindEvents();
  bindSwipe();
  bindEdgeBackSwipe();
  bindBackTop();
  bindBottomSafePadWatchers();
  bindAboutLinks();
  bindUpdate();
  bindCardJumps();
  bindLayerBack({
    healthSheet: closeHealthSheet,
    voterSheet: closeVoterSheet,
    searchSheet: closeSearchSheet,
    pendingSheet: closePendingSheet,
    homeEditSheet: closeHomeEditSheet,
    csvSheet: closeCsvSheet,
    csvModal: closeCsvModal,
    csvCompareSheet: closeCompareSheet,
    csvCompareModal: closeCompareModal,
    confDiffSheet: closeConfDiffSheet,
    appWorkbenchSheet: closeWorkbenchSheet,
    modal: closeModal,
    appPicker: closeAppPicker,
    ruleEdit: closeRuleEdit,
    shareSheet: closeShareSheet,
    presetSheet: closePresetSheet,
    optionSheet: closeOptionSheet,
    cropModal: closeCropModal,
    subpage: closeSubpageDom
  });
  bindWizard();
  bindShellIntegration();
  var prevShellSyncHook = window.__menghuaShellSync;
  window.__menghuaShellSync = function() {
    try {
      if (typeof prevShellSyncHook === "function")
        prevShellSyncHook();
    } catch (e) {}
    syncCapabilityTierCard();
  };
  syncUiPrefsFromModule().then(function(migrated) {
    if (migrated)
      applyHomeLayout(state.status || {});
  }).catch(function() {});
  loadStatus(true).catch(function() {});
  setTimeout(function() {
    refreshShellApkProbe();
  }, 600);
  maybeStartWizard();
  loadAppNames().then(function() {
    return refreshAppWorkbench();
  }).catch(function() {
    renderAppWorkbench();
  });
  setInterval(function() {
    if (!document.hidden)
      loadStatus(false);
  }, POLL_MS);
})();
