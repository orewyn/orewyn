# Write a world generator

Preview: this API can still change.

A world generator is a plugin that provides the engine contract `orewyn:world-gen/api`. The kernel asks it for the steps it takes, then for each chunk, one step at a time, and gives the result to the client. `test:flat` in `test/plugins/flat` is the smallest one: bedrock at the bottom of the dimension and 126 blocks of stone above it (up to y 62 in the overworld).

One plugin ID can generate a world and play on it, as the lobby does.

A world picks its generator in the config:

```toml
[worlds."orewyn:world"]
generator = "test:flat"
spawn = [0.5, 64.0, 0.5]
```

Put the package of the plugin in the plugin directory. A world that names a generator that no plugin provides stops the start with a message that names both.

## The four functions of `orewyn:world-gen/api`

Every function gets `about`: `orewyn::chunks::codec::decode_world` gives the world's ID, seed, dimension type, `structures` setting and preset ([ADR-0584](../../adr/ADR-0584-plugin-generators-get-their-world-and-time.md)). A generator is pure: its answer depends on its arguments only.

- `statuses(world, about)` gives the plan: the steps the generator takes and the neighbours each one reads or writes, as the bytes of `StatusPlan`.
- `generate(world, about, chunk, status, neighbours)` takes `chunk`, which is at the status before, to `status`, and gives it back. It runs beside the ticks.
- `spawn(world, about)` gives the spawn point as 12 bytes (`encode_spawn` of a `BlockPos`), or none (`encode_spawn(None)`) when the config or storage decides.
- `dimension_types(world, about)` gives the dimension types that the generator fills, one ID on each line. Give an error for a preset that the generator does not have.

Every call has the deadline of a job (`plugin-limits.job-deadline-ms`, 10 seconds) and runs on a copy of the plugin that is there for it, so it does not see what an earlier call left in memory. A plugin with state hooks keeps one copy and has the hard deadline.

