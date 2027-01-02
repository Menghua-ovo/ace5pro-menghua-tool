# Changelog / 更新日志

This file is parsed automatically by the release workflow to populate GitHub Release notes.
本文件由 release workflow 自动提取对应版本段落，写入 GitHub Release 说明。

Format rules / 格式要求：
- Every release starts with `## V<version>` and ends at the next `## V<version>` or EOF.
- Starting from releases after `V3.5.0`, place English first and Simplified Chinese second **under the same `## V<version>` heading** using `### English` and `### 简体中文` (with `####` subheadings; never add another `## ` heading inside a release section, or `awk` extraction will truncate it). Historical releases below remain unchanged.

---

## V3.5.3

`versionCode=30503` (Companion **Tempo** APK upgraded to **`V2.5.5` / `versionCode=20505`** · 伴侣「萤律」APK 同步升级 **`V2.5.5` / `20505`**)

### English

#### Added — Observability, Battery Health Poster & Session Workbench (`F02 / F03 / F05 / F08`)

- **Event-driven Power Causal Timeline (`F02`)**:
  - Recorded transition-only charging events (`boot`, `connect`, `change` on `(phase, limit_code, proto)` transitions, and `disconnect`) into a 64-entry atomic ring buffer (`logs/.reason_timeline`) with zero steady-state polling or idle disk writes;
  - Mounted a collapsible **Power Change Trail** card below the Home live power chart showing timestamps, event badges, plain-language throttling reasons, protocol, signed 2S-aligned pack power (`W`), temperature, and SOC.
- **Battery Health Credibility Grading & Native Shareable Health Poster (`F03` + Tempo APK `V2.5.5`)**:
  - Added **A / B / C** credibility grading with explicit basis and limitation pills on *Battery Details* (factoring DT `deep_spec,term_coeff` match tier, active termination-voltage source, `100%` cap status, chemical `Qmax`, and valid CSV sample count);
  - Built an off-screen 720px Canvas **Menghua Tempo · Battery Health Report** poster (displayed vs uncompensated SOH/FCC, dual-cell voltages & `FV_DEC`, `Qmax`, coulomb-integrated sessions, mini capacity trend, and read-only watermark) paired with `KsuBridge.shareImageBase64()` and explicit `.png` MIME support in **Tempo APK `V2.5.5` (`20505`)** for one-tap Android system sharing (with automatic download fallback in root-manager WebViews).
- **Charging Session Event Bookmarks, User Notes, Multi-Session SOC Overlay & Multi-Dimensional Instant Filtering (`F05 / F05+`)**:
  - Single-pass `csv_read` extraction automatically tags up to 12 key session bookmarks (thermal handoff/recovery, protocol changes, CV entry, and stop-charge/PLC bypass), alongside persistent 80-char per-session user notes (`logs/session_notes.conf`);
  - Added 2–3 session overlay comparison aligned strictly over the overlapping SOC window `[max(start_soc), min(end_soc)]` (power / temperature / voltage toggleable, rejecting zero-overlap pairs cleanly without misleading extrapolation);
  - Added `#m1` lightweight session metadata cache (`logs/.csv_meta.cache` + `CSVMETA=` with 2S-aligned peak wattage, zero re-decompression on cache hit) and instant filtering across `#csvSheet` & `#csvCompareSheet` by time window (`All / 7d / 30d`), auto-extracted active months (`YYYY-MM`), charging protocol (`UFCS / PPS / SVOOC / PD`), and note/date/filename keyword search with `📝` note chips.
- **Centralized One-Time Charging Session Policy Card (`F08`)**:
  - Exposed monotonic `CHARGE_SESSION_ID`, `TEMP_SESSION_ACTIVE`, and `TEMP_SESSION_ITEMS` (`temp_full`, non-auto `proto_*`, `charge_limit_hold`, `app_charge_bypass`), rendering an active banner on the Charging tab with one-tap `temp_session_clear` to restore normal session state without altering persistent rules.

#### Added — Configuration Governance, Unified App Workbench & Storage Budget (`F01 / F04 / F06 / F09 / F12 / N06`)

- **Pre-Save `old → new` Diff Preview & Conflict-Safe Single-Step Undo (`F01`)**:
  - Tapping **Save** on draft tuning changes opens a compact `#confDiffSheet` modal listing localized field names and `old → new` values (with a session-scoped skip toggle);
  - `cmd_set_conf` and `cmd_reset_conf` atomically record actual post-sync config deltas to `logs/.last_conf_txn` under a unified `DirLock`; `cmd_conf_undo` verifies every key against current disk values before rolling back and refuses blind overwrites (`CODE=undo_conflict` listing `CONFLICT_KEYS`) if any key was modified externally.
- **8-Subsystem Ownership & Takeover Matrix (`F04`)**:
  - Added read-only `ownership` backend aggregation and `#ownershipCard` at the top of *Diagnostics → Processes, Kernel Hooks & Nodes*, summarizing `requested / applied / observed / cleanup_pending / restore_unconfirmed / owner` across `charging`, `pps55w` (including 9th-column `restore_unconfirmed`), `zram`, `touch`, `jierong`, `low_batt`, `volume`, and `display_oc`, with one-tap jump to each feature page.
- **Pre-Upgrade Asset Preflight Checklist & Post-OTA 12-Dimension Compatibility Diff Report (`F06 / F10`)**:
  - Added read-only `preflight_audit` and collapsible `#preflightCard` under *Settings → Check for Updates*, verifying 7 user-asset domains (main config, app rules, CSV sessions & notes, custom wallpapers & UI prefs, `LZ4KDS` `preinit` integrity, `devicepolicy.orig.xml` backup, and conflict decisions) prior to flashing updates;
  - Added read-only `compat_diff` (`logs/.last_good_compat` & `.prev_good_compat` dual-stage boot/OTA baseline rotation) and `#compatDiffCard` comparing 12 underlying capability dimensions across ColorOS monthly OTAs (`rom_build`, `kernel_kmi`, `cvchg_ko`, `pps_55w`, `votables_core`, `mmi_plc`, `shell_tzs`, `dtbo_caps`, `batt_health_dt`, `zram_lz4kds`, `touch_chan`, `super_ps_xml`), sorting regressions first with actionable recovery guidance and linking directly from the Home OTA alert banner (`ota_ack` sync).
- **5-Subsystem Zero-Drain Runtime Counter Surface (`F07`)**:
  - Added `boot_id`-scoped `runtime_stats` (`service` epoll, `charging` controller, `touch` loop, `display_oc` daemon, and `low_batt` guard) and `#runtimeStatsCard` under *Diagnostics → Processes, Kernel Hooks & Nodes*, displaying live wakeups/polls, zero-fork/idempotent skips, and actual node writes with zero extra idle disk I/O.
- **Unified Per-App Rules Workbench — 21st Subpage (`F09`)**:
  - Added `features:app_workbench` merging per-app **Touch Sampling Rate** (`touch_rules.conf`) and **Foreground Charging Policy** (`app_charge_rules.conf`) by package name with real app icons and a combined `mx-sheet` editor, 100% backward-compatible with both existing rule files and zero new daemon overhead.
- **Diagnostic Bundle Manifest Preview, Scope Toggle & Dual-Redacted Repro Template (`F12`)**:
  - Added read-only `diag_bundle_preview` and extended `diag_bundle` with `--no-csv` and `--repro-b64` (`<= 2048 B` UTF-8 Base64); users can preview file counts, estimated size, and active redaction rules, toggle CSV attachment, and fill optional symptom / charger / DTBO notes that pass through both free-text package anonymization and `redact_text()` into `00_repro_note.txt`.
- **Local Storage Retention Budget & Auto-Pruning (`N06`)**:
  - Added `CSV_MAX_FILES` (default `60`, `10..=500`) and `LOG_BUDGET_MB` (default `20`, `5..=200`) plus `#storageCard` 4-tile usage breakdown and manual/post-session pruning, strictly scoped to Tempo-owned CSVs and `menghua-tempo-diag-*` archives so unrelated user files in `/sdcard/Download` are never counted or touched.
- **Nighttime Hold & Scheduled Full Charge Before Wake-Up (`F13` · `NIGHT_HOLD_SOC`)**:
  - Added `NIGHT_HOLD_SOC` (default `0` disabled, valid `70..=95` with `NIGHT_HOLD_SOC - CHARGE_LIMIT_HYST >= 60` validation) and quick preset chips (`Off / 75% / 80% / 85% / 90% / Custom`) under *Charging → Scheduled / Overnight Slow Charge*;
  - Pauses charging at e.g. `80%` during `[NIGHT_START_HM, NIGHT_END_HM)` and evaluates `obs.local_hhmm` live across `mmi_charging_enable=0` offline states (`wired_online=0, usb/online=1`) so reaching `NIGHT_END_HM` automatically unlocks `mmi=1` to top up to `100%` before wake-up (taking `min` when combined with all-day `CHARGE_LIMIT_ENABLE=1`, respecting one-time `100%` temp full, and adding zero unplugged wakeups); synchronized `F13` effective stop-charge attribution across `temp_session_clear` (`REMAINING_ITEMS=night_hold`), the **Tempo APK `V2.5.5`** `2×2` desktop widget (`夜间停充 X%`), and live charging notification progress bars.
- **On-Device Capability Support Tier Ledger, Stop-Charge Quick Settings Tile & Anti-Spoof Hardware Truth (`N03 / W5-B1~B4`)**:
  - Added collapsible **Device Adaptation Tier & Capability Ledger** (`#capabilityTierCard`, `N03`) under *Settings → Check for Updates*, deriving flagship/generic/experimental device tier and 8-capability support evidence purely from live `status` fields with zero extra `su` calls or binary bloat, alongside real-time anonymous detection of external display-overclock daemons (`external:oc_daemon`) in `ownership`;
  - Added **Stop-Charge Protection Toggle** (`charge_limit`) binding for the **Tempo APK `V2.5.5`** Quick Settings tile (`tileChargeLimit: true`, toggling `CHARGE_LIMIT_ENABLE` and clearing one-time `temp_full_once` when turning on);
  - Upgraded `sys::get_device_model()` and `customize.sh` with a `0-fork` full-OPLUS hardware truth chain (`/my_manifest/build.prop` → `/odm/build.prop` → `/my_product/build.prop` → `/vendor/build.prop` cross-anchored with `/proc/oplusVersion/prjName` `24811` and `hw1:` versioned cache) so global `resetprop` model-spoofing modules never break device identification or `preinit/` upgrades;
  - Expanded `diag_bundle` / `diag_bundle_preview` (1:1 file-count parity) with Wave 1–4 snapshots (`ownership.txt`, `runtime_stats.txt`, `compat_diff.txt`, `preflight_audit.txt`, `reason_timeline`, `last_good_compat`, `prev_good_compat`, `last_conf_txn`, dual-anonymized `session_notes.conf` & `CSVMETA=` notes, and read-only `/odm/firmware/tp/` directory tree summary for outer-device touch adaptation) plus cross-ID migration whitelist coverage.

#### Improved — Zero-Fork Steady-State Overhead, 3-Zone Shell-Temp Synergy & Stop-Charge UX (`PERF-V360-01 / OPT-V360-02 / UX-V360-03 / U01 / U02`)

- **98.5% Background `getprop` Fork Elimination (`PERF-V360-01`, OLED AOD-Safe)**:
  - Short-circuited `sys::screen_is_on()` and `display_oc.rs` in-process via sysfs `backlight/*/brightness <= 0` (`0 fork`), while strictly verifying `debug.tracing.screen_state == "2"` whenever `brightness > 0` so OLED Always-On Display Doze (`screen_state == 3/4`) is never misclassified as screen-on;
  - Switched `display_oc.rs` unlocked true-screen-on steady state from `150ms` dual `getprop` (`13.3 fork/s`) to `1000ms` sysfs backlight keepalive (`0.2 fork/s`, re-checking `screen_state` every 5th tick or on `>=75%` dim drop to `<=30`), and put `touch --loop` into `5s` `0-fork` idle sleep when `TOUCH_ENABLE=0 && APP_CHARGE_ENABLE=0`.
- **3-Zone Smart Gated Shell-Temp Escort & `Extreme GT AB` Seamless Synergy (`OPT-V360-02`, Genuine Battery Temp Preserved)**:
  - Kept cell temperature (`batt_temp`) 100% genuine and unmodified, while expanding `SHELL_TEMP_INJECT` across `shell_back / shell_front / shell_frame` `emul_temp` zones with dual triggers (`batt_temp >= on_t` **or** uninjected `shell_temp >= 40.0°C` with a `180s` anti-1Hz-oscillation hold, fixing cold-cell + hot-shell `44.5°C` 33W PPS locked at 5V `7.6W`);
  - Automatically yields (`SHELL_INJECT_STATE=ext_low_yield`) when external modules (such as `Extreme GT AB` `/proc/shell-temp` `29.5°C`) already hold shell zones `<= target` while `batt_temp < 43.5°C` and `batt_temp - shell_temp < 13.5°C`, temporarily escorts at `max(target, batt_temp - 13.5°C)` when `batt_temp >= 43.5°C` to prevent hitting the OEM `|ΔT| >= 15.0°C` sensor-fault cutoff (releasing back to `29.5°C` at `<= 42.0°C` or unplug), guards `shell_temp_inject_clear()` strictly behind `.shell_inject` ownership, and detects read-only `/proc/mounts` `mmi_charging_enable` bind-mounts (`MMI_BIND_MOUNTED=1`) without blind write loops.
- **Foolproof Stop-Charge UX, `mmi=0` Online Continuity, FAQ & Automated Gates (`UX-V360-03 / U01 / U02`)**:
  - Preserved `WIRED_ONLINE=1` when `mmi_charging_enable=0` / `PLC` zeroes `battery_log.wired_online` while `usb/online == 1` (preventing false "Waiting for Charger" screens or premature unplug notifications at `85%`), surfaced explicit `"non-fault"` stop-charge / night-hold attribution on the Home card and limit bar, cleared all remaining user-facing legacy `"工具箱"` self-references, and added FAQ guidance on ColorOS *Smart Charging Protection* and Game Assistant *PLC Bypass*;
  - Centered and compacted the Home throttling attribution bar (`U01`, `28px` visual pill with `40px` invisible touch target, zero line-drop on `320px × 130%`), and replaced raw 3-column `TFG_STAT` / 18-column `SVOOC_STAT` diagnostic sublines with human-readable summaries (`U02`);
  - Expanded automated test coverage to **`453` Rust unit tests** (`aarch64-musl` static binary `1.73 MiB`, zero kernel `.ko` changes) and **`2,128` WebUI `selftest.mjs` checks**.

### 简体中文

#### 新增 — 可观测体验、电池体检长图与充电会话工作台（`F02 / F03 / F05 / F08`）

- **功率因果跳变时间线（`F02`）**：
  - 主控仅在 `boot` 重启断点、`connect` 插线、`(phase, limit_code, proto)` 状态跳变及 `disconnect` 拔线时原子写入 64 行环形缓冲 `logs/.reason_timeline`（平稳充电期与未插电待机期零写盘、零新增轮询）；
  - 首页实时功率曲线下方挂载可折叠「功率变化轨迹」卡片，直观串联时间点、事件徽章、白话限流归因、协议、2S 口径带符号整机功率（`W`）、温度与电量。
- **硅碳电池体检 A/B/C 可信分级与原生体检长图分享（`F03` + 伴侣「萤律」APK `V2.5.5`）**：
  - 「电池全部数据」页新增 **A / B / C** 三档反推可信度评级及依据/限制条件胶囊（综合设备树 `deep_spec,term_coeff` 匹配层级、截止电压来源、表显 `100%` 封顶状态、化学容量 `Qmax` 与有效满充 CSV 样本数）；
  - 内置离屏 720px Canvas 一键绘制「梦华萤律 · 电池体检」长图（含表显 vs 未补偿原始健康度/容量、双电芯压差与 `FV_DEC`、`Qmax`、近期库仑积分、容量迷你趋势与只读水印），配套 **「萤律」APK `V2.5.5`（`20505`）** 新增 `KsuBridge.shareImageBase64()`（4 MiB 护栏 + PNG 魔数校验 + 私有缓存 `0600` 清理 + `.png` 显式 MIME）一键调起 Android 系统分享面板（管理器 WebView 自动降级为保存 PNG）。
