# 0241. The database is a host service

Status: accepted

## Context

Plugins need stored data that several instances share. A plugin opens no sockets and runs under a deadline of milliseconds in the tick, so it can neither speak a database protocol nor wait for a query.

## Decision

- The instance holds one database, SQLite, MySQL (MariaDB) or PostgreSQL, through `sqlx` in `orewyn::plugin::host::db`.
- A plugin sends requests of portable SQL: `?` for parameters and `{{name}}` for its tables. A request is a batch of statements in one transaction; a statement can state how many rows it must change.
- A plugin gets a namespace: a table prefix and suffix, a schema of its own (a MySQL database, a SQLite file), or both.
- Requests of one plugin run one after another, outside the tick. The reply reaches the plugin in a later tick.
- `orewyn_shared::world::db` holds the one encoding of requests and replies, for the SDK (in the guest) and the host ([ADR 0222](0222-fewer-crates.md): a module of each, not a crate).
- `sqlx`'s `Any` driver and its migrator are not used: `Any` hides the column types, and the migrator keeps one history for a whole database.

## Consequences

- One plugin runs on all three databases when its SQL does. DDL differs, so a migration can give each database its own text.
- A namespace separates names, not rights: a plugin's SQL can name another plugin's tables. The admin approves the database permission for a plugin, as for any other.
- Several instances share SQLite only on one machine; SQLite's write-ahead log does not work on a network file system.
