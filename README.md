<div align="center">

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/repo-hero-en-dark.svg" />
    <img src="docs/images/repo-hero-en-light.svg" width="100%" alt="Menghua Tempo · 梦华萤律" />
  </picture>
</p>

<p><b>English · <a href="README_CN.md">简体中文</a></b></p>

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/wing-inline-dark.svg" />
    <img src="docs/images/wing-inline-light.svg" width="18" height="14" alt="" />
  </picture>
  <b>Charging Management &amp; System Tuning Module for OPLUS (OnePlus / OPPO / Realme) | Deeply Tuned for OnePlus Ace 5 Pro (PKR110)</b>
</p>

<p>See at a glance why your phone is throttling charge current, customize charge stop limits and overnight slow charging, and manage 5-KMI kernel CV fast charging, DTBO-free 55W PPS, true silicon-carbon battery health, real-time Votable attribution, touch sampling rate, refresh-rate restoration, and ZRAM compression in one place.<br />For daily use, simply install the <b>Menghua Tempo</b> module. If you also want a zero-polling <code>2×2</code> home-screen widget, app-icon long-press shortcuts, a Quick Settings tile, dual-action charging progress notifications, and unplug summaries, you can one-click install or uninstall the companion <b>Tempo</b> app directly from WebUI Settings.</p>

<!-- Row 1: Dynamic Release & Repository Badges -->
<p>
  <a href="https://github.com/Menghua-ovo/menghua-tempo/releases/latest"><img src="https://img.shields.io/github/v/release/Menghua-ovo/menghua-tempo?style=flat-square&logo=github&label=Release&color=0f9d8a&cacheSeconds=300" alt="Latest Release" /></a>
  <a href="https://github.com/Menghua-ovo/menghua-tempo/releases"><img src="https://img.shields.io/github/downloads/Menghua-ovo/menghua-tempo/total?style=flat-square&logo=github&label=Downloads&color=2ea44f&cacheSeconds=300" alt="Total Downloads" /></a>
  <a href="https://github.com/Menghua-ovo/menghua-tempo/stargazers"><img src="https://img.shields.io/github/stars/Menghua-ovo/menghua-tempo?style=flat-square&logo=github&label=Stars&color=e3b341&cacheSeconds=300" alt="GitHub Stars" /></a>
  <a href="https://github.com/Menghua-ovo/menghua-tempo/actions/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/Menghua-ovo/menghua-tempo/release.yml?style=flat-square&logo=githubactions&logoColor=white&label=CI&cacheSeconds=300" alt="Workflow Status" /></a>
  <a href="https://github.com/Menghua-ovo/menghua-tempo/blob/main/LICENSE"><img src="https://img.shields.io/github/license/Menghua-ovo/menghua-tempo?style=flat-square&label=License&color=6e7681&cacheSeconds=300" alt="License" /></a>
</p>

<!-- Row 2: Compatibility Badges -->
<p>
  <img src="https://img.shields.io/badge/OPLUS-OnePlus%20%2F%20OPPO%20%2F%20Realme-0f9d8a?style=flat-square&logo=oneplus&logoColor=white" alt="OPLUS Devices" />
  <img src="https://img.shields.io/badge/Deep%20Tuned-Ace%205%20Pro%20(PKR110)-eb0028?style=flat-square" alt="Ace 5 Pro Deep Tuned" />
  <img src="https://img.shields.io/badge/Kernel-GKI%206.1%E2%80%936.18%20(5--KMI)-FCC624?style=flat-square&logo=linux&logoColor=black" alt="GKI 6.1-6.18" />
  <img src="https://img.shields.io/badge/Root-KernelSU%20%2F%20APatch%20%2F%20Magisk-4c8bf5?style=flat-square" alt="Root" />
</p>

<!-- Row 3: Community -->
<p>
  <a href="https://qm.qq.com/q/8QIkbbEARG"><img src="https://img.shields.io/badge/Project%20MHT%20QQ%20Group-1139289736-12B7F5?style=flat-square&logo=qq&logoColor=white" alt="QQ Group: Project MHT (1139289736)" /></a>
</p>

<!-- In-page Quick Navigation -->
<p>
  <a href="#which-file-should-i-download">Downloads</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#device-tiers-and-kernel-matrix">Devices &amp; KMI</a> ·
  <a href="#installation-and-first-time-setup">Setup &amp; Defaults</a> ·
  <a href="#do-i-need-any-other-projects">Ecosystem</a> ·
  <a href="#core-features">Features</a> ·
  <a href="#5a-pps-route-comparison-ace-5-pro-only">5A PPS Compare</a> ·
  <a href="#faq">FAQ</a> ·
  <a href="https://github.com/Menghua-ovo/menghua-tempo/releases/latest">Latest Release</a>
</p>

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/wing-divider-dark.svg" />
    <img src="docs/images/wing-divider-light.svg" width="100%" alt="" />
  </picture>
</p>

</div>

> [!NOTE]
> **Rebrand & Seamless Migration**: Formerly known as *Menghua Ace 5 Pro Toolbox* (`id=menghua_ace5pro`), the project has been upgraded to **Menghua Tempo · 梦华萤律** (`id=menghua_tempo`) starting from **`V3.5.0`**, alongside the companion app **Tempo** (`com.menghua.tempo`, `V2.5.5`). Existing users do **not** need to uninstall the old module first—simply flash `menghua-tempo-<version>.zip` and reboot to **automatically and losslessly migrate all configs, per-app rules, charging history, and custom wallpapers while cleaning up the legacy module directory and old companion APK**.

## Which File Should I Download?

