# i1159. A backup pins the files that are not chunks

Status: accepted

## Context

A backup holds chunk writes while it copies ([ADR i1052](i1052-backups-copy-the-world-folders.md)), but player data, advancements, statistics and maps were still written. A player who took items from a chest and left during the copy was in the backup with them, and so was the chest, so a restore duplicated them ([#1159](https://github.com/orewyn/orewyn/issues/1159), part of [#286](https://github.com/orewyn/orewyn/issues/286)).

## Decision

- At the end of the tick, after the save and before the copy starts, every file of a copied folder that is not chunk storage (`.mca`, `.mcc`, `.linear`, `.slime`, `.polar`) is hard linked into `orewyn-snapshot` inside that folder. Where the file system has no hard links, it is copied.
- The copy reads chunk files from the folder and every other file from `orewyn-snapshot`, and then removes it.
- A file that is not chunk storage is replaced by a rename, never written in place, while a backup may run. A writer that cannot do that waits for the copy.

## Consequences

The tick stands for one link for each of those files, so the pause grows with the number of players the world has seen: 30,000 links, the files of 10,000 players, took 155 ms on a cloud container. Holding the writes in memory would not stall, but every reader of a player's data would have to look there first. Keeping the old file when a writer first replaces it is the next step if the pause matters. The plugin database is still read after the tick ([ADR i1072](i1072-backups-hold-plugin-worlds-and-the-sqlite-database.md)).
