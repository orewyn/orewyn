# 0219. Migrations of plugin tables

Status: accepted

## Context

A plugin changes its tables between versions. Several instances start against one database, at different versions during a rolling update.

## Decision

- A plugin holds its migrations in its code: a version, a name and SQL. It sends all of them; the host applies the new ones in version order.
- A lock of the database makes one instance migrate at a time: `pg_advisory_lock`, `GET_LOCK`, or SQLite's write transaction.
- A history table in the plugin's namespace keeps the checksum of each applied migration.
- The host refuses to run on: an edited migration, a version older than the newest applied, a history newer than the plugin, and a half-applied migration (MySQL commits schema changes at once).
- After a refused migration, every later request of the plugin fails with the same reason.

## Consequences

- An older instance that restarts during a rolling update is refused once a newer one has migrated. Stop or update all instances that use a plugin together when it adds a migration.
- A failed MySQL migration needs a repair by hand.
