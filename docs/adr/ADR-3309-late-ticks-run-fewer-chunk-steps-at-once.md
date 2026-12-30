# ADR-3309. Late ticks run fewer chunk steps at once

It adds to [ADR-0550](ADR-0550-chunks-are-made-beside-the-ticks.md).

## Context

The chunk threads stand back for the tick, and while much new land is wanted they still take cores that a tick needs. A thread that stands back far enough to leave them alone can keep a step for so long on a full machine that the instance waits for it.

## Decision

- The kernel limits how many generation and lighting steps run at once on the chunk threads. There is one limit for the instance. Reads of stored chunks do not count and are not held back.
- A tick is late when it takes longer than the longer of its interval and the normal interval.
- Each late tick lowers the limit by one. 20 ticks on time in a row raise it by one.
- The limit is at most `tick.generation-threads` and at least half of that, rounded up.
- No thread waits while it holds a step. A step over the limit is put aside, and a step that ends or a limit that rises starts it.
- Every chunk thread keeps the same priority. There is no config key.

## Consequences

- Land arrives more slowly while ticks are late, whatever makes them late.
- What is in a chunk does not change: a step depends only on what it reads, and a recording notes in which tick each step was handed out and taken in.
