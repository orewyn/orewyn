# Write a world generator

Preview: this API changes before 0.7.3.

A world generator is a foundation that implements the engine contract `orewyn:world-gen/api`. The kernel asks it for the steps it takes, then for each chunk, one step at a time, and gives the result to the client. `test:flat` in `test/plugins/flat` is the smallest one: bedrock at the bottom of the dimension and 126 blocks of stone above it (up to y 62 in the overworld).

One plugin ID can generate a world and play on it, as the lobby does. At world or region scope the generator then runs as a copy of its own that shares no memory with the other copies and gets no events ([ADR 0351](../../adr/0351-a-generator-at-world-scope-has-its-own-copy.md)).

A world picks its generator in the config:

```toml
[worlds."orewyn:world"]
generator = "test:flat"
spawn = [0.5, 64.0, 0.5]
```

Put the package of the plugin in the plugin directory. A world that names a generator that no plugin provides stops the start with a message that names both.

## The four functions of `orewyn:world-gen/api`

- `statuses(world)` gives the plan: the steps the generator takes and the neighbours each one reads, as the bytes of `StatusPlan`. A flat generator has one step that goes straight to `features`.
- `generate(world, seed, chunk, status, neighbours)` takes `chunk`, which is at the status before, to `status`, and gives it back. A generator is pure: its answer depends on the seed, the chunk, the status and the neighbours, so any thread gives the same bytes. It runs beside the ticks ([ADR i1505](../../adr/i1505-chunks-are-made-beside-the-ticks.md)), on copies of the plugin that are there for it, one for each call at the same time, so what an event handler or an earlier call left in memory is not there for `generate` ([ADR 0400](../../adr/0400-a-generator-copy-for-each-worker.md)). A plugin with state hooks keeps one copy, makes one chunk at a time, and holds up a tick that calls it meanwhile.
- `spawn(world, seed)` gives the spawn point as 12 bytes, or none (`encode_spawn(None)`) when the config or storage decides.
- `dimension_types(world)` gives the dimension types that the generator fills, one ID on each line (contracts carry no `list<string>`). A world with another `type` stops the start with this list. `chunk.dimension` has the lowest block, the height and whether there is sky light, so read them from there.

A chunk, the neighbours and the plan travel as bytes in the formats of `orewyn::chunks::codec`; decode with `decode_chunk` and encode with `encode_chunk`. `orewyn::chunks` is the chunk model of the `orewyn_shared::world` crate: `Chunk::set_block`, `Chunk::set_biome`, `Heightmaps::set_map` and the status types. No tick waits for `generate`, so it has the deadline of a job (`plugin-limits.job-deadline-ms`, 10 seconds); with state hooks, and in every other function, it is the hard deadline. A slow generator still makes few chunks, so fill a section that holds one block state at once, with `PalettedContainer::filled`, as `test/plugins/flat` does, instead of setting its 4096 blocks one by one.

```rust,ignore
// test/plugins/flat/src/lib.rs
#[orewyn::provides("orewyn:world-gen/api@0.1")]
impl Flat {
    fn statuses(&mut self, _world: WorldHandle) -> Result<Vec<u8>, String> {
        Ok(StatusPlan::single(Status::Features).encode())
    }
```

## Block states and heightmaps

A block state is an ID of the vanilla block report. A name is either bare, which is the default state, or gives every property, as in `minecraft:lantern[hanging=false,waterlogged=false]`; a name with only some properties is refused. Ask the host for the ID of a name with `host:blocks/read` (`state_id`), and ask once: the plugin needs the permission in its manifest.

```rust,ignore
// test/plugins/flat/src/lib.rs
fn state(name: &str) -> Result<u32, String> {
    read::state_id(name)
}
```

Set the four heightmaps the client needs (`WorldSurface`, `OceanFloor`, `MotionBlocking`, `MotionBlockingNoLeaves`) to the height of the top block above the world's bottom, plus one. A flat world with stone up to y 62 has 127.

## Build and test

The manifest provides the contract and has the kind `foundation`:

