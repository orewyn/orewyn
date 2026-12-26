# ADR-0072. Compare runs by what can be observed

## Context

A comparison of two runs, such as with and without a reload, must not fail on changes that nobody can see.

## Decision

- A run produces a log of observations, sorted by tick and then by a stable key (kind, subject, value).
- An observation is something a simulated client sees (in neutral types, never Java packets), an event result, a contract call result, a shared component value or a message to a player. Internal state, call order inside a tick and timing are not in it.
- A failed comparison names the first differing tick and observation, both values and the path of a saved replay for each run.

## Consequences

A plugin may reorder its work inside a tick.
