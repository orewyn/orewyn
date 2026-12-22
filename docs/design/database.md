# Database

Plugins keep shared data in one database of the cluster: SQLite, MySQL or MariaDB, or PostgreSQL ([ADR 0241](../adr/0241-the-database-is-a-host-service.md)).

## State

- Built: `loam_host::db` (drivers, namespaces, transactions, migrations, one queue for each plugin) and `loam_world::db` (the bytes of a request and a reply).
- Not built yet: the `[database]` table of the config, the `host:database` contract and the SDK calls. No plugin can use the database until they are in.

## Requests

- `?` marks a parameter. `{{name}}` is the plugin's table or index `name`. Both are left alone inside quotes and comments.
- A batch is one transaction. `expect` on a statement rolls the batch back when another number of rows changes, so a transfer between two rows is safe across instances.
- Values are null, bool, integer, real, text and bytes. Cast other column types in the query; MySQL returns `SUM` of integers as a decimal.

## Namespaces

A prefix and a suffix name the tables in the shared schema. A schema of its own is a PostgreSQL schema, a MySQL database, or a SQLite file beside the main one; the host creates it, which needs the right to do so. A prefix is not a boundary of rights.

## Migrations

See [ADR 0242](../adr/0242-plugin-migrations.md). Give a database its own SQL where the common text does not work on it.

## Tests

`cargo test -p loam-host --test databases` runs on SQLite. Set `LOAM_TEST_MYSQL` and `LOAM_TEST_POSTGRES` to the URL of an empty database to run the same scenario there.
