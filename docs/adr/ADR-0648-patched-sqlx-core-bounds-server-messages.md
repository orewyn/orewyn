# ADR-0648. A patched sqlx-core bounds what a database server sends

## Context

The last limit left by [ADR-0644](ADR-0644-the-host-kills-abandoned-mysql-connections.md): the `sqlx` drivers for MySQL, MariaDB and PostgreSQL read a whole message before the host sees its size, so approved plugin SQL such as `SELECT repeat('x', 500000000)` costs the host that much memory. Neither server nor driver has a setting for it (CWE-789, CWE-400).

## Decision

`vendor/sqlx-core` holds sqlx-core with one change, applied by `[patch.crates-io]`: a message over 5 MiB is refused before memory is reserved for it, and the connection is not used again. 5 MiB holds the 4 MiB of values of one answer and the bytes that frame them.

## Consequences

- An update of sqlx copies the new sqlx-core and applies the change again ([how](../../vendor/sqlx-core/PATCH.md)). The `database_messages` tests fail without it.
- The coding standards do not check `vendor/`: the code there stays as its authors wrote it.
- `cargo deny` does not match advisories to a copied crate, so read the advisories of sqlx when you update it.
- The limit is one number for every connection, not a setting.
- Another driver that reads a row in parts was the other way; it means a second database layer for two of the three databases.
- A crate published to crates.io does not carry a patch. The orewyn crates are not published.
