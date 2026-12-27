<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::storage

Purpose: the world formats on disk. Anvil is the module `anvil`; Polar, Slime, the converter and what the formats share are at the root ([ADR-0142](../../../../docs/adr/ADR-0142-the-storage-crate-and-the-converter.md)); the upgrade of old world data is the module `upgrade` ([ADR-0312](../../docs/adr/ADR-0312-four-crates.md)).

Public API: `Polar` (`polar:storage`, [ADR-0143](../../../../docs/adr/ADR-0143-the-polar-storage.md)), `Slime` (`slime:storage`, [ADR-0144](../../../../docs/adr/ADR-0144-the-slime-format.md); one reader module for each version over a shared chunk step), `WholeWorld`, `WorldFile` and `WorldImage` (a [`WorldStorage`](../../../orewyn-model/src/model/world_storage.rs) for a format that keeps a world in one file), `write_atomic`, `zstd::{compress, decompress}` and `convert` (any storage provider to any other).

Depends on `orewyn_shared::world`, `orewyn::model` (item stacks and saved items), `orewyn::wire` (NBT), `orewyn::version` and `orewyn::vanilla` (the world rules that Anvil saves, and the light engine). Must not depend on the kernel, the edge or the host. The module `upgrade` uses nothing else of this crate, and `anvil` only the atomic write and zstd; `cargo xtask check` enforces it.

Tests: unit tests of the Polar and Slime readers and writers, the atomic write, the zstd limit and the converter, with a Polar file of each version from the reference implementation in [`polar/releases/`](polar/releases/README.md) and a Slime file of versions 9 to 11 from the older tools in [`slime/releases/`](slime/releases/README.md); `crates/orewyn/tests/it/convert.rs` converts worlds and checks what a client sees. Fuzz targets `polar_file` and `slime_world`. Slime sizes and times of 1024 chunks: `cargo test --release -p orewyn measure -- --ignored --nocapture`.

## `anvil`

Purpose: Anvil, the world format of Java Edition. Reads and writes region files (`r.<x>.<z>.mca`) the chunk NBT inside them, and the entity and point of interest files. It is the storage half of `vanilla:anvil` ([overworld milestone](../../../../docs/milestones/overworld.md), track C).

Public API: `RegionFile` (open, `read_chunk`, `read_nbt`, `write_chunk`, `write_chunks`, `delete_chunk`, `chunks`, `timestamp`), `Compression`, `AnvilError`, `WorldFolder` and `Regions` (the vanilla 26.4.1 folder layout, `level.dat`, `world_gen_settings.dat`; a dimension keeps at most 64 region files open and closes the one used longest ago), `read_`/`write_game_rules`, `_weather` and `_world_border` of `WorldFolder` (the saved [world rules](../../../../docs/design/world-rules.md)), `ChunkCodec` and `Registries` (chunk NBT to the `orewyn_shared::world` chunk model and back), `SessionLock` and `AnvilStorage` (the `vanilla:anvil` storage).

What it handles:

- The 8 KiB header (1,024 locations and 1,024 timestamps) and 4 KiB sectors.
- gzip, zlib, no compression and LZ4 (the lz4-java block stream that vanilla writes). A custom compression (127) is refused with the chunk's name.
- A dimension without sky light saves no `SkyLight`, as vanilla does; its chunks load lit, with a zero sky layer.
- A lit chunk with sky light reads the layers above its highest `SkyLight` array as 15, because vanilla writes none for the open sky.
- Chunks of 256 sectors or more in the external `c.<x>.<z>.mcc` file, as vanilla does.
- Writes go to free sectors first, then one header entry swaps to them, then the old sectors are freed. A crash leaves the old chunk or the new one, never a half-written chunk ([ADR-0081](../../../../docs/adr/ADR-0081-the-anvil-crate-and-the-region-write-order.md)). A batch shares two syncs ([ADR-0184](../../../../docs/adr/ADR-0184-region-saves-share-syncs-and-loads-keep-palettes.md)).
- A header entry that points outside the file is an error for that chunk only.
- `AnvilStorage` carries the entities and POI of a chunk (`entities/` and `poi/` region files) in `Chunk::opaque`, under `ENTITIES_KEY` and `POI_KEY`, and writes them back ([ADR-0144](../../../../docs/adr/ADR-0144-the-slime-format.md)). Falling blocks, armour stands, item frames and paintings are taken out of that list into `Chunk::falling` and `Chunk::placed` ([ADR-0262](../../../../docs/adr/ADR-0262-placed-entities-live-in-their-chunk.md)).

