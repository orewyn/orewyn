<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-host

Purpose: the Wasmtime host, which `orewyn` re-exports as `orewyn::plugin::host`. It reads packages from the plugin folder, links each plugin with only the imports its manifest declares and the config approves, gives each plugin ID its own store with a memory limit, enforces the soft and the hang deadline with epochs (the kernel bounds how long a tick waits), and replaces a plugin after a trap. It also starts native plugins next to WebAssembly plugins, then starts the kernel.

Public API: `Host::start`, `Host::report` (`LoadReport`), `Host::stats`, `Host::registry`, `Host::shutdown`, `NativePlugin`, `NativeContext`, `Idle`, `BootError`, `db` (the database of the plugins: `Database`, `Queue`, `Namespace`, `Limits`; [design](../../docs/design/database.md)), `WasmGenerator` (a `WorldGenerator` over the `orewyn:world-gen/api` provider of a plugin; the server binds it when the plugins have loaded, [ADR-0102](../../docs/adr/ADR-0102-webassembly-generators-and-the-chunk-model-in-the-sdk.md)).

Notes: a provider call uses `try_lock` and gives `busy` when the plugin is in a call; the trap counter is outside the lock. Only this crate ships Wasmtime, which `cargo xtask check` holds by manifest ([ADR-0023](../../docs/adr/ADR-0023-wasmtime-version.md)). Benchmark: `cargo bench -p orewyn` after `cargo xtask plugins`.

Public for `orewyn`, which runs the host: `folders::read`, `serve_cluster_call`, `ClusterCall`, `ClusterCalls::channel`, `MAX_CALL_BYTES`, `HostServices::unanswered`, `HostServices::pack_reload`, `HostServices::settings_read`, `PackFiles::{forget, packs}` and `PathData::new`.

Must not depend on: `orewyn::protocol`, `orewyn::edge`, `orewyn::instance`.

The host contracts for worlds and player messages (`host_api`). A plugin runs once and serves every world ([ADR-0595](../../docs/adr/ADR-0595-plugins-run-on-the-whole-instance.md)). `Host::start` takes the persistent worlds.

`Host::start` takes `PipelineSettings` and fails with `BootError::Conflicts` when the conflict report has errors. `Host::check_plugins` builds the report without starting (`--check-plugins`). A Decide call may call only read-only contract functions.

`PipelineSettings` has `recording` (a `RecordingRequest`; the host adds the digest of each plugin package to its header), and `Host::headless` loads the plugins and returns a `Headless` with a kernel `Stepper` and the `EdgeLink` that feeds it, for replays. A per-crate `clippy.toml` rejects the wall clock and unseeded hashers ([ADR-0052](../../docs/adr/ADR-0052-the-replay-boundary-at-the-kernels-input.md)).

`start.rs` starts one WebAssembly plugin.

Hot reload. `reload/` holds the watcher thread (`Reloader`), the set checks (`checks.rs`, `schema.rs` for component versions) and the plan builder; `lifecycle.rs`, `copy_state.rs` and `wasm_plugin.rs` call `orewyn:lifecycle` save, restore and migrate; `engine.rs` and `cache.rs` use Wasmtime's compilation cache (`plugins.cache-dir`); `Headless::reload` applies a recorded reload set in a replay. `setup.rs` holds the pieces of the start. The instance keeps the digest and the manifests of each package and not its bytes: a set that starts a new copy of an unchanged package reads the file again. A replay keeps the bytes that its recording holds. A plugin that is in use and whose package is gone keeps its limits until the next start. Benchmark: `cargo bench -p orewyn --bench reload`. The tick under load (moving players, plugins that watch every move): `cargo bench -p orewyn --bench load` ([ADR-0163](../../docs/adr/ADR-0163-events-under-load.md)). See [ADR-0061](../../docs/adr/ADR-0061-the-reload-trigger-and-reload-sets.md) to [ADR-0067](../../docs/adr/ADR-0067-reload-in-replay.md).

`clock.rs` runs the epoch clock only during plugin calls ([ADR-0118](../../docs/adr/ADR-0118-ticks-cost-what-changed.md)), and `typed/` calls the signatures that contracts use most with static types, in both directions ([ADR-0313](../../docs/adr/ADR-0313-calls-have-static-types.md)).
