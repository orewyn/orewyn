# ADR-0239. One entity tracker for each world, run on the tick thread

## Context

Vanilla shows an entity that moves through a world without removing and adding it, and separate visibility loops for players, NPCs and other entities cannot do that for all of them.

## Decision

- Once a tick, after the changes of the tick, the kernel gives the players, NPCs, falling blocks and other entities of each world to that world's `entity_tracking::Tracker`.
- Players are tracked as vanilla tracks them: relative moves every 2 ticks, not a full position for every move.
- A client of a chunk world sees an entity only when it holds the entity's chunk.
- The edge is told of entities by kernel ID. A player keeps the entity ID of its connection; every other entity gets one in the upper half of the ID space, the same for every client. So the packets of an update are built and framed once and sent to all watchers.

## Consequences

The trackers cost tick thread time in proportion to the entities and the pairs that see each other.
