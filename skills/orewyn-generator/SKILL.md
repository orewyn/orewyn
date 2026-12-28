---
name: orewyn-generator
description: Use when writing an orewyn world generator as a plugin: implementing orewyn:world-gen/api with orewyn::chunks, the status plan, block state IDs, heightmaps, spawn, structures that are found and placed, old chunks to blend with, the config that picks it, and how it is tested.
---
Preview: this API can still change.

# Write a world generator

A world generator is a plugin that provides `orewyn:world-gen/api`. The kernel asks for the plan, then makes each chunk one status at a time on threads beside the ticks. Guide: [docs/guides/sdk/generators.md](../../docs/guides/sdk/generators.md). The smallest example is `test/plugins/flat`; `test/plugins/islands` shows a block with properties, heightmaps from the blocks and a chest with items as a block entity.

## Steps

1. Make a plugin that provides `orewyn:world-gen/api` and asks for `host:blocks/read` (the IDs of block states). Build it with `cargo orewyn build`; plain `cargo build` has no bindings for an engine contract. Set `opt-level = 3` in `[profile.release]` in place of the `"s"` of the templates: a generator that does maths runs about a fifth faster.
2. Implement `statuses`, `generate`, `spawn` and `dimension-types` with `#[orewyn::provides("orewyn:world-gen/api@0.2")]`. Use `orewyn::chunks` for the chunk model: decode the chunk with `orewyn::chunks::codec::decode_chunk`, change it, set the `status`, and encode it with `encode_chunk`. Scheduled ticks that the chunk should start with go in `chunk.ticks`, with the delay counted from the time the chunk reaches `full`.
3. Every function gets `about` (`decode_world`: ID, seed, dimension type, `structures`, preset). Make `generate` pure: the answer depends on its arguments only. No clock, no randomness that the seed does not feed.
4. Set the four heightmaps and give blocks by ID (`read::state_id("minecraft:stone")`; a name is bare or gives every property).
5. Pick it in the config: `generator = "<plugin id>"` on the world. Test it by joining a client, as `crates/orewyn/tests/it/plugins/generator.rs` does.

```toml manifest
[[plugin]]
id = "acme:hills"
version = "0.1.0"

[plugin.provides]
"orewyn:world-gen/api" = "0.2"

[plugin.permissions]
request = ["host:blocks/read"]
```

```rust,ignore
// test/plugins/flat/src/lib.rs
#[orewyn::provides("orewyn:world-gen/api@0.2")]
impl Flat {
    fn statuses(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<Vec<u8>, String> {
        Ok(StatusPlan::single(Status::Features).encode())
    }
```

## Rules

- `dimension_types` returns the IDs that the generator fills, one on each line (`minecraft:overworld`, `minecraft:the_nether`, `minecraft:the_end`). A world with another `type` stops the start. Read the height from `chunk.dimension` (`min_y`, `height`, `sky_light`); the Nether and the End start at y 0.
- A step that fails or traps is tried again with a new copy, so give the same chunk at every try. A generator that a world uses is never paused.
- A plan lists steps with the neighbour radius each reads; the kernel loads those neighbours and the generator never asks for a chunk. A flat world needs radius 0.
- A step with `writes: true` changes its neighbours too: return `encode_chunks` of the chunk and each neighbour it changed. A last step to `full` finishes a chunk before it is lit and served.
- Such a step runs in tiles of up to 2 by 2 chunks. To take a tile in one call, also provide `orewyn:world-gen/tiles@0.2`: `generate_tile(world, about, region, status, centres)` decodes `region` with `decode_chunks` and `centres` with `decode_positions`, takes the centres to `status` in order, and returns `encode_chunks` of the centres and each other chunk that changed. `test/plugins/spill` is the example.
- `generate` runs beside the ticks, on copies of the plugin that are there for it, one for each call at the same time, so it sees nothing that an event handler or an earlier call left in memory. Every other call of the two contracts runs the same way, with the deadline of a job. A plugin with state hooks keeps one copy, makes one chunk at a time under the hard deadline, and holds up a tick that calls it meanwhile.
- Each copy has its own memory. What many chunks read goes into the shared cache: `orewyn::cache::get_or_make(key, make)` with the permission `host:cache/use`. Put seed, dimension and position into the key. A value can be missing at any time.
- The spawn point of a plugin generator is asked once the plugins have loaded, for a world whose config and storage give none.
- Entities: `chunk.add_entity(compound)` (vanilla keys, `id` and `Pos`). Block entities: `chunk.block_entities`, with the type under `id`. Structure starts: `chunk.set_saved("structures", tag)`.
- `/locate`, `/place structure`, `host:structures/query` and `host:blocks/read.locate-biome`: also provide `orewyn:world-gen/structures@0.2` (`find`, `locate`, `place-area`, `place`, `animals`; answers with `encode_found`, `encode_spawn`, `encode_area`, `encode_built` of `orewyn::chunks::codec`). `test/plugins/landmarks` is the example.
- Blending: `orewyn::old_chunks::old(world, x, z)` with `host:old-chunks/read`.
- A world that names a generator no plugin provides stops the start.

## A map baked into the plugin

For a map that the plugin ships, such as a minigame arena, do not write `generate` by hand. Hand the four functions to `orewyn::baked` (`statuses`, `generate`, `DIMENSION_TYPES`, `spawn`). `generate(&chunk, status, paint)` calls `paint(&mut chunk, state)`, which sets blocks and heightmaps and gets a block state ID with `state("minecraft:stone")`. A block name has either no properties or all of them.

## Does not cover

Lighting and storage, which a plugin cannot provide. Reading blocks in a game plugin: `orewyn-game-logic`. Engine contracts in general: `orewyn-provider`.
