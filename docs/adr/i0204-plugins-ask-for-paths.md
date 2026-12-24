# i0204. Plugins ask for paths as a batch and get them in a later tick

Status: accepted

## Context

Pathfinding is a native service of the kernel ([ADR 0219](0219-pathfinding-as-a-batched-service.md)). Plugins need it too. A search can visit a thousand nodes, so it cannot run inside the call that asks, and one plugin must not be able to make a tick slow.

## Decision

- `host:paths/query` has one function, `find`: a world and a list of queries in, a ticket out. The answers arrive as messages from `host:paths` at `#[orewyn::pathed]`, as the answers of a structure search do.
- The searches run at the end of the tick, after its block writes are published, so a path sees the writes of the call that asked for it. They run as pool jobs, one service and one cache for each world.
- Each world visits at most 5,000 nodes in a tick. A wave of searches takes only as many as can fit, so the budget is passed by less than one search.
- A plugin has at most 1,024 queries waiting. A call that would pass that takes none and fails with `busy`.
- A query is bounded: width and height 4, follow range 64, fall 32, 8 targets. One search then visits at most 1,024 nodes.
- A block change drops the cached paths that read its chunk.
- Nothing is recorded for a replay: the answers follow from the world and the queries.
- The path data is read before the first tick only when an enabled plugin asks for `host:paths/find`.

## Consequences

- An answer is at least one tick late.
- When many queries wait, one call is answered in several messages.
- The order of the queue is by age and then by sender, so a plugin with many waiting queries delays later ones for at most its 1,024.
- A change anywhere in a chunk drops more cached paths than the changed block needs.
- The budget is a constant until the mob benchmarks choose a default.
