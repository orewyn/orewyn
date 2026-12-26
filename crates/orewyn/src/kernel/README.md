<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::kernel

Purpose: the smallest kernel that 0.0.2 needs. The entity and component store, the 20 TPS tick loop on its own thread, the static queries and write grants, the queues from the edge, and the plugin scheduler. It runs native and WebAssembly plugins through one `PluginInstance` trait.

Public API: `Store`, `Kernel`, `KernelParts`, `KernelConfig`, `KernelStats`, `PluginSlot`, `PluginInstance`, `TickInput`, `TickOutput`, `SharedHandles`, `matching_rows`, `pack_column`, `Registry` (re-exported from `orewyn::plugin::contracts`).

Notes: the kernel thread is the only writer of the store and of the handle table; the steps of a world write them through `State::staged`. Benchmark: `cargo bench -p orewyn` (column packing at 1, 100 and 10,000 rows).

Must not depend on: `orewyn::protocol`, `orewyn::edge`, Wasmtime.

Since 0.0.3: worlds. Each world is a partition of the store (a membership list), with `Worlds` as the directory and request queue that plugins reach, world events and query routing by world ([ADR 0034](../../../../docs/adr/0034-worlds-as-store-partitions.md)). A plugin has one slot and serves every world ([ADR i1707](../../../../docs/adr/i1707-plugins-run-on-the-whole-instance.md)). New API: `Worlds`, `WorldLimits`, `WorldEvent`.

Since 0.0.4: the event pipeline. `events::Catalog`, the typestate `Event<S>`, `Chain` (children depth-first, react generations), the pure merge rules in `events::merge`, `resolve`, the `Inspector`, `EventSettings` and the `Driver` trait that separates the state machine from the plugin calls. The server list, login and join run through it ([ADR 0044](../../../../docs/adr/0044-typestate-events.md)). Decide, apply and react are separate plugin calls.

`KernelStats::players` is the number of players after the last tick.

Since 0.0.5: `KernelStats::take_tick_ns` returns the duration of each tick since the last call (one clock read for each tick; it feeds `orewyn --metrics-out`, [ADR 0062](../../../../docs/adr/0062-metrics-feature-and-counting-allocator.md)). `KernelStats` is in its own module. The `replay` module records what each tick drained from the edge and a stable-hash digest of what it sent back (`KernelParts::recording`, `Recorder`, `RecordingRequest`, `MemorySink`), reads and writes the `OREWRPL2` file (`read`, `TickRecord`, `Header`) and runs a kernel with no thread (`Stepper`). `replay::clock::now` is the one place that reads the clock; a per-crate `clippy.toml` rejects `Instant::now`, `SystemTime::now` and unseeded hashers everywhere else ([ADR 0059](../../../../docs/adr/0059-the-replay-boundary-at-the-kernels-input.md), [ADR 0060](../../../../docs/adr/0060-the-replay-file-format.md), [guide](../../../../docs/guides/replay.md)).

`region` holds the footprint, and `Activity`: the position of each player and the active sections of each world, with the circuits that reach into them ([ADR 0064](../../../../docs/adr/0064-sections-and-footprints.md), [ADR i1583](../../../../docs/adr/i1583-the-kernel-keeps-active-sections-not-regions.md)). Each tick starts with a prepare step (presence, moves, the active sections). `Pool` runs the lanes of a phase on a work-stealing pool, or on the tick thread with one worker ([ADR 0066](../../../../docs/adr/0066-the-pool-crate.md), [ADR 0067](../../../../docs/adr/0067-the-single-worker-path.md), [ADR 0073](../../../../docs/adr/0073-lanes-and-snapshot-phases.md)). `spawn_thread` is the one place that starts a thread. `KernelConfig` has the region and worker settings.

`KernelStats::pace` lets a test harness mark the end of each tick, hold the loop between two ticks and gate a tick on a reload set ([ADR 0134](../../../../docs/adr/0134-the-harness-files-observations-by-tick.md)).

`routes` is the table of the loaded plugins: who decides and reacts to each event number, who has queries or claims blocks, and the lane of each. It is built at start and at a reload, so a tick looks only at the plugins with something to do. A query is compiled to component numbers, and a trap raises a signal ([ADR i1584](../../../../docs/adr/i1584-one-table-says-which-plugin-hears-an-event.md)).

