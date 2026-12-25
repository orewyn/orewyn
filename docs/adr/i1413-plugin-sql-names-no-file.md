# i1413. A plugin's SQL names no file

Status: accepted

## Context

A plugin's SQL runs with the rights of the instance. On SQLite, `ATTACH` and `VACUUM INTO` name any file the instance user can reach, and a `PRAGMA` changes how files are written. A plugin reaches no host file ([security](../design/security.md#plugins)). SQLite's authorizer is a C callback that `sqlx` does not offer, and the workspace forbids `unsafe`.

## Decision

- On SQLite, the host refuses the text of a statement or migration that holds `ATTACH`, `DETACH`, `VACUUM`, `PRAGMA` or `load_extension` outside quotes and comments, before it runs (`orewyn::plugin::host::db`, module `guard`). The first four start the only statements of SQLite that can name a file or set how files are written, so the list is closed wherever in the text a word stands.
- The guard reads the text as SQLite's tokenizer does, after the same trim as `sqlx`. It refuses what it cannot read alike: a NUL, and `$`, `@`, `:` and `#` variables. `?` is the only parameter.
- Extension loading stays off, as `sqlx` leaves it.
- MySQL and PostgreSQL text is not read. Their file statements need a right that the database user is not to have ([database guide](../guides/database.md#rights-of-the-database-user)).

## Consequences

- A table or column named `attach`, `detach`, `vacuum` or `pragma` must be quoted.
- A plugin cannot set a pragma. The table-valued functions such as `pragma_table_info` still work; SQLite makes them only for pragmas without side effects. They can tell a plugin the path of its own database file.
- A new SQLite release with another statement that names a file needs a new word in the list.
