# ADR-0278. One index of points of interest, in the chunks

## Context

Portals, villagers, bees, lodestones and sleep need points of interest, and villagers claim them. Vanilla keeps one index and stores it in `poi/`.

## Decision

- The points of a chunk in memory are its blocks, as in vanilla. Only the claims are state of their own: `Chunk::claims` holds the tickets taken at a point. A block that stops being a point, or becomes another type, loses them.
- The index is the kernel's: `WorldChunks` keeps the points of each `full` chunk from the first query until a point or a claim changes. `points_within`, `claim_point` and `release_point` answer for the chunks in memory, and a claim applies at once. Portals and `locate poi` search the same index, and ask storage for the chunks that are not in memory.
- The chunk converter reads the claims from the records that travel with a chunk and writes them back, so every format that goes through it keeps them: Anvil, Linear and Slime.

## Consequences

- A save from vanilla keeps its claims, and vanilla reads the claims of a save of orewyn.
- No claim can be made on a chunk that is not in memory.
- Polar files and the byte contract of storage and generator plugins carry no claims.
- Plugins cannot query the index.
- The first query of a chunk looks at its blocks once.
