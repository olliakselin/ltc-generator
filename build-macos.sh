#!/bin/sh
# Builds "LTC Generator.app" on this Mac: runs the tests, then packages a release build.
# The tools it needs are listed in README.md ("From source", step 1).
set -eu

fail() {
    echo "$1" >&2
    exit 1
}

[ "$(uname -s)" = Darwin ] || fail "This script builds the macOS app and must be run on macOS."
command -v cargo >/dev/null || fail "cargo is not installed. See README.md, \"From source\", step 1."
command -v cargo-packager >/dev/null || fail "cargo-packager is not installed. Run: cargo install cargo-packager --locked"

cd "$(dirname "$0")"
cargo test
cargo packager --release --formats app

app="$PWD/target/release/LTC Generator.app"
[ -d "$app" ] || fail "The packager finished but $app does not exist."
echo "Built $app"
