# i1127. The service instance backs up its storage

Status: accepted

## Context

The [service instance](i0274-service-instance-and-its-storage.md) holds the only copy of what a cluster shares, and backups held only the worlds, plugin saves and plugin database of a game instance ([#1127](https://github.com/orewyn/orewyn/issues/1127), part of [#286](https://github.com/orewyn/orewyn/issues/286)). A service instance has no ticks, no console and no commands.

## Decision

- A service instance reads its own `[backup]` table. A tick of `backup.interval` counts as 50 ms. There is no way to ask for a backup by hand.
- `service.path` is copied with `VACUUM INTO`, as the [plugin database](i1072-backups-hold-plugin-worlds-and-the-sqlite-database.md) is, while the service answers. The folder, names, manifest and `backup.keep` are those of [the backups of a game instance](i1052-backups-copy-the-world-folders.md).
- `orewyn restore` with a `mode = "service"` config puts `service.path` back. It restores nothing else.

## Consequences

The backup is of one moment of the storage, not of one tick of the game instances. A restore cannot tell whether the service runs, so the admin stops it. Writes that still wait in the outbox of a game instance are applied to the restored storage, because their epochs are not older than the stored ones: the guide says to stop the game instances too, and what waits is newer than the backup. If an admin must discard those writes, a restore has to raise every epoch. A storage provider other than `sqlite:storage` needs a backup call in `orewyn:service-storage`.
