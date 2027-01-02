#!/system/bin/sh
SKIPUNZIP=0
_ver=$(awk -F= '$1=="version"{print $2; exit}' "$MODPATH/module.prop" 2>/dev/null | tr -d '\r ')
[ -n "$_ver" ] || _ver="V2.0.0"
# W5-B4：从只读硬件分区 build.prop 按优先级提取真实属性（抗全局 resetprop 机型伪装）
_mh_prop_from_files() {
    local _f _k _v
    for _f in /my_manifest/build.prop /odm/build.prop /odm/etc/build.prop /my_product/build.prop /vendor/build.prop; do
        [ -r "$_f" ] || continue
        for _k in "$@"; do
            _v=$(awk -F= -v k="$_k" '
                /^[[:space:]]*#/ { next }
                $1 == k {
                    sub(/^[^=]*=/, "")
                    gsub(/\r/, "")
                    print
                    exit
                }' "$_f" 2>/dev/null)
            if [ -n "$_v" ] && [ "$_v" != "UNKNOWN" ] && [ "$_v" != "unknown" ]; then
                printf '%s\n' "$_v"
                return 0
            fi
        done
    done
    return 1
}

_prj=""
[ -r /proc/oplusVersion/prjName ] && _prj=$(tr -d '[:space:]' < /proc/oplusVersion/prjName 2>/dev/null)
_model=$(_mh_prop_from_files ro.product.odm.model ro.product.vendor.model ro.product.bootimage.model ro.product.model 2>/dev/null)
_device=$(_mh_prop_from_files ro.product.odm.device ro.product.vendor.device ro.product.bootimage.device ro.product.device 2>/dev/null)
if command -v getprop >/dev/null 2>&1; then
    [ -n "$_model" ] || _model=$(getprop ro.product.odm.model 2>/dev/null)
    [ -n "$_model" ] || _model=$(getprop ro.product.vendor.model 2>/dev/null)
    [ -n "$_model" ] || _model=$(getprop ro.product.model 2>/dev/null)
    [ -n "$_device" ] || _device=$(getprop ro.product.odm.device 2>/dev/null)
    [ -n "$_device" ] || _device=$(getprop ro.product.vendor.device 2>/dev/null)
    [ -n "$_device" ] || _device=$(getprop ro.product.device 2>/dev/null)
fi
if [ "$_prj" = "24811" ]; then
    _model="PKR110"
fi

# 一加 Ace 5 Pro（PKR110）判定：与 Rust `device::is_pkr110_model` 同语义（叠加 prjName 双向硬锚防伪装）
_mh_is_pkr110() {
    if [ -n "$_prj" ]; then
        [ "$_prj" = "24811" ] && return 0
        return 1
    fi
    case "$1" in
        *PKR110*|*OP60EBL1*|*Ace5Pro*|*Ace\ 5\ Pro*|*ace5pro*|*ACE5PRO*) return 0 ;;
    esac
    return 1
}

ui_print "- 梦华萤律 / Menghua Tempo（MHT）${_ver}"
ui_print "- 当前设备: ${_model:-未知} / ${_device:-未知}"
if _mh_is_pkr110 "$_model $_device"; then
    ui_print "- 机型模式: 旗舰深度适配模式（一加 Ace 5 Pro 全套定制增强 + 内置 LZ4KDS 支持）"
elif [ -d /sys/class/oplus_chg ] || [ -e /proc/oplus-votable ]; then
    ui_print "- 机型模式: 欧加通用适配模式（运行时设备树自动标定 + 多 KMI 内核钩子；Ace 5 Pro 专属内置 LZ4KDS 已自动安全隔离）"
else
    ui_print "- 警告: 未检测到欧加系 oplus_chg 框架，充电控流仅支持欧加系设备；其余独立功能按需可用"
fi
ui_print "- 内置组件: menghua_core（Rust 主控）/ charge_monitor / touch / zram / volume / webui_config"
ui_print "- menghua_core: UFCS/PPS 恒压、5A PPS、解容、亮屏快充、智能温控、触控采样率、ZRAM、媒体音量与防超级省电"
ui_print "- charge_monitor: 充电曲线 CSV 记录、会话历史与 WebUI 图表"
ui_print "- touch: 触控 XML 覆盖 + 120/240/360Hz 或 60–1000Hz 自定义采样率"
ui_print "- media_volume: 媒体音量 原厂(不做修改)/适中(30，默认)/均衡(50) 或 5–100 自定义总档位（重启生效）"
ui_print "- zram: 开机按配置重建 zram0，容量 10–24G 预设/自定义，算法自动检测内核支持"
ui_print "- webui_config: KernelSU/Magisk WebUI 配置、状态与监控"
ui_print "- 5A PPS 默认走免 DTBO 55W PPS 自动适配（Hook G）；已刷 5A 修改版 DTBO 则原生满血协同"
ui_print "- 内置多 KMI 内核矩阵 bin/ko/<kmi>.ko（ko_abi=10；生产档 6.6 / 6.12-6 / 6.12-5，实验档 6.1 / 6.18）；启动时按 KMI 自动路由并用 puc_stat 校验钩子，不可用时降级用户态控充"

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
    local _kver _kmi _kmi_ok=0 _ko_loaded=0 _puc="" _hook_ok=0
    local _root="未知" _dtbo="未知" _dl="无" _soh="" _os="" _av="" _concl="" _b _v _dev_ok=0
    _kver=$(uname -r 2>/dev/null)
    _kmi=$(_mh_kmi_key "$_kver" 2>/dev/null)
    # 多 KMI：只要 ZIP 内置了该 KMI 对应的 bin/ko/<kmi>.ko 即视为可加载
    [ -n "$_kmi" ] && [ -f "$MODPATH/bin/ko/${_kmi}.ko" ] && _kmi_ok=1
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
    _mh_is_pkr110 "$_model $_device" && _dev_ok=1
    if [ "$_dev_ok" != "1" ]; then
        if [ -d /sys/class/oplus_chg ] || [ -e /proc/oplus-votable ]; then
            _concl="欧加通用适配模式（运行时设备树自动标定；Ace 5 Pro 专属内置 LZ4KDS 已隔离）"
        else
            _concl="非欧加系设备（仅充电控流受限，独立功能按需可用）"
        fi
    elif [ "$_kmi_ok" != "1" ]; then
        _concl="旗舰深度适配模式 · 用户态降级（KMI 未内置，KO 不加载）"
    elif [ "$_ko_loaded" = "1" ] && [ "$_hook_ok" != "1" ]; then
        _concl="旗舰深度适配模式 · 用户态降级（KO 探针异常）"
    elif [ "$_ko_loaded" = "1" ]; then
        _concl="旗舰深度适配模式 · 全功能（KO 已加载，钩子正常）"
    else
        _concl="旗舰深度适配模式 · 全功能（KO 可加载，重启后生效）"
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
_new_conf="$MODPATH/menghua_tempo.conf"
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

