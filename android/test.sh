#!/usr/bin/env bash
# Run the motion tests with just the JDK.
set -euo pipefail
android="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
: "${PAWSPRINT_ANDROID_BUILD:?Set PAWSPRINT_ANDROID_BUILD to a scratch directory}"
mkdir -p "$PAWSPRINT_ANDROID_BUILD"
work="$(mktemp -d "$PAWSPRINT_ANDROID_BUILD/test.XXXXXXXX")"
trap 'rm -rf -- "$work"' EXIT
export TMPDIR="$work"
javac_cmd=(javac)
if ! command -v javac >/dev/null; then
    javac_cmd=(java -m jdk.compiler/com.sun.tools.javac.Main)
fi
"${javac_cmd[@]}" -encoding UTF-8 -source 8 -target 8 -Xlint:-options -d "$work" \
    "$android/src/io/github/yuntaoyulong/pawsprint/PetMotion.java" \
    "$android/tests/PetMotionTest.java"
java -ea -cp "$work" io.github.yuntaoyulong.pawsprint.PetMotionTest
