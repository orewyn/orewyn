# ADR-2777. Finished chunk steps are taken in between ticks too

It adds to [ADR-0550](ADR-0550-chunks-are-made-beside-the-ticks.md).

## Context

Only a tick applied finished steps and handed out ready ones, so each step that depends on the one before waited up to 50 ms, however short it was. A lone chunk takes several such steps in a row.

## Decision

- A thread beside the ticks that finishes a step or a read wakes the kernel thread. While that waits for the next tick, it does one round for each world: it applies the reads that came back and the finished steps, then hands out the ready steps.
- A round publishes nothing. The next tick reports the chunks that a round brought to `full`.
- A round starts at least 1 ms after the one before, and at least twice what that one took. None starts in the last 5 ms before a tick.
- A recording notes each round as an input, with the world and the positions, in its place among the other inputs that were taken in between the ticks. A replay does the same there.
- The number of steps that may be out follows what finished since the last tick, in its rounds and in the tick.

## Consequences

- A chain of steps is held up by the ticks only where it passes through one: the request, and the report.
- The chunk data of a world can change between two ticks. Client actions taken in there see it, as their replay does.
- The kernel thread does between ticks some of the work that a tick did before.
- A recording with rounds cannot be read by an older build.
