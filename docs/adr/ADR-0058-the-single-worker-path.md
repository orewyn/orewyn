# ADR-0058. One worker runs on the tick thread with no pool

## Context

A one-core machine pays for a pool with thread hand-offs and gets nothing back.

## Decision

`tick.workers = 1` runs the work of a phase one unit after another on the tick thread, with no pool. Both paths run the same phase code: a unit reads a snapshot and returns a result, and the host applies the results in unit order.

## Consequences

A plugin call does not see what an earlier call wrote in the same phase, with any number of workers: reads come from the state at the start of the phase, and writes apply when it ends.