- **单会话自动事件书签、80 字用户备注、多会话重叠电量叠加对比与多维秒筛（`F05 / F05+`）**：
  - `csv_read` 单遍扫描自动提取最多 12 个关键事件书签（高温退回/恢复、协议切换、进入恒压段、触发停充/PLC 旁路），并支持为任意会话保存持久化备注（`logs/session_notes.conf`，如标注充电头/室温/游戏场景）；
  - 支持勾选 2–3 份有效充电记录（`rows >= 20`），严格截取真实重叠 SOC 区间 `[max(起点), min(终点)]` 同图叠加对比功率 / 温度 / 电压曲线（无重叠区间直接温和提示，拒绝失真外推）；
  - 新增 `#m1` 轻量会话元数据缓存（`logs/.csv_meta.cache` + `CSVMETA=` 2S 口径整机峰值瓦数，命中缓存 `0` 次重复解压）与 `#csvSheet` / `#csvCompareSheet` 双弹层多维秒筛（支持 `全部 / 近 7 天 / 近 30 天`、自动提取有记录的 `YYYY-MM` 月份芯片、`UFCS / PPS / SVOOC / PD` 协议芯片及备注/日期/文件名关键词即时检索与 `📝` 备注胶囊）。
- **本次充电临时策略集中管理卡（`F08`）**：
  - 状态输出新增单调 `CHARGE_SESSION_ID`、`TEMP_SESSION_ACTIVE` 与 `TEMP_SESSION_ITEMS`（覆盖本次临时充满 100%、本次协议互斥预设、停充保持与前台应用旁路），充电页顶部动态展示活跃临时项并支持一键 `temp_session_clear` 恢复常规策略（绝不误改持久配置）。

#### 新增 — 配置治理、统一应用规则工作台与本地空间预算（`F01 / F04 / F06 / F09 / F12 / N06`）

- **跨入口保存前 `old → new` Diff 预览与冲突安全单步撤销（`F01`）**：
  - 点击底部「保存」提交草稿参数前弹出紧凑 Diff 预览弹层，逐项列出中文名称与 `旧值 → 新值`（支持勾选「本次会话跳过确认」）；
  - `cmd_set_conf` 与 `cmd_reset_conf` 在统一 `DirLock` 内按子系统同步及回退后的真实磁盘终态原子记录 `logs/.last_conf_txn`；维护卡支持一键「撤销上次保存」，回滚前逐键核验当前磁盘值，若检测到外部手改冲突（`CODE=undo_conflict`）立即明确列出 `CONFLICT_KEYS` 并拒绝盲覆。
- **全端 8 大子系统统一接管归属总表（`F04`）**：
  - 「诊断 → 进程、内核钩子与控制节点」顶部新增 `#ownershipCard` 只读矩阵，一屏汇总 `charging / pps55w（直解第 9 列 restore_unconfirmed）/ zram / touch / jierong / low_batt / volume / display_oc` 的请求态、生效态、观测态、接管归属（本模块 / 内置 / 外部模块 / 原厂）与待清理/还原未确认警示，点击任意行直达对应设置页。
- **升级前 7 项资产自检与 ColorOS OTA 前后 12 维底层兼容差异报告（`F06 / F10`）**：
  - 「设置 → 检查更新」页新增折叠卡「升级前资产自检」，只读盘点主配置、应用规则、历史充电会话与备注、自定义壁纸与外观镜像、ZRAM `preinit` 完整性、防省电 `devicepolicy.orig.xml` 原始备份及冲突裁决状态；
  - 新增双阶段基线轮转（`logs/.last_good_compat` + `.prev_good_compat` 防多次重启冲毁）与「OTA 前后底层兼容对比」折叠卡（`compat_diff`），自动对比系统固件、内核 KMI、`cvchg.ko`、55W PPS、核心选票、停充/PLC 节点、三路壳温温区、DTBO 破限、电池设备树表、LZ4KDS、触控通道与防省电策略备份共 12 个维度，退化项自动置顶高亮并给出恢复指引，联动首页 OTA 横幅一键直达与 `ota_ack` 基线确认。
- **后台运行与零跑电计数器面（`F07`）**：
  - 「诊断 → 进程、内核钩子与控制节点」新增 `boot_id` 隔离的 5 大子系统轻量运行计数器面（`runtime_stats`：`service` 主守护 `epoll`、`charging` 控充引擎、`touch` 触控与前台循环、`display_oc` 高刷守护、`low_batt` 低电守护），透明展示唤醒/巡检拍数、零 `fork`/幂等跳过拍数与实际写节点次数，自证后台零跑电且待机零额外写盘。
- **统一应用规则工作台 —— 第 21 个二级页（`F09`）**：
  - 「功能」页新增「统一应用规则工作台」（`features:app_workbench`，并与触控页、前台联动充电页双向互跳），按包名并集展示应用彩标、触控采样率与前台充电策略，一次点击即可在同一抽屉内同时设定/清空两侧规则，100% 复用既有两份 `.conf` 文件且零新增后台开销。
- **诊断包导出前清单预览、范围开关与双重脱敏复现模板（`F12`）**：
  - 诊断包卡片新增可折叠导出面板：支持勾选是否附带最近 3 份 CSV、一键只读预览拟打包文件数/预估体积/6 类脱敏规则胶囊与文件清单，以及选填问题现象、充电器线材型号与是否修改 DTBO（UTF-8 双重限长 Base64 传入 `--repro-b64`，经第三方包名匿名化与 `redact_text()` 双重脱敏后写入 `00_repro_note.txt`）。
- **本地空间留存预算与自动清理（`N06`）**：
  - 新增配置键 `CSV_MAX_FILES`（默认 `60`，`10..=500`）与 `LOG_BUDGET_MB`（默认 `20`，`5..=200`）及诊断页 `#storageCard` 四格空间统计、超预算红条提醒与二次确认清理；充电会话结束自动静默修剪最旧归档，且严格限定本模块托管前缀，绝不误计或误删 `/sdcard/Download` 下的用户个人文件。
- **夜间暂缓停充与起床前定时充满（`F13` · `NIGHT_HOLD_SOC`）**：
  - 「充电 → 分时段 / 夜间慢充」页新增 `NIGHT_HOLD_SOC`（默认 `0` 关闭，支持 `75% / 80%（推荐）/ 85% / 90%` 快捷档与 `70–95%` 自定义，联动校验 `NIGHT_HOLD_SOC - CHARGE_LIMIT_HYST >= 60`）；
  - 夜间时段内充至设定电量（如 `80%`）自动暂停养电池，并在 `mmi_charging_enable=0` 离线保持态（`wired_online=0, usb/online=1`）每拍实时重评本地时间，到达结束时间（建议早于起床闹钟 30–45 分钟）瞬间自动解锁 `mmi=1` 在起床前充满 `100%`（与全天停充双开时夜间取 `min`，兼容「本次临时充满 100%」跳过，未插电 `0` 唤醒）；同步对齐 `temp_session_clear`（`REMAINING_ITEMS=night_hold`）、伴侣 **「萤律」APK `V2.5.5`** 桌面 `2×2` 小组件与常驻充电通知进度条的独立夜间停充口径。
- **本机能力分级台账、停充保护下拉磁贴与全欧加抗伪装硬件真身识别（`N03 / W5-B1~B4`）**：
  - 「设置 → 检查更新」页新增折叠卡「本机适配层级与能力台账」（`#capabilityTierCard`），纯前端零 `su` 零后端膨胀推导机型适配层级与 8 大核心能力支持依据；归属总表 `display_oc` 新增实时匿名识别外部屏幕高刷守护并自动让渡（`external:oc_daemon`）；
  - 伴侣 **「萤律」APK `V2.5.5`** 下拉快捷磁贴新增「停充保护开关」（`charge_limit` / `tileChargeLimit: true`），支持一键开关停充保护并在开启时自动解除一次性临时充满覆盖；
  - `sys::get_device_model()` 与 `customize.sh` 升级全量欧加零硬编码硬件真身取证链（`0 fork` 优先直读 `/my_manifest/build.prop` 等只读底包分区 + `/proc/oplusVersion/prjName` `24811` 双向硬锚 + `hw1:` 版本化缓存自动作废旧污染值），彻底免疫全局 `resetprop` 机型伪装导致的识别漂移或刷机误删 `preinit/`；
  - 脱敏诊断包与预览清单（1:1 严格对齐）完整纳管 Wave 1–4 八类可观测快照与状态资产，对 `CSVMETA=` 备注与 `session_notes.conf` 执行第三方包名双重脱敏，新增欧加外机 `/odm/firmware/tp/` 只读子目录结构探针（零读文件内容），并补齐跨旧 ID 升级迁移白名单。

#### 优化 — 后台零 `fork` 减负、三路壳温智能护航与停充防呆体验（`PERF-V360-01 / OPT-V360-02 / UX-V360-03 / U01 / U02`）

- **后台稳态 `getprop` 派生开销砍除 98.5%（`PERF-V360-01`，严守 OLED AOD 息屏常亮边界）**：
  - `sys::screen_is_on()` 与 `display_oc.rs` 优先进程内直读 sysfs `backlight/*/brightness`（`<= 0` 直接 `0 fork` 短路判息屏；`> 0` 仍核验 `debug.tracing.screen_state == "2"`，杜绝将 OLED AOD Doze `3/4` 态误判为亮屏）；
  - `display_oc.rs` 在「真亮屏 + 已解锁 + 无待踢任务」稳态下由 `150ms` 双 `getprop`（`13.3 fork/s`）切换为 `1000ms` 纯 sysfs 背光保活（仅每 5 拍或背光骤降 `>=75%` 低频复核 1 次 `screen_state`，压至 `0.2 fork/s`）；`touch --loop` 在触控与前台联动双关空载时直接跳过亮屏探测进入 `5s` 零 `fork` 静默休眠。
- **三路门控壳温智能护航与 `Extreme GT AB` 黄金无感互补（`OPT-V360-02`，电芯温度 100% 保真）**：
  - 严守安全红线绝不伪造电芯温度（`batt_temp`），将 `SHELL_TEMP_INJECT` 扩展覆盖 `shell_back / shell_front / shell_frame` 三路 `emul_temp`，升级为「电芯升温达门限 **或** 未注入实测壳温 `≥40.0°C`」双触发 + `180s` 防 `1Hz` 震荡锁存（根治电芯凉、外壳 `44.5°C` 烫手导致亮屏 33W PPS 被原厂锁在 5V `7.6W`）；
  - 检测到外部模块（如 `Extreme GT AB` `/proc/shell-temp` `29.5°C`）已将壳温压至目标值以下且电芯 `<43.5°C`、温差 `<13.5°C` 时自动静默让渡（`ext_low_yield`）；当快充使电芯升至 `≥43.5°C`（逼近原厂 `|ΔT| ≥ 15.0°C` 温差故障断充墙）时自动以 `max(target, batt_temp - 13.5°C)` 临时托底护航，降温 `≤42.0°C` 或拔线写 `0` 无缝回读 `29.5°C`；`shell_temp_inject_clear()` 严格受 `.shell_inject` 归属标记保护绝不盲写清零；新增进程内零 `fork` `/proc/mounts` 检测 `mmi_charging_enable` 外部只读挂载遮蔽（`MMI_BIND_MOUNTED=1`）并温和降级提示。
- **停充防呆展示、`mmi=0` 在线态连续性、FAQ 补强与自动化门禁扩容（`UX-V360-03 / U01 / U02`）**：
  - 修复欧加内核在 `mmi_charging_enable=0` / `PLC` 停充时将 `battery_log.wired_online` 置 `0`（物理 `usb/online` 仍为 `1`）导致状态页误显「等待插电」或伴侣 App 提前误发拔线小结的问题；主卡与限流条直白标明「已达您设定的 X% 停充保护线（非故障）」/「夜间暂缓停充（至 HH:MM 自动放开充满 · 非故障）」，清零全部界面可见旧自称「工具箱」，并补充关闭系统智能充电保护与游戏助手 PLC 旁路协同说明；
  - 首页限流归因条改为全行垂直居中紧致布局（`U01`），诊断页「保护板温度」与「SVOOC 温控加速」副行由 18 列裸数字串精简为可读摘要（`U02`）；
  - 全栈零内核 `.ko` 改动（沿用 `V3.5.2` 已验通驱动），自动化测试扩容至 **`453` 项 Rust 单元测试**（`aarch64-musl` 静态主控仅 `1.73 MiB`）与 **`2,128` 项前端 `selftest.mjs` 回归门禁**。

---

## V3.5.2

`versionCode=30502` (Companion **Tempo** APK upgraded to **`V2.5.4` / `versionCode=20504`** · 伴侣「萤律」APK 同步升级 **`V2.5.4` / `20504`** · Standalone `ace5pro-lz4kds-zram` synced to **`v1.1.2`**)

### English

#### Fixed — Kernel Drivers & Memory Safety (`zram_lz4kds` + `cvchg.ko`)

- **ColorOS RAM Expansion (`HybridSwap`) fault-out `-EIO` & `HybridSwap × crystal_sddc` memory safety** (synced byte-for-byte with standalone `ace5pro-lz4kds-zram v1.1.2`):
  - Added `#ifdef CONFIG_HYBRIDSWAP_CORE` `hybridswap_fault_out(zram, index)` inside `zram_read_page()` under `zram_slot_lock` so pages swapped out to eswap fault back in cleanly instead of hitting the `-EIO` stub `read_from_bdev()`; added null guards for `zram->hs_swap` in `zram_get_memcg()` and `hybridswap_fault_out_check()`;
  - Isolated `crystal_sddc` slots from `HybridSwap` writeback (`zram_test_skip` + `move_to_hybridswap` guard), added `hybridswap_sddc_untrack_locked()` at the point of no return in `crystal_sddc_promote_source()` and `crystal_sddc_commit_target()` to keep `zram_stored_size` and LRU accurate, removed mid-slot-lock unlocking and sleeping `GFP_KERNEL` allocation from `hybridswap_track()` (splitting out post-unlock `hybridswap_wakeup_swapd()`), moved `hybridswap_untrack()` to the top of `zram_free_page()`, added `ZRAM_BATCHING_OUT` checks across SDDC paths, and guarded `move_to_zram()` against Linux 6.6 `IS_ERR_VALUE(handle)` OOM panics;
  - Eliminated `disksize_store()` lockless selftest UAF and `crystal_sddc_stop()` / `init_lock` AB-BA deadlock by unifying all 4 lifecycle paths under a single `sddc_lifecycle_lock -> init_lock` hierarchy with `downgrade_write(&zram->init_lock)` during selftests, and added missing `hybridswap_exit()` / `kcompressd_exit()` teardown calls.
- **`cvchg.ko` Hook G canary recovery & init/exit UAF hardening**:
  - Split `poisoned`, `restore_pending`, `addr_untrusted`, and `restore_unconfirmed` in Hook G (`src/cvchg.c`): validates addresses before dereferencing, immediately restores `orig_third` on neighbor `oplus` drift when `cur_third == active_target`, avoids blind writes on external overwrites or address drift while reporting `restore_unconfirmed` as a backward-compatible 9th column in `pps_unlock_stat` (`ko_abi=10` unchanged);
  - Added auxiliary probe checks (`!warm_ufcs_gw_ok && !warm_pps_ac_ok && !svooc_reset_kp_ok`) and unified `cvchg_unregister_all_kprobes()` cleanup on `cvchg_init()` failure, added `!s->poisoned` + `over_high`/`nh` canary verification in `warm_hook_set_range()`, and guarded all 8 custom sysfs `.set` callbacks with `cvchg_exiting` during unload.

#### Fixed — Charging Control Engine, Daemon & Multi-Device Safety (Rust)

