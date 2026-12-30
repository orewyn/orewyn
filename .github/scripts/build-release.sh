#!/bin/bash
# Builds the programs of a release for one platform and packs them into release/:
#
#   build-release.sh <version> <target> <program>...
#
# Linux and macOS are built on Linux with Zig as the linker (release-tools.txt), so
# macOS needs no runner of its own, and Windows on Windows.
set -euo pipefail

version=$1 target=$2
shift 2

# The programs say the version of the release. main keeps the one it has.
sed -i "0,/^version = \".*\"/s//version = \"$version\"/" Cargo.toml
cargo update --quiet --workspace

rustup toolchain install
rustup target add "$target"
bins=()
for program in "$@"; do bins+=(--bin "$program"); done
bins+=(--package orewyn --features cargo-orewyn)
case "$target" in
*-windows-*)
    cargo build --release --locked --target "$target" "${bins[@]}"
    ;;
*)
    python3 -m venv "$RUNNER_TEMP/zig"
    "$RUNNER_TEMP/zig/bin/pip" install --quiet --require-hashes --only-binary :all: \
        --requirement "$(dirname "$0")/release-tools.txt"
    export PATH="$RUNNER_TEMP/zig/bin:$PATH"
    # The oldest glibc that the programs run on.
    cargo zigbuild --release --locked --target "${target/%-linux-gnu/-linux-gnu.2.28}" "${bins[@]}"
    ;;
esac

name=$(basename "$GITHUB_REPOSITORY")-v$version-$target
mkdir -p release "$name"
if [ -f LICENSE ]; then cp LICENSE "$name"; fi
for program in "$@"; do
    case "$target" in
    *-windows-*) cp "target/$target/release/$program.exe" "$name" ;;
    *) cp "target/$target/release/$program" "$name" ;;
    esac
done
case "$target" in
*-windows-*) 7z a -bso0 "release/$name.zip" "$name" ;;
*) tar --create --gzip --file "release/$name.tar.gz" "$name" ;;
esac
