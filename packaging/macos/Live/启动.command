#!/bin/sh
set -eu
cd "$(dirname "$0")"
if ! [ -r cats.png ] || ! [ -r PawSprint.js ]; then
    printf '%s\n' '未找到图集或脚本，请完整解压 PawSprint macOS 安装包。' >&2
    exit 1
fi
# Keep startup errors available to the person launching the helper. No
# pointer coordinates are logged. The temporary file is unlinked on exit.
error_file=$(/usr/bin/mktemp "${TMPDIR:-/tmp}/PawSprint.XXXXXXXX")
trap '/bin/rm -f "$error_file"' EXIT
/usr/bin/nohup /usr/bin/osascript -l JavaScript ./PawSprint.js start "$PWD" \
    </dev/null >"$error_file" 2>&1 &
worker=$!
/bin/sleep 1
if ! kill -0 "$worker" 2>/dev/null; then
    /bin/cat "$error_file" >&2
    printf '%s\n' 'PawSprint 启动失败。请查看上方提示。' >&2
    exit 1
fi
printf '%s\n' 'PawSprint 已启动，可以关闭终端窗口。点菜单栏的 🐾 可退出。'
