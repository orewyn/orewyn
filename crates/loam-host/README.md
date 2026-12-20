# loam-host

Purpose: the Wasmtime host. It reads packages from the plugin folder, links each plugin copy with only the imports its manifest declares and the config approves, gives each plugin ID its own store with a memory limit, enforces soft and hard deadlines with epochs, and replaces a copy after a trap. It also starts native foundations next to WebAssembly plugins, then starts the kernel.

Public API: `Host::start`, `Host::report` (`LoadReport`), `Host::stats`, `Host::registry`, `Host::shutdown`, `NativeFoundation`, `NativeContext`, `Idle`, `BootError`.

Notes: a provider call uses `try_lock` and gives `busy` when the plugin is in a call; the trap counter is outside the lock. Only this crate uses Wasmtime ([ADR 0025](../../docs/adr/0025-wasmtime-version.md)). Benchmark: `cargo bench -p loam-host` after `cargo xtask plugins`.

Must not depend on: `loam-protocol`, `loam-edge`.

Since 0.0.3: the placement of each plugin (`scope`, `worlds`) with its refusals, the copies of world-scope plugins, the router for calls to them, and the host contracts for worlds, player messages and the bus (`host_api`). `Host::start` takes the persistent worlds.

Since 0.0.4: `Host::start` takes `PipelineSettings` and fails with `BootError::Conflicts` when the conflict report has errors. `Host::check_plugins` builds the report without starting (`--check-plugins`). A Decide call may call only read-only contract functions.

Since 0.0.5: `PipelineSettings` has `recording` (a `RecordingRequest`; the host adds the digest of each plugin package to its header), and `Host::headless` loads the plugins and returns a `Headless` with a kernel `Stepper` and the `EdgeLink` that feeds it, for replays. A per-crate `clippy.toml` rejects the wall clock and unseeded hashers ([ADR 0059](../../docs/adr/0059-the-replay-boundary-at-the-kernels-input.md)).

Since 0.0.6: region-scope plugins. A copy is made for each region (`RoutedProvider` routes contract calls by the region of a handle, `outside-region` for a handle of another region), the plugin's merge and split hooks are called through `host:scope/region-hooks` when the component exports them, a call between scopes counts rounds (`tick.max-call-rounds`) and does not charge the callee's time to the caller, and `[plugins] preset = "performance"` moves first-party region-safe foundations to region scope ([ADR 0068](../../docs/adr/0068-queued-calls-run-in-the-documented-order.md), [ADR 0069](../../docs/adr/0069-merge-and-split-hooks.md), [ADR 0075](../../docs/adr/0075-the-performance-preset.md)). `start.rs` starts one WebAssembly plugin.
