# 0201. Player data is kept in the vanilla format in the default world's folder

Status: accepted

## Context

A player who walks expects to come back where they left ([movement milestone](../milestones/movement.md)). The inventories milestone adds the inventory, and the cluster services milestone moves player data to a cluster service.

## Decision

- When `vanilla:anvil` stores the default world, its folder holds `players/data/<uuid>.dat`: gzip NBT with `Pos`, `Rotation`, `Dimension`, `playerGameType`, `abilities.flying` and `DataVersion`. Other keys of an existing file are kept. Without such a folder players are not kept.
- `Dimension` holds the orewyn world ID, because several orewyn worlds may share one dimension type.
- The kernel saves a player on leave, at shutdown and every 6000 ticks, through the `PlayerStore` trait of `orewyn-model`. A player whose saved world is gone joins at the spawn point of the default world.
- The recording keeps what was loaded at a join, so a replay does not read the files.
- `ponytail:` the file is read and written on the tick thread. Upgrade path: the cluster player service of the cluster services milestone.

## Consequences

A player file of a vanilla world loads when its `Dimension` names an orewyn world; otherwise the position is dropped. A damaged file is logged and the player joins as new.
