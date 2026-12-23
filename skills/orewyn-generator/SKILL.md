---
name: orewyn-generator
description: Use when writing an orewyn world generator as a plugin: implementing orewyn:world-gen/api with orewyn::chunks, the status plan, block state IDs, heightmaps, spawn, the config that picks it, and how it is tested.
---
Preview: this API changes before 0.7.3.

# Write a world generator

A world generator is a foundation that provides `orewyn:world-gen/api`. The kernel asks for the plan, then makes each chunk one status at a time on pool workers. Guide: [docs/guides/sdk/generators.md](../../docs/guides/sdk/generators.md). The smallest example is `plugins/example/flat`; `plugins/example/lobby` builds a whole island with `orewyn::satchel`, in one package with the game logic on it. `plugins/example/skyblock` shows a void world with islands: blocks with properties, heightmaps from the blocks, and a chest with items as a block entity.

## Steps

1. Make a foundation plugin that provides `orewyn:world-gen/api` and asks for `host:blocks/read` (the IDs of block states). Build it with `cargo orewyn build`; plain `cargo build` has no bindings for an engine contract.
2. Implement `statuses`, `generate`, `spawn` and `dimension-types` with `#[orewyn::provides("orewyn:world-gen/api@0.1")]`. Use `orewyn::chunks` for the chunk model: decode the chunk with `orewyn::chunks::codec::decode_chunk`, change it, set the `status`, and encode it with `encode_chunk`. Scheduled ticks that the chunk should start with go in `chunk.ticks`, with the delay counted from the time the chunk reaches `full`.
3. Make `generate` pure: the answer depends on the seed, the chunk position, the status and the neighbours only. No clock, no randomness that the seed does not feed.
4. Set the four heightmaps and give blocks by ID (`read::state_id("minecraft:stone")`; a name is bare or gives every property).
5. Pick it in the config: `generator = "<plugin id>"` on the world. Test it by joining a client, as `crates/orewyn/tests/it/plugins_generator.rs` does.

```toml manifest
[[plugin]]
id = "acme:hills"
version = "0.1.0"
kind = "foundation"

[plugin.provides]
"orewyn:world-gen/api" = "0.1"

[plugin.permissions]
request = ["host:blocks/read"]
```

```rust,ignore
// plugins/example/flat/src/lib.rs
#[orewyn::provides("orewyn:world-gen/api@0.1")]
impl Flat {
    fn statuses(&mut self, _world: WorldHandle) -> Result<Vec<u8>, String> {
        Ok(StatusPlan::single(Status::Features).encode())
    }
```

## Rules

- `dimension_types` returns the IDs that the generator fills, one on each line (`minecraft:overworld`, `minecraft:the_nether`, `minecraft:the_end`). A world with another `type` stops the start. Read the height from `chunk.dimension` (`min_y`, `height`, `sky_light`); the Nether and the End start at y 0.
- A plan lists steps with the neighbour radius each reads; the kernel loads those neighbours and the generator never asks for a chunk. A flat world needs radius 0.
- Each pool worker that generates at once gets its own copy of the plugin, so `generate` sees nothing that an event handler or an earlier call left in memory. A plugin with state hooks keeps one copy and makes one chunk at a time. At world or region scope these copies are separate from the per-world or per-region ones and share no memory with them.
- The spawn point of a plugin generator is not asked before the plugins load: set `spawn` in the config.
- A world that names a generator no plugin provides stops the start.

## A map baked into the plugin

For a map that the plugin ships, such as a minigame arena, do not write `generate` by hand. Describe the map as an `orewyn::satchel::blueprint::Blueprint` and hand the four functions to `orewyn::baked` (`statuses`, `generate`, `DIMENSION_TYPES`, `spawn`). The example is `plugins/example/mob-arena`. A block name has either no properties or all of them.

## Does not cover

Storage and lighting providers (the same pattern, not bridged to plugins yet). Reading blocks in a game plugin: `orewyn-extension`. Engine contracts in general: `orewyn-foundation`.
