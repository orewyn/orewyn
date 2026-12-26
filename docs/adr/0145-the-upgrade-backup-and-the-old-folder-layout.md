# 0145. The upgrade backup and the old folder layout

Status: accepted

## Context

An upgrade changes files that the admin cannot make again. Worlds before 26.1 also keep their files in other places (`region`, `DIM-1`, `DIM1`, `playerdata`), and their `level.dat` holds data that now has files of its own.

## Decision

- Originals go to `<world>/upgrade-backup/<DataVersion>/`, once, before the first change. A second run keeps the first copy. A region file is copied with the `.mcc` files of its oversized chunks.
- Opening a world with an older `level.dat` moves the old folders into the backup and copies them to the new places. It splits the upgraded `level.dat` into the saved data files and writes `level.dat` last, so a stopped run runs again.
- A region file with an older chunk is copied to the backup before the chunk is upgraded, also in a world whose `level.dat` is current.
- `orewyn upgrade` upgrades every region file of every dimension on the pool and writes chunks in vanilla's `--forceUpgrade` form.
- `worlds.keep-upgrade-backup` (default true) keeps the backup. With `false`, a full upgrade removes it. An upgrade on load never removes it.

## Consequences

An upgraded world takes about twice the disk space until the backup is removed. Entity, POI and player files move with their content unchanged: their upgrade comes with entities (entities milestone).
