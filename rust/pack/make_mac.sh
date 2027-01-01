#!/usr/bin/env bash
# Builds WizLab Rust for the Mac (Apple silicon), on a Mac:
#   dist/WizLab Rust.app, dist/WizLab-Rust-<version>.dmg, and dist/WizLab-Rust-<version>-mac-arm64.zip, which the app fetches when it updates itself
# Signed ad hoc, so another Mac asks before it opens it the first time. Nothing is installed.
#   pack/make_mac.sh [--skip-build]
set -euo pipefail
cd "$(dirname "$0")/.."
T=aarch64-apple-darwin
VERSION=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
if [[ ${1:-} != --skip-build ]]; then
  # no folder names of the computer it was built on inside the program
  export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=crates --remap-path-prefix=$HOME=/build" MACOSX_DEPLOYMENT_TARGET=12.0
  cargo build --release --locked --target $T -p wizlab
fi
APP="dist/WizLab Rust.app"; rm -rf "$APP"; mkdir -p "$APP"/Contents/{MacOS,Resources}
cp target/$T/release/wizlab "$APP/Contents/MacOS/WizLab"
cp pack/icon/WizLab.icns "$APP/Contents/Resources/"
python3 pack/licences.py mac > "$APP/Contents/Resources/Licences.txt"
sed "s/@VERSION@/$VERSION/" pack/mac/Info.plist.in > "$APP/Contents/Info.plist"
plutil -lint -s "$APP/Contents/Info.plist"
printf 'APPL????' > "$APP/Contents/PkgInfo"
xattr -cr "$APP"
codesign --force --sign - "$APP"
codesign --verify --strict "$APP"

ZIP=dist/WizLab-Rust-$VERSION-mac-arm64.zip; rm -f "$ZIP"
ditto -c -k --keepParent "$APP" "$ZIP"

# the disk image: the app beside the Applications folder
D=$(mktemp -d); trap 'rm -rf "$D"' EXIT
mkdir "$D/root"; ditto "$APP" "$D/root/WizLab Rust.app"; ln -s /Applications "$D/root/Applications"
python3 pack/mac/window.py "$D/root/.DS_Store"
hdiutil create -quiet -srcfolder "$D/root" -volname "WizLab Rust" -fs HFS+ -format ULFO "$D/WizLab.dmg"
hdiutil verify -quiet "$D/WizLab.dmg"
mv -f "$D/WizLab.dmg" "dist/WizLab-Rust-$VERSION.dmg"
ls -la "$ZIP" "dist/WizLab-Rust-$VERSION.dmg"
