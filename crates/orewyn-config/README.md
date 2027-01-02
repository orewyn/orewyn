<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-config

Purpose: parse the TOML config file into typed, validated settings, with vanilla-like defaults. A config with no world table gets the default world `orewyn:world`: `orewyn:flat`, `vanilla:anvil` at `worlds/world` and `vanilla:lighting`; a world table that the config writes keeps the keys it writes, so an empty one is a void world.

`orewyn` re-exports the crate, so `orewyn::config` stays.

Public API:

- `Config::load(path)`, `Config::from_toml(text)` and `Config::default()`.
- `KEYS`: the documented list of keys, used by `cargo xtask docs`.
- `ConfigError`.
- `ChatSigning`: the values of `chat-signing`, in `Config::chat_signing`.
- `Config::load_beside(path, properties)` and `Config::load_or_create_beside`: the config file over a `server.properties`, which the binary uses at each start ([ADR-2818](../../docs/adr/ADR-2818-the-config-wins-over-server-properties.md)). `ServerProperties` names what was applied, hidden and left out, and `Config::from_toml_over` joins it again at a reload.
- `import(server, properties)`: a config from a vanilla `server.properties`, for `orewyn import` ([configure](../../docs/guides/configure.md#start-from-a-vanilla-server)).

Must not depend on: `orewyn`, or any crate of the workspace but `orewyn-model` and `orewyn-shared`.

The `[worlds]` table (`WorldSettings`).

The `[events]` table (`max-child-depth`, `rank`, `[events.inspector]`) and `band` in a plugin's table.

The `[replay]` table (`record`, `path`, `full-outputs`; `ReplaySettings`). See [the replay guide](../../docs/guides/replay.md) and the [config reference](../../docs/reference/config.md).

The `mode` key and the `[cluster]` table (`InstanceMode`, `Cluster`), see [the cluster guide](../../docs/guides/clusters.md).

The `[regions]` table (`simulation-distance-chunks`) and the `[tick]` table (`workers`; `RegionSettings`).

`max-tick-time-ms` is the watchdog's limit ([ADR-0330](../../docs/adr/ADR-0330-end-a-process-that-no-longer-ticks.md)).

The `[health]`, `[metrics]`, `[otlp]` and `[rcon]` tables (`RconSettings`, never printed with its password) and `crash-report-dir`.

Also: the `[log]` table (`LogSettings`, `LogLevel`) and `log-level` in a plugin's table, see [the operations guide](../../docs/guides/operations.md#logs).

`config-version` and the files of earlier builds (`CONFIG_VERSION`; [ADR-3561](../../docs/adr/ADR-3561-the-config-version-stays-0-before-release.md)).
