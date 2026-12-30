# ADR-3310. Five ticks on time let one more chunk step run

It changes one number of [ADR-3309](ADR-3309-late-ticks-run-fewer-chunk-steps-at-once.md).

## Context

With 2 ticks on time, the limit holds its level with one late tick in three, so what a cheaper tick saved went to chunk generation and `explore` stayed near 93 % of full speed.

## Decision

5 ticks on time in a row raise the limit by one. The rest of ADR-3309 stays.

## Consequences

- With 25 players who fly into new land on 4 cores, the tick keeps at least 95 % of full speed, and less land reaches them than with 2 ticks.
- A server whose ticks are on time makes land as fast as before.
