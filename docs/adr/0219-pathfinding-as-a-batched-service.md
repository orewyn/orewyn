# 0219. Pathfinding as a batched service of the kernel

Status: accepted

## Context

The mob AI milestone needs vanilla's pathfinding for many mobs: the same paths, run off the tick thread, with a limit per tick, and the same result on any worker count so that a replay matches. The physics of the blocks and players milestones and collision shapes, and the mobs, do not exist yet.

## Decision

- `orewyn::kernel::path` ports `PathFinder`, `WalkNodeEvaluator`, `SwimNodeEvaluator` and `FlyNodeEvaluator` of 26.4.1, including `BinaryHeap` (its tie order picks among equal paths). Climbing is `WallClimberNavigation`: a walking path plus `climb_to`, the block to head for when the path ends. Vanilla does not path over ladders.
- The world is read through the `PathWorld` trait: the path type that a block state has, its collision height and a few properties, and a box collision check with a default. Nothing depends on physics.
- A request carries a snapshot of the mob. `PathService` takes waiting requests oldest first, then by entity ID, in waves of 64, and runs a wave as pool jobs. It stops starting waves when the visited nodes reach the budget of the tick. The wave size is a constant, so the set of requests answered in a tick does not depend on the worker count. Outcomes are returned in entity-ID order.
- The work unit is a visited node; a cached answer costs 1.
- The cache key is the whole request without the entity. Each entry keeps the box of blocks its search read; `invalidate` drops the entries whose box holds a changed block. A hit therefore equals a new search. There is one service per world.
- The queue and the cache are bounded.

## Consequences

- The tick can overshoot the budget by less than one search ([ADR i0204](i0204-plugins-ask-for-paths.md)).
- Whoever owns the world must call `invalidate` for every block change.
- The kernel calls the service for plugins ([ADR i0204](i0204-plugins-ask-for-paths.md)); the mob engine will too, and it must apply the outcomes in the order given.
- Not ported: `AmphibiousNodeEvaluator`, striders standing on lava, mob-specific `onPathfindingStart` hooks, and path following (`trimPath`, stuck detection), which belongs to movement.
