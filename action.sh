#!/system/bin/sh
# 梦华萤律 —— 管理器卡片「操作」按钮一键入口
# 管理器执行 action.sh 时无内置输出函数，本脚本只用 echo/printf；不设 set -e，全程容错。
if [ -z "${MODDIR:-}" ]; then
    case "$0" in
        */*) _adir=${0%/*} ;;
        *)   _adir=. ;;
    esac
    MODDIR=$(cd "$_adir" 2>/dev/null && pwd)
    [ -n "$MODDIR" ] || MODDIR=/data/adb/modules/menghua_tempo
fi
CORE="$MODDIR/bin/menghua_core"
PKG="com.menghua.tempo"
OLD_PKG="com.menghua.ace5pro"

echo "- 梦华萤律 实时体检"

if [ -x "$CORE" ]; then
    _st=$(MODDIR="$MODDIR" "$CORE" webui status 2>/dev/null)
    _modver=$(printf '%s\n' "$_st" | grep -m1 '^MOD_VERSION=' | cut -d= -f2-)
    _runmode=$(printf '%s\n' "$_st" | grep -m1 '^RUN_MODE=' | cut -d= -f2-)
    _phase=$(printf '%s\n' "$_st" | grep -m1 '^CTL_PHASE=' | cut -d= -f2-)
    _proto=$(printf '%s\n' "$_st" | grep -m1 '^CHARGE_TYPE=' | cut -d= -f2-)
    _pack=$(printf '%s\n' "$_st" | grep -m1 '^PACK_MW=' | cut -d= -f2-)
    _btemp=$(printf '%s\n' "$_st" | grep -m1 '^BATT_TEMP=' | cut -d= -f2-)
    _zram=$(printf '%s\n' "$_st" | grep -m1 '^ZRAM_ACTIVE=' | cut -d= -f2-)
    _zalgo=$(printf '%s\n' "$_st" | grep -m1 '^ZRAM_ALGO_ACTIVE=' | cut -d= -f2-)
    _lz4=$(printf '%s\n' "$_st" | grep -m1 '^ZRAM_LZ4KDS_DETECTED=' | cut -d= -f2-)
    [ -n "$_modver" ] || _modver="unknown"
    case "$_proto" in
        0)  _proto_txt="未接入" ;;
        1)  _proto_txt="USB SDP" ;;
        2)  _proto_txt="DCP 5V" ;;
        3)  _proto_txt="USB CDP" ;;
        4)  _proto_txt="ACA" ;;
        5)  _proto_txt="Type-C" ;;
        6)  _proto_txt="PD" ;;
        7)  _proto_txt="PD DRP" ;;
        8)  _proto_txt="PPS" ;;
        9)  _proto_txt="PD SDP" ;;
        10) _proto_txt="Apple 5V" ;;
        11) _proto_txt="QC 2.0" ;;
        12) _proto_txt="QC 3.0" ;;
        13) _proto_txt="VOOC" ;;
        14) _proto_txt="SVOOC" ;;
        15) _proto_txt="UFCS" ;;
        *)  _proto_txt="协议($_proto)" ;;
    esac
    echo "1) 模块版本: $_modver"
    echo "2) 充电: 协议=$_proto_txt 相位=${_phase:-?} 整包功率=${_pack:-?}mW 电池温度=${_btemp:-?}(0.1°C)"
    echo "3) 运行模式: RUN_MODE=${_runmode:-?}"
    echo "4) ZRAM: 激活=${_zram:-?} 算法=${_zalgo:-?} 内置LZ4KDS检测=${_lz4:-?}"
else
    echo "1) 未找到 menghua_core（模块可能未安装完整）"
fi

_apk="$MODDIR/apk/menghua_tempo.apk"
[ -f "$_apk" ] || _apk="$MODDIR/apk/menghua_ace5pro_toolbox.apk"

if command -v pm >/dev/null 2>&1 && pm path "$PKG" >/dev/null 2>&1; then
    am start -n "$PKG/.MainActivity" >/dev/null 2>&1
    echo "5) 已拉起萤律 App"
elif command -v pm >/dev/null 2>&1 && pm path "$OLD_PKG" >/dev/null 2>&1; then
    echo "5) 检测到旧版「梦华工具箱」壳，正在尝试升级为「萤律」App..."
    _apk_ok=0
    if [ -f "$_apk" ]; then
        if [ -x "$CORE" ]; then
            _inst_out=$(MODDIR="$MODDIR" "$CORE" webui install_apk 2>/dev/null)
            case "$_inst_out" in
                *RESULT=ok*) _apk_ok=1 ;;
            esac
        else
            _sz=$(wc -c < "$_apk" 2>/dev/null | tr -d '[:space:]')
            if [ -n "$_sz" ] && [ "$_sz" -gt 0 ] 2>/dev/null; then
                pm install -r -S "$_sz" < "$_apk" >/dev/null 2>&1 && _apk_ok=1
            fi
        fi
    fi
    if [ "$_apk_ok" = "1" ] && pm path "$PKG" >/dev/null 2>&1; then
        pm uninstall "$OLD_PKG" >/dev/null 2>&1
        am start -n "$PKG/.MainActivity" >/dev/null 2>&1
        echo "   已升级为「萤律」App 并移除旧版壳（首次打开请重新授予一次 Root 权限）"
    else
        echo "   未找到或未安装成功的「萤律」内置 APK，请在 KernelSU WebUI 使用或手动安装 $MODDIR/apk/ 下 APK"
    fi
elif [ -f "$_apk" ] && command -v pm >/dev/null 2>&1; then
    echo "5) 未安装萤律 App，正在尝试安装内置 APK..."
    _apk_ok=0
    if [ -x "$CORE" ]; then
        _inst_out=$(MODDIR="$MODDIR" "$CORE" webui install_apk 2>/dev/null)
        case "$_inst_out" in
            *RESULT=ok*) _apk_ok=1 ;;
        esac
    else
        _sz=$(wc -c < "$_apk" 2>/dev/null | tr -d '[:space:]')
        if [ -n "$_sz" ] && [ "$_sz" -gt 0 ] 2>/dev/null; then
            pm install -r -S "$_sz" < "$_apk" >/dev/null 2>&1 && _apk_ok=1
        fi
    fi
    if [ "$_apk_ok" = "1" ]; then
        am start -n "$PKG/.MainActivity" >/dev/null 2>&1
        echo "   已安装并拉起萤律 App"
    else
        echo "   安装失败，请在 KernelSU WebUI 使用或手动安装 $MODDIR/apk/ 下 APK"
    fi
else
    echo "5) 未安装萤律 App，请在 KernelSU WebUI 使用或手动安装 $MODDIR/apk/ 下 APK"
fi
exit 0
