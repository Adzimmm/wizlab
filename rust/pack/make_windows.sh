#!/usr/bin/env bash
# Builds WizLab Rust for Windows (x64) on a Mac or on Linux: dist/WizLab-Rust-Setup-<version>.exe
# Needs zig, makensis (brew install zig makensis) and: rustup target add x86_64-pc-windows-gnullvm
#   pack/make_windows.sh [--program-only]
set -euo pipefail
cd "$(dirname "$0")/.."
T=x86_64-pc-windows-gnullvm
VERSION=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
if [[ -z ${WIZLAB_ZIG:-} ]]; then
  if command -v zig >/dev/null; then WIZLAB_ZIG=zig; else WIZLAB_ZIG="python3 -m ziglang"; fi
fi
export WIZLAB_ZIG
W=$PWD/target/windows; rm -rf "$W"; mkdir -p "$W/app/bin" dist
sed "s/@VERSION@/$VERSION/g; s/@COMMAS@/${VERSION//./,},0/g; s#@ICON@#$PWD/pack/icon/WizLab.ico#; s#@MANIFEST@#$PWD/pack/windows/app.manifest#" pack/windows/app.rc.in > "$W/app.rc"
$WIZLAB_ZIG rc /fo "$W/app.res" "$W/app.rc"
$WIZLAB_ZIG cc -target x86_64-windows-gnu -O1 -fno-builtin -c pack/windows/zig-math.c -o "$W/math.o"
# a library that Zig does not bring
printf 'LIBRARY api-ms-win-core-synch-l1-2-0.dll\nEXPORTS\nWaitOnAddress\nWakeByAddressAll\nWakeByAddressSingle\n' > "$W/synch.def"
$WIZLAB_ZIG dlltool -m i386:x86-64 -d "$W/synch.def" -l "$W/libsynchronization.a"
export WIZLAB_RES=$W/app.res WIZLAB_MATH=$W/math.o
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=$PWD/pack/windows/zig-link.sh
export CC_x86_64_pc_windows_gnullvm=$PWD/pack/windows/zig-cc.sh AR_x86_64_pc_windows_gnullvm=$PWD/pack/windows/zig-ar.sh
# no folder names of the computer it was built on inside the program
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=crates --remap-path-prefix=$HOME=/build"
cargo build --release --locked --target $T -p wizlab
[[ ${1:-} == --program-only ]] && exit 0
pack/windows/helpers.sh
cp target/$T/release/wizlab.exe "$W/app/WizLab.exe"
cp vendor/win-x64/{*.dll,ffmpeg.exe,ffprobe.exe,yt-dlp.exe} "$W/app/bin/"
python3 pack/licences.py windows > "$W/app/Licences.txt"
LC_ALL=${LC_ALL:-en_US.UTF-8} makensis -V2 -DVERSION="$VERSION" -DFROM="$W/app" pack/windows/installer.nsi
ls -la "dist/WizLab-Rust-Setup-$VERSION.exe"
