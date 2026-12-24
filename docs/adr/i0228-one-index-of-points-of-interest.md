# i0228. One index of points of interest, in the chunks

Status: accepted

## Context

Portals searched the Nether portal blocks of the loaded chunks and the `poi/` files of the others. Villagers, bees, cats, lightning rods, lodestones and sleep need the other types too, and villagers claim them. Vanilla keeps one index (`PoiManager`) and stores it in `poi/`. A separate in-memory index existed in `orewyn::storage::anvil`, which the kernel may not use and nothing called.

## Decision

- The points of a chunk in memory are its blocks, as in vanilla. Only the claims are state of their own: `Chunk::claims` holds the tickets taken at a point. A block that stops being a point, or becomes another type, loses them.
- The index is the kernel's: `WorldChunks` keeps the points of each `full` chunk from the first query until a point or a claim changes. `points_within`, `claim_point` and `release_point` answer for the chunks in memory, and a claim applies at once. Portals and `locate poi` search the same index, and ask storage for the chunks that are not in memory.
- The chunk converter reads the claims from the records that travel with a chunk and writes them back, so every format that goes through it keeps them: Anvil, Linear and Slime.
- The chunks of a world are owned by the world, not by a region, so the index is too.
- `PoiIndex` of `orewyn::storage::anvil` is removed.

## Consequences

- A save from vanilla keeps its claims, and vanilla reads the claims of a save of orewyn.
- No claim on a chunk that is not in memory.
- Polar files and the byte contract of storage and generator plugins carry no claims. Upgrade path: a POI part in that contract.
- Plugins cannot query the index yet. The milestone that first needs it in a plugin adds the contract.
- The first query of a chunk looks at its blocks once.
