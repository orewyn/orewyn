# i1414. SQLite values are bounded when it is compiled

Status: accepted

## Context

A database answer may hold 4 MiB, but the host checked that after it copied the row, and SQLite built the value before that: `SELECT zeroblob(999999999)` cost about 1 GB (CWE-789). SQLite's runtime limit is `sqlite3_limit`, which `sqlx` does not offer, and the workspace forbids `unsafe`.

## Decision

- `.cargo/config.toml` compiles the bundled SQLite with `SQLITE_MAX_LENGTH` of 4 MiB, the budget of an answer, and so with that `SQLITE_MAX_SQL_LENGTH`.
- The host counts the length of each text and bytes of a row before it copies any of them, and the driver keeps one row waiting, not 50.
- A progress handler interrupts a SQLite batch at its timeout, and a migration at ten times that.

## Consequences

- Every SQLite of the process has the limit, also the storage of the cluster service, whose values are at most 3 MiB.
- A plugin cannot write a row over 4 MiB on SQLite.
- A build that does not read `.cargo/config.toml`, such as a crate that depends on `orewyn`, keeps SQLite's limit of 1 GB. A test fails if the repository loses the setting.
- The limit is per value. A row of many large values is still built by SQLite and copied by the driver before the host refuses it, and MySQL and PostgreSQL send a whole row whatever its size.
