# ADR-3661. Player tracking looks at every pair in view and has no time target of its own

## Context

Tracking could skip what did not change only if every source of its input (moves, gear, hiding rules, chunk streams, riding, leashes, nicknames and more) marked its changes. One missed mark leaves a client with a stale or missing entity. For a player who walks in a crowd, each viewer has to be told anyway.

## Decision

- The tracker of each world ([ADR-0239](ADR-0239-tracking-in-the-tick.md)) compares its inputs on every tick, also for players who stand still. No source marks changes for it.
- Player tracking has no time target for each player or for idle players. It counts in the time of the whole tick, as the other steps do.
- A part that is rebuilt on every tick may still be compared in place and rebuilt only when it changes, as long as the check sits beside the value and no other module has to report to it.

## Consequences

- Idle players cost tracking time, and the time of a crowd in one place grows with the pairs that see each other.
- Moving the trackers to the workers takes time off the tick thread and is not ruled out. It saves no work.
- Change marks need a new record, based on a measurement in which tracking limits a whole tick.