# 安全复制单个文件并校验退出码
_mh_cp_checked() {
    local _src=$1 _dst=$2 _label=$3
    if cp -af "$_src" "$_dst" && [ -e "$_dst" ]; then
        return 0
    fi
    ui_print "- 警告: 保留 ${_label} 失败（$_src -> $_dst）"
    return 1
}

# 跨 ID 迁移单文件：目标不存在直接复制；同名则先 cmp -s，内容一致跳过，内容不同改名保留
_mh_migrate_file_safe() {
    local _src=$1 _dst=$2 _old_id=$3 _alt _idx
    [ -f "$_src" ] || return 0
    if [ ! -e "$_dst" ]; then
        cp -af "$_src" "$_dst" && [ -f "$_dst" ] && return 0
        ui_print "- 警告: 迁移失败: ${_src##*/} -> ${_dst##*/}"
        return 1
    fi
    if cmp -s "$_src" "$_dst" 2>/dev/null; then
        return 0
    fi
    _alt="${_dst}.migrated_${_old_id}"
    if [ -e "$_alt" ]; then
        _idx=1
        while [ -e "${_alt}.${_idx}" ] && [ "$_idx" -lt 100 ]; do
            _idx=$((_idx + 1))
        done
        _alt="${_alt}.${_idx}"
    fi
    if cp -af "$_src" "$_alt" && [ -f "$_alt" ]; then
        ui_print "- [迁移保留] 同名异内容，已保留为: ${_alt##*/}"
        return 0
    fi
    ui_print "- 警告: 迁移同名异内容文件失败: ${_src##*/} -> ${_alt##*/}"
    return 1
}

# 确定覆盖升级/原地备份保留源（支持 update-binary 原地备份目录 MHT_INPLACE_BAK）
# V3.4.0：KSU/Magisk 与 update-binary 可能在执行 customize.sh 前就创建空的
# /data/adb/modules/menghua_tempo（仅 module.prop/update），因此「同 ID 覆盖升级」
# 必须判定该目录内已有正式配置或日志，不能只判目录存在。
_new_mod_dir="/data/adb/modules/menghua_tempo"
_old_mod_dir="/data/adb/modules/menghua_ace5pro"
_upgrade_src=""
_upgrade_from_bak=0
_cross_id=0
_same_id_upgrade=0
if [ -f "$_new_mod_dir/menghua_tempo.conf" ] || [ -d "$_new_mod_dir/logs" ]; then
    _same_id_upgrade=1
fi
if [ -n "${MHT_INPLACE_BAK:-}" ] && [ -d "$MHT_INPLACE_BAK" ]; then
    _upgrade_src="$MHT_INPLACE_BAK"
    _upgrade_from_bak=1
elif [ "$_same_id_upgrade" = "1" ] && [ -n "$_modpath_norm" ] && [ "$_modpath_norm" != "$_new_mod_dir" ] && [ -d "$_new_mod_dir" ]; then
    _upgrade_src="$_new_mod_dir"
elif [ "$_same_id_upgrade" = "0" ] && [ -d "$_old_mod_dir" ] && [ "$_old_mod_dir" != "$_modpath_norm" ]; then
    # 首次跨 ID 搬家（新 ID 目录内尚无正式配置与日志）
    _cross_id=1
elif [ "$_modpath_norm" = "$_new_mod_dir" ] && [ -f "$_new_conf" ]; then
    # 原地安装且未经过备份时，现有配置即用户配置
    _have_conf=1
fi

