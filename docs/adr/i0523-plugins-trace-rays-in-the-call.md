# i0523. Plugins trace rays in the call

Status: accepted

## Context

Guns, wands, lines of sight and "the block I look at" need the first block or entity on a line. A plugin could step through `ctx.block`, but it knows no block shapes and no entities that it did not spawn. Sensors and paths answer in the next tick; a shot or a click has to be judged in the handler that sees it.

## Decision

- A new contract, `host:rays/query`, with one function, `trace`, and its own permission, `host:rays/read`: it tells where players and entities are, which `host:blocks/read` does not promise.
- It answers in the call, and decide may make it. Blocks are the chunks that plugins read, published as the phase began. The kernel publishes the boxes of entities and players at the end of each tick, only once a plugin imports `trace`.
- `orewyn:physics/api` traces the blocks, as vanilla's `BlockGetter.clip` does, with the outline or the collision shapes and the fluids. The data report gets the outline shape of each state. `tests/rays` holds what vanilla hits (`cargo xtask ray-record`).
- Limits, checked before any work: 1 MiB and 4,096 rays a call, finite points, a margin of at most 16, 64 entries in each filter list, and at most 65,536 blocks crossed.

## Consequences

- A tick with an instance that imports `trace` copies one box for each entity and player.
- Each ray looks at every box between its ends along x. The grids of the regions can take its place once they hold sizes.
- Entities are one tick old; a ray does not rewind them for the latency of a shooter.
- The random offset of plants is left out, and the faces of hoppers, cauldrons and composters are those of their shape, not of vanilla's interaction shape.
- The bucket of `vanilla:blocks` still traces collision shapes; it can use the outline shapes now.
