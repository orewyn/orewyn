# ADR-0525. SQLite values are bounded when it is compiled

## Context

The host checks the 4 MiB budget of a database answer only after SQLite has built the value. SQLite's runtime limit is out of reach: `sqlx` does not offer it and the workspace forbids `unsafe`.

## Decision

- `.cargo/config.toml` compiles the bundled SQLite with `SQLITE_MAX_LENGTH` of 4 MiB, and so with that `SQLITE_MAX_SQL_LENGTH`.
- The host counts the length of each text and bytes of a row before it copies any of them, and the driver keeps one row waiting.
- A progress handler interrupts a SQLite batch at its timeout, and a migration at ten times that.

## Consequences

- Every SQLite of the process has the limit, also the storage of the cluster service, whose values are at most 3 MiB.
- A plugin cannot write a row over 4 MiB on SQLite.
- A build that does not read `.cargo/config.toml`, such as a crate that depends on `orewyn`, keeps SQLite's limit of 1 GB.
- The limit is per value. A row of many large values is still built and copied before the host refuses it, and MySQL and PostgreSQL send a whole row whatever its size.