Since 0.0.7: `reload` applies a reload set between two ticks (`ReloadPlan`, `Change::{Replace, Add, Restart, Remove}`, `ReloadRequest`): it saves and restores plugins with `PluginInstance::{save_state, prepare, commit, restore_state, migrate}`, migrates components on copies of the columns (`Store::replace_array`) and swaps or rolls back within `KernelConfig::reload_budget`. `periodic_saves` saves every `save_interval` ticks for trap recovery. The tick record has `reload` ([ADR 0084](../../docs/adr/0084-a-reload-is-an-input-of-the-replay.md)).

Since 0.1.0: `chunks`, the chunk loading of a world (`WorldChunks`, `Providers`, `Settings`, `ChunkWorld`): tickets, statuses, generation and lighting beside the ticks, saving and unloading, and the stream of chunks to each client ([ADR 0115](../../../../docs/adr/0115-chunk-loading-tickets-and-pool-jobs.md), [ADR 0117](../../../../docs/adr/0117-chunks-to-the-client.md), [ADR i1505](../../../../docs/adr/i1505-chunks-are-made-beside-the-ticks.md)). `KernelParts::chunk_worlds` lists the worlds that load chunks.

Since 0.2.2: inventories, containers, crafting and furnaces (`inventory/`), `give` and `clear` ([ADR 0246](../../../../docs/adr/0246-the-instance-owns-every-inventory.md)).

Since 0.2.3: `portals`, the travel of players through Nether and end portals between the worlds that `PortalLinks` names ([ADR 0622](../../../../docs/adr/0622-portals-travel-in-the-kernel.md)).

Since 0.2.0: movement validation in worlds with physics ([ADR 0199](../../../../docs/adr/0199-movement-validation-behind-the-movement-event.md)), player visibility and game modes ([ADR 0200](../../../../docs/adr/0200-player-visibility-and-game-modes.md)) and saving players through `PlayerStore` ([ADR 0201](../../../../docs/adr/0201-player-data-in-the-vanilla-format.md)).

Since the efficiency work of 0.1.0: a tick looks at what changed ([ADR 0160](../../../../docs/adr/0160-ticks-cost-what-changed.md)). `chunks/tickets.rs` counts the viewers of each chunk and queues chunks with work, `WorldChunks::tick` reports the chunks that became ready or unloaded, `Pool::map_paced` keeps small phases on the tick thread, and the `Inspector` keeps typed records and makes JSON only for its readers.

Since 0.2.0: mobs compute on the workers. The movement of living entities and the choices of the vanilla mobs run through `Pool::map_paced`: each mob reads the worlds as they stand and writes only itself, and what follows (falls, what a mob does) is applied on the tick thread in order ([ADR i1516](../../../../docs/adr/i1516-mobs-compute-on-the-workers.md)). Code on that path reads chunks by reference and allocates little: threads that allocate wait for each other. A step that stays on the tick thread has a `ponytail:` note that says why.
Since 0.3.2 (in part): `path`, vanilla's walk, swim, fly and climb pathfinding as a batched service: `PathWorld` (how it reads a world; `MapWorld` for tests), `PathRequest`/`Mover`, `find_path`, and `PathService`, which runs requests as pool jobs under a limit of visited nodes per tick, caches results and returns them in entity-ID order ([ADR 0219](../../../../docs/adr/0219-pathfinding-as-a-batched-service.md), [design](../../../../docs/design/ai.md)). The tick runs it for `host:paths` (`paths`, [ADR i0204](../../../../docs/adr/i0204-plugins-ask-for-paths.md)). Benchmark: `cargo bench -p orewyn --bench path`. `sensors` answers `host:sensors`: what each mob of a batch sees, as vanilla's sensors of living entities and players do ([ADR i0637](../../../../docs/adr/i0637-sensors-answer-many-mobs-in-one-call.md)).

`pregen` runs `pregenerate`, which asks `chunks` for an area ahead of its players ([ADR i0431](../../../../docs/adr/i0431-pregeneration.md)).

