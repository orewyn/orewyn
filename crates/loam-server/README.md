# loam-server

Purpose: the Loam binary. Loads the config, starts the listener, spawns one task per connection, and shuts down gracefully on SIGINT and SIGTERM.

Public API (library part, for integration tests): `Instance::start(&config)` binds and starts accepting; `local_addr()` gives the bound address and `shutdown()` ends every connection and waits for them, up to 10 seconds.

Integration tests live in `tests/`. Each starts an instance in-process on a free port.

Must not depend on: Java packet types directly. It talks to `loam-edge`.

Since 0.0.4: `loam-server --check-plugins` prints the conflict report and exits with 1 if it has errors.

Since 0.0.5: `--metrics-out <file>` writes one JSON line each second (tick durations, counters, tick number). With the `metrics` feature the binary counts packets, bytes and allocations (a counting allocator); the benchmark tool builds it with `--profile bench --features metrics`. In debug builds the environment variable `LOAM_TEST_DOUBLE_STATUS` makes each status answer twice as large, for the gate test.
