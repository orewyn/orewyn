# loam-kernel

Purpose: the smallest kernel that 0.0.2 needs. The entity and component store, the 20 TPS tick loop on its own thread, the static queries and write grants, the queues from the edge, and the plugin scheduler. It runs native and WebAssembly plugins through one `PluginInstance` trait.

Public API: `Store`, `Kernel`, `KernelParts`, `KernelConfig`, `KernelStats`, `PluginSlot`, `PluginInstance`, `TickInput`, `TickOutput`, `SharedHandles`, `matching_rows`, `pack_column`, `Registry` (re-exported from `loam-contracts`).

Notes: the kernel thread is the only writer of the store and of the handle table. Benchmark: `cargo bench -p loam-kernel` (column packing at 1, 100 and 10,000 rows).

Must not depend on: `loam-protocol`, `loam-edge`, Wasmtime.

Since 0.0.3: worlds. Each world is a partition of the store (a membership list), with `Worlds` as the directory and request queue that plugins reach, world-scope plugins (`WorldPlugin`, `CopyFactory`) that get a copy in each world where they are enabled, world events, query routing by world, and the message bus ([ADR 0034](../../docs/adr/0034-worlds-as-store-partitions.md), [ADR 0038](../../docs/adr/0038-the-message-bus-order.md)). New API: `Worlds`, `WorldLimits`, `WorldPlugin`, `CopyFactory`, `ScopeContext`, `WorldEvent`, `BusMessage`.

Since 0.0.4: the event pipeline. `events::Catalog`, the typestate `Event<S>`, `Chain` (children depth-first, react generations), the pure merge rules in `events::merge`, `resolve`, the `Inspector`, `EventSettings` and the `Driver` trait that separates the state machine from the plugin calls. The server list, login and join run through it ([ADR 0044](../../docs/adr/0044-typestate-events.md)). Decide, apply and react are separate plugin calls.
