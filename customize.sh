#!/system/bin/sh
SKIPUNZIP=0
_ver=$(awk -F= '$1=="version"{print $2; exit}' "$MODPATH/module.prop" 2>/dev/null | tr -d '\r ')
[ -n "$_ver" ] || _ver="V2.0.0"
_model=""
_device=""
if command -v getprop >/dev/null 2>&1; then
    _model=$(getprop ro.product.model 2>/dev/null)
    _device=$(getprop ro.product.device 2>/dev/null)
fi

ui_print "- 梦华 Ace 5 Pro 工具箱（Menghua Tool for Ace 5 Pro / MHT）${_ver}"
ui_print "- 当前设备: ${_model:-未知} / ${_device:-未知}"
case "$_model$_device" in
    *PKR110*|*Ace5Pro*|*Ace\ 5\ Pro*|*ace5pro*) ;;
    *) ui_print "- 警告: 未识别到 PKR110，默认电压/电流按 Ace 5 Pro 设定，请确认机型后再使用" ;;
esac
ui_print "- 内置组件: menghua_core（Rust 主控）/ charge_monitor / touch / zram / volume / webui_config"
ui_print "- menghua_core: UFCS/PPS 恒压、5A PPS、解容、亮屏快充、智能温控、触控采样率、ZRAM、媒体音量与防超级省电"
ui_print "- charge_monitor: 充电曲线 CSV 记录、会话历史与 WebUI 图表"
ui_print "- touch: 触控 XML 覆盖 + 120/240/360Hz 或 60–1000Hz 自定义采样率"
ui_print "- media_volume: 媒体音量 原厂(不做修改)/适中(30，默认)/均衡(50) 或 5–100 自定义总档位（重启生效）"
ui_print "- zram: 开机按配置重建 zram0，容量 10–24G 预设/自定义，算法自动检测内核支持"
ui_print "- webui_config: KernelSU/Magisk WebUI 配置、状态与监控"
ui_print "- 5A PPS 的硬前提是已刷入修改版 dtbo；未刷时 5A 请求会被原厂过流/满充判据打断"
ui_print "- 内置 bin/ko/6.6-android15-8-4k.ko（ko_abi=10，GKI 6.6 KMI）已在一加 Ace 5 Pro 内核实测可加载；启动时按 KMI 自动判断并用 puc_stat 校验钩子，不可用时降级用户态控充"

# ---- 兼容性检测摘要（只读，不修改配置）----
_mh_kmi_key() {
    local _rel=$1 _ver _maj _min _pg _rest _tok _nxt
    [ -n "$_rel" ] || return 1
    _ver=${_rel%%-*}
    case "$_ver" in *.*) ;; *) return 1 ;; esac
    _maj=${_ver%%.*}; _min=${_ver#*.}; _min=${_min%%.*}
    case "$_maj" in ''|*[!0-9]*) return 1 ;; esac
    case "$_min" in ''|*[!0-9]*) return 1 ;; esac
    _pg=4k
    case "$_rel" in *-16k|*-16k-*) _pg=16k ;; esac
    _rest=$_rel
    while [ "$_rest" != "${_rest#*-}" ]; do
        _rest=${_rest#*-}
        _tok=${_rest%%-*}
        case "$_tok" in
            android[0-9]*)
                _nxt=${_rest#*-}; _nxt=${_nxt%%-*}
                case "$_nxt" in
                    ''|*[!0-9]*) ;;
                    *)
                        printf '%s.%s-%s-%s-%s\n' "$_maj" "$_min" "$_tok" "$_nxt" "$_pg"
                        return 0
                        ;;
                esac
                ;;
        esac
    done
    return 1
}

# 读取单个 DTBO u32 大端节点（od 读 4 字节十六进制 -> awk 按大端换算十进制 mA）。
_mh_dtbo_read_curr_max_ma() {
    local _v
    _v=$(od -An -tx1 -N4 "$1" 2>/dev/null | awk '
        BEGIN { h = "0123456789abcdef" }
        NF == 0 { next }
        {
            if (NF < 4) exit 1
            n = 0
            for (i = 1; i <= 4; i++) {
                s = tolower($i)
                hi = index(h, substr(s, 1, 1)) - 1
                lo = index(h, substr(s, 2, 1)) - 1
                if (hi < 0 || lo < 0) exit 1
                n = n * 256 + hi * 16 + lo
            }
            if (n < 0 || n > 100000) exit 1
            printf "%.0f\n", n
            exit 0
        }')
    case "$_v" in ''|*[!0-9]*) return 1 ;; esac
    printf '%s\n' "$_v"
    return 0
}

# 读取 DTBO 中 oplus,pps_charge/oplus,curr_max_ma（u32 大端）。
# 先尝试常见快速路径，未命中再 find 全树遍历（跳过 __local_fixups__/__symbols__，不硬编码 fragment@N）。
_mh_dtbo_pps_curr_max_ma() {
    local _f
    for _f in /sys/firmware/devicetree/base/oplus,pps_charge/oplus,curr_max_ma \
              /sys/firmware/devicetree/base/soc/oplus,pps_charge/oplus,curr_max_ma \
              /sys/firmware/devicetree/base/*/oplus,pps_charge/oplus,curr_max_ma; do
        [ -f "$_f" ] || continue
        _mh_dtbo_read_curr_max_ma "$_f" && return 0
    done
    for _f in $(find /proc/device-tree /sys/firmware/devicetree/base -type f -name 'oplus,curr_max_ma' 2>/dev/null); do
        case "$_f" in
            *__local_fixups__*|*__symbols__*) continue ;;
            */oplus,pps_charge/oplus,curr_max_ma) ;;
            *) continue ;;
        esac
        _mh_dtbo_read_curr_max_ma "$_f" && return 0
    done
    return 1
}

