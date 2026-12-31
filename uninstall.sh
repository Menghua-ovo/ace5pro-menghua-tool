#!/system/bin/sh
# 梦华萤律 — 卸载薄包装
# 实际逻辑：bin/menghua_core uninstall（停服务 / 还原触控与 ZRAM / 清理 / 卸载 .ko）
case "$0" in
    */*) _udir=${0%/*} ;;
    *)   _udir=. ;;
esac
MODDIR=$(cd "$_udir" 2>/dev/null && pwd)
if [ -z "$MODDIR" ]; then
    MODDIR=/data/adb/modules/menghua_tempo
    [ -d "$MODDIR" ] || { [ -d /data/adb/modules/menghua_ace5pro ] && MODDIR=/data/adb/modules/menghua_ace5pro; }
fi
CORE="$MODDIR/bin/menghua_core"
if [ ! -x "$CORE" ]; then
    # 兜底：核心缺失时也要清理内置 LZ4KDS 的 preinit 副本（含旧名遗留），重启 100% 还原原厂
    for _base in /metadata/vold/ksu/preinit /metadata/watchdog/ksu/preinit /metadata/ksu/preinit; do
        rm -rf "$_base/menghua_tempo" "$_base/menghua_ace5pro" 2>/dev/null
    done
    if [ -x /data/adb/ksu/bin/ksud ]; then
        /data/adb/ksu/bin/ksud initrc refresh >/dev/null 2>&1 || true
    fi
    echo "menghua_tempo: missing $CORE" >&2
    exit 1
fi
export MODDIR
exec "$CORE" uninstall
