# i0413. Beacons and conduits are sources that a world keeps the places of

Status: accepted

## Context

A beacon and a conduit act by themselves every few seconds. A tick must not search the world for them, and a placed or loaded one must be found. Vanilla also lets a conduit attack mobs, which have no health in orewyn yet.

## Decision

A world keeps the positions of its beacons and conduits (`LiveState::sources`), as it keeps its hoppers: a block that is set and a chunk that is loaded add them, and the tick drops what is gone. Each gets a block entity when it is set. The kernel ticks them itself (`kernel::beacons`); they are no block behaviour of the redstone engine, since they read players and effects. The beam asks the lighting provider how much light a state takes (`Lighting::dampening`), so it needs no list of blocks. The payment of a beacon lies in the player's station slot, not in the block, as in vanilla.

The conduit's attack waits for mob health ([#781](https://github.com/orewyn/orewyn/issues/781)).

## Consequences

A world without a lighting provider lets every beam pass. Plugins that replace lighting decide what stops a beam. The lists of base, frame and payment blocks are vanilla's and do not follow data packs.
