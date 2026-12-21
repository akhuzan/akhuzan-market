#!/bin/sh
# 生成站点的分享图：web/og.png（中文）与 web/en/og.png（英文）。要本机有 Chrome。图标见 tools/icon.py。
set -eu
here=$(cd "$(dirname "$0")" && pwd)
chrome=${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}
shot() { "$chrome" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=1 --window-size=1200,630 --screenshot="$2" "file://$here/og.html$1" >/dev/null 2>&1; }
shot "" "$here/../web/og.png"
shot "#en" "$here/../web/en/og.png"
# 图标另由 tools/icon.py 从站标原图做出
ls -l "$here/../web/og.png" "$here/../web/en/og.png"
