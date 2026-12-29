# ADR-3167. Plugins write out predicates

## Context

Vanilla's `execute if predicate` takes an ID or the predicate itself. [ADR-2859](ADR-2859-plugins-write-out-loot-data-and-dialogs.md) let a plugin write out loot tables, item modifiers and dialogs, but not predicates.

## Decision

- `host:loot/tables.test` takes a predicate written out as SNBT or JSON where it takes an ID, by the rules of ADR-2859.
- A written predicate is read by the reader of pack files. It may name other predicates.
- With the seed 0, a written predicate draws from the plugin's sequence `minecraft:predicate`.

## Consequences

- A written predicate supports the conditions and keys that a pack's predicate does ([loot](../design/loot.md#conditions)).
- It is parsed for each call.