```toml manifest
[[plugin]]
id = "test:flat"
version = "0.1.0"
kind = "foundation"

[plugin.provides]
"orewyn:world-gen/api" = "0.1"

[plugin.permissions]
request = ["host:blocks/read"]
```

A plugin that implements an engine contract builds with `cargo orewyn build`. `cargo xtask plugins` builds `test:flat`, and `crates/orewyn/tests/it/plugins/generator.rs` joins a test client to a world with it and checks that the blocks equal those of a native generator.

Build a generator for speed. The templates have `opt-level = "s"` in `[profile.release]`, which suits a plugin that handles events; a generator spends its time in maths, so set `opt-level = 3`. The terrain step of vanilla world generation took 9.6 ms a chunk with `3` and 12.3 ms with `"s"`, and the package grew from 2.0 to 2.6 MB.

## Entities, block entities and structure data

`chunk.block_entities` takes the block entities: the NBT is vanilla's (`orewyn::chunks::tag::binary::write` of a `Compound`) and names the type under `id`, such as `minecraft:chest`. `chunk.add_entity(compound)` adds an entity with vanilla's keys, at least `id` and `Pos`; it runs when the chunk is loaded and is saved with it. A falling block or primed TNT starts only when the saved chunk is loaded again. `chunk.set_saved("structures", tag)` writes vanilla's structure starts and references.

## Be searched and place structures

Provide `orewyn:world-gen/structures` beside the generator, with `#[orewyn::provides("orewyn:world-gen/structures@0.1")]` and a second line under `[plugin.provides]` ([ADR i1529](../../adr/i1529-plugin-generators-answer-searches.md)). `test/plugins/landmarks` is an example.

| Function | Who asks | Answer |
|---|---|---|
| `find(world, seed, biome, sought, x, y, z)` | `/locate` | `encode_found`; no bytes for nothing |
| `locate(world, seed, structure, x, y, z, radius)` | `host:structures/query` | `encode_spawn` of the position; no bytes for none |
| `place(world, seed, structure, x, y, z)` | `/place structure` | `encode_built` of the blocks, block entities and entities |
| `animals(world)` | the spawning of new chunks | whether new chunks come with their biome's animals |

The answers depend on the seed and the arguments only. `place` runs on the tick, so keep it small.

## Blend with old chunks

With the permission `host:old-chunks/read`, `orewyn::old_chunks::old(world, x, z)` gives the stored chunk at those chunk coordinates if an older version generated it, with the sections of its old terrain and the surface heights that vanilla saved. It works in `generate`, for the worlds of the config.

## Bake a world into a plugin

A minigame can ship its own map: the plugin paints it in code, and `orewyn::baked` does the rest. Everything that the plugin does not paint is void.

```rust
use orewyn::chunks::Chunk;

fn platform(
    chunk: &mut Chunk,
    state: fn(&str) -> Result<u32, String>,
) -> Result<(), String> {
    let stone = state("minecraft:stone")?;
    if chunk.pos.x == 0 && chunk.pos.z == 0 {
        for x in 0..16 {
            for z in 0..16 {
                chunk.set_block(x, 63, z, stone);
            }
        }
    }
    Ok(())
}
# let _ = platform;
```

The four functions of the contract hand on to the helper: `orewyn::baked::statuses()`, `orewyn::baked::generate(&chunk, status, platform)`, `orewyn::baked::DIMENSION_TYPES` and `orewyn::baked::spawn([x, y, z])`. `set_block` takes coordinates of the world and leaves out a block outside the chunk. The painter also sets the chunk's `heightmaps` (`Heightmaps::set_map`). A block is a name alone (`minecraft:stone_bricks`, the default state) or a name with every property of the block. A name that does not exist fails the chunk that asks for it. Test the world with a scenario that uses `.generator(...)` and `.observe_block(...)`.

## What to know

- A WebAssembly generator runs on a copy of the plugin for each pool worker, but it is still slower than native code: a heavy generator belongs in a native foundation. The spawn point of a WebAssembly generator is asked once the plugins have loaded, for a world whose config and storage give none.
- A plugin cannot call its own contract. Test a generator by joining a client, or by the functions as plain Rust in a unit test.
