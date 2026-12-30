# ADR-2687. Loot keeps each default component of the items once, as JSON text

## Context

Loot reads the default components of an item to leave the ones that a stack did not change out of it. As a tree of JSON values for each component of each item, they held 6.6 MB of a start.

## Decision

`loot::Items` keeps each pair of component ID and value once for all items, the value as compact JSON text. An item holds the places of its pairs. `strip_defaults` parses the text of a component when a stack has that component, and compares the values.

## Consequences

The 1,686 items of 26.4.1 take 652 KB, and `crates/orewyn-behaviour/tests/item_defaults_alloc.rs` holds them to 1 MB. A roll parses one small text for each component of a stack that its item has by default. `Items` is public so that the test can measure it alone.
