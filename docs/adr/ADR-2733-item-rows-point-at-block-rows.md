# ADR-2733. An item that places its block points at the block's audit row

## Context

The vanilla audit has a row for each of the items. Most of them only place the block they are named after, whose owner and state the block table already says ([ADR-2732](ADR-2732-the-audit-says-what-a-block-lacks.md)).

## Decision

A row of the form `items | =class` takes the owner and the state of that block class. An item with a use of its own, besides placing its block, has a full row.

## Consequences

A change to a block row changes its items with it. A test fails when a pointed class is not the class of the item's block.
