#!/usr/bin/env bash
# Fetches ffmpeg, yt-dlp and gallery-dl for Windows into vendor/win-x64 and checks them, the first two against the sums their makers publish.
set -euo pipefail
cd "$(dirname "$0")/../.."
V=vendor/win-x64; mkdir -p $V
FF=https://github.com/BtbN/FFmpeg-Builds/releases/download/latest
YT=https://github.com/yt-dlp/yt-dlp/releases/latest/download
NAME=ffmpeg-n8.1-latest-win64-gpl-shared-8.1
sum() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }
fetch() { # address, list of sums, name, goal
  [[ -f $4 ]] && return
  curl -fsSL --retry 3 -o "$4.part" "$1/$3"
  want=$(curl -fsSL --retry 3 "$1/$2" | awk -v n="$3" '$2 == n || $2 == "*" n { print $1 }')
  [[ -n $want && $(sum "$4.part") == "$want" ]] || { echo "$3 is not the published file"; rm -f "$4.part"; exit 1; }
  mv "$4.part" "$4"
}
fetch $YT SHA2-256SUMS yt-dlp.exe $V/yt-dlp.exe & A=$!
fetch $FF checksums.sha256 $NAME.zip $V/ffmpeg.zip & B=$!
wait $A; wait $B
# the last one that its maker put on GitHub as a program; there are no sums beside it
GD=1.31.10 GD_SUM=aaeae0e65f056efe3ff8a6ea8ffe4d39ccfef712f14ac7ab8bbf04a61ed50202
if [[ ! -f $V/gallery-dl.exe || $(sum $V/gallery-dl.exe) != "$GD_SUM" ]]; then
  curl -fsSL --retry 3 -o $V/gallery-dl.part https://github.com/mikf/gallery-dl/releases/download/v$GD/gallery-dl.exe
  [[ $(sum $V/gallery-dl.part) == "$GD_SUM" ]] || { echo "gallery-dl.exe is not the file that was expected"; rm -f $V/gallery-dl.part; exit 1; }
  mv $V/gallery-dl.part $V/gallery-dl.exe
fi
if [[ ! -f $V/ffmpeg.exe ]]; then
  unzip -oqj $V/ffmpeg.zip "$NAME/bin/*.dll" "$NAME/bin/ffmpeg.exe" "$NAME/bin/ffprobe.exe" -d $V
  unzip -opq $V/ffmpeg.zip "$NAME/LICENSE.txt" > $V/ffmpeg-licence.txt
fi
