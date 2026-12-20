# loam-kernel

Purpose: the smallest kernel that 0.0.2 needs. The entity and component store, the 20 TPS tick loop on its own thread, the static queries and write grants, the queues from the edge, and the plugin scheduler. It runs native and WebAssembly plugins through one `PluginInstance` trait.

Public API: `Store`, `Kernel`, `KernelParts`, `KernelConfig`, `KernelStats`, `PluginSlot`, `PluginInstance`, `TickInput`, `TickOutput`, `SharedHandles`, `matching_rows`, `pack_column`, `Registry` (re-exported from `loam-contracts`).

Notes: the kernel thread is the only writer of the store and of the handle table. Benchmark: `cargo bench -p loam-kernel` (column packing at 1, 100 and 10,000 rows).

Must not depend on: `loam-protocol`, `loam-edge`, Wasmtime.

Since 0.0.3: worlds. Each world is a partition of the store (a membership list), with `Worlds` as the directory and request queue that plugins reach, world-scope plugins (`WorldPlugin`, `CopyFactory`) that get a copy in each world where they are enabled, world events, query routing by world, and the message bus ([ADR 0034](../../docs/adr/0034-worlds-as-store-partitions.md), [ADR 0038](../../docs/adr/0038-the-message-bus-order.md)). New API: `Worlds`, `WorldLimits`, `WorldPlugin`, `CopyFactory`, `ScopeContext`, `WorldEvent`, `BusMessage`.

Since 0.0.4: the event pipeline. `events::Catalog`, the typestate `Event<S>`, `Chain` (children depth-first, react generations), the pure merge rules in `events::merge`, `resolve`, the `Inspector`, `EventSettings` and the `Driver` trait that separates the state machine from the plugin calls. The server list, login and join run through it ([ADR 0044](../../docs/adr/0044-typestate-events.md)). Decide, apply and react are separate plugin calls.

Since 0.0.5: `KernelStats::take_tick_ns` returns the duration of each tick since the last call (one clock read for each tick; it feeds `loam-server --metrics-out`, [ADR 0062](../../docs/adr/0062-metrics-feature-and-counting-allocator.md)). `KernelStats` is in its own module. The `replay` module records what each tick drained from the edge and a stable-hash digest of what it sent back (`KernelParts::recording`, `Recorder`, `RecordingRequest`, `MemorySink`), reads and writes the `LOAMRPL1` file (`read`, `TickRecord`, `Header`) and runs a kernel with no thread (`Stepper`). `replay::clock::now` is the one place that reads the clock; a per-crate `clippy.toml` rejects `Instant::now`, `SystemTime::now` and unseeded hashers everywhere else ([ADR 0059](../../docs/adr/0059-the-replay-boundary-at-the-kernels-input.md), [ADR 0060](../../docs/adr/0060-the-replay-file-format.md), [guide](../../docs/guides/replay.md)).
