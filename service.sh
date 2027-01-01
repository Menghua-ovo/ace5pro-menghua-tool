#!/system/bin/sh
# 梦华萤律 — 开机服务薄包装
# 实际逻辑：bin/menghua_core service（Rust 主控 / KMI 门禁 / 看门狗 / 子系统）
case "$0" in
    */*) _sdir=${0%/*} ;;
    *)   _sdir=. ;;
esac
MODDIR=$(cd "$_sdir" 2>/dev/null && pwd)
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
exec "$CORE" service
