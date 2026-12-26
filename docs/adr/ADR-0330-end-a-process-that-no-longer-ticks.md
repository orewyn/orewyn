# ADR-0330. End a process that no longer ticks

## Context

A hung tick or a panic of the kernel thread would leave a process that answers pings and never ticks again, and a service manager restarts only a process that ends.

## Decision

- A watchdog thread of the binary reads a counter that the kernel loop raises each turn. It takes no lock, so a stuck thread cannot stop it.
- A counter that stays the same for `max-tick-time-ms` (60000, as vanilla; at least 1000; 0 for no limit) writes a crash report and ends the process with status 1. Nothing of the kernel is saved, because the stuck thread owns it. The report has no backtrace.
- A panic of the kernel thread is caught at the top of its loop. The thread then saves as a stop does, and the process ends with status 1, with `max-tick-time-ms = 0` too. The save has the limit, or 60 seconds without one.
- The watchdog first tells the binary, which puts the terminal back and exits. If the binary does not within 2 seconds, the watchdog exits itself.

## Consequences

The save after a panic is the one exception to saving at a tick boundary: the tick that panicked may be half applied. Each chunk and file is still written whole or not at all. A tick that is slow but ends within the limit is only warned about. A process that is suspended for longer than the limit ends when it resumes.
