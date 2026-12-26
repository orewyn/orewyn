<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::config

Purpose: parse the TOML config file into typed, validated settings, with vanilla-like defaults. A config with no world table gets the default world `orewyn:world`: `vanilla:overworld`, `vanilla:anvil` at `worlds/world` and `vanilla:lighting`; a world table that the config writes keeps the keys it writes, so an empty one is a void world.

Public API:

- `Config::load(path)`, `Config::from_toml(text)` and `Config::default()`.
- `KEYS`: the documented list of keys, used by `cargo xtask docs`.
- `ConfigError`.
- `import(server, properties)`: a config from a vanilla `server.properties`, for `orewyn import` ([configure](../../../../docs/guides/configure.md#start-from-a-vanilla-server)).

Must not depend on: other orewyn crates, or any Java packet type.

Since 0.0.3: the `[worlds]` table (`WorldSettings`), `scope` and `worlds` in a plugin's table, and `max-copies`, `bus-payload-bytes` and `bus-messages-per-tick` in `[plugin-limits]`.

Since 0.0.4: the `[events]` table (`max-child-depth`, `rank`, `[events.inspector]`) and `band` in a plugin's table.

Since 0.0.5: the `[replay]` table (`record`, `path`, `full-outputs`; `ReplaySettings`). See [the replay guide](../../../../docs/guides/replay.md) and the [config reference](../../../../docs/reference/config.md).

Since 0.6.0 (in part): the `mode` key and the `[cluster]` table (`InstanceMode`, `Cluster`), see [the cluster guide](../../../../docs/guides/clusters.md).

Since 0.0.6: the `[regions]` table (`merge-buffer-sections`, `split-delay-ticks`, `simulation-distance-chunks`), the `[tick]` table (`workers`, `max-call-rounds`; `RegionSettings`) and `[plugins] preset` (`Preset`).

`max-tick-time-ms` is the watchdog's limit ([ADR i0427](../../../../docs/adr/i0427-end-a-process-that-no-longer-ticks.md)).

Since 0.7.0 (in part): the `[metrics]`, `[otlp]` and `[rcon]` tables (`RconSettings`, never printed with its password) and `crash-report-dir`.

Also: the `[log]` table (`LogSettings`, `LogLevel`) and `log-level` in a plugin's table, see [the operations guide](../../../../docs/guides/operations.md#logs).

Since 0.7.3 (in part): `config-version` and the upgrade of an older file (`CONFIG_VERSION`; [ADR i0299](../../../../docs/adr/i0299-version-the-config-schema.md)).
