<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::storage

Purpose: the world formats on disk. Anvil is the crate [`orewyn-anvil`](../../../orewyn-anvil/README.md), re-exported as `anvil`; Linear is the module `linear`, re-exported in `anvil`; Polar, Slime and the converter are at the root ([ADR-0142](../../../../docs/adr/ADR-0142-the-storage-crate-and-the-converter.md)). What the formats share, with the upgrade of old world data, is the crate [`orewyn-storage`](../../../orewyn-storage/README.md), re-exported here.

Public API: `Polar` (`polar:storage`, [ADR-0143](../../../../docs/adr/ADR-0143-the-polar-storage.md)), `Slime` (`slime:storage`, [ADR-0144](../../../../docs/adr/ADR-0144-the-slime-format.md); one reader module for each version over a shared chunk step), `WholeWorld`, `WorldFile` and `WorldImage` (a [`WorldStorage`](../../../orewyn-model/src/model/world_storage.rs) for a format that keeps a world in one file), `write_atomic`, `zstd::{compress, decompress}` and `convert` (any storage provider to any other).

Depends on `orewyn_shared::world`, `orewyn::model` (item stacks and saved items), `orewyn::wire` (NBT), `orewyn::version` and `orewyn::vanilla` (the world rules that Anvil saves, and the light engine). Must not depend on the kernel, the edge or the host. `cargo xtask check` enforces the direction between the modules.

Tests: unit tests of the Slime reader and writer and the converter, with a Slime file of versions 9 to 11 from the older tools in [`slime/releases/`](slime/releases/README.md); the Polar reader and writer are tested in [`orewyn-polar`](../../../orewyn-polar/README.md); `crates/orewyn/tests/it/convert.rs` converts worlds and checks what a client sees. Fuzz targets `polar_file` and `slime_world`. Slime sizes and times of 1024 chunks: `cargo test --release -p orewyn measure -- --ignored --nocapture`.

## `linear`

Linear ([ADR-0251](../../../../docs/adr/ADR-0251-linear-region-files.md)): `RegionContainer` is what a region file does, `RegionFile` and `LinearRegion` are its two implementations, and `AnvilStorage::with_region_format(LinearRegion::FORMAT)` is `linear:storage`. `tests/storage/fixtures/linear/` holds files that the tools of the format's author wrote (`make.py`). The Anvil storage knows no Linear until a caller hands it that format ([ADR-0717](../../../../docs/adr/ADR-0717-a-region-format-is-a-value-that-the-caller-hands-over.md)).