_mh_detect_summary() {
    local _kver _kmi _ko_allow="6.6-android15-8-4k" _kmi_ok=0 _ko_loaded=0 _puc="" _hook_ok=0
    local _root="未知" _dtbo="未知" _dl="无" _soh="" _os="" _av="" _concl="" _b _v _dev_ok=0
    _kver=$(uname -r 2>/dev/null)
    _kmi=$(_mh_kmi_key "$_kver" 2>/dev/null)
    [ "$_kmi" = "$_ko_allow" ] && _kmi_ok=1
    _root="未知"
    # 优先用安装器注入的环境变量判定 Root 方案，目录探测仅作兜底
    if [ -n "$KSU" ]; then _root="KernelSU"
    elif [ -n "$APATCH" ]; then _root="APatch"
    elif [ -n "$MAGISK_VER" ]; then _root="Magisk"
    else
        [ -d /data/adb/ksu ] && _root="KernelSU"
        [ -d /data/adb/magisk ] && _root="Magisk"
        [ -d /data/adb/ap ] && _root="APatch"
    fi
    [ -d /sys/module/cvchg ] && _ko_loaded=1
    if [ -r /sys/module/cvchg/parameters/puc_stat ]; then
        _puc=$(cat /sys/module/cvchg/parameters/puc_stat 2>/dev/null)
        set -- $_puc
        if [ "$3" = "1" ] && [ "$4" = "0" ]; then _hook_ok=1; fi
    fi
    _v=$(_mh_dtbo_pps_curr_max_ma 2>/dev/null)
    case "$_v" in
        ''|*[!0-9]*) ;;
        *) if [ "$_v" -ge 5000 ]; then _dtbo="已解锁（${_v}mA）"; else _dtbo="未解锁（${_v}mA）"; fi ;;
    esac
    command -v curl >/dev/null 2>&1 && _dl="curl"
    if [ "$_dl" = "无" ]; then
        command -v busybox >/dev/null 2>&1 && _dl="busybox"
    fi
    if [ "$_dl" = "无" ]; then
        for _b in /data/adb/ksu/bin/busybox /data/adb/magisk/busybox; do
            [ -x "$_b" ] && { _dl="busybox"; break; }
        done
    fi
    _os=$(getprop ro.build.display.id 2>/dev/null)
    _av=$(getprop ro.build.version.release 2>/dev/null)
    if [ -r /sys/class/oplus_chg/battery/battery_soh ]; then
        _soh=$(cat /sys/class/oplus_chg/battery/battery_soh 2>/dev/null | tr -d ' \r\n')
    fi
    case "$_model$_device" in
        *PKR110*|*Ace5Pro*|*Ace\ 5\ Pro*|*ace5pro*) _dev_ok=1 ;;
    esac
    if [ "$_dev_ok" != "1" ]; then
        _concl="不兼容（非 PKR110，仅适配 Ace 5 Pro）"
    elif [ "$_kmi_ok" != "1" ]; then
        _concl="用户态降级（KMI 不匹配，KO 不加载）"
    elif [ "$_ko_loaded" = "1" ] && [ "$_hook_ok" != "1" ]; then
        _concl="用户态降级（KO 探针异常）"
    elif [ "$_ko_loaded" = "1" ]; then
        _concl="全功能（KO 已加载，钩子正常）"
    else
        _concl="全功能（KO 可加载，重启后生效）"
    fi
    ui_print "- [检测] 机型: ${_model:-未知} / ${_device:-未知}"
    ui_print "- [检测] 系统: ${_os:-未知}（Android ${_av:-未知}）"
    ui_print "- [检测] 内核: ${_kver:-未知}  KMI: ${_kmi:-未识别}"
    ui_print "- [检测] Root: ${_root}"
    ui_print "- [检测] KO: KMI $([ "$_kmi_ok" = "1" ] && echo 匹配 || echo 不匹配)，$([ "$_ko_loaded" = "1" ] && echo 已加载 || echo 未加载)，探针 $([ "$_hook_ok" = "1" ] && echo 正常 || echo 未就绪)"
    ui_print "- [检测] dtbo 5A PPS: ${_dtbo}"
    ui_print "- [检测] 下载器: ${_dl}"
    ui_print "- [检测] 电池 SOH: ${_soh:-未知}"
    ui_print "- [检测] 结论: ${_concl}"
    ui_print "- 首次打开 WebUI 会进入 5 步设置向导（可随时跳过或在设置页重新运行）"
}

_mh_detect_summary

_modpath_norm=${MODPATH%/}
_new_conf="$MODPATH/menghua_ace5pro.conf"
_have_conf=0

# 设置/追加一个配置键（不破坏其他注释与未知键）
_set_conf_key() {
    local _k=$1 _v=$2 _f=$3
    [ -n "$_k" ] && [ -n "$_f" ] || return 1
    if grep -q "^${_k}=" "$_f" 2>/dev/null; then
        sed -i "s|^${_k}=.*|${_k}=${_v}|" "$_f" 2>/dev/null || true
    else
        printf '%s=%s\n' "$_k" "$_v" >> "$_f"
    fi
}

# 原地安装（MODPATH 即模块目录）时，现有配置就是用户配置
[ "$_modpath_norm" = "/data/adb/modules/menghua_ace5pro" ] && [ -f "$_new_conf" ] && _have_conf=1

