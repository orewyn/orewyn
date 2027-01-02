# ADR-3743. Plugins tell advancements of items passed between players and mobs

## Context

What mobs take, fetch, bring and are given is vanilla behaviour, which a plugin provides. A data pack's criteria for `minecraft:player_interacted_with_entity`, the two `minecraft:thrown_item_picked_up_by_*` triggers and `minecraft:allay_drop_item_on_block` never counted, as only the plugin knows when these happen ([#3743](https://github.com/orewyn/orewyn/issues/3743)).

## Decision

- `host:progress/write` gets one function for each of the four triggers, as [ADR-0815](ADR-0815-plugins-tell-advancements-of-a-villager-trade.md) does for a trade. Each takes the player and the one stack, and either the UUID of the mob or the position of the block.
- The plugin says when it happened and with which stack. A click or a pickup raises nothing by itself.
- The host reads the mob as [ADR-3726](ADR-3726-one-description-of-an-entity-for-advancements.md) describes an entity, and the block and its state from the player's world. Nothing happens for a mob that is not in that world or a block that is not loaded.
- The description of an entity has the body slot of an animal beside the six slots of its hands and armour, as vanilla's `repair_wolf_armor` reads it.

## Consequences

The mob is read when the call applies, after the plugin's other changes of the tick, so a criterion sees the mob as the plugin left it. A condition on a component of an entity other than its variant, or on a flag other than `is_baby`, reads as not met.
