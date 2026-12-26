# ADR-0304. The plugin profiler

## Context

An admin needs to see which plugin costs time, memory or traps, without reading code and without a cost while nothing is measured.

## Decision

The built-in command `profiler start|stop`, at operator level 4, keeps a run in the kernel. The kernel adds each tick call and each trap to the run as they happen, and reads each live copy's linear memory at the stop. The limiter of a copy counts the bytes it grants. The report goes to the console or RCON. A player is only told that it is in the log: a replay compares what players receive, and timings differ each run.

## Consequences

While off, a call costs one check more. `profiler` is a reserved command name. A contract call counts as its caller's time, and saves, calls from outside the tick loop and spare copies are not measured.
