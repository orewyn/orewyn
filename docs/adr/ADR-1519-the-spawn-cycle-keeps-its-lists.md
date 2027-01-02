# ADR-1519. The spawn cycle keeps its lists between ticks

## Context

With players who stand still, about half of the spawn step built the same chunk set, mob list and counts as in the tick before, and allocated them anew.

## Decision

The kernel keeps, for each world, the chunks in reach of the players and works them out again only when a player's feet change; each tick it filters them by which are full and simulated. The lists of the step and of `vanilla:spawning` keep their room from one tick to the next, and the cycle reads blocks through a view that remembers the last chunk and section.

## Consequences

The chunk set has no invalidation: it follows from the feet alone, and what can change between ticks is asked for in each tick. A tick with no mob to spawn allocates nothing in the step, unless a plugin has spawn rules. Mobs and bodies are still gathered in each tick, because mobs move.
