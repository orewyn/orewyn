<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-schematic

Purpose: a box of a stored world as a Sponge schematic (`.schem`). It reads the blocks, block entities and entities out of the chunks, and writes each entity as [`orewyn-anvil`](../orewyn-anvil/README.md) does. The file format itself, which plugins also read and write, is [`orewyn_shared::schematic`](../orewyn-shared/src/schematic.rs).

Public API:

- `schematic`: the gzip-compressed schematic of a box of a world of a `WorldStorage`.
- `SchemError`: why a schematic was not made.

`orewyn::storage` re-exports both, so their paths stay.

Tests: `crates/orewyn/tests/it/schematic_entities.rs` exports from a running instance and places what it wrote.

Must not depend on: `orewyn`, or any crate of the workspace but `orewyn-anvil`, `orewyn-model` and `orewyn-shared`.
