# ADR-2599. The code generated from the platform's WIT is built, not committed

## Context

[ADR-0026](ADR-0026-contract-generator-output.md) commits the contract code and the guest bindings of each world. Two branches that add to `wit/` change neighbouring lines of those trees, so their pull requests conflict although their WIT does not. Both are a function of `wit/` and the generator alone.

## Decision

Nothing that is generated from `wit/` is committed. This replaces the two committed trees of [ADR-0026](ADR-0026-contract-generator-output.md) and the command that writes and checks them; its rules for contracts and the content of each trait, guard, adapter and proxy hold.

- The contract code is written by the build script of `orewyn-contracts` into `OUT_DIR`. The generator is the crate `orewyn-witgen`, which `orewyn` re-exports as `tools::witgen`.
- The guest bindings of each world are expanded by `wit_bindgen::generate!` in `orewyn-shared`, which runs the same generator with the same options. One build compiles one world.
- `cargo xtask check` refuses a world of `wit/` that has no feature and module in `orewyn-shared`. A `wit/` that breaks a contract rule fails the build.

The bindings of a plugin's own WIT are made by `cargo orewyn build` as before ([ADR-0071](ADR-0071-plugin-defined-contracts-and-where-bindings-go.md)).

## Consequences

- A plugin that takes the SDK from git builds its bindings itself, from the `wit/` of that checkout. Its cold build takes a little longer.
- The generated text is in no diff and no search of the source. `cargo expand` shows the bindings, and the contract code is in the build folder.
- A new world needs a feature and a module in `orewyn-shared`, written by hand.
