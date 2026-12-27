# ADR-0705. A structure start loads for the spawn cycle

## Context

Only the chunk of a start holds the boxes of its pieces, and the pieces can lie near a player while that chunk is beyond the view distance. The spawn cycle of [ADR-0409](ADR-0409-the-spawn-cycle-reads-structures-from-chunk-data.md) then spawned the mobs of the biome inside the structure.

## Decision

- A start chunk that a spawning chunk references, and that was not read yet, gets a ticket until it is `full` and read. The ticket goes then, and the answer stays.
- Only structures that have spawn lists of their own, or that a spawn rule of a plugin names, load their starts.
- A chunk does not spawn while such a start of it is still to come.
- At most 16 start chunks of a world load at a time.

## Consequences

- A start chunk that was never made is generated, with the chunks that its steps read.
- After a start of the instance, the first spawns near a structure wait for its start chunk.
- A start chunk that does not load holds back nothing.
