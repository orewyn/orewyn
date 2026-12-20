# 0073. Phases run as lanes on the pool and apply their writes after the phase

Status: accepted

## Context

Regions must tick in parallel and give the same result on any worker count. Plugin calls change shared state: the contract registry, the world queue, handle allocation, the store. A pool that runs calls in any order would make results depend on timing.

## Decision

- A phase is a list of jobs, one for each plugin copy with work. The jobs are sorted into lanes. A lane runs its jobs in a fixed order on one thread. The pool runs lanes in any order.
- Lanes: instance and world copies first (a lane for each connected group of plugins), then region copies (a lane for each (group, world, region), or one lane ordered by (world, region, plugin ID) for a group that also has a copy outside region scope, so that calls between scopes have one order, [ADR 0068](0068-queued-calls-run-in-the-documented-order.md)).
- A job reads a snapshot. Its writes, commands and messages come back as a result, and the host applies the results in slot order after the phase. The world queue keys its operations by (plugin, world, region, sequence number) and sorts them when it is taken. Handles are allocated at join and at world load, before a phase starts, so a phase never allocates one.
- The Apply phase runs on the tick thread.

## Consequences

A call inside a phase no longer sees what an earlier call wrote in the same phase (see [ADR 0067](0067-the-single-worker-path.md)). Results are the same on 1, 2, 4 and 8 workers (a kernel test compares the outputs and the tick digests). Apply is serial; making it parallel by region is a later step when the benchmarks show it matters.
