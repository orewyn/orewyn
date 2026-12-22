# loam-anvil

Purpose: Anvil, the world format of Java Edition. Reads and writes region files (`r.<x>.<z>.mca`) the chunk NBT inside them, and the entity and point of interest files. It is the storage half of `vanilla:anvil` (milestone 0.1.0, track C).

Public API: `RegionFile` (open, `read_chunk`, `read_nbt`, `write_chunk`, `delete_chunk`, `chunks`, `timestamp`), `Compression`, `AnvilError`, `WorldFolder` and `Regions` (the vanilla 26.4.1 folder layout, `level.dat`, `world_gen_settings.dat`), `read_`/`write_game_rules`, `_weather` and `_world_border` of `WorldFolder` (the saved [world rules](../../docs/design/world-rules.md)), `ChunkCodec` and `Registries` (chunk NBT to the `loam-world` chunk model and back), `SessionLock` and `AnvilStorage` (the `vanilla:anvil` provider of `loam:world-storage/api`).

What it handles:

- The 8 KiB header (1,024 locations and 1,024 timestamps) and 4 KiB sectors.
- gzip, zlib, no compression and LZ4 (the lz4-java block stream that vanilla writes). A custom compression (127) is refused with the chunk's name.
- A dimension without sky light saves no `SkyLight`, as vanilla does; its chunks load lit, with a zero sky layer.
- Chunks of 256 sectors or more in the external `c.<x>.<z>.mcc` file, as vanilla does.
- Writes go to free sectors first, then one header entry swaps to them, then the old sectors are freed. A crash leaves the old chunk or the new one, never a half-written chunk ([ADR 0102](../../docs/adr/0102-the-anvil-crate-and-the-region-write-order.md)).
- A header entry that points outside the file is an error for that chunk only.
- `AnvilStorage` carries the entities and POI of a chunk (`entities/` and `poi/` region files) in `Chunk::opaque`, under `ENTITIES_KEY` and `POI_KEY`, and writes them back ([ADR 0192](../../docs/adr/0192-the-slime-format.md)).

World folder (read from what the 26.4.1 vanilla server writes): `level.dat` (gzip NBT, the spawn is `Data.spawn.pos`), `data/minecraft/world_gen_settings.dat` (the seed), `session.lock` and `dimensions/<namespace>/<path>/region/r.<x>.<z>.mca` for each dimension. Palette entries are a bare block name, `{"": name}` or `{id, properties}`; biomes are stored for each block ([ADR 0119](../../docs/adr/0119-biomes-are-stored-for-each-block.md)).

`session.lock` holds a POSIX record lock on Unix, as Java's `FileChannel.tryLock` does, so vanilla and Loam exclude each other. A world that already has a seed is never rewritten; Loam writes `level.dat` and the seed only for a world it creates. With `AnvilStorage::with_upgrade` a world or chunk of an older `DataVersion` is upgraded, after a backup ([ADR 0145](../../docs/adr/0145-the-upgrade-backup-and-the-old-folder-layout.md)); without it, or for a newer one, the world stops with a message that names 0.1.4.

Entity and POI files ([ADR 0221](../../docs/adr/0221-entity-and-poi-files-and-the-coverage-table.md)): `WorldFolder::entities` and `WorldFolder::poi` open `dimensions/<namespace>/<path>/entities/` and `poi/`. `EntityChunk::load`/`save` and `PoiChunk::load`/`save` read and write one chunk; a chunk with no entities is removed. Unknown entities and fields are written back unchanged. `PoiIndex` holds loaded chunks: `add`, `remove`, `get`, `claim`, `release`, `take`, the queries `in_square`, `in_range` and `nearest`, and `take_dirty` for saving. Nothing uses these from the kernel yet, and `vanilla:anvil` does not load or save them.

Depends on `loam-rules` for the state it saves and on `loam-protocol` for NBT only; it knows no packets. Must not depend on the kernel, the edge or the host.

Tests: unit tests, a test that reads recorded vanilla chunks into the model and back (needs `cargo xtask reference-chunks`), a cross-process `session.lock` test, a `kill -9` test of the writer, storage tests, property tests (no two chunks share a sector after any writes and deletes; every chunk reads back) and the fuzz target `anvil_region` in `fuzz/`.

Since 0.2.2: player inventories and `VanillaContainers` for the items of block entities ([ADR 0243](../../docs/adr/0243-items-in-the-vanilla-format.md)).

Since 0.2.0: `WorldFolder::read_player` and `write_player` for `players/data/<uuid>.dat`; unknown keys are kept ([ADR 0201](../../docs/adr/0201-player-data-in-the-vanilla-format.md)).
`structures_opaque` turns a generator's structure data (`loam_world::structures`) into the chunk's `structures` NBT key.