- **Closed all 4 `CHARGE_ENABLE=0` bypasses**: hot-reloading `CHARGE_ENABLE=0` now exits all 5 control phases cleanly (preserving hardware `CHG_DISABLE=1` while an online `FailsafeLatch` is active), unplugged `1 -> 0` transitions synchronously release nodes and unload owned `cvchg.ko`, `webui/conf.rs` waits for controller exit before cleanup and clears `.state`/`.thermal`, and `webui/status.rs` suppresses stale `LIMIT_*` attribution when disabled or stopped.
- **Write-failure preemption, `PdBoost` stability, offline `mmi=0` deadlock & `AdspVoocAssist` screen-on cap**:
  - Preempted `FETCH_FAIL` early-returns when `write_fail` is set across all phases; blocked same-tick protocol writes when `PdBoost` node cleanup fails (`pd_cleanup_pending`);
  - Clamped `PdBoost` `floor_bus` by cell topology (`1S`/`2S`) to eliminate 9V thermal sawtooth oscillation and 1S lockup while keeping `ThermalState` on soft yield;
  - Re-evaluated `Hold(ChargeLimit / AppChargeBypass)` under `usb_online == Some(true)` (guarded by `obs.batt.is_some()`) to break `mmi_charging_enable=0` offline deadlocks, and added `+2%` hysteresis to `bypass_min_soc`;
  - Wired `bright_cap_for_screen` into `AdspVoocAssist`, routed `PROTO_SWITCH` through standard `ENGAGE` (`v_high_ok()`) without clearing session OVP memory, and separated `usb_online=None` read glitches from `Some(false)` physical unplugs.
- **Multi-device safe defaults & daemon robustness**:
  - Fixed `Config::default_for` so DTBO-free 55W PPS devices default to `PPS_CAP_MAX=5000` (no 33W self-lock on reset/first boot), and non-`PKR110` devices default to `SHUTDOWN_ENABLE=0` and `TOUCH_ENABLE=0`;
  - Made `run_service` child wait interruptible on `SIGTERM`, migrated legacy `menghua_ace5pro.conf` before fallback generation, hardened `ServiceLock`/`DirLock` against PID reuse, blocked `conf_update_keys` from wiping config on non-`NotFound` I/O errors, fixed `UTC+0` / DST timezone handling, cleared `.dt_chg_fv` in transient cleanup, and killed `touch`/`low-batt`/`display-oc` child daemons before uninstall restore.

#### Fixed — Install Migration, Online-Update Safety, Receipts & Privacy Redaction

- **Root-caused SukiSU in-app cross-ID online-update truncation**: moved `customize.sh` S4.7 APK swap after `set_perm_recursive` / `.first_run_done` / `system.prop` and detached `pm uninstall com.menghua.ace5pro` with a 3-second delay so `ksud module install` finishes cleanly before the legacy APK exits; added `chmod 0755` self-healing to `service.sh` and `post-fs-data.sh`.
- **Cross-ID migration, `low_batt.rs` & `update-binary` safety**: migrated all 6 `low_batt.rs` recovery files and `logs/conflict_decisions.conf`, retired old `menghua_ace5pro` before `ksud initrc refresh`, mirrored `logs/.shell_prefs_mig` to both directories; hardened `low_batt.rs` structured XML emptiness check, `absent` branch `chown/chmod/restorecon`, Fail-Closed `pid_is_ours`, and parent-exit fake-level reset; fixed `update-binary` default ID (`menghua_tempo`), `preinit/preinit.conf` rollback, and verified-only backup deletion.
- **WebUI receipts & true privacy redaction**: exempted `zram rc=7` auto-yield from false apply errors and rolled back orphan `preinit/` on refresh failure, fixed inverted `MEDIA_VOLUME_STEPS` `NEED_REBOOT`, guarded `cmd_proto_preset` on `CHARGE_ENABLE=0`, matched conflict modules by `module.prop` `id=`, stopped `ops.rs` list commands from swallowing I/O errors as empty, fixed `uv_unlock` 1S topology & full 4-node conflict yield, and upgraded `bundle.rs` with mid-line KV redaction, IMEI/ICCID/MAC/IPv4 (ROM-version-safe) scrubbing, stable per-bundle `app_001` package anonymization, and fallback export directory support.

#### Fixed — Companion **Tempo** APK (`V2.5.4` / `20504`)

- Bridged `WindowInsets.Type.ime()` to `--window-inset-ime` in `MainActivity.updateInsets()`, staged shared diagnostic files via Root into `getCacheDir()/share/` with lexical allowlist & symlink rejection (fixing Android 14 `targetSdk=34` FUSE share failures), added `MAIN/LAUNCHER` `<queries>` and stopped caching empty icon strings, split notification permission callbacks by target (`live` vs `summary`), synchronized `ChargingNotifyService` session stats with `onDestroy()` unplug-summary fallback & failure backoff, fixed `TempoWidgetProvider` with `goAsync()` + cooldown + `failsafe_latched` badge + `WIRED_ONLINE` priority + unexported `WIDGET_REFRESH`, hardened `ShortcutActionActivity` & `ShellExecutor` (`resetShell()` vs `destroy()`, stream close on timeout, APatch `su` path), added WebView CSP (`frame-src 'none'`), and made `apk/build.py` deterministic with isolated ASCII temp dirs.

#### Fixed & Improved — WebUI, Performance & Automated Gates

- Fixed `touch.js` app-picker `var label` closure bug, auto-healed previously poisoned `app_names.conf` labels (e.g. `com.miHoYo.hkrpg` wrongly overwritten as `崩坏3B服`), switched Chinese alias search to `|` multi-token case-insensitive filtering strictly against installed packages (`ops.rs::pkg_matches_keyword`) so uninstalled apps no longer appear, and converted rows to accessible `<button type="button">`; implemented 5-column `CSV=` summary (`estCapMah` aligned via `align_est_fcc()` + single-cell `peakVbatV`) with `#v3` cache and lazy loading on Battery Details so the 30d/90d/all trend chart renders real data; aligned `OTA_ALERT` in Pending Center; fixed `auto` dark + `tempo_mint` + AMOLED light inversion, stray `}` in `style.css`, semantic badge overrides, 17 undefined CSS variables, dark `.miuix-btn.danger` contrast (`4.95:1`), Hero `.chip.accent` fallback, M3 ZRAM 3×2 grid, zoom tails, and accessibility labels; fixed wizard failure preservation, Esc/Back dirty guards, stale-status isolation, search `<details>` expansion, unified `applyAmoledDark()`, 1S/non-`PKR110` copy, and `ERR_MAP` coverage.
- Eliminated 200ms `getprop` forks in `control/mod.rs` and 2.5s full `/proc` scans in `status.rs`, deduplicated redundant `touchHidlTest` writes (`M01`), lowered `module.yaml` `androidMinApi` to `34` (Android 14), pinned CI upstream kernel repos to immutable 40-char commit SHAs, added `verify_ko_elf.py --self-check` & `--symvers` + Host C Hook G unit tests (`tools/test_cvchg_hook_g.py`), and added 5 new `N04` regression gate groups in `selftest.mjs` (`1552` checks).

### 简体中文

#### 修复 — 内核驱动与内存安全（`zram_lz4kds` + `cvchg.ko`）

- **根治 ColorOS 内存拓展（`HybridSwap`）换出页读回 `-EIO` 与 `HybridSwap × crystal_sddc` 内存安全**（与独立仓 `ace5pro-lz4kds-zram v1.1.2` 源码逐字节同步）：
  - 在 `zram_drv.c::zram_read_page()` 槽锁内补齐 `#ifdef CONFIG_HYBRIDSWAP_CORE` 的 `hybridswap_fault_out(zram, index)` 调用路径，消除换出页落入桩 `read_from_bdev()` 必返 `-EIO` 的 P0 缺陷，并在 `zram_get_memcg()` / `hybridswap_fault_out_check()` 补 `zram->hs_swap` 判空；
  - 建立 `HybridSwap` 与 `crystal_sddc` 双向隔离：`zram_test_skip` 跳过 SDDC 槽、`crystal_sddc_promote_source` / `crystal_sddc_commit_target` 在不可回退点调用 `hybridswap_sddc_untrack_locked()` 精确摘除 LRU 杜绝 `zram_stored_size` 漂移、移除 `hybridswap_track()` 持槽锁中途解锁与 `GFP_KERNEL` 休眠分配（拆出锁外 `hybridswap_wakeup_swapd()`）、将 `hybridswap_untrack()` 置顶于 `zram_free_page()`、SDDC 全路径补判 `ZRAM_BATCHING_OUT`，并在 `move_to_zram()` 增加 `IS_ERR_VALUE(handle)` 拦截 Linux 6.6 OOM 崩溃；
  - 全驱动 4 处统一 `sddc_lifecycle_lock -> init_lock` 单一锁序，`disksize_store()` 改用 `downgrade_write(&zram->init_lock)` 持读锁保护自检、自检失败回滚与 `zram_reset_device()` 在无 `init_lock` 态先 `crystal_sddc_stop()` 再写锁销毁，同步根治并发 `reset_store` UAF 与 AB-BA 死锁；补齐 `hybridswap_exit()` 与 `kcompressd_exit()` 卸载清理。
- **`cvchg.ko` Hook G 金丝雀恢复闭环与加载/卸载防 UAF 加固**：
  - 拆分 `poisoned` / `restore_pending` / `addr_untrusted` / `restore_unconfirmed`：先核验地址再读内存；邻接 `oplus` 变更且 `cur_third == active_target` 时立即写回原值；外部覆写或地址漂移时拒绝盲写/解引用旧地址，并在 `pps_unlock_stat` 向后兼容追加第 9 列 `restore_unconfirmed`（保持 `ko_abi=10` 兼容）；
  - `cvchg_init()` 补检辅探针（`!warm_ufcs_gw_ok && !warm_pps_ac_ok && !svooc_reset_kp_ok`）并在任何失败退出前调用统一 `cvchg_unregister_all_kprobes()`；`warm_hook_set_range()` 补 `!s->poisoned` 与 `over_high`/`nh` 金丝雀校验；全部 8 个自定义 sysfs `.set` 入口接入 `cvchg_exiting` 退出双拦截。

#### 修复 — 充电控流引擎、守护进程与多机型安全底线（Rust）

- **彻底根治 `CHARGE_ENABLE=0` 四重旁路**：热重载关开关统一退出全部 5 个相位（在线 `FailsafeLatch` 过压锁存期间仍保留 `CHG_DISABLE=1` 安全红线）、拔线态 `1 -> 0` 同步清节点并卸载自有 `cvchg.ko`、`webui/conf.rs` 同步等待控制器退出并删 `.state`/`.thermal`、`webui/status.rs` 对死会话/关总开关屏蔽残留 `LIMIT_*`。
- **写失败抢占、`PdBoost` 稳态、`mmi=0` 离线死锁与原装 SuperVOOC 亮屏限流**：
  - 非 PD 写失败 `write_fail` 提至 `FETCH_FAIL` 缺样早退前最高优门控立即退相；`PdBoost` 切协议清理失败置 `pd_cleanup_pending` 后立即 `return` 阻断双投票叠加；
  - 按 `1S/2S` 电芯拓扑钳位 `PdBoost` `floor_bus`，根治 9V 温控锯齿震荡与 1S 锁死，软上限让渡保留 `ThermalState`；
  - `step_offline` 在 `usb_online == Some(true)` 且 `obs.batt.is_some()` 时重评停充/应用旁路 `Hold` 消除 `mmi=0` 离线死锁，为 `bypass_min_soc` 增加 `+2%` 滞环；
  - `AdspVoocAssist` 接入亮/息屏电流上限；`PROTO_SWITCH` 改走标准 `ENGAGE`（`v_high_ok()`）且不误清会话过压保护记忆；区分 `usb_online=None` 读错与 `Some(false)` 物理拔线。
- **多机型安全默认值与守护健壮性**：
  - `Config::default_for` 对免 DTBO 55W 机型默认 `PPS_CAP_MAX=5000`（消除重置/首启自锁 33W），非 `PKR110` 外机默认 `SHUTDOWN_ENABLE=0` 与 `TOUCH_ENABLE=0`；
  - 修复 `run_service` 可中断等待 `SIGTERM`、首启优先迁移旧 `menghua_ace5pro.conf`、`ServiceLock`/`DirLock` PID 复用回收、`conf_update_keys` 读错拒绝覆写、`UTC+0`/DST 时区跟随、清理 `.dt_chg_fv`、卸载前先终止 `touch`/`low-batt`/`display-oc` 子守护。

#### 修复 — 安装迁移、在线更新自杀截断、后端回执与隐私真脱敏

- **根治旧壳在线更新自杀截断 `customize.sh`**：将 `S4.7` 新旧壳替换移至 `customize.sh` 最末尾（全部 `set_perm_recursive`、`.first_run_done`、`system.prop` 完成后），并将 `pm uninstall com.menghua.ace5pro` 改为脱离进程组延迟 3 秒执行，确保通过旧壳在 SukiSU 发起在线更新时 `ksud module install` 100% 完整收尾；同时为 `service.sh` 与 `post-fs-data.sh` 补齐 `chmod 0755` 自愈兜底。
- **跨 ID 搬家、`low_batt.rs` 与 `update-binary` 防护**：补齐 `low_batt.rs` 6 个真实恢复文件与 `logs/conflict_decisions.conf`，调整为先 S4.6 退役旧 `menghua_ace5pro` 并删旧 `preinit/` 再 S4.5 刷 `ksud`，双写新旧目录 `logs/.shell_prefs_mig`；修复 `low_batt.rs` 结构化 XML 判空防误删、`absent` 写回补 `chown/chmod/restorecon`、`pid_is_ours` Fail-Closed 二次校验与父亡复位假 `2%`；修复 `update-binary` 默认 ID（`menghua_tempo`）、`preinit.conf` 回滚与核验成功才删备份。
- **WebUI 回执闭环与诊断包真脱敏**：豁免 `zram rc=7` 正常让渡误报并清理刷新失败孤儿 `preinit/`，修正 `MEDIA_VOLUME_STEPS` `NEED_REBOOT` 反转，`cmd_proto_preset` 守 `CHARGE_ENABLE=0`，冲突模块按 `module.prop` `id=` 定位，`ops.rs` 列表命令读错返回 `CODE=read_failed` 不再吞错伪造空列表，`uv_unlock` 适配 1S 与外部冲突整组 4 节点让渡；`bundle.rs` 升级逐段键值脱敏、IMEI/ICCID/连字符 MAC/IPv4（豁免 ROM 版本号）、第三方包名与中文名稳定代号匿名（`app_001`）、主目录不可写回退 `export_dir` 与 3 份 CSV 上限。

#### 修复 — 伴侣「萤律」APK（`V2.5.4` / `20504`）

- `MainActivity.updateInsets()` 桥接 `WindowInsets.Type.ime()` → `--window-inset-ime`；`KsuBridge.shareLocalFile()` 改为纯词法白名单 + Root 拒软链拷贝至 `getCacheDir()/share/` 转属主 + `ClipData` 授权，彻底解决 Android 14 `targetSdk=34` FUSE 拦截诊断包分享；补 `MAIN/LAUNCHER` `<queries>` 且失败不永久缓存空图标；通知权限回调按「实时通知 / 拔线小结」分流；`ChargingNotifyService` 会话字段全部加锁、`onDestroy()` 兜底发拔线小结并新增连续失败退避；`TempoWidgetProvider` 补 `goAsync()` + 1500ms 冷却 + `8000ms` 超时 + `failsafe_latched` 过压熔断徽章 + `WIRED_ONLINE` 优先 + 移除导出 `WIDGET_REFRESH` 防本地 DoS；`ShortcutActionActivity` 单飞等待完成再 `finish()` 且 token 异常 Fail-Closed；`ShellExecutor` 拆 `resetShell()` / `destroy()`、超时关流防死锁并补 APatch `su` 路径；WebView 增补严格 CSP（`frame-src 'none'`）；`apk/build.py` 升级独立纯 ASCII 临时目录与固定时间戳确定性构建。

#### 修复与优化 — WebUI、运行减负与自动化防回退门禁

