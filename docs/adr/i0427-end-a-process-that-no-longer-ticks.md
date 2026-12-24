# i0427. End a process that no longer ticks

Status: accepted

## Context

A tick that hangs, or a panic of the kernel thread, left a process that answered pings and never ticked again. A service manager restarts only a process that ends. Vanilla has `max-tick-time`. [ADR 0253](0253-crash-reports.md) left this to a later change.

## Decision

- A watchdog thread of the binary reads a counter that the kernel loop raises each turn. It takes no lock, so a stuck thread cannot stop it.
- A counter that stays the same for `max-tick-time-ms` (60000, as vanilla; at least 1000; 0 for no limit) writes a crash report and ends the process with status 1. Nothing of the kernel is saved: the stuck thread owns it. The report has no backtrace, as only the watchdog's own stack is at hand.
- A panic of the kernel thread is caught at the top of its loop. The thread then saves as a stop does, and the process ends with status 1, with `max-tick-time-ms = 0` too. The save has the limit, or 60 seconds without one.
- The watchdog first tells the binary, which puts the terminal back and exits. If the binary does not within 2 seconds, as when its shutdown waits for the stuck thread, the watchdog exits itself.

## Consequences

The save after a panic is the one exception to saving at a tick boundary: the tick that panicked may be half applied. Each chunk and file is still written whole or not at all. Vanilla does the same, and the other choice loses up to five minutes of play. A tick that is slow but ends within the limit is only warned about. A process that the system suspends for longer than the limit ends when it resumes, as vanilla's does.
