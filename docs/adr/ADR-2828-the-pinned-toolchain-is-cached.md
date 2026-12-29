# ADR-2828. The pinned toolchain is cached

## Context

Every job that builds or tests downloads the compiler that `rust-toolchain.toml` pins, because the image of the runner has another one. An action that installs toolchains downloads it the same way.

## Decision

`prepare` caches the directory of the pinned toolchain with `actions/cache`, under a key that holds the hash of `rust-toolchain.toml`. `rustup` still runs, and installs what the cache does not hold.

## Consequences

The cache takes part of the 10 GB that GitHub gives a repository. A change of `rust-toolchain.toml` downloads the toolchain once more.
