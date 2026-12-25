#!/system/bin/sh
# 梦华 Ace 5 Pro 工具箱 — post-fs-data 薄包装
# 实际逻辑：bin/menghua_core post-fs-data（清残留 / 触控 XML overlay）
case "$0" in
    */*) _pdir=${0%/*} ;;
    *)   _pdir=. ;;
esac
MODDIR=$(cd "$_pdir" 2>/dev/null && pwd)
[ -n "$MODDIR" ] || MODDIR=/data/adb/modules/menghua_ace5pro
CORE="$MODDIR/bin/menghua_core"
if [ ! -x "$CORE" ]; then
    echo "menghua_ace5pro: missing $CORE" >&2
    exit 1
fi
export MODDIR
exec "$CORE" post-fs-data