# 覆盖升级：保留当前新模块目录中的配置与历史记录
if [ -n "$_modpath_norm" ] && [ "$_modpath_norm" != "/data/adb/modules/menghua_ace5pro" ]; then
    _cur=/data/adb/modules/menghua_ace5pro
    if [ -f "$_cur/menghua_ace5pro.conf" ]; then
        ui_print "- 保留已有配置: menghua_ace5pro.conf"
        cp -af "$_cur/menghua_ace5pro.conf" "$_new_conf"
        _have_conf=1
    fi
    # 触控按应用规则与应用名称映射（用户数据，必须跨升级保留）
    if [ -f "$_cur/touch_rules.conf" ]; then
        ui_print "- 保留触控按应用规则: touch_rules.conf"
        cp -af "$_cur/touch_rules.conf" "$MODPATH/touch_rules.conf"
    fi
    # 前台应用联动充电规则（用户数据，必须跨升级保留）
    if [ -f "$_cur/app_charge_rules.conf" ]; then
        ui_print "- 保留前台应用联动规则: app_charge_rules.conf"
        cp -af "$_cur/app_charge_rules.conf" "$MODPATH/app_charge_rules.conf"
    fi
    if [ -f "$_cur/app_names.conf" ]; then
        ui_print "- 保留应用名称映射: app_names.conf"
        cp -af "$_cur/app_names.conf" "$MODPATH/app_names.conf"
    fi
    # V3.2.0 3E：保留自定义模块内壁纸与首页状态卡背景图
    for _img in custom_wallpaper.jpg custom_hero_bg.jpg; do
        if [ -f "$_cur/webroot/$_img" ]; then
            ui_print "- 保留自定义图片: webroot/$_img"
            mkdir -p "$MODPATH/webroot"
            cp -af "$_cur/webroot/$_img" "$MODPATH/webroot/$_img"
        fi
    done
    if [ -d "$_cur/logs" ]; then
        ui_print "- 保留历史日志与充电记录: logs/"
        mkdir -p "$MODPATH/logs"
        cp -af "$_cur/logs/." "$MODPATH/logs/" 2>/dev/null
        rm -rf "$MODPATH/logs/.menghua_ace5pro.lock" \
               "$MODPATH/logs/.service.lock" \
               "$MODPATH/logs/.conf.lock" \
               "$MODPATH/logs"/.*.lock.stale.* 2>/dev/null
        rm -f "$MODPATH/logs/.ht_hold" \
              "$MODPATH/logs/.thermal" \
              "$MODPATH/logs/.state" \
              "$MODPATH/logs/.touch_state" \
              "$MODPATH/logs/.touch_fg" \
              "$MODPATH/logs/.touch_fg.ts" \
              "$MODPATH/logs/.low_batt.pid" \
              "$MODPATH/logs/.shell_inject" \
              "$MODPATH/logs/.watchdog" \
              "$MODPATH/logs/.ko_insmod_pending" \
              "$MODPATH/logs/.session_adv" \
              "$MODPATH/logs/.temp_full_once" \
              "$MODPATH/logs/.thermal.tmp."* \
              "$MODPATH/logs/.state.tmp."* 2>/dev/null
    fi
fi
# ---- 覆盖升级：按本机导出 CRC 选包刷新内置 LZ4KDS preinit（零侵入，默认不创建）----
_old_mod=/data/adb/modules/menghua_ace5pro
_old_preinit_conf="$_old_mod/preinit/preinit.conf"
_ext_conflict=0
for _id in ace5pro_lz4kds lz4kds lz4kds_sidecar op13_zram_extend; do
    if [ -d "/data/adb/modules/$_id" ] && \
       [ ! -f "/data/adb/modules/$_id/disable" ] && \
       [ ! -f "/data/adb/modules/$_id/remove" ]; then
        _ext_conflict=1
    fi
done
if [ -f "$_old_preinit_conf" ] && [ "$_ext_conflict" = "0" ]; then
    _ko_rel=""
    if [ -f "$MODPATH/bin/menghua_core" ]; then
        chmod 0755 "$MODPATH/bin/menghua_core" 2>/dev/null
        _ko_rel=$(MODDIR="$MODPATH" "$MODPATH/bin/menghua_core" zram-ko-asset 2>/dev/null) || _ko_rel=""
    fi
    case "$_ko_rel" in
        lib/zram/oplus_bsp_hybridswap_zram_c17.ko|lib/zram/oplus_bsp_hybridswap_zram_c16.ko|lib/zram/oplus_bsp_hybridswap_zram.ko) ;;
        *) _ko_rel="" ;;
    esac
    if [ -n "$_ko_rel" ] && [ -f "$MODPATH/$_ko_rel" ]; then
        mkdir -p "$MODPATH/preinit"
        cp -f "$MODPATH/$_ko_rel" "$MODPATH/preinit/oplus_bsp_hybridswap_zram.ko"
        # 原地安装时 MODPATH 与旧模块目录相同，禁止同文件自拷贝
        if [ "$_modpath_norm" != "$_old_mod" ]; then
            cp -f "$_old_preinit_conf" "$MODPATH/preinit/preinit.conf"
        fi
        ui_print "- 已按本机内核导出 CRC 刷新内置 LZ4KDS KO（$_ko_rel）"
    else
        rm -rf "$MODPATH/preinit"
        ui_print "- 警告: 无法确认本机可用的 LZ4KDS KO 变体（内核/导出 CRC 不匹配或资产缺失），已清理 preinit/，请开机后在 WebUI 重新开启"
    fi
else
    rm -rf "$MODPATH/preinit"
