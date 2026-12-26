# ADR-0452. Backups copy the world folders

## Context

A backup of a running instance must restore the worlds as they were at one tick, with the tick stopped only for the snapshot. Going through the storage contract would read and write every chunk and miss what a save holds besides chunks.

## Decision

- A backup copies the file or folder at the `path` of each saved world of the config. What else it holds is in [ADR-0454](ADR-0454-backups-hold-plugin-worlds-and-the-sqlite-database.md).
- At the end of a tick the instance saves everything, then copies on a thread of its own. Until the copy is done, no chunk of a copied world is written; changed chunks stay in memory. Other files are pinned ([ADR-0474](ADR-0474-a-backup-pins-the-other-files.md)).
- A save that must write everything, at `save-all` or a stop, first waits for the copy.
- A backup is written under a `.partial` name and renamed when whole. Its manifest names the worlds of each copy, not their paths.
- `orewyn restore` runs with the instance stopped, takes the session lock of each world, renames what is there and copies the backup in. There is no restore of a running world.

## Consequences

- A backup of an Anvil world is a set of vanilla world folders.
- The tick stops for one save, as at `save-all`.
- Each backup is a full copy, so disk space and time grow with the world.
