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

<table>
  <thead>
    <tr>
      <th align="left">Release Asset</th>
      <th align="left">Purpose &amp; Installation</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td><strong><code>menghua-tempo-&lt;version&gt;.zip</code></strong></td>
      <td><strong>Main module — Menghua Tempo (Required)</strong>. Download from <a href="https://github.com/Menghua-ovo/menghua-tempo/releases/latest">Releases</a>, flash via KernelSU / APatch / Magisk, and reboot. The companion APK is bundled inside the ZIP and can be installed, updated, or uninstalled anytime in one click via the first-run wizard or WebUI <em>Settings → Tempo App Launcher</em>.</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><strong><code>menghua-tempo-&lt;version&gt;.apk</code></strong></td>
      <td><strong>Companion app — Tempo (Optional)</strong>. Adds a zero-polling <code>2×2</code> home-screen widget, long-press app icon shortcuts, Quick Settings tile, dual-button charging progress notification, silent unplug summary, native system share sheet for diagnostic bundles, and real app icons. <strong>Installing the APK alone cannot replace the main module.</strong></td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>Source code (zip / tar.gz)</code></td>
      <td>Auto-generated GitHub source archive — <strong>not a flashable module ZIP</strong>. Do not flash it.</td>
    </tr>
  </tbody>
</table>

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

<table>
  <thead>
    <tr>
      <th align="left">Tier</th>
      <th align="left">Supported Devices</th>
      <th align="left">Charging Control &amp; Kernel Hooks</th>
      <th align="left">System Enhancements &amp; Independent Features</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td><strong>🎯 Flagship Deep-Tuned</strong></td>
      <td><strong>OnePlus Ace 5 Pro (<code>PKR110</code>)</strong><br />ColorOS 15–17</td>
      <td>Full flagship tuning: closed-loop CV &amp; thermal control for UFCS / PPS / SuperVOOC, DTBO-free 55W PPS (Hook G measured at 44.4 W), <strong>Tempo DTBO</strong> 7A UFCS / 5A PPS step synergy, fixed 9V PD boost, uncompensated silicon-carbon health analysis, and 20-node Votable inspection</td>
      <td><strong>Full suite unlocked</strong>: <strong>exclusive built-in dual-variant <code>LZ4KDS + SDDC</code> ZRAM sideload</strong> (CRC-routed across C15 / C16 / <code>16.0.10.500</code> hybrid ABI / C17 + cross-major-OTA boot self-healing), <code>24811</code> anti-touch-drop TP XML mount, touch sampling rate, screen-on refresh-rate restore (external daemon yield + optical fingerprint LHBM avoidance), media volume steps, battery capacity unlock, and 1% anti-super-power-saving</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><strong>🌐 OPLUS Universal</strong></td>
      <td><strong>OnePlus / OPPO / Realme <code>oplus_chg</code> devices</strong><br />ColorOS / RealmeUI (Android 14–17, covering 54+ models such as OnePlus 12/13/13T/15, Ace 3/3 Pro/5/6, Find X7/X8/X9, GT5 Pro/GT6/GT7 Pro/Neo7, etc.)</td>
      <td>Zero-static-table runtime calibration from local <code>sysfs + Device Tree</code> (1S/2S cell topology, full-charge voltage, current ceiling, thermal zones); automatically loads the 7-hook <code>cvchg.ko</code> when matching the 5-KMI matrix (including dynamic DTBO-free 5A PPS probing)</td>
      <td><strong>Universal features unlocked out of the box</strong>: <code>touchHidlTest</code> global/per-app touch sampling rate, media volume steps, dynamic <code>SurfaceFlinger</code> refresh-rate restore, 1% anti-super-power-saving, stock-kernel ZRAM size &amp; algorithm, and DT-probed battery unlock / true health / 9V PD boost.<br />🔒 <em>Hard safety lock: built-in <code>LZ4KDS</code> <code>.ko</code> sideload and <code>24811</code> static TP XML are physically locked to <code>PKR110</code> and automatically hidden/skipped on other devices</em></td>
    </tr>
  </tbody>
</table>

### Built-in 5-KMI Kernel Module (`cvchg.ko` · `ko_abi=10`) Matrix