# ---- V3.4.0：从旧前身 menghua_ace5pro 跨 ID 搬家（先拷后验，绝不丢数）----
_mig_ok=1
if [ "$_cross_id" = "1" ]; then
    ui_print "- 检测到旧模块 menghua_ace5pro，开始跨 ID 无损搬家至 menghua_tempo"
    # 1) 主配置
    if [ -f "$_old_mod_dir/menghua_ace5pro.conf" ]; then
        if [ "$_have_conf" = "0" ]; then
            if cp -af "$_old_mod_dir/menghua_ace5pro.conf" "$_new_conf" && [ -s "$_new_conf" ]; then
                _have_conf=1
                ui_print "- 已迁移旧配置: menghua_ace5pro.conf -> menghua_tempo.conf"
            else
                _mig_ok=0
                ui_print "- 警告: 旧配置 menghua_ace5pro.conf 复制失败"
            fi
        else
            _mh_migrate_file_safe "$_old_mod_dir/menghua_ace5pro.conf" "$_new_conf" "menghua_ace5pro" || _mig_ok=0
        fi
    fi
    # 2) 规则与裁决（逐一无损迁移并校验）
    for _ufile in app_charge_rules.conf touch_rules.conf conflict_decisions.conf touch_app_rules.conf app_names.conf; do
        [ -f "$_old_mod_dir/$_ufile" ] || continue
        _mh_migrate_file_safe "$_old_mod_dir/$_ufile" "$MODPATH/$_ufile" "menghua_ace5pro" || _mig_ok=0
        [ -f "$MODPATH/$_ufile" ] || _mig_ok=0
    done
    # 3) 自定义壁纸与资源
    if [ -d "$_old_mod_dir/wallpapers" ]; then
        mkdir -p "$MODPATH/wallpapers" 2>/dev/null || _mig_ok=0
        for _f in "$_old_mod_dir"/wallpapers/*; do
            [ -f "$_f" ] || continue
            _mh_cp_checked "$_f" "$MODPATH/wallpapers/${_f##*/}" "wallpapers/${_f##*/}" || _mig_ok=0
        done
    fi
    for _img in custom_wallpaper.jpg custom_hero_bg.jpg; do
        [ -f "$_old_mod_dir/webroot/$_img" ] || continue
        mkdir -p "$MODPATH/webroot" 2>/dev/null || _mig_ok=0
        _mh_cp_checked "$_old_mod_dir/webroot/$_img" "$MODPATH/webroot/$_img" "webroot/$_img" || _mig_ok=0
    done
    # 4) 状态、归属凭证、防省电 6 文件、冲突裁决、备份与历史曲线（存在 + 字节一致双校验）
    mkdir -p "$MODPATH/logs" 2>/dev/null || _mig_ok=0
    for _sf in .ota_baseline .first_run_done .ui_prefs.json .zram_managed .touch_state \
               devicepolicy.orig.xml .devicepolicy.orig .devicepolicy.applied .devicepolicy.ver .devicepolicy.fp .low_batt_faked \
               conflict_decisions.conf .low_batt_policy_bak.xml .low_batt_applied .csv_rows.cache \
               session_notes.conf .last_good_compat .prev_good_compat .reason_timeline .last_conf_txn .csv_meta.cache; do
        [ -f "$_old_mod_dir/logs/$_sf" ] || continue
        if _mh_cp_checked "$_old_mod_dir/logs/$_sf" "$MODPATH/logs/$_sf" "logs/$_sf"; then
            if [ "$(wc -c < "$_old_mod_dir/logs/$_sf" 2>/dev/null | tr -d '[:space:]')" != "$(wc -c < "$MODPATH/logs/$_sf" 2>/dev/null | tr -d '[:space:]')" ]; then
                _mig_ok=0
                ui_print "- 警告: logs/$_sf 字节校验不一致"
            fi
        else
            _mig_ok=0
        fi
    done
    # 旧日志改名: menghua_ace5pro.log* -> menghua_tempo.log*
    for _f in "$_old_mod_dir"/logs/menghua_ace5pro.log*; do
        [ -f "$_f" ] || continue
        _b=${_f##*/}
        _suf=${_b#menghua_ace5pro.log}
        _dst="$MODPATH/logs/menghua_tempo.log$_suf"
        if _mh_cp_checked "$_f" "$_dst" "logs/$_b"; then
            if [ "$(wc -c < "$_f" 2>/dev/null | tr -d '[:space:]')" != "$(wc -c < "$_dst" 2>/dev/null | tr -d '[:space:]')" ]; then
                _mig_ok=0
                ui_print "- 警告: logs/$_b 字节校验不一致"
            fi
        else
            _mig_ok=0
        fi
    done
    # 全部 logs/*.csv 与 logs/*.csv.gz（同名复制 + 大小一致）
    for _f in "$_old_mod_dir"/logs/*.csv "$_old_mod_dir"/logs/*.csv.gz; do
        [ -f "$_f" ] || continue
        _dst="$MODPATH/logs/${_f##*/}"
        if _mh_cp_checked "$_f" "$_dst" "logs/${_f##*/}"; then
            if [ "$(wc -c < "$_f" 2>/dev/null | tr -d '[:space:]')" != "$(wc -c < "$_dst" 2>/dev/null | tr -d '[:space:]')" ]; then
                _mig_ok=0
                ui_print "- 警告: logs/${_f##*/} 字节校验不一致"
            fi
        else
            _mig_ok=0
        fi
    done
    if [ "$_mig_ok" = "1" ]; then
        ui_print "- 跨 ID 搬家资产校验通过（配置/规则/壁纸/状态/日志/CSV）"
    else
        ui_print "- 警告: 跨 ID 搬家部分资产校验未通过，将仅停用旧模块并完整保留 $_old_mod_dir"
    fi
fi

# 覆盖升级 / 原地恢复：逐项复制并校验配置、规则、自定义图片与历史日志
_upgrade_ok=1
if [ "$_cross_id" != "1" ] && [ -n "$_upgrade_src" ]; then
    _src_conf=""
    if [ -f "$_upgrade_src/menghua_tempo.conf" ]; then
        _src_conf="$_upgrade_src/menghua_tempo.conf"
    elif [ -f "$_upgrade_src/menghua_ace5pro.conf" ]; then
        _src_conf="$_upgrade_src/menghua_ace5pro.conf"
    fi
    if [ -n "$_src_conf" ]; then
        ui_print "- 保留已有配置: ${_src_conf##*/}"
        if _mh_cp_checked "$_src_conf" "$_new_conf" "${_src_conf##*/}" && [ -s "$_new_conf" ]; then
            _have_conf=1
        else
            _upgrade_ok=0
        fi
    fi
    # 触控按应用规则、前台联动规则、冲突裁决与应用名称映射（用户数据，必须跨升级保留并逐项验错）
    for _ufile in touch_rules.conf touch_app_rules.conf app_charge_rules.conf app_names.conf conflict_decisions.conf; do
        if [ -f "$_upgrade_src/$_ufile" ]; then
            ui_print "- 保留用户规则: $_ufile"
            _mh_cp_checked "$_upgrade_src/$_ufile" "$MODPATH/$_ufile" "$_ufile" || _upgrade_ok=0
        fi
    done
    # V3.2.0 3E：保留自定义模块内壁纸与首页状态卡背景图（含可能后缀变体）
    for _img in custom_wallpaper.jpg custom_hero_bg.jpg; do
        if [ -f "$_upgrade_src/webroot/$_img" ]; then
            ui_print "- 保留自定义图片: webroot/$_img"
            if mkdir -p "$MODPATH/webroot"; then
                _mh_cp_checked "$_upgrade_src/webroot/$_img" "$MODPATH/webroot/$_img" "webroot/$_img" || _upgrade_ok=0
            else
                _upgrade_ok=0
                ui_print "- 警告: 创建 $MODPATH/webroot 失败"
            fi
        fi
    done
    if [ -d "$_upgrade_src/logs" ]; then
        ui_print "- 保留历史日志与充电记录: logs/"
        if mkdir -p "$MODPATH/logs" && cp -af "$_upgrade_src/logs/." "$MODPATH/logs/"; then
            if [ -f "$_upgrade_src/logs/conflict_decisions.conf" ] && [ ! -f "$MODPATH/logs/conflict_decisions.conf" ]; then
                _upgrade_ok=0
                ui_print "- 警告: 冲突裁决记录 conflict_decisions.conf 复制校验失败"
            fi
        else
            _upgrade_ok=0
            ui_print "- 警告: 保留 logs/ 历史记录时发生复制错误，请检查存储空间"
        fi
        rm -rf "$MODPATH/logs/.menghua_ace5pro.lock" \
               "$MODPATH/logs/.service.lock" \
               "$MODPATH/logs/.conf.lock" \
               "$MODPATH/logs"/.*.lock.stale.* 2>/dev/null
        rm -f "$MODPATH/logs/.ht_hold" \
              "$MODPATH/logs/.thermal" \
              "$MODPATH/logs/.state" \
              "$MODPATH/logs/.touch_state" \
              "$MODPATH/logs/.touch_loop.pid" \
              "$MODPATH/logs/.touch_fg" \
              "$MODPATH/logs/.touch_fg.ts" \
              "$MODPATH/logs/.low_batt.pid" \
              "$MODPATH/logs/.shell_inject" \
              "$MODPATH/logs/.watchdog" \
              "$MODPATH/logs/.ko_insmod_pending" \
              "$MODPATH/logs/.session_adv" \
              "$MODPATH/logs/.temp_full_once" \
              "$MODPATH/logs/.wait.pid" \
              "$MODPATH/logs/.dt_chg_fv" \
              "$MODPATH/logs/.dt_term_coeff_cache" \
              "$MODPATH/logs/.zram_managed" \
              "$MODPATH/logs/.csv_rows.cache" \
              "$MODPATH/logs/.thermal.tmp."* \
              "$MODPATH/logs/.state.tmp."* 2>/dev/null
        # 安装期避让记录每次重扫；用户二选一裁决记录必须保留
        rm -f "$MODPATH/logs/install_yields.conf" 2>/dev/null
    fi
fi
# W5-B4：清理旧版机型缓存，确保重启/热刷后主控按 hw1: 硬件真身取证链重新生成
rm -f "$MODPATH/logs/.device_model" 2>/dev/null
# ---- 覆盖升级：按本机导出 CRC 选包刷新内置 LZ4KDS preinit（零侵入，默认不创建）----
_old_mod="$_old_mod_dir"
_old_preinit_conf=""
if [ -f "$_new_mod_dir/preinit/preinit.conf" ]; then
    _old_preinit_conf="$_new_mod_dir/preinit/preinit.conf"
elif [ -f "$_old_mod_dir/preinit/preinit.conf" ]; then
    _old_preinit_conf="$_old_mod_dir/preinit/preinit.conf"
fi
if [ "$_upgrade_from_bak" = "1" ] && [ -f "$MHT_INPLACE_BAK/preinit/preinit.conf" ]; then
    _old_preinit_conf="$MHT_INPLACE_BAK/preinit/preinit.conf"
fi
_ext_conflict=0
for _root in /data/adb/modules /data/adb/modules_update; do
    for _id in lz4kds lz4kds_sidecar op13_zram_extend ace5pro_lz4kds Easy_ZRAM; do
        if [ -d "$_root/$_id" ] && \
           [ ! -f "/data/adb/modules/$_id/disable" ] && \
           [ ! -f "/data/adb/modules/$_id/remove" ] && \
           [ ! -f "/data/adb/modules_update/$_id/disable" ] && \
           [ ! -f "/data/adb/modules_update/$_id/remove" ]; then
            _ext_conflict=1
        fi
    done
done
# 仅清理本模块自己在 KSU metadata 下的 preinit 副本（绝不触碰其他模块）
_mh_clear_our_preinit_meta() {
    rm -rf /metadata/vold/ksu/preinit/menghua_tempo \
           /metadata/watchdog/ksu/preinit/menghua_tempo \
           /metadata/ksu/preinit/menghua_tempo \
           /metadata/vold/ksu/preinit/menghua_ace5pro \
           /metadata/watchdog/ksu/preinit/menghua_ace5pro \
           /metadata/ksu/preinit/menghua_ace5pro 2>/dev/null
    if [ -x /data/adb/ksu/bin/ksud ]; then
        /data/adb/ksu/bin/ksud initrc refresh 2>/dev/null
    fi
}
if ! _mh_is_pkr110 "$_model $_device"; then
    # 外机双保险：绝不部署 Ace 5 Pro 专属内置 LZ4KDS 侧载，并清理自身 metadata 副本
    rm -rf "$MODPATH/preinit"
    _mh_clear_our_preinit_meta
    ui_print "- 非 PKR110 机型：Ace 5 Pro 专属内置 LZ4KDS 侧载已自动安全隔离（未创建 preinit/，已清理自身 metadata 副本）"
elif [ -f "$_old_preinit_conf" ] && [ "$_ext_conflict" = "0" ]; then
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
        # 原地安装且未从备份目录读取时禁止同文件自拷贝
        if [ "$_old_preinit_conf" != "$MODPATH/preinit/preinit.conf" ]; then
            cp -f "$_old_preinit_conf" "$MODPATH/preinit/preinit.conf" || _upgrade_ok=0
        fi
        ui_print "- 已按本机内核导出 CRC 刷新内置 LZ4KDS KO（$_ko_rel）"
    else
        rm -rf "$MODPATH/preinit"
        _mh_clear_our_preinit_meta
        ui_print "- 警告: 无法确认本机可用的 LZ4KDS KO 变体（内核/导出 CRC 不匹配或资产缺失），已清理 preinit/ 与 KSU metadata 副本，请开机后在 WebUI 重新开启"
    fi
else
    rm -rf "$MODPATH/preinit"
    if [ "$_ext_conflict" = "1" ]; then
        _mh_clear_our_preinit_meta
        ui_print "- 检测到外部 ZRAM/LZ4KDS 模块活跃，本模块已自动避让并清理自身 preinit 与 metadata 副本（原模块文件完整保留）"
    fi
fi
# ---- V3.4.0 / V3.6.0 MHT-P1-10：跨 ID 搬家收尾（先 S4.6 退役删旧 preinit -> 再 S4.5 清 metadata 刷新 -> S4.7 APK 双写偏好）----
if [ "$_cross_id" = "1" ]; then
    _had_old_preinit=0
    [ -f "$_old_mod_dir/preinit/preinit.conf" ] && _had_old_preinit=1
    # S4.6 必须先于 S4.5 执行：先移除旧模块 preinit/ 并打上退役标记，防止紧随其后的 ksud initrc refresh
    # 扫描仍处于启用态的 $_old_mod_dir 把旧 menghua_ace5pro preinit 重新刷回 /metadata。
    if [ "$_mig_ok" = "1" ] && [ "$_upgrade_ok" = "1" ]; then
        rm -rf "$_old_mod_dir/preinit" 2>/dev/null
        rm -f "$_old_mod_dir/uninstall.sh" \
              "$_old_mod_dir/logs/.zram_managed" \
              "$_old_mod_dir/logs/.devicepolicy.applied" \
              "$_old_mod_dir/logs/.low_batt_faked" \
              "$_old_mod_dir/logs/.low_batt_applied" \
              "$_old_mod_dir/logs/.touch_state" 2>/dev/null
        touch "$_old_mod_dir/disable" "$_old_mod_dir/remove" 2>/dev/null
        ui_print "- 已安全退役旧模块 menghua_ace5pro（disable+remove），重启后由管理器原生清理"
    else
        touch "$_old_mod_dir/disable" 2>/dev/null
        ui_print "- 警告: 跨 ID 迁移校验未完全通过，已仅停用旧模块并完整保留 $_old_mod_dir 供手工核查"
    fi
    # S4.5 preinit 接力：旧目录已打 disable 后再清理旧名 metadata + 刷新 ksud initrc
    if [ "$_had_old_preinit" = "1" ] || [ -f "$MODPATH/preinit/preinit.conf" ]; then
        for _base in /metadata/vold/ksu/preinit /metadata/watchdog/ksu/preinit /metadata/ksu/preinit; do
            rm -rf "$_base/menghua_ace5pro" 2>/dev/null
            if [ -d "$_base/menghua_ace5pro" ]; then
                _mig_ok=0
                ui_print "- 警告: 旧 preinit 元数据清理失败: $_base/menghua_ace5pro"
            fi
        done
        if [ -f "$MODPATH/preinit/preinit.conf" ]; then
            mkdir -p "$MODPATH/logs" 2>/dev/null
            printf 'cross_id_mig\n' > "$MODPATH/logs/.lz4kds_refresh_pending" 2>/dev/null
            chmod 0644 "$MODPATH/logs/.lz4kds_refresh_pending" 2>/dev/null
        fi
        if [ -x /data/adb/ksu/bin/ksud ]; then
            /data/adb/ksu/bin/ksud initrc refresh >/dev/null 2>&1 || ui_print "- 提示: ksud initrc refresh 未返回成功，重启后由开机自愈接力"
        fi
    fi
    # S4.7 壳偏好导出（先落盘双写，真正的 pm install / 延迟 pm uninstall 移至脚本最末尾
    # set_perm_recursive 之后执行，防止从旧壳 com.menghua.ace5pro 在线更新时 pm uninstall
    # 强杀父进程组导致 customize.sh 未赋权即被腰斩）
    _need_apk_swap=0
    if command -v pm >/dev/null 2>&1; then
        if pm path com.menghua.ace5pro >/dev/null 2>&1; then
            _need_apk_swap=1
            for _pf in /data/data/com.menghua.ace5pro/shared_prefs/menghua_shell_prefs.xml \
                       /data/user/0/com.menghua.ace5pro/shared_prefs/menghua_shell_prefs.xml; do
                [ -r "$_pf" ] || continue
                _tb=$(sed -n 's/.*<string name="tile_binding">\([^<]*\)<\/string>.*/\1/p' "$_pf" 2>/dev/null | head -n 1)
                _ln=$(sed -n 's/.*<boolean name="live_notify_enabled" value="\([^"]*\)".*/\1/p' "$_pf" 2>/dev/null | head -n 1)
                _lm=$(sed -n 's/.*<string name="live_notify_mode">\([^<]*\)<\/string>.*/\1/p' "$_pf" 2>/dev/null | head -n 1)
                _mig_prefs="$MODPATH/logs/.shell_prefs_mig"
                mkdir -p "$MODPATH/logs" 2>/dev/null
                : > "$_mig_prefs" 2>/dev/null
                [ -n "$_tb" ] && printf 'tile_binding=%s\n' "$_tb" >> "$_mig_prefs"
                [ -n "$_ln" ] && printf 'live_notify_enabled=%s\n' "$_ln" >> "$_mig_prefs"
                [ -n "$_lm" ] && printf 'live_notify_mode=%s\n' "$_lm" >> "$_mig_prefs"
                chmod 0644 "$_mig_prefs" 2>/dev/null
                if [ -d "$_old_mod_dir" ] && [ "$_old_mod_dir" != "$MODPATH" ]; then
                    mkdir -p "$_old_mod_dir/logs" 2>/dev/null
                    cp -f "$_mig_prefs" "$_old_mod_dir/logs/.shell_prefs_mig" 2>/dev/null
                    chmod 0644 "$_old_mod_dir/logs/.shell_prefs_mig" 2>/dev/null
                fi
                break
            done
        else
            ui_print "- 如需桌面入口「萤律」、快捷磁贴与实时通知，可在开机后向导或模块目录 apk/ 安装"
        fi
    fi
fi
# 同 ID 升级路径：残留旧前身目录仍启用时仅提示（绝不反向覆盖已运行的新 ID 数据）
if [ "$_cross_id" != "1" ] && [ -d "$_old_mod_dir" ] && [ ! -f "$_old_mod_dir/disable" ]; then
    ui_print "- 提示: 检测到旧版 menghua_ace5pro 仍处于启用态，请在管理器停用或卸载旧版以免双守护"
fi

# 仅在全部恢复项核验无误后清理原地安装临时备份目录；有任一失败则保留目录供手工找回
if [ "$_upgrade_from_bak" = "1" ]; then
    if [ "$_upgrade_ok" = "1" ]; then
        rm -rf "$MHT_INPLACE_BAK" 2>/dev/null
    else
        ui_print "- 警告: 部分旧数据恢复校验未通过，已保留备份目录 $MHT_INPLACE_BAK 供手工核查"
    fi
fi
# ---- 从旧 pkr110_menghuaovo 模块迁移配置、日志与 CSV（同名异内容改名保留，绝不丢数）----
_old=/data/adb/modules/pkr110_menghuaovo
if [ -d "$_old" ] && [ "$_old" != "$_modpath_norm" ]; then
    ui_print "- 检测到旧 PKR110-menghuaovo 模块，迁移配置与历史记录"
    _mig_ok=1
    if [ -f "$_old/pkr110.conf" ]; then
        if [ "$_have_conf" = "0" ]; then
            if cp -af "$_old/pkr110.conf" "$_new_conf" && [ -s "$_new_conf" ]; then
                _have_conf=1
                ui_print "- 已迁移旧配置: pkr110.conf -> menghua_tempo.conf"
            else
                _mig_ok=0
                ui_print "- 警告: 旧配置 pkr110.conf 复制失败，已保留原目录"
            fi
        else
            _mh_migrate_file_safe "$_old/pkr110.conf" "$_new_conf" "pkr110_menghuaovo" || _mig_ok=0
        fi
    fi
    if [ -d "$_old/logs" ]; then
        if mkdir -p "$MODPATH/logs"; then
            for f in "$_old"/logs/pkr110.log*; do
                [ -f "$f" ] || continue
                case "${f##*/}" in
                    pkr110.log)   _dst="$MODPATH/logs/menghua_tempo.log" ;;
                    pkr110.log.*) _dst="$MODPATH/logs/menghua_tempo.log.${f##*.}" ;;
                    *) continue ;;
                esac
                _mh_migrate_file_safe "$f" "$_dst" "pkr110_menghuaovo" || _mig_ok=0
            done
            for f in "$_old"/logs/pkr110-run-*.csv*; do
                [ -f "$f" ] || continue
                _b=${f##*/}
                _b=${_b#pkr110-run-}
                _dst="$MODPATH/logs/menghua_ace5pro-run-$_b"
                _mh_migrate_file_safe "$f" "$_dst" "pkr110_menghuaovo" || _mig_ok=0
            done
            for f in "$_old"/logs/*.csv "$_old"/logs/*.csv.gz "$_old"/logs/*.log; do
                [ -f "$f" ] || continue
                case "${f##*/}" in
                    pkr110.log|pkr110.log.*|pkr110-run-*) continue ;;
                esac
                _dst="$MODPATH/logs/${f##*/}"
                _mh_migrate_file_safe "$f" "$_dst" "pkr110_menghuaovo" || _mig_ok=0
            done
            if [ "$_mig_ok" = "1" ]; then
                ui_print "- 已迁移历史日志与 CSV"
            else
                ui_print "- 警告: 部分旧日志或 CSV 迁移失败，已保留原目录以防丢数据"
            fi
        else
            _mig_ok=0
            ui_print "- 警告: 无法创建日志目录，已保留原目录"
        fi
    fi
    if [ "$_mig_ok" = "1" ] && [ "$_upgrade_ok" = "1" ]; then
        touch "$_old/disable" "$_old/remove" 2>/dev/null
        rm -rf "$_old" 2>/dev/null
        if [ -d "$_old" ]; then
            ui_print "- 警告: 旧模块目录未能完全删除，已标记 disable/remove（重启后不再加载）"
        else
            ui_print "- 已移除旧 PKR110-menghuaovo 模块目录"
        fi
    else
        touch "$_old/disable" 2>/dev/null
        ui_print "- 警告: 迁移或升级校验未完全通过，已仅停用旧模块并保留 $_old 文件供手工备份"
    fi
