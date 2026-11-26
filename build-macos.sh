#!/bin/sh
# Builds "LTC Generator.app" on this Mac: runs the Rust and Swift tests, then a Release build.
# The app ends up in projects/macos/build/Build/Products/Release. Needs Xcode and Rust (https://rustup.rs).
set -eu

fail() {
    echo "$1" >&2
    exit 1
}

[ "$(uname -s)" = Darwin ] || fail "This script builds the macOS app and must be run on macOS."
command -v cargo >/dev/null || fail "cargo is not installed. Install Rust from https://rustup.rs, then open a new terminal."
xcodebuild -version >/dev/null 2>&1 ||
    fail "Xcode is not installed or not selected. Install it from the App Store, then run: sudo xcode-select -s /Applications/Xcode.app"

cd "$(dirname "$0")"
project=projects/macos/LTCGenerator.xcodeproj
derived=projects/macos/build

cargo test
xcodebuild -quiet -project "$project" -scheme LTCGenerator -derivedDataPath "$derived" \
    -destination platform=macOS,arch=arm64 test
xcodebuild -quiet -project "$project" -scheme LTCGenerator -derivedDataPath "$derived" \
    -destination generic/platform=macOS -configuration Release build

app="$PWD/$derived/Build/Products/Release/LTC Generator.app"
[ -d "$app" ] || fail "Xcode finished but $app does not exist."
echo "Built $app"
