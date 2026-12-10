#!/bin/bash
set -euo pipefail
cd /Users/adzim/Documents/Codex/2026-10-21/de
source_app='work/IlyTools.app'
target_app='/Applications/IlyTools.app'
old_app='/Applications/Adzim Utility Tools.app'
backup_dir='work/backup'
mkdir -p "$backup_dir"
test -f "$source_app/Contents/MacOS/IlyTools"
if [ -e "$target_app" ]; then
    echo "IlyTools already exists in Applications; installation stopped to preserve it."
    exit 2
fi
if [ -e "$old_app" ]; then
    old_backup="$backup_dir/Adzim Utility Tools 1.3.0.app"
    if [ -e "$old_backup" ]; then
        echo "Old app backup already exists; installation stopped to preserve both copies."
        exit 3
    fi
    mv "$old_app" "$old_backup"
fi
if ! ditto "$source_app" "$target_app"; then
    if [ -e "$target_app" ]; then mv "$target_app" "$backup_dir/IlyTools incomplete install.app"; fi
    if [ -e "$backup_dir/Adzim Utility Tools 1.3.0.app" ]; then mv "$backup_dir/Adzim Utility Tools 1.3.0.app" "$old_app"; fi
    exit 4
fi
if ! codesign --verify --deep --strict "$target_app"; then
    mv "$target_app" "$backup_dir/IlyTools failed verification.app"
    if [ -e "$backup_dir/Adzim Utility Tools 1.3.0.app" ]; then mv "$backup_dir/Adzim Utility Tools 1.3.0.app" "$old_app"; fi
    exit 5
fi
/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$target_app/Contents/Info.plist"
