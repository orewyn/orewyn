#!/bin/sh
# orewyn/satchel is a SHA-256 git repository, which released Cargo cannot fetch.
# This builds Cargo from rust-lang/cargo#16939 (stacked on #17963), puts it in a
# copy of the pinned toolchain and makes this checkout use that copy.
# Run it once, and again after it or rust-toolchain.toml changes.
# ponytail: a source build. Upgrade path: delete this script and run
# `rustup override unset` once a released Cargo fetches SHA-256 repositories.
set -eu

rev=e9fa2d733cb2961be21954c83a78a4bc10391ae6
root=$(cd "$(dirname "$0")/.." && pwd)
channel=$(sed -n 's/^channel = "\(.*\)"/\1/p' "$root/rust-toolchain.toml")
short=$(printf %.8s "$rev")
name=orewyn-$channel-$short
home=${RUSTUP_HOME:-$HOME/.rustup}/orewyn
toolchain=$home/$name

if [ ! -x "$toolchain/bin/cargo" ]; then
    rustup toolchain install "$channel" --profile minimal \
        --component rustfmt --component clippy --target wasm32-wasip2
    # Cargo's main branch needs a newer compiler than the pinned one.
    rustup toolchain install nightly --profile minimal
    source=$home/cargo-source
    [ -d "$source/.git" ] || git init -q "$source"
    git -C "$source" fetch -q --depth 1 https://github.com/rust-lang/cargo "$rev"
    git -C "$source" checkout -q --detach "$rev"
    (cd "$source" && CARGO_TARGET_DIR="$home/cargo-target" rustup run nightly cargo build --release)
    sysroot=$(rustup run "$channel" rustc --print sysroot)
    rm -rf "$toolchain.new"
    cp -R "$sysroot" "$toolchain.new"
    cp "$home/cargo-target/release/cargo" "$toolchain.new/bin/cargo"
    mv "$toolchain.new" "$toolchain"
fi

rustup toolchain link "$name" "$toolchain"
rustup override set "$name" --path "$root"
echo "this checkout now builds with $name"
