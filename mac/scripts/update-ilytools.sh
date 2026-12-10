#!/bin/bash
set -euo pipefail
cd /Users/adzim/Documents/Codex/2026-10-21/de
source_app='work/IlyTools.app'
target_app='/Applications/IlyTools.app'
backup_app='work/backup/IlyTools before workspace update.app'
test -f "$source_app/Contents/MacOS/IlyTools"
test -d "$target_app"
if [ -e "$backup_app" ]; then echo "Previous IlyTools backup already exists; update stopped."; exit 2; fi
mv "$target_app" "$backup_app"
if ! ditto "$source_app" "$target_app"; then
    if [ -e "$target_app" ]; then mv "$target_app" 'work/backup/IlyTools incomplete update.app'; fi
    mv "$backup_app" "$target_app"
    exit 3
fi
if ! codesign --verify --deep --strict "$target_app"; then
    mv "$target_app" 'work/backup/IlyTools failed update.app'
    mv "$backup_app" "$target_app"
    exit 4
fi
/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$target_app/Contents/Info.plist"