<table>
  <thead>
    <tr>
      <th align="left">Support Level</th>
      <th align="left">GKI KMI Key</th>
      <th align="left">Typical Android / Kernel Generation</th>
      <th align="left">Runtime Behavior</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td><strong>Production</strong></td>
      <td><code>6.6-android15-8-4k</code><br /><code>6.12-android16-6-4k</code><br /><code>6.12-android16-5-4k</code></td>
      <td>Android 15–17 (Linux 6.6 / 6.12)</td>
      <td>Auto-loads matching <code>bin/ko/&lt;kmi&gt;.ko</code>, enabling full-charge voter suppression, step-tail override, 49.5°C WARM relaxation, PDO self-heal, SVOOC coordination, protection-IC temp probe, and Hook G DTBO-free 5A PPS</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><strong>Experimental</strong></td>
      <td><code>6.1-android14-11-4k</code><br /><code>6.18-android17-5-4k</code></td>
      <td>Android 14 (Linux 6.1) / Android 17 (Linux 6.18)</td>
      <td>Activated after dual <code>uname -r</code> + <code>/proc/version</code> verification and dual-canary checks; automatically falls back to userspace if probes fail</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><strong>Other / Custom Kernels</strong></td>
      <td>Non-matching KMI or <code>CHARGE_ENABLE=0</code></td>
      <td>Any arm64 4K environment</td>
      <td><strong>Fail-Closed fallback to pure userspace</strong> (or stock handoff); charging proceeds normally with clear diagnostics and zero false-alarm spam</td>
    </tr>
  </tbody>
</table>

## Installation and First-Time Setup

1. Flash `menghua-tempo-<version>.zip` in KernelSU / APatch / Magisk, reboot, and open the module WebUI. First launch presents a **5-step Environment Check & Setup Wizard** (9-point hardware/kernel/health probe, starter charging profile, system enhancements, and live theme preview). If you want a desktop launcher entry, install the **Tempo** app in one click from the wizard, *Settings → Tempo App Launcher*, or the manager's module **Action** button.
2. Open the **Status** tab to monitor real-time power, cell temperature, the 4-state animated SOC ring, and active throttling reason (tap **Voters ›** to inspect the winning kernel Votable client; tap the SOC ring or Battery Core card to open the dedicated **Battery Details** subpage for uncompensated health and dual-cell voltage delta).
3. Open the **Charging** tab to pick from 4 scenario presets, configure custom stop-charge SOC (70–95%), overnight slow charging, or per-app foreground charging rules. Turning off the top **Master Charging Switch** (`CHARGE_ENABLE=0`) immediately unloads `cvchg.ko` and mutes 100% of charging/KO alerts while keeping touch, ZRAM, refresh rate, and other independent features active.
4. Use the top-bar **Global Search** button to jump directly to any setting across all 20 subpages by keyword or abbreviation (e.g., `ICL`, `PPS`, `ZRAM`, `144`, `zoom`, `wallpaper`).

### What Changes on First Install?

Below are the source factory defaults for a clean install. Upgrade flashes, install-time conflict yields, and first-run wizard selections preserve or adjust your active values—always check WebUI live readback as the source of truth:

<table>
  <thead>
    <tr>
      <th align="left">Feature Domain</th>
      <th align="left">Clean-Install Default</th>
      <th align="left">Notes</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td><strong>Charging Control &amp; Screen-On Fast Charge</strong></td>
      <td><strong>Enabled</strong></td>
      <td>Screen-on cap defaults to <code>8000 mA</code>; DTBO-free 5A PPS (Hook G) adapts automatically. Actual wattage depends on phone, cable, and charger</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><strong>Fixed 9V PD Boost / Stop-Charge / Night Slow Charge</strong></td>
      <td><strong>Disabled</strong></td>
      <td>Opt-in on the Charging tab; does not alter daily plug/unplug behavior by default</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><strong>Battery Capacity Unlock</strong></td>
      <td><strong>Enabled (software shutdown <code>2800 mV</code> only)</strong></td>
      <td>Includes <code>50 mV</code> low-voltage drop guard and <code>uvctl</code> yield; modifying gauge <code>TERM</code> voltage defaults to off</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><strong>Touch Sampling Rate &amp; Media Volume Steps</strong></td>
      <td><strong>Touch <code>360 Hz</code> / Volume <code>30 steps</code></strong></td>
      <td>Automatically yields and disables the corresponding feature during install if another touch or volume module is detected</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><strong>ZRAM Compression / Refresh-Rate Restore / Anti-Super-Power-Save</strong></td>
      <td><strong>Disabled (not taken over)</strong></td>
      <td>Opt-in on the Features tab; selecting <code>lz4kds</code> on Ace 5 Pro automatically stages KSU <code>preinit</code> sideloading</td>
    </tr>
  </tbody>
</table>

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

