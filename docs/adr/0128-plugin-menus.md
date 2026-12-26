# 0128. Plugin menus and their events

Status: accepted

## Context

A plugin needs menus: a lobby's game chooser, a shop, a staff screen ([client events milestone](../milestones/client-events.md)). Instances have no item entities and no inventories yet (inventories milestone). A client predicts what a click does to the items of an open screen.

## Decision

- A menu is a chest screen of 1 to 6 rows with named items. It is not an inventory: a click never moves an item. The edge sends the contents again, with an empty cursor, after every click.
- A new host contract `host:menus@0.1.0`, interface `write`, with the permission `host:menus/write`: `open(player, menu, rows, title, items)` and `close(player, menu)`. Each plugin numbers its own menus. A player sees one menu at a time, and opening a number that is already open changes it in place.
- Items cross the contract as bytes, because contract values have no records ([ADR 0118](0118-host-display.md)). The host refuses an item name that is not in the item registry of the vanilla data.
- A click on a menu slot raises `orewyn:player/menu-click` and a menu that closes without the plugin's call raises `orewyn:player/menu-closed`. Both are client events ([ADR 0132](0132-client-events.md)), so they keep the order of the client's packets. Neither is cancellable: there is nothing to undo.
- The events carry the ID of the plugin that opened the menu. A subscriber compares it with its own.
- Clicks on the player's own inventory slots, drags and drops are not reported.

## Consequences

- A menu needs no inventory model, so it comes before the inventories milestone. The inventory of that milestone is a different thing and takes over container clicks that are not for a menu.
- Every subscriber hears every plugin's menus. `ponytail:` the host could deliver a menu event to its owner only, when events have a target.
- Player heads, custom model data and other item components are not in the contract yet.
