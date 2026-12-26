# 0402. Replays run the chunk jobs that the recording counted

Status: accepted; the count of jobs is replaced by the positions of the steps in [i1505](i1505-chunks-are-made-beside-the-ticks.md). Changes [0059](0059-the-replay-boundary-at-the-kernels-input.md) for worlds that load chunks.

## Context

A replay ran with no chunk worlds, so a recording of any session that loaded chunks differed at its first chunk tick. Which tick a chunk is ready in depends on the clock: a tick runs generation and lighting jobs until its share of the tick time is spent ([0115](0115-chunk-loading-tickets-and-pool-jobs.md)). The overworld milestone asks that job results are recorded like inputs, so that a replay does not run the generator again.

## Decision

- Each tick record holds how many chunk jobs each world ran. A replay runs that many, whatever the clock says. The jobs are pure and are picked in a fixed order, so the count names them.
- A replay runs the generator and the lighting again. Recording the results would add tens of kilobytes for each chunk to the recording, and a replay that runs them also finds a generator that is not deterministic. This is not what the milestone's sentence says.
- The header holds the seed of each world that loads chunks.
- A replay opens storage read-only and writes no chunk, no player and no seed. A world folder that does not exist is an empty world. A world path in the config is no part of the config digest, so a replay can run on a copy.

## Consequences

A replay of a stored world answers as the recording did only on the world as it was when the recording started: keep a copy. A replay of a world that generates costs the generation again.
