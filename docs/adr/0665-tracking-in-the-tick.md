# 0665. One tracker for each world, run on the tick thread

Status: accepted. It changes [ADR 0218](0218-spatial-grid-and-tracking.md), which gave each region its tracker, and replaces the player tracking of [ADR 0200](0200-player-visibility-and-game-modes.md).

## Context

The tracker and the grid of ADR 0218 were not wired to the tick. Players, NPCs and falling blocks each had their own visibility loop, and no other entity could be shown. Vanilla shows an entity that crosses from one region to another without removing and adding it.

## Decision

- Once a tick, after the changes of the tick, the kernel gives the players, NPCs, falling blocks and other entities of each world to that world's `entity_tracking::Tracker`. One tracker for a world has nothing to hand over when regions merge or split, so an entity is seen without a gap.
- Each region has its own `grid::SpatialGrid`; an entity outside every region is in the grid of its world without a region. An entity changes grid in the tick in which it changes region.
- An entity that is no player, NPC or falling block is a store entity. It is changed with `EntityOp`, which names it by UUID and applies at the end of the tick.
- Players are tracked as vanilla tracks them: relative moves every 2 ticks, not a full position for every move.
- A client of a chunk world sees an entity only when it holds the entity's chunk.
- The edge is told of entities by kernel ID. A player keeps the entity ID of its connection; every other entity gets one in the upper half of the ID space, the same for every client. So the packets of an update are built and framed once and sent to all watchers.

## Differences from vanilla

- The differences of ADR 0218 stand, but for the chunk rule, which now holds.
- A rider sits at the position of its vehicle: there are no seat offsets yet.
- A client is not told that another entity rides its own player.

## Consequences

- The trackers cost tick thread time in proportion to the entities and the pairs that see each other. Running one for each region on the pool is the upgrade path.
- Changes asked with `EntityOp` are not part of a replay record until a plugin API records them.
- Entities have no physics and are not saved; both come with the rest of the entities milestone (saving: [ADR i1036](i1036-entities-are-saved-with-their-chunk.md)).
- The six questions of the [security standards](../design/security.md): no new packet from a client, host import, listener, queue or config key, and no file reader. `EntityOp` is reached only from Rust code of the instance.
