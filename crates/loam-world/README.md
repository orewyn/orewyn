# loam-world

Purpose: the chunk model. Chunk sections with paletted block states and biomes, heightmaps, light, block entities as data, chunk statuses, the block and biome registries, and the byte formats that the three world engine contracts carry. It has no I/O and no threads, and it knows no Java packet types.

Public API:

- `Chunk`, `ChunkSection`, `PalettedContainer` (with `Strategy`, `PaletteKind`, `WireView`, `from_wire`), `BitStorage`, `Heightmaps`, `ChunkLight` and `SectionLight`, `BlockEntity`, `Status`, `StatusPlan`, `Step`.
- `BlockRegistry` (read from the vanilla block report) and `BiomeRegistry`.
- `codec`: chunk, light, neighbours, positions, chunk lists, storage answers, spawn and `WorldMeta` as bytes.
- `provider`: the typed traits `WorldGenerator`, `WorldStorage` and `Lighting` that native providers implement.
- `seed_from_text`: the seed of a config text, as vanilla reads it.

Must not depend on: `loam-protocol`, Wasmtime, or any other Loam crate.

Decisions: [ADR 0111](../../docs/adr/0105-the-chunk-model-and-its-crate.md) (the model), [ADR 0106](../../docs/adr/0106-the-neutral-block-state-id.md) (block state IDs), [ADR 0107](../../docs/adr/0107-the-world-engine-contracts.md) (the contracts and their bytes).
