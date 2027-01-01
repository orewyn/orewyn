# ADR-3629. The click says where a frame or painting hangs

## Context

The `entity_data` of an item can hold any key of the entity that it places, also `block_pos` and the face. Protection and plugins are asked about the block that the click chose.

## Decision

A frame or painting takes the `entity_data` of its item, but not `block_pos`, `Facing` and `facing`. The `variant` of a painting's data is chosen before the painting is planned, so that it must fit there.

## Consequences

An item cannot hang a frame or painting away from the click, which vanilla allows. Data that names an unknown variant leaves the item's `painting/variant`, or a random one.
