# 0089. Plugin-defined contracts: the WIT lives in the plugin, the bindings in `target/`

Status: accepted

## Context

A plugin can define a contract in its own namespace and provide it, as in the design's `acme:economy/api` example. Its consumers must not depend on the provider's Rust crate.

## Decision

- The WIT of a plugin lives in its own `wit/` folder. The package of the file is the plugin's namespace.
- `cargo loam build` reads the platform's WIT (the `wit/` of the Loam checkout that `loam-sdk` comes from), adds the plugin's, builds one world for the plugin from its manifest (the entry point, the host contracts it needs, the contracts it requires and provides), and runs `loam-witgen` on it. The Rust text goes to `target/loam/bindings/<crate>.rs`, never into the source tree. It sets `LOAM_BINDINGS` to that folder for the cargo build.
- Plugin code uses the bindings with `loam::contract!("acme:economy/api@2.1")`, which includes the file and checks that the contract is in it and in the manifest.
- A consumer gets the WIT of a contract through a `[contracts]` path or git entry in its `loam.toml`, never through the provider's crate. `cargo loam build` adds that package to the WIT it reads.
- Plugins that need only platform contracts use the prebuilt worlds of `loam-guest`, selected by a feature of `loam-sdk`. Both paths give the macros one module path for the world, so the generated glue is the same.

## Consequences

A plugin that defines nothing builds with plain `cargo build` and `cargo test` for its unit tests. A plugin that defines or consumes a contract needs `cargo loam build`.
