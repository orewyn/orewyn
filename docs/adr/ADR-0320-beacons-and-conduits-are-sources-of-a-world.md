# ADR-0320. A world keeps the places of its beacons and conduits

## Context

A beacon and a conduit act by themselves every few seconds, and a tick must not search the world for them.

## Decision

A world keeps the positions of its beacons and conduits (`LiveState::sources`), as it keeps its hoppers: a block that is set and a chunk that is loaded add them, and the tick drops what is gone. Each gets a block entity when it is set.

The kernel ticks them itself (`kernel::beacons`). They are no block behaviour of the redstone engine, since they read players and effects. The beam asks the lighting how much light a state takes (`Lighting::dampening`), so it needs no list of blocks. The payment of a beacon lies in the player's station slot, not in the block, as in vanilla.

## Consequences

A conduit does not attack mobs. A world without lighting lets every beam pass. The lists of base, frame and payment blocks are vanilla's and do not follow data packs.