fi

# 注：V3.2.0 3G 起不再收编/删除任何外部充电/触控/音量/ZRAM 模块（含历史 cvchg），
# 统一交由下方 `_mh_scan_and_yield_conflicts` 只关闭本模块对应域，外部模块文件零触碰。
# V3.0 兼容提示：旧键 CAP_MAX 原样保留（由 Rust config.rs 平滑映射到 UFCS_CAP_MAX，不改写不删除）
if [ -f "$_new_conf" ] && grep -q '^[[:space:]]*CAP_MAX[[:space:]]*=' "$_new_conf" 2>/dev/null; then
    ui_print "- 检测到旧键 CAP_MAX：V3.0 自动兼容为 UFCS_CAP_MAX（保留原键，可无损回退 V2.4.2）"
fi

# 注：V3.2.0 3G 起不再自动删除/禁用/杀进程任何独立触控、音量、ZRAM 模块，
# 统一由 `_mh_scan_and_yield_conflicts` 关闭本模块对应功能域（外部模块零触碰）。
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
    # V3.2.0 3G：充电接管总开关（1=接管充电控流与 cvchg.ko；0=仅停用充电控流，独立功能不受影响）
    grep -q '^CHARGE_ENABLE=' "$_new_conf" 2>/dev/null || {
        printf '\n# ---- 充电接管总开关（1=接管充电控流与 cvchg.ko；0=仅停用充电控流）----\nCHARGE_ENABLE=1\n' >> "$_new_conf"
    }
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
    # V3.3.0 4B 新增：普通有线 / 固定档 PD (9V) 充电提速（默认关闭；逐个补齐缺失键，保留用户已有值）
    grep -q '^PD_WIRED_BOOST_ENABLE=' "$_new_conf" 2>/dev/null || {
        printf '\n# ---- 普通有线 / 固定档 PD (9V) 充电提速（默认关闭）----\n# 1 = 启用；0 = 关闭（默认）。仅当 charge_type == PD(6) 且 VBUS >= 8V 时接管\nPD_WIRED_BOOST_ENABLE=0\n' >> "$_new_conf"
    }
    grep -q '^PD_WIRED_ICL_MA=' "$_new_conf" 2>/dev/null || {
        printf '# 输入端总线电流上限（mA，1000..3000，默认 2200）\nPD_WIRED_ICL_MA=2200\n' >> "$_new_conf"
    }
    grep -q '^PD_WIRED_FCC_MA=' "$_new_conf" 2>/dev/null || {
        printf '# 2S 电池端等效充电电流上限（mA，1000..4500，默认 2200）\nPD_WIRED_FCC_MA=2200\n' >> "$_new_conf"
    }
