# 0630. Falling blocks

Status: accepted; primed TNT and pushed blocks in [ADR i0202](i0202-explosions.md)

## Context

Sand, gravel, concrete powder, anvils, the dragon egg, scaffolding and the suspicious blocks are entities while they fall. The entity framework belongs to the entities milestone, and [ADR 0510](0510-block-events-and-fluid-ticks.md) lets a block say that it starts to fall.

## Decision

- The kernel keeps the falling blocks of each world with its chunks. It moves them in the tick step, after random ticks, with vanilla's gravity and drag and the collision of `orewyn:physics/api`. It is not a general entity.
- `orewyn:block-behaviour/api` says what falls and what a landing does (`land`, `slows_fall`). `vanilla:blocks` holds vanilla's rules.
- A world's physics is the one that it names in `physics`, else `vanilla:physics`. Blocks fall in a world that trusts its clients' moves too.
- A chunk has the falling blocks of its entity list as a typed field (`Chunk::falling`). Storage reads and writes them as vanilla's `minecraft:falling_block` entities and keeps every other entity and field as it was.
- A client is told of a falling block once, with its state and velocity, and moves it by itself until it is removed.

## Alternatives

- The entity store and tracker: rejected until the entities milestone. They would have to be built for one kind of entity.

## Consequences

- A block that cannot be placed where it arrives is lost: there are no item entities yet.
- Falling blocks but anvils and stalactites hurt nothing ([ADR i0197](i0197-environment-damage-reads-the-blocks-around-a-player.md)), water currents do not push them and no sound plays when an anvil lands.
- A storage plugin loses the blocks in the air, as the byte contract of a chunk has no field for them.
- Plugins cannot cancel a fall or a landing.
- The six questions of the [security standards](../design/security.md): no new packet from a client, host import, listener, queue or config key. The entity list of a saved chunk was already read; an entry that is not a readable falling block stays untouched. A client starts a fall only by changing blocks within reach, and each falling block was a block of a loaded chunk, so their number is bounded by the world.
- Cost: with 10 240 sand blocks in the air, a tick takes about 4 ms, where the vanilla server takes about 450 ms for the same drop on the same machine.