- 修复 `touch.js` 应用选择器 `var label` 闭包串名污染，对旧版遗留的错名记录（如 `com.miHoYo.hkrpg` 被写成 `崩坏3B服`）自动按内置表自愈纠正，同时将中文别名搜索改为 `|` 多包名大小写不敏感传给后端仅筛本机已装应用（彻底消除搜中文蹦出未安装应用）并将列表项改为 `<button type="button">`；打通电池详情 30/90 天历史趋势图（后端 `csv.rs` 升级 5 列摘要与 `#v3` 缓存，`estCapMah` 复用 `align_est_fcc()` 2S 整机口径、`peakVbatV` 统一单芯电压，进页自动懒加载）；待处理中心对齐 `OTA_ALERT`；修复 `auto` 深色 + `tempo_mint` + AMOLED 纯黑倒转白底、孤立 `}`、4 处语义徽章被覆盖、17 处未定义 CSS 变量、深色危险按钮对比度（`4.95:1`）、Hero `.chip.accent` 兜底、M3 ZRAM 3×2 网格、缩放尾巴与全部 8 处无障碍输入框标签；收口向导失败留草稿/防连点/55W 补写 `PPS_5A_ENABLE=1`、返回与 Esc 未保存确认、`status` 读失败隔离旧值、搜索自动展开 `<details>`、`applyAmoledDark()` 单一入口、1S/外机文案、触控/解容/音量/关充磁贴口径、`shArgs` 与 `ERR_MAP` 补全。
- 消除 200ms 控流环 `getprop` fork 与 2.5s 热轮询全扫 `/proc`、落地 `M01` 触控去重、`module.yaml` 下调 `androidMinApi: 34` 放行 Android 14、CI 全部上游内核仓锁定不可变 40 位 SHA、新增 `verify_ko_elf.py --self-check` & `--symvers`、Hook G 宿主 C 单测（`tools/test_cvchg_hook_g.py`）与 `selftest.mjs` 五组 `N04` 硬门禁（总计 `1552` 项检查）。

---

## V3.5.1

`versionCode=30501` (Companion **Tempo** APK remains **`V2.5.3` / `versionCode=20503`** · 伴侣「萤律」APK 维持 **`V2.5.3` / `20503`**)

### English

#### Fixed

- **Built-in `LZ4KDS` ZRAM hybrid ABI compatibility on ColorOS `16.0.10.500` (`PKR110`)**:
  - Decoupled `src/zram_lz4kds/zram_drv.c` from version-drifting `zs_lookup_class_index` / `zs_lookup_class_index_oplus` external imports via an inline helper matching `crystal_sddc_compat.h`, switching CI to single compilation + dual `mem_cgroup` export CRC alignment with a strict zero-`zs_lookup_class_index*`-import assertion;
  - Added `verify_zsmalloc_exports_at()` in `src/rust/zram_lz4kds.rs` to verify the 4 stable upstream `oplus_bsp_zsmalloc.ko` `_oplus` exports (`zs_create_pool_oplus` / `zs_malloc_oplus` / `zs_free_oplus` / `zs_map_object_oplus`) inside both preinit soft-gating and install-time selection, letting `c16.ko` work seamlessly across ColorOS 15, ColorOS 16 (`6.6.89`), and ColorOS `16.0.10.500` hybrid ABI (`6.6.118`).
- **Full-site typography, narrow-column wrapping, and modal clipping under `100% / 125%` UI zoom**:
  - Added `syncViewportZoomFlags()` to drive `data-compact-390` / `data-compact-360` from effective scaled width (`innerWidth / uiZoom`), removed the broken `52%` `.dir-val` width cap so directory rows wrap adaptively without vertical CJK title crushing or short-word line breaks, and fixed horizontal overflow on `.bd-ref-item` and `.log-filters`;
  - Defined `--vh-unit: calc(1dvh / var(--ui-zoom, 1))` across all 12 modals, sheets, wizards, and scroll containers in `style.css` and `material.css` so sheets such as `#voterSheet` never clip past the top edge at `125%` zoom.
- **Soft-keyboard occlusion on search & text-input bottom sheets**:
  - Wired `--eff-kb-inset` into `.mx-sheet-layer` / `.mx-sheet` and docked `#searchSheet`, `#appPickerSheet`, and text-input-focused sheets to the top safe area so search inputs and top matches remain visible across both Tempo APK and root-manager WebViews.
- **AMOLED dark theme gradient border seam**:
  - Added explicit `background-origin: border-box; background-clip: border-box; background-repeat: no-repeat;` to active Tempo Mint gradient pills and buttons, eliminating the 1px cyan wrap-around line on the left border in AMOLED dark mode.
- **WebUI wrapper self-healing for sporadic first-flash `exit=1` errors**:
  - Updated `bin/menghua_tempo_webui.sh` and `bin/menghua_ace5pro_webui.sh` to auto-heal executable bits (`chmod 0755`) on `bin/menghua_core` and emit structured `CODE=core_missing` / `CODE=core_not_executable` diagnostics mapped in WebUI `ERR_MAP`.

#### Improved

- **Always-on foreground live power chart**:
  - Kept the overview live power chart active while unplugged in the foreground (reusing the existing `2.5s` foreground poll with zero background wakeups), dynamically scaling pure discharge curves and splitting chart segments cleanly on plug/unplug transitions.
- **Bilingual GitHub Release notes**:
  - Upgraded `.github/workflows/release.yml` release body headers, KMI matrix title, and compatibility/rollback footnotes to English-first bilingual format.

### 简体中文

#### 修复

- **修复 ColorOS `16.0.10.500` 混合 ABI 导致内置 `LZ4KDS` 重启回退原厂 `lz4`（`PKR110`）**：
  - `src/zram_lz4kds/zram_drv.c` 取消对随系统改名的 `zs_lookup_class_index` / `zs_lookup_class_index_oplus` 外部导入依赖，改为与 `crystal_sddc_compat.h` 同口径纯内联实现；CI 升级为单次编译 + 双份 `mem_cgroup` 导出 CRC 对齐 + 零 `zs_lookup_class_index*` 外部导入硬断言；
  - `src/rust/zram_lz4kds.rs` 新增 `verify_zsmalloc_exports_at()` 核验上游 `oplus_bsp_zsmalloc.ko` 4 个稳定核心 `_oplus` 导出符号 CRC 并接入软门禁与安装期选包，使 `c16.ko` 原生通吃 ColorOS 15、ColorOS 16（`6.6.89`）与 ColorOS `16.0.10.500` 混合 ABI（`6.6.118`）。
- **根治 `100% / 125%` 界面缩放下全站排版挤压与弹窗顶出屏幕问题**：
  - 新增 `syncViewportZoomFlags()` 按等效布局宽度（`innerWidth / uiZoom`）实时同步紧凑断点，废除 `.dir-val` 错误 `52%` 宽度限制消除目录标题竖排挤压与短词断行，并修复电池详情 `.bd-ref-item` 横向穿框与 `.log-filters` 折行；
  - 引入 `--vh-unit: calc(1dvh / var(--ui-zoom, 1))` 统一覆写 `style.css` 与 `material.css` 全部 12 处弹窗/抽屉/向导/滚动容器并补齐顶部安全区，彻底解决 `125%` 缩放下选票抽屉（`#voterSheet`）等弹层突出屏幕顶部的问题。
- **修复搜索框与文本输入抽屉被软键盘遮挡**：
  - 为 `.mx-sheet-layer` / `.mx-sheet` 接入 `--eff-kb-inset`，并对 `#searchSheet`、`#appPickerSheet` 与聚焦文本输入抽屉启用顶部安全区停靠，跨「萤律」APK 与全 Root 管理器 WebView 零遮挡。
- **修复 AMOLED 深色主题分类卡左侧亮青色缝**：
  - 为萤律青渐变激活分类卡与按钮统一补齐 `background-origin: border-box; background-clip: border-box; background-repeat: no-repeat;`，彻底消除透明边框下右侧高光回绕至左缘的细缝。
- **薄包装脚本权限自愈与明确诊断提示**：
  - `bin/menghua_tempo_webui.sh` 与 `bin/menghua_ace5pro_webui.sh` 增加 `bin/menghua_core` 缺失时的结构化 `CODE=core_missing`、非可执行时的自动 `chmod 0755` 自愈与 `CODE=core_not_executable`，并在前端 `ERR_MAP` 映射明确中文提示。

#### 优化

- **实时功率曲线前台常驻显示**：复用首页已有 `2.5s` 前台轮询，未插电停留在首页时亦可实时绘制放电功率曲线（纯放电段聚焦负功率区间不压扁，插拔线自动分新段不混轴，退后台仍严守 `0.00% CPU` 零唤醒）。
- **双语 GitHub Release 发行说明**：升级 `.github/workflows/release.yml` 自动生成的 Release 标题、KMI 矩阵标题与兼容/回退脚注为英文优先双语格式。

---

## V3.5.0

`versionCode=30500`（联动「萤律」APK 外壳 **`V2.5.3` / `versionCode=20503`**）

> **品牌焕新与多机型里程碑**：原「梦华 Ace 5 Pro 工具箱」正式升级为 **「梦华萤律 · Menghua Tempo」**（模块 `id=menghua_tempo`、发布包 `menghua-tempo-<版本>.zip`），配套桌面应用升级为 **「萤律」**（`com.menghua.tempo`、发布包 `menghua-tempo-<版本>.apk`）。旧版用户直接刷入新版模块 ZIP 即可自动无损搬迁全部配置、应用规则、充电日志与自定义壁纸，并自动清理旧模块目录与旧桌面壳。

### 新增

- **「梦华萤律（Menghua Tempo）」全套品牌焕新与跨旧版无损自动搬家**：
  - 模块 ID、配置与侧载路径全面升级为 `menghua_tempo` / `menghua_tempo.conf` / `logs/menghua_tempo.log` / `/metadata/*/ksu/preinit/menghua_tempo`，仓库升级为 `Menghua-ovo/menghua-tempo`（保留原仓库地址永久 `HTTP 301` 跳转），发布附件统一为无单机型后缀的 `menghua-tempo-<版本>.zip` 与 `menghua-tempo-<版本>.apk`（保持 `apk/menghua.jks` 签名密钥、内核模块名 `cvchg` 与 `MHT1` 分享码兼容不变）；
  - 全新设计 **「萤翼」自适应分层图标（`1B`）**（桌面 Adaptive 前景/背景分层矢量 + 通知栏/快捷磁贴单色剪影矢量）与 **「萤律青」** 专属高对比主题色（完整保留 MIUIX / Material 3 双设计语言及浅色 / 深色 / 纯黑 AMOLED 自由切换）；
  - `customize.sh` 升级幂等三源自动搬家链（`menghua_tempo` → `menghua_ace5pro` → `PKR110-menghuaovo`），覆盖刷入自动继承旧配置、触控/前台充电规则、冲突裁决、历史 CSV 与双自定义壁纸，自动禁用/移除旧模块目录并清理旧 `preinit` 挂载点，同时在迁移完成后自动执行 `pm uninstall com.menghua.ace5pro` 移除旧桌面壳防双图标并存；新「萤律」App 首次启动自动从主模块回读继承旧壳通知与磁贴偏好。
- **全量同步上游 `op13-cvchg v2.6.0-beta.1` 内核层（5-KMI 矩阵）与欧加 54+ 机型分级适配**：
  - **5-KMI `cvchg.ko`（`ko_abi=10`）并行编译矩阵**：1:1 同步上游 `src/cvchg.c` 安全加固（`kCFI` 探针校验、热温区滞回防抖、`snprintf` 边界安全），CI 扩展产出 3 个主力 KMI（`6.6-android15-8-4k`、`6.12-android16-6-4k`、`6.12-android16-5-4k`）与 2 个实验 KMI（`6.1-android14-11-4k`、`6.18-android17-5-4k`）共 5 套 `bin/ko/<kmi>.ko`，全部通过 11 符号白名单、扩展 MODVERSIONS `__version_ext_crcs` 全非零 CRC、`this_module` 布局与参数门禁；
  - **一加 Ace 5 Pro（`PKR110`）旗舰深度定制 + 其他欧加 `oplus_chg` 机型运行时自动标定**：`PKR110` 100% 保持现有全套深度调校分支；其余一加 / OPPO / 真我机型（ColorOS / RealmeUI Android 14–17）引入零静态表运行时 `sysfs + Device Tree` 自动标定（自动探测单/双电芯拓扑、满充电压、电流上限与温控节点，动态设置 `SETPOINT` 与协议安全边界）；
  - **独立功能分级放开与高危驱动物理硬锁**：对全系欧加直接放开 `touchHidlTest` 全局/按应用触控采样率、媒体音量阶数、`SurfaceFlinger` 动态高刷恢复、1% 防超级省电、原厂内核 ZRAM 容量与算法、以及探测型电池解容 / 真健康透视 / 固定 9V PD 提速；**内置双变体 `LZ4KDS + SDDC` ZRAM `.ko` `preinit` 侧载**与 **`24811` 静态 TP 防断触 XML** 物理死锁 `PKR110` 机型与内核 CRC，外机自动跳过并在前端优雅收敛为原厂 ZRAM 视图。
- **WebUI 可扩展 Schema 注册表底座与全站 `5+20` 页 / `18` 弹层全景重构**：
  - 建立 `webroot-src/js/registry.js` 单一 Schema 注册表（声明式纳管 5 主页 + 20 二级页、控件分组、中英拼音搜索词、简洁/专家可见度与 `deviceScope` 设备作用域）及统一设计令牌，打通 `320px × 130%` 系统大字号零破版几何门禁；
  - **状态首页四层动线与独立第 20 二级页「电池详情」**：重塑「实时主区 → 曲线与限流选票结论 → 6 宫格功能落地总览 → 电池核心与充电/温控遥测」四层阅读动线，覆盖 8 大标准状态情境（含到量暂停恢复电量计算、高温交还、拔线曲线冻结与保护失读兜底），将原顶栏紧邻刷新的高危重启键移入维护区防误触；原电池数据弹层正式升格为独立推入式二级页 `overview:battery_detail`（三段式呈现健康结论、未补偿容量/双电芯压差/循环扣压对照及历史充电 CSV 趋势），选票抽屉顶置一句话限流白话结论；
  - **全站效率中枢（简洁/专家双密度 · 全局秒搜 · 待处理中心 · 自定义首页）**：新增一键切换「简洁 / 专家」视图密度（隐藏底层参数不改生效配置）、全站关键词/拼音秒搜直达并高亮目标设置项、顶栏「待处理 N 项」聚合中心（0 项自动隐藏，支持非阻塞可重入忽略）、首页模块显隐排序自定义以及本地主题方案保存/切换；
  - 充电、功能、诊断、设置四大域及全部二级页、18 个底部弹层与 5 步首次向导全面统一交互反馈（设置变更即时反馈「已保存 · 立即生效 / 重拔生效 / 重启生效」、专家调参滑块配步进微调与一键恢复默认、外链跳转显式标注）。
- **「萤律」APK 外壳同步升级至 `V2.5.3`（`20503`）六大系统级专属能力**：
  - WebUI「设置 → 『萤律』App 桌面入口」支持**一键静默安装 / 升级 / 卸载桌面入口**；新增 **桌面 `2×2` 零耗电状态小组件**（`updatePeriodMillis=0` 仅随面板与插拔事件刷新）、**长按桌面图标 `App Shortcuts`**（`128-bit` Token 鉴权快捷切档与直达页）、**插电常驻通知双动态切档按钮 + 停充进度条 + 简洁/详细双态热切换**、**拔线一行静音快充小结通知**，以及纯 Android 原生 **`TempoShareProvider` 诊断包系统分享与本机应用真实彩色图标**；
  - 开启 Android 14+ 原生 **`OnBackInvokedCallback` / `OnBackAnimationCallback` 预测性返回桥接**（二级页与弹层侧滑微缩预览，首页顶层自动交还系统退回桌面缩小动画）；WebView 锁死 `setTextZoom(100)` 单次桥接 `hostFontScale` 防系统大字二次暴涨；`QuickTileService`（「萤律充电」快捷磁贴）新增防连点锁与总开关关闭提示。
- **「外观与主题」SukiSU 风格六宫格重构与萤律青全站流光视觉**：
  - 主题中心升级为 **`颜色 / 背景 / 首页卡片 / 交互手势 / 界面细节 / 主题方案`** 六分类图标宫格；默认启用「萤律青」（亮色流萤晴空翡翠金 × 深色琉璃宝蓝蝶翼）全站渐变体系，新增**四态动态流光电量环**、**小卡片底色风格开关**（`白底描边` 默认 / `沉浸融合`）及状态卡壁纸「经典分层毛玻璃 vs 沉浸海报暗角」隔离；
  - 新增 **交互与手势**（预测性返回手势、屏幕边缘横移返回手势、页面切换手势 `跨轴拦截 / 灵敏滑动 / 关闭`、**`75%–125%` 全局界面缩放滑条**）与 **无视主页警告** 开关。

### 修复与优化

