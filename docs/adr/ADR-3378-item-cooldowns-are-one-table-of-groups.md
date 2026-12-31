# ADR-3378. Item cooldowns are one table of groups that plugins share

## Context

The core kept the cooldown of the goat horn, that of thrown things and the time a shield is disabled in three places, and a plugin had none: a chorus fruit or the ability of a minigame could not rest ([#3378](https://github.com/orewyn/orewyn/issues/3378)). [ADR-0685](ADR-0685-held-item-uses-and-cooldowns.md) keyed a cooldown by the item's name alone.

## Decision

Each player has one table of cooldown groups. The group of a stack is the `cooldown_group` of its own `use_cooldown` component, or else its item ID. The core's cooldowns and `host:players/change.set-cooldown` write to it, `host:players/state.cooldown` reads it, and every change is sent with the `cooldown` packet. An item on cooldown is not used in the air, on a block or as a shield, while the clicked block still answers the click, as in vanilla. A plugin's group is a `namespace:path`, and a player holds at most 1024.

## Consequences

`orewyn:player/use-item` is still raised for a use that does nothing, so a plugin that acts on it reads the cooldown first. A cooldown ends with a respawn and a quit and is not saved. The `use_cooldown` seconds that an item carries are not applied by the core after a use: the plugin that says what a use does sets them.
