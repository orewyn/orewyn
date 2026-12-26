# ADR-0165. Pathfinding as a batched service of the kernel

## Context

Many mobs need vanilla's paths, with a limit per tick and the same result on any worker count, so that a replay matches.

## Decision

- `orewyn::kernel::path` ports `PathFinder`, `WalkNodeEvaluator`, `SwimNodeEvaluator` and `FlyNodeEvaluator`, including `BinaryHeap` (its tie order picks among equal paths). Climbing is `WallClimberNavigation`: a walking path plus `climb_to`. Vanilla does not path over ladders.
- The world is read through the `PathWorld` trait. Nothing depends on physics.
- A request carries a snapshot of the mob. `PathService` takes waiting requests oldest first, then by entity ID, in waves of 64, and runs a wave as pool jobs. It stops starting waves when the visited nodes reach the budget of the tick. The wave size is a constant, so the set of requests answered does not depend on the worker count. Outcomes are returned in entity-ID order.
- The work unit is a visited node; a cached answer costs 1.
- The cache key is the whole request without the entity. Each entry keeps the box of blocks its search read; `invalidate` drops the entries whose box holds a changed block, so a hit equals a new search. There is one service per world.
- The queue and the cache are bounded.

## Consequences

The tick can overshoot the budget by less than one search. Every block change must call `invalidate`, and outcomes must be applied in the order given. Path following belongs to movement.
