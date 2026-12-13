#!/usr/bin/env bash
# Cross-build the Windows release on Linux and pack it as a portable zip.
#
# Needs: clang + lld (lld-link), and once:
#   rustup target add x86_64-pc-windows-msvc
#   cargo install cargo-xwin --locked
# cargo-xwin downloads the Microsoft CRT and Windows SDK libraries into ~/.cache/cargo-xwin
# on first use (this accepts Microsoft's licence for them).
#
# The CRT is linked statically, so the .exe files need no Visual C++ redistributable.
# Output: target/packages/beta-examination-<version>-windows-x64.zip
set -euo pipefail

cd "$(dirname "$0")/.."
target=x86_64-pc-windows-msvc
version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
name="beta-examination-${version}-windows-x64"

RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+crt-static" \
    cargo xwin build --release --target "$target" -p beta-app -p beta-cli

stage="target/packages/$name"
rm -rf "$stage" "$stage.zip"
mkdir -p "$stage"
cp "target/$target/release/beta-examination.exe" "target/$target/release/beta-cli.exe" "$stage/"
cp README.md NOTICE.md LICENSE-MIT LICENSE-APACHE "$stage/"
(cd target/packages && zip -qr "$name.zip" "$name")
rm -rf "$stage"
echo "target/packages/$name.zip"