A step that returns an error or traps is tried again with a new copy, at once, then after 1 second, doubling to 1 minute. A generator that a world uses is [never turned off](../plugins.md#plugins-that-a-world-uses), so write each step so that it gives the same chunk at every try.

A chunk, the neighbours and the plan travel as bytes in the formats of `orewyn::chunks::codec`; decode with `decode_chunk` and encode with `encode_chunk`. `orewyn::chunks` is the chunk model of the `orewyn_shared::world` crate: `Chunk::set_block`, `Chunk::set_biome`, `Heightmaps::set_map` and the status types. A slow generator still makes few chunks, so fill a section that holds one block state at once, with `PalettedContainer::filled`, as `test/plugins/flat` does, instead of setting its 4096 blocks one by one.

```rust,ignore
// test/plugins/flat/src/lib.rs
#[orewyn::provides("orewyn:world-gen/api@0.2")]
impl Flat {
    fn statuses(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<Vec<u8>, String> {
        Ok(StatusPlan::single(Status::Features).encode())
    }
```

## Change the chunks around a chunk

A tree or an ore that crosses a chunk border is written into the neighbour, as vanilla does. A `Step` with `writes: true` may change the chunks it reads: its `generate` returns `encode_chunks` of the chunk and each neighbour that it changed, not `encode_chunk`. A neighbour keeps its status. Such a step needs a radius of at least 1 and stays below `full`.

- Each chunk takes the step once. Overlapping steps run one after the other, in an order that follows from the requests alone, so the same requests give the same chunks. The chunks of one request take it in tiles of 2 by 2 ([ADR-0739](../../adr/ADR-0739-writing-steps-run-in-tiles.md)). The chunks of one `forceload add` are one request ([ADR-2774](../../adr/ADR-2774-tickets-added-together-are-one-request.md)).
- A chunk is served only when the chunks around it have taken the step. What a step writes into a chunk at `full` is dropped.
- An unfinished chunk keeps what was written into it, also over unload and restart. Keep what a later step needs in the chunk itself, in `opaque`.
- A plan may end with a step to `full`. It runs for a chunk that is about to be served, before it is lit, reads its neighbours at the status of the step before, and is where marked blocks take their shape.

A tile of up to 4 chunks reads 16 chunks, and most of them for more than one of the 4. Provide `orewyn:world-gen/tiles` beside the generator, with `#[orewyn::provides("orewyn:world-gen/tiles@0.2")]` and a second line under `[plugin.provides]`, to read them once. `test/plugins/spill` is an example.

- `generate_tile(world, about, region, status, centres)` takes each chunk of `centres` (`decode_positions`) to `status`, in that order. `region` (`decode_chunks`) holds them and the chunks around them. Each chunk reads what those before it wrote.
- Return `encode_chunks` of the centres and of each other chunk that changed. A chunk that is not a centre keeps its status.
- Without this contract the kernel calls `generate` for one chunk after the other, with the same result.

## Share values between the copies

The instance runs `generate` on one copy of the plugin for each thread, and each copy has its own memory. What one copy keeps in a variable, the others compute again. Put what many chunks read, such as the terrain of the chunks around, in the shared cache (`orewyn::cache`, permission `host:cache/use`, [ADR-0596](../../adr/ADR-0596-the-copies-of-a-plugin-share-a-cache.md)):

```rust,ignore
// test/plugins/flat/src/lib.rs
        let layers = cache::get_or_make(b"layers", || Ok::<_, Error>(alloc::vec![GROUND as u8]))
```

`get_or_make` gives the cached value, waits for the copy that computes it now, or computes it and keeps it for the others. For finer control use `get`, `claim`, `wait` and `put`: after a `claim` that gives `false`, a copy can do other work before it waits.

- Put into the key everything that the value depends on: the seed, the dimension and the position.
- A value can be missing at any time. The cache holds at most `plugin-limits.shared-cache-mib`, and a reload empties it. The chunks must be the same without it.
- A value is copied into and out of the copy, so keep it for work that costs far more than that.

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

The manifest provides the contract:

```toml manifest
[[plugin]]
id = "test:flat"
version = "0.1.0"

[plugin.provides]
"orewyn:world-gen/api" = "0.2"

[plugin.permissions]
request = ["host:blocks/read"]
```

A plugin that implements an engine contract builds with `cargo orewyn build`. `cargo xtask plugins` builds `test:flat`, and `crates/orewyn/tests/it/plugins/generator.rs` joins a test client to a world with it and checks that the blocks equal those of a native generator.

Build a generator for speed. The templates have `opt-level = "s"` in `[profile.release]`, which suits a plugin that handles events; a generator spends its time in maths, so set `opt-level = 3`. The terrain step of vanilla world generation took 9.6 ms a chunk with `3` and 12.3 ms with `"s"`, and the package grew from 2.0 to 2.6 MB.

## Entities, block entities and structure data

`chunk.block_entities` takes the block entities: the NBT is vanilla's (`orewyn::nbt::write_unnamed` of a `Compound`) and names the type under `id`, such as `minecraft:chest`. `chunk.add_entity(compound)` adds an entity with vanilla's keys, at least `id` and `Pos`; it runs when the chunk is loaded and is saved with it. A falling block or primed TNT starts only when the saved chunk is loaded again. `chunk.set_saved("structures", tag)` writes vanilla's structure starts and references.

## Be searched and place structures

Provide `orewyn:world-gen/structures` beside the generator, with `#[orewyn::provides("orewyn:world-gen/structures@0.2")]` and a second line under `[plugin.provides]` ([ADR-0558](../../adr/ADR-0558-plugin-generators-answer-searches.md)). `test/plugins/landmarks` is an example.

| Function | Who asks | Answer |
|---|---|---|
| `find(world, about, biome, sought, x, y, z)` | `/locate`, `host:blocks/read.locate-biome` | `encode_found`; no bytes for nothing |
| `locate(world, about, structure, x, y, z, radius)` | `host:structures/query` | `encode_spawn` of the position; no bytes for none |
| `place_area(world, about, structure, x, y, z)` | `/place structure` | `encode_area` of the chunks that the start covers; no bytes when it does not start there |
| `place(world, about, structure, x, y, z, around)` | `/place structure` | `encode_built`; `around` (`decode_chunks`) holds the loaded chunks of the area |
| `animals(world, about)` | the spawning of new chunks | whether new chunks come with their biome's animals |

A typed `/locate` or `/place structure` runs beside the ticks. In a function or a command block it holds up the tick.

## Give biomes at positions

Provide `orewyn:world-gen/biomes` beside the generator, so that a plugin can read the biomes of ground that was never generated with `ctx.fetch_biomes`, such as for the preview on a treasure map. `at(world, about, positions)` gets block positions (`orewyn::chunks::codec::decode_block_positions`) and returns one biome ID for each, in their order (`encode_biome_ids`). Give the biome that `generate` would put there. A generator without the interface gives no biomes. `test/plugins/landmarks` and `test/plugins/preview` are the two sides.

## Blend with old chunks

With the permission `host:old-chunks/read`, `orewyn::old_chunks::old(world, x, z)` gives the stored chunk at those chunk coordinates if an older version generated it, with the sections of its old terrain and the surface heights that vanilla saved. It works in `generate`, for the worlds of the config. `orewyn::old_chunks::keep_heights` saves the blending heights of an old chunk, as vanilla does.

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

- A WebAssembly generator runs on a copy of the plugin for each pool worker ([share values between them](#share-values-between-the-copies)), but it is still slower than native code: a heavy generator belongs in a native plugin. The spawn point of a WebAssembly generator is asked once the plugins have loaded, for a world whose config and storage give none.
- A plugin cannot call its own contract. Test a generator by joining a client, or by the functions as plain Rust in a unit test.
