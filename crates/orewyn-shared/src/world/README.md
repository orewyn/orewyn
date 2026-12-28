<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn_shared::world

Purpose: the chunk model. Chunk sections with paletted block states and biomes, heightmaps, light, block entities as data, chunk statuses, the block and biome registries, and the byte formats that the world generator contract carries. It has no I/O and no threads, and it knows no Java packet types. It is `no_std` with `alloc`, so a WebAssembly plugin can use it (the SDK re-exports it as `orewyn::chunks`); the default feature `report` adds `BlockRegistry::from_report`, which reads the vanilla block report as a stream with `serde_json` and which a plugin leaves off ([ADR-0102](../../../../docs/adr/ADR-0102-webassembly-generators-and-the-chunk-model-in-the-sdk.md)).

Public API:

- `Chunk`, `ChunkSection`, `PalettedContainer` (with `Strategy`, `PaletteKind`, `WireView`, `from_wire`, `count` for the entries that hold some values, and `set_all`, which writes every entry at once and ends as `set` for each entry does; `BitStorage::packed` packs the values), `BitStorage`, `Heightmaps`, `ChunkLight` and `SectionLight`, `BlockEntity`, `Status`, `StatusPlan`, `Step`.
- `BlockRegistry` (read from the vanilla block report) and `BiomeRegistry`. A `BlockRegistry` is a handle on shared tables, so a clone copies nothing; states with equal properties share one `Properties` list, and `StateInfo::pairs` gives them as `(&str, &str)` ([ADR-0186](../../../../docs/adr/ADR-0186-tables-are-shared-and-chunks-are-packed.md)).
- `PalettedContainer::pack`, `ChunkSection::pack` and `Chunk::pack` drop the palette entries that nothing uses. The kernel packs what a generator returns, so a generator does not have to.
- `codec`: chunk, light, neighbours and spawn as bytes.
- `http`: the `Request` and `Response` of `host:http`, and the response limits ([ADR-0232](../../../../docs/adr/ADR-0232-plugins-serve-http-through-the-instance.md)).
- `db`: the bytes of `host:database`: `Value`, `Statement`, `Migration`, `Request`, `Reply`, `encode` and `decode` ([design](../../../../docs/design/database.md)).
- `provider`: the typed trait `WorldGenerator` that native generators implement, and `OldChunks`, which a generator blends with.
- `Tag` and `Compound`: typed data with the types of NBT, which a generator writes without an NBT codec (the data of a block entity); `Tag::from_json` reads the typed JSON of extracted data.
- `Food`, `Range` (of a command argument or a selector option), `Score` and `ListedAdvancement`: one type each for the SDK and the instance. The feature `serde` adds the serde derives of those that the instance stores or sends.
- `seed_from_text`: the seed of a config text, as vanilla reads it.
- `ticks`: the scheduled ticks of a chunk (`ChunkTicks`, `SavedTick`, `TickPriority`), the random source of a tick (`TickRandom`) and what a tick does (`Reaction`).

Must not depend on: `orewyn::protocol`, Wasmtime, or any other orewyn crate.

Decisions: [ADR-0084](../../../../docs/adr/ADR-0084-the-chunk-model-and-its-crate.md) (the model), [ADR-0085](../../../../docs/adr/ADR-0085-the-neutral-block-state-id.md) (block state IDs), [ADR-0086](../../../../docs/adr/ADR-0086-the-world-engine-contracts.md) (the contracts and their bytes).
