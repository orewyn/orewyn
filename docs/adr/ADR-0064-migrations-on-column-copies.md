# ADR-0064. Migrate components on copies of the columns

## Context

A layout change must rewrite the rows, and the reload must be able to abandon it.

## Decision

- The new plugin exports `orewyn:lifecycle/migrate@0.1.0` and lists the versions it migrates from (`migrates-from`). A reload from any other live version is refused.
- At the tick boundary, after the new copy started and restored, the host packs all rows of the component into one column and calls `migrate(component, from-version, rows, bytes)`, which returns `rows * new-size` bytes in the same order. The host checks the length and keeps the result aside until the swap.

`ponytail:` one call for all rows. Upgrade path: batches across ticks.

## Consequences

A migration costs memory for a second copy of the column, and time linear in the rows.
