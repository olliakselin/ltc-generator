#!/bin/sh
# Builds the Rust core (the library at the repository root) as a static library for each
# architecture Xcode builds, and leaves it where the app target links it: $TARGET_TEMP_DIR/Rust/libltc_generator.a.
# Run by the app target's "Build Rust core" phase.
set -eu

export PATH="$HOME/.cargo/bin:$PATH"
command -v cargo >/dev/null || { echo "error: cargo is not installed. Install Rust from https://rustup.rs."; exit 1; }

repo="$(cd "$(dirname "$0")/../.." && pwd)"
out="$TARGET_TEMP_DIR/Rust"
mkdir -p "$out"

set --
for arch in $ARCHS; do
    case "$arch" in
        arm64) target=aarch64-apple-darwin ;;
        x86_64) target=x86_64-apple-darwin ;;
        *) echo "error: no Rust target for architecture $arch"; exit 1 ;;
    esac
    # Always optimized: the encoder is slow without it, and the core builds in seconds.
    cargo rustc --manifest-path "$repo/Cargo.toml" --lib --release --crate-type staticlib --target "$target"
    set -- "$@" "${CARGO_TARGET_DIR:-$repo/target}/$target/release/libltc_generator.a"
done

lipo -create "$@" -output "$out/libltc_generator.a"
