# ADR-0370. Plugins trace rays in the call

## Context

Guns, wands and lines of sight need the first block or entity on a line in the handler that sees the shot, not in the next tick.

## Decision

- The contract `host:rays/query` has one function, `trace`, with its own permission, `host:rays/read`, because it tells where players and entities are, which `host:blocks/read` does not promise.
- It answers in the call, and decide may make it. Blocks are the chunks that plugins read. The kernel publishes the boxes of entities and players at the end of each tick, only once a plugin imports `trace`.
- `orewyn:physics/api` traces the blocks, as vanilla's `BlockGetter.clip` does, with the outline or the collision shapes and the fluids. The data report has the outline shape of each state. `tests/rays` holds what vanilla hits (`cargo xtask ray-record`).
- Limits, checked before any work: 1 MiB and 4,096 rays a call, finite points, a margin of at most 16, 64 entries in each filter list, and at most 65,536 blocks crossed.

## Consequences

- A tick with an instance that imports `trace` copies one box for each entity and player, and each ray looks at every box between its ends along x.
- Entities are one tick old; a ray does not rewind them for a shooter's latency.
- The random offset of plants is left out, and the faces of hoppers, cauldrons and composters are those of their shape, not of vanilla's interaction shape.
- The bucket of `vanilla:blocks` traces collision shapes.