- **修复 KMI 门禁与关闭充电总开关免打扰 4 项体验缺陷**：
  - **关闭充电接管总开关（`CHARGE_ENABLE=0`）100% 静默免打扰**：修复关闭充电接管后主页仍弹出内核钩子未加载、KMI 不匹配、限流归因或充电故障告警的问题；关闭充控后主页所有充电/KO 告警彻底静默（PPS 连接时不误标「55W 运行中」），其余独立功能按各自开关独立提示；
  - **非匹配 KMI / 用户态降级防刷屏与语义精准化**：`service.rs` 在无对应 `.ko` 时静默写入 `kmi_unsupported:<kmi>`，不再每次重入向日志刷 `WARN`；`status.rs` 细化 `KMI_MATCH_REASON`（`matched` / `unsupported_kmi` / `nonstandard_kmi` / `uname_proc_mismatch`），前端准确区分「当前内核暂无预编模块（已走用户态安全控流）」与「内核加载故障」，消除误导性红字报错；
  - **多芯等效电压口径澄清**：在电池与充电电压展示处明确标注单芯等效 mV 与双电芯串联包压换算口径，消除双芯机型读数疑惑。
- **亮屏高刷恢复抗干扰与共存加固**：新增外部独立高刷模块/LTPS 守护活跃检测与自动让渡（`skip:external_oc_daemon`，防止双端争抢 `SurfaceFlinger` 切档），以及屏下光学指纹局部高亮（LHBM）激发窗口有界避让（上限 `750 ms` 防常驻阳光屏卡死）与回读不符单次补踢机制，显著提升指纹秒解锁场景下的高刷切档成功率。
- **跨大版本 OTA 内置 LZ4KDS `preinit` 变体开机自愈与多机型全子系统脱敏采证升级**：
  - `zram_lz4kds.rs` / `service.rs` 新增开机陈旧 `preinit` `.ko` 自动比对与自愈（解决 ColorOS 16 升 17 遗留 `c16.ko` 引发早启 `Unknown symbol zs_lookup_class_index` 长期卡「待重启生效」问题，自动原子替换为 `c17.ko` 并刷新 `ksud initrc`；门禁不通过则 Fail-Closed 自动清理失效 `preinit/`）；
  - `bundle.rs` 导出脱敏诊断包升级单次 `dmesg` 双文件分流（新增保留开机早启前 200 行的 `dmesg_boot_compat.txt`，防尾部充电日志顶掉早启报错），补齐 `01_summary.txt` 多机型与 Root 字段、`zram_lz4kds.txt` 上游 `zsmalloc` 导出 CRC 与 `/metadata/*/ksu/preinit/*` 权限巡检、以及 `02_state/compat_probe.txt` 四大子系统只读兼容快照（全程 `redact_text()` 脱敏，零隐私包名泄露）。

### 兼容与升级

- **旧版无损升级**：原 `menghua_ace5pro`（`V3.3.0` 及更早版本）无需手动卸载，直接刷入 `menghua-tempo-V3.5.0.zip` 并重启即可自动完成配置、规则、历史记录、自定义壁纸迁移与旧桌面壳清理；重启后按提示安装新版「萤律」APK（`V2.5.3`）即可。
- **配置分享码兼容**：继续保持 `MHT1` 差量分享码双向兼容，之前导出的预设分享码可直接导入。
- **回退**：如需回退旧版 `V3.3.0`，请先在设置或诊断页备份配置，移除新模块后再刷入旧版包。

---

## V3.3.0

`versionCode=30300`（联动 APK 外壳 **`V2.5.2` / `versionCode=20502`**）

### 新增

- **冰川硅碳电池「去虚标真健康度体检」（纯只读 · 零后台轮询）**：
  - 新增独立只读模块 `src/rust/batt_health.rs`，开机按需解析 `/proc/device-tree/soc/oplus,mms_gauge/**/deep_spec,term_coeff` 大端三元组表（同时兼容 mV 与 µV 并落盘 `logs/.dt_term_coeff_cache` 跨刷新缓存，重启自动失效），优先直读 `/proc/oplus-votable/GAUGE_TERM_VOLTAGE/status` 真实生效截止电压，严格对齐内核整数补偿规则反推未补偿 **原始健康度（`Raw SOH`）** 与 **原始满充容量（`Raw FCC`）**；解容低于起算档（如 `2800 mV < 3000 mV`）时自动按零偏移处理，不误扣未虚标的真实健康度；
  - 新增双电芯独立电压及实时压差（`bcc_parms` 19 列校验提取列 6 / 列 11）、化学容量 `Qmax`（`battery_log` 量纲归一化）、原厂循环老化浮充扣压 `FV_DEC`（`/proc/charger/dec_cv_cc` 纯只读展示，绝不修改电压）以及历史充电 CSV 库仑积分容量 / 链路阻抗趋势（`ΔSOC ≥ 30%` 增量缓存）；
  - WebUI「电池核心 → 全部数据弹层（`#healthSheet`）」并列展示设计容量、表显与原始健康度/容量、化学容量 Qmax、双电芯电压差、原厂循环扣压与历史积分趋势，附带白话补偿原理解释。
- **固定档 `PD(6)` 9V 有线充电提速（`WIRED_ICL` + `WIRED_FCC` · 默认关闭可选）**：
  - 新增 `PD_WIRED_BOOST_ENABLE`（默认 `0`）、`PD_WIRED_ICL_MA`（`1000..=3000 mA`，默认 `2200`）与 `PD_WIRED_FCC_MA`（`1000..=4500 mA`，默认 `2200`）；
  - 仅在 `charge_type == PD(6)` 且 `VBUS ≥ 8000 mV`（施密特回差 `< 7500 mV` 退出，100% 规避 5V 电脑口/弱头拉死）、零 `.ko` 钩子介入下受控写入 `WIRED_ICL` / `WIRED_FCC`，完整接入速度型 PI 温控、亮屏/夜间/前台/自定义停充仲裁与 5 秒看门狗；拔线、切协议、掉回 5V、超温或关闭总开关时同拍 100% 释放；
  - WebUI「充电 → 协议开关与 55W PPS」新增「固定档 PD (9V) 有线提速」开关与可折叠电流微调区，首页协议胶囊、策略归因条与 APK 壳实时充电通知同步支持 `pd_boost` 相位。
- **核心控制节点与限流条「实时 Votable 选票透视抽屉（`mx-sheet`）」**：
  - 新增按需只读命令 `webui node_voters <NODE>`（20 节点白名单防路径穿越，含 `VOOC/PPS/UFCS_NOT_ALLOW` 原厂协议禁入票面，绝不参与后台常规轮询），精准解析 `/proc/oplus-votable/<NODE>/status` 聚合方式（Min/Max/Bool）、强制覆盖态（`DEBUG_FORCE_CLIENT`）与全部活跃选票；同步在 `nodes` / `snapshot` / 脱敏诊断包 `03_votable.txt` 只读补充 `*_NOT_ALLOW` 票面证据；
  - 前端内置 40+ 项欧加选票中文白话字典，支持在诊断页点击任一控制节点或首页限流条右侧「选票 ›」秒开 `mx-sheet` 抽屉，置顶高亮真正限制充电的「胜出选票（Winning Voter）」并支持一键复制选票快照发群排障。
- **Rust 主控模块化重构与 `epoll` 零周期唤醒事件驱动**：
  - 将原 4,000+ 行 `src/rust/webui.rs` 拆分为 `src/rust/webui/{mod,status,conf,csv,ops}.rs` 五子模块，并将电池解容 / DDRC 事务守卫收口为独立 `src/rust/uv_unlock.rs`，CLI 接口与行为 100% 零回归；
  - 新增 `src/rust/event_wait.rs` 统一单 `epoll` 等待循环（`NETLINK_KOBJECT_UEVENT` + `inotify` 监控配置目录 + 异步信号安全 `self-pipe`），消除待机期间 200ms `try_wait` 子进程与 3 秒周期轮询，达成真正待机 0 周期唤醒；未插电改配置或切换 `CHARGE_ENABLE` 秒级热响应，异常环境自动回落 legacy 路径。
- **APK 外壳同步升级至 `V2.5.2`（`20502`）**：
  - 开启 Edge-to-Edge 真沉浸透明状态栏与手势导航栏（`setDecorFitsSystemWindows(false)` / `setNavigationBarContrastEnforced(false)`），`syncSystemBars` 恒透明仅动态切换系统栏图标明暗色，修复 `updateInsets()` 物理像素按 `density` 转 CSS px 换算，彻底消除自定义壁纸顶部实心灰白条断层；
  - `MainActivity` 返回键优先走统一顶层栈 `__menghuaHandleBack()` 并修正 DOM 兜底层级顺序（顶层确认框优先于底层会话详情），回前台自动同步通知开关状态；`ChargingNotifyService` 补齐 `pd_boost` 实时通知相位并统一插电净放电负号展示口径。

### 修复与优化

- **修复分时段 / 夜间慢充起止时间（`NIGHT_START_HM` / `NIGHT_END_HM`）报「无效的参数格式」Bug**：修复前端 `applyConfPairs` 防注入白名单正则漏放行半角冒号 `:` 导致合法 `HH:MM`（如 `03:00`）被拦截回滚的问题；同时新增 `normalizeHmInput` 智能归一化，支持手机九宫格纯数字键盘直接输入 `0300`、`300`、`3:00`、全角 `03：00` 或 `03.00` 自动格式化为标准 `HH:MM` 并保存。
- **WebUI 壁纸首屏零白雾滚动感知顶栏**：页面位于顶部（`scrollTop ≤ 8px`）时 `.topbar` 保持 100% 完全透明，还原自定义壁纸通透色彩；向下滚动（`html.is-scrolled`）时才通过 `.topbar::before` 与 `mask-image` 羽化渐显柔和毛玻璃护底，消除首屏顶部白雾与硬切边。
- **进程治理与解容协同加固**：适配内联 `epoll` 等待态（`wait_pid == svc_pid`），修复 `CHARGE_ENABLE 1→0`、冲突域重置与 `kill_module_procs` 的守护进程保护与等待判定，防止误杀守护本体或白等 3 秒超时。
- **状态文案去歧义与协议枚举补齐**：将 `CTL_PHASE=unsupported` / `no_cap` 文案由「协议旁路 / 功率未知旁路」修正为「原厂供电 (未接管) / 功率未识别 (未接管)」，消除与 ColorOS 系统旁路供电（PLC）的撞词误导；按 `oplus_chg_v2.ko` `enum oplus_chg_usb_type` 修正并补全 `PROTO_MAP`（含 `DCP 5V` / `USB CDP` / `ACA` / `Type-C` / `PD` / `QC 2.0` / `QC 3.0` / `VOOC` 等完整 0–15 枚举）。
- **发版前全链路综合加固（安全、UI、安装与防损）**：固定档 PD 提速补齐 `WIRED_ICL` / `WIRED_FCC` 原厂安全选票三分类门控、满充（100% SOC）让渡、非 Active 相位过压熔断及双节点写入失败原子回滚；修复 `conf_lock` 同进程重入死锁、解容热同步失败自动回滚不落盘、CSV 读异常跳过防误删、ZRAM swap 真实挂载判定与重建失败自动回滚、卸载按本模块托管标记保护第三方 ZRAM/触控、以及降级安装器 `update-binary` 防原地覆写老配置；修复 WebUI 触控规则选应用回填与删除穿透、深色/Material 3 输入框与壁纸顶栏 `.prog-blur` 开关、Hero 背景图策略条提层、电池健康实际补偿差额与封顶区间展示、选票抽屉多票并列胜出、无障碍与返回栈兜底，并补齐 APK `V2.5.2` 回前台通知状态同步、返回键顶层确认框优先、净放电方向一致与 `action.sh` 全协议映射。

### 兼容与升级

- 覆盖升级自动保留全部配置、规则、日志与自定义壁纸，新增配置项 `PD_WIRED_BOOST_ENABLE` 默认关闭（`0`），既有充电体验零破坏。
- **内核底座不变**：`src/cvchg.c` 维持 `ko_abi=10`，内置双变体 LZ4KDS ZRAM 驱动与七重门禁保持不变。
- **APK 壳联动更新**：升级至 `V2.5.2`（`20502`），建议覆盖安装以启用自定义壁纸 Edge-to-Edge 真沉浸透明状态栏、嵌套弹层返回键修复与 `pd_boost`/净放电实时通知。
- **回退**：管理器内刷回 `V3.2.0` ZIP（保留配置与日志）→ 重启即可。

---

## V3.2.0

`versionCode=30200`（联动 APK 外壳 **`V2.5.0` / `versionCode=20500`**）

### 新增

- **五页分级导航与全站 19 个推入式二级详情页**：底部导航升级为「状态 / 充电 / 功能 / 诊断 / 设置」五页，充电、功能页按领域清晰分组，专家模式全部 7 项调参统一可折叠展开；诊断页顶部直接铺开「充电会话曲线」并支持迷你预览直达多维交互分析，日志/诊断包与服务维护重置合并至同一排障二级页；每页顶部自带可折叠「💡 如何设置」白话指引卡，支持系统/手势返回栈与顶部标题栏联动，彻底消除单页长滚动与配置杂乱感。
- **独立「外观与主题」中心（保留 MIUIX / Material 3 双设计语言）**：
  - 新增顶部迷你手机实时预览 + 3 分类胶囊（颜色与风格 / 全局壁纸 / 首页状态卡）；
  - 新增自定义全局壁纸与首页状态卡独立背景图（双图槽原子落盘至 `webroot/`，严守格式魔数与 `≤768 KiB` 体积红线，覆盖升级自动保留）；
  - 新增交互式按比例 Canvas 图片裁剪弹窗（单指拖动、双指捏合与缩放滑条，防黑边）；
  - 新增**「使用系统桌面壁纸」**一键导入（只读探测系统静态壁纸或动态壁纸静帧回退，经 Canvas 裁剪压缩落盘后自动清理暂存文件）；
  - 新增纯黑 AMOLED 深色背景、渐进式顶栏模糊护底、高对比度文字（壁纸可读增强，默认关闭按需开启）、卡片不透明度/磨砂毛玻璃开关与状态卡经典/沉浸模式，并同步重构全局圆角（20–22px 外卡 / 14px 内格）与同心圆对齐的 30px 粗轨道胶囊滑条。
- **ZRAM & LZ4KDS 单开关算法驱动一体化 + ColorOS 15 / 16 / 17 全系官包适配**：
  - 移除易混淆的双开关，开启 ZRAM 并选择 `lz4kds` / `lz4kd` 自动写入并同步 KSU `preinit/`，切换原厂算法或关闭总开关时自动清理还原原厂；全算法常驻展示压缩比与已用内存，并内置「压缩算法优劣与选取建议」折叠指南；
  - CI 同树双变体独立编译 `C17`（`6.6.118+`，绑定 `zs_lookup_class_index_oplus`）与 `C16/C15`（`6.6.89`，基于 `pkr110_6689.symvers` 绑定 `zs_lookup_class_index`）两套独立导入/导出符号 CRC 变体 KO（均过 7 重 ELF/CRC 门禁与 `__versions` 符号隔离断言，并经 ColorOS 16 真机实测验证），运行期与覆盖升级时由零依赖只读 ELF64 解析器（`ko_elf.rs`）按机内 `/vendor_dlkm/lib/modules/` 下游模块真实符号 CRC 自动选包，未知/冲突一律 Fail-Closed 拦截并回滚配置同时给出中文原因，脱敏诊断包新增 `ko_variant_probe`。
- **新版「状态」主页高可读平铺与「设置」解耦**：
  - 顶部升级为与下方卡片内容边界对齐的刷新 + 二次确认快捷重启双按钮；Hero 卡片右侧融合为 SVG 环形跑道电量与运行状态复合徽章，内嵌单排状态标签、紧凑实时功率曲线、全码可跳转限流归因条与**单行左右紧凑 4 格核心遥测**（释放首屏空间，完整露出「功能落地总览」）；
  - 下方平铺 2 列「功能落地总览」、4 格「电池核心」（保护板温度、健康度、循环次数、截止电压）、对称 2×2「充电通道」（母线电压、适配器功率、动态上限、亮屏上限）与 2×2「智能温控」，全站数据子卡统一升级为加粗数值 + 同源微边框，彻底消除扩展折叠嵌套与重复项；
  - 设置页将「检查更新」解耦为独立二级页（`settings:update`），首页直接平铺「关于模块」「关联生态项目」「共创者与鸣谢」三张清爽卡片（统一「复制」「打开/加群」双圆角药丸按钮，集成 Project MHT QQ 群、酷安主页、GitHub 与关联生态仓）；全站界面标签同步去除内部英文变量名，55W PPS 合并为统一直观状态。
