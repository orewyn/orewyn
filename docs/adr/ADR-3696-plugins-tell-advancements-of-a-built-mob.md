# ADR-3696. Plugins tell advancements of a mob that they built

## Context

A plugin builds golems from blocks ([ADR-3055](ADR-3055-plugins-build-mobs-of-blocks.md)) and summons them with `ctx.summon`, which tells no advancement. A plugin could only grant advancements by name, so a data pack's `minecraft:summoned_entity` criteria never counted ([#3696](https://github.com/orewyn/orewyn/issues/3696)).

## Decision

- `host:progress/write` gets `summoned-entity`, one function for this trigger, as [ADR-0815](ADR-0815-plugins-tell-advancements-of-a-villager-trade.md) does for a trade. It takes the player and the type of the mob.
- The plugin says which players are told and when. How near a player has to be is gameplay, which is the plugin's.
- `ctx.summon` raises nothing by itself: vanilla's `/summon` raises nothing either, and a plugin summons mobs for many reasons.

## Consequences

A criterion sees the type of the mob, as for the core's own golem, and not its data or position. The call is one for each player.