Since 0.3.1 (in progress): `combat`, the vanilla rules for damage, health, hunger, effects, melee attacks, shields, knockback, falls and experience, as pure functions on plain state ([ADR 0220](../../../../docs/adr/0220-pure-combat-rules.md)). `CombatData::load` reads damage types and enchantment values from `data/vanilla`. `Living::prepare` returns a `PendingHit` whose `DamageStages` an event may change; `Living::apply` applies it. Also `swing`, `sweep_damage`, `FoodData`, `food`, `fall_damage`, `knockback`, `Exposure` (fire, air and cold, tick by tick) and the table harness `combat::harness`. `melee` calls it for hits between players, `environment` reads the blocks around each player and the world border and hurts it the same way ([ADR i0197](../../../../docs/adr/i0197-environment-damage-reads-the-blocks-around-a-player.md)), `death` kills and respawns them ([ADR i0200](../../../../docs/adr/i0200-death-and-respawn.md)), and `hunger` feeds, heals and starves them ([ADR i0198](../../../../docs/adr/i0198-hunger-is-a-kernel-step.md)). Tests: `cargo test -p orewyn --test it combat`.

Also of 0.3.1: `explosion`, the one service for everything that explodes, and primed TNT, which `falling` moves and saves ([ADR i0202](../../../../docs/adr/i0202-explosions.md), [design](../../../../docs/design/worlds.md#explosions-and-tnt)). Tests: `cargo test -p orewyn --test it explosions`.

Since 0.4.0 (in part): the sections of a loaded circuit that reaches a player's footprint are active, so it runs as a whole ([ADR i0236](../../../../docs/adr/i0236-circuit-sections-are-active.md)).

`beacons` ticks beacons and conduits ([ADR i0413](../../../../docs/adr/i0413-beacons-and-conduits-are-sources-of-a-world.md)).

Since 0.3.0: `grid` (`SpatialGrid`: box, radius and nearest queries over entity positions) and `tracking` (`Tracker`, `Tracked`, `Watcher`, `Report`, `EntityKind`: who sees which entity and what changed, with vanilla's ranges and intervals), not yet wired to the tick ([ADR 0218](../../../../docs/adr/0218-spatial-grid-and-tracking.md)). Benchmark: `cargo bench -p orewyn --bench tracking`.

`worlds/view` publishes what plugins read: `Worlds::publish_view` freezes the tables (`worlds/table.rs`) into a view that shares them until they next change ([ADR i1594](../../../../docs/adr/i1594-plugins-read-a-published-view.md)). A table that plugins read is a `Table` and is named in the `tables!` list of `view.rs`; a large one is a persistent map.

Of 0.2.3: `ticks`, the queue of scheduled ticks in vanilla's order and the random tick dispatcher, run for the chunks within the simulation distance ([ADR 0281](../../../../docs/adr/0281-scheduled-and-random-ticks.md)); `falling`, the blocks in the air ([ADR 0630](../../../../docs/adr/0630-falling-blocks.md)); `minecart`, the carts and their rides ([ADR i0633](../../../../docs/adr/i0633-minecarts.md)). `sim::Sim` ticks the blocks of one world on demand, for tests that compare with vanilla tick by tick: `cargo test -p orewyn --test it falling`, with cases in `crates/orewyn/tests/falling`, recorded by `cargo xtask falling-record --accept-eula`.

`Liveness` (in `KernelStats`) is what the kernel thread says about itself: a count of the turns of its loop and whether it panicked or ended. It takes no lock. The watchdog of the binary reads it ([ADR i0427](../../../../docs/adr/i0427-end-a-process-that-no-longer-ticks.md)).

`entities/table.rs` keeps, for each role that a step of the tick asks for, the IDs of the entities that have it, so a step visits only its own ([ADR i1515](../../../../docs/adr/i1515-entities-indexed-by-role.md)). `entities/table/worlds.rs` holds one such table for each world: a step asks for the entities of a world, and only `Entities::move_to` changes the world of one ([ADR i1638](../../../../docs/adr/i1638-a-table-of-entities-for-each-world.md)).

`store/staged.rs` keeps what the steps of each world do to the store and the handle table until the step ends, and gives each world its own entity IDs ([ADR i1646](../../../../docs/adr/i1646-worlds-take-entity-ids-from-a-stock.md)). A step spawns, changes and removes entities through `State::staged`, never through `State::store`.

`split` takes the tables that are keyed by player apart by world and puts them back, the first step to worlds that tick side by side: a `Part` names the worlds, and each table implements `Split` with a pattern that names every field. A debug build does this in every tick ([ADR i1649](../../../../docs/adr/i1649-split-the-state-by-world.md)).

`reads` publishes what plugins read of entities in the next tick. Each map stays, and a tick writes only what the entity table and the store say changed, so an entity that stands still costs nothing; a debug build compares each map with one built from nothing ([ADR i1591](../../../../docs/adr/i1591-publish-what-changed.md)).
