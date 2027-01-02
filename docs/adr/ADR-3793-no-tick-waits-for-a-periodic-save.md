# ADR-3793. No tick waits for a periodic save

## Context

The tick asked the plugins for their periodic save one after another and waited for each ([ADR-0062](ADR-0062-periodic-saves-for-trap-recovery.md)). The times added up in one tick: about 3.5 ms for each plugin with 15 MiB of state.

## Decision

- The tick posts each save to the plugin's inbox and does not wait.
- A plugin whose last save has not ended is not asked again.
- The plugins take turns within `save-interval-ticks`: plugin `i` of `n` saves `i * interval / n` ticks into it.
- Where plugins run in step with the tick (a replay, the test harness), all save in one tick and it waits for each, as before.

## Consequences

- A call of a later tick can wait behind a save in the inbox. A call in step still waits at most the hard deadline, that time included.
- A trap restores the last save that ended.
- A stop drops the saves that still wait in an inbox. The state is kept in memory only, so nothing is lost.
