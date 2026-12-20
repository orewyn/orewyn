# loam-host

Purpose: the Wasmtime host. It reads packages from the plugin folder, links each plugin copy with only the imports its manifest declares and the config approves, gives each plugin ID its own store with a memory limit, enforces soft and hard deadlines with epochs, and replaces a copy after a trap. It also starts native foundations next to WebAssembly plugins, then starts the kernel.

Public API: `Host::start`, `Host::report` (`LoadReport`), `Host::stats`, `Host::registry`, `Host::shutdown`, `NativeFoundation`, `NativeContext`, `Idle`, `BootError`.

Notes: a provider call uses `try_lock` and gives `busy` when the plugin is in a call; the trap counter is outside the lock. Only this crate uses Wasmtime ([ADR 0025](../../docs/adr/0025-wasmtime-version.md)). Benchmark: `cargo bench -p loam-host` after `cargo xtask plugins`.

Must not depend on: `loam-protocol`, `loam-edge`.
