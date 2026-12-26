# 0065. Regions merge at once, split after a delay, and keep deterministic keys

Status: superseded by i1583

## Context

Tier 1 parity needs that no interaction crosses a region border inside a tick. Regions tick in parallel, so two regions that could interact must be one region before the tick starts. A region that merges and splits on every step of a player that stands on the border would cost more than it saves, and its plugin copies would lose state each time.

## Decision

- A region is a connected group of active sections, where two sections connect when their Chebyshev distance is at most the merge buffer (`regions.merge-buffer-sections`, default 1, at least 1).
- Merge: at the start of each tick, before Simulate, the host merges every two regions that the new footprints bring within the buffer. A merge never waits.
- Split: when a region would fall apart into groups whose gap is at least the buffer, the host starts a timer for that region. If the gap lasts `regions.split-delay-ticks` (default 600), the region splits at the start of the next tick. If the gap closes first, the timer resets. A new gap starts a new timer.
- A region with no active section closes at the start of the next tick.
- Keys: a new region takes the next value of a counter in its world, starting at 1. A merged region keeps the lowest key of its parts. In a split, the group with the lowest section (ordered by x, then z) keeps the old key and the other groups take new keys in the order of their lowest sections.
- A group of sections that no region owns belongs to the regions that own a section within the merge buffer of it: a player that walks to the next section stays in the region, and a player that is moved further than the buffer (a teleport, a join elsewhere) opens a new region at once. Only continuous movement away from a region produces a gap and a delayed split. A group within the buffer of two regions merges them.
- The region key in the world is a 64-bit number. The scope context and the bus use the pair (world ID, region key).
- The region map is a function of positions and ticks only. The positions of one tick are applied in entity-ID order and the last position of a tick wins, so the order of arrival inside one tick does not matter.
- Why a buffer of 1 section (128 blocks) is enough for the parallel regions milestone: the only interaction that crosses blocks in that milestone is that of two players, and no contract or event reaches further than a region. Each later milestone that adds an interaction across blocks declares its radius in one tick and checks that the buffer is wider, with a test: entities in the entities milestone, combat and explosions in the combat milestone, redstone and pistons in the redstone milestones.

## Consequences

Keys are stable under any worker count and any arrival order, so tests and replays can compare them. A merge is cheap and is done as soon as it is needed; a split is rare and delayed. The state of region-scope plugins crosses a merge or split through the hooks ([ADR 0069](0069-merge-and-split-hooks.md)).