<table>
  <thead>
    <tr>
      <th align="left">Category</th>
      <th align="left">Feature</th>
      <th align="left">Details</th>
      <th align="left">Default / Scope</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td>🦀 Core</td>
      <td>Static Rust Daemon + 5-KMI Kernel</td>
      <td><code>menghua_core</code> pure-<code>std</code> static binary (<code>aarch64-musl</code>, zero external crates, single-<code>epoll</code> zero-periodic-wakeup standby) paired with 5-KMI <code>cvchg.ko</code> (<code>ko_abi=10</code>) and runtime OPLUS Device Tree calibration</td>
      <td>Built-in · All OPLUS</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>⚡ Charging</td>
      <td>Closed-Loop CV &amp; SuperVOOC Coordination</td>
      <td>Closed-loop CV and velocity-form PI thermal control across UFCS / PPS / SuperVOOC (target 30.0–49.5°C, unified 49.5°C stock handoff / ≤48.0°C hysteresis resume, preserves 51.0°C+ hardware over-temp cutoff) plus triple-latched over-voltage failsafe</td>
      <td>Enabled · All OPLUS</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td></td>
      <td>DTBO-Free 5A PPS (Hook G)</td>
      <td>Runtime cell-OCP alignment on stock 3A DTBO with atomic revert on unload/release; measured <strong>44.40 W / <code>ibat=5042 mA</code></strong> peak on Ace 5 Pro</td>
      <td>Enabled · Auto-skips on 5A DTBO</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td></td>
      <td>Fixed 9V PD Wired Boost</td>
      <td>Controlled <code>WIRED_ICL</code> / <code>WIRED_FCC</code> boost only on <code>PD(6)</code> with <code>VBUS ≥ 8000 mV</code> (3-class stock safety voter gate, zero <code>.ko</code> hooks, never triggers on 5V USB ports)</td>
      <td>Disabled · Opt-in</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td></td>
      <td>Screen-On Cap / Stop-Charge / Night Mode / Per-App</td>
      <td>Independent screen-on (<code>8A</code> default) &amp; screen-off caps; 70–95% stop-charge (PLC bypass preferred) + one-time 100% temp full; cross-midnight night slow charge; foreground app profiles; one-shot exclusive protocol preset</td>
      <td>Screen-on enabled; others opt-in</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>🔋 Battery</td>
      <td>Silicon-Carbon True Health &amp; Voter Inspector</td>
      <td>Dedicated <em>Battery Details</em> subpage: parses DT <code>deep_spec,term_coeff</code> and active termination voltage to estimate <strong>uncompensated raw SOH / FCC</strong> with <strong>A/B/C credibility grading</strong> and one-tap <strong>720px shareable Battery Health Poster</strong>, alongside dual-cell voltage delta, chemical <code>Qmax</code>, cycle <code>FV_DEC</code>, and CSV coulomb-integration trends; live 20-node Votable inspector sheet with plain-language conclusions</td>
      <td>Read-only zero polling · Auto-probed</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td></td>
      <td>Capacity Unlock &amp; Anti-Super-Power-Save</td>
      <td>Software shutdown voltage (<code>2800 mV</code> default with <code>50 mV</code> brownout guard &amp; DDRC sync) + optional gauge <code>TERM</code> voltage; 1% anti-super-power-save (<code>native</code> / <code>dumpsys</code>)</td>
      <td>Unlock enabled · Hold disabled</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>🖥️ Display</td>
      <td>Screen-On / Unlock OC Refresh-Rate Restore</td>
      <td>Dynamically parses live <code>SurfaceFlinger</code> modes and restores overclocked refresh rates via stepped springboard after configurable wake delay (<code>800 ms</code> default); includes external OC daemon auto-yield (<code>skip:external_oc_daemon</code>) and bounded optical-fingerprint LHBM avoidance + re-kick</td>
      <td>Disabled · Universal OPLUS</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>👆 Touch</td>
      <td>Global &amp; Per-App Touch Sampling Rate</td>
      <td>Live 60–1000 Hz <code>touchHidlTest</code> dispatch + foreground per-app overrides; Ace 5 Pro additionally supports Fail-Closed <code>24811</code> anti-drop TP XML mount</td>
      <td><code>360 Hz</code> default · Universal OPLUS</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>🔊 Audio</td>
      <td>Fine-Grained Media Volume Steps</td>
      <td>Stock / 30 steps / 50 steps / custom 5–100 steps (via <code>system.prop</code>, takes effect on reboot)</td>
      <td><code>30 steps</code> default · Universal</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>🧠 Memory</td>
      <td>Universal ZRAM &amp; Built-in <code>LZ4KDS</code></td>
      <td>Stock-kernel ZRAM sizing &amp; algorithm switching across devices; <strong>Ace 5 Pro (<code>PKR110</code>) exclusive single-toggle dual-variant <code>LZ4KDS + SDDC</code> KSU <code>preinit</code> sideload</strong> (CRC auto-routed across C15 / C16 / <code>16.0.10.500</code> hybrid ABI / C17 + <strong>boot-time stale-variant self-healing across major ColorOS OTAs</strong>, live <code>sddc_stat</code> deduplication savings, and <code>rc=7</code> yield when standalone module is active)</td>
      <td>Disabled · <code>LZ4KDS</code> hard-locked to <code>PKR110</code></td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>🎨 UI</td>
      <td>5-Tab + 21-Subpage WebUI &amp; 6-Category Theme Center</td>
      <td>Schema-registry-driven navigation with 21 push-in subpages (including the <strong>Unified App Rules Workbench</strong>, pre-save <code>old → new</code> Diff preview + single-step conflict-safe undo, and Home event-driven <strong>Power Causal Timeline</strong>); ships with the <strong>Tempo Mint</strong> dual-mode gradient theme and 4-state animated SOC ring; 6-category Appearance Center covering <strong>Color</strong> (pearl vs immersive subcards), <strong>Background</strong> (dual global/hero wallpaper cropper + system wallpaper import), <strong>Home Cards</strong>, <strong>Gestures</strong> (Android 14+ predictive back, edge swipe back, cross-axis paging, <code>75%–125%</code> global UI zoom), <strong>Interface Details</strong> (simple/expert density, system font-scale sync, ignore home warnings), and <strong>Theme Combos</strong>, plus instant global search, Pending Center, and Home Customizer</td>
      <td>Built-in</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>📱 App</td>
      <td>Companion <strong>Tempo</strong> APK (<code>V2.6.0</code>) — 6 Native Powers</td>
      <td>One-click install/uninstall from WebUI Settings; zero-polling <code>2×2</code> home-screen widget (<code>updatePeriodMillis=0</code>); long-press <code>App Shortcuts</code>; debounce-guarded Quick Settings tile; dual-action charging progress notification (compact/detailed live toggle); silent one-line unplug charging summary; pure-SDK <code>TempoShareProvider</code> bundle &amp; Battery Health Poster PNG sharing (<code>shareImageBase64</code>) and real color app icons</td>
      <td>Optional · Bundled in ZIP</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>🩺 Diagnostics</td>
      <td>Governance / Session Compare / Sanitized Bundle</td>
      <td>8-subsystem <strong>Ownership &amp; Takeover Matrix</strong>, 7-item <strong>Pre-Upgrade Asset Preflight</strong>, local storage retention budget &amp; auto-pruning; multi-axis session curves with auto bookmarks, user notes &amp; <strong>2–3 session overlapping-SOC comparison</strong>; <code>adv_info</code> impedance &amp; 6-domain conflict scanner; one-click redacted <code>.tar.gz</code> diagnostic bundle with manifest preview, optional <code>--no-csv</code>, and dual-redacted repro template (<code>00_repro_note.txt</code>)</td>
      <td>Built-in</td>
    </tr>
  </tbody>