- **全新 5 步首次引导向导（无倒计时）**：取消旧版 15 秒自动跳步倒计时，升级为「本机环境自检 → 风险与安全红线兜底 → 充电体系起步 → 系统增强起步 → 外观与社区反馈」5 步引导。
- **充电接管总开关与管理器一键「操作」入口**：
  - 新增「充电接管总开关」（`CHARGE_ENABLE`）：关闭时立即停止控充循环、清零全部强控/温控/钩子并卸载 `cvchg.ko` 交还原厂，同时保留 ZRAM、触控、音量、电池解容等系统增强独立运行；
  - 新增管理器卡片「操作」按钮脚本 `action.sh`：一键输出模块版本、充电协议/相位/功率、运行模式与 ZRAM 实时体检，并自动拉起或通过 `install_apk` 流式安装内置 APK；
  - 诊断快照（`snapshot`）补齐邮箱/序列号/隐私标识全面脱敏，脱敏诊断包同步纳入 `app_charge_rules.conf` 与 `VOOC_CURR`/`WIRED_FCC` 投票器快照。
- **冲突治理引擎升级（安装期避让 + 闭源 ELF 深扫 + WebUI 二选一裁决）**：
  - 首次安装期自动识别充电、壳温伪造、ZRAM/LZ4KDS、触控、解容、媒体音量六大冲突域并仅关闭本模块对应功能（外部模块文件零触碰）；覆盖升级尊重已有配置与历史裁决记录，不反复强拍开关；
  - 运行期 `webui conflicts` 支持 `modules` + `modules_update` 双根合并与禁用态继承、词边界精准防误报、纯静态 UI Overlay 豁免及闭源 ELF 二进制硬件节点探测，结果自动附带进脱敏诊断包 `02_state/conflicts.txt`；
  - WebUI 诊断页新增一键二选一裁决：「标记卸载该模块并启用本功能」（仅写双根 `disable`+`remove`，绝不 `rm -rf`，重启由管理器正规卸载）或「保留该模块（停用本模块冲突项）」（立即热释放并记录裁决）。
- **APK 外壳升级至 `V2.5.0`（`20500`）**：
  - 新增 `values-night/themes.xml` 原生夜间启动主题防冷启动白闪，以及 WebUI 主题变化实时联动系统状态栏/导航栏明暗图标（`syncSystemBars`）；
  - 补齐插拔电 Root 唤醒自动续启实时充电通知服务（`BootReceiver` / `ChargingNotifyService` 全相位文案对齐）、短生命周期 `su` 多路径回退与 5 秒超时防阻塞；
  - 实现 `WebChromeClient.onShowFileChooser` 文件选择器（支持选图与 `<input type="file">`）、物理/手势返回键联动 WebUI 弹层与二级页退出，以及自定义壁纸/状态卡背景/系统桌面壁纸暂存图的运行期免重启热同步。

### 修复与优化

- **温度红线、预设与解容低压守卫收口**：
  - 高温退回/满充钩子温度红线全链路统一为 `49.5°C`（恢复门槛上限 `49.4°C`），分享码校验与 WebUI 表单同步对齐；
  - 4 档一键预设统一覆盖 10 个核心字段（含 `UFCS_CAP_MAX`、`SVOOC_CAP_MAX`、亮屏上限等），开箱默认配置即精准命中「日常均衡」；
  - 电池解容新增写盘前 `50 mV` 低压防掉电事务校验（实测单芯电压不足时拒绝关闭或抬高关机/截止门槛且绝不改写磁盘，支持用户二次确认强制执行且 `UV_FORCE` 不落盘），并修复单芯/双芯包压判别边界。
- **开机插线协议冲突防跌落 5V 涓流守卫**：修复关机充电开机或带电重启时，服务启动瞬间对当前已握手协议强写禁用导致快充直接跌落 5V 涓流死锁的问题；开机在线冲突时本轮暂缓禁用当前协议、拔线后立即补写完整协议禁用配置。
- **状态归因与全站显示终审精修**：修复 SuperVOOC 接管中限流条误报「由原厂控充（模块不接管）」、补齐自定义停充 / 应用旁路 / 低温 / 掉压熔断限流归因及跑道相位映射、去除亮屏归因裸 voter 名并修复点击跳转；修复 Hero 四胶囊窄屏截断、Material 壁纸下电量胶囊轨遮黑、总开关关闭时误报安全降级与本次协议预设冲突横幅漏检，统一清理残留裸英文配置键名。
- **ZRAM 回切原厂算法修复**：修复 `NODEGRADE=Y` 场景下从内置 `lz4kds` 切回原厂算法（如 `lz4`）时配置键被旧逻辑覆写回 `lz4kds` 的问题，完成 2 次冷启动实机闭环验证。
- **默认配置体验优化**：默认开启亮屏快充且默认亮屏上限调整为 `8000 mA`（8A），默认开启 55W PPS 自动适配。
- **壁纸态全量可读性打磨**：修复滑条圆球与进度条错位、壁纸态选中胶囊与状态胶囊被盖淡、极透壁纸下顶栏与次要文案对比度偏弱以及设置页「维护与重置」实时服务状态键名读取问题，完成 MIUIX / Material 3 × 浅 / 深 / 纯黑 AMOLED 全态真机核验。

### 兼容与升级

- 覆盖升级自动保留 `menghua_ace5pro.conf`、`touch_rules.conf`、`app_charge_rules.conf`、`logs/`（含 `conflict_decisions.conf`）以及已设置的 `webroot/custom_wallpaper.jpg` / `webroot/custom_hero_bg.jpg`。
- **内核底座与 LZ4KDS 变体**：`src/cvchg.c` 维持 `ko_abi=10`（七钩子 + 双金丝雀）零改动；`src/zram_lz4kds/` 新增 `pkr110_6689.symvers` 与 `pkr110_exports_6689.json`（ColorOS 15/16 导入/导出 CRC 基线），CI 产出 C17 / C16 双变体 KO 由运行期按本机下游模块 CRC 自动路由。
- **APK 壳联动更新**：升级至 `V2.5.0`（`20500`），建议通过内置更新、`action.sh` 或 Release 资产覆盖安装以启用夜间防白闪、系统栏明暗联动、选图裁剪、系统壁纸热同步与二级页返回键联动。
- **回退**：管理器内刷回 `V3.1.0` ZIP（保留配置与日志）→ 重启即可。

---

## V3.1.0

`versionCode=30100`

### 新增

- **零侵入内置 LZ4KDS 内核侧载（默认关闭按需开启）**：同树 CI 纯源码编译 `oplus_bsp_hybridswap_zram.ko`（对齐 PKR110 27 项导出符号 CRC 并过七重门禁），驻留 `lib/zram/`、安装包根目录绝不含 `preinit/`；WebUI 提供一键启停开关与 6 项软门禁校验（标准 KSU、KMI、`arm64` 4K 页、原厂 `zsmalloc`、`/metadata` 剩余空间、无活跃外部互斥模块），启用写入 `$MODDIR/preinit/` 并自动 `ksud initrc refresh`，关闭/卸载彻底清理还原原厂 ZRAM；卡片实时展示 `mm_stat` 压缩比、`sddc_stat` 省内存明细、自检码（`codec`/`io`）与下游 3 模块健康状态；检测到外部独立 `lz4kds` 模块活跃时自动让渡并拦截双加载。
- **自定义停充阈值 + PLC 旁路让渡 + 「本次临时充满 100%」**：支持 70–95% 停充目标与 1–10% 回差防抖，优先让渡系统 PLC 旁路供电，受限时走 `mmi_charging_enable=0` 安全停充（绝不触碰 `CHG_DISABLE` 锁存）；提供运行态「本次临时充满 100%」快捷覆盖，不改持久化配置，拔线防抖 ≥4 秒或重启后自动清除。
- **分时段 / 夜间慢充调度**：支持同日及跨午夜窗口（`HH:MM` 左闭右开）、独立夜间温控目标与附加电流封顶（单向保守钳制），内置时区锁 Fail-Safe（时区未锁定时绝不按 UTC 0 误触发）。
- **前台应用联动充电策略**：复用现有 `touch --loop` 通道识别前台包名（含关闭触控采样率优化时的按需低频刷新，零新增常驻进程）；支持按应用配置 `default` / `gentle` / `cap` / `bypass` 档位与低电量防关机底线，切回桌面、息屏或停服 100% 原子恢复充电。
- **本次协议互斥单选预设**：WebUI 支持 `mx-sheet` 一键切换「自动 / 仅 UFCS / 仅 PPS / 仅 SuperVOOC」，仅写运行态覆盖与协议禁用节点、绝不污染 `menghua_ace5pro.conf`，拔线防抖 ≥4 秒自动清除并还原配置。
- **多协议握手档案与链路阻抗采集（`adv_info`）**：安全只读采集适配器协议类型、PDO/APDO/SuperVOOC 档位、线材 E-Marker 与链路阻抗字段，接入诊断页实时卡片与脱敏诊断包 `02_state/adv_info.txt`。
- **状态页策略归因条（Reason Pill）**：统一呈现自定义停充、临时充满、夜间慢充、前台联动与协议互斥的实时生效归因。

### 修复与优化

- **覆盖迁移脚本修复**：修复 `customize.sh` 迁移 `APP_CHARGE_BYPASS_MIN_SOC` 时 `printf` 漏转义 `%` 导致 `mksh` 报错并截断配置尾行的问题。
- **WebUI 布局与可读性打磨**：重构 ZRAM 卡片层次与 `sddc_stat` 指标网格（下游依赖模块改宽行按词换行不再腰斩英文标识）；优化 `.back-top` 返回顶部悬浮球避让逻辑与静止淡出效果，避免遮挡卡片徽章与底部提示文案；精简顶栏告警条并同步实验性开关与分享码隔离规则。
- **脱敏诊断包补强**：`02_state/` 新增 `zram_lz4kds.txt`（`mm_stat`/`sddc_stat`/参数/下游模块）与 `adv_info.txt`。

### 兼容与升级

- 覆盖升级保留 `menghua_ace5pro.conf` 与 `logs/`，已启用的内置 LZ4KDS `preinit/` 会在覆盖升级时自动刷新。
- **内核钩子不变**：`src/cvchg.c` 维持 `ko_abi=10`（七钩子 + 双金丝雀），无新增内核符号依赖。
- **APK 壳版本不变**：仍为 `V2.4.2`（`20402`），已安装壳无需重装。
- **回退**：管理器内刷回 `V3.0.1` ZIP（保留配置与日志）→ 重启；若启用了内置 LZ4KDS，可先在 WebUI 关闭或直接卸载模块即可 100% 还原原厂 ZRAM。

---

## V3.0.1

`versionCode=30001`

### 新增

- **免改 DTBO 5A PPS（`ko_abi=10` · 默认关闭可选）**：内核钩子升级至 `ko_abi=10`，集成上游 Hook G（`pps_unlock_55w`）与 `svooc_canary` / `warm` 邻域金丝雀保护；原厂 3A DTBO 设备可在配置页按需开启（系统通知可能仍显示 33W，以实际功率为准），拔线或关闭后原子归位原厂值；已刷修改版 5A DTBO 的设备自动识别并灰化该入口，保持零干扰。
- **亮屏/解锁自动恢复超频刷新率（默认关闭可选）**：动态解析系统实际支持的刷新率模式表，同时兼容 DTBO 超频与 KO 模块超频；支持多级阶梯跳板逐级爬升、自定义目标档/跳板档/触发时机/防指纹干扰延迟与冷却间隔；覆盖息屏直按屏下指纹秒解锁场景防漏触发；WebUI 提供「立即重踢测试」与「刷新档位」。
- **第三方 `lz4kds` ZRAM 识别与友好共存**：纯用户态精准检测独立 `lz4kds` 模块与算法（不误报原厂 `lz4kd`）；内核具备 `lz4kds` 算法时 WebUI 弹层可直接识别选用，检测到独立模块活跃时开机与保存配置均自动安全让渡并跳过双重建，首页与卡片给出明确共存提示。
- **WebUI 自绘弹层与状态补强**：全站可见原生 `<select>` 统一替换为自绘 `mx-sheet` 底部单选弹层（适配 MIUIX 悬浮卡片与 Material 3 贴底圆角浅深色、返回键关闭与防滚动穿透）；补齐 `waiting_hv`（5V 原厂涓流未升压）、电池真实满充容量（FCC）与循环/深放计数、解容原厂实时档与低电压保护原因、诊断页内核错误与 `SVOOC` 金丝雀熔断醒目告警。
- **解容保护与原厂尾段曲线**：解容新增 50mV 低电压防关机拦截、原厂实时电压档读取及第三方 `uvctl` 冲突自动让渡；充电曲线新增原厂尾段（`stock_tail`）CSV 记录支持。

### 修复与优化

- **临时 Root 刷入兼容**：安装脚本新增三层探测与自包含兜底逻辑，修复临时 Root 环境下刷入失败的问题（日常常驻仍推荐 KernelSU / Magisk）。
- **充电控流与内核加载加固**：补强 UFCS 基础投票上限保护与温控节流隔离；新增内核模块加载失败错误分类与校验加固，清理历史旧版 `.ko` 残留。
- **文案与分享码隔离**：清理首页、配置与诊断页全部 V2.x 遗留文案（WARM 温区统一为 `44.0°C → 49.5°C`、SVOOC 不再误标不接管）；将免改 DTBO 5A PPS 与刷新率恢复等实验开关隔离出分享码与场景预设。

### 兼容与升级

- 覆盖升级保留 `menghua_ace5pro.conf` 与 `logs/`，无破坏性配置变更。
- **APK 壳版本不变**：仍为 `V2.4.2`（`20402`），已安装壳无需重装。
- **DTBO 无需重刷**：已刷 5A PPS / 7A UFCS / 刷新率超频修改版 DTBO 的机器可直接覆盖升级；公版 UFCS 7A 与刷新率超频档位注入仍需配合修改版 DTBO。
- **回退**：管理器内刷回 `V3.0.0` ZIP（保留配置与日志）→ 重启；或卸载模块恢复原厂。

---

## V3.0.0

`versionCode=30000`

### 新增

- **Rust 静态主控 `menghua_core`**：纯 `std`、零外部 crate，编译为 `aarch64-unknown-linux-musl` 静态二进制（无 `PT_INTERP`），替代 V2.x Shell 主控；`service.sh` / `post-fs-data.sh` / `uninstall.sh` 改为薄包装，旧 Shell 归档进 `src/legacy-shell-v242/`，不再随包发布。
- **内核钩子 `ko_abi=7`**：`src/cvchg.c` 由 CI 在 GKI 6.6 树上以 LLVM/kCFI + PAC/SCS 编译为 `bin/ko/6.6-android15-8-4k.ko`，并过 ELF/ABI/CRC 门禁；新增 `svooc_full_hook` / `svooc_warm_hook` 与 `puc_stat` / `warm_stat` / `pdo_stat` / `svooc_stat` / `full_stat` / `tfg_stat` 遥测；KMI 交叉核验（`/proc/version` 与 `uname -r`）与 SuSFS 伪装 fail-closed 降级。
- **开机 DTBO 能力自动检测**：读取设备树判定 5A PPS 与公版 UFCS 7A 能力、激活面板刷新率，写入 `logs/.dtbo_caps`；同系统版本/内核下静默刷新 `logs/.ota_baseline`，不误报；`POLICY_PPS_CAP_MAX` 随能力在 5000 / 3000 mA 之间自动取值；节点缺失记 `unknown`，不误写 0。
- **诊断包双出口**：`menghua_ace5pro_webui.sh diag_bundle`（WebUI 后端）与 `menghua_core bundle`（CLI）共用同一导出实现；统一脱敏序列号 / 15–17 位数字 / MAC / 密钥键 / 邮箱；新增 `02_state/probe.txt`，`manifest.txt` 的 `files=` 与归档实际文件数一致，`06_csv/` 纳入最近非空会话。
- **WebUI 前端工程化**：`webroot-src/` 模块化 + bun 确定性构建 + `selftest.mjs` 离线自测；状态页补齐 V3.0 运行态键（`TOUCH_OVERLAY_STATE`、`DTBO_*`、`PROBE_*` 等）与诊断页 / 配置页接线；4 档场景预设与分享码 `MHT1:` 兼容升级；前端零 `innerHTML`。

