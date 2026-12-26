# ADR-0152. Player data is kept in the vanilla format in the default world's folder

## Context

A player expects to come back where they left.

## Decision

- When `vanilla:anvil` stores the default world, its folder holds `players/data/<uuid>.dat`: gzip NBT with `Pos`, `Rotation`, `Dimension`, `playerGameType`, `abilities.flying` and `DataVersion`. Other keys of an existing file are kept. Without such a folder players are not kept. A cluster with a service keeps players there ([ADR-0458](ADR-0458-a-game-instance-holds-its-players.md)).
- `Dimension` holds the orewyn world ID, because several orewyn worlds may share one dimension type.
- The kernel saves a player on leave, at shutdown and every 6000 ticks, through the `PlayerStore` trait. A player whose saved world is gone joins at the spawn point of the default world.
- The recording keeps what was loaded at a join, so a replay does not read the files.

## Consequences

A player file of a vanilla world loads when its `Dimension` names an orewyn world; otherwise the position is dropped. A damaged file is logged and the player joins as new.
