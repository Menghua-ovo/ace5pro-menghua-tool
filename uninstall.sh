#!/system/bin/sh
# 梦华 Ace 5 Pro 工具箱 — 卸载薄包装
# 实际逻辑：bin/menghua_core uninstall（停服务 / 还原触控与 ZRAM / 清理 / 卸载 .ko）
case "$0" in
    */*) _udir=${0%/*} ;;
    *)   _udir=. ;;
esac
MODDIR=$(cd "$_udir" 2>/dev/null && pwd)
[ -n "$MODDIR" ] || MODDIR=/data/adb/modules/menghua_ace5pro
CORE="$MODDIR/bin/menghua_core"
if [ ! -x "$CORE" ]; then
    echo "menghua_ace5pro: missing $CORE" >&2
    exit 1
fi
export MODDIR
exec "$CORE" uninstall
