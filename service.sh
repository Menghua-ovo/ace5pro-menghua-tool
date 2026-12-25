#!/system/bin/sh
# 梦华 Ace 5 Pro 工具箱 — 开机服务薄包装
# 实际逻辑：bin/menghua_core service（Rust 主控 / KMI 门禁 / 看门狗 / 子系统）
case "$0" in
    */*) _sdir=${0%/*} ;;
    *)   _sdir=. ;;
esac
MODDIR=$(cd "$_sdir" 2>/dev/null && pwd)
[ -n "$MODDIR" ] || MODDIR=/data/adb/modules/menghua_ace5pro
CORE="$MODDIR/bin/menghua_core"
if [ ! -x "$CORE" ]; then
    echo "menghua_ace5pro: missing $CORE" >&2
    exit 1
fi
export MODDIR
exec "$CORE" service
