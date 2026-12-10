#!/bin/bash
# Offline check of the Media Downloader formats (MP4/MOV/MKV, MP3/WAV): real yt-dlp pipeline on generated local media.
set -euo pipefail
root='/Users/adzim/Documents/Codex/2026-10-21/de'
work="$(mktemp -d '/private/tmp/WizLab-downloader-test.XXXXXX')"
trap 'rm -rf "$work"' EXIT
PATH="/opt/homebrew/bin:$PATH" "$HOME/.adzim_downloader/venv/bin/python" -u "$root/work/DownloaderFormatsReview.py" \
    '/Users/adzim/Documents/Codex/2026-10-09/https-pinetools-com-split-image-https/work/utility-source/downloader.py' "$work" | grep -v '"kind": "processing"'
