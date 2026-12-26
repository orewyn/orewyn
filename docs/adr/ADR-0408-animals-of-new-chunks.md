# ADR-0408. Animals of new chunks appear when the chunk is full

## Context

Most animals a player meets come from the herds that vanilla places while it generates a chunk. A generated chunk in orewyn has no field for entities, and a generator has no light.

## Decision

- The chunk model does not change. The generator says whether its new chunks have animals (`WorldGenerator::animals`; a plugin generator answers `animals` of `orewyn:world-gen/structures`).
- When generation brings such a chunk to `full`, the kernel asks the spawning of the world for its animals (`Spawning::generation`) and adds them as natural mobs. A chunk loaded at status `light` or later gets none; a saved chunk that lacks its light is loaded at `light`.
- The draws come from the decoration seed of the chunk, and two animals may stand in one place, as in vanilla. The list and chance of the biome are those at the top of the chunk's lowest corner.
- The animals are saved with their chunk ([ADR-0448](ADR-0448-entities-are-saved-with-their-chunk.md)).

## Consequences

- Where the blocks differ from vanilla's, the herds differ too.
- Ocelots, and the looks and ages of animals, come from vanilla's unseeded random and match no run.
