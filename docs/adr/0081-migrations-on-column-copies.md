# 0081. Migrations run on copies of the columns

Status: accepted

## Context

A version change of a component layout must rewrite the rows. The reload must be able to abandon the change.

## Decision

- The new plugin exports `orewyn:lifecycle/migrate@0.1.0`; its manifest lists the versions it migrates from (`migrates-from`). A reload whose live version is not listed is refused before the tick boundary.
- At the tick boundary the host packs all rows of the component into one column, as data access does, and calls `migrate(component, from-version, rows, bytes)` on the new copy, after it started and restored, once for the first copy of the plugin (copies of other worlds share the components). The plugin returns `rows * new-size` bytes in the same entity order. The host checks the length and keeps the result aside.
- The live components do not change until the swap. A failed set drops the migrated columns.
- `ponytail:` one call for all rows of a component; split into batches across ticks if the benchmark shows the budget breaking.

## Consequences

A migration costs memory for a second copy of the column while the set applies. The cost is linear in rows: 1 ms for 10,000 rows of 4 bytes ([performance](../design/performance.md)). The growth gate does not hold it yet.
