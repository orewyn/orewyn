# ADR-3753. Backups link the files that did not change

## Context

Each backup was a full copy ([ADR-0452](ADR-0452-backups-copy-the-world-folders.md)), so keeping many cost the size of the worlds for each. Region files are written in place, and a file's times say nothing certain after a crash or a changed clock.

## Decision

- A file of a new backup that the newest complete backup holds with the same bytes and permissions is a hard link to that one. Where a link cannot be made, it is copied.
- A link is made only from one backup to the next, never from a file of a world, a pinned file included.
- A file counts as unchanged only by its bytes. Times are never read.
- A database is still read with `VACUUM INTO` ([ADR-0454](ADR-0454-backups-hold-plugin-worlds-and-the-sqlite-database.md)), then replaced by a link where it matches. Its permissions must match too, so a readable copy of an earlier version is not shared into a newer backup ([ADR-0637](ADR-0637-owner-only-database-backups.md)).
- There is no config key.

## Consequences

- Each backup is a whole folder: a restore, a copy by another tool and the removal of another backup work without links being known.
- A shared file is one file on disk. Damage to it, or a write into it, reaches every backup that holds it, so an instance never runs on a backup folder and a second copy goes to another disk.
- Each unchanged file is read twice, from the world and from the backup before, while chunk writes are held.
