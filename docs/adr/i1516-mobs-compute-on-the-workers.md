# i1516. Mobs compute on the workers and apply on the tick thread

Status: accepted

## Context

The movement and the goals of each mob read the world and write only that mob, and ran one mob after the other on the tick thread ([issue 1516](https://github.com/orewyn/orewyn/issues/1516)). The result must not depend on the number of workers.

## Decision

- Each step computes for all mobs through `Pool::map_paced`, then applies in the old order on the tick thread. Movement moves a copy of each body; falls are applied after all moved. A mob that lands changes no block, so no mob reads what another did in the same step.
- The mobs of all worlds choose in one batch, so that many small worlds still fill the workers. Each gathers what it sees before any mob acts.
- The budget of path nodes is for each mob, 5,000 a tick, instead of 5,000 for a world. A shared budget gives an answer that depends on which mob searched first. A world whose mobs together visit more than 5,000 nodes in a tick now gives paths that the old budget refused to the later mobs, as vanilla does.
- What runs on the workers reads chunks by reference and collects no lists: a shared reference count or the allocator makes the threads wait for each other, which made movement slower on four cores than on one.
- The system allocator stays ([ADR 0160](0160-ticks-cost-what-changed.md)).
- The speedup benchmark builds the instance without the counting allocator, whose shared counters hide the speedup.

## Consequences

A new step over mobs follows the same shape. Reading the blocks around a mob (`tick_environment`, `find_touching`) stays on the tick thread: most of its time is in gathering and applying, and splitting it gave no speedup.
