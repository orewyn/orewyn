# loam-kernel

Purpose: the smallest kernel that 0.0.2 needs. The entity and component store, the 20 TPS tick loop on its own thread, the data-access queries and write grants, the event queue from the edge, and the plugin scheduler. It runs native and WebAssembly plugins through one `PluginInstance` trait.

Public API: `Store`, `Kernel`, `PluginInstance`, `TickInput`, `TickOutput`, `Registry` (re-exported from `loam-contracts`).

Must not depend on: `loam-protocol`, `loam-edge`, Wasmtime.
