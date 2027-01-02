# ADR-3864. A thread of its own writes the log, behind a bounded queue

## Context

Each line was formatted, cleaned and written on the thread that logged it, once for each output, so a disk or terminal that stalled held up the tick ([ADR-0331](ADR-0331-log-files-that-rotate.md) left this open).

## Decision

- The thread that logs takes what only it knows (the time, the values and the trace) into a record and queues it. The thread `orewyn-log` makes the line, cleans it ([ADR-0178](ADR-0178-one-redaction-module.md)) and writes it, once for each form that the outputs need: with colours and without.
- The queue is bounded in bytes. Lines of `info` and below are dropped once 4 MiB wait, until half of that is free again, and a warning says how many where they are missing.
- A warning or an error is never dropped. Over 16 MiB its thread waits.
- The end of `main`, the watchdog and the console's close wait for the queue, for 5 seconds at most. A panic waits 200 ms, since its thread may hold up a tick.
- The collector keeps its own queue ([telemetry](../design/telemetry.md)).

## Consequences

- One thread writes every output, the files first. A terminal that takes nothing holds up the files too; a queue for each output is the upgrade path.
- A thread that logs warnings or errors waits only once 16 MiB of them are queued, which needs an output that takes nothing for long.
- A process that is killed from outside or aborts loses the lines that are still queued.
