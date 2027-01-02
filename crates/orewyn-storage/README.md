<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-storage

Purpose: what every world format uses. The formats are in [`orewyn::storage`](../orewyn/src/storage/README.md) and build on this crate, which names none of them.

Public API:

- `write_atomic` and `read_within`, and in `file` the size limits, the opens that do not follow a link and the other writes of [`orewyn_model::files`](../orewyn-model/src/files.rs).
- `trace`, with the feature `trace`: the syncs and renames of those writes, for the tests of the writers.
- `zstd::{compress, decompress}`: bounded zstd.
- `json`: JSON as NBT and back.
- `WholeWorld`, `WorldFile` and `WorldImage`: a [`WorldStorage`](../orewyn-model/src/model/world_storage.rs) for a format that keeps a world in one file. It shares its chunks with the running world, and writes the file from a snapshot.
- `region`: `RegionContainer`, what a region file does, with its chunk `Compression` and `RegionError`.
- `upgrade`: `vanilla:upgrade`, the upgrade of old world data ([ADR-0109](../../docs/adr/ADR-0109-the-world-upgrade-contract.md)).

`orewyn::storage` re-exports what it had before the move, so its paths stay.

Must not depend on: `orewyn`, or any crate of the workspace but `orewyn-model` and `orewyn-shared`.
