# ADR-0643. SQLite rows have at most 64 columns

## Context

SQLite builds every value of a row, and `sqlx` copies every one, before the host counts the row against its budget. Each value is at most 4 MiB ([ADR-0525](ADR-0525-sqlite-values-are-bounded-when-it-is-compiled.md)), but SQLite allows 2,000 columns. Its limits at run time are out of reach: `sqlx` does not offer them and the workspace forbids `unsafe`.

## Decision

`.cargo/config.toml` compiles the bundled SQLite with `SQLITE_MAX_COLUMN` of 64.

## Consequences

- One row costs the host at most 256 MiB in SQLite and as much again in the driver's copy, not the 4 MiB of an answer.
- A plugin's table, index, result, `INSERT` or `UPDATE` cannot have more than 64 columns on SQLite. A database with a wider table no longer opens.
- A build that does not read `.cargo/config.toml` keeps SQLite's limit of 2,000.
- `PRAGMA hard_heap_limit` is not used: it is one limit for every database of the process, and `sqlx` panics when a copy fails under it.
