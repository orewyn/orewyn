# ADR-3761. A player file names the dimensions of its save

## Context

`Dimension` in a player file holds the Orewyn world ID ([ADR-0152](ADR-0152-player-data-in-the-vanilla-format.md)). Vanilla writes `minecraft:overworld` there, so a player of a vanilla world loses their place in Orewyn, and a player that Orewyn saved loses it in vanilla.

## Decision

- This replaces the point of ADR-0152 on `Dimension`. In `players/data/<uuid>.dat`, a world with the `storage` and `path` of the default world is named by its dimension type, such as `minecraft:the_nether`. Such worlds differ in type, so the name is unambiguous. Any other world keeps its world ID.
- The same holds for the dimensions in `respawn` and `LastDeathLocation`.
- The names change only where the file is read and written. The kernel, recordings, plugins and the cluster service ([ADR-0458](ADR-0458-a-game-instance-holds-its-players.md)) have world IDs, because two instances of a cluster can have different worlds of one type.
- A world ID that an older Orewyn wrote for a world of the save is still read. The next save writes the dimension name.

## Consequences

- Vanilla does not know a world with a folder of its own, and puts a player who left there in its overworld.
- A dimension that no configured world of the save opens is not known: the player joins at the spawn point of the default world, as before, and the next save replaces the position.
- A change of the world ID of the default world keeps the players where they were.
- An older Orewyn reads the new files as it reads those of vanilla: without the position.
