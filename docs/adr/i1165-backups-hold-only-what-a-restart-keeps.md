# i1165. Backups hold only what a restart keeps

Status: accepted

## Context

Backups hold the worlds of the config, the saved worlds of plugins, the SQLite plugin database and the storage of a service instance (ADRs [i1052](i1052-backups-copy-the-world-folders.md), [i1072](i1072-backups-hold-plugin-worlds-and-the-sqlite-database.md), [i1127](i1127-the-service-instance-backs-up-its-storage.md), [i1159](i1159-a-backup-pins-the-other-files.md)). Two things were still open in [#286](https://github.com/orewyn/orewyn/issues/286) ([#1165](https://github.com/orewyn/orewyn/issues/1165)): the memory of plugins, which the [milestone prompt](../milestones/operations.md) asked for as "plugin state", and the worlds of storage plugins.

- What a `save` hook returns is kept in memory, for a reload and a trap ([ADR 0079](0079-periodic-saves-for-trap-recovery.md)). A normal stop loses it, as it loses timers and the components that are not on a saved entity.
- No world can use a storage plugin yet. `orewyn:world-storage/api` exists, but the instance binds only the storages that are linked into it, and refuses to start when a world names another. All of those keep their worlds in files at `path`, which a backup copies.

## Decision

- A backup holds what a restart of the instance keeps, and nothing else. The memory of plugins is not in it.
- State that must last belongs in the [data stored on an owner](i0800-data-that-plugins-store.md) (an item, a block, a chunk, a player, an entity or a world), in a component of a saved entity, or in the plugin database.
- `orewyn:world-storage/api` gets no backup call before it freezes ([#298](https://github.com/orewyn/orewyn/issues/298)). [#1169](https://github.com/orewyn/orewyn/issues/1169) asks whether worlds get storage plugins at all; if they do, it decides how such a world is backed up.

## Alternatives

- **Write what the `save` hooks return into the backup.** A restore would bring back state that a normal stop drops, so a plugin would meet it only after a restore, the path that is tested least. To keep it over every restart is a feature of its own, with rules for a plugin that changed, was removed or moved to another scope in between.
- **A backup call in the storage contract now.** Nothing could provide or call it, so the freeze would make a guess permanent. A plugin has no files either, because the host links no WASI: what it stores is in the plugin database or on another server, and how it can wait for either in a `load` or `save` is still open. After the freeze a new minor version can add the call, and old plugins keep working.

## Consequences

Nothing is left to build for #286. A plugin author has one rule for a stop, a crash and a restore: memory is gone. MySQL and PostgreSQL databases stay with their own tools, as ADR i1072 decided.
