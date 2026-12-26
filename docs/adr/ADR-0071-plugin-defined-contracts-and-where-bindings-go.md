# ADR-0071. Keep a plugin's WIT in the plugin and its bindings in target/

## Context

A plugin can define a contract in its own namespace, and its consumers must not depend on the provider's Rust crate.

## Decision

- A plugin's WIT is in its own `wit/` folder, in a package of the plugin's namespace.
- `cargo orewyn build` adds it to the platform's WIT, builds one world for the plugin from its manifest and generates the bindings into `target/orewyn/bindings/<crate>.rs`, never into the source tree, with `OREWYN_BINDINGS` pointing at the folder.
- Plugin code includes them with `orewyn::contract!("acme:economy/api@2.1")`, which checks that the contract is there and in the manifest.
- A consumer gets a contract's WIT through a `[contracts]` path or git entry in its `orewyn.toml`, never through the provider's crate.
- Plugins that need only platform contracts use the prebuilt worlds of the guest bindings, selected by a feature of `orewyn-sdk`.

## Consequences

A plugin that defines or consumes a plugin contract needs `cargo orewyn build`; others build with plain `cargo build`.
