# ADR-2934. A long batch of block hook starts is cut by count

## Context

[ADR-0561](ADR-0561-plugins-give-blocks-their-behaviour.md) cuts a long tick between starts, at as many as fit the soft deadline. A cut by time falls in another place on each run, so the harness and a replay could not repeat it ([ADR-0711](ADR-0711-the-harness-runs-the-same-ticks-in-every-run.md)).

## Decision

A call of a block hook with starts holds at most 256 of them. The rest comes in further calls in the same tick, in order, with the same seed.

## Consequences

- A plugin cannot take one call to be all that happened in a tick.
- The count does not follow the cost of a start. Starts whose chains are long can still pass the hard deadline, which is a trap.
