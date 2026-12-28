# ADR-0780. Plugins tell advancements of a villager trade

## Context

A plugin trades with mobs on a screen that the core runs ([ADR-0724](ADR-0724-plugins-open-the-trade-screen-of-a-mob.md), [ADR-0741](ADR-0741-plugins-trade-with-any-entity.md)), and ADR-0724 gives such a trade no advancement. A plugin could only grant advancements by name, so a data pack's `minecraft:villager_trade` criteria never counted ([#2408](https://github.com/orewyn/orewyn/issues/2408)).

## Decision

- `host:progress/write` gets `villager-trade`, one function for this trigger, as [ADR-0681](ADR-0681-plugins-tell-advancements-of-an-eye-of-ender.md) does for the eye of ender. It takes the player, the UUID of the entity and the item as `host:inventory` packs it.
- The plugin says when a trade happened. A click on a plugin's trade screen still raises nothing by itself, as the plugin may sell what is no villager trade.
- The kernel reads the type of the entity in the player's world, so the `villager` condition sees it, such as a wandering trader. Nothing happens when there is no such entity.
- No statistic or experience comes with it: the plugin gives those.

## Consequences

The criterion sees what it sees for the core's own trade: the type of the villager, and the ID and count of the item. The call takes the whole stack, so conditions on components need no new contract.
