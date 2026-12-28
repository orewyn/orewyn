# ADR-0823. Plugins read and schedule the ticks that wait

## Context

A plugin that copies blocks left their scheduled ticks behind, so a copied repeater on its way never acted. Vanilla's `/clone` copies the ticks too ([#2086](https://github.com/orewyn/orewyn/issues/2086)). The ticks that wait live in the queues of the kernel, not in the chunks that plugins read, and `level.schedule` works only inside a block hook.

## Decision

- `host:blocks/read.ticks` answers the ticks of blocks and fluids of chunks at once, as `block-entities` does, in the order that they run. `host:blocks/write.schedule-ticks` schedules them at the end of the tick, after the writes of earlier calls.
- A delay counts from the tick that the call reads. The host notes that tick, so a tick read and scheduled in one call is due with its source.
- A tick names a position and whether it is of the fluid. It is for the block or fluid that is there when it is scheduled, and one that already waits stays, as in vanilla.
- The kernel publishes the ticks only once a plugin imports one of the two calls, and then only the chunks whose ticks changed. A chunk that `fetch` brought answers with its saved ticks.
- Each scheduled tick counts towards the plugin's blocks of a tick.

## Rejected

- One call that copies the ticks of a box: a plugin could not change which ticks go where, and could not keep them, as in a blueprint.
- An answer in the next tick, as `fetch` gives: a copy command would take two ticks and could not say how much it copied.

## Consequences

- `ctx.schedule_ticks` queues behind `ctx.build`, so the ticks find their blocks in a large build. Their delays then count from when they are written, so that copy acts later than its source by the ticks that the build took.
- A handler that runs after the block ticks of its tick can read a tick that has just fired, with a delay of 1. Its copy acts one tick after the source.
- In a temporary world a tick for a chunk that the generator has still to finish is left out.
