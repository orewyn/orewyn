# loam-kernel

Purpose: the smallest kernel that 0.0.2 needs. The entity and component store, the 20 TPS tick loop on its own thread, the static queries and write grants, the queues from the edge, and the plugin scheduler. It runs native and WebAssembly plugins through one `PluginInstance` trait.

Public API: `Store`, `Kernel`, `KernelParts`, `KernelConfig`, `KernelStats`, `PluginSlot`, `PluginInstance`, `TickInput`, `TickOutput`, `SharedHandles`, `matching_rows`, `pack_column`, `Registry` (re-exported from `loam-contracts`).

Notes: the kernel thread is the only writer of the store and of the handle table. Benchmark: `cargo bench -p loam-kernel` (column packing at 1, 100 and 10,000 rows).

Must not depend on: `loam-protocol`, `loam-edge`, Wasmtime.
