# ADR-0453. Limits of `max_command_forks` and `limited_crafting`

## Context

One `execute` line with a large `max_command_forks` could fan out without end on the tick thread, and no recipe book entry covers some crafting grids.

## Decision

- The rule `max_command_forks` is the budget of one line, up to a ceiling of 1,048,576 (sixteen times the default).
- `limited_crafting` refuses a grid only if entries of the recipe book make it and none of them is unlocked.

## Consequences

- A value above the ceiling behaves as the ceiling, unlike vanilla.
