# ADR-1641. The simulated chunks are marked once a tick and follow the chunks

## Context

Whether an entity is simulated is asked about 20 times for each entity in each tick, and each time it was looked up in four maps: the worlds' chunks by name, the chunk, the footprints by name, the section. It was 3.5% of the CPU of an instance with 800 cows in a pen, and 3.4% with 4 players in survival.

## Decision

Before the first step of `simulate`, each world that loads chunks makes the set of its chunks that are `full` and in its footprint (`WorldChunks`, `chunks/simulated.rs`), and `State::simulates` reads it. The set is made again only when the footprints were.

- No step changes the footprints: only the prepare step does, and the set carries their revision. A call between an update and the next mark, and a world that loads no chunks, look the answer up as before.
- A step can bring a chunk to `full`: a write of a plugin or a command that loads it at once, and the steps that generate and light chunks. The set takes such a chunk where `WorldChunks` books it, so the answer changes within the same tick. A chunk that leaves memory is taken out the same way.
- Debug builds compare every answer from the set with the looked up one.

## Consequences

The check fell from 3.5% to 2.8% of the CPU with 800 cows and from 3.4% to 2.1% with 4 players in survival (4 shared cores, one profile each). The mean tick did not change by more than the noise of the runs.

The lookup by world name remains: one string comparison for each question. Removing it needs a world handle on the entity.
