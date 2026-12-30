# ADR-3142. A chorus fruit teleports in the kernel, as a teleport that plugins can cancel

## Context

Eating a chorus fruit fed the player and did nothing else. The vanilla item audit gives the fruit to Orewyn, which already runs food and ender pearls.

## Decision

The kernel finds the place as vanilla does: 16 tries in a cube 16 blocks wide, down onto the first block of `#entities_can_teleport_to`, with no block, fluid or `#consumable_does_not_teleport_to` in the player's box, inside the world border and below the logical top of the dimension. The fruit has a cooldown of 20 ticks. The move raises `orewyn:player/teleport` with the new cause `chorus-fruit`, so a plugin that guards a place can cancel it. A cancel keeps the player where it is; the fruit is eaten and cools down all the same.

## Consequences

`teleport-cause` has one more case, so a plugin that takes the teleport event is rebuilt. Only players teleport: mobs and foxes that eat a chorus fruit do not. Other entities in the way do not block a landing, and no vibration is made. The logical top is that of vanilla's three dimensions.
