# ADR-0112. An upgrade backs up every file before it changes it

## Context

An upgrade changes files that the admin cannot make again, and worlds before 26.1 keep files in other places.

## Decision

- Originals go to `<world>/upgrade-backup/<DataVersion>/`, once, before the first change. A second run keeps the first copy. A region file is copied with the `.mcc` files of its oversized chunks.
- Opening a world with an older `level.dat` moves the old folders into the backup and copies them to the new places. It splits the upgraded `level.dat` into the saved data files and writes `level.dat` last, so a stopped run runs again.
- A region file with an older chunk is copied to the backup before the chunk is upgraded, also when `level.dat` is current.
- `orewyn upgrade` upgrades every region file of every dimension and writes chunks in vanilla's `--forceUpgrade` form.
- `worlds.keep-upgrade-backup` (default `true`) keeps the backup. With `false`, a full upgrade removes it. An upgrade on load never removes it.

## Consequences

An upgraded world takes about twice the disk space until the backup is removed. POI files move unchanged.
