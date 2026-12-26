# ADR-0626. Cluster databases are not for other users

## Context

`service.db` and `outbox.db` hold player data, operators and bans, and followed the umask. The warning of [ADR-0535](ADR-0535-owner-only-config-and-logs.md) did not look at them or at the cluster keys.

## Decision

- On Unix, a `service.path` or `cluster.outbox` file that orewyn creates has mode 0600, and SQLite gives its WAL files the same mode. orewyn does not change the mode of an existing file.
- A start also warns when the "others" read bit is set on the cluster key of the instance, on a `ca.key` beside it, or on its cluster database.

## Consequences

A tool that runs as another user needs a changed mode to read a database; an admin can widen it, and the mode stays. A database that a restore puts back keeps the mode of the backup copy, and only the warning covers it. Windows is not covered.
