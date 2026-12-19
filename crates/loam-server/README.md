# loam-server

Purpose: the Loam binary. Loads the config, starts the listener, spawns one task per connection, and shuts down gracefully on SIGINT and SIGTERM.

Public API (library part, for integration tests): `Server::start(config)` returns a handle with the bound address and `shutdown()`.

Integration tests live in `tests/`. Each starts a server in-process on a free port.

Must not depend on: Java packet types directly. It talks to `loam-edge`.
