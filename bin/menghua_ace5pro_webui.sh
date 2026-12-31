#!/system/bin/sh
# 梦华萤律（兼容旧名）— WebUI 后端薄包装
# 实际逻辑：bin/menghua_core webui "$@"（与 V2.4.2 APK 壳 / WebUI 的 KEY=VALUE 契约一致）
case "$0" in
    */*) BINDIR=${0%/*} ;;
    *)   BINDIR=. ;;
esac
if [ ! -x "$BINDIR/menghua_core" ]; then
    echo "menghua_tempo: missing $BINDIR/menghua_core" >&2
    exit 1
fi
exec "$BINDIR/menghua_core" webui "$@"
