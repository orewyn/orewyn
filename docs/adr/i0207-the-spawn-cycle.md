# i0207. The spawn cycle runs on the tick thread, from the report of the server's classes

Status: accepted

## Context

The [mob AI milestone](../milestones/mob-ai.md) prompt asks for vanilla's spawn cycle: categories, caps, rules by biome, light and block, and despawning. Mob caps are for a world, but regions tick in parallel, and a replay must give the same mobs on any worker count. Much of what vanilla asks of a block or a mob type is in its classes, not in its data.

## Decision

- The cycle runs as one serial step of the tick, before mobs move, once for each world that moves by `vanilla:physics`. It counts the mobs of the whole world, so no cap is shared between regions. Its chunks are shuffled and its numbers drawn from the world seed, the tick and the chunk.
- The kernel knows only `orewyn_shared::world::spawning`: it owns the mobs, asks a provider what appears and what despawns, and applies the answer. `orewyn::vanilla::spawning` is that provider.
- `cargo xtask extract-data` writes `reports/spawn.json` with the server's own classes (`SpawnReport.java`): each mob type with its category and size, and for each block state the types that may stand on it and in it. The spawn predicates, cluster sizes and despawn exceptions of the classes are ported by hand in `vanilla/spawning`.
- Only mobs that the cycle spawned count towards the caps and despawn. A mob that a plugin or an operator spawns stays.
- A natural mob goes when its chunk unloads, because no entity is saved with its chunk yet.

## Consequences

- Regions cannot spread the work of the cycle. It costs one attempt for each category and simulated chunk near a player, and one pass over the mobs.
- The random numbers are not vanilla's, so the odds are vanilla's and the draws are not. No recording of vanilla's spawns is compared: vanilla spawns only near a connected player.
- A new version of the game means reading the predicates again.
- Animals do not stay in an area that no player keeps loaded. Entity files in the chunk storage change that.
