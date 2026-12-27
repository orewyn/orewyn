# ADR-0720. A plugin opens the trade screen of its mob, and the core moves the items

## Context

Screens are the core's and trading is a plugin's ([core](../design/core.md)), but no contract reached the trade screen. A plugin cannot work out payment, results and shift clicks itself, as a click needs an answer at once.

## Decision

`host:menus/write.open-trades` opens the screen on a mob that the plugin spawned, with offers that the plugin states. The offers are held with the player's open screen, not in the mob. The core moves the items as on a villager's screen, counts the uses, closes a used-up offer and raises `orewyn:player/menu-trade`. A second call with the same menu number and mob changes the offers. The screen shares the numbers, `close` and `menu-closed` of the plugin's other menus. One player at a time trades with a mob, as in vanilla. A trade gives no experience, statistic or advancement: the plugin decides what a trade is worth.

## Consequences

- A plugin states the uses with each call. Offers that it computed before it heard a trade set the uses back to what they say.
- Only the plugin's own mobs have this screen, so a plugin that trades with villagers spawns them.
- A call that cannot open a screen (no mob, too far, busy) does nothing and raises nothing.
