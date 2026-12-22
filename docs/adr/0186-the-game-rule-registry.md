# 0186. A game rule registry that is a table in code

Status: accepted

## Context

The `gamerule` command, the config and plugins need one list of rules with names, types, defaults and change events. Vanilla 26.4.1 names rules `minecraft:<snake_case>`.

## Decision

- One table, one line for each rule, expands to the `GameRule` enum and a typed key for each. A test compares the table with the list recorded from vanilla.
- The values of a world are a fixed array. A change returns a `RuleChange`; there are no callbacks.
- `max_minecart_speed` is listed and marked experimental. It is saved only if the file has it or it was changed.
- Plugins cannot add rules.

## Consequences

A new Java version changes the table and the recorded list together. Rules of a datapack or a plugin need a second registry if they are ever wanted.