</table>

## 5A PPS Route Comparison (Ace 5 Pro Only)

Not sure whether to use the built-in DTBO-free Hook G patch or flash a modified 5A DTBO with **Tempo DTBO** on OnePlus Ace 5 Pro (`PKR110`)?

<table>
  <thead>
    <tr>
      <th align="left">Dimension</th>
      <th align="left">Stock 3A DTBO + Built-in Hook G (<code>PPS_55W_KO_ENABLE=1</code>)</th>
      <th align="left">Companion <a href="https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker"><strong>Tempo DTBO</strong> (<code>ace5pro-dtbo-tweaker</code>)</a> Patched 5A DTBO</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td><strong>Partition Modification</strong></td>
      <td>❌ <strong>Zero partition edits</strong> (pure runtime kernel hook; reverts atomically on unload/disable)</td>
      <td>⚠️ Flashes <code>dtbo</code> partition (unlocked BL without disabling AVB; <strong>never relock BL</strong>)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><strong>Measured PKR110 Output</strong></td>
      <td>Peak <strong>44.40 W / <code>ibat=5042 mA</code></strong>, reverts cleanly to <code>4400 mA</code> on release</td>
      <td>Full hardware 5A / ~55 W ceiling, ~+3 W extra headroom on step curves</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><strong>Generic 7A UFCS / Display OC</strong></td>
      <td>❌ Not included (keeps stock DTBO tables)</td>
      <td>✅ <strong>Also unlocks</strong> generic 7A UFCS, SuperVOOC steps, and dual-mode refresh-rate OC (standard ≤144 Hz / AD296 true physical 218 Hz)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><strong>Post-OTA Maintenance</strong></td>
      <td>✅ Zero re-flashing needed within the same KMI</td>
      <td>⚠️ Regenerate &amp; re-flash via Tempo DTBO after system OTAs overwrite <code>dtbo</code> (one-tap cross-app jump supported)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><strong>Auto-Yield Behavior</strong></td>
      <td>Automatically detects patched 5A DTBO, skips hook with <strong>zero double-writes</strong></td>
      <td>Seamless bidirectional synergy with Tempo thermal control, OV failsafe, and refresh-rate restore</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><strong>Best For</strong></td>
      <td><strong>Most users</strong>: zero partition risk, plug-and-play 5A PPS</td>
      <td>Enthusiasts who also want generic 7A UFCS or display refresh-rate overclocking</td>
    </tr>
  </tbody>