| Release Asset | Purpose & Installation |
| :--- | :--- |
| **`menghua-tempo-<version>.zip`** | **Main module — Menghua Tempo (Required)**. Download from [Releases](https://github.com/Menghua-ovo/menghua-tempo/releases/latest), flash via KernelSU / APatch / Magisk, and reboot. The companion APK is bundled inside the ZIP and can be installed, updated, or uninstalled anytime in one click via the first-run wizard or WebUI *Settings → Tempo App Launcher*. |
| **`menghua-tempo-<version>.apk`** | **Companion app — Tempo (Optional)**. Adds a zero-polling `2×2` home-screen widget, long-press app icon shortcuts, Quick Settings tile, dual-button charging progress notification, silent unplug summary, native system share sheet for diagnostic bundles, and real app icons. **Installing the APK alone cannot replace the main module.** |
| `Source code (zip / tar.gz)` | Auto-generated GitHub source archive — **not a flashable module ZIP**. Do not flash it. |

> [!WARNING]
> **Conflict & Bootloader Safety Rules**:
> 1. **One charging controller only**: Do not run simultaneously with upstream `op13-cvchg` (shares internal kernel module name `cvchg`), byby's battery/charging controllers, or the archived `ace5pro-pps5a-ko` PoC module.
> 2. **DTBO relock warning**: This module **never modifies any system partition** (100% runtime; uninstall restores stock behavior). If OnePlus Ace 5 Pro users additionally flash a patched `dtbo` via companion **Tempo DTBO** (`ace5pro-dtbo-tweaker`), **never relock the Bootloader with a patched DTBO installed** (AVB verification failure will brick the device)—restore stock DTBO/firmware before relocking.

## Screenshots

<p align="center">
  <img src="docs/images/webui-overview.jpg" width="31%" alt="Status Home: animated gradient SOC ring, live power curve, and 6-tile feature overview" />
  <img src="docs/images/webui-charging.jpg" width="31%" alt="Charging Tab: master charging toggle, 4 scenario presets, and quick controls" />
  <img src="docs/images/webui-features.jpg" width="31%" alt="Features Tab: built-in LZ4KDS, refresh-rate restore, touch sampling rate, and capacity unlock" />
</p>
<p align="center"><sub><b>Status Home</b> · <b>Charging Tab</b> · <b>Features Tab</b> (Ships with the dual-mode "Tempo Mint" gradient theme by default; supports pearl/immersive subcards, simple/expert density, instant global search, and 75%–125% UI zoom)</sub></p>

<p align="center">
  <img src="docs/images/webui-diag.jpg" width="31%" alt="Diagnostics Tab: charging session curves, protocol handshake impedance, and kernel hooks" />
  <img src="docs/images/webui-settings.jpg" width="31%" alt="Settings Tab: appearance, Tempo app launcher, online updates, and ecosystem links" />
  <img src="docs/images/webui-theme.jpg" width="31%" alt="Appearance & Theme Center: 6-category grid, live phone preview, and MIUIX / Material 3" />
</p>
<p align="center"><sub><b>Diagnostics &amp; Session Curves</b> · <b>Settings &amp; About</b> · <b>6-Category Theme Center</b></sub></p>

<p align="center">
  <img src="docs/images/webui-wallpaper.jpg" width="31%" alt="Custom global wallpaper with frosted glass immersion" />
  <img src="docs/images/webui-battery.jpg" width="31%" alt="Dedicated Battery Details subpage: uncompensated true health, Qmax, and coulomb integration" />
  <img src="docs/images/webui-zram.jpg" width="31%" alt="ZRAM & built-in LZ4KDS sideload: 5.06x compression ratio and deduplication telemetry" />
</p>
<p align="center"><sub><b>Custom Wallpaper Immersion</b> · <b>Battery Details (True Health)</b> · <b>ZRAM &amp; Built-in LZ4KDS</b></sub></p>

<p align="center">
  <img src="docs/images/webui-voters.jpg" width="31%" alt="Live Votable Voter Inspector sheet: 5A PPS active takeover and force override conclusion" />
  <img src="docs/images/webui-conflicts.jpg" width="31%" alt="One-click module conflict scan and side-by-side resolution" />
  <img src="docs/images/webui-shell.jpg" width="31%" alt="Tempo companion App integration: one-click install/uninstall, 2x2 widget, tile binding, and live notifications" />
</p>
<p align="center"><sub><b>Live Votable Voter Inspector (5A PPS)</b> · <b>Conflict Scan &amp; Resolution</b> · <b>Tempo Companion App Integration</b></sub></p>

## Device Tiers and Kernel Matrix

Menghua Tempo uses a **two-tier architecture — flagship deep tuning for OnePlus Ace 5 Pro (`PKR110`) plus universal zero-table runtime calibration for OPLUS `oplus_chg` devices** — with strict hardware/CRC hard locks on device-bound drivers:

| Tier | Supported Devices | Charging Control & Kernel Hooks | System Enhancements & Independent Features |
| :--- | :--- | :--- | :--- |
| **🎯 Flagship Deep-Tuned** | **OnePlus Ace 5 Pro (`PKR110`)**<br />ColorOS 15–17 | Full flagship tuning: closed-loop CV & thermal control for UFCS / PPS / SuperVOOC, DTBO-free 55W PPS (Hook G measured at 44.4 W), **Tempo DTBO** 7A UFCS / 5A PPS step synergy, fixed 9V PD boost, uncompensated silicon-carbon health analysis, and 20-node Votable inspection | **Full suite unlocked**: **exclusive built-in dual-variant `LZ4KDS + SDDC` ZRAM sideload** (CRC-routed across C15 / C16 / `16.0.10.500` hybrid ABI / C17 + cross-major-OTA boot self-healing), `24811` anti-touch-drop TP XML mount, touch sampling rate, screen-on refresh-rate restore (external daemon yield + optical fingerprint LHBM avoidance), media volume steps, battery capacity unlock, and 1% anti-super-power-saving |
| **🌐 OPLUS Universal** | **OnePlus / OPPO / Realme `oplus_chg` devices**<br />ColorOS / RealmeUI (Android 14–17, covering 54+ models such as OnePlus 12/13/13T/15, Ace 3/3 Pro/5/6, Find X7/X8/X9, GT5 Pro/GT6/GT7 Pro/Neo7, etc.) | Zero-static-table runtime calibration from local `sysfs + Device Tree` (1S/2S cell topology, full-charge voltage, current ceiling, thermal zones); automatically loads the 7-hook `cvchg.ko` when matching the 5-KMI matrix (including dynamic DTBO-free 5A PPS probing) | **Universal features unlocked out of the box**: `touchHidlTest` global/per-app touch sampling rate, media volume steps, dynamic `SurfaceFlinger` refresh-rate restore, 1% anti-super-power-saving, stock-kernel ZRAM size & algorithm, and DT-probed battery unlock / true health / 9V PD boost.<br />🔒 *Hard safety lock: built-in `LZ4KDS` `.ko` sideload and `24811` static TP XML are physically locked to `PKR110` and automatically hidden/skipped on other devices* |

### Built-in 5-KMI Kernel Module (`cvchg.ko` · `ko_abi=10`) Matrix

| Support Level | GKI KMI Key | Typical Android / Kernel Generation | Runtime Behavior |
| :--- | :--- | :--- | :--- |
| **Production** | `6.6-android15-8-4k`<br />`6.12-android16-6-4k`<br />`6.12-android16-5-4k` | Android 15–17 (Linux 6.6 / 6.12) | Auto-loads matching `bin/ko/<kmi>.ko`, enabling full-charge voter suppression, step-tail override, 49.5°C WARM relaxation, PDO self-heal, SVOOC coordination, protection-IC temp probe, and Hook G DTBO-free 5A PPS |
| **Experimental** | `6.1-android14-11-4k`<br />`6.18-android17-5-4k` | Android 14 (Linux 6.1) / Android 17 (Linux 6.18) | Activated after dual `uname -r` + `/proc/version` verification and dual-canary checks; automatically falls back to userspace if probes fail |
| **Other / Custom Kernels** | Non-matching KMI or `CHARGE_ENABLE=0` | Any arm64 4K environment | **Fail-Closed fallback to pure userspace** (or stock handoff); charging proceeds normally with clear diagnostics and zero false-alarm spam |

## Installation and First-Time Setup

1. Flash `menghua-tempo-<version>.zip` in KernelSU / APatch / Magisk, reboot, and open the module WebUI. First launch presents a **5-step Environment Check & Setup Wizard** (9-point hardware/kernel/health probe, starter charging profile, system enhancements, and live theme preview). If you want a desktop launcher entry, install the **Tempo** app in one click from the wizard, *Settings → Tempo App Launcher*, or the manager's module **Action** button.
2. Open the **Status** tab to monitor real-time power, cell temperature, the 4-state animated SOC ring, and active throttling reason (tap **Voters ›** to inspect the winning kernel Votable client; tap the SOC ring or Battery Core card to open the dedicated **Battery Details** subpage for uncompensated health and dual-cell voltage delta).
3. Open the **Charging** tab to pick from 4 scenario presets, configure custom stop-charge SOC (70–95%), overnight slow charging, or per-app foreground charging rules. Turning off the top **Master Charging Switch** (`CHARGE_ENABLE=0`) immediately unloads `cvchg.ko` and mutes 100% of charging/KO alerts while keeping touch, ZRAM, refresh rate, and other independent features active.
4. Use the top-bar **Global Search** button to jump directly to any setting across all 20 subpages by keyword or abbreviation (e.g., `ICL`, `PPS`, `ZRAM`, `144`, `zoom`, `wallpaper`).

### What Changes on First Install?

Below are the source factory defaults for a clean install. Upgrade flashes, install-time conflict yields, and first-run wizard selections preserve or adjust your active values—always check WebUI live readback as the source of truth:

| Feature Domain | Clean-Install Default | Notes |
| :--- | :--- | :--- |
| **Charging Control & Screen-On Fast Charge** | **Enabled** | Screen-on cap defaults to `8000 mA`; DTBO-free 5A PPS (Hook G) adapts automatically. Actual wattage depends on phone, cable, and charger |
| **Fixed 9V PD Boost / Stop-Charge / Night Slow Charge** | **Disabled** | Opt-in on the Charging tab; does not alter daily plug/unplug behavior by default |
| **Battery Capacity Unlock** | **Enabled (software shutdown `2800 mV` only)** | Includes `50 mV` low-voltage drop guard and `uvctl` yield; modifying gauge `TERM` voltage defaults to off |
| **Touch Sampling Rate & Media Volume Steps** | **Touch `360 Hz` / Volume `30 steps`** | Automatically yields and disables the corresponding feature during install if another touch or volume module is detected |
| **ZRAM Compression / Refresh-Rate Restore / Anti-Super-Power-Save** | **Disabled (not taken over)** | Opt-in on the Features tab; selecting `lz4kds` on Ace 5 Pro automatically stages KSU `preinit` sideloading |

## Do I Need Any Other Projects?

- **Daily charging control & system tuning**: **Menghua Tempo alone is enough.** You do not need to flash any DTBO to use DTBO-free 5A PPS.
- **Want standalone LZ4KDS ZRAM on Ace 5 Pro only (without the full suite)**: Use [Ace 5 Pro LZ4KDS ZRAM](https://github.com/Menghua-ovo/ace5pro-lz4kds-zram) (`v1.1.2`, OnePlus Ace 5 Pro `PKR110` + native-`preinit` KernelSU only; **mutually exclusive with built-in `lz4kds`** — Tempo automatically yields with `rc=7` if the standalone module is active).
- **Want extra Ace 5 Pro hardware unlocks (generic 7A UFCS / standard ≤144 Hz or overclocked AD296 true physical 218 Hz display modes)**: Optional advanced step, not required for daily use. OnePlus Ace 5 Pro (`PKR110`) users can pair with offline partition workshop [**Tempo DTBO** (`ace5pro-dtbo-tweaker`)](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker) (read its backup & never-relock-BL rules first). Tempo's *Refresh-Rate Restore* prevents fallback to 120 Hz on screen wake; it does not write new display modes into partitions.

### Automatic Conflict Yielding & Legacy Migration

- **Non-destructive conflict engine**: Scans 6 domains (charging, ZRAM, battery unlock, touch, volume, shell-temp spoof) read-only at install and runtime, yielding only this module's overlapping features without ever modifying third-party files. Review or resolve conflicts cleanly via *Diagnostics → Conflict Scan*.
- **Legacy *Menghua Ace 5 Pro Toolbox* (`menghua_ace5pro`)**: Do not uninstall—flash `menghua-tempo-<version>.zip` and reboot for automatic lossless migration of all configs, rules, logs, wallpapers, and old APK cleanup.
- **[Legacy Touch Module](https://github.com/Menghua-ovo/Ace5Pro-Touch-Module)**: Fully merged into Menghua Tempo; remove the old module, reboot, and configure under *Features → Touch Sampling Rate*.
- **[Archived 5A PPS PoC](https://github.com/Menghua-ovo/ace5pro-pps5a-ko)**: Research archive only; remove it and use Tempo's built-in Hook G directly.
- **[Archived Charging-Only DTBO Tool](https://github.com/Menghua-ovo/ace5pro-dtbo-charging-tweaker)**: Fully superseded by [**Tempo DTBO**](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker).

## Core Features

| Category | Feature | Details | Default / Scope |
| :--- | :--- | :--- | :--- |
| 🦀 Core | Static Rust Daemon + 5-KMI Kernel | `menghua_core` pure-`std` static binary (`aarch64-musl`, zero external crates, single-`epoll` zero-periodic-wakeup standby) paired with 5-KMI `cvchg.ko` (`ko_abi=10`) and runtime OPLUS Device Tree calibration | Built-in · All OPLUS |
| ⚡ Charging | Closed-Loop CV & SuperVOOC Coordination | Closed-loop CV and velocity-form PI thermal control across UFCS / PPS / SuperVOOC (target 30.0–49.5°C, unified 49.5°C stock handoff / ≤48.0°C hysteresis resume, preserves 51.0°C+ hardware over-temp cutoff) plus triple-latched over-voltage failsafe | Enabled · All OPLUS |
| | DTBO-Free 5A PPS (Hook G) | Runtime cell-OCP alignment on stock 3A DTBO with atomic revert on unload/release; measured **44.40 W / `ibat=5042 mA`** peak on Ace 5 Pro | Enabled · Auto-skips on 5A DTBO |
| | Fixed 9V PD Wired Boost | Controlled `WIRED_ICL` / `WIRED_FCC` boost only on `PD(6)` with `VBUS ≥ 8000 mV` (3-class stock safety voter gate, zero `.ko` hooks, never triggers on 5V USB ports) | Disabled · Opt-in |
| | Screen-On Cap / Stop-Charge / Night Mode / Per-App | Independent screen-on (`8A` default) & screen-off caps; 70–95% stop-charge (PLC bypass preferred) + one-time 100% temp full; cross-midnight night slow charge; foreground app profiles; one-shot exclusive protocol preset | Screen-on enabled; others opt-in |
| 🔋 Battery | Silicon-Carbon True Health & Voter Inspector | Dedicated *Battery Details* subpage: parses DT `deep_spec,term_coeff` and active termination voltage to estimate **uncompensated raw SOH / FCC** with **A/B/C credibility grading** and one-tap **720px shareable Battery Health Poster**, alongside dual-cell voltage delta, chemical `Qmax`, cycle `FV_DEC`, and CSV coulomb-integration trends; live 20-node Votable inspector sheet with plain-language conclusions | Read-only zero polling · Auto-probed |
| | Capacity Unlock & Anti-Super-Power-Save | Software shutdown voltage (`2800 mV` default with `50 mV` brownout guard & DDRC sync) + optional gauge `TERM` voltage; 1% anti-super-power-save (`native` / `dumpsys`) | Unlock enabled · Hold disabled |
| 🖥️ Display | Screen-On / Unlock OC Refresh-Rate Restore | Dynamically parses live `SurfaceFlinger` modes and restores overclocked refresh rates via stepped springboard after configurable wake delay (`800 ms` default); includes external OC daemon auto-yield (`skip:external_oc_daemon`) and bounded optical-fingerprint LHBM avoidance + re-kick | Disabled · Universal OPLUS |
| 👆 Touch | Global & Per-App Touch Sampling Rate | Live 60–1000 Hz `touchHidlTest` dispatch + foreground per-app overrides; Ace 5 Pro additionally supports Fail-Closed `24811` anti-drop TP XML mount | `360 Hz` default · Universal OPLUS |
| 🔊 Audio | Fine-Grained Media Volume Steps | Stock / 30 steps / 50 steps / custom 5–100 steps (via `system.prop`, takes effect on reboot) | `30 steps` default · Universal |
| 🧠 Memory | Universal ZRAM & Built-in `LZ4KDS` | Stock-kernel ZRAM sizing & algorithm switching across devices; **Ace 5 Pro (`PKR110`) exclusive single-toggle dual-variant `LZ4KDS + SDDC` KSU `preinit` sideload** (CRC auto-routed across C15 / C16 / `16.0.10.500` hybrid ABI / C17 + **boot-time stale-variant self-healing across major ColorOS OTAs**, live `sddc_stat` deduplication savings, and `rc=7` yield when standalone module is active) | Disabled · `LZ4KDS` hard-locked to `PKR110` |
| 🎨 UI | 5-Tab + 21-Subpage WebUI & 6-Category Theme Center | Schema-registry-driven navigation with 21 push-in subpages (including the **Unified App Rules Workbench**, pre-save `old → new` Diff preview + single-step conflict-safe undo, and Home event-driven **Power Causal Timeline**); ships with the **Tempo Mint** dual-mode gradient theme and 4-state animated SOC ring; 6-category Appearance Center covering **Color** (pearl vs immersive subcards), **Background** (dual global/hero wallpaper cropper + system wallpaper import), **Home Cards**, **Gestures** (Android 14+ predictive back, edge swipe back, cross-axis paging, `75%–125%` global UI zoom), **Interface Details** (simple/expert density, system font-scale sync, ignore home warnings), and **Theme Combos**, plus instant global search, Pending Center, and Home Customizer | Built-in |
| 📱 App | Companion **Tempo** APK (`V2.6.0`) — 6 Native Powers | One-click install/uninstall from WebUI Settings; zero-polling `2×2` home-screen widget (`updatePeriodMillis=0`); long-press `App Shortcuts`; debounce-guarded Quick Settings tile; dual-action charging progress notification (compact/detailed live toggle); silent one-line unplug charging summary; pure-SDK `TempoShareProvider` bundle & Battery Health Poster PNG sharing (`shareImageBase64`) and real color app icons | Optional · Bundled in ZIP |
| 🩺 Diagnostics | Governance / Session Compare / Sanitized Bundle | 8-subsystem **Ownership & Takeover Matrix**, 7-item **Pre-Upgrade Asset Preflight**, local storage retention budget & auto-pruning; multi-axis session curves with auto bookmarks, user notes & **2–3 session overlapping-SOC comparison**; `adv_info` impedance & 6-domain conflict scanner; one-click redacted `.tar.gz` diagnostic bundle with manifest preview, optional `--no-csv`, and dual-redacted repro template (`00_repro_note.txt`) | Built-in |

## 5A PPS Route Comparison (Ace 5 Pro Only)

Not sure whether to use the built-in DTBO-free Hook G patch or flash a modified 5A DTBO with **Tempo DTBO** on OnePlus Ace 5 Pro (`PKR110`)?

| Dimension | Stock 3A DTBO + Built-in Hook G (`PPS_55W_KO_ENABLE=1`) | Companion [**Tempo DTBO** (`ace5pro-dtbo-tweaker`)](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker) Patched 5A DTBO |
| :--- | :--- | :--- |
| **Partition Modification** | ❌ **Zero partition edits** (pure runtime kernel hook; reverts atomically on unload/disable) | ⚠️ Flashes `dtbo` partition (unlocked BL without disabling AVB; **never relock BL**) |
| **Measured PKR110 Output** | Peak **44.40 W / `ibat=5042 mA`**, reverts cleanly to `4400 mA` on release | Full hardware 5A / ~55 W ceiling, ~+3 W extra headroom on step curves |
| **Generic 7A UFCS / Display OC** | ❌ Not included (keeps stock DTBO tables) | ✅ **Also unlocks** generic 7A UFCS, SuperVOOC steps, and dual-mode refresh-rate OC (standard ≤144 Hz / AD296 true physical 218 Hz) |
| **Post-OTA Maintenance** | ✅ Zero re-flashing needed within the same KMI | ⚠️ Regenerate & re-flash via Tempo DTBO after system OTAs overwrite `dtbo` (one-tap cross-app jump supported) |
| **Auto-Yield Behavior** | Automatically detects patched 5A DTBO, skips hook with **zero double-writes** | Seamless bidirectional synergy with Tempo thermal control, OV failsafe, and refresh-rate restore |
| **Best For** | **Most users**: zero partition risk, plug-and-play 5A PPS | Enthusiasts who also want generic 7A UFCS or display refresh-rate overclocking |

## System Architecture

```mermaid
flowchart LR
  L1["Device Tree & Hardware (Runtime DT Auto-Calibration 54+ OPLUS Models · Optional Tempo DTBO on Ace 5 Pro)"] --> L2["Kernel Layer (5-KMI cvchg.ko ko_abi=10 · 7 Hooks + Dual Canaries · 11-Symbol Whitelist)"]
  L2 --> L3["Static Rust Daemon (menghua_core · epoll Zero-Wakeup · CV/Thermal/Unlock/Display/Touch/ZRAM)"]
  L3 --> L4["UI Layer (5+21 Subpage WebUI · Tempo Mint 6-Category Theme/Global Search + Optional Tempo APK V2.5.5)"]
```

## Uninstall, Update, and Rollback

- **Online or Local Update**: Use WebUI / Tempo App *Settings → Check for Updates* for one-click SHA-256 verified downloads, or flash the latest `menghua-tempo-<version>.zip` directly in your root manager (`menghua_tempo.conf`, app rules, CSV history, and custom wallpapers are preserved automatically).
- **Clean Uninstall**: Remove **Menghua Tempo** in your root manager and reboot. `uninstall.sh` stops the daemon, clears kernel hooks and unloads `cvchg.ko`, releases all forced Votable votes, restores shutdown/term voltage, restores stock anti-super-power-saving XML, cleans ZRAM / `preinit` only if managed by this module, and removes `system.prop`.
- **Rollback**: Flash the previous release ZIP (preserving configs and logs) and reboot. If you separately flashed a patched `dtbo`, uninstalling this module does not touch `dtbo`—restore your stock backup via **Tempo DTBO**.

## FAQ

<details>
<summary><b>Click to expand: Frequently Asked Questions</b></summary>

| Question | Answer |
| :--- | :--- |
| Does this work on OnePlus / OPPO / Realme phones other than Ace 5 Pro? | Yes. Starting with `V3.5.0`, Tempo ships a **5-KMI `cvchg.ko` matrix (GKI 6.1 / 6.6 / 6.12 / 6.18)** and runtime Device Tree calibration across 54+ OPLUS models. Charging control, DTBO-free 5A PPS (where driver-compatible), touch sampling rate, volume steps, dynamic refresh-rate restore, 1% hold, generic ZRAM, and DT-probed battery unlock / true health work universally. Only **built-in `LZ4KDS` sideload** and **`24811` TP XML** are physically locked to Ace 5 Pro (`PKR110`) and skipped safely on other models. |
| Do I need to uninstall the old *Menghua Ace 5 Pro Toolbox* before upgrading? | **No.** Flash `menghua-tempo-<version>.zip` directly and reboot. `customize.sh` automatically migrates configs, touch/charging rules, logs, and custom wallpapers from `menghua_ace5pro` to `menghua_tempo`, and uninstalls the legacy companion package `com.menghua.ace5pro` (while Tempo inherits its notification/tile prefs). |
| Does it conflict with upstream `op13-cvchg` or byby's charging modules? | Yes. Both this module and `op13-cvchg` load kernel module `cvchg` and operate on `oplus-votable`. Enable strictly one charging controller at a time. |
| Should I turn off ColorOS *Smart Charging Protection* and *Charging Limit* when using Tempo's Stop-Charge? What does *Prefer PLC Bypass* mean? | **Yes—turning off both stock switches is recommended.** Leaving them on together is safe (unlike running two root charging modules), but the lower ceiling always wins: e.g., if Tempo is set to `90%` while ColorOS *Smart Charging Protection* activates overnight, the OS will still pause charging early at `80%` and block Tempo's *One-Time 100% Full Charge*. Also, *Prefer PLC Bypass (`plc_or_suspend`)* means **if ColorOS Game Assistant hardware PLC bypass is already active at the target SOC, Tempo preserves it without cutting power; during normal standby without PLC, Tempo pauses charging safely via `mmi_charging_enable=0`** (it does not force hardware PLC on the home screen). |
| ColorOS Game Assistant already has built-in *Bypass Charging*—should I also enable Tempo's *Per-App Foreground Charging*? | **Pick based on your apps—even if both are enabled, they never fight.** Game Assistant triggers **native hardware-level PLC direct power** (near-zero battery current), and Tempo automatically yields (`PLC_BYPASS_HOLD`) whenever `plc_on` is detected, resuming smoothly after you exit the game. If you **only want bypass in supported games**, stock Game Assistant PLC gives the best direct-power experience; if you want **automatic foreground/background switching across non-game apps** (short videos, livestreams, navigation, video calls) via gentle thermal targets, current caps, or `mmi` pause-charge (with auto-recharge below your minimum SOC floor), enable Tempo's Per-App Charging. |
| If I turn off the Master Charging Switch (`CHARGE_ENABLE=0`), do ZRAM, touch, and refresh-rate restore still work? | Yes. Disabling `CHARGE_ENABLE` unloads `cvchg.ko`, releases all charging nodes, and silences 100% of charging/KO alerts on the Home tab; all independent system features continue running according to their own switches. |
| Will built-in `lz4kds` conflict with standalone `ace5pro-lz4kds-zram`? What happens after a major ColorOS OTA? | No conflict. The ZIP root never contains `preinit/` and ZRAM defaults to off; `preinit` is staged only on `PKR110` when opted in and all gates pass, yielding automatically (`rc=7`) if the standalone module is active. After a major ColorOS 16 → 17 OTA, `V3.5.0` boot reconciliation automatically detects stale `c16.ko`, atomically replaces it with `c17.ko`, and refreshes `ksud initrc` so one reboot restores it. |
| Why is "Uncompensated Raw Health" in Battery Details lower than System Settings? | Some OPLUS silicon-carbon devices define `deep_spec,term_coeff` in Device Tree, adding a positive offset to displayed SOH and capping at `100%`. Tempo reverses that integer formula read-only to show the uncompensated baseline; if battery unlock lowers termination voltage below the table's minimum threshold (e.g., `2800 mV < 3000 mV`), Tempo applies zero offset so it never under-reports. |
| Is slower charging above 80% or in cold temperatures caused by module throttling? | That is normal lithium-ion electrochemistry: current tapers naturally in the Constant Voltage (CV) phase (above 85% the module only steps down, never up), and cold cells have higher internal resistance causing voltage to hit CV earlier. Tap **Voters ›** on the Home limit bar anytime to verify whether the limiter is Tempo thermal control or a stock gauge voter. |
| Where are logs and diagnostic bundles, and what should I attach to bug reports? | Tap **Export Sanitized Diagnostic Bundle** under *Diagnostics → Logs & Maintenance* (saves to `/sdcard/Download/` with one-tap Android share via Tempo App; serial numbers, IMEI, MACs, and private third-party app lists are redacted), or attach model, build number, `uname -r`, repro steps, and `/data/adb/modules/menghua_tempo/logs/menghua_tempo.log`. |

</details>

<details>
<summary><b>Click to expand: Config Quick Reference (see comments in <code>menghua_tempo.conf</code> for full list)</b></summary>

Edits made via WebUI hot-reload within 1–2 seconds via `inotify`; protocol toggle changes require unplugging and replugging the charger.

| Key | Default | Description |
| :--- | :--- | :--- |
| `CHARGE_ENABLE` | `1` | Master charging takeover toggle (`0` releases all charging nodes, unloads `cvchg.ko`, and mutes charging alerts while keeping independent features) |
| `PPS_5A_ENABLE` | `1` | Allow 5A PPS ceiling; `0` caps at `3000 mA` |
| `PPS_55W_KO_ENABLE` | `1` | DTBO-free 5A PPS kernel Hook G toggle (auto-skips on patched 5A DTBO) |
| `PD_WIRED_BOOST_ENABLE` | `0` | Fixed 9V PD wired boost toggle (off by default; activates only on `PD(6)` ≥ `8000 mV`, zero `.ko` hooks) |
| `PD_WIRED_ICL_MA` / `PD_WIRED_FCC_MA` | `2200` / `2200` | Fixed PD boost input limit (`1000–3000 mA`) / battery current limit (`1000–4500 mA`) |
| `PPS_CAP_MAX` / `UFCS_CAP_MAX` / `SVOOC_CAP_MAX` | `5000` / `13700` / `9100` | Per-protocol current ceilings in mA (auto-clamped to runtime DT safety bounds on non-PKR110 models) |
| `SETPOINT` / `PPS_SETPOINT` | `4560` / `4550` | CV target in single-cell equivalent mV (auto-aligned with DT `vbat_full_mv` on other OPLUS devices) |
| `THERMAL_TARGET` | `500` | Thermal target (`0.1°C`, valid `30.0–49.5°C`, clamped at `49.5°C` at runtime) |
| `ENGAGE_MAX_TEMP` / `ENGAGE_RESUME_TEMP` | `495` / `480` | Unified stock thermal handoff (`49.5°C`) / hysteresis resume (`48.0°C`) |
| `BRIGHT_SCREEN_CAP_ENABLE` | `1` | Screen-on fast-charge limit toggle (enabled by default) |
| `BRIGHT_SCREEN_CAP_MAX` / `SCREEN_OFF_CAP_MAX` | `8000` / `13700` | Screen-on / screen-off current caps (mA) |
| `CHARGE_LIMIT_ENABLE` / `_SOC` / `_HYST` / `_MODE` | `0` / `85` / `3` / `plc_or_suspend` | Stop-charge toggle / target SOC (`70–95%`) / hysteresis (`1–10%`) / PLC bypass-preferred mode |
| `NIGHT_MODE_ENABLE` / `_START_HM` / `_END_HM` / `NIGHT_HOLD_SOC` | `0` / `23:00` / `07:00` / `0` | Scheduled / overnight slow-charging window + optional nighttime hold SOC (`0` = off, `70–95%` pauses overnight and auto-releases at `NIGHT_END_HM` to hit `100%` before wake-up) |
| `SHELL_TEMP_INJECT` / `SHELL_TEMP_INJECT_VAL` | `1` / `360` | 3-zone (`shell_back/front/frame`) smart gated shell-temp escort (`36.0°C`; triggers on cell warmup or shell `≥40.0°C`, auto-yields to external low-temp modules like `Extreme GT AB` and guards `|ΔT| < 15.0°C`) |
| `APP_CHARGE_ENABLE` | `0` | Per-app foreground charging policy toggle (`default` / `gentle` / `cap` / `bypass`) |
| `SHUTDOWN_ENABLE` / `GAUGE_SHUTDOWN_VOLTAGE` | `1` / `2800` | Battery unlock toggle and software shutdown voltage (`2600–3100 mV`, with `50 mV` brownout guard) |
| `SHUTDOWN_TERM_ENABLE` / `GAUGE_TERM_VOLTAGE` | `0` / `2800` | Advanced: also adjust gauge `TERM` voltage (disabled by default) |
| `LOW_BATT_HOLD_ENABLE` / `_MODE` | `0` / `native` | 1% anti-super-power-saving toggle and mode (`native` / `dumpsys`) |
| `DISPLAY_OC_RESTORE_ENABLE` / `_TARGET_HZ` / `_DELAY_MS` | `0` / `0` / `800` | Screen-on/unlock OC refresh-rate springboard toggle / target Hz (`0` = highest available) / fingerprint-avoidance delay |
| `TOUCH_ENABLE` / `TOUCH_RATE` | `1` / `360` | Touch sampling rate toggle and global baseline (`60–1000 Hz`) |
| `MEDIA_VOLUME_STEPS` | `30` | Media volume steps (`0` = stock 15 steps, `5–100` configurable) |
| `ZRAM_ENABLE` / `ZRAM_ALGO` | `0` / `zstd` | ZRAM toggle and compression algorithm (selecting `lz4kds`/`lz4kd` on Ace 5 Pro stages KSU `preinit` sideload) |
| `CSV_MAX_FILES` / `LOG_BUDGET_MB` | `60` / `20` | Max retained charging CSV count (`10–500`) and local logs + CSV + diagnostic export storage budget (`5–200 MiB`, Tempo-owned files only) |

</details>

<details>
<summary><b>Click to expand: Recent Release Highlights</b></summary>

> Full release history is available in [CHANGELOG.md](CHANGELOG.md) and [Releases](https://github.com/Menghua-ovo/menghua-tempo/releases).

- **V3.5.3** (2027-01-02, Companion **Tempo** APK **`V2.5.5` / `20505`**): **Observability Experience, Governance Workbench & Smart Shell-Temp Synergy release** — Added event-driven Home **Power Causal Timeline** (`F02`, zero idle writes), **A/B/C Battery Health Credibility Grading** + 720px Canvas **Battery Health Poster** with native Android share sheet via Tempo APK `V2.5.5` `shareImageBase64` (`F03`), single-session auto bookmarks + 80-char user notes + **2–3 session overlapping-SOC curve comparison** (`F05`), centralized **One-Time Charging Session Policy Card** (`F08`), and **Nighttime Hold / Scheduled Full Charge Before Wake-Up** (`F13`, `NIGHT_HOLD_SOC`); introduced pre-save `old → new` **Diff Preview & Conflict-Safe Single-Step Undo** (`F01`), 8-subsystem **Ownership & Takeover Matrix** (`F04`), 7-item **Pre-Upgrade Asset Preflight Checklist** (`F06`), 21st subpage **Unified Per-App Rules Workbench** merging touch + foreground charging (`F09`), **Diagnostic Bundle Manifest Preview** with `--no-csv` & dual-redacted repro template (`F12`), and **Local Storage Retention Budget** (`N06`); eliminated 98.5% of steady-state `getprop` forks with OLED AOD safety (`PERF-V360-01`), upgraded 3-zone smart shell-temp escort with hot-shell `≥40°C` trigger & `Extreme GT AB` auto-yield/delta-guard synergy (`OPT-V360-02`), and polished foolproof stop-charge `WIRED_ONLINE` continuity & compact UI (`UX-V360-03 / U01 / U02`), backed by `445` Rust unit tests and `1,980+` WebUI checks.
- **V3.5.2** (2027-01-01, Companion **Tempo** APK **`V2.5.4` / `20504`**, standalone `ace5pro-lz4kds-zram` synced to **`v1.1.2`**): Full-stack stability, kernel safety & polish maintenance release — Fixed ColorOS RAM Expansion (`HybridSwap`) fault-out `-EIO`, `HybridSwap × crystal_sddc` slot/LRU isolation, `disksize_store` selftest UAF & `sddc_lifecycle_lock -> init_lock` AB-BA deadlock, and `cvchg.ko` Hook G canary recovery & init/exit UAF; closed all 4 `CHARGE_ENABLE=0` bypasses, `PdBoost` thermal oscillation, `mmi=0` offline deadlock, `AdspVoocAssist` screen-on caps, DTBO-free 55W reset self-lock, and non-`PKR110` defaults; root-fixed legacy-APK in-app online-update truncation (`customize.sh` post-permission delayed swap + `service.sh`/`post-fs-data.sh` `chmod` self-heal), cross-ID `low_batt` migration, and true privacy redaction in `bundle.rs`; upgraded Tempo APK to `V2.5.4` (IME inset bridge, Android 14 FUSE share staging, `<queries>` icons, split notification perms, `onDestroy` unplug summary, widget `goAsync` & `failsafe_latched`, `ShellExecutor` hardening, deterministic builds); fixed WebUI app-picker closure, 5-column Battery Details trend chart, `OTA_ALERT`, auto-dark AMOLED inversion, 17 undefined CSS vars, M3 ZRAM 3×2 grid, runtime overhead (no 200ms `getprop` / 2.5s `/proc` scans, `M01` touch dedup), Android 14 (`androidMinApi: 34`), immutable CI kernel SHAs, and `1553` automated checks.
- **V3.5.1** (2027-01-01, Companion **Tempo** APK remains `V2.5.3` / `20503`): Fixed ColorOS `16.0.10.500` hybrid ABI (`6.6.118` `zsmalloc` + C16 `mem_cgroup`) built-in `LZ4KDS` boot fallback by decoupling `zs_lookup_class_index*` imports and verifying stable upstream `_oplus` exports; fixed `100% / 125%` UI zoom text wrapping and 12-modal `--vh-unit` top-edge clipping, top-docked search/input sheets against IME occlusion, enabled always-on foreground live discharge power charting, eliminated the AMOLED active-pill left border seam, and added `chmod 0755` self-healing with structured error codes to the WebUI wrapper scripts.
- **V3.5.0** (2027-01-01, Companion **Tempo** APK `V2.5.3` / `20503`): **Menghua Tempo full rebrand, WebUI panoramic overhaul, 6 native APK extensions, and 5-KMI universal OPLUS milestone** — Rebranded to **Menghua Tempo** (`id=menghua_tempo` / `menghua-tempo-*.zip`) and **Tempo** (`com.menghua.tempo`) with lossless automatic migration from legacy `menghua_ace5pro` and old APK cleanup; synced upstream `op13-cvchg v2.6.0-beta.1` kernel hardening, expanded to a **5-KMI `cvchg.ko` matrix** (`6.6` / `6.12-kmi6` / `6.12-kmi5` production + `6.1` / `6.18` experimental) with **runtime `sysfs + Device Tree` calibration for 54+ OPLUS devices** (keeping Ace 5 Pro `PKR110` 100% deeply tuned, locking built-in `LZ4KDS` & `24811` TP XML strictly to `PKR110`, and adding cross-major-OTA stale `preinit` `.ko` boot self-healing + multi-device early-boot/compat diagnostic probes); rebuilt WebUI on a declarative Schema registry with `320px × 130%` overflow gates, default Tempo Mint dual-mode gradient theme, 4-state animated SOC ring, pearl/immersive subcards, 6-category SukiSU-style Appearance Center (Android 14+ predictive back, edge swipe back, `75%–125%` UI zoom, ignore home warnings), simple/expert density, global search, Pending Center, dedicated 20th Battery Details subpage, refreshed 5-step wizard, and 100% quiet mode when `CHARGE_ENABLE=0`; upgraded Tempo APK with one-click install/uninstall from WebUI, `2×2` zero-polling widget, long-press `App Shortcuts`, dual-button progress notification + compact/detailed toggle, silent unplug summary, pure-SDK `TempoShareProvider` sharing, and real app icons.
- **V3.3.0** (2026-12-30, APK `V2.5.2` / `20502`): Added uncompensated silicon-carbon true battery health inspection (`deep_spec,term_coeff` reversal, dual-cell delta, `Qmax`, `FV_DEC`, CSV integration trends); added fixed 9V `PD(6)` wired boost (3-class stock voter gate, zero `.ko` hooks); added 20-node live Votable inspector sheet; modularized `webui/` in Rust with single-`epoll` zero-periodic-wakeup standby; enabled true Edge-to-Edge transparent system bars in APK.
- **V3.2.0** (2026-12-29, APK `V2.5.0` / `20500`): Upgraded to 5-tab navigation + 19 push-in subpages and Appearance Center (dual Canvas wallpaper cropper, system wallpaper import, AMOLED black); unified single-toggle `LZ4KDS` with dual ColorOS 15/16/17 CRC routing; added `CHARGE_ENABLE` master switch, conflict engine, and countdown-free 5-step wizard.
- **V3.1.0** (2026-12-29): Introduced pure-source CI-built `LZ4KDS` ZRAM sideload, custom stop-charge with PLC bypass & temp 100%, cross-midnight night slow charge, per-app charging profiles, exclusive protocol presets, and `adv_info` impedance diagnostics.
- **V3.0.1** (2026-12-28): Upgraded `cvchg.ko` to `ko_abi=10` (7 hooks including Hook G DTBO-free 5A PPS); added stepped OC refresh-rate restore and custom `mx-sheet` drawers.
- **V3.0.0** (2026-12-26): Migrated core daemon to pure-`std` static Rust binary `menghua_core` (`aarch64-musl`).

</details>

<div align="center">
<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/wing-divider-dark.svg" />
    <img src="docs/images/wing-divider-light.svg" width="100%" alt="" />
  </picture>
</p>
<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/tempo-eco-badge-dark.svg" />
    <img src="docs/images/tempo-eco-badge-light.svg" height="28" alt="Menghua Tempo Ecosystem · 梦华萤律生态" />
  </picture>
</p>
</div>

## Related Projects

Overview of the Menghua Tempo open-source ecosystem (pick only what you need):

| Repository | Role & Target Devices | Description / Synergy & Exclusivity |
| :--- | :--- | :--- |
| [**`menghua-tempo`**](https://github.com/Menghua-ovo/menghua-tempo) (this repo) | **Main All-in-One Entry**<br />Universal OPLUS · Deep-Tuned for Ace 5 Pro | **Menghua Tempo** (formerly *Menghua Ace 5 Pro Toolbox*): static Rust daemon + 5-KMI `cvchg.ko` + `5+20`-page WebUI & **Tempo** APK; one-stop hub for charging control, true battery health, refresh-rate restore, touch/volume/unlock, and built-in Ace 5 Pro `LZ4KDS` |
| [**`ace5pro-dtbo-tweaker`**](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker) | **Advanced Offline Partition Tool — Tempo DTBO**<br />OnePlus Ace 5 Pro (`PKR110`) only | **Tempo DTBO**: patches `dtbo` at hardware level for full 5A PPS steps, generic 7A UFCS, SuperVOOC steps, and dual-mode refresh-rate OC (standard ≤144 Hz / AD296 true physical 218 Hz), without disabling AVB and with OTA extraction. **Optional for daily use**; bidirectional synergy with Tempo; **never relock BL after flashing** |
| [**`ace5pro-lz4kds-zram`**](https://github.com/Menghua-ovo/ace5pro-lz4kds-zram) | **Standalone ZRAM Sideload (`v1.1.2`)**<br />OnePlus Ace 5 Pro (`PKR110`) only | Pure-source CI-built GPL-2.0 `LZ4KDS + SDDC` KSU `preinit` module (CRC-routed across ColorOS 15 / 16 / `16.0.10.500` hybrid ABI / 17); for Ace 5 Pro users who **only want standalone ZRAM compression without the full toolbox**. **Mutually exclusive with built-in `lz4kds` (`rc=7` auto-yield)** |
| [**`ace5pro-pps5a-ko`**](https://github.com/Menghua-ovo/ace5pro-pps5a-ko) | **Research Archive** (Frozen)<br />OnePlus Ace 5 Pro only | Early 25-entry reversible PoC for DTBO-free 5A PPS on stock 3A DTBO (use Tempo's built-in Hook G for daily use); **never load alongside this module** |
| [`Ace5Pro-Touch-Module`](https://github.com/Menghua-ovo/Ace5Pro-Touch-Module) | **Archived** (Frozen) | Early standalone touch sampling rate module; fully merged into Menghua Tempo |
| [`ace5pro-dtbo-charging-tweaker`](https://github.com/Menghua-ovo/ace5pro-dtbo-charging-tweaker) | **Archived** (Frozen) | Early charging-only DTBO tool; superseded by **Tempo DTBO** (`ace5pro-dtbo-tweaker`) |

More docs: [apk/README.md](apk/README.md) (Tempo APK architecture & build) · [dtbo/README.md](dtbo/README.md) (DTBO synergy & AVB risks) · [CHANGELOG.md](CHANGELOG.md) · [AGENTS.md](AGENTS.md) (engineering conventions & CI gates)

## Acknowledgements

- [**枫落1911**](https://github.com/aapplle) — Author of upstream [`aapplle/op13-cvchg`](https://github.com/aapplle/op13-cvchg) (GPL-2.0). Constant-voltage charging, the 5-KMI `cvchg.ko` kernel hooks, and OPLUS Device Tree auto-calibration are synced and adapted from upstream; many thanks as well for valuable feedback throughout module iterations.
- [**WASD_Destroy**](https://github.com/WASDDestroy) — Thanks for technical support during development and inspiring ideas behind several features.

## License and Community

- **License**: Free and open-source under [GNU GPL-2.0](./LICENSE), provided **AS-IS** without warranty. Do not pay any third party for this project.
- **Maintainer**: GitHub [**@Menghua-ovo**](https://github.com/Menghua-ovo) / CoolApk [**@使一颗心免于哀伤_**](https://www.coolapk.com/u/2890594).
- **Bug Reports (Issues Preferred)**: When opening a [GitHub Issue](https://github.com/Menghua-ovo/menghua-tempo/issues), please include your device model, OS build number, `uname -r`, module & APK versions, reproduction steps, expected vs. actual behavior, and a sanitized diagnostic bundle exported from the Diagnostics tab (for charging issues, also note charger model and active voter; for UI issues, include theme, font scale, and screenshots).
- **Community Group**: QQ Group [**Project MHT**](https://qm.qq.com/q/8QIkbbEARG) (`1139289736`) — feedback and discussions welcome.
