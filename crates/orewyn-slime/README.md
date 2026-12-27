<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-slime

Purpose: the Slime world format of the Paper minigame tools (`slime:storage`, [ADR-0144](../../docs/adr/ADR-0144-the-slime-format.md)), one file for a whole world. It builds on [`orewyn-storage`](../orewyn-storage/README.md), and it turns chunks into Anvil chunk NBT with the codec of [`orewyn-anvil`](../orewyn-anvil/README.md).

Public API:

- `Slime`: a [`WorldFile`](../orewyn-storage/src/whole.rs). Versions 9 to 13 are read and version 13 is written; older data is brought up with the upgrader that the caller hands over.

`orewyn::storage` re-exports it, so its path stays.

Tests: unit tests of the reader and writer, with a file of each of versions 9 to 11 that the older tools wrote ([`tests/fixtures/`](tests/fixtures/README.md)). `crates/orewyn/tests/it/convert.rs` checks what a client sees. The fuzz target is `slime_world`. Sizes and times of 1024 chunks: `cargo test --release -p orewyn-slime measure -- --ignored --nocapture`.

Must not depend on: `orewyn`, or any crate of the workspace but `orewyn-anvil`, `orewyn-model`, `orewyn-shared` and `orewyn-storage`.
