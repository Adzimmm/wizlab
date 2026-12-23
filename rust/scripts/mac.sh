#!/bin/bash
# Run on a Mac with the Xcode command line tools installed.
set -eu
cd "$(dirname "$0")/.."
test "$(uname -s)" = Darwin || { echo 'Run this build on macOS.' >&2; exit 1; }
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --release --locked
app="$CARGO_TARGET_DIR/release/WizLab.app"
if [ -e "$app" ]; then
  echo "Move the previous build first: $app" >&2
  exit 1
fi
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$CARGO_TARGET_DIR/release/wizlab" "$app/Contents/MacOS/WizLab"
cp assets/Manrope-OFL.txt assets/WizLab.icns "$app/Contents/Resources/"
version=$(awk -F'"' '/^version = / {print $2; exit}' Cargo.toml)
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>WizLab</string>
<key>CFBundleIdentifier</key><string>com.adzim.wizlab.rust</string>
<key>CFBundleName</key><string>WizLab</string>
<key>CFBundleIconFile</key><string>WizLab.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>2</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --sign - "$app"
codesign --verify "$app"
echo "$app"