### 修复

- **诊断包中文乱码**：修复脱敏函数逐字节 `as char` 造成的 UTF-8 双重编码，配置与日志中文不再乱码、体积不再膨胀。
- **触控 XML overlay fail-closed**：改为显式 `chmod 0644` / `chown 0:0` / `chcon u:object_r:vendor_configs_file:s0` + `ls -Z` 回读校验，任一失败即不 `mount --bind` 并保留原厂 XML，移除 overlayfs 回退；新增 `.touch_overlay` 状态文件与 `TOUCH_OVERLAY_STATE` 状态键。
- **配置回归**：`THERMAL_TARGET` 越界改为边界钳制，不再把 500 重置为 450；`RAMP_COARSE_BELOW_PCT` 默认值改为 85。
- **进程与阶段状态键**：`SVC_PID` / `TOUCH_LOOP_PID` / `LOW_BATT_PID` 与 `ps` 对齐，`.touch_state` 写入 `pid=`。
- **CSV 双前缀兼容**：`cvchg-run-*` 与历史 `menghua_ace5pro-run-*` 均可列出 / 读取 / 删除 / 打包；空会话过滤，损坏的 `.csv.gz` 静默跳过。
- **主页卡片文案**：媒体音量副文本精简，避免双列窄卡片被省略号截断；充电降级后缀缩短；DTBO 卡片统一为 `已解锁 · 5A` / `已解锁 · 7A`。

### 兼容与升级

- 覆盖升级保留 `menghua_ace5pro.conf` 与 `logs/`；旧键 `CAP_MAX` 自动平滑映射至 `UFCS_CAP_MAX` 并保留原键，支持无损回退 V2.4.2；已废弃旧键如 `PPS_55W_ENABLE` 会被安全忽略，不影响启动。
- **APK 壳版本不变**：仍为 `V2.4.2`（`20402`），已安装壳无需更新；模块包内仍内置同一壳与 `apk/version=20402`。
- **DTBO 无需重刷**：V3.0.0 未改动 DTBO 阈值与阶梯；已刷 5A PPS / 7.5A UFCS DTBO 的机器首次开机会自动识别并显示已解锁。
- **回退**：管理器内刷回 V2.4.2 ZIP（保留 conf 与 logs）→ 重启；或卸载恢复原厂。

---

## V2.4.2

`versionCode=20402`

### 新增

- **一键脱敏诊断包**：后端新增 `webui.sh diag_bundle` 子命令（纯 `mksh` / Toybox 兼容），诊断页新增「导出脱敏诊断包」入口与只读结果区；一键归档摘要（`01_summary.txt`：机型、系统版本、内核、KMI、模块与 APK 壳版本、Root 方案）、`cmd_status` 快照与状态文件（`02_state/`）、votable 快照（`03_votable.txt`）、脱敏配置（`04_config/`）、最近日志末尾 300 行（`05_logs/`）与最近 2 份充电 CSV（`06_csv/`，单文件上限 512 KB，超限保留表头截断）至 `/sdcard/Download/menghua_diag_<时间戳>.tar.gz`；统一脱敏过滤器抹除序列号 / IMEI / MAC / Wi-Fi / 口令 / Token / Cookie / 邮箱，绝不打包 `.jks` 等密钥文件，临时目录 `trap` 确定性清理零残留。
- **APK 壳下拉快捷磁贴**：新增「梦华充电」快捷磁贴（`QuickTileService`），支持绑定亮屏快充开关或 4 档场景预设（日常均衡 / 极速快充 / 低温护电池 / 边玩边充，仅写入 9 个安全字段，不触碰高温退回阈值、FAILSAFE、过压保护与协议开关），锁屏态 `unlockAndRun` 解锁保护、长按直达主界面；磁贴状态与副标题实时反映当前配置。
- **APK 壳充电实时常驻通知**：新增低打扰常驻通知（`ChargingNotifyService` + `PowerConnectionReceiver`），显示 2S 实时包功率（W）、电池温度（℃）与充电阶段 / 限流归因；亮屏 4 秒、息屏 20 秒刷新，拔线自动销毁零常驻；通知内附「停止通知」快捷按钮。Android 14+ 后台插电受系统后台启动限制时不会崩溃，可将应用设为不受电池优化限制或打开一次应用触发。
- **WebChromeClient 与原生剪贴板**：APK 壳补齐 `WebChromeClient.onConsoleMessage`（按级别转发 logcat，Tag `MenghuaWebView`，格式 `sourceId:lineNumber message`）与原生 `ClipboardManager` 桥接 `readClipboardText()`（2048 字符上限、空 / 异常安全返回空串），修复分享码「读取剪贴板」按钮在壳内被拦截的问题；设置页新增「APK 壳集成」卡片（磁贴绑定选择 + 实时通知开关 + 权限回调），旧壳 / KSU WebUI 自动优雅降级为单行提示。

### 修复

- **分享码温度提示量纲**：温度越界报错由内部量纲 `300–500` 美化为可读温度 `30.0–50.0°C`（仅 `scale=10` 字段，校验区间与返回值结构不变）。
- **诊断页反馈**：脱敏诊断包导出成功展示导出路径与格式化体积；失败时映射 `out_dir_not_found` / `out_dir_not_writable` / `archive_failed` 等错误码为中文说明并附原始错误码。

### 升级与封版说明

- **APK 壳更新**：本版本同步更新 APK 壳至 `V2.4.2 (20402)`，沿用原包名 `com.menghua.ace5pro` 与签名证书（SHA-256 `c50117aa…`），可无缝覆盖安装；刷入模块重启后建议同步覆盖安装新版 APK 以启用快捷磁贴、充电实时通知与原生剪贴板。
- **兼容升级**：保留配置与日志，无破坏性配置变更。
- **封版**：**V2.4.2 为 V2.x Shell 架构线最终功能封版**，后续主线转向 V3.0 Rust 重构（V2.x 仅保留应急安全热修）。

---

## V2.4.1

`versionCode=20401`

### 新增

- **前端工程化**：`webroot/app.js` 拆分为 `webroot-src/` 下 12 个原生 ES 模块（零第三方依赖、零循环依赖），接入 `bun 1.4.5` 确定性构建（`bun run build`），CI 增加构建产物一致性校验（`git diff --exit-code -- webroot/app.js`）与模块 ZIP 白名单断言（禁止 `webroot-src/`、`package.json`、`bun.lock*`、`node_modules/` 入包）。
- **一键场景预设**：新增 4 档开箱即用预设（日常均衡 / 极速快充 / 低温护电池 / 边玩边充），每档精准写入 9 项安全调参字段（`THERMAL_TARGET`、`DERATE_FLOOR_MA`、`CAP_MAX`、`PPS_CAP_MAX`、`RAMP_COARSE_MA`、`RAMP_COARSE_BELOW_PCT`、`BRIGHT_SCREEN_CAP_ENABLE`、`BRIGHT_SCREEN_CAP_MAX`、`SCREEN_OFF_CAP_MAX`），不触碰高温退回阈值、FAILSAFE、过压保护与协议开关；确认弹窗展示变更摘要后一次性原子写入。
- **高级调参收敛**：底层 PID / 阈值 / 内核钩子 / 高压保护参数默认收纳进「高级调参（专家模式）」折叠区；预设徽标随实际配置自动匹配（如「当前：极速快充」），表单有未保存改动时显示「自定义 · 有未保存更改」。
- **配置分享码（MHT1:）**：采用语义代号 + 直读真值 + 差量导出格式（如 `MHT1:T45,C8000,P4000,B1,BM6000`），仅导出与默认值不同的字段；40 字段严格白名单、24 项高危/受限字段显式隔离；温度支持 0.1°C 精度直读，导出弹层附中文摘要（`中文名 (代号) = 值`），导入先展示差异预览（原值 → 新值 + 已忽略字段）再一次性原子写入，编辑输入框即失效旧解析结果。

### 修复

- **状态同步**：补齐 `webui.sh status` 缺失的 11 个 `CFG_*` 配置键（`RAMP_COARSE_MA`、`RAMP_COARSE_BELOW_PCT`、`FV_TARGET`、`KP/KI/KD`、`TERM_CURR/TERM_SOC/TERM_COUNT`、`GAUGE_RATE`、`VOTABLE_DIV`），修复预设徽标恒为「自定义」与高级调参回填默认值的问题；写入成功后立即刷新预设状态，无需等待轮询。
- **兼容升级**：保留配置与日志；本版本未改动 APK 壳源码，APK 壳保持 V2.3.6 / 20306，无需重复更新 APK；刷入模块重启后旧壳自动刷新新版 `webroot`。

---

## V2.4.0

`versionCode=20400`

### 新增

- **UI-1 实时限流归因**：充电主循环复用每拍已采集的状态变量输出 `LIMIT_CODE / LIMIT_LEVEL / LIMIT_TEXT / LIMIT_VOTER / LIMIT_VAL_MA`，状态页充电卡片底部新增「当前限流原因」与投票来源；区分恒压收流、模块 / 原厂温控、高温退回、PLC 旁路、过压 FAILSAFE、亮屏限流、DTBO 3A 封顶、关闭 5A、适配器能力、SuperVOOC 原厂控充、KO 纯用户态降级等；`screen_on` 点击直达亮屏快充设置，`dtbo_3a` 点击联动 DTBO 工具箱。
- **UI-2 OTA 自检联动**：开机只读检测 DTBO 能力（5A PPS / 公版 UFCS 7A / 刷新率 OC）并缓存到 `logs/.dtbo_caps`；记录 `logs/.ota_baseline`，检测到系统版本或内核变化时生成 `logs/.ota_alert` 并在总览页显示自检卡片；支持一键唤起 DTBO 工具箱补刷（Intent 单独附加 `2>&1` 捕获错误，未安装 / 失败回退 GitHub），以及「已知晓，忽略本次系统版本」写回当前基线。
- **实机兼容细节**：首次安装或升级无基线时只建基线、不误报 OTA；同版本 / 内核下重刷 DTBO 自动刷新基线；SuperVOOC（`chgtype=14`）保持原厂旁路提示；DTBO 检测优先 `/sys/firmware/devicetree/base` 并跳过 fixups / symbols 节点；DTBO 工具箱安装状态缓存 60 秒；votable 胜出客户端优先读取 `effective_client / effective_result`，缺失时回退解析 `status`（兼容 `effective=<客户端> ... v=<值>`）。
- **前端双风格**：限流归因条、OTA 自检卡片与 DTBO 能力卡片同时适配 MIUIX / Material 3 与亮暗主题；动态文本全部使用 `textContent` / DOM 创建。
- **兼容升级**：保留配置与日志；本版本未改动 APK 壳源码，APK 壳保持 V2.3.6 / 20306，无需重复更新 APK。

---

## V2.3.7

`versionCode=20307`

### 安全与防砖修复

- **亮屏快充安全闸门**：`WIRED_FCC` 接管严格位于 USB 在线、FAILSAFE 锁存、高温退回、PLC 旁路与满充终止之后；释放 / 高温 / 旁路路径强制 `force_active=0`。
- **FAILSAFE 锁存保护**：USB 在线且 `CHG_DISABLE` 已锁存时，异常退出与重启清理统一走 `keep_chg_disable`，不再误解锁；修复首次过压释放路径。
- **ZRAM 与看门狗**：ZRAM `disksize` 改用 `%sM` 写入，避免 32 位 mksh 溢出；看门狗改用 `/proc/uptime` 单调时钟，修复 10 位时间戳导致的失效与误报。
- **DTBO 与卸载安全**：DTBO 5A PPS 检测改为遍历节点并用 `od -tx1` 按大端解析，不再硬编码 `fragment@79`；卸载仅在模块接管过 ZRAM 时重置 zram0。
- **启动防重启循环**：KO 加载增加 `.ko_insmod_pending` 同系统版本守卫；`low_batt_hold_loop` 校验父进程存活并在实例检测中排除，避免孤儿循环锁死服务。
- **配置迁移与校验**：修复 `GAUGE_SHUTDOWN_VOLTAGE` / `SHUTDOWN_VOLTAGE` 旧键迁移断层；补全亮屏上限、触控自动切换等配置校验。

### 稳定性与兼容加固

- **防超级省电**：低电量伪装仅在未插电且 `≤2%` 时触发，修复插电时反复伪装 / 重置；电量节点非法时不按 0% 处理。
- **触控策略**：回桌面清空前台缓存；改用 `debug.tracing.screen_state` 判断息屏（含 DOZE / AOD）并暂停写寄存器；状态写入实际生效采样率；缓存时间戳改单调时钟并处理重启回退。
- **CSV 会话**：会话列表功率按 2S 双电芯乘 2；兼容 `.csv.gz`（`gzip -dc` / `zcat`），空或异常文件不破坏 KEY=VALUE 输出。
- **在线更新与 Shell 安全**：更新 URL 增加字符白名单与单引号转义；模块下载改到 `logs/.dl_*` 0700 私有目录；APK 安装改流式 `pm install`。
- **触控规则 / 名称**：规则与名称写入加锁、使用带 `$$` 临时文件、精确匹配键名并清理 `\r\n#`。
- **其他**：`read_adapter_imax` 截断非数字尾字符；恢复超级省电策略 XML 后执行 `restorecon` 并记录备份系统版本；解容 PID 校验防复用误杀。

### APK 壳与构建发布

- **ShellExecutor**：修复无尾换行或注释导致哨兵假死；移除全局 `2>&1` 避免污染 `stdout`；新增 su 可用性探针（10 秒授权等待）；`destroy()` 显式关闭流。
- **APK 壳**：生命周期保护、`https` 资源校验、webroot 缓存键纳入 `app.js` / `style.css` / `material.css`、返回键覆盖向导与 CSV 详情；`KsuBridge` 改为有界线程池；外链 `am start` 单独合并 `2>&1` 以正确回退浏览器。
- **构建与 CI**：`build.py` 签名密码改走 `env:KS_PASS`，缺失密钥默认失败（需显式 `--init-keystore`）；`release.yml` 在 push / PR 执行 validate（`mksh -n`、`node --check`、`update.json` 校验），私钥落 `runner.temp` 并清理，模块 ZIP 改为白名单打包与断言。
- **文档**：README 补充“刷入修改版 DTBO 后严禁回锁 Bootloader”红线警示与上游 `cvchg` 同名模块冲突说明；`power_policy.sh` 头部注释同步双仓口径。

---

## V2.3.6

`versionCode=20306`

### 新增

- **首次安装检测摘要**：`customize.sh` 在安装日志中输出机型、系统、内核与 KMI、Root 方案、KO 状态、dtbo 5A PPS、下载器、电池 SOH，并给出「全功能 / 用户态降级 / 不兼容」结论。
- **首次设置向导**：全新安装后首次打开 WebUI / APK 时进入分页向导（检测结果、壳子与解容、亮屏快充与触控、5A PPS 与防超级省电、媒体音量与 ZRAM），每页 15 秒倒计时，不选按默认继续；右上角可「跳过」（不写配置）；升级用户不弹。
- **APK 壳内置**：模块包内附带 `apk/menghua_ace5pro_toolbox.apk`，向导里可直接安装/更新壳子；设置页「其他设置 · 维护」新增「重新运行设置向导」。

### 变更

- **APK 壳版本独立**：新增 `apk/shell.prop`，APK 版本不再跟随模块版本；每个 Release 仍附带 APK 资产，但只有壳代码变化时才会提示「APK 可更新」。
  - 说明：APK 只是 WebView 外壳，界面与功能都在模块 `webroot` 里；模块更新会自动带上最新界面，壳子只在自身代码变化时才需要更新。
- **发布流程**：先构建 APK 再打包模块 ZIP（内置 APK），validate 增加 `apk/shell.prop` 检查。

---

## V2.3.5

`versionCode=20305`

### 修复

- **APK 更新后临时文件残留**：`pm install -r` 会结束当前应用进程，导致后续清理不执行；改为把清理放进同一条 root 命令，安装完成或失败后都会删除 `/data/local/tmp/menghua_dl_*`。

---

## V2.3.4

`versionCode=20304`

### 安全与可靠性

