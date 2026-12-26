# ADR-0474. A backup pins the files that are not chunks

## Context

A backup holds chunk writes while it copies ([ADR-0452](ADR-0452-backups-copy-the-world-folders.md)). If player data, advancements, statistics and maps change meanwhile, a restore can duplicate items.

## Decision

- At the end of the tick, after the save and before the copy starts, every file of a copied folder that is not chunk storage (`.mca`, `.mcc`, `.linear`, `.slime`, `.polar`) is hard linked into `orewyn-snapshot` inside that folder, or copied where the file system has no hard links.
- The copy reads chunk files from the folder and every other file from `orewyn-snapshot`, then removes it.
- While a backup may run, a file that is not chunk storage is replaced by a rename, never written in place. A writer that cannot do that waits for the copy.

## Consequences

The tick stands for one link for each such file, so the pause grows with the number of players that the world has seen. The plugin database is read after the tick ([ADR-0454](ADR-0454-backups-hold-plugin-worlds-and-the-sqlite-database.md)).
