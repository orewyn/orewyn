# ADR-0314. The epoch clock dozes between calls

## Context

The deadlines of plugin calls count epochs that a thread of the host advances every millisecond. If that thread sleeps as soon as no call runs, nearly every tick pays to wake it.

## Decision

- Between calls the thread dozes: it looks every 2 ms whether a call runs, and a call wakes nobody.
- After about 100 ms with no call the thread parks, and the next call wakes it, so an instance with idle plugins is not woken.
- The epoch moves only while a call runs.

## Consequences

- A deadline can be late by up to 2 ms, once in a call, and is never early because of this. The default soft deadline is 5 ms.
- An instance that calls a plugin each tick wakes the clock thread about 500 times a second.