- **在线更新校验加严**：`update.json` 必须包含 64 位 SHA-256，缺失或格式不对直接拒绝更新；`zipUrl` / `apkUrl` 仅允许 `github.com`、`raw.githubusercontent.com`、`objects.githubusercontent.com`、`cdn.jsdelivr.net`；下载与安装结束（成功或失败）都会清理 `/data/local/tmp` 下的临时文件。
- **下载器与安装器兼容**：自动探测 `curl` → `busybox` → `/data/adb/ksu/bin/busybox` → `/data/adb/magisk/busybox`；`curl` 加 `--proto '=https' --proto-redir '=https' --max-redirs 5` 限制重定向；安装阶段同时支持 `/data/adb/magisk/magisk --install-module`。
- **APK 更新真正校验**：APK 更新改为由 root shell 下载并校验 SHA-256 后用 `pm install -r` 安装；更新区块显示 APK 的 SHA-256，点击可复制。
- **APK 壳**：root shell 每次调用使用随机哨兵，超时改用 `destroyForcibly` 并用 shell 代次避免旧超时线程误杀新 shell；移除未使用的 `execSync`；WebUI 资源按模块版本缓存，不再每次冷启动全量删拷；路径前缀校验补分隔符。

### 新增

- **下载进度与取消**：更新下载时显示已下载大小 / 总量与百分比，新增「取消」按钮；下载临时文件按代次命名，取消只清理本次下载的文件与进程。
- **更新说明正文预览**：设置页检查更新后会拉取 changelog 的 Markdown 文本并显示（不再只显示 URL），拉取带 10 秒超时。
- **APK 更新提示**：`update.json` 新增 `apkVersionCode` / `apkUrl` / `apkSha256`；模块已是最新但 APK 版本落后时也会显示「下载 APK」按钮。

### 变更

- **错误提示中文化**：下载失败、超时、校验失败、安装失败等错误统一映射为中文提示。
- **模块包瘦身**：ZIP 不再包含 `.mailmap`、`tools/`、`dtbo/README.md`；`banner_custom.jpg` 压缩（865 KB → 约 140 KB）。
- **发布自动化**：`update.json` 同步写入 `apkVersionCode` / `apkUrl` / `apkSha256` 与 `SHA256SUMS.txt`；APK 路径改用构建步骤输出；推送 main 增加重试；发布前校验 `changelog/<版本>.md` 存在。
- **APK 构建**：始终使用临时工作目录，不再改动仓库内的 `AndroidManifest.xml` / `res`；`KS_PASS` 改为必填环境变量，移除写死的默认密码。
- **文档修正**：README `TOUCH_RATE` 默认值改为 360；补充更新下载器依赖与信任边界说明；conf 去除重复注释并更新 dtbo / UFCS 说明；`dtbo/README.md` 失效章节引用修正；`apk/README.md` 同步随机哨兵与 webroot 缓存；移除旧 `RELEASE_NOTES_V2.0.0.md`。

---

## V2.3.3

`versionCode=20303`

> 相对 V2.3.0 的更新汇总（V2.3.1 为内部测试版、V2.3.2 已并入本版）。

### 新增

- **状态页卡片直达设置**：点击状态页磁贴或卡片（充电控制 / 触控优化 / 媒体音量 / ZRAM / 后台服务 / 充电 / 智能温控 / 电池「电压 截止/关机」）自动切到对应标签页，把目标设置卡片滚到屏幕垂直居中并闪烁提示。
- **诊断快照导出**：诊断页新增「导出快照」，把 module.prop、`uname`/KMI、ColorOS 版本、配置、状态、节点值、最近 400 行日志与状态文件打包为 `Download/梦华 Ace 5 Pro 工具箱/menghua_ace5pro-snapshot-*.tar.gz`。
- **运行模式显示**：诊断页「进程与内核钩子」新增「运行模式」，区分内核钩子 / 用户态降级 / FAILSAFE 锁存 / 看门狗熔断，并显示原因与保护触发次数。
- **看门狗熔断**：控制器 10 分钟内连续 3 次异常退出（非 0 / 非 42）时，自动清空强控、回退原厂并冷却 300 秒，日志记 `WATCHDOG_TRIP`。
- **解容建议**：按电量计健康度（SOH）在解容区块与电池弹窗给出关机电压参考，仅提示不写配置。

### 修复

- **返回键**：从充电详情 / 电池详情 / 会话选择 / 确认弹窗返回时，先关闭弹层，不再直接退出模块；无弹层时才退出。
- **更新日志显示**：`update.json` 的 `changelog` 改为指向简短的 Markdown 文件，KSU / Magisk 管理器不再显示 Release 页面 HTML。

### 变更

- **CI 校验**：发布前新增 validate job——`sh -n` 全部脚本、`node --check` 前端、版本号/tag/CHANGELOG 一致性、WebUI 资源与必需文件布局校验。
- **发布说明模板**：Release 正文固定追加「兼容与回退」（破坏性变更、需重新生成 DTBO、回退步骤、诊断方式）。
- **文档**：README 增加兼容性矩阵、仓库职责说明，更新版本引用。

---

## V2.3.0

`versionCode=20300`

### 变更（相对 V2.2.5）

- **设置页界面优化**：关于卡片内「当前版本」归位到信息列表；「检查更新」独立成区（左右留白、顶部分隔线、状态与按钮左右排布），说明文字弱化，错误状态标红；MIUIX / Material 3 双风格保持一致。
- **其他**：功能与 V2.2.5 一致（在线更新、update.json 自动维护等）。

---

## V2.2.5

`versionCode=20205`

### 新增（相对 V2.2.1）

- **在线更新**：`module.prop` 新增 `updateJson`，KernelSU / Magisk 管理器可直接检测更新；WebUI 与 APK 的「设置」页「检查更新」可查看新版本与更新说明，一键下载 Release ZIP，校验 SHA-256 后调用 `ksud module install` 安装，安装后提示重启。
- **update.json 自动维护**：release workflow 发布后自动生成并提交 `update.json`（version / versionCode / zipUrl / changelog / sha256）。

### 变更

- **设置页精简**：检查更新并入「关于」卡片；当前版本只显示在检查更新区块内，去掉关于卡片里重复的当前版本；关于说明里 dtbo 只放开 PPS 的旧文案修正。

### 修复

- **一键更新下载**：改为 root shell 后台 `curl`（回退 `busybox wget`）下载并写结果文件，前端轮询进度，避免 WebView 跨域拦截和 APK 的 25 秒 shell 超时打断。

---

## V2.2.1

`versionCode=20201`

### 变更（相对 V2.1.1）

- **内核模块（KO）跟进上游 cvchg v2.2.0**：`bin/menghua_ace5pro_power_policy.ko` 换为上游 `cvchg-universal-v2.2.0` 的 `6.6-android15-8-4k.ko`（GKI KMI `6.6-android15-8-4k`，vermagic `6.6.118-4k`）；新增跨代钩子指纹加固（WARM 扫描范围、ladder 多结构偏移、pdo 新等待循环、kprobe 前缀回退）。
- **加载闸门改为 GKI KMI 匹配**：`menghua_kmi_key()` 从 `uname -r` 解析 KMI，同 KMI 下 6.6.x 小版本 OTA 自动加载同一 KO；跨 KMI 或探针异常仍自动降级纯用户态控流（PPS≤4480、UFCS≤4500、温控≤43°C）。
- **防超级省电改版**：新增 `LOW_BATT_HOLD_MODE`（`native` 原生策略 / `dumpsys` 电量伪装，默认 `native`）；原生策略通过 `oplusdevicepolicy` 设置 `oplus_diable_super_power_saving_mode`，自动备份/恢复策略 XML，WebUI 提供「备份」「恢复原厂」，卸载恢复原厂。
- **解容默认行为调整**：默认只强制 `GAUGE/TARGET_SHUTDOWN_VOLTAGE`（2800mV），`GAUGE/TARGET_TERM_VOLTAGE` 释放投票、保持原厂；新增 `SHUTDOWN_TERM_ENABLE`（默认 `0`）与 WebUI「高级：同时修改电量计截止电压」开关；范围改为 `2600–3100mV`。
- **WebUI 媒体音量**：预设改为「原厂 / 适中 30 / 均衡 50 / 自定义」，原厂 = `MEDIA_VOLUME_STEPS=0` 不做修改。
- **文档**：FAQ 重新归类并扩充（含低温慢充、官方 100W 与公版 7A UFCS 区别、DTBO 工具分工、第三方 dtbo 风险等）；README 精简、版本说明置顶；区分官方 100W 私有 UFCS 与公版 7A UFCS 两条路径；移除自行适配文档与编译脚本。

---

## V2.1.1

`versionCode=20101`

### 变更

- **配置键重命名**：`PPS_55W_ENABLE` → `PPS_5A_ENABLE`。键名与实际行为对齐（3A 放开到 5A），不再用「55W」当功能名。
  - **旧配置自动迁移**：`conf_set_var()` 读入时把旧键映射到新键，老用户的 `menghua_ace5pro.conf` 无需改动即可继续工作。
  - 仅改名，行为与默认值完全不变（默认 `1`，即放开 5A）。

### 新增：可选 APK 外壳

模块本身保持不变，APK 只是给 WebUI 套一层原生壳，**纯体验优化，不改变任何功能**。

- **解决什么**：原先必须打开 KernelSU/SukiSU 管理器 → 模块列表 → 点「打开」才能进 WebUI，每次操作绕三层。现在桌面直接点图标进入，可加桌面快捷方式、可后台常驻。
- **怎么工作**：APK 启动时检查 root，把模块的 `webroot/` 复制到应用私有目录，用系统 WebView 加载；同时注入 `window.ksu` 的等价实现（`su` 驱动），**WebUI 源码一行未改**。所有实际执行仍由模块的 `bin/menghua_ace5pro_webui.sh` 完成，APK 不参与任何控制逻辑。
- **前置条件**：需先在 SukiSU/KernelSU 中给「梦华工具箱」授予 root。SukiSU 的 root 隐藏会让未授权应用完全看不到 `su`，这是正常行为。
- **技术实现**：复用单个 `su` 进程（非每条命令 fork），哨兵字符串分隔输出与退出码，看门狗线程负责超时强杀；系统栏 insets 注入、返回键接管（优先关弹层）、外链跳浏览器。无 Gradle 构建，`aapt2 + javac + d8 + zipalign + apksigner` 直出，体积 173 KB。
- **实机验证**（一加 Ace 5 Pro / ColorOS 17）：状态页实时功率、SOC、温区、触控 240Hz、ZRAM、后台服务 PID 全部正常刷新；配置页、诊断页、设置页导航正常。
- **踩到并修掉的三个坑**：① 应用进程 PATH 看不到 `/system/bin/su` → 改为依次尝试 6 个绝对路径；② root 复制的文件属主是 `root:root`、权限 700，应用自己读不到 → 复制后 `chown` 回应用 uid；③ 资源缺失时只报 `ERR_HTTP_RESPONSE_CODE_FAILURE` → 改为返回中文提示页并加「重试」按钮。

### 文档

- 全项目统一表述：功能名用「5A PPS」，「约 55W」仅作为功率换算保留。
- `customize.sh` 安装提示、`dtbo/README.md`、`conf` 注释同步更新。
- 新增 `apk/` 源码目录与跨平台构建脚本，release 同时附带模块 ZIP 与 APK。

---

## V2.1.0

`versionCode=20100`

### 新增功能

- **亮屏快充** —— 接管 `WIRED_FCC` 投票，解除原厂亮屏 7~9W 限流。亮屏 / 息屏电流上限分别可调（默认 8000 / 13700 mA），默认关闭；上限设为 `>=13700` 时自动清除 force 交还原厂。需要系统存在 `WIRED_FCC` 节点与 `debug.tracing.screen_state`，缺失时静默跳过、不影响充电。
- **「2.8V 关机截止」升级为「解容」** —— 软件关机电压（`GAUGE_SHUTDOWN_VOLTAGE`）与电量计截止电压（`GAUGE_TERM_VOLTAGE`）拆成两个**独立可调**值，可只压低其中一个。原厂均 3100mV，默认 2800mV。旧配置键 `SHUTDOWN_VOLTAGE` 自动迁移为两者同值。电池卡片与「全部数据」弹层同步展示双电压。
- **触控「按应用自动切换」** —— 可设全局档（`TOUCH_RATE_GLOBAL`），也可按应用指定采样率；前台应用命中规则时自动切换，未命中回落全局档。规则支持增删改，规则行可点击直接改采样率。
- **新增「应用选择器」** —— 从本机已安装应用中选择（支持按应用名或包名搜索），不再需要手输包名。内置常见应用名称映射，选中时自动记录到 `app_names.conf`。

### 界面

- 2% 防超级省电取消折叠
- 充电卡片新增「亮屏上限（FCC）」状态项
- 充电会话详情弹层上下留白，不再顶到状态栏
- Material 3 修复分段控件换行（ZRAM 6 档）与自定义输入行对齐

### 修复

- 表单倍率错误导致电流值保存后回落默认值
- 触控规则命令参数下标错误导致关键词不生效
- 应用列表超长被截断导致部分应用搜不到（改为后端关键词搜索）

### 安装

1. 下载下方 ZIP
2. KernelSU / SukiSU / Magisk 管理器 → 模块 → 从本地安装
3. 重启生效

### 解锁 5A PPS / 屏幕刷新率 OC

需额外刷入修改版 dtbo：[ace5pro-dtbo-tweaker](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker)（全程不需要禁用 AVB 验证）

> 原机 PPS 限 3A（约 33W），解锁后 5A（约 55W）。SuperVOOC 提速靠模块 ko 的 `warm_hook`，与 dtbo 无关。

---

## V2.0.0

`versionCode=20000`

四页 WebUI 与双风格版。

- WebUI 重构为四页导航（状态 / 配置 / 诊断 / 设置）
- 状态页新增实时功率曲线（240 点 / 10 分钟）与电池卡片（实时状态 + 健康度，含「全部数据」弹层）
- 状态页按语义重新分类为模块状态 / 电池 / 充电 / 温控
- 新增双界面风格 `MIUIX`（默认）与 `Material 3`，各含亮暗双版本，风格与亮暗独立调节并持久化
- 新增自定义强调色（6 色块 + 取色器 + `#RRGGBB` 输入 + 重置）
- 新增媒体音量总阶数（15 / 30 / 50 或 5–100）与 ZRAM 内存压缩（算法自动检测 + 容量预设 / 自定义）
- 新增 2% 防超级省电（默认关闭）
- 安装脚本自动合并并移除独立音量模块、独立内存压缩模块与解容辅助模块
- 集成模块管理器横幅；外链改为优先唤起本机应用
- 诊断页移除重复的曲线预览图，改为入口按钮

---

## V1.1.0

`versionCode=10100`

MHT 品牌与触控整合版。

- 仓库更名为 `ace5pro-menghua-tool`，模块 ID 改为 `menghua_ace5pro`
- 内部脚本、配置、日志、CSV、锁文件与 WebUI 品牌 / 路径全部改为 `menghua_ace5pro_*`
- 集成 `touch_policy`：4 个触控 XML 开机 bind mount（失败回退 overlayfs）、采样率 120 / 240 / 360Hz 与 60–1000Hz 自定义
- 安装脚本迁移旧 `pkr110_menghuaovo` / `cvchg` 配置与历史记录，并合并 / 移除独立触控模块
- 保留 5A PPS、4560mV 性能档、2.8V 关机、智能温控与旁路让渡

---

## V1.0.0

`versionCode=10000`

`PKR110-menghuaovo` 首个发布版。

- 显示名、WebUI、README、安装提示统一为 `PKR110-menghuaovo`，模块 ID / 路径为 `pkr110_menghuaovo`
- 实机验证 5A PPS：模块新增 `PPS_5A_ENABLE` 开关并叠加原厂 41/43°C 温度档
- 默认包络 `SETPOINT=4560mV`、`PPS_SETPOINT=4550mV`、`FAILSAFE=4575mV`、`THERMAL_TARGET=50.0°C`
- 2.8V 关机 / 终止电压改为 WebUI 明确开关，固定 `2800mV`
- 删除壳温注入、Timer Reset 参数、旁路强制 Buck 与无关进阶项
- WebUI 修正 `PPS_CAP_MAX` 上限为 5000，新增 5A 状态徽标与 `PPS_CAP_EFF` 显示

---

更早的历史（v1.24.x 及以前）见 git log。