fi
# ---- 从旧 pkr110_menghuaovo 模块迁移配置、日志与 CSV ----
_old=/data/adb/modules/pkr110_menghuaovo
if [ -d "$_old" ] && [ "$_old" != "$_modpath_norm" ]; then
    ui_print "- 检测到旧 PKR110-menghuaovo 模块，迁移配置与历史记录"
    if [ "$_have_conf" = "0" ] && [ -f "$_old/pkr110.conf" ]; then
        cp -af "$_old/pkr110.conf" "$_new_conf"
        _have_conf=1
        ui_print "- 已迁移旧配置: pkr110.conf -> menghua_ace5pro.conf"
    fi
    if [ -d "$_old/logs" ]; then
        mkdir -p "$MODPATH/logs"
        for f in "$_old"/logs/pkr110.log*; do
            [ -f "$f" ] || continue
            case "${f##*/}" in
                pkr110.log)   _dst="$MODPATH/logs/menghua_ace5pro.log" ;;
                pkr110.log.*) _dst="$MODPATH/logs/menghua_ace5pro.log.${f##*.}" ;;
                *) continue ;;
            esac
            [ -e "$_dst" ] || cp -af "$f" "$_dst"
        done
        for f in "$_old"/logs/pkr110-run-*.csv*; do
            [ -f "$f" ] || continue
            _b=${f##*/}
            _b=${_b#pkr110-run-}
            _dst="$MODPATH/logs/menghua_ace5pro-run-$_b"
            [ -e "$_dst" ] || cp -af "$f" "$_dst"
        done
        ui_print "- 已迁移历史日志与 CSV"
    fi
    touch "$_old/disable" "$_old/remove" 2>/dev/null
    rm -rf "$_old" 2>/dev/null
    if [ -d "$_old" ]; then
        ui_print "- 警告: 旧模块目录未能完全删除，已标记 disable/remove（重启后不再加载）"
    else
        ui_print "- 已移除旧 PKR110-menghuaovo 模块目录"
    fi
fi

# ---- 从更早的 cvchg 模块迁移（仅在没有更新配置时）----
_old=/data/adb/modules/cvchg
if [ -d "$_old" ] && [ "$_old" != "$_modpath_norm" ]; then
    ui_print "- 检测到旧 cvchg 模块，迁移配置与历史记录"
    if [ "$_have_conf" = "0" ] && [ -f "$_old/cvchg.conf" ]; then
        cp -af "$_old/cvchg.conf" "$_new_conf"
        _have_conf=1
        sed -i 's/^PPS_CAP_MAX=.*/PPS_CAP_MAX=5000/' "$_new_conf" 2>/dev/null || true
        grep -q '^PPS_CAP_MAX=' "$_new_conf" 2>/dev/null || echo 'PPS_CAP_MAX=5000' >> "$_new_conf"
        sed -i 's/^SHUTDOWN_VOLTAGE=.*/SHUTDOWN_VOLTAGE=2800/' "$_new_conf" 2>/dev/null || true
        grep -q '^SHUTDOWN_VOLTAGE=' "$_new_conf" 2>/dev/null || echo 'SHUTDOWN_VOLTAGE=2800' >> "$_new_conf"
        ui_print "- 已迁移旧配置: cvchg.conf -> menghua_ace5pro.conf"
    fi
    if [ -d "$_old/logs" ]; then
        mkdir -p "$MODPATH/logs"
        for f in "$_old"/logs/cvchg.log*; do
            [ -f "$f" ] || continue
            case "${f##*/}" in
                cvchg.log)   _dst="$MODPATH/logs/menghua_ace5pro.log" ;;
                cvchg.log.*) _dst="$MODPATH/logs/menghua_ace5pro.log.${f##*.}" ;;
                *) continue ;;
            esac
            [ -e "$_dst" ] || cp -af "$f" "$_dst"
        done
        for f in "$_old"/logs/cvchg-run-*.csv*; do
            [ -f "$f" ] || continue
            _b=${f##*/}
            _b=${_b#cvchg-run-}
            _dst="$MODPATH/logs/menghua_ace5pro-run-$_b"
            [ -e "$_dst" ] || cp -af "$f" "$_dst"
        done
        ui_print "- 已迁移历史日志与 CSV"
    fi
    touch "$_old/disable" "$_old/remove" 2>/dev/null
    rm -rf "$_old" 2>/dev/null
    if [ -d "$_old" ]; then
        ui_print "- 警告: 旧 cvchg 目录未能完全删除，已标记 disable/remove（重启后不再加载）"
    else
        ui_print "- 已移除旧 cvchg 模块目录"
    fi
fi

# V3.0 兼容提示：旧键 CAP_MAX 原样保留（由 Rust config.rs 平滑映射到 UFCS_CAP_MAX，不改写不删除）
if [ -f "$_new_conf" ] && grep -q '^[[:space:]]*CAP_MAX[[:space:]]*=' "$_new_conf" 2>/dev/null; then
    ui_print "- 检测到旧键 CAP_MAX：V3.0 自动兼容为 UFCS_CAP_MAX（保留原键，可无损回退 V2.4.2）"
fi

# ---- 接管独立触控模块 OPlusTouchOptimize_ACE5P 的配置并移除，避免双写 ----
_touch_old=/data/adb/modules/OPlusTouchOptimize_ACE5P
if [ -d "$_touch_old" ] && [ "$_touch_old" != "$_modpath_norm" ]; then
    ui_print "- 检测到独立触控模块，正在合并其采样率设置"
    _ten=1
    _tr=360
    if [ -f "$_touch_old/touch.conf" ]; then
        while IFS='=' read -r _k _v || [ -n "$_k" ]; do
            case "$_k" in
                enabled) case "$_v" in 0|1) _ten=$_v ;; esac ;;
                rate)    case "$_v" in ''|*[!0-9]*) ;; *) _tr=$_v ;; esac ;;
            esac
        done < "$_touch_old/touch.conf"
    fi
    case "$_tr" in ''|*[!0-9]*) _tr=360 ;; esac
    [ "$_tr" -lt 60 ] && _tr=360
    [ "$_tr" -gt 1000 ] && _tr=360
    if [ -f "$_new_conf" ]; then
        if grep -q '^TOUCH_ENABLE=' "$_new_conf" 2>/dev/null; then
            sed -i "s/^TOUCH_ENABLE=.*/TOUCH_ENABLE=$_ten/" "$_new_conf" 2>/dev/null || true
        else
            printf '\n# ---- 触控优化 ----\nTOUCH_ENABLE=%s\n' "$_ten" >> "$_new_conf"
        fi
        if grep -q '^TOUCH_RATE=' "$_new_conf" 2>/dev/null; then
            sed -i "s/^TOUCH_RATE=.*/TOUCH_RATE=$_tr/" "$_new_conf" 2>/dev/null || true
        else
            printf 'TOUCH_RATE=%s\n' "$_tr" >> "$_new_conf"
        fi
    fi
    ui_print "- 已合并触控配置: TOUCH_ENABLE=$_ten TOUCH_RATE=${_tr}Hz"
    touch "$_touch_old/disable" "$_touch_old/remove" 2>/dev/null
    pkill -f "$_touch_old/service.sh" 2>/dev/null
    pkill -f "httpd -p 127.0.0.1:18080" 2>/dev/null
    rm -rf "$_touch_old" 2>/dev/null
    if [ -d "$_touch_old" ]; then
        ui_print "- 警告: 独立触控模块未能完全删除，已标记 remove（重启后不再加载）"
    else
        ui_print "- 已移除独立触控模块，触控功能由 menghua_core 接管"
    fi
fi

