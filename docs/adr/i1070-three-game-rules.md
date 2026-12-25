# i1070. Limits of `max_command_forks` and `limited_crafting`

Status: accepted

## Context

`max_command_forks` accepts any integer from 0, and one `execute` line with a large value can fan out without end on the tick thread. `limited_crafting` refuses a recipe that is not unlocked, but orewyn unlocks by the entries of the recipe book, and no entry covers some grids, such as several dyes on one item.

## Decision

The rule `max_command_forks` is the budget of one line, up to a ceiling of 1,048,576 (sixteen times the default). `limited_crafting` refuses a grid only if entries of the book make it and none of them is unlocked.

## Consequences

A line costs the tick a bounded time and memory whatever the rule says. A value above the ceiling behaves as the ceiling, unlike vanilla. No player is locked out of a recipe that cannot be unlocked.
