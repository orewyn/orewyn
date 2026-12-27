# ADR-0675. The core runs goat horns and spyglasses as held item uses with cooldowns

## Context

A goat horn and a spyglass are used over time: others see the player hold them, and a horn cannot be blown again at once. The client relies on the instance for both, so they belong in the core ([ADR-0554](ADR-0554-orewyn-is-only-the-core.md)).

## Decision

The kernel keeps one held use and a table of item cooldowns for each player, beside food and shields. The cooldown is checked by the instance and sent with the `cooldown` packet. A horn plays what its `instrument` component says, or else its item's default, from the `instrument` registry of the data. The hand flag of the living entity is set for these two items only.

## Consequences

The cooldown group is the item's name: a `use_cooldown` component does not change it, and no other item has a cooldown yet. A data pack's instruments are not read. Cooldowns end with a death or a quit. Eating, drawing and blocking are still not shown to others.
