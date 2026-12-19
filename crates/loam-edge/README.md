# loam-edge

Purpose: run the Java Edition connection state machine for one connection: handshake, status, login, configuration and play in an empty world.

Public API:

- `serve(connection, context)`: drives one connection to its end and returns why it ended.
- `EdgeContext`: shared, read-only server state (settings, key pair, registry data, counters).

Must not depend on: `loam-server`, `loam-config` (the server maps config into `EdgeSettings`).
