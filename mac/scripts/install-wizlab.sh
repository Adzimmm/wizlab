#!/bin/bash
set -euo pipefail
cd '/Users/adzim/Documents/Codex/2026-10-21/de'
source_app="$PWD/work/WizLab.app"
target='/Applications/WizLab.app'
codesign --verify --deep --strict "$source_app"
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$source_app/Contents/Info.plist")" = '2.4.19'
stage="$(mktemp -d '/Applications/.WizLab-install.XXXXXX')"
installed=0
cleanup() {
    if [ "$installed" = 0 ] && [ -d "$stage/previous.app" ]; then
        rm -rf "$target"
        mv "$stage/previous.app" "$target"
    fi
    rm -rf "$stage"
}
trap cleanup EXIT
ditto "$source_app" "$stage/WizLab.app"
codesign --verify --deep --strict "$stage/WizLab.app"
pids="$(pgrep -f '^/Applications/WizLab[.]app/Contents/MacOS/(WizLab|IlyTools)$' || true)"
for pid in $pids; do
    kill -TERM "$pid"
    for attempt in {1..10}; do
        if ! kill -0 "$pid" 2>/dev/null; then break; fi
        sleep 1
    done
    if kill -0 "$pid" 2>/dev/null; then
        echo 'WizLab is still running; installation stopped safely.' >&2
        exit 1
    fi
done
if [ -d "$target" ]; then mv "$target" "$stage/previous.app"; fi
mv "$stage/WizLab.app" "$target"
codesign --verify --deep --strict "$target"
cmp "$source_app/Contents/MacOS/WizLab" "$target/Contents/MacOS/WizLab"
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$target/Contents/Info.plist")" = '2.4.19'
installed=1
echo 'Installed WizLab 2.4.19 in /Applications. Previous installed bundle removed.'
