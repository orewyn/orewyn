# loam-world

Purpose: the chunk model. Chunk sections with paletted block states and biomes, heightmaps, light, block entities as data, chunk statuses, the block and biome registries, and the byte formats that the three world engine contracts carry. It has no I/O and no threads, and it knows no Java packet types.

Public API:

- `Chunk`, `ChunkSection`, `PalettedContainer` (with `Strategy`, `PaletteKind`, `WireView`, `from_wire`), `BitStorage`, `Heightmaps`, `ChunkLight` and `SectionLight`, `BlockEntity`, `Status`, `StatusPlan`, `Step`.
- `BlockRegistry` (read from the vanilla block report) and `BiomeRegistry`.
- `codec`: chunk, light, neighbours, positions, chunk lists, storage answers, spawn and `WorldMeta` as bytes.
- `provider`: the typed traits `WorldGenerator`, `WorldStorage` and `Lighting` that native providers implement.
- `seed_from_text`: the seed of a config text, as vanilla reads it.

Must not depend on: `loam-protocol`, Wasmtime, or any other Loam crate.

Decisions: [ADR 0102](../../docs/adr/0102-the-chunk-model-and-its-crate.md) (the model), [ADR 0103](../../docs/adr/0103-the-neutral-block-state-id.md) (block state IDs), [ADR 0104](../../docs/adr/0104-the-world-engine-contracts.md) (the contracts and their bytes).
