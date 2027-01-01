#!/system/bin/sh
# 梦华萤律（兼容旧名）— WebUI 后端薄包装
# 实际逻辑：bin/menghua_core webui "$@"（与 V2.4.2 APK 壳 / WebUI 的 KEY=VALUE 契约一致）
case "$0" in
    */*) BINDIR=${0%/*} ;;
    *)   BINDIR=. ;;
esac
CORE="$BINDIR/menghua_core"
if [ ! -f "$CORE" ]; then
    printf 'RESULT=err\nCODE=core_missing\nDETAIL=%s\n' "$CORE"
    echo "menghua_tempo: missing $CORE" >&2
    exit 1
fi
if [ ! -x "$CORE" ]; then
    chmod 0755 "$CORE" 2>/dev/null || true
fi
if [ ! -x "$CORE" ]; then
    printf 'RESULT=err\nCODE=core_not_executable\nDETAIL=%s\n' "$CORE"
    echo "menghua_tempo: not executable $CORE" >&2
    exit 1
fi
exec "$CORE" webui "$@"
