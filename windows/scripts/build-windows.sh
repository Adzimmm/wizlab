#!/bin/bash
# Builds "WizLab Windows Setup <version>.exe" on this Mac, checks the package, and copies it to de/outputs.
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
cd "$here/app"
node build/make-icon.cjs
# npm removes the Windows build of sharp (it is for another platform), so it is unpacked again here.
tmp="$(mktemp -d)"
(cd "$tmp" && npm pack @img/sharp-win32-x64@0.35.5 --cache "$here/.npm-cache" >/dev/null)
rm -rf node_modules/@img/sharp-win32-x64 && mkdir -p node_modules/@img/sharp-win32-x64
tar -xzf "$tmp"/img-sharp-win32-x64-*.tgz -C node_modules/@img/sharp-win32-x64 --strip-components=1
# The same for koffi (Edit Text calls PDFium through it): its Windows build is a separate package.
(cd "$tmp" && npm pack @koromix/koffi-win32-x64@3.3.8 --cache "$here/.npm-cache" >/dev/null)
rm -rf node_modules/@koromix/koffi-win32-x64 && mkdir -p node_modules/@koromix/koffi-win32-x64
tar -xzf "$tmp"/koromix-koffi-win32-x64-*.tgz -C node_modules/@koromix/koffi-win32-x64 --strip-components=1 && rm -rf "$tmp"
npx electron-vite build
npx electron-builder --win nsis --x64 --config electron-builder.yml
node "$here/scripts/verify-package.mjs"
version=$(node -p "require('./package.json').version")
cp "$here/dist/WizLab Windows Setup $version.exe" "$here/../outputs/"
shasum -a 256 "$here/../outputs/WizLab Windows Setup $version.exe"
