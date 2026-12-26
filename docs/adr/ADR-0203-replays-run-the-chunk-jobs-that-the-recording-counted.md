# ADR-0203. A replay generates and lights chunks again

## Context

A replay of a session that loads chunks must reach the same chunks, and recording every generated chunk would make recordings very large.

## Decision

- A replay runs the generator and the lighting again, which also finds a generator that is not deterministic. [ADR-0550](ADR-0550-chunks-are-made-beside-the-ticks.md) says what a recording notes about their timing.
- The header holds the seed of each world that loads chunks.
- A replay opens storage read-only and writes no chunk, player or seed. A world folder that does not exist is an empty world. A world path in the config is no part of the config digest, so a replay can run on a copy.

## Consequences

A replay of a stored world answers as the recording did only on the world as it was when the recording started: keep a copy. A replay of a world that generates costs the generation again.
