#!/usr/bin/env bash
# Build the signed Android companion from the Rust-generated artwork.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
android="$root/android"
art="$root/dist/preview"
: "${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK directory}"
: "${PAWSPRINT_ANDROID_BUILD:?Set PAWSPRINT_ANDROID_BUILD to a scratch directory}"
: "${PAWSPRINT_KEYSTORE:?Set PAWSPRINT_KEYSTORE to your private PKCS12 file}"
: "${PAWSPRINT_KS_PASSWORD:?Set PAWSPRINT_KS_PASSWORD in the environment}"
tools="$ANDROID_HOME/build-tools/36.0.0"
platform="$ANDROID_HOME/platforms/android-36/android.jar"

for file in "$platform" "$tools/core-lambda-stubs.jar" "$PAWSPRINT_KEYSTORE" \
            "$android/AndroidManifest.xml" "$art/greeting.png" "$art"/rows/{0..43}.png; do
    if [[ ! -s "$file" ]]; then
        printf 'Missing or empty build input: %s\n' "$file" >&2
        exit 1
    fi
done
for tool in aapt2 d8 zipalign apksigner; do
    if [[ ! -x "$tools/$tool" ]]; then
        printf 'Missing Android build tool: %s\n' "$tools/$tool" >&2
        exit 1
    fi
done

mkdir -p "$PAWSPRINT_ANDROID_BUILD"
work="$(mktemp -d "$PAWSPRINT_ANDROID_BUILD/apk.XXXXXXXX")"
trap 'rm -rf -- "$work"' EXIT
export TMPDIR="$work"
mkdir -p "$work"/{assets/rows,generated,classes,dex}
cp "$art"/rows/{0..43}.png "$work/assets/rows/"
cp "$art/greeting.png" "$work/assets/"
"$tools/aapt2" compile --dir "$android/res" -o "$work/res.zip"
"$tools/aapt2" link --manifest "$android/AndroidManifest.xml" -I "$platform" \
    --min-sdk-version 26 --target-sdk-version 36 --java "$work/generated" \
    -A "$work/assets" -o "$work/unsigned.apk" "$work/res.zip"

javac_cmd=(javac)
if ! command -v javac >/dev/null; then
    javac_cmd=(java -m jdk.compiler/com.sun.tools.javac.Main)
fi
shopt -s globstar
"${javac_cmd[@]}" -encoding UTF-8 -source 8 -target 8 -Xlint:-options \
    -bootclasspath "$platform" -classpath "$tools/core-lambda-stubs.jar" \
    -d "$work/classes" "$android"/src/**/*.java "$work"/generated/**/R.java
"$tools/d8" --release --min-api 26 --lib "$platform" --output "$work/dex" \
    "$work"/classes/**/*.class
zip -q -X -j "$work/unsigned.apk" "$work"/dex/classes*.dex
"$tools/zipalign" 4 "$work/unsigned.apk" "$work/aligned.apk"
"$tools/apksigner" sign --ks "$PAWSPRINT_KEYSTORE" --ks-key-alias pawsprint \
    --ks-pass env:PAWSPRINT_KS_PASSWORD --key-pass env:PAWSPRINT_KS_PASSWORD \
    --out "$work/signed.apk" "$work/aligned.apk"
"$tools/apksigner" verify --verbose --print-certs "$work/signed.apk"
"$tools/zipalign" -c 4 "$work/signed.apk"
cp "$work/signed.apk" "$root/dist/PawSprint-Android.apk"
printf 'Built %s\n' "$root/dist/PawSprint-Android.apk"
