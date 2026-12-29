<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-database

Purpose: the shared database of the plugins, on SQLite, MySQL or PostgreSQL ([ADR-0171](../../docs/adr/ADR-0171-the-database-is-a-host-service.md), [design](../../docs/design/database.md)). `orewyn` re-exports it as `orewyn::plugin::host::db`.

Public API:

- `Database`: one database and its pools. `Database::queue` gives the way in for one plugin, whose requests run one after another.
- `Namespace`: the table prefix and suffix, or the schema, of one plugin.
- `PluginDb`: what the plugins of an instance reach the database through; replies go to the kernel.
- `sqlite_file` and `sqlite_snapshot`: the file of a SQLite database and a copy of it, for a backup.

The SQL and the replies of a server are untrusted input: statements that name a file are refused, and `Limits` bounds the rows, bytes, time and waiting requests.

Only this crate and the store of the cluster services name `sqlx`. That store holds its own tables in a SQLite file and runs none of a plugin's SQL.

`tests/it/databases.rs` runs on MySQL and PostgreSQL when `OREWYN_TEST_MYSQL` and `OREWYN_TEST_POSTGRES` hold the URL of an empty database.
