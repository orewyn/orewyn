<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-kernel

Purpose: the kernel. The entity and component store, the 20 TPS tick loop on its own thread, the static queries and write grants, the queues from the edge, and the plugin scheduler. It runs native and WebAssembly plugins through one `PluginInstance` trait. The kernel reaches a plugin only with a `PluginCall`, which its slot sends and which gets a `PluginAnswer` (`slot/port.rs`, [ADR-0661](../../docs/adr/ADR-0661-a-call-to-a-plugin-is-a-message.md)).

Public API: `Store`, `Kernel`, `KernelParts`, `KernelConfig`, `KernelStats`, `PluginSlot`, `PluginInstance`, `TickInput`, `TickOutput`, `SharedHandles`, `matching_rows`, `pack_column`, `Registry` (re-exported from `orewyn::plugin::contracts`).

Notes: the kernel thread is the only writer of the store and of the handle table; the steps of a world write them through `State::staged`. Benchmarks: `cargo bench -p orewyn` (column packing at 1, 100 and 10,000 rows) and `cargo bench -p orewyn-kernel` ([finding who answers for a block](../../docs/design/performance.md#finding-who-answers-for-a-block)).

`orewyn` re-exports the crate as `orewyn::kernel` (feature `instance`).

Tests: `tests/it/`, with the cases and recordings of hits and food in `tests/vanilla/`. The tests that need a vanilla provider or the item data of the instance are in `crates/orewyn/tests/it/kernel`.

Must not depend on: `orewyn`, `orewyn::protocol`, `orewyn::edge`, Wasmtime, or any crate of the workspace but `orewyn-contracts`, `orewyn-datapack`, `orewyn-model`, `orewyn-shared` and `orewyn-telemetry`.

Worlds. Each world is a partition of the store (a membership list), with `Worlds` as the directory and request queue that plugins reach, world events and query routing by world ([ADR-0031](../../docs/adr/ADR-0031-worlds-as-store-partitions.md)). A plugin has one slot and serves every world ([ADR-0595](../../docs/adr/ADR-0595-plugins-run-on-the-whole-instance.md)). New API: `Worlds`, `WorldLimits`, `WorldEvent`.

The event pipeline. `events::Catalog`, the typestate `Event<S>`, `Chain` (children depth-first, react generations), the pure merge rules in `events::merge`, `resolve`, the `Inspector`, `EventSettings` and the `Driver` trait that separates the state machine from the plugin calls. The server list, login and join run through it ([ADR-0037](../../docs/adr/ADR-0037-typestate-events.md)). Decide, apply and react are separate plugin calls.

`KernelStats::players` is the number of players after the last tick.

`KernelStats::take_tick_ns` returns the duration of each tick since the last call (one clock read for each tick; it feeds `orewyn --metrics-out`, [ADR-0055](../../docs/adr/ADR-0055-metrics-feature-and-counting-allocator.md)). `KernelStats` is in its own module. With the `metrics` feature, `KernelStats::steps` holds the [time of each step of the ticks](../../docs/guides/benchmarks.md#the-steps-of-a-tick); without it nothing is timed ([ADR-2931](../../docs/adr/ADR-2931-steps-are-timed-with-metrics.md)). The `replay` module records what each tick drained from the edge and a stable-hash digest of what it sent back (`KernelParts::recording`, `Recorder`, `RecordingRequest`, `MemorySink`), reads and writes the `OREWRPL4` file (`read`, `TickRecord`, `Header`) and runs a kernel with no thread (`Stepper`). `replay::clock::now` is the one place that reads the clock; `cargo xtask check` rejects `Instant::now`, `SystemTime::now`, unseeded hashers and new threads everywhere else ([ADR-0052](../../docs/adr/ADR-0052-the-replay-boundary-at-the-kernels-input.md), [ADR-0053](../../docs/adr/ADR-0053-the-replay-file-format.md), [guide](../../docs/guides/replay.md)).

`region` holds the footprint, and `Activity`: the position of each player and the active sections of each world, with the circuits that reach into them ([ADR-0056](../../docs/adr/ADR-0056-sections-and-footprints.md), [ADR-0572](../../docs/adr/ADR-0572-the-kernel-keeps-active-sections-not-regions.md)). Each tick starts with a prepare step (presence, moves, the active sections). `Pool` shares the work of a tick between work-stealing workers, or runs it on the tick thread with one worker ([ADR-0057](../../docs/adr/ADR-0057-the-pool-crate.md), [ADR-0058](../../docs/adr/ADR-0058-the-single-worker-path.md)). Plugins run on threads of their own: `slot/lane.rs` is the inbox of a lane, `slot/send.rs` sends every call through it, and the tick waits for a call in step at most `KernelConfig::call_deadline` ([ADR-0790](../../docs/adr/ADR-0790-plugins-run-on-threads-with-inboxes.md)). A phase too small to be worth sharing stays on the tick thread, unless a test sets `KernelConfig::share_small_phases` ([ADR-0617](../../docs/adr/ADR-0617-a-test-shares-small-phases-with-the-workers.md)). `spawn_thread` is the one place that starts a thread. `KernelConfig` has the region and worker settings.

`KernelStats::pace` lets a test harness mark the end of each tick, hold the loop between two ticks and gate a tick on a reload set ([ADR-0105](../../docs/adr/ADR-0105-the-harness-files-observations-by-tick.md)).

`routes` is the table of the loaded plugins: who decides and reacts to each event number, who has queries or claims blocks, and the lane of each. It is built at start and at a reload, so a tick looks only at the plugins with something to do. A query is compiled to component numbers, and a trap raises a signal ([ADR-0573](../../docs/adr/ADR-0573-one-table-says-which-plugin-hears-an-event.md)).

`reload` applies a reload set between two ticks (`ReloadPlan`, `Change::{Replace, Add, Restart, Remove}`, `ReloadRequest`): it saves and restores plugins with `PluginInstance::{save_state, prepare, commit, restore_state, migrate}`, migrates components on copies of the columns (`Store::replace_array`) and swaps or rolls back within `KernelConfig::reload_budget`. `periodic_saves` saves every `save_interval` ticks for trap recovery. The tick record has `reload` ([ADR-0067](../../docs/adr/ADR-0067-reload-in-replay.md)).

`chunks`, the chunk loading of a world (`WorldChunks`, `Providers`, `Settings`, `ChunkWorld`): tickets, statuses, generation and lighting beside the ticks, saving and unloading, and the stream of chunks to each client ([ADR-0092](../../docs/adr/ADR-0092-chunk-loading-tickets-and-pool-jobs.md), [ADR-0093](../../docs/adr/ADR-0093-chunks-to-the-client.md), [ADR-0550](../../docs/adr/ADR-0550-chunks-are-made-beside-the-ticks.md)). `KernelParts::chunk_worlds` lists the worlds that load chunks.

Inventories, containers, crafting and furnaces (`inventory/`), `give` and `clear` ([ADR-0175](../../docs/adr/ADR-0175-the-instance-owns-every-inventory.md)).

`portals`, the travel of players through Nether and end portals between the worlds that `PortalLinks` names ([ADR-0228](../../docs/adr/ADR-0228-portals-travel-in-the-kernel.md)).

Movement validation in worlds with physics ([ADR-0150](../../docs/adr/ADR-0150-movement-validation-behind-the-movement-event.md)), player visibility and game modes ([ADR-0151](../../docs/adr/ADR-0151-player-visibility-and-game-modes.md)) and saving players through `PlayerStore` ([ADR-0152](../../docs/adr/ADR-0152-player-data-in-the-vanilla-format.md)).

A tick looks at what changed ([ADR-0118](../../docs/adr/ADR-0118-ticks-cost-what-changed.md)). `chunks/tickets.rs` counts the viewers of each chunk and queues chunks with work, `WorldChunks::tick` reports the chunks that became ready or unloaded, `Pool::map_paced` keeps small phases on the tick thread, and the `Inspector` keeps typed records and makes JSON only for its readers.

Mobs compute on the workers. The movement of living entities and the choices of the vanilla mobs run through `Pool::map_paced`: each mob reads the worlds as they stand and writes only itself, and what follows (falls, what a mob does) is applied on the tick thread in order ([ADR-0552](../../docs/adr/ADR-0552-mobs-compute-on-the-workers.md)). Code on that path reads chunks by reference and allocates little: threads that allocate wait for each other. A step that stays on the tick thread has a `ponytail:` note that says why.
`path`, vanilla's walk, swim, fly and climb pathfinding as a batched service: `PathWorld` (how it reads a world; `MapWorld` for tests), `PathRequest`/`Mover`, `find_path`, and `PathService`, which runs requests as pool jobs under a limit of visited nodes per tick, caches results and returns them in entity-ID order ([ADR-0165](../../docs/adr/ADR-0165-pathfinding-as-a-batched-service.md), [design](../../docs/design/ai.md)). The tick runs it for `host:paths` (`paths`, [ADR-0272](../../docs/adr/ADR-0272-plugins-ask-for-paths.md)). Benchmark: `cargo bench -p orewyn --bench path`. `sensors` answers `host:sensors`: what each mob of a batch sees, as vanilla's sensors of living entities and players do ([ADR-0397](../../docs/adr/ADR-0397-sensors-answer-many-mobs-in-one-call.md)).

`pregen` runs `pregenerate`, which asks `chunks` for an area ahead of its players ([ADR-0334](../../docs/adr/ADR-0334-pregeneration.md)).

`combat`, the vanilla rules for damage, health, hunger, effects, melee attacks, shields, knockback, falls and experience, as pure functions on plain state ([ADR-0166](../../docs/adr/ADR-0166-pure-combat-rules.md)). `CombatData::load` reads damage types and enchantment values from `data/vanilla`. `Living::prepare` returns a `PendingHit` whose `DamageStages` an event may change; `Living::apply` applies it. Also `swing`, `sweep_damage`, `FoodData`, `food`, `fall_damage`, `knockback`, `Exposure` (fire, air and cold, tick by tick) and the table harness `combat::harness`. `melee` calls it for hits between players, `environment` reads the blocks around each player and the world border and hurts it the same way ([ADR-0267](../../docs/adr/ADR-0267-environment-damage-reads-the-blocks-around-a-player.md)), `death` kills and respawns them ([ADR-0270](../../docs/adr/ADR-0270-death-and-respawn.md)), and `hunger` feeds, heals and starves them ([ADR-0268](../../docs/adr/ADR-0268-hunger-is-a-kernel-step.md)). Tests: `cargo test -p orewyn-kernel --test it combat`.

`explosion`, the one service for everything that explodes, and primed TNT, which `falling` moves and saves ([ADR-0271](../../docs/adr/ADR-0271-explosions.md), [design](../../docs/design/worlds.md#explosions-and-tnt)). Tests: `cargo test -p orewyn --test it explosions`.

The sections of a loaded circuit that reaches a player's footprint are active, so it runs as a whole ([ADR-0281](../../docs/adr/ADR-0281-circuit-sections-are-active.md)). An entity is simulated while its chunk is `full` and in a footprint: each world marks those chunks once before the simulation and keeps the set as chunks come and go ([ADR-1641](../../docs/adr/ADR-1641-simulated-chunks-are-marked-once.md)).

`beacons` ticks beacons and conduits ([ADR-0320](../../docs/adr/ADR-0320-beacons-and-conduits-are-sources-of-a-world.md)).

`grid` (`SpatialGrid`: box, radius and nearest queries over entity positions) and `tracking` (`Tracker`, `Tracked`, `Watcher`, `Report`, `EntityKind`: who sees which entity and what changed, with vanilla's ranges and intervals), run once a tick ([ADR-0164](../../docs/adr/ADR-0164-spatial-grid-and-tracking.md), [ADR-0239](../../docs/adr/ADR-0239-tracking-in-the-tick.md)). A tracker is given only the entities in the columns that one of its watchers may see, so an entity that nobody is near costs nothing ([ADR-1714](../../docs/adr/ADR-1714-a-tick-reads-only-the-entities-near-someone.md)). Benchmark: `cargo bench -p orewyn --bench tracking`.

`worlds/view` publishes what plugins read: `Worlds::publish_view` freezes the tables (`worlds/table.rs`) into a view that shares them until they next change ([ADR-0578](../../docs/adr/ADR-0578-plugins-read-a-published-view.md)). A table that plugins read is a `Table` and is named in the `tables!` list of `view.rs`; a large one is a persistent map.

`ticks`, the queue of scheduled ticks in vanilla's order and the random tick dispatcher, run for the chunks within the simulation distance ([ADR-0188](../../docs/adr/ADR-0188-scheduled-and-random-ticks.md)); `falling`, the blocks in the air ([ADR-0229](../../docs/adr/ADR-0229-falling-blocks.md)); `crowding`, the pushing and cramming of mobs and players ([ADR-0680](../../docs/adr/ADR-0680-mobs-and-players-crowd-in-one-step.md)); `minecart`, the carts and their rides ([ADR-0395](../../docs/adr/ADR-0395-minecarts.md)). `sim::Sim` ticks the blocks of one world on demand, for tests that compare with vanilla tick by tick: `cargo test -p orewyn --test it falling`, with cases in `crates/orewyn/tests/falling`, recorded from vanilla.

`Liveness` (in `KernelStats`) is what the kernel thread says about itself: a count of the turns of its loop and whether it panicked or ended. It takes no lock. The watchdog of the binary reads it ([ADR-0330](../../docs/adr/ADR-0330-end-a-process-that-no-longer-ticks.md)).

`entities/table.rs` keeps, for each role that a step of the tick asks for, the IDs of the entities that have it, so a step visits only its own ([ADR-0551](../../docs/adr/ADR-0551-entities-indexed-by-role.md)). `entities/table/worlds.rs` holds one such table for each world: a step asks for the entities of a world, and only `Entities::move_to` changes the world of one ([ADR-0586](../../docs/adr/ADR-0586-a-table-of-entities-for-each-world.md)).

The same table keeps its entities by section, for `near`: the entities that may touch a box, in ID order. Projectiles, splashes, clouds, hooks, explosions and pistons ask it, and tracking, the blocks that entities touch, the hunt for prey and vibrations ask it by columns of 16 blocks, so what is far away costs them nothing ([ADR-1639](../../docs/adr/ADR-1639-entities-indexed-by-section.md)). Benchmark: `cargo bench -p orewyn --bench entity_boxes`.

`store/staged.rs` keeps what the steps of each world do to the store and the handle table until the step ends, and gives each world its own entity IDs ([ADR-0587](../../docs/adr/ADR-0587-worlds-take-entity-ids-from-a-stock.md)). A step spawns, changes and removes entities through `State::staged`, never through `State::store`.

`split` takes the tables that are keyed by player apart by world and puts them back, the first step to worlds that tick side by side: a `Part` names the worlds, and each table implements `Split` with a pattern that names every field. A debug build does this in every tick ([ADR-0588](../../docs/adr/ADR-0588-split-the-state-by-world.md)).

`reads` publishes what plugins read of entities in the next tick. Each map stays, and a tick writes only what the entity table and the store say changed, so an entity that stands still costs nothing; a debug build compares each map with one built from nothing ([ADR-0576](../../docs/adr/ADR-0576-publish-what-changed.md)).
