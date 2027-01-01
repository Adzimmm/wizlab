#!/usr/bin/env bash
# Builds WizLab for Android (Android 8 and newer, 64-bit ARM), on a Mac or Linux:
#   dist/WizLab-<version>-android.apk
# Needs a JDK (17 or newer), python3 with Pillow, and in $ANDROID_HOME: build-tools, platforms/android-35 or newer, and an NDK (r28 or newer).
# The key that signs it is kept in ~/.wizlab and made the first time. Keep it: a phone takes an update only when the same key signed it.
#   pack/make_android.sh [--skip-build] [abi...]     abi: arm64-v8a (usual), x86_64 (for the emulator)
set -euo pipefail
cd "$(dirname "$0")/.."
SKIP=; if [[ ${1:-} == --skip-build ]]; then SKIP=1; shift; fi
ABIS=("$@"); [[ $# -gt 0 ]] || ABIS=(arm64-v8a)
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}
newest() { ls -d "$@" 2>/dev/null | sort -V | tail -1; }
NDK=${ANDROID_NDK_HOME:-$(newest "$SDK"/ndk/*)}
TOOLS=$(newest "$SDK"/build-tools/*); JAR=$(newest "$SDK"/platforms/android-*/android.jar)
[[ -d $NDK && -d $TOOLS && -f $JAR ]] || { echo "The Android SDK is not complete in $SDK: build-tools, a platform and an NDK are needed (Android Studio › SDK Manager)."; exit 1; }
BIN=$(newest "$NDK"/toolchains/llvm/prebuilt/*/bin)
VERSION=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
IFS=. read -r A B C <<< "$VERSION"; CODE=$((A * 10000 + B * 100 + C))
triple() { case $1 in arm64-v8a) echo aarch64-linux-android;; x86_64) echo x86_64-linux-android;; *) echo "unknown: $1" >&2; exit 1;; esac; }

if [[ -z $SKIP ]]; then
  export PATH="$BIN:$PATH" RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=crates --remap-path-prefix=$HOME=/build"
  WHICH=()
  for abi in "${ABIS[@]}"; do
    t=$(triple "$abi"); u=${t//-/_}; U=$(tr a-z A-Z <<< "$u")
    export "CC_$u=$BIN/${t}26-clang" "CXX_$u=$BIN/${t}26-clang++" "AR_$u=$BIN/llvm-ar" "CARGO_TARGET_${U}_LINKER=$BIN/${t}26-clang"
    rustup target add "$t"; WHICH+=(--target "$t")
  done
  cargo build --release --locked -p wizlab-android "${WHICH[@]}"
fi

W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
mkdir -p "$W"/{java,dex,apk} dist
cp -R pack/android/res "$W/res"; python3 pack/android/icons.py "$W/res"
sed "s/@VERSION@/$VERSION/; s/@CODE@/$CODE/" pack/android/AndroidManifest.xml.in > "$W/AndroidManifest.xml"
"$TOOLS/aapt2" compile --dir "$W/res" -o "$W/res.zip"
"$TOOLS/aapt2" link -I "$JAR" --manifest "$W/AndroidManifest.xml" -o "$W/base.apk" "$W/res.zip"
javac -nowarn -Xlint:-options --release 11 -classpath "$JAR" -d "$W/java" $(find pack/android/java -name '*.java')
"$TOOLS/d8" --release --min-api 26 --lib "$JAR" --output "$W/dex" $(find "$W/java" -name '*.class')
python3 pack/android/helpers.py target/android-helpers "$W/helpers" "${ABIS[@]}"

# one file for each kind of processor, or people would download the helpers of all of them
KEYS=${WIZLAB_KEYS:-$HOME/.wizlab}
if [[ ! -f $KEYS/android.keystore ]]; then
  (umask 077; mkdir -p "$KEYS"; python3 -c 'import secrets; print(secrets.token_hex(24))' > "$KEYS/android.pass"
   keytool -genkeypair -keystore "$KEYS/android.keystore" -storetype PKCS12 -storepass:file "$KEYS/android.pass" -alias wizlab -keyalg RSA -keysize 4096 -validity 12000 -dname "CN=WizLab")
  echo "A new signing key was made in $KEYS. Keep a copy of it somewhere safe, and never put it into the repository."
fi
for abi in "${ABIS[@]}"; do
  R="$W/apk/$abi"; mkdir -p "$R/lib/$abi" "$R/assets"
  cp "target/$(triple "$abi")/release/libwizlab.so" "$W/helpers/$abi"/lib/*.so "$R/lib/$abi/"
  cp "$W/helpers/$abi"/assets/* "$R/assets/"; cp "$W/dex/classes.dex" "$R/"
  python3 pack/licences.py android > "$R/assets/Licences.txt"
  cp "$W/base.apk" "$W/$abi.apk"
  (cd "$R" && zip -q -r -n .zip "$W/$abi.apk" .)
  OUT=dist/WizLab-$VERSION-android$([[ $abi == arm64-v8a ]] || echo "-$abi").apk
  "$TOOLS/zipalign" -f -P 16 4 "$W/$abi.apk" "$W/$abi.aligned.apk"
  "$TOOLS/apksigner" sign --ks "$KEYS/android.keystore" --ks-pass "file:$KEYS/android.pass" --out "$OUT" "$W/$abi.aligned.apk"
  rm -f "$OUT.idsig"; "$TOOLS/apksigner" verify "$OUT"
  ls -la "$OUT"
done