# ---- 合并独立音量模块 ACDH（30阶音量）的档位并移除，避免两个模块写同一属性 ----
_acdh_old=/data/adb/modules/ACDH
if [ -d "$_acdh_old" ] && [ "$_acdh_old" != "$_modpath_norm" ]; then
    _acdh_steps=0
    _acdh_raw=""
    if [ -f "$_acdh_old/system.prop" ]; then
        _acdh_raw=$(awk -F= '
            /^[[:space:]]*ro\.config\.media_vol_steps[[:space:]]*=/ {
                v=$2; gsub(/[[:space:]\r]/, "", v); print v; exit
            }
        ' "$_acdh_old/system.prop" 2>/dev/null)
    fi
    if [ -z "$_acdh_raw" ] && command -v getprop >/dev/null 2>&1; then
        _acdh_raw=$(getprop ro.config.media_vol_steps 2>/dev/null | tr -d '\r ')
    fi
    case "$_acdh_raw" in
        ''|*[!0-9]*) _acdh_steps=0 ;;
        *) _acdh_steps=$((_acdh_raw + 1)) ;;
    esac
    if [ "$_acdh_steps" -lt 5 ] || [ "$_acdh_steps" -gt 100 ]; then
        _acdh_steps=0
    fi
    if [ -f "$_new_conf" ] && [ "$_acdh_steps" -ge 5 ]; then
        _set_conf_key MEDIA_VOLUME_STEPS "$_acdh_steps" "$_new_conf"
        ui_print "- 已合并音量档位: ${_acdh_steps} 阶（属性值 $((_acdh_steps - 1))，重启后生效）"
    fi
    touch "$_acdh_old/disable" "$_acdh_old/remove" 2>/dev/null
    rm -rf "$_acdh_old" 2>/dev/null
    if [ -d "$_acdh_old" ]; then
        ui_print "- 警告: 独立音量模块未能完全删除，已标记 remove（重启后不再加载）"
    else
        ui_print "- 已移除独立音量模块，媒体音量由本模块统一接管"
    fi
fi

# ---- 合并独立 ZRAM 模块 Easy_ZRAM 的容量/算法并移除，避免开机双重建 zram0 ----
_zram_old=/data/adb/modules/Easy_ZRAM
if [ -d "$_zram_old" ] && [ "$_zram_old" != "$_modpath_norm" ]; then
    _zram_active=1
    [ -f "$_zram_old/disable" ] && _zram_active=0
    _zram_algo=""
    _zram_size_mb=0
    if [ -f "$_zram_old/service.sh" ]; then
        _zram_algo=$(sed -n 's/^[[:space:]]*ZRAM_ALGO=["'\'']*\([A-Za-z0-9_-][A-Za-z0-9_-]*\)["'\'']*.*/\1/p' "$_zram_old/service.sh" 2>/dev/null | head -n 1)
        _zram_size_raw=$(sed -n 's/^[[:space:]]*ZRAM_SIZE=["'\'']*\([0-9][0-9]*[GgMm]\)["'\'']*.*/\1/p' "$_zram_old/service.sh" 2>/dev/null | head -n 1)
        if [ -n "$_zram_size_raw" ]; then
            _zram_size_num=${_zram_size_raw%?}
            _zram_size_unit=${_zram_size_raw#"$_zram_size_num"}
            case "$_zram_size_unit" in
                G|g) _zram_size_mb=$((_zram_size_num * 1024)) ;;
                M|m) _zram_size_mb=$_zram_size_num ;;
            esac
        fi
    fi
    [ -n "$_zram_algo" ] || _zram_algo=zstd
    case "$_zram_algo" in
        *[!A-Za-z0-9_-]*) _zram_algo=zstd ;;
    esac
    [ "${#_zram_algo}" -le 24 ] || _zram_algo=zstd
    if [ "$_zram_size_mb" -lt 256 ] || [ "$_zram_size_mb" -gt 32768 ]; then
        _zram_size_mb=16384
    fi
    if [ -f "$_new_conf" ] && [ "$_zram_active" = "1" ]; then
        _set_conf_key ZRAM_ENABLE 1 "$_new_conf"
        _set_conf_key ZRAM_ALGO "$_zram_algo" "$_new_conf"
        _set_conf_key ZRAM_SIZE_MB "$_zram_size_mb" "$_new_conf"
        ui_print "- 已合并 ZRAM 配置: ${_zram_size_mb}MB / ${_zram_algo}，开机由本模块接管"
    elif [ "$_zram_active" != "1" ]; then
        ui_print "- 独立 ZRAM 模块处于禁用状态，仅移除模块，ZRAM 继续保持关闭"
    fi
    touch "$_zram_old/disable" "$_zram_old/remove" 2>/dev/null
    pkill -f "$_zram_old/service.sh" 2>/dev/null
    rm -rf "$_zram_old" 2>/dev/null
    if [ -d "$_zram_old" ]; then
        ui_print "- 警告: 独立 ZRAM 模块未能完全删除，已标记 remove（重启后不再加载）"
    else
        ui_print "- 已移除独立 ZRAM 模块，ZRAM 由本模块统一接管"
    fi
fi

# 清理历史配置中的 NUL 填充与 CR，避免 grep/sed 将配置识别为二进制
if [ -f "$_new_conf" ] && command -v tr >/dev/null 2>&1; then
    if tr -d '\000\r' < "$_new_conf" > "$_new_conf.clean" 2>/dev/null; then
        mv -f "$_new_conf.clean" "$_new_conf" 2>/dev/null || rm -f "$_new_conf.clean" 2>/dev/null
    else
        rm -f "$_new_conf.clean" 2>/dev/null
    fi
fi

