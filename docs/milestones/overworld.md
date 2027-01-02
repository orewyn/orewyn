# Milestone: overworld

This is the prompt for the overworld milestone. It follows the roadmap entry "Foundation for vanilla overworld generation and loading, with initial lighting" and the [worlds](../design/worlds.md) and [parity](../design/parity.md) design. Topsoil is the layer everything else grows in: this milestone gives each world its ground.

Status: built; closed on 2026-12-23 with [known gaps](../design/roadmap.md#known-gaps-of-the-worlds-milestones). `vanilla:overworld`, `vanilla:anvil` and `vanilla:lighting` are linked, and the default world is a vanilla overworld. On the recorded chunks, terrain and light match vanilla and features differed in 2 blocks of 3,264 chunks at closing ([issue 185](https://github.com/orewyn/orewyn/issues/185) followed them up). The memory target of generation is not met ([performance](../design/performance.md)).

---

You are a senior Rust engineer. You build the overworld milestone of Orewyn, on top of the agent skills milestone. Read `AGENTS.md`, `docs/design/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal: a vanilla client joins an Orewyn world and sees the same overworld that the vanilla server makes for the same seed, block for block, biome for biome and light level for light level, except structures. The world loads from and saves to Anvil, so an admin can open a vanilla world in Orewyn and an Orewyn world in vanilla. Generation, storage and lighting are foundations behind engine contracts, so a third party can replace each of them, and a WebAssembly flat generator proves it.

Project context:

- The earlier milestones are done or close to done: the edge, the plugin host at instance, world and region scope, the event pipeline, the benchmark tool and replay, parallel ticks on a work-stealing pool, hot reload, the Rust SDK preview, the skills and their drift check, and plugins whose kind is a list.
- Every world is a void world today. Players join as spectators with no chunks, and the view distance is a constant 2 in the edge. This milestone sends chunks. Players stay spectators: movement, collision and validation belong to the movement milestone.
- The parallel regions milestone deferred the job API and pool jobs to "the first milestone with a real job (lighting or generation)". This milestone builds pool jobs for native code. The WebAssembly job API stays deferred.
- The agent skills milestone added engine contracts and the `orewyn:contract engine` mark, with test contracts only. This milestone adds the first three real ones.
- Vanilla data is never committed ([ADR-0011](../adr/ADR-0011-vanilla-data-not-committed.md)). The instance reads the block registry and the worldgen data (noise settings, density functions, biomes, features) from `data/vanilla/<version>/` at start. Reference chunks recorded from the vanilla server go in `data/vanilla/` too.
- Tier 1 world generation gives the same blocks as vanilla for the same seed ([parity](../design/parity.md)).

## Scope

In scope:

- The chunk model: sections, paletted block states and biomes, heightmaps, light, block entities as data.
- Three engine contracts: world generation, world storage and lighting. World config keys that pick a provider for each world.
- Chunk loading around players, chunk statuses, generation and lighting as pool jobs, unloading, and saving.
- Chunks and light to the client, with the client's chunk-rate feedback. A view distance from config.
- `vanilla:overworld`: the vanilla overworld generator, native, Tier 1, every step up to and including features, without structures.
- `vanilla:anvil`: read and write Anvil region files and `level.dat` of the current DataVersion, native.
- `vanilla:lighting`: initial sky and block light for generated and loaded chunks, native, Tier 1.
- `example:flat`: a superflat generator written with the SDK, as WebAssembly.
- `host:blocks/read`: a read-only host contract that returns block states and biomes at positions, and its SDK module.
- Reference chunks recorded from the vanilla server, and the parity check against them.
- Vanilla spawn point search when a world has no `spawn` setting.

Out of scope:

- Structures and everything they change: structure starts, pieces, the terrain adaptation around them (the beardifier), and features that structures place. The structures milestone adds them. Reference chunks for this milestone are recorded with `generate-structures=false`.
- The Nether and the End (the Nether and End milestones). The world config accepts only `minecraft:overworld` as the dimension type in this milestone.
- Temporary worlds made from templates (the temporary worlds milestone) and upgrading older chunk data (the world upgrades milestone). A chunk with another DataVersion is refused, with a message that names the world upgrades milestone.
- Block changes after generation, and the light updates they cause (the breaking and placing milestone). The light engine is written so that updates can be added, but this milestone only lights chunks once.
- Entities, including the mobs that vanilla spawns during generation (the entities and mobs milestones). Anvil entity and POI files are kept as they are and never rewritten.
- Block ticks, fluid ticks and random ticks (the fluids and portals milestone). Scheduled ticks in chunk data are kept and saved unchanged.
- Spawn chunks and chunk tickets other than players' views. A world loads only what players see.
- A WebAssembly job API, so a WebAssembly generator runs one chunk at a time for each copy.
- Other world formats (the world formats milestones).

## Tracks

This milestone is large, so it is built as five tracks that can run in parallel, after a short shared step. Each track is its own implementation thread and pushes to `main` on its own. A track touches only the paths in its row, plus docs, so tracks rarely conflict. ADR numbers: [the rules](../adr/README.md#names).

| Track | What | Paths | Starts after |
|---|---|---|---|
| 0. Shared | The chunk model, the three engine contracts in WIT, the world config keys | `crates/orewyn-shared/src/world`, `wit/orewyn/world-*`, `crates/orewyn/src/config` | Plugin kind and engine mark of the agent skills milestone (done) |
| A. Loading and client | Chunk loading, statuses, pool jobs, saving schedule, chunks to the client, `host:blocks/read`, `example:flat` | `crates/orewyn/src/kernel/chunks`, `crates/orewyn/src/edge`, `crates/orewyn/src/tools/testclient`, `crates/orewyn-sdk`, `plugins/example/flat` | Track 0 |
| B. Terrain | `vanilla:overworld` up to carvers: random sources, noise, density functions, the noise router, biomes, aquifers, ore veins, surface rules, carvers, spawn search | `crates/orewyn/src/vanilla` | Nothing: the maths starts now; the chunk output waits for track 0 |
| C. Anvil | `vanilla:anvil`, `level.dat`, the reference chunk recorder | `crates/orewyn/src/storage`, `crates/orewyn/src/bin/xtask/reference` | Nothing: the region file reader and the recorder start now; the chunk conversion waits for track 0 |
| D. Lighting | `vanilla:lighting` | `crates/orewyn/src/vanilla` | Track 0 |
| E. Features | Features in `vanilla:overworld`: placed and configured features, trees, ores, vegetation, lakes | `crates/orewyn/src/vanilla/worldgen/features` | Track B passes the terrain parity check |

Track A integrates the others: it runs a world with `example:flat` before B, C and D are ready, and swaps each in when it lands. The milestone is done when all five tracks are merged and the acceptance criteria hold together.

## The chunk model

New crate `orewyn-world`, neutral: it knows no Java packet types ([ADR-0005](../adr/ADR-0005-one-protocol-variant-behind-the-edge.md)).

- A chunk is a column of 16 by 16 blocks between the dimension's minimum and maximum height, made of chunk sections of 16 by 16 by 16. Always write "chunk section": "section" alone is the 8 by 8 chunk area of regions.
- A chunk section holds block states as a paletted container (4096 entries) and biomes as a paletted container (64 entries, 4 by 4 by 4), with the same palette rules as vanilla: a single value, an indirect palette, or a direct global ID, so the edge can copy a chunk section to the wire without repacking it.
- A block state is a 32-bit ID into the block state registry. The registry is read at start from the vanilla block report in `data/vanilla/<version>/`. IDs follow the order of that report, which is also the order the Java client uses, so the edge sends them unchanged. `ponytail:` the neutral ID equals the Java ID. Upgrade path: a mapping table in the edge when a second protocol variant arrives.
- Biomes are IDs into the biome registry that the edge already sends in the configuration state.
- Heightmaps: the six vanilla types, stored per chunk.
- Light: sky and block light, 2048 bytes per chunk section, plus one below and above the build height, with "not lit yet" kept apart from "all zero".
- Block entities: a block position and an NBT compound, kept as data. Nothing runs them in this milestone.
- Each chunk has a status: `empty`, `biomes`, `noise`, `surface`, `carvers`, `features`, `light` and `full`. The names follow vanilla, so reference chunks map one to one. A generator says which statuses it produces; a flat generator goes straight to `features`.
- A chunk carries the data it does not understand (unknown NBT keys, scheduled ticks, upgrade data) as an opaque part that storage writes back unchanged.

Rules:

- `orewyn-world` has no I/O and no threads. Generation, storage and light code depend on it, not on each other.
- Property tests: a paletted container gives back what was written for any sequence of writes, and its palette kind changes at the same entry counts as vanilla's.

## Engine contracts

Three contracts in `wit/orewyn/`, each `orewyn:contract engine exclusive`, and each routable by world: a world has one provider of each, and two providers that both run in the same world stop the start, with a message that names both plugins, the world and the contract.

| Contract | Functions (sketch) | First-party provider |
|---|---|---|
| `orewyn:world-gen/api` | `statuses() -> list<status>`; `generate(world, chunk, status, neighbours) -> result<chunk-data, string>`; `spawn(world) -> option<position>` | `vanilla:overworld` (native), `example:flat` (WebAssembly) |
| `orewyn:world-storage/api` | `open(world, settings) -> result<world-meta, string>`; `load(world, chunks) -> result<list<option<chunk-data>>, string>`; `save(world, chunks) -> result<_, string>`; `close(world)` | `vanilla:anvil` (native) |
| `orewyn:lighting/api` | `light(world, chunk, neighbours) -> result<light-data, string>` | `vanilla:lighting` (native) |

- The exact WIT is the work of track 0. The sketch above sets what each contract must be able to say. `chunk-data` is the section data in the same paletted layout as the chunk model, so a native provider can pass it without copying.
- `neighbours` gives a step the chunks around it at the status vanilla needs (for example 3 by 3 at `carvers` for features). The kernel, not the generator, decides which neighbours to load, from a table that the generator returns with `statuses()`.
- A world with no `generator` is a void world, as today. A world with no `storage` keeps its chunks in memory only. A world with no lighting provider sends full sky light and no block light, and logs a warning once.
- A native provider is a `NativeFoundation` with `kind = "foundation"`. It is first-party, so it needs no admin approval. `ponytail:` native providers are linked into the binary. Upgrade path: loadable native foundations need an ADR on signing.

## World config

New keys in each `[worlds."namespace:name"]` table. Existing configs parse and behave unchanged.

```toml
[worlds."orewyn:world"]
type      = "minecraft:overworld"   # the dimension type; only the overworld in this milestone
seed      = "orewyn"                  # an integer, or text hashed as vanilla does
generator = "vanilla:overworld"     # a plugin ID that provides orewyn:world-gen/api
storage   = "vanilla:anvil"         # a plugin ID that provides orewyn:world-storage/api
lighting  = "vanilla:lighting"      # a plugin ID that provides orewyn:lighting/api
path      = "worlds/world"          # storage settings, passed to the provider
# spawn = [x, y, z]                 # optional with a generator: the generator finds it

[worlds]
view-distance  = 10                 # chunks; the client view and the load radius
save-interval  = 6000               # ticks between saves, as vanilla
```

- `seed` with text hashes like vanilla, and an empty or missing seed picks a random one that storage then keeps in `level.dat`. A stored seed wins over the config, and a different config seed logs a warning.
- `generator`, `storage` and `lighting` name plugin IDs. A world that names a plugin that is off, missing or does not provide the contract stops the start with that reason.
- The `worlds` setting of each provider must include the world, as for any foundation. A provider with no `worlds` setting runs in every world, so the default config needs no `worlds` setting for the three first-party providers.
- The default config: one world `orewyn:world`, `vanilla:overworld`, `vanilla:anvil` at `worlds/world`, `vanilla:lighting`, view distance 10. `ponytail:` the void default changes to a vanilla default here, so every integration test that relies on a void world names it in its config. Update them in track 0.
- `cargo xtask docs` regenerates the config reference.

## Loading, jobs and saving (track A)

- Each player holds a ticket for the square of `view-distance` chunks around it. A chunk with a ticket is loaded to `full`; the steps below `full` that its neighbours need are loaded too, as vanilla does.
- A chunk is first asked from storage. If storage has none, or has it at a lower status, the generator continues from there.
- Generation and lighting run as pool jobs on the pool of the parallel regions milestone. A job is pure: its input is the seed, the chunk position, the status and the neighbour data; its output is the chunk data. The kernel applies job results at the tick boundary, in chunk-position order, so the result is the same on 1 worker and on 16.
- A tick gives jobs a fixed share of each worker's time (`worlds.job-share`, default 50%), as [performance](../design/performance.md) says. Jobs that miss the share wait for the next tick. Players nearest to a chunk get it first.
- A WebAssembly generator runs on its world's copy, one chunk per call, in the decide phase. `ponytail:` no WebAssembly job API. Upgrade path: a job API for WebAssembly.
- A chunk with no ticket for `worlds.unload-delay` ticks (default 600) is saved if changed and unloaded.
- Saving: every `save-interval` ticks, and at shutdown. Saves run as pool jobs on a snapshot of the changed chunks. Shutdown waits for the save and logs how long it took. A save that fails is logged and retried at the next interval; the chunk stays loaded until it saves.
- Chunks belong to the region that owns their section ([scopes](../design/plugins.md#parallelism)). A region merge or split moves loaded chunks with the region. Region membership never changes generation output.
- Replay: job results are recorded like any other input, so a replay does not run the generator again unless `--full` is given.

## The client (track A)

- After the join, the edge sends `set_chunk_cache_center`, then chunks in batches between `chunk_batch_start` and `chunk_batch_finished`, nearest first. It paces batches by the client's `chunk_batch_received` rate, as vanilla does.
- Each chunk is one `level_chunk_with_light`: sections, heightmaps the client needs, block entities the client sees, and light. Sections are copied from the chunk model without repacking.
- The view distance and simulation distance in the join packet come from config. `set_chunk_cache_radius` follows a config reload.
- Moving across a chunk border sends the new center, the new chunks, and `forget_level_chunk` for the ones that left the view.
- A world change (`respawn`) clears the client's chunks and sends the new world's.
- The player's own position, sent by the client, drives tickets. `ponytail:` positions are trusted. Upgrade path: movement validation in the movement milestone.
- The test client decodes chunk packets into the chunk model, so tests ask it for the block state, biome and light level at a position.

## `host:blocks/read` (track A)

- `blocks(world, positions) -> list<option<block-state>>`, `biomes(world, positions) -> list<option<biome>>`, `height(world, kind, columns) -> list<option<s32>>`. `none` means the chunk is not loaded; the call never loads a chunk.
- The permission has the same name. Results come from the snapshot of the current phase.
- SDK module `orewyn::blocks` with typed block states by name (`"minecraft:stone"`) and the harness observation `observe_block`.

## `vanilla:overworld` (tracks B and E)

New crate `orewyn-vanilla-gen`, native, Tier 1. It reads the worldgen data of `data/vanilla/<version>/` at start, so a datapack that changes the vanilla JSON changes the result, as in vanilla. `ponytail:` only the vanilla data pack, no others. Upgrade path: a `datapacks` world setting.

Track B, in this order:

1. Random sources: `java.util.Random` (it exists in `orewyn-auth`; move it to a shared place), legacy and Xoroshiro128++ random, positional random factories, seeded the vanilla way.
2. Noise: Perlin, smeared Perlin, noise stacks, normal noise, the blended noise stacks of the overworld, in `f32` with the batch path (done; simplex is for the End milestone). Steps 1 and 2 are done and checked bit for bit against vanilla.
3. Density functions (done): every function type the overworld uses, with the point path and the volume path of the 26.4.1 compiler (`densityfunction/`: operators, generators, samplers over a `DensityVolume` and `float` buffers). `final_density` and `chunk_surface_level` match the server bit for bit, for points and for volumes. Caches that read a chunk's cell buffer come with step 5. *Changed from the original prompt:* 26.4.1 no longer has `flat_cache`, `interpolated` and cell interpolation as the 1.18 design had; read the classes first ([ADR-0083](../adr/ADR-0083-vanilla-26-noise-is-float-and-batched.md)).
4. The noise router and the climate sampler (done: the biome search tree and all climate functions match the server). The multi-noise biome source with the overworld parameter list, and its search tree with the same tie-breaks as vanilla. Re-read `NoiseRouterData` and `RandomState` of 26.4.1 first.
5. Noise filling (done, `src/terrain/`; matches the server's `ChunkTerrainBuilder` and the recorded `terrain` chunks): `NoiseColumn`, `NoiseChunk`, `ChunkTerrainBuilder.fillColumn`, aquifers and the material rule framework (`terrain::material`: `MaterialRule`, `RuleEvaluator`, `MaterialCondition`, `MaterialContext`, and the `block`, `sequence`, `condition` and `ore_vein` rules). *Changed from the original prompt:* 26.4.1 has no `OreVeinifier` and no separate surface step. `ChunkTerrainBuilder` evaluates one `material_rule` tree for each solid block (bedrock, ore veins, surface, underground, stone), so ore veins and surface rules share one evaluator. The thread that owns step 5 owns that framework.
6. Surface rules (done: `MaterialSystem`, clay bands, `SurfaceExtensions`, every condition, bandlands and the rule loader match the server; wiring the loader and `SurfaceExtensions` into the fill step is the chunk filling work) (on top of the step 5 framework): the material conditions (`biome`, `noise_threshold`, `vertical_gradient`, `y_above`, `water`, `temperature`, `steep`, `not`, `hole`, `above_preliminary_surface`, `stone_depth`), `bandlands` with the clay bands, and `SurfaceExtensions` (eroded badlands, frozen ocean).
7. Carvers: caves and canyons, with their aquifer interaction (done: carvers and the carving mask match the server; the aquifer interaction is in the fill step, which reads the mask).
8. Spawn search: the vanilla spawn point for a seed, from the climate and the heightmap (done: the climate search matches the server for seven seeds, and the chunk spiral and column check are built over a `SpawnColumns` trait that the kernel implements). `generate(...)` and `spawn(world)` need the filled chunks, so the end to end spawn check waits for the chunk pipeline.

Track E (in progress; the pipeline, block states and flags, placement modifiers, block predicates, state providers and `ore`, `scattered_ore`, `simple_block`, the selector features, trees and fallen trees, `disk`, `block_column`, `block_blob`, `spring_feature`, `lake`, the vegetation patches, `multiface_growth`, `vines`, `bamboo`, `blue_ice`, `underwater_magma`, the huge mushrooms, `geode`, `monster_room`, `root_system`, `freeze_top_layer`, `spike`, `iceberg`, the speleothem and coral features, `crevasse`, `fossil`, `template` and `sculk_patch` are done, and trees are in a separate branch, [ADR-0096](../adr/ADR-0096-features-follow-the-26-4-1-decoration-step.md); the `features` parity check passes on the recorded seeds; see [where the features stand](../guides/reference-chunks.md#where-the-features-stand)):

1. The feature pipeline: placed features, placement modifiers, the generation steps in order, the per-chunk decoration seed, writes into neighbour chunks inside the 3 by 3 area.
2. Every feature type the overworld biomes use, except the ones that structures place. Trees (trunk placers, foliage placers, decorators), ores, vegetation patches, lakes and springs, geodes, the deep dark's sculk, and the rest.
3. Block entities that features place (for example bee nests), as data.

Rules:

- Doubles and floats follow Java exactly: no fused multiply-add, libm functions, the `Mth` helpers copied as they are ([data-model](../design/data-model.md)). Clippy lints forbid `mul_add` and platform maths in the crate.
- SIMD is allowed where it gives the same bits. A SIMD path has a test against the scalar path on random inputs.
- Each step is its own module with a short file per density function or feature type, as `AGENTS.md` asks. No file over 250 lines.

## `vanilla:anvil` (track C)

New crate `orewyn-anvil`, native.

- Region files: the 8 KiB header, sector allocation, zlib, gzip, LZ4 and uncompressed chunks, and the external `.mcc` file for large chunks. The chunk NBT of the current DataVersion to and from the chunk model, every field kept.
- `level.dat`: seed, spawn, DataVersion, the game rules and the rest kept unchanged. Orewyn writes only what it owns and leaves the rest.
- `session.lock` as vanilla uses it, so vanilla and Orewyn never open the same world at once.
- The folder layout of the current Java version, read from what the vanilla server writes; the prompt does not fix folder names.
- A chunk with another DataVersion is refused when it loads: the world stops loading and the message names the DataVersion, the chunk and the world upgrades milestone.
- Writes go to a temporary sector and swap the header, so a crash never leaves a half-written chunk.
- Fuzz target: the region file reader and the chunk NBT reader (in `fuzz/`).

The reference recorder, `cargo xtask reference-chunks`:

- Runs the vanilla server from `.cache/` (as `cargo xtask capture` does) with a given seed and `generate-structures=false`, pre-generates a set of chunks, stops it, and reads the region files with `orewyn-anvil` into `data/vanilla/<version>/reference/<set>/<seed>/`.
- Two sets: `terrain` uses a generated data pack that empties every biome's feature list (carvers stay), and `features` uses the vanilla data. Both are generated from the extracted data, never committed.
- It records each set twice, in two load orders. Chunks that differ between the two runs depend on vanilla's load order; the recorder lists them, and the terrain and light checks skip them and say how many they skipped. The features check instead replays the order in which vanilla decorated the chunks and skips none.
- The seeds and the chunk set are fixed in `xtask` (at least three seeds; for each, the 32 by 32 chunks around spawn and 64 chunks spread up to 100,000 blocks away), so every machine records the same set.

## `vanilla:lighting` (track D)

New crate `orewyn-light`, native, Tier 1.

- Sky light and block light for a chunk and its neighbours, with the vanilla propagation rules: light-blocking states, `opacity`, directional occlusion from block shapes, and the emission of each state from the block report.
- Initial light runs as a pool job after `features`, with the 3 by 3 neighbours that vanilla needs.
- Chunks loaded from storage with light keep it. Chunks without light are lit.
- `ponytail:` no updates after a block change. Upgrade path: the breaking and placing milestone adds the update queue to the same engine.

## Deterministic checks

Add to `cargo xtask check` (not `--fast` where noted):

- Clippy rules for `orewyn-vanilla-gen` and `orewyn-light`: no `mul_add`, no `f64::sin` and similar platform maths, no hash map iteration.
- The parity check (not `--fast`): a sample of 64 reference chunks from each set, chosen by a fixed seed, generated by Orewyn and compared. It needs `data/vanilla` and the reference chunks, and fails with the command to record them when they are missing.
- `cargo xtask parity [--set terrain|features|light] [--full]` runs the whole set by hand.
- A failure names the seed, the chunk, the chunk section, the first position that differs, the expected and actual state, and the step that wrote it where the generator can say (for example the density at that point).

## Testing

Integration tests (most) assert what a client observes.

Client:

- A test client joins a world with `example:flat` and sees bedrock at the bottom layer and grass on top, in every chunk of its view distance; the batch markers come in pairs.
- It flies 300 blocks east and gets the new chunks and `forget_level_chunk` for the old ones.
- It changes world and gets the other world's chunks and none of the first.
- With view distance 4 it gets exactly the 9 by 9 square, and the join packet says 4.

Vanilla parity:

- For each reference seed, a test client at spawn sees the same block states, biomes and light levels as the reference, in every chunk of its view.
- With no `spawn` setting, the player joins at the vanilla spawn point of the seed (`level.dat` of the reference).
- The parity check passes on the full `terrain`, `features` and `light` sets (by hand, recorded in the report).

Anvil:

- Orewyn opens a world that vanilla made: a test client sees the reference blocks, and no chunk is generated (the generator is off in that test).
- Orewyn saves, restarts with a generator that would give different blocks, and the client sees the saved blocks.
- A world that Orewyn made opens in the vanilla server, which loads every chunk without an error in its log (by hand, recorded in the report; `cargo xtask reference-chunks --verify <path>` runs it).
- A chunk with an older DataVersion stops the world with the message that names the world upgrades milestone.
- `kill -9` during a save leaves every chunk readable.

Contracts and config:

- Two generators in one world stop the start, with both IDs. A world that names a missing provider stops the start.
- `example:flat` as WebAssembly and a native test generator give the same chunks for the same settings.
- A plugin with `host:blocks/read` reads the block under a player; without the permission the call fails to link.
- Existing configs (void worlds) behave as before.

Determinism:

- Generating the same chunks with 1 and 8 workers gives the same bytes.
- A replay of a session that loads chunks gives the same packets with and without `--full`.

Property tests:

- Paletted containers (see The chunk model). Region file sector allocation never overlaps two chunks. A chunk survives the chunk model to NBT and back unchanged.

## Benchmarks

New scenarios in `bench/scenarios/`, gated by growth curves ([performance](../design/performance.md)):

- `world-explore`: 1 to 64 spectators fly outward at spectator speed. Stressor: new chunks per second. Curve: linear in new chunks.
- `world-join-burst`: 1 to 64 players join at spawn at once. Stressor: players. Curve: sublinear (shared chunks).
- `world-save`: a world with 1,000 to 10,000 changed chunks saves. Curve: linear in chunks.

Unit costs to measure and add to [performance](../design/performance.md): CPU per chunk for each status of `vanilla:overworld`, light per chunk, bytes per chunk packet, save time per chunk. Compare `vanilla:overworld` with the vanilla server's time per chunk on the same machine (the recorder logs it) and report both. Target for terrain, set by the owner: at least 2 times less CPU and memory for each chunk than vanilla on the same machine, aiming for 5 times, and 1 ms of one core a chunk or less as the stretch.

## Crates and layout

New crates, which are a workspace layout change: record them in an ADR.

| Crate | Purpose | Track |
|---|---|---|
| `crates/orewyn-shared/src/world` | The chunk model and the block and biome registries | 0 |
| `crates/orewyn/src/vanilla` | `vanilla:overworld` | B, E |
| `crates/orewyn/src/storage` | `vanilla:anvil` and the region file format | C |
| `crates/orewyn/src/vanilla` | `vanilla:lighting` | D |
| `plugins/example/flat` | `example:flat`, on the SDK | A |
| `crates/orewyn/src/bin/xtask/reference` | `cargo xtask reference-chunks`, `cargo xtask parity` | C |

The kernel's chunk code goes in `crates/orewyn/src/kernel/chunks/`. `orewyn` links the three native foundations.

## Docs and decisions

- Update `docs/design/worlds.md`: the chunk model, the three engine contracts, statuses, tickets, jobs, saving.
- Update `docs/design/performance.md` (unit costs), `docs/design/scopes.md` (pool jobs), `docs/design/parity.md` (reference chunk sets and the skipped load-order chunks).
- Rewrite `docs/guides/worlds.md`: configure a vanilla world, open an existing vanilla world, choose a generator, the view distance, saving.
- New `docs/guides/sdk/generators.md`: write a generator, with `example:flat`. It starts with the preview line.
- Update `docs/glossary.md`: chunk, chunk section (distinct from the region section of the parallel regions milestone), status, ticket, reference chunk.
- Update `README.md` and `docs/README.md`. `crates/<crate>/README.md` for each new crate. `cargo xtask docs` for the config and contracts reference.
- An ADR for each decision. At least: the chunk model and its crate, the neutral block state ID, the three engine contracts and their routing by world, the world config keys and the new default world, pool jobs and the job share, the reference chunk recorder and its sets, the load-order exclusion, the Anvil write order, the four new crates.

## Acceptance criteria

This milestone is done when all of these are true:

- [x] `cargo xtask check` passes, with the parity sample and the new checks. Proof: [every check on main at 70452223](https://github.com/orewyn/orewyn/actions/runs/53218927135): lint and every test, with the recordings required.
- [ ] A vanilla 26.4.1 client joins the default world and sees terrain, biomes and light that match vanilla for the same seed, without structures. The client has joined ([orewyn/fallow#400](https://github.com/orewyn/fallow/issues/400)). Open: the match on the full sets, with the next criterion.
- [ ] The full `terrain`, `features` and `light` parity sets pass, apart from the listed load-order chunks. Open in [orewyn/fallow#401](https://github.com/orewyn/fallow/issues/401), because the generator is now `fallow:world-gen`.
- [x] Orewyn opens a vanilla world unchanged, and vanilla opens an Orewyn world without errors. Proof: `crates/orewyn/tests/it/nether_vanilla_save.rs` and `crates/orewyn/tests/it/reference_worlds.rs`, and [the run below](#vanilla-opens-an-orewyn-world).
- [x] Generation output is the same on 1 and 8 workers. Proof: [1,024 chunks of each dimension with 1 and 8 generation threads](https://github.com/orewyn/fallow/issues/401#issuecomment-8172158637).
- [x] `example:flat` runs as WebAssembly and can replace `vanilla:overworld` in a world by config alone. It is `test:flat` now. Proof: `crates/orewyn/tests/it/plugins/generator.rs`.
- [x] `host:blocks/read` and `orewyn::blocks` work, with a harness test. Proof: `crates/orewyn/tests/it/harness/causes.rs`, whose plugin reads the blocks that it changed.
- [ ] The three benchmark scenarios have curves and pass the gate; unit costs are in the performance doc. Dropped: the scenarios and the gate left for [gauge](https://github.com/orewyn/gauge) ([ADR-2692](../adr/ADR-2692-the-server-benchmarks-live-in-gauge.md)). The unit costs are in [performance](../design/performance.md).
- [x] Docs, ADRs and the glossary are updated as listed. Checked on 2027-01-02: the guides, terms and records are there. Design pages have since been split and merged by topic.

### Vanilla opens an Orewyn world

Run by hand on 2027-01-02. An instance at `f3b664fb` with `fallow:world-gen` at `b3ebde6` and seed 12345 pregenerated 625 chunks around 0, 0 in each of the three dimensions of one save. `cargo xtask reference-chunks --accept-eula --verify <world> --dimension <dimension>` then loaded all 841 stored chunks of each dimension in the vanilla 26.4.1 server, which logged no warning and no error. [The guide](../guides/reference-chunks.md#check-that-vanilla-opens-an-orewyn-world) says how to repeat it.

## How to work and report

Each track works in this order and pushes each step to `main` as conventional commits; each commit passes `cargo xtask check`.

- Track 0: ADRs for the crates and the chunk model. `orewyn-world` with its property tests. The three contracts in WIT. The config keys, the void worlds in tests named explicitly.
- Track A: pool jobs. Tickets and statuses with a native test generator. Chunks to the client and the test client decoder. `example:flat`. Saving schedule. `host:blocks/read`. Swap in B, C and D as each lands. Benchmarks.
- Track B: steps 1 to 8 above, each with unit tests from known vanilla values. The terrain parity check, first on the `noise` status, then each later status.
- Track C: the region file reader. The recorder, writing raw NBT until track 0 lands. The chunk conversion. The writer, `level.dat`, `session.lock`. The vanilla round trip.
- Track D: the propagation rules, then initial light, then the light parity set.
- Track E: the pipeline, then feature types by how many reference blocks they fix, until the `features` set passes.

Ask before you change the scope, the acceptance criteria, the layout above or the default world. If ponytail challenges a requirement, record the challenge in the report and keep the requirement. If a vanilla behaviour cannot be matched (for example a step that vanilla runs in an order Orewyn cannot reproduce), stop that step, report the evidence and propose options.

At the end, each track reports: what works with test results; each acceptance criterion it owns, done or not; each change from this prompt with its reason; problems, failed approaches and open questions; the skills and fingerprints it changed; and its numbers. The last track to finish writes the milestone report.

## Decisions on the planning questions

The owner asked on 2026-12-21 to plan the worlds milestones and to start building them while the agent skills milestone finishes. The planner made these choices; each stands unless the owner changes it.

1. Features (trees, ores, vegetation) are part of this milestone, as track E. The roadmap lists no other place for them, and without them no overworld chunk matches vanilla. Structures stay in the structures milestone.
2. Reference chunks for this milestone are recorded with `generate-structures=false`, so terrain near structures matches without the beardifier. The structures milestone records a third set with structures.
3. The vanilla generator, Anvil and lighting are native foundations, for speed and because pool jobs are native only. The engine contracts are WIT, so a WebAssembly provider works too, and `example:flat` proves it.
4. Players stay spectators, so this milestone needs no movement or collision. The movement milestone changes that.
5. The default world becomes a vanilla overworld. Tests that need a void world say so in their config.
6. The work is split into tracks so that threads can run in parallel. Tracks B and C start before the agent skills milestone is finished, because they touch only new crates and `crates/orewyn/src/bin/xtask/reference`.