fi

# ---- V3.4.0 Wave 2：非 PKR110 外机「首次全新安装」按本机运行时 DT 自动标定配置 ----
# 随包 menghua_tempo.conf 写死了 PKR110 硅碳电芯的 4560mV 包络，外机直接沿用会过压；
# 仅当本机不是 PKR110 且没有继承任何既有配置时，才用本机标定值覆盖模板。
if [ "$_have_conf" = "0" ] && ! _mh_is_pkr110 "$_model $_device"; then
    _init_conf_ok=0
    if [ -f "$MODPATH/bin/menghua_core" ]; then
        chmod 0755 "$MODPATH/bin/menghua_core" 2>/dev/null || true
        if MODDIR="$MODPATH" "$MODPATH/bin/menghua_core" init-conf >/dev/null 2>&1 && [ -s "$_new_conf" ]; then
            _init_conf_ok=1
        fi
    fi
    if [ "$_init_conf_ok" = "1" ]; then
        ui_print "- 欧加通用适配：已按本机运行时设备树自动标定 menghua_tempo.conf"
    else
        # 无法运行 init-conf（跨架构 Recovery / 沙盒）→ 保守 4.45V 安全包络，绝不沿用 4.56V
        ui_print "- 欧加通用适配：本机无法执行 init-conf，已改用保守 4.45V 安全电压包络"
        _set_conf_key SETPOINT 4450 "$_new_conf"
        _set_conf_key VBAT_CV_ONLY 4450 "$_new_conf"
        _set_conf_key PPS_SETPOINT 4440 "$_new_conf"
        _set_conf_key VOLT_MAX 4455 "$_new_conf"
        _set_conf_key WARN_ZONE 4390 "$_new_conf"
        _set_conf_key STOP_ZONE 4420 "$_new_conf"
        _set_conf_key HARD_RED 4460 "$_new_conf"
        _set_conf_key FAILSAFE 4465 "$_new_conf"
        _set_conf_key FV_TARGET 4450 "$_new_conf"
        _set_conf_key PPS_CAP_MAX 3000 "$_new_conf"
        _set_conf_key UFCS_CAP_MAX 9100 "$_new_conf"
    fi
