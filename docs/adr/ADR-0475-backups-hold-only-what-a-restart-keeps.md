# ADR-0475. Backups hold only what a restart keeps

## Context

What a plugin's `save` hook returns is kept in memory for a reload and a trap ([ADR-0062](ADR-0062-periodic-saves-for-trap-recovery.md)), and a normal stop loses it. Putting it into backups is rejected: a restore would bring back state that a normal stop drops.

## Decision

- A backup holds what a restart of the instance keeps, and nothing else. The memory of plugins is not in it.
- State that must last belongs in the data stored on an owner ([ADR-0424](ADR-0424-data-that-plugins-store.md)), in a component of a saved entity or in the plugin database.

## Consequences

For a stop, a crash and a restore alike, memory is gone. MySQL and PostgreSQL databases are backed up with their own tools ([ADR-0454](ADR-0454-backups-hold-plugin-worlds-and-the-sqlite-database.md)).
