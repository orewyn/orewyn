# i0343. The epoch clock dozes between calls

Status: accepted

Amends [ADR 0160](0160-ticks-cost-what-changed.md).

## Context

The deadlines of plugin calls count epochs, which a thread of the host advances every millisecond. Since ADR 0160 that thread parked as soon as no call ran, and the next call woke it. Most ticks are 50 ms apart, so the first plugin call of nearly every tick paid for waking a sleeping thread.

On a 4-core cloud machine one such wake took the caller 17 to 25 µs (median, after a pause of 5 and of 50 ms). `cargo bench -p orewyn --bench load` showed 58 to 63 µs for a query plugin that is called after a pause, and 9 to 14 µs when ticks follow each other closely.

## Decision

- Between calls the thread dozes: it looks every 2 ms whether a call runs, and a call wakes nobody.
- After about 100 ms with no call the thread parks, and the next call wakes it. An instance whose plugins are idle is not woken, as before.
- The epoch still moves only while a call runs.

## Alternatives

- **Advance the epoch every millisecond while plugins are in use.** No deadline is ever late, but a thread that wakes 1,000 times a second used 8.8 ms of CPU a second here, against about 5 ms with 2 ms between two looks.
- **Keep the clock awake for the length of a tick.** The first call of each tick still wakes the thread.

## Consequences

- A query plugin called after a pause takes 40 to 47 µs in place of 58 to 63 µs (three runs each; the later runs also have the changes of issues 338 and 339, which matter little for this row). No system call is left in the call, so the rest is probably a cold cache; that was not measured.
- A deadline can be late by up to 2 ms, once in a call: the call may start just after a look. It is never early because of this. The default soft deadline is 5 ms.
- An instance that calls a plugin each tick wakes the clock thread about 500 times a second. That is about 5 ms of CPU a second in a test of the sleep alone, on another core than the tick. A thread that is woken 20 times a second used about 2 ms.