World folder (read from what the 26.4.1 vanilla server writes): `level.dat` (gzip NBT, the spawn is `Data.spawn.pos`), `data/minecraft/world_gen_settings.dat` (the seed), `session.lock` and `dimensions/<namespace>/<path>/region/r.<x>.<z>.mca` for each dimension. Palette entries are a bare block name, `{"": name}` or `{id, properties}`; biomes are stored for each block ([ADR-0095](../../../../docs/adr/ADR-0095-biomes-are-stored-for-each-block.md)).

`session.lock` holds a POSIX record lock on Unix, as Java's `FileChannel.tryLock` does, so vanilla and orewyn exclude each other. A world that already has a seed is never rewritten; orewyn writes `level.dat` and the seed only for a world it creates. With `AnvilStorage::with_upgrade` a world or chunk of an older `DataVersion` is upgraded, after a backup ([ADR-0112](../../../../docs/adr/ADR-0112-the-upgrade-backup-and-the-old-folder-layout.md)); without it, or for a newer one, the world stops with a message that says so.

Entity and POI files ([ADR-0167](../../../../docs/adr/ADR-0167-entity-and-poi-files-and-the-coverage-table.md)): `WorldFolder::entities` and `WorldFolder::poi` open `dimensions/<namespace>/<path>/entities/` and `poi/`. `EntityChunk::load`/`save` and `PoiChunk::load`/`save` read and write one chunk; a chunk with no entities is removed. Unknown entities and fields are written back unchanged. `vanilla:anvil` carries both with their chunk. An entry is written only when it differs from the stored one, and an older entity chunk is upgraded as its chunk loads ([ADR-0263](../../../../docs/adr/ADR-0263-entity-data-is-upgraded-as-it-loads.md)). The chunk converter reads the claims of the points into `Chunk::claims` and writes the records back as the blocks and claims say; the index that answers queries is the kernel's ([ADR-0278](../../../../docs/adr/ADR-0278-one-index-of-points-of-interest.md)).

Depends on `orewyn::vanilla::rules` for the state it saves and on `orewyn::wire` for NBT; it knows no packets. Must not depend on the kernel, the edge or the host.

Linear ([ADR-0251](../../../../docs/adr/ADR-0251-linear-region-files.md)): `RegionContainer` is what a region file does, `RegionFile` and `LinearRegion` are its two implementations, and `AnvilStorage::with_region_format(RegionFormat::Linear)` is `linear:storage`. `tests/storage/fixtures/linear/` holds files that the tools of the format's author wrote (`make.py`).

Tests: unit tests, a test that reads recorded vanilla chunks into the model and back (needs `cargo xtask reference-chunks`), a cross-process `session.lock` test, a `kill -9` test of the writer, storage tests, property tests (no two chunks share a sector after any writes and deletes; every chunk reads back) and the fuzz targets `anvil_region` and `linear_region` in `fuzz/`.

Player inventories and `VanillaContainers` for the items of block entities ([ADR-0176](../../../../docs/adr/ADR-0176-items-in-the-vanilla-format.md)).

`WorldFolder::read_player` and `write_player` for `players/data/<uuid>.dat`; unknown keys are kept ([ADR-0152](../../../../docs/adr/ADR-0152-player-data-in-the-vanilla-format.md)).
`structures_opaque` turns a generator's structure data (`orewyn_shared::world::structures`) into the chunk's `structures` NBT key.
