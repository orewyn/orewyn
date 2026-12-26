<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn

Purpose: the orewyn binary. Loads the config, starts the listener, spawns one task per connection, and shuts down gracefully on SIGINT and SIGTERM.

Public API (library part, for integration tests): `Instance::start(&config)` binds and starts accepting; `local_addr()` gives the bound address and `shutdown()` ends every connection and waits for them, up to 10 seconds.

Integration tests live in `tests/`. Each starts an instance in-process on a free port.

Must not depend on: Java packet types directly. It talks to `orewyn::edge`.

`orewyn --check-plugins` prints the conflict report and exits with 1 if it has errors.

`--metrics-out <file>` writes one JSON line each second (tick durations, counters, tick number). With the `metrics` feature the binary also counts allocations (a counting allocator); the benchmark tool builds it with `--profile bench --features metrics` (the gate with `--profile gate`). `--record <file>` (or `[replay] record = true`) records every tick; `orewyn replay <file> [--config <file>] [--full]` runs a recording again with no network and exits with 1 when a tick differs and 2 when the plugins or config are not the recorded ones (`cargo xtask replay` calls it; [guide](../../docs/guides/replay.md)). The library has `replay::run` and `Instance::start_recorded`. The test harness records each instance in memory and writes `target/replays/<test>.orewynrpl` when a test fails. In debug builds the environment variable `OREWYN_TEST_DOUBLE_STATUS` makes each status answer twice as large, for the gate test.

`orewyn certs <dir> [--proxy <name>]... [--game <name>]... [--service <name>]... [--days <n>]` makes the certificates of a cluster with `orewyn::net::link` ([guide](../../docs/guides/clusters.md)).

`mode = "service"` runs a service instance ([ADR-0299](../../docs/adr/ADR-0299-service-instance-and-its-storage.md)). The library has `Service`, `ServiceStorage`, `open_service_storage`, `Instance::service_linked` and `Instance::outbox`, through which writes reach the service once and in order ([ADR-0300](../../docs/adr/ADR-0300-outbox.md)), and through which a game instance claims and releases a key that one instance at a time holds ([ADR-0457](../../docs/adr/ADR-0457-the-service-hands-a-key-to-one-instance.md)). A game instance with a service keeps its players there ([ADR-0458](../../docs/adr/ADR-0458-a-game-instance-holds-its-players.md)), with their advancements and statistics ([ADR-0459](../../docs/adr/ADR-0459-advancements-and-statistics-in-the-player-file.md)).

The metrics (`[metrics]` and `[otlp]`, [telemetry guide](../../docs/guides/telemetry.md)), RCON (`[rcon]`) and crash reports ([operations guide](../../docs/guides/operations.md)). The library has `Instance::metrics_addr`, `rcon_addr`, `CrashReporter`, and `redact`, the one place that removes secrets and addresses. On a terminal the binary's console is a line editor with history and completion; the library has `Instance::completer` for it.