</table>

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

<table>
  <thead>
    <tr>
      <th align="left">Question</th>
      <th align="left">Answer</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td>Does this work on OnePlus / OPPO / Realme phones other than Ace 5 Pro?</td>
      <td>Yes. Starting with <code>V3.5.0</code>, Tempo ships a <strong>5-KMI <code>cvchg.ko</code> matrix (GKI 6.1 / 6.6 / 6.12 / 6.18)</strong> and runtime Device Tree calibration across 54+ OPLUS models. Charging control, DTBO-free 5A PPS (where driver-compatible), touch sampling rate, volume steps, dynamic refresh-rate restore, 1% hold, generic ZRAM, and DT-probed battery unlock / true health work universally. Only <strong>built-in <code>LZ4KDS</code> sideload</strong> and <strong><code>24811</code> TP XML</strong> are physically locked to Ace 5 Pro (<code>PKR110</code>) and skipped safely on other models.</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>Do I need to uninstall the old <em>Menghua Ace 5 Pro Toolbox</em> before upgrading?</td>
      <td><strong>No.</strong> Flash <code>menghua-tempo-&lt;version&gt;.zip</code> directly and reboot. <code>customize.sh</code> automatically migrates configs, touch/charging rules, logs, and custom wallpapers from <code>menghua_ace5pro</code> to <code>menghua_tempo</code>, and uninstalls the legacy companion package <code>com.menghua.ace5pro</code> (while Tempo inherits its notification/tile prefs).</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>Does it conflict with upstream <code>op13-cvchg</code> or byby's charging modules?</td>
      <td>Yes. Both this module and <code>op13-cvchg</code> load kernel module <code>cvchg</code> and operate on <code>oplus-votable</code>. Enable strictly one charging controller at a time.</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>Should I turn off ColorOS <em>Smart Charging Protection</em> and <em>Charging Limit</em> when using Tempo's Stop-Charge? What does <em>Prefer PLC Bypass</em> mean?</td>
      <td><strong>Yes—turning off both stock switches is recommended.</strong> Leaving them on together is safe (unlike running two root charging modules), but the lower ceiling always wins: e.g., if Tempo is set to <code>90%</code> while ColorOS <em>Smart Charging Protection</em> activates overnight, the OS will still pause charging early at <code>80%</code> and block Tempo's <em>One-Time 100% Full Charge</em>. Also, <em>Prefer PLC Bypass (<code>plc_or_suspend</code>)</em> means <strong>if ColorOS Game Assistant hardware PLC bypass is already active at the target SOC, Tempo preserves it without cutting power; during normal standby without PLC, Tempo pauses charging safely via <code>mmi_charging_enable=0</code></strong> (it does not force hardware PLC on the home screen).</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>ColorOS Game Assistant already has built-in <em>Bypass Charging</em>—should I also enable Tempo's <em>Per-App Foreground Charging</em>?</td>
      <td><strong>Pick based on your apps—even if both are enabled, they never fight.</strong> Game Assistant triggers <strong>native hardware-level PLC direct power</strong> (near-zero battery current), and Tempo automatically yields (<code>PLC_BYPASS_HOLD</code>) whenever <code>plc_on</code> is detected, resuming smoothly after you exit the game. If you <strong>only want bypass in supported games</strong>, stock Game Assistant PLC gives the best direct-power experience; if you want <strong>automatic foreground/background switching across non-game apps</strong> (short videos, livestreams, navigation, video calls) via gentle thermal targets, current caps, or <code>mmi</code> pause-charge (with auto-recharge below your minimum SOC floor), enable Tempo's Per-App Charging.</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>If I turn off the Master Charging Switch (<code>CHARGE_ENABLE=0</code>), do ZRAM, touch, and refresh-rate restore still work?</td>
      <td>Yes. Disabling <code>CHARGE_ENABLE</code> unloads <code>cvchg.ko</code>, releases all charging nodes, and silences 100% of charging/KO alerts on the Home tab; all independent system features continue running according to their own switches.</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>Will built-in <code>lz4kds</code> conflict with standalone <code>ace5pro-lz4kds-zram</code>? What happens after a major ColorOS OTA?</td>
      <td>No conflict. The ZIP root never contains <code>preinit/</code> and ZRAM defaults to off; <code>preinit</code> is staged only on <code>PKR110</code> when opted in and all gates pass, yielding automatically (<code>rc=7</code>) if the standalone module is active. After a major ColorOS 16 → 17 OTA, <code>V3.5.0</code> boot reconciliation automatically detects stale <code>c16.ko</code>, atomically replaces it with <code>c17.ko</code>, and refreshes <code>ksud initrc</code> so one reboot restores it.</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>Why is "Uncompensated Raw Health" in Battery Details lower than System Settings?</td>
      <td>Some OPLUS silicon-carbon devices define <code>deep_spec,term_coeff</code> in Device Tree, adding a positive offset to displayed SOH and capping at <code>100%</code>. Tempo reverses that integer formula read-only to show the uncompensated baseline; if battery unlock lowers termination voltage below the table's minimum threshold (e.g., <code>2800 mV &lt; 3000 mV</code>), Tempo applies zero offset so it never under-reports.</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>Is slower charging above 80% or in cold temperatures caused by module throttling?</td>
      <td>That is normal lithium-ion electrochemistry: current tapers naturally in the Constant Voltage (CV) phase (above 85% the module only steps down, never up), and cold cells have higher internal resistance causing voltage to hit CV earlier. Tap <strong>Voters ›</strong> on the Home limit bar anytime to verify whether the limiter is Tempo thermal control or a stock gauge voter.</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td>Where are logs and diagnostic bundles, and what should I attach to bug reports?</td>
      <td>Tap <strong>Export Sanitized Diagnostic Bundle</strong> under <em>Diagnostics → Logs &amp; Maintenance</em> (saves to <code>/sdcard/Download/</code> with one-tap Android share via Tempo App; serial numbers, IMEI, MACs, and private third-party app lists are redacted), or attach model, build number, <code>uname -r</code>, repro steps, and <code>/data/adb/modules/menghua_tempo/logs/menghua_tempo.log</code>.</td>
    </tr>
  </tbody>
