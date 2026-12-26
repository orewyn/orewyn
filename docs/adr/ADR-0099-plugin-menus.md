# ADR-0099. A plugin menu is a screen whose items no click moves

## Context

Lobbies, shops and staff screens need menus, and a client predicts what a click does to an open screen.

## Decision

- `host:menus/write`, with the permission of the same name, opens and closes chest menus of 1 to 6 rows with named items. Each plugin numbers its own menus. A player sees one menu at a time, and opening a number that is already open changes it in place.
- A menu without open slots ([ADR-0444](ADR-0444-open-menu-slots.md)) is not an inventory: a click never moves an item, and the edge sends the contents again, with an empty cursor, after every click.
- Items cross the contract as bytes. The host refuses an item name that is not in the item registry.
- A click on a menu slot raises `orewyn:player/menu-click`, and a menu that closes without the plugin's call raises `orewyn:player/menu-closed`. Both are [client events](ADR-0103-client-events.md), are not cancellable and carry the ID of the plugin that opened the menu.
- Clicks on the player's own inventory slots, drags and drops are not reported.

## Consequences

Every subscriber hears the menu events of every plugin, so it compares the ID with its own.
