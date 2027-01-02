# ADR-4070. A block hook reaches the container of a minecart or chest boat

## Context

A plugin that claims `block-entity-tick` of hoppers replaces the core's tick ([ADR-0820](ADR-0820-plugins-run-block-entities.md)), but `level.container` reached blocks alone, so its hoppers stopped loading minecarts and chest boats.

## Decision

Where no container block is at a position, `level.container` and `level.set_container` reach the minecart or chest boat with slots that reaches into the block, found the way the core's transfers find it. `item-properties` of `host:registry` gains the facts that the slot rules need: furnace fuel, brewing fuel, bottle and ingredient, and jukebox songs.

## Consequences

The call does not say whether a block or a vehicle answered. A campfire or lectern answers before a vehicle in the same block, where the core's hoppers take the vehicle. A vehicle that waits for its loot answers empty, and its claimant is asked right after the call, as for a block.
