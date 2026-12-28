# ADR-0755. The triggers are rows of one table

## Context

[ADR-0133](ADR-0133-triggers-as-a-table-with-three-valued-conditions.md) made each trigger a file in `trigger/types/` that held one constant, next to a table that named it. The 58 files held about 700 lines for 58 rows of data, and an agent that wanted to see the triggers had to read each file.

## Decision

- A trigger is one row of the `triggers!` table in `crates/orewyn-behaviour/src/progress/trigger/mod.rs`: its name, its condition fields with what each is checked against, and its index subject.
- A field is checked against the fact of its own name unless the row states another path.
- The folder `trigger/types/` is gone. The rest of ADR-0133 stands: one compiler, one evaluator and three-valued conditions.

## Consequences

A new trigger is one row. The table is one file to read and to search, and it can only grow to the 250 lines of a file, which is about 70 triggers; after that it splits by topic. The facts of an event are no longer listed in a comment of their own file: they are the first names of the paths of the row, and `player`.
