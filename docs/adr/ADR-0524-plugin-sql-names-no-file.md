# ADR-0524. A plugin's SQL names no file

## Context

A plugin reaches no host file, but on SQLite `ATTACH` and `VACUUM INTO` name any file the instance user can reach, and `PRAGMA` changes how files are written. SQLite's authorizer is out of reach: `sqlx` does not offer it and the workspace forbids `unsafe`.

## Decision

- On SQLite, the host refuses, before it runs, a statement or migration that holds `ATTACH`, `DETACH`, `VACUUM`, `PRAGMA` or `load_extension` outside quotes and comments (`orewyn::plugin::host::db`, module `guard`).
- The guard reads the text as SQLite's tokenizer does, after the same trim as `sqlx`. It refuses what it cannot read alike: a NUL, and `$`, `@`, `:` and `#` variables. `?` is the only parameter.
- Extension loading stays off.
- MySQL and PostgreSQL text is not read. The database user is not to have the right that their file statements need.

## Consequences

- A table or column named `attach`, `detach`, `vacuum` or `pragma` must be quoted.
- A plugin cannot set a pragma. Table-valued functions such as `pragma_table_info` work and can tell a plugin the path of its own database file.
- A SQLite release with another statement that names a file needs a new word in the list.
