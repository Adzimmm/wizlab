#!/usr/bin/env bash
# Fetches ffmpeg and yt-dlp for Windows into vendor/win-x64 and checks them against the sums their makers publish.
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
if [[ ! -f $V/ffmpeg.exe ]]; then
  unzip -oqj $V/ffmpeg.zip "$NAME/bin/*.dll" "$NAME/bin/ffmpeg.exe" "$NAME/bin/ffprobe.exe" -d $V
  unzip -opq $V/ffmpeg.zip "$NAME/LICENSE.txt" > $V/ffmpeg-licence.txt
fi
