# ADR-2701. A relay bounds what a database server sends

## Context

The `sqlx` drivers for MySQL, MariaDB and PostgreSQL reserve memory for a whole message before the host sees its size, and have no setting for it. Approved plugin SQL such as `SELECT repeat('x', 500000000)` costs the host that much memory (CWE-789, CWE-400). [ADR-0648](ADR-0648-patched-sqlx-core-bounds-server-messages.md) answered with a patched copy of sqlx-core, which has to be patched again for each version and which `cargo deny` does not check.

## Decision

- orewyn uses sqlx from crates.io. No copy of a dependency is in the repository. This replaces ADR-0648.
- The drivers connect to a Unix socket of the host. A relay behind it connects to the server and passes the bytes on, within a limit. Over the limit it closes the connection.
- PostgreSQL: the relay reads the length in front of each message and refuses one over 5 MiB before the driver sees the length. It does the TLS with the server itself, with the TLS code of the driver and the modes and certificates of the URL.
- MySQL and MariaDB: the server may send 6 MiB before the driver sends again. TLS stays between the driver and the server, because the login differs without it, so the relay counts bytes and reads none.
- The admin chooses the database server, and it is trusted not to attack the host. The limit is for SQL of a plugin that asks a normal server for too much.
- The socket is in a directory that only the user of the instance may enter.

## Consequences

- MySQL and MariaDB: the driver reserves up to 16 MiB, the longest packet of the protocol, for a message that is then refused. All rows of one statement or migration count together. A hostile server can make a TLS client send, which starts the count again, so the driver itself stops at 1 GiB. This is accepted, as the server is trusted.
- Between the driver and the relay, PostgreSQL data is not encrypted. It stays in the host.
- Each request passes two more sockets.
- The temporary directory must be writable.
- `sqlx-core` is a direct dependency for its TLS. Its API can change with any version, so an update of sqlx can need a change in the relay.
- Without Unix sockets, which is a build for development on Windows, the drivers connect directly and nothing bounds a message.
