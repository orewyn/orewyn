# loam-kernel

Purpose: the smallest kernel that 0.0.2 needs. The entity and component store, the 20 TPS tick loop on its own thread, the static queries and write grants, the queues from the edge, and the plugin scheduler. It runs native and WebAssembly plugins through one `PluginInstance` trait.

Public API: `Store`, `Kernel`, `KernelParts`, `KernelConfig`, `KernelStats`, `PluginSlot`, `PluginInstance`, `TickInput`, `TickOutput`, `SharedHandles`, `matching_rows`, `pack_column`, `Registry` (re-exported from `loam-contracts`).

Notes: the kernel thread is the only writer of the store and of the handle table. Benchmark: `cargo bench -p loam-kernel` (column packing at 1, 100 and 10,000 rows).

Must not depend on: `loam-protocol`, `loam-edge`, Wasmtime.

Since 0.0.3: worlds. Each world is a partition of the store (a membership list), with `Worlds` as the directory and request queue that plugins reach, world-scope plugins (`WorldPlugin`, `CopyFactory`) that get a copy in each world where they are enabled, world events, query routing by world, and the message bus ([ADR 0034](../../docs/adr/0034-worlds-as-store-partitions.md), [ADR 0038](../../docs/adr/0038-the-message-bus-order.md)). New API: `Worlds`, `WorldLimits`, `WorldPlugin`, `CopyFactory`, `ScopeContext`, `WorldEvent`, `BusMessage`.

Since 0.0.4: the event pipeline. `events::Catalog`, the typestate `Event<S>`, `Chain` (children depth-first, react generations), the pure merge rules in `events::merge`, `resolve`, the `Inspector`, `EventSettings` and the `Driver` trait that separates the state machine from the plugin calls. The server list, login and join run through it ([ADR 0044](../../docs/adr/0044-typestate-events.md)). Decide, apply and react are separate plugin calls.

`KernelStats::players` is the number of players after the last tick.

Since 0.0.5: `KernelStats::take_tick_ns` returns the duration of each tick since the last call (one clock read for each tick; it feeds `loam-server --metrics-out`, [ADR 0062](../../docs/adr/0062-metrics-feature-and-counting-allocator.md)). `KernelStats` is in its own module. The `replay` module records what each tick drained from the edge and a stable-hash digest of what it sent back (`KernelParts::recording`, `Recorder`, `RecordingRequest`, `MemorySink`), reads and writes the `LOAMRPL1` file (`read`, `TickRecord`, `Header`) and runs a kernel with no thread (`Stepper`). `replay::clock::now` is the one place that reads the clock; a per-crate `clippy.toml` rejects `Instant::now`, `SystemTime::now` and unseeded hashers everywhere else ([ADR 0059](../../docs/adr/0059-the-replay-boundary-at-the-kernels-input.md), [ADR 0060](../../docs/adr/0060-the-replay-file-format.md), [guide](../../docs/guides/replay.md)).

Since 0.0.6: regions. `region` holds the pure region map (`WorldMap::update` gives `Change::{Opened, Closed, Merged, Split}`; sections, footprints, keys, merge and split rules; [ADR 0064](../../docs/adr/0064-sections-and-footprints.md), [ADR 0065](../../docs/adr/0065-region-merge-split-and-keys.md)). `partition::Partitions` keeps the position and the region of each player and the membership of each region ([ADR 0072](../../docs/adr/0072-regions-are-partitions-by-membership.md)). Each tick starts with a prepare step (presence, moves, the region map, region copies and their hooks). `Pool` runs the lanes of a phase on a work-stealing pool, or on the tick thread with one worker ([ADR 0066](../../docs/adr/0066-the-pool-crate.md), [ADR 0067](../../docs/adr/0067-the-single-worker-path.md), [ADR 0073](../../docs/adr/0073-lanes-and-snapshot-phases.md)). `WorldPlugin::at_region` makes a plugin a region-scope one; `ScopeContext::region`, `BusMessage::from_region`, `Worlds::bus_send_region` and `Sender` carry the region key; `Hook` and `PluginInstance::hook` are the merge and split hooks ([ADR 0069](../../docs/adr/0069-merge-and-split-hooks.md)). `spawn_thread` is the one place that starts a thread. `KernelConfig` has the region and worker settings.

`KernelStats::pace` lets a test harness mark the end of each tick, hold the loop between two ticks and gate a tick on a reload set ([ADR 0134](../../docs/adr/0134-the-harness-files-observations-by-tick.md)).

Since 0.0.7: `reload` applies a reload set between two ticks (`ReloadPlan`, `Change::{Replace, Add, Rescope, Remove}`, `ReloadRequest`): it saves and restores copies with `PluginInstance::{save_state, prepare, commit, restore_state, migrate}`, migrates components on copies of the columns (`Store::replace_array`), routes saved state on a scope change (`reload::route`, pure) and swaps or rolls back within `KernelConfig::reload_budget`. `periodic_saves` saves every `save_interval` ticks for trap recovery. The tick record has `reload` ([ADR 0084](../../docs/adr/0084-a-reload-is-an-input-of-the-replay.md)).

Since 0.1.0: `chunks`, the chunk loading of a world (`WorldChunks`, `Providers`, `Settings`, `ChunkWorld`): tickets, statuses, pool jobs, saving and unloading, and the stream of chunks to each client ([ADR 0115](../../docs/adr/0115-chunk-loading-tickets-and-pool-jobs.md), [ADR 0117](../../docs/adr/0117-chunks-to-the-client.md)). `KernelParts::chunk_worlds` lists the worlds that load chunks.

Since 0.2.2: inventories, containers, crafting and furnaces (`inventory/`), `give` and `clear` ([ADR 0219](../../docs/adr/0219-the-instance-owns-every-inventory.md)).

Since 0.2.0: movement validation in worlds with physics ([ADR 0199](../../docs/adr/0199-movement-validation-behind-the-movement-event.md)), player visibility and game modes ([ADR 0200](../../docs/adr/0200-player-visibility-and-game-modes.md)) and saving players through `PlayerStore` ([ADR 0201](../../docs/adr/0201-player-data-in-the-vanilla-format.md)).

Since the efficiency work of 0.1.0: a tick looks at what changed ([ADR 0160](../../docs/adr/0160-ticks-cost-what-changed.md)). `chunks/tickets.rs` counts the viewers of each chunk and queues chunks with work, `WorldChunks::tick` reports the chunks that became ready or unloaded, `Pool::map_paced` keeps small phases on the tick thread, and the `Inspector` keeps typed records and makes JSON only for its readers.
