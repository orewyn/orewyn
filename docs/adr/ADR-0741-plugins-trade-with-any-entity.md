# ADR-0741. A plugin trades with any entity, and villager trade is a part

## Context

[ADR-0724](ADR-0724-plugins-open-the-trade-screen-of-a-mob.md) opens the trade screen only on a mob that the plugin spawned, so a plugin cannot run the trade of the villagers of a world.

## Decision

`host:menus/write.open-trades-on` opens the same screen on any entity, named by its UUID. The plugin keeps offers, level and experience where it wants, such as in vanilla's keys of the entity through `host:nbt`, which keeps a saved world's trades. The villager's own trade is the part `vanilla:trading` of `[plugins]`.

## Consequences

- Two plugins can open a screen on the same entity, one after the other. One player at a time trades with it.
- A plugin that keeps offers in the entity reads them before it opens the screen, which takes a tick.
