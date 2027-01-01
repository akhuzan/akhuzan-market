#!/bin/sh
# 取分享图用的字体（思源黑体三个字重、Noto Sans Arabic 两个字重，SIL OFL 1.1），核对后放进一个目录；
# 服务器配置里的 fonts_dir 指向它。用法：sh tools/fonts.sh <目录>
set -eu
dir=${1:?用法：sh tools/fonts.sh <目录>}; mkdir -p "$dir"; cd "$dir"
sc=https://raw.githubusercontent.com/notofonts/noto-cjk/main/Sans; ar=https://raw.githubusercontent.com/notofonts/notofonts.github.io/main/fonts/NotoSansArabic/hinted/ttf
sum() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }
get() { # 网址 摘要
  f=${1##*/}; [ -f "$f" ] && [ "$(sum "$f")" = "$2" ] && return
  curl -sSfL -o "$f.part" "$1"; [ "$(sum "$f.part")" = "$2" ] || { echo "$f：摘要不符" >&2; rm -f "$f.part"; exit 1; }
  mv "$f.part" "$f"; echo "$f"
}
get $sc/SubsetOTF/SC/NotoSansSC-Regular.otf faa6c9df652116dde789d351359f3d7e5d2285a2b2a1f04a2d7244df706d5ea9
get $sc/SubsetOTF/SC/NotoSansSC-Medium.otf 7633f5a016d4dd95e685a69633d818aabc4644c4b08e26bd35b1b30c45ed5dda
get $sc/SubsetOTF/SC/NotoSansSC-Bold.otf c6cb5a93abaa9edc8ee7463b7ebb7f42d618d40e6ed2f7a5371c97b0b64767c0
get $ar/NotoSansArabic-Regular.ttf bdff3e5659d67e67def05b33f749683b9376ae819d65d3dd62ac4640b3aaef48
get $ar/NotoSansArabic-Bold.ttf 4e5462d2e8be880317b9f49b5b2da109ddb6a3563d91cc604b67f3535832a555
chmod 644 ./*.otf ./*.ttf