# 旧配置补齐触控键（V1.1.0 新增）
if [ -f "$_new_conf" ]; then
    grep -q '^TOUCH_ENABLE=' "$_new_conf" 2>/dev/null || {
        printf '\n# ---- 触控优化 ----\nTOUCH_ENABLE=1\n' >> "$_new_conf"
    }
    grep -q '^TOUCH_RATE=' "$_new_conf" 2>/dev/null || {
        printf 'TOUCH_RATE=360\n' >> "$_new_conf"
    }
    # V2.0.0 新增：媒体音量与 ZRAM
    grep -q '^MEDIA_VOLUME_STEPS=' "$_new_conf" 2>/dev/null || {
        printf '\n# ---- 媒体音量总阶数 ----\n# 15/30/50 或 5..100 自定义；写入 ro.config.media_vol_steps = 总阶数 - 1；0 = 不覆盖\nMEDIA_VOLUME_STEPS=30\n' >> "$_new_conf"
    }
    grep -q '^ZRAM_ENABLE=' "$_new_conf" 2>/dev/null || {
        printf '\n# ---- ZRAM ----\n# 1 = 开机按下方配置重建 zram0；0 = 不接管\nZRAM_ENABLE=0\n' >> "$_new_conf"
    }
    grep -q '^ZRAM_ALGO=' "$_new_conf" 2>/dev/null || {
        printf 'ZRAM_ALGO=zstd\n' >> "$_new_conf"
    }
    grep -q '^ZRAM_SIZE_MB=' "$_new_conf" 2>/dev/null || {
        printf 'ZRAM_SIZE_MB=16384\n' >> "$_new_conf"
    }
    # 防超级省电（默认关闭）
    grep -q '^LOW_BATT_HOLD_ENABLE=' "$_new_conf" 2>/dev/null || {
        printf '\n# ---- 防超级省电 ----\n# 1 = 启用；0 = 关闭（默认）\nLOW_BATT_HOLD_ENABLE=0\n' >> "$_new_conf"
    }
    grep -q '^LOW_BATT_HOLD_MODE=' "$_new_conf" 2>/dev/null || {
        printf '# LOW_BATT_HOLD_MODE=native（原生策略）/ dumpsys（电量伪装）\nLOW_BATT_HOLD_MODE=native\n' >> "$_new_conf"
    }
    # V3.0.1 / V3.2.0：内核免 DTBO 55W PPS（默认开启，安全 fail-closed；兼容旧别名 PPS_55W_UNLOCK）
    if ! grep -q '^PPS_55W_KO_ENABLE=' "$_new_conf" 2>/dev/null && \
       ! grep -q '^PPS_55W_UNLOCK=' "$_new_conf" 2>/dev/null; then
        printf '\n# ---- 内核免 DTBO 55W PPS（默认开启；仅原厂 3A DTBO 且内核 Hook G 就绪时生效）----\nPPS_55W_KO_ENABLE=1\n' >> "$_new_conf"
    fi
    # 亮屏快充（缺失键补齐，默认开启，亮屏上限 8000mA / 息屏上限 13700mA；保留老用户已有配置）
    grep -q '^BRIGHT_SCREEN_CAP_ENABLE=' "$_new_conf" 2>/dev/null || {
        printf '\n# ---- 亮屏快充（默认开启，亮屏 8000mA / 息屏 13700mA）----\nBRIGHT_SCREEN_CAP_ENABLE=1\n' >> "$_new_conf"
    }
    grep -q '^BRIGHT_SCREEN_CAP_MAX=' "$_new_conf" 2>/dev/null || {
        printf 'BRIGHT_SCREEN_CAP_MAX=8000\n' >> "$_new_conf"
    }
    grep -q '^SCREEN_OFF_CAP_MAX=' "$_new_conf" 2>/dev/null || {
        printf 'SCREEN_OFF_CAP_MAX=13700\n' >> "$_new_conf"
    }
    # V3.0.1 1C 新增：亮屏/解锁自动跳板恢复超频刷新率（默认关闭；逐个补齐缺失键，保留用户已有值）
    grep -q '^DISPLAY_OC_RESTORE_ENABLE=' "$_new_conf" 2>/dev/null || {
        printf '\n# ---- 亮屏/解锁自动跳板恢复超频刷新率（默认关闭）----\n# 1 = 启用轻量守护；0 = 关闭（默认，零常驻进程）\nDISPLAY_OC_RESTORE_ENABLE=0\n' >> "$_new_conf"
    }
    grep -q '^DISPLAY_OC_TARGET_HZ=' "$_new_conf" 2>/dev/null || {
        printf '# 0 = 自动取运行期 DISPLAY_MAX_HZ；或 60..240 显式目标刷新率\nDISPLAY_OC_TARGET_HZ=0\n' >> "$_new_conf"
    }
    grep -q '^DISPLAY_OC_STEP_HZ=' "$_new_conf" 2>/dev/null || {
        printf '# 0 = 单发目标档；或 60..240 跳板中间档（缺失回退 120，再缺失退化单发）\nDISPLAY_OC_STEP_HZ=130\n' >> "$_new_conf"
    }
    grep -q '^DISPLAY_OC_TRIGGER=' "$_new_conf" 2>/dev/null || {
        printf '# unlock = 解锁边沿；wake = 息屏→亮屏边沿\nDISPLAY_OC_TRIGGER=unlock\n' >> "$_new_conf"
    }
    grep -q '^DISPLAY_OC_DELAY_MS=' "$_new_conf" 2>/dev/null || {
        printf '# 触发后延迟毫秒（200..3000，默认 800）\nDISPLAY_OC_DELAY_MS=800\n' >> "$_new_conf"
    }
    grep -q '^DISPLAY_OC_STEP_GAP_MS=' "$_new_conf" 2>/dev/null || {
        printf '# 跳板档 → 目标档间隔毫秒（50..1000）\nDISPLAY_OC_STEP_GAP_MS=200\n' >> "$_new_conf"
    }
    # V3.1.0 2B 新增：自定义停充阈值（默认关闭；逐个补齐缺失键，保留用户已有值）
    grep -q '^CHARGE_LIMIT_ENABLE=' "$_new_conf" 2>/dev/null || {
        printf '\n# ---- 自定义停充阈值（默认关闭）----\n# 1 = 启用；0 = 关闭（默认）\nCHARGE_LIMIT_ENABLE=0\n' >> "$_new_conf"
    }
    grep -q '^CHARGE_LIMIT_SOC=' "$_new_conf" 2>/dev/null || {
        printf '# 停充目标电量 %%（70..95）\nCHARGE_LIMIT_SOC=85\n' >> "$_new_conf"
    }
    grep -q '^CHARGE_LIMIT_HYST=' "$_new_conf" 2>/dev/null || {
        printf '# 回差 %%（1..10）；恢复阈值 = SOC - HYST\nCHARGE_LIMIT_HYST=3\n' >> "$_new_conf"
    }
    grep -q '^CHARGE_LIMIT_MODE=' "$_new_conf" 2>/dev/null || {
        printf '# plc_or_suspend = 优先让渡系统 PLC 旁路，否则 mmi_charging_enable=0 停充；suspend = 直接停充\nCHARGE_LIMIT_MODE=plc_or_suspend\n' >> "$_new_conf"
    }
    # V3.1.0 2C 新增：分时段 / 夜间慢充调度（默认关闭；逐个补齐缺失键，保留用户已有值）
    grep -q '^NIGHT_MODE_ENABLE=' "$_new_conf" 2>/dev/null || {
        printf '\n# ---- 分时段 / 夜间慢充调度（默认关闭）----\n# 1 = 启用；0 = 关闭（默认）\nNIGHT_MODE_ENABLE=0\n' >> "$_new_conf"
    }
    grep -q '^NIGHT_START_HM=' "$_new_conf" 2>/dev/null || {
        printf '# 夜间开始时间（严格 HH:MM，支持跨午夜）\nNIGHT_START_HM=23:00\n' >> "$_new_conf"
    }
    grep -q '^NIGHT_END_HM=' "$_new_conf" 2>/dev/null || {
        printf '# 夜间结束时间（严格 HH:MM，左闭右开）\nNIGHT_END_HM=07:00\n' >> "$_new_conf"
    }
    grep -q '^NIGHT_THERMAL_TARGET=' "$_new_conf" 2>/dev/null || {
        printf '# 夜间温控目标（0.1°C，300..500；与 THERMAL_TARGET 取 min）\nNIGHT_THERMAL_TARGET=380\n' >> "$_new_conf"
    }
    grep -q '^NIGHT_CAP_MAX=' "$_new_conf" 2>/dev/null || {
        printf '# 夜间附加电流封顶 mA（0 = 不额外限流；1000..9100）\nNIGHT_CAP_MAX=0\n' >> "$_new_conf"
    }
    # V3.1.0 2D 新增：前台应用联动充电策略（默认关闭；逐个补齐缺失键，保留用户已有值）
    grep -q '^APP_CHARGE_ENABLE=' "$_new_conf" 2>/dev/null || {
        printf '\n# ---- 前台应用联动充电策略（默认关闭）----\n# 1 = 启用；0 = 关闭（默认）\nAPP_CHARGE_ENABLE=0\n' >> "$_new_conf"
    }
    grep -q '^APP_CHARGE_GENTLE_THERMAL=' "$_new_conf" 2>/dev/null || {
        printf '# gentle 档温控目标（0.1°C，300..500；单向取 min）\nAPP_CHARGE_GENTLE_THERMAL=390\n' >> "$_new_conf"
    }
    grep -q '^APP_CHARGE_CAP_MA=' "$_new_conf" 2>/dev/null || {
        printf '# cap 档及 bypass 退化时的电流上限（mA，1000..9100；单向取 min）\nAPP_CHARGE_CAP_MA=3000\n' >> "$_new_conf"
    }
    grep -q '^APP_CHARGE_BYPASS_MIN_SOC=' "$_new_conf" 2>/dev/null || {
        printf '# bypass 档防低电量关机底线（%%，10..90）\nAPP_CHARGE_BYPASS_MIN_SOC=20\n' >> "$_new_conf"
    }
