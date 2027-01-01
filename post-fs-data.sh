#!/system/bin/sh
# 梦华萤律 — post-fs-data 薄包装
# 实际逻辑：bin/menghua_core post-fs-data（清残留 / 触控 XML overlay）
case "$0" in
    */*) _pdir=${0%/*} ;;
    *)   _pdir=. ;;
esac
MODDIR=$(cd "$_pdir" 2>/dev/null && pwd)
if [ -z "$MODDIR" ]; then
    MODDIR=/data/adb/modules/menghua_tempo
    [ -d "$MODDIR" ] || { [ -d /data/adb/modules/menghua_ace5pro ] && MODDIR=/data/adb/modules/menghua_ace5pro; }
fi
CORE="$MODDIR/bin/menghua_core"
if [ -f "$CORE" ] && [ ! -x "$CORE" ]; then
    chmod 0755 "$CORE" 2>/dev/null || true
fi
if [ ! -x "$CORE" ]; then
    echo "menghua_tempo: missing $CORE" >&2
    exit 1
fi
export MODDIR
exec "$CORE" post-fs-data