fi

# 注：V3.2.0 3G 起不再合并/移除 dtbo_desc_module，统一由 `_mh_scan_and_yield_conflicts`
# 按域（jierong + 必要时 low_batt）只关闭本模块对应功能，外部模块零触碰。
# ---- V3.2.0 3G 安装期轻量粗扫 + 我方分域自动避让（绝不触碰任何外部模块）----
# 命中后只关闭本模块对应功能域，外部模块文件/状态零修改；开机后可在 WebUI 二选一裁决。
_mh_yield_note() {
    printf '%s\t%s\t%s\n' "$1" "$2" "$3" >> "$MODPATH/logs/install_yields.conf" 2>/dev/null
    ui_print "- [自动避让] $3 ($2) [$1] → 已关闭本模块对应功能，原模块文件完整保留"
}

_mh_upgrade_conflict_note() {
    ui_print "- [冲突提醒] $3 ($2) [$1] → 覆盖升级保留已有开关，开机后可在 WebUI 诊断页确认处理"
}

_mh_scan_and_yield_conflicts() {
    local _root _m _id _idlow _name _namelow _meta _payload _blob _action _exact _d _f _seen_ids _dec_file
    [ -f "$_new_conf" ] || return 0
    mkdir -p "$MODPATH/logs" 2>/dev/null
    : > "$MODPATH/logs/install_yields.conf" 2>/dev/null
    _dec_file="$MODPATH/logs/conflict_decisions.conf"
    _seen_ids="|"
    # 先扫 modules_update 再扫 modules，双根同 ID 去重；任一根存在 disable/remove 均视为非活跃
    for _root in /data/adb/modules_update /data/adb/modules; do
        [ -d "$_root" ] || continue
        for _m in "$_root"/*; do
            [ -d "$_m" ] || continue
            _id=${_m##*/}
            case "$_id" in menghua_tempo|menghua_ace5pro|pkr110_menghuaovo|.*) continue ;; esac
            case "$_seen_ids" in *"|$_id|"*) continue ;; esac
            _seen_ids="${_seen_ids}${_id}|"
            if [ -f "/data/adb/modules/$_id/disable" ] || [ -f "/data/adb/modules/$_id/remove" ] || \
               [ -f "/data/adb/modules_update/$_id/disable" ] || [ -f "/data/adb/modules_update/$_id/remove" ]; then
                continue
            fi
            # 已在 WebUI 裁决过的模块跨升级尊重用户决定，不再重复拍回开关
            if [ -f "$_dec_file" ] && awk -F= -v id="$_id" '$1==id{f=1; exit} END{exit !f}' "$_dec_file" 2>/dev/null; then
                continue
            fi
            _idlow=$(printf '%s' "$_id" | tr 'A-Z' 'a-z')
            case "$_idlow" in
                magic_mount*|zygisk*|lsposed*|shamiko*|tricky_store*|playintegrity*|oh_my_keymint|device_faker|universal_display_oc|coloros_game_refresh|cosa_injector)
                    continue ;;
            esac
            _name=""
            if [ -f "$_m/module.prop" ]; then
                _name=$(awk -F= '$1=="name"{print $2; exit}' "$_m/module.prop" 2>/dev/null | tr -d '\r')
            fi
            [ -n "$_name" ] || _name="$_id"
            _namelow=$(printf '%s' "$_name" | tr 'A-Z' 'a-z')
            _meta="$_idlow $_namelow"
            # 载荷检测：脚本 / system.prop / sepolicy / preinit / bin / *.ko / tp 固件
            _payload=0
            for _f in service.sh post-fs-data.sh boot-completed.sh action.sh system.prop sepolicy.rule; do
                [ -f "$_m/$_f" ] && _payload=1
            done
            [ -d "$_m/preinit" ] && _payload=1
            [ -d "$_m/bin" ] && _payload=1
            [ -d "$_m/system/odm/firmware/tp" ] && _payload=1
            [ -d "$_m/odm/firmware/tp" ] && _payload=1
            for _f in "$_m"/*.ko; do
                [ -f "$_f" ] && _payload=1
            done
            # 精确高危 ID（不受纯静态 overlay 豁免）
            _exact=0
            case "$_idlow" in
                cvchg|op13-cvchg|op13_cvchg|acc|acca|batterychargelimit|charge_controller|oplus_chg_unlock|byby|lz4kds|lz4kds_sidecar|op13_zram_extend|ace5pro_lz4kds|easy_zram|uvctl|uv2800|dtbo_desc_module)
                    _exact=1 ;;
            esac
            if [ "$_exact" != "1" ] && [ "$_payload" != "1" ]; then
                continue   # 纯静态 UI 美化 overlay 豁免（状态栏电池图标/动画等）
            fi
            _blob=""
            for _f in service.sh post-fs-data.sh boot-completed.sh system.prop; do
                [ -f "$_m/$_f" ] && _blob="$_blob$(cat "$_m/$_f" 2>/dev/null)"
            done
            _action=""
            [ -f "$_m/action.sh" ] && _action=$(cat "$_m/action.sh" 2>/dev/null)

            # 1) charging
            _d=""
            case "$_idlow" in
                cvchg|op13-cvchg|op13_cvchg|acc|acca|batterychargelimit|charge_controller|oplus_chg_unlock|byby)
                    _d="charging" ;;
            esac
            if [ -z "$_d" ]; then
                case "$_meta" in
                    *charging*|*charge*|*battery*|*fastchg*|*supervooc*|*svooc*|*ufcs*|*快充*|*充电*|*控充*|*停充*|*旁路*)
                        _d="charging" ;;
                esac
            fi
            if [ -z "$_d" ] && printf '%s' "$_meta" | grep -Eiq '((^|[^a-z0-9])(pps|vooc|acc|acca|chg|batt|byby)($|[^a-z0-9]))'; then
                _d="charging"
            fi
            if [ -z "$_d" ] && printf '%s' "$_blob" | grep -qE '(/sys/module/cvchg|UFCS_IBUS|UFCS_CURR|PPS_CURR|VOOC_CURR|WIRED_FCC|WIRED_ICL|mmi_charging_enable|bcc_current|/proc/oplus-votable|/sys/class/oplus_chg)'; then
                _d="charging"
            fi
            if [ -n "$_d" ]; then
                if [ "$_have_conf" = "1" ]; then
                    _mh_upgrade_conflict_note charging "$_id" "$_name"
                else
                    _set_conf_key CHARGE_ENABLE 0 "$_new_conf"
                    _mh_yield_note charging "$_id" "$_name"
                fi
            fi

            # 2) shell_temp（含 action.sh 按需遮蔽 mmi_charging_enable / cool_down）
            _d=""
            if printf '%s' "$_blob" | grep -qE '(/proc/shell-temp|dumpsys horae)'; then _d="shell_temp"; fi
            if printf '%s' "$_action" | grep -qE '(/proc/shell-temp|dumpsys horae)'; then _d="shell_temp"; fi
            if printf '%s' "$_action" | grep -qE '(mount --bind|mount -o bind)' && \
               printf '%s' "$_action" | grep -qE '(mmi_charging_enable|cool_down)'; then
                _d="shell_temp"
            fi
            if [ -n "$_d" ]; then
                if [ "$_have_conf" = "1" ]; then
                    _mh_upgrade_conflict_note shell_temp "$_id" "$_name"
                else
                    _set_conf_key SHELL_TEMP_INJECT 0 "$_new_conf"
                    _mh_yield_note shell_temp "$_id" "$_name"
                fi
            fi

            # 3) zram（含 ace5pro_lz4kds / Easy_ZRAM）
            _d=""
            case "$_meta" in
                *zram*|*lz4k*|*hybridswap*|*内存压缩*) _d="zram" ;;
            esac
            [ -f "$_m/preinit/oplus_bsp_hybridswap_zram.ko" ] && _d="zram"
            if [ -z "$_d" ] && printf '%s' "$_blob" | grep -qE '(/sys/block/zram0|oplus_bsp_hybridswap_zram)'; then
                _d="zram"
            fi
            if [ -n "$_d" ]; then
                # 双 preinit ZRAM KO 无论首次安装还是升级都必须防碰撞
                if [ -f "$_m/preinit/oplus_bsp_hybridswap_zram.ko" ]; then
                    rm -rf "$MODPATH/preinit"
                    _mh_clear_our_preinit_meta
                fi
                if [ "$_have_conf" = "1" ]; then
                    _mh_upgrade_conflict_note zram "$_id" "$_name"
                else
                    _set_conf_key ZRAM_ENABLE 0 "$_new_conf"
                    rm -rf "$MODPATH/preinit"
                    _mh_clear_our_preinit_meta
                    _mh_yield_note zram "$_id" "$_name"
                fi
            fi

            # 4) touch（含 OPlusTouchOptimize_ACE5P）
            _d=""
            case "$_meta" in
                *touch*|*触控*|*采样率*|*oplustouchoptimize*) _d="touch" ;;
            esac
            if [ -z "$_d" ] && printf '%s' "$_blob" | grep -qE '(touchHidlTest|tp_fw_update)'; then
                _d="touch"
            fi
            [ -d "$_m/system/odm/firmware/tp" ] && _d="touch"
            [ -d "$_m/odm/firmware/tp" ] && _d="touch"
            if [ -n "$_d" ]; then
                if [ "$_have_conf" = "1" ]; then
                    _mh_upgrade_conflict_note touch "$_id" "$_name"
                else
                    _set_conf_key TOUCH_ENABLE 0 "$_new_conf"
                    _set_conf_key TOUCH_AUTO_SWITCH 0 "$_new_conf"
                    _mh_yield_note touch "$_id" "$_name"
                fi
            fi

            # 5) jierong（含 uvctl / uv2800 / dtbo_desc_module）
            _d=""
            case "$_idlow" in uvctl|uv2800|dtbo_desc_module) _d="jierong" ;; esac
            case "$_meta" in *解容*) _d="jierong" ;; esac
            if [ -z "$_d" ] && printf '%s' "$_blob" | grep -qE '(GAUGE_SHUTDOWN_VOLTAGE|TARGET_SHUTDOWN_VOLTAGE|TARGET_TERM_VOLTAGE)'; then
                _d="jierong"
            fi
            if [ -n "$_d" ]; then
                if [ "$_have_conf" = "1" ]; then
                    _mh_upgrade_conflict_note jierong "$_id" "$_name"
                else
                    _set_conf_key SHUTDOWN_ENABLE 0 "$_new_conf"
                    _set_conf_key SHUTDOWN_TERM_ENABLE 0 "$_new_conf"
                    if [ "$_idlow" = "dtbo_desc_module" ] && printf '%s' "$_blob" | grep -q 'dumpsys battery set level'; then
                        _set_conf_key LOW_BATT_HOLD_ENABLE 0 "$_new_conf"
                    fi
                    _mh_yield_note jierong "$_id" "$_name"
                fi
            fi

            # 6) volume（含 ACDH / ro.config.media_vol_steps）
            _d=""
            [ "$_idlow" = "acdh" ] && _d="volume"
            if [ -z "$_d" ] && [ -f "$_m/system.prop" ] && grep -q 'ro.config.media_vol_steps' "$_m/system.prop" 2>/dev/null; then
                _d="volume"
            fi
            if [ -n "$_d" ]; then
                if [ "$_have_conf" = "1" ]; then
                    _mh_upgrade_conflict_note volume "$_id" "$_name"
                else
                    _set_conf_key MEDIA_VOLUME_STEPS 0 "$_new_conf"
                    _mh_yield_note volume "$_id" "$_name"
                fi
            fi
        done
    done
    if [ -s "$MODPATH/logs/install_yields.conf" ]; then
        ui_print "- [自动避让] 已按域暂关本模块冲突功能；开机后可在 WebUI 诊断页二选一裁决（保留对方 / 卸载对方并启用本功能）"
    fi
}
_mh_scan_and_yield_conflicts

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
        printf '# Managed by Menghua Tempo (MHT)\n'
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
[ -f "$MODPATH/bin/menghua_tempo_webui.sh" ] && set_perm "$MODPATH/bin/menghua_tempo_webui.sh" 0 0 0755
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
[ -f "$MODPATH/action.sh" ] && set_perm "$MODPATH/action.sh" 0 0 0755
[ -d "$MODPATH/apk" ] && set_perm_recursive "$MODPATH/apk" 0 0 0755 0644
set_perm "$_new_conf" 0 0 0644

# S4.7 延迟收尾：所有文件赋权与配置落盘完成后再装新壳并脱离进程组延迟 3s 卸载旧壳，
# 确保通过旧壳 com.menghua.ace5pro 发起的在线更新（ksud module install）100% 正常返回后再卸旧壳。
if [ "${_need_apk_swap:-0}" = "1" ] && command -v pm >/dev/null 2>&1; then
    if [ -s "$MODPATH/apk/menghua_tempo.apk" ]; then
        _inst=$(pm install -r "$MODPATH/apk/menghua_tempo.apk" 2>&1)
        case "$_inst" in
            *Success*) ;;
            *)
                _sz=$(wc -c < "$MODPATH/apk/menghua_tempo.apk" 2>/dev/null | tr -d '[:space:]')
                if [ -n "$_sz" ] && [ "$_sz" -gt 0 ] 2>/dev/null; then
                    _inst=$(pm install -r -S "$_sz" < "$MODPATH/apk/menghua_tempo.apk" 2>&1)
                fi
                ;;
        esac
        case "$_inst" in
            *Success*)
                if pm path com.menghua.tempo >/dev/null 2>&1; then
                    if command -v setsid >/dev/null 2>&1; then
                        setsid sh -c 'sleep 3; pm uninstall com.menghua.ace5pro >/dev/null 2>&1' </dev/null >/dev/null 2>&1 &
                    else
                        ( sleep 3; pm uninstall com.menghua.ace5pro >/dev/null 2>&1 ) </dev/null >/dev/null 2>&1 &
                    fi
                    ui_print "- 已自动升级为「萤律」桌面应用并计划 3 秒后移除旧版「梦华工具箱」壳（重启后首次打开「萤律」请重新授予一次 Root 权限）"
                else
                    ui_print "- 新壳安装返回成功但未检测到包名，已保留旧壳"
                fi
                ;;
            *)
                ui_print "- 新壳安装未成功，已保留旧壳不卸载；可在开机后向导或模块目录 apk/ 手动安装"
                ;;
        esac
    else
        ui_print "- 未找到内置 apk/menghua_tempo.apk，已保留旧壳；可在开机后向导安装「萤律」"
    fi
fi