fi

# ---- 合并解容辅助 DTBO（dtbo_desc_module）的 2% 防省电开关并移除，避免双份 dumpsys 伪装 ----
# 该模块的 service.sh 常驻循环用 dumpsys battery set level 2 防止超级省电，
# 与本模块 LOW_BATT_HOLD_ENABLE 功能重复。这里读取它的启用状态合并为开关值后移除。
# 注意：该模块的 deep_dischg 复位与 bcc_current 放开不搬入（会与智能温控冲突）。
_dtbo_old=/data/adb/modules/dtbo_desc_module
if [ -d "$_dtbo_old" ] && [ "$_dtbo_old" != "$_modpath_norm" ]; then
    _dtbo_active=1
    [ -f "$_dtbo_old/disable" ] && _dtbo_active=0
    # 只有当对方确实在跑 2% 伪装时才把本模块开关打开
    _dtbo_has_fake=0
    if [ -f "$_dtbo_old/service.sh" ] && grep -q 'dumpsys battery set level' "$_dtbo_old/service.sh" 2>/dev/null; then
        _dtbo_has_fake=1
    fi
    if [ -f "$_new_conf" ] && [ "$_dtbo_active" = "1" ] && [ "$_dtbo_has_fake" = "1" ]; then
        _set_conf_key LOW_BATT_HOLD_ENABLE 1 "$_new_conf"
        ui_print "- 已合并 2% 防省电开关：开启（原解容辅助模块正在伪装电量）"
    elif [ "$_dtbo_active" != "1" ]; then
        ui_print "- 解容辅助 DTBO 处于禁用状态，仅移除模块，2% 防省电保持关闭"
    fi
    touch "$_dtbo_old/disable" "$_dtbo_old/remove" 2>/dev/null
    pkill -f "$_dtbo_old/service.sh" 2>/dev/null
    rm -rf "$_dtbo_old" 2>/dev/null
    if [ -d "$_dtbo_old" ]; then
        ui_print "- 警告: 解容辅助 DTBO 未能完全删除，已标记 remove（重启后不再加载）"
    else
        ui_print "- 已移除解容辅助 DTBO，防超级省电由本模块统一接管"
    fi
fi

