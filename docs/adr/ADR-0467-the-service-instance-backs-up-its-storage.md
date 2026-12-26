# ADR-0467. The service instance backs up its storage

## Context

The service instance ([ADR-0299](ADR-0299-service-instance-and-its-storage.md)) holds the only copy of what a cluster shares. It has no ticks, console or commands.

## Decision

- A service instance reads its own `[backup]` table. A tick of `backup.interval` counts as 50 ms. There is no way to ask for a backup by hand.
- `service.path` is copied with `VACUUM INTO` while the service answers. The folder, names, manifest and `backup.keep` are those of a game instance ([ADR-0452](ADR-0452-backups-copy-the-world-folders.md)).
- `orewyn restore` with a `mode = "service"` config puts `service.path` back and restores nothing else.

## Consequences

- The backup is of one moment of the storage, not of one tick of the game instances.
- A restore cannot tell whether the service runs, so the admin stops it, and the game instances too. Writes that wait in a game instance's outbox are applied to the restored storage, because their epochs are not older than the stored ones. Discarding them needs a restore that raises every epoch.
- A storage provider other than `sqlite:storage` needs a backup call of its own.
