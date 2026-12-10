#!/bin/bash
# Copies the latest WizLab sources into this repository (the working folders live elsewhere on this Mac).
set -e
R="$(cd "$(dirname "$0")" && pwd)"
MAC="/Users/adzim/Documents/Codex/2026-10-09/https-pinetools-com-split-image-https/work/utility-source"
WORK="/Users/adzim/Documents/Codex/2026-10-21/de/work"
WIN="/Users/adzim/Documents/Codex/2026-10-21/de/windows"
mkdir -p "$R/mac/source" "$R/mac/scripts" "$R/mac/tests" "$R/windows"
rsync -a --delete --include='*.swift' --include='*.c' --include='*.py' --include='BUILD.txt' --exclude='*' "$MAC/" "$R/mac/source/"
rsync -a --delete --include='*.sh' --include='WiseLab-O.png' --include='WizLab-planning.md' --exclude='*' "$WORK/" "$R/mac/scripts/"
rsync -a --delete --exclude='PDFWorkspace-before-2.4.swift' --include='*.swift' --include='*.py' --exclude='*' "$WORK/" "$R/mac/tests/"
rsync -a --delete --exclude='node_modules' --exclude='out' --exclude='dist' --exclude='.DS_Store' "$WIN/app" "$WIN/native" "$WIN/scripts" "$WIN/PROGRESS.md" "$R/windows/"
echo "Synced into $R"