# ---- V3.2.0 安装时只读冲突模块扫描（绝不擅自删除第三方模块，仅清晰提示）----
_mh_scan_conflicts() {
    local _m _id _name _hit=0 _lvl _reason
    [ -d /data/adb/modules ] || return 0
    for _m in /data/adb/modules/*; do
        [ -d "$_m" ] || continue
        _id=${_m##*/}
        case "$_id" in menghua_ace5pro|.*) continue ;; esac
        [ -f "$_m/disable" ] && continue
        [ -f "$_m/remove" ] && continue
        _name=""
        if [ -f "$_m/module.prop" ]; then
            _name=$(awk -F= '$1=="name"{print $2; exit}' "$_m/module.prop" 2>/dev/null | tr -d '\r')
        fi
        [ -n "$_name" ] || _name="$_id"
        _lvl=""
        _reason=""
        case "$_id" in
            cvchg|op13-cvchg|op13_cvchg|acc|acca|BatteryChargeLimit|charge_controller|oplus_chg_unlock)
                _lvl="高危"; _reason="充电控制/cvchg 冲突" ;;
            ace5pro_lz4kds|lz4kds|lz4kds_sidecar|op13_zram_extend|Easy_ZRAM)
                _lvl="高危"; _reason="ZRAM / LZ4KDS 接管冲突（工具箱会自动让渡）" ;;
            uvctl|uv2800)
                _lvl="提示"; _reason="电池解容节点重叠" ;;
        esac
        if [ -z "$_lvl" ] && [ -f "$_m/preinit/oplus_bsp_hybridswap_zram.ko" ]; then
            _lvl="高危"; _reason="含 ZRAM preinit 内核侧载"
        fi
        if [ -z "$_lvl" ] && grep -qE '(/sys/module/cvchg|UFCS_IBUS|WIRED_FCC|mmi_charging_enable|bcc_current)' "$_m/service.sh" "$_m/post-fs-data.sh" 2>/dev/null; then
            _lvl="高危"; _reason="脚本写入充电强控节点"
        fi
        if [ -z "$_lvl" ] && grep -qE '(/sys/block/zram0/comp_algorithm|/sys/block/zram0/disksize)' "$_m/service.sh" "$_m/post-fs-data.sh" 2>/dev/null; then
            _lvl="提示"; _reason="脚本修改 zram0 配置"
        fi
        if [ -z "$_lvl" ] && grep -q 'ro.config.media_vol_steps' "$_m/system.prop" 2>/dev/null; then
            _lvl="提示"; _reason="修改媒体音量总阶数属性"
        fi
        if [ -z "$_lvl" ] && grep -q 'touchHidlTest' "$_m/service.sh" "$_m/post-fs-data.sh" 2>/dev/null; then
            _lvl="提示"; _reason="修改触控采样率"
        fi
        if [ -n "$_lvl" ]; then
            _hit=$((_hit + 1))
            ui_print "- [冲突检测][${_lvl}] ${_name} (${_id}): ${_reason}"
        fi
    done
    if [ "$_hit" -eq 0 ]; then
        ui_print "- [冲突检测] 未发现明显冲突模块"
    else
        ui_print "- [冲突检测] 共发现 ${_hit} 个潜在冲突模块，可在 WebUI 诊断页复检并导出诊断包排查"
    fi
}
_mh_scan_conflicts

# 生成模块 system.prop（resetprop 在开机时写入只读属性 ro.config.media_vol_steps）
# 属性值 = 总档位 - 1；0 表示不覆盖系统默认值，不生成 system.prop。
# 首次安装向导标记：全新安装需要走 WebUI 向导；升级老用户直接标记完成，不弹向导
mkdir -p "$MODPATH/logs" 2>/dev/null
if [ "$_have_conf" = "1" ]; then
    : > "$MODPATH/logs/.first_run_done" 2>/dev/null
else
    rm -f "$MODPATH/logs/.first_run_done" 2>/dev/null
fi

_vol_steps=$(awk -F= '
    /^[[:space:]]*MEDIA_VOLUME_STEPS[[:space:]]*=/ {
        v=$2; gsub(/[[:space:]\r]/, "", v); print v; exit
    }
' "$_new_conf" 2>/dev/null)
case "$_vol_steps" in
    ''|*[!0-9]*) _vol_steps=30 ;;
esac
# 合法范围：0（原厂不覆盖）或 5..100；其余回落默认 30
if [ "$_vol_steps" -ne 0 ] && { [ "$_vol_steps" -lt 5 ] || [ "$_vol_steps" -gt 100 ]; }; then
    _vol_steps=30
fi
if [ "$_vol_steps" -eq 0 ]; then
    rm -f "$MODPATH/system.prop" 2>/dev/null
else
    {
        printf '# Managed by Menghua Ace 5 Pro Tool (MHT)\n'
        printf '# Total media volume steps = ro.config.media_vol_steps + 1\n'
        printf 'ro.config.media_vol_steps=%s\n' "$((_vol_steps - 1))"
    } > "$MODPATH/system.prop" 2>/dev/null
    if [ -f "$MODPATH/system.prop" ]; then
        chmod 0644 "$MODPATH/system.prop" 2>/dev/null
        ui_print "- 媒体音量: ${_vol_steps} 阶（属性值 $((_vol_steps - 1))），重启后生效"
    fi
fi

set_perm_recursive "$MODPATH/bin" 0 0 0755 0755
[ -f "$MODPATH/bin/menghua_core" ] && set_perm "$MODPATH/bin/menghua_core" 0 0 0755
[ -f "$MODPATH/bin/menghua_ace5pro_webui.sh" ] && set_perm "$MODPATH/bin/menghua_ace5pro_webui.sh" 0 0 0755
[ -d "$MODPATH/bin/ko" ] && set_perm_recursive "$MODPATH/bin/ko" 0 0 0755 0644
for _ko in "$MODPATH"/bin/ko/*.ko; do
    [ -f "$_ko" ] || continue
    set_perm "$_ko" 0 0 0644
done
[ -d "$MODPATH/lib" ] && set_perm_recursive "$MODPATH/lib" 0 0 0755 0644
[ -d "$MODPATH/webroot" ] && set_perm_recursive "$MODPATH/webroot" 0 0 0755 0644
[ -d "$MODPATH/touch" ] && set_perm_recursive "$MODPATH/touch" 0 0 0755 0644
if [ -d "$MODPATH/preinit" ]; then
    set_perm "$MODPATH/preinit" 0 0 0755
    [ -f "$MODPATH/preinit/preinit.conf" ] && set_perm "$MODPATH/preinit/preinit.conf" 0 0 0644
    [ -f "$MODPATH/preinit/oplus_bsp_hybridswap_zram.ko" ] && set_perm "$MODPATH/preinit/oplus_bsp_hybridswap_zram.ko" 0 0 0644
fi
set_perm "$MODPATH/service.sh" 0 0 0755
set_perm "$MODPATH/post-fs-data.sh" 0 0 0755
[ -f "$MODPATH/uninstall.sh" ] && set_perm "$MODPATH/uninstall.sh" 0 0 0755
set_perm "$_new_conf" 0 0 0644
