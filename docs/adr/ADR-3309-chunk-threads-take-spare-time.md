# ADR-3309. All chunk threads but one take only spare processor time

## Context

When players fly into new land, the chunk threads of [ADR-0550](ADR-0550-chunks-are-made-beside-the-ticks.md) have work for every core. At nice 10 their part of those cores is large enough to make the ticks late.

## Decision

On Linux the first chunk thread keeps nice 10. Every other one runs with the policy `SCHED_IDLE`, so it gets a core when no other thread wants it.

## Consequences

- While other work fills the cores, chunks come from little more than one thread, and they reach players later.
- With one generation thread nothing changes.
- A thread at `SCHED_IDLE` that holds a lock can be off its core for long, and whoever waits for that lock waits with it.
- On other systems the threads share the cores with the ticks as equals.