</table>

</details>

<details>
<summary><b>Click to expand: Config Quick Reference (see comments in <code>menghua_tempo.conf</code> for full list)</b></summary>

Edits made via WebUI hot-reload within 1–2 seconds via `inotify`; protocol toggle changes require unplugging and replugging the charger.

<table>
  <thead>
    <tr>
      <th align="left">Key</th>
      <th align="left">Default</th>
      <th align="left">Description</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td><code>CHARGE_ENABLE</code></td>
      <td><code>1</code></td>
      <td>Master charging takeover toggle (<code>0</code> releases all charging nodes, unloads <code>cvchg.ko</code>, and mutes charging alerts while keeping independent features)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>PPS_5A_ENABLE</code></td>
      <td><code>1</code></td>
      <td>Allow 5A PPS ceiling; <code>0</code> caps at <code>3000 mA</code></td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>PPS_55W_KO_ENABLE</code></td>
      <td><code>1</code></td>
      <td>DTBO-free 5A PPS kernel Hook G toggle (auto-skips on patched 5A DTBO)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>PD_WIRED_BOOST_ENABLE</code></td>
      <td><code>0</code></td>
      <td>Fixed 9V PD wired boost toggle (off by default; activates only on <code>PD(6)</code> ≥ <code>8000 mV</code>, zero <code>.ko</code> hooks)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>PD_WIRED_ICL_MA</code> / <code>PD_WIRED_FCC_MA</code></td>
      <td><code>2200</code> / <code>2200</code></td>
      <td>Fixed PD boost input limit (<code>1000–3000 mA</code>) / battery current limit (<code>1000–4500 mA</code>)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>PPS_CAP_MAX</code> / <code>UFCS_CAP_MAX</code> / <code>SVOOC_CAP_MAX</code></td>
      <td><code>5000</code> / <code>13700</code> / <code>9100</code></td>
      <td>Per-protocol current ceilings in mA (auto-clamped to runtime DT safety bounds on non-PKR110 models)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>SETPOINT</code> / <code>PPS_SETPOINT</code></td>
      <td><code>4560</code> / <code>4550</code></td>
      <td>CV target in single-cell equivalent mV (auto-aligned with DT <code>vbat_full_mv</code> on other OPLUS devices)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>THERMAL_TARGET</code></td>
      <td><code>500</code></td>
      <td>Thermal target (<code>0.1°C</code>, valid <code>30.0–49.5°C</code>, clamped at <code>49.5°C</code> at runtime)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>ENGAGE_MAX_TEMP</code> / <code>ENGAGE_RESUME_TEMP</code></td>
      <td><code>495</code> / <code>480</code></td>
      <td>Unified stock thermal handoff (<code>49.5°C</code>) / hysteresis resume (<code>48.0°C</code>)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>BRIGHT_SCREEN_CAP_ENABLE</code></td>
      <td><code>1</code></td>
      <td>Screen-on fast-charge limit toggle (enabled by default)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>BRIGHT_SCREEN_CAP_MAX</code> / <code>SCREEN_OFF_CAP_MAX</code></td>
      <td><code>8000</code> / <code>13700</code></td>
      <td>Screen-on / screen-off current caps (mA)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>CHARGE_LIMIT_ENABLE</code> / <code>_SOC</code> / <code>_HYST</code> / <code>_MODE</code></td>
      <td><code>0</code> / <code>85</code> / <code>3</code> / <code>plc_or_suspend</code></td>
      <td>Stop-charge toggle / target SOC (<code>70–95%</code>) / hysteresis (<code>1–10%</code>) / PLC bypass-preferred mode</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>NIGHT_MODE_ENABLE</code> / <code>_START_HM</code> / <code>_END_HM</code> / <code>NIGHT_HOLD_SOC</code></td>
      <td><code>0</code> / <code>23:00</code> / <code>07:00</code> / <code>0</code></td>
      <td>Scheduled / overnight slow-charging window + optional nighttime hold SOC (<code>0</code> = off, <code>70–95%</code> pauses overnight and auto-releases at <code>NIGHT_END_HM</code> to hit <code>100%</code> before wake-up)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>SHELL_TEMP_INJECT</code> / <code>SHELL_TEMP_INJECT_VAL</code></td>
      <td><code>1</code> / <code>360</code></td>
      <td>3-zone (<code>shell_back/front/frame</code>) smart gated shell-temp escort (<code>36.0°C</code>; triggers on cell warmup or shell <code>≥40.0°C</code>, auto-yields to external low-temp modules like <code>Extreme GT AB</code> and guards <code>|ΔT| &lt; 15.0°C</code>)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>APP_CHARGE_ENABLE</code></td>
      <td><code>0</code></td>
      <td>Per-app foreground charging policy toggle (<code>default</code> / <code>gentle</code> / <code>cap</code> / <code>bypass</code>)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>SHUTDOWN_ENABLE</code> / <code>GAUGE_SHUTDOWN_VOLTAGE</code></td>
      <td><code>1</code> / <code>2800</code></td>
      <td>Battery unlock toggle and software shutdown voltage (<code>2600–3100 mV</code>, with <code>50 mV</code> brownout guard)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>SHUTDOWN_TERM_ENABLE</code> / <code>GAUGE_TERM_VOLTAGE</code></td>
      <td><code>0</code> / <code>2800</code></td>
      <td>Advanced: also adjust gauge <code>TERM</code> voltage (disabled by default)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>LOW_BATT_HOLD_ENABLE</code> / <code>_MODE</code></td>
      <td><code>0</code> / <code>native</code></td>
      <td>1% anti-super-power-saving toggle and mode (<code>native</code> / <code>dumpsys</code>)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>DISPLAY_OC_RESTORE_ENABLE</code> / <code>_TARGET_HZ</code> / <code>_DELAY_MS</code></td>
      <td><code>0</code> / <code>0</code> / <code>800</code></td>
      <td>Screen-on/unlock OC refresh-rate springboard toggle / target Hz (<code>0</code> = highest available) / fingerprint-avoidance delay</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>TOUCH_ENABLE</code> / <code>TOUCH_RATE</code></td>
      <td><code>1</code> / <code>360</code></td>
      <td>Touch sampling rate toggle and global baseline (<code>60–1000 Hz</code>)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>MEDIA_VOLUME_STEPS</code></td>
      <td><code>30</code></td>
      <td>Media volume steps (<code>0</code> = stock 15 steps, <code>5–100</code> configurable)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>ZRAM_ENABLE</code> / <code>ZRAM_ALGO</code></td>
      <td><code>0</code> / <code>zstd</code></td>
      <td>ZRAM toggle and compression algorithm (selecting <code>lz4kds</code>/<code>lz4kd</code> on Ace 5 Pro stages KSU <code>preinit</code> sideload)</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><code>CSV_MAX_FILES</code> / <code>LOG_BUDGET_MB</code></td>
      <td><code>60</code> / <code>20</code></td>
      <td>Max retained charging CSV count (<code>10–500</code>) and local logs + CSV + diagnostic export storage budget (<code>5–200 MiB</code>, Tempo-owned files only)</td>
    </tr>
  </tbody>
