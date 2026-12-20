# loam-server

Purpose: the Loam binary. Loads the config, starts the listener, spawns one task per connection, and shuts down gracefully on SIGINT and SIGTERM.

Public API (library part, for integration tests): `Instance::start(&config)` binds and starts accepting; `local_addr()` gives the bound address and `shutdown()` ends every connection and waits for them, up to 10 seconds.

Integration tests live in `tests/`. Each starts an instance in-process on a free port.

Must not depend on: Java packet types directly. It talks to `loam-edge`.

Since 0.0.4: `loam-server --check-plugins` prints the conflict report and exits with 1 if it has errors.
