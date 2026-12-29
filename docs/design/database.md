# Database

Plugins keep shared data in one database of the cluster: SQLite, MySQL or MariaDB, or PostgreSQL ([ADR-0171](../adr/ADR-0171-the-database-is-a-host-service.md)).

## State

Built: the drivers, namespaces and migrations (the crate `orewyn-database`, which `orewyn` re-exports as `orewyn::plugin::host::db`), the bytes of requests and replies (`orewyn_shared::world::db`), the `[database]` config, the `host:database` contract and the SDK calls. Set up and use: [database guide](../guides/database.md).

A reply reaches the copy that asked as a message from `host:database`, in the inbox of the message bus. The kernel records it as an input, so a replay needs no database; a replayed request gets its number and runs nothing.

## Requests

- `?` marks a parameter. `{{name}}` is the plugin's table or index `name`. Both are left alone inside quotes and comments.
- SQLite text that could reach another file is refused ([ADR-0524](../adr/ADR-0524-plugin-sql-names-no-file.md)).
- A batch ends at its timeout, a migration at ten times that. On SQLite the host interrupts it, on PostgreSQL the server does, and on MySQL and MariaDB the host kills the connection from another one ([ADR-0644](../adr/ADR-0644-the-host-kills-abandoned-mysql-connections.md)).
- On SQLite no text, bytes or stored row is over 4 MiB, read or written ([ADR-0525](../adr/ADR-0525-sqlite-values-are-bounded-when-it-is-compiled.md)), and no table or result has over 64 columns ([ADR-0643](../adr/ADR-0643-sqlite-rows-have-at-most-64-columns.md)).
- The MySQL and PostgreSQL drivers connect through a relay in the host, which bounds what a server sends ([ADR-2701](../adr/ADR-2701-a-relay-bounds-what-a-database-server-sends.md)).
- A batch is one transaction. `expect` on a statement rolls the batch back when another number of rows changes, so a transfer between two rows is safe across instances.
- Values are null, bool, integer, real, text and bytes. Cast other column types in the query; MySQL returns `SUM` of integers as a decimal.

## Namespaces

A prefix and a suffix name the tables in the shared schema. A schema of its own is a PostgreSQL schema, a MySQL database, or a SQLite file beside the main one; the host creates it, which needs the right to do so. A prefix is not a boundary of rights. Only the config sets a schema ([ADR-0624](../adr/ADR-0624-only-the-config-sets-a-schema.md)).

## Migrations

See [ADR-0172](../adr/ADR-0172-plugin-migrations.md). Give a database its own SQL where the common text does not work on it.

## Tests

`cargo test -p orewyn-database --test it databases` runs on SQLite. Set `OREWYN_TEST_MYSQL` and `OREWYN_TEST_POSTGRES` to the URL of an empty database to run the same scenario there.
