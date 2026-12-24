# i0418. Hardcore is a flag of a world

Status: accepted

## Context

Vanilla has one hardcore flag for the whole server, in `level.dat`. An orewyn instance runs worlds from several saves and worlds without a save.

## Decision

A world is hardcore if its table has `hardcore = true` or the `level.dat` of its Anvil save says so. Worlds that share a save are hardcore together. The key is written into the save at the start, with difficulty `hard`, unless the world is read-only. The flag does not change while the instance runs. In a hardcore world the difficulty is `hard` and stays so (the `difficulty` command answers as vanilla does and changes nothing), and a player who dies there respawns as a spectator. The world's `game-mode` does not take that player back.

## Consequences

Minigames can have one hardcore world beside others. The join packet shows the hearts of the default world only, and a client of a proxy sees no hardcore hearts, because the view of the game instance does not carry the flag. Who is out is kept as the saved game mode, so an instance without player data forgets it. An operator brings a player back with `/gamemode`.
