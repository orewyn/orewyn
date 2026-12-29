# ADR-2840. `function-permission-level` sets what functions hold and the level they run at

## Context

Admins set vanilla's `function-permission-level` for data packs that use commands above level 2. In vanilla 26.4.1 it is the level that function lines are compiled with; the sender of tick, load and reward functions keeps level 2, and a compiled line is not checked again. Orewyn checks a line again when it runs, against the level of its sender. [ADR-0515](ADR-0515-functions-run-from-a-stack.md) fixed the check at level 2.

## Decision

- The key `function-permission-level`, 0 to 4, default 2, has vanilla's name and `orewyn import` carries it.
- Function lines, macro lines too, are checked at this level.
- A function runs at this level or 2, whichever is higher, or at the higher level of who calls it.

## Consequences

- At 3 or 4 a plugin command in a function sees that level as the sender's, where vanilla's sender stays at 2.
- At 3 or 4 whoever may run `function` runs the higher commands that a function holds, as in vanilla.
- A macro line above this level is now refused also for a caller of level 4, as a plain line already was.
