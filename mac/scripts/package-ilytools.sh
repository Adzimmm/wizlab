#!/bin/bash
set -euo pipefail
cd /Users/adzim/Documents/Codex/2026-10-21/de
bundle='work/WizLab.app'
src='/Users/adzim/Documents/Codex/2026-10-09/https-pinetools-com-split-image-https/work/utility-source'
if [ ! -d "$bundle" ]; then
    ditto '/Applications/WizLab.app' "$bundle"
fi
rm -f "$bundle/Contents/MacOS/IlyTools"
cp work/WizLab "$bundle/Contents/MacOS/WizLab"
cp "$src/downloader.py" "$bundle/Contents/Resources/downloader.py"
cp work/WiseLab-O.png "$bundle/Contents/Resources/StudioIcon.png"
mkdir -p work/IlyTools.iconset
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" work/WiseLab-O.png --out "work/IlyTools.iconset/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" work/WiseLab-O.png --out "work/IlyTools.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns work/IlyTools.iconset -o "$bundle/Contents/Resources/AppIcon.icns"
/usr/libexec/PlistBuddy -c 'Set :CFBundleDisplayName WizLab' "$bundle/Contents/Info.plist"
/usr/libexec/PlistBuddy -c 'Set :CFBundleName WizLab' "$bundle/Contents/Info.plist"
/usr/libexec/PlistBuddy -c 'Set :CFBundleExecutable WizLab' "$bundle/Contents/Info.plist"
/usr/libexec/PlistBuddy -c 'Set :CFBundleShortVersionString 2.4.19' "$bundle/Contents/Info.plist"
/usr/libexec/PlistBuddy -c 'Set :CFBundleVersion 40' "$bundle/Contents/Info.plist"
mkdir -p "$bundle/Contents/Frameworks" "$bundle/Contents/Resources/PDFium-Licenses"
cp work/pdfium-runtime/pypdfium2_raw/libpdfium.dylib "$bundle/Contents/Frameworks/libpdfium.dylib"
ditto work/pdfium-runtime/pypdfium2-5.15.2.dist-info/licenses "$bundle/Contents/Resources/PDFium-Licenses"
codesign --force --sign - "$bundle/Contents/Frameworks/libpdfium.dylib"
codesign --force --sign - "$bundle"
codesign --verify --deep --strict "$bundle"
ditto -c -k --sequesterRsrc --keepParent "$bundle" 'outputs/WizLab Mac 2.4.19.zip'
