# i0191. Entity data is upgraded as its chunk loads

Status: accepted

## Context

Vanilla keeps entities in `entities/` region files, each chunk with its own `DataVersion`, and upgrades one only when it loads it, so an upgraded world holds old entity chunks for a long time. orewyn upgraded no entity data ([ADR 0146](0146-where-an-upgraded-world-differs-from-vanillas.md)) and left an older entity chunk out of its chunk. It rewrote both sidecar files on each save, also when nothing changed.

## Decision

- `orewyn:world-upgrade/api` takes a fourth kind, `entities`: one chunk of an entity file. `vanilla:upgrade` has an `entity` hook on its steps, which reaches passengers and the entities inside spawners, beehives and items.
- `vanilla:anvil` upgrades an older entity chunk when its chunk loads, after its region file went to the backup. The file changes only when the chunk is saved. A full upgrade upgrades every entity file. POI files are not upgraded.
- An entity chunk from before 1.18, or of a newer version, is left as it is: it is not loaded, and a save does not replace it.
- A save writes an entity or POI entry only if it differs from the stored one, so what nothing changed keeps its bytes. An entity chunk with no entity left is removed, as vanilla does.
- A read-only world is not upgraded.

## Consequences

An upgrade provider must know the kind `entities`, or a world with old entity files does not load. Whole-world Slime files get the same entity steps with their chunk. A new vanilla version adds its entity changes to the same step module as its other changes.
