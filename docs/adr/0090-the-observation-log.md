# 0090. The observation log and what it excludes

Status: accepted

## Context

The scope comparison and the reload check compare two runs. They must compare what a player or another plugin can observe, and nothing a plugin can change without changing behaviour.

## Decision

- A run produces an ordered log of observations, sorted by tick, then by a stable key (kind, subject, then the value). Two logs with the same observations in a different order inside one tick are equal.
- An observation is something that a simulated client sees (in neutral model types, never Java packets), an event result, a contract call result, a shared component value or a message to a player.
- Internal state, the order of calls inside one tick, and timing are not in the log.
- A comparison names the first tick and observation that differ, the value in each run, and the path of a saved replay for each.

## Consequences

A plugin may reorder its work inside a tick without failing the test. A difference that no player can see is not a failure.
