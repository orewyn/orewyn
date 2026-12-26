# ADR-0552. Mobs compute on the workers and apply on the tick thread

## Context

The movement and goals of a mob read the world and write only that mob, and the result must not depend on the number of workers.

## Decision

- Each step computes for all mobs through `Pool::map_paced`, then applies in the old order on the tick thread. Movement moves a copy of each body, and falls are applied after all mobs moved.
- The mobs of all worlds choose in one batch, so that many small worlds fill the workers. Each gathers what it sees before any mob acts.
- The budget of path nodes is 5,000 a tick for each mob, not for a world, because a shared budget depends on which mob searches first.
- What runs on the workers reads chunks by reference and collects no lists, so that threads do not wait for a shared reference count or the allocator.
- The system allocator stays ([ADR-0118](ADR-0118-ticks-cost-what-changed.md)). The speedup benchmark builds the instance without the counting allocator.
- Reading the blocks around a mob (`tick_environment`, `find_touching`) stays on the tick thread, as splitting it gives no speedup.

## Consequences

Mobs of one world that together visit more than 5,000 nodes in a tick all get their paths, as in vanilla.
