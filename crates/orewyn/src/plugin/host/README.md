<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::plugin::host

Purpose: the Wasmtime host. It reads packages from the plugin folder, links each plugin copy with only the imports its manifest declares and the config approves, gives each plugin ID its own store with a memory limit, enforces soft and hard deadlines with epochs, and replaces a copy after a trap. It also starts native foundations next to WebAssembly plugins, then starts the kernel.

Public API: `Host::start`, `Host::report` (`LoadReport`), `Host::stats`, `Host::registry`, `Host::shutdown`, `NativeFoundation`, `NativeContext`, `Idle`, `BootError`, `db` (the database of the plugins: `Database`, `Queue`, `Namespace`, `Limits`; [design](../../../../../docs/design/database.md)), `WasmGenerator` (a `WorldGenerator` over the `orewyn:world-gen/api` provider of a plugin; the server binds it when the plugins have loaded, [ADR 0131](../../../../../docs/adr/0131-webassembly-generators-and-the-chunk-model-in-the-sdk.md)).

Notes: a provider call uses `try_lock` and gives `busy` when the plugin is in a call; the trap counter is outside the lock. Only this crate uses Wasmtime ([ADR 0025](../../../../../docs/adr/0025-wasmtime-version.md)). Benchmark: `cargo bench -p orewyn` after `cargo xtask plugins`.

Must not depend on: `orewyn::protocol`, `orewyn::edge`.

Since 0.0.3: the placement of each plugin (`scope`, `worlds`) with its refusals, the copies of world-scope plugins, the router for calls to them, and the host contracts for worlds, player messages and the bus (`host_api`). `Host::start` takes the persistent worlds.

Since 0.0.4: `Host::start` takes `PipelineSettings` and fails with `BootError::Conflicts` when the conflict report has errors. `Host::check_plugins` builds the report without starting (`--check-plugins`). A Decide call may call only read-only contract functions.

Since 0.0.5: `PipelineSettings` has `recording` (a `RecordingRequest`; the host adds the digest of each plugin package to its header), and `Host::headless` loads the plugins and returns a `Headless` with a kernel `Stepper` and the `EdgeLink` that feeds it, for replays. A per-crate `clippy.toml` rejects the wall clock and unseeded hashers ([ADR 0059](../../../../../docs/adr/0059-the-replay-boundary-at-the-kernels-input.md)).

Since 0.0.6: region-scope plugins. A copy is made for each region (`RoutedProvider` routes contract calls by the region of a handle, `outside-region` for a handle of another region), the plugin's merge and split hooks are called through `host:scope/region-hooks` when the component exports them, a call between scopes counts rounds (`tick.max-call-rounds`) and does not charge the callee's time to the caller, and `[plugins] preset = "performance"` moves first-party region-safe foundations to region scope ([ADR 0068](../../../../../docs/adr/0068-queued-calls-run-in-the-documented-order.md), [ADR 0069](../../../../../docs/adr/0069-merge-and-split-hooks.md), [ADR 0075](../../../../../docs/adr/0075-the-performance-preset.md)). `start.rs` starts one WebAssembly plugin.

Since 0.0.7: hot reload. `reload/` holds the watcher thread (`Reloader`), the set checks (`checks.rs`, `schema.rs` for component versions) and the plan builder; `lifecycle.rs`, `copy_state.rs` and `wasm_plugin.rs` call `orewyn:lifecycle` save, restore and migrate; `engine.rs` and `cache.rs` use Wasmtime's compilation cache (`plugins.cache-dir`); `Headless::reload` applies a recorded reload set in a replay. `setup.rs` holds the pieces of the start. Benchmark: `cargo bench -p orewyn --bench reload`. The tick under load (moving players, plugins that watch every move): `cargo bench -p orewyn --bench load` ([ADR 0216](../../../../../docs/adr/0216-events-under-load.md)). See [ADR 0076](../../../../../docs/adr/0076-the-reload-trigger-and-reload-sets.md) to [0084](../../docs/adr/0084-a-reload-is-an-input-of-the-replay.md).

Since the efficiency work of 0.1.0: `clock.rs` runs the epoch clock only during plugin calls ([ADR 0160](../../../../../docs/adr/0160-ticks-cost-what-changed.md)), and `typed/` calls the signatures that contracts use most with static types, in both directions ([ADR i0337](../../../../../docs/adr/i0337-calls-have-static-types.md)).
