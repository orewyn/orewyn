# i0682. Animals of new chunks appear when the chunk is full

Status: accepted

## Context

Vanilla places herds of animals while it generates a chunk (`NaturalSpawner.spawnMobsForChunkGeneration`), after light and before the chunk is full. Most animals a player meets come from there, since the spawn cycle adds few. A generated `Chunk` in orewyn has no field for entities, and a generator has no light.

## Decision

The chunk model does not change. The generator says whether its new chunks have animals (`WorldGenerator::animals`: the vanilla overworld and Nether, not flat worlds or the End). When generation brings such a chunk to `full`, unless it was loaded at status `light` or later (a saved chunk that lacks its light, as an upgraded one does, is loaded at `light`), the kernel asks the spawning of the world for its animals (`Spawning::generation`) and adds them as natural mobs.

The draws come from the decoration seed of the chunk, as in vanilla. As in vanilla, two animals may stand in one place. The list and chance of the biome are those at the top of the chunk's lowest corner. `cargo xtask reference-chunks --entities` records vanilla's animals, and `anvil_animals_parity` compares type, position and heading on vanilla's own blocks and light.

## Consequences

- Where orewyn's blocks differ from vanilla's, for example in trees that depend on the order of decoration, the herds differ too.
- Ocelots, and the looks and ages of animals, come from vanilla's unseeded random and match no run.
- Mobs are in no chunk data, so the animals go when their chunk unloads and do not come back. Saving them with their chunk is the upgrade path.
- A generator of a plugin gets no animals.
