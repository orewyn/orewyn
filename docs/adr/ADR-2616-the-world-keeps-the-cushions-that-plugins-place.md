# ADR-2616. The world keeps the cushions that plugins place

## Context

fallow needs a cushion that stays in the world, which players see, hit and use (issue #2616). `summon` makes mobs only, and an entity of `spawn-entity` belongs to its plugin and counts towards its limit.

## Decision

- A cushion is a placed entity: chunk data, as [ADR-0262](ADR-0262-placed-entities-live-in-their-chunk.md) has armour stands. It is saved in the Anvil entity files with vanilla's `color` and `block_pos`.
- A plugin places one with `restore` or `restore-tagged` of `host:entities/write`, which already place armour stands from their NBT. No call for cushions alone is added.
- `host:entities/write` gets `remove-placed`, which takes away any placed entity by UUID, without drops.
- `host:entities/read.placed` answers the colour of a cushion.
- A placed entity can carry riders, so `mount-any` of `host:entities/any` seats a player on a cushion.

## Consequences

- The core does not do what the item does: it does not place, seat, break, drop or check the block below. A cushion stays in the air until a plugin removes it.
- `remove-placed` and riders work on every kind of placed entity, not on cushions alone.