</table>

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

<table>
  <thead>
    <tr>
      <th align="left">Repository</th>
      <th align="left">Role &amp; Target Devices</th>
      <th align="left">Description / Synergy &amp; Exclusivity</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td><a href="https://github.com/Menghua-ovo/menghua-tempo"><strong><code>menghua-tempo</code></strong></a> (this repo)</td>
      <td><strong>Main All-in-One Entry</strong><br />Universal OPLUS · Deep-Tuned for Ace 5 Pro</td>
      <td><strong>Menghua Tempo</strong> (formerly <em>Menghua Ace 5 Pro Toolbox</em>): static Rust daemon + 5-KMI <code>cvchg.ko</code> + <code>5+20</code>-page WebUI &amp; <strong>Tempo</strong> APK; one-stop hub for charging control, true battery health, refresh-rate restore, touch/volume/unlock, and built-in Ace 5 Pro <code>LZ4KDS</code></td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><a href="https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker"><strong><code>ace5pro-dtbo-tweaker</code></strong></a></td>
      <td><strong>Advanced Offline Partition Tool — Tempo DTBO</strong><br />OnePlus Ace 5 Pro (<code>PKR110</code>) only</td>
      <td><strong>Tempo DTBO</strong>: patches <code>dtbo</code> at hardware level for full 5A PPS steps, generic 7A UFCS, SuperVOOC steps, and dual-mode refresh-rate OC (standard ≤144 Hz / AD296 true physical 218 Hz), without disabling AVB and with OTA extraction. <strong>Optional for daily use</strong>; bidirectional synergy with Tempo; <strong>never relock BL after flashing</strong></td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><a href="https://github.com/Menghua-ovo/ace5pro-lz4kds-zram"><strong><code>ace5pro-lz4kds-zram</code></strong></a></td>
      <td><strong>Standalone ZRAM Sideload (<code>v1.1.2</code>)</strong><br />OnePlus Ace 5 Pro (<code>PKR110</code>) only</td>
      <td>Pure-source CI-built GPL-2.0 <code>LZ4KDS + SDDC</code> KSU <code>preinit</code> module (CRC-routed across ColorOS 15 / 16 / <code>16.0.10.500</code> hybrid ABI / 17); for Ace 5 Pro users who <strong>only want standalone ZRAM compression without the full toolbox</strong>. <strong>Mutually exclusive with built-in <code>lz4kds</code> (<code>rc=7</code> auto-yield)</strong></td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><a href="https://github.com/Menghua-ovo/ace5pro-pps5a-ko"><strong><code>ace5pro-pps5a-ko</code></strong></a></td>
      <td><strong>Research Archive</strong> (Frozen)<br />OnePlus Ace 5 Pro only</td>
      <td>Early 25-entry reversible PoC for DTBO-free 5A PPS on stock 3A DTBO (use Tempo's built-in Hook G for daily use); <strong>never load alongside this module</strong></td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><a href="https://github.com/Menghua-ovo/Ace5Pro-Touch-Module"><code>Ace5Pro-Touch-Module</code></a></td>
      <td><strong>Archived</strong> (Frozen)</td>
      <td>Early standalone touch sampling rate module; fully merged into Menghua Tempo</td>
    </tr>
  </tbody>
  <tbody>
    <tr>
      <td><a href="https://github.com/Menghua-ovo/ace5pro-dtbo-charging-tweaker"><code>ace5pro-dtbo-charging-tweaker</code></a></td>
      <td><strong>Archived</strong> (Frozen)</td>
      <td>Early charging-only DTBO tool; superseded by <strong>Tempo DTBO</strong> (<code>ace5pro-dtbo-tweaker</code>)</td>
    </tr>
  </tbody>
</table>

More docs: [apk/README.md](apk/README.md) (Tempo APK architecture & build) · [dtbo/README.md](dtbo/README.md) (DTBO synergy & AVB risks) · [CHANGELOG.md](CHANGELOG.md) · [AGENTS.md](AGENTS.md) (engineering conventions & CI gates)

## Acknowledgements

- [**枫落1911**](https://github.com/aapplle) — Author of upstream [`aapplle/op13-cvchg`](https://github.com/aapplle/op13-cvchg) (GPL-2.0). Constant-voltage charging, the 5-KMI `cvchg.ko` kernel hooks, and OPLUS Device Tree auto-calibration are synced and adapted from upstream; many thanks as well for valuable feedback throughout module iterations.
- [**WASD_Destroy**](https://github.com/WASDDestroy) — Thanks for technical support during development and inspiring ideas behind several features.

## License and Community

- **License**: Free and open-source under [GNU GPL-2.0](./LICENSE), provided **AS-IS** without warranty. Do not pay any third party for this project.
- **Maintainer**: GitHub [**@Menghua-ovo**](https://github.com/Menghua-ovo) / CoolApk [**@使一颗心免于哀伤_**](https://www.coolapk.com/u/2890594).
- **Bug Reports (Issues Preferred)**: When opening a [GitHub Issue](https://github.com/Menghua-ovo/menghua-tempo/issues), please include your device model, OS build number, `uname -r`, module & APK versions, reproduction steps, expected vs. actual behavior, and a sanitized diagnostic bundle exported from the Diagnostics tab (for charging issues, also note charger model and active voter; for UI issues, include theme, font scale, and screenshots).
- **Community Group**: QQ Group [**Project MHT**](https://qm.qq.com/q/8QIkbbEARG) (`1139289736`) — feedback and discussions welcome.
