# i1014. Slots of a menu that a player fills and empties

Status: accepted

## Context

A menu shows items that no click moves ([ADR 0128](0128-plugin-menus.md)). Shops that buy, recyclers, trade windows and kit editors need slots that the player puts items into ([issue 1014](https://github.com/orewyn/orewyn/issues/1014)). The edge holds a menu, but the kernel owns every inventory ([ADR 0246](0246-the-instance-owns-every-inventory.md)).

## Decision

- `host:menus/write.open-with-slots` opens a menu with a list of open slots. `slot-items` reads what lies in them. Both are new functions, so plugins that use `open` and `open-screen` stay as they are.
- A menu with an open slot is an inventory screen of the kernel, as a station is, and not a menu of the edge. The click rules of every other screen apply.
- A locked slot is, to those rules, an empty output slot: nothing can be put in or taken out. What the plugin shows in it is added only to what the client is sent. No click can copy a plugin's item, because it is in no slot that a click reads.
- An open slot holds no item of the plugin. A plugin that could put one there would give items with the permission for menus.
- What lies in the open slots goes back to the player when the screen closes, however it closes. It is dropped if the inventory is full.
- `menu-click` is raised for every left, right or shift click on a slot of the menu, after the click moved what it moves. `menu-closed` follows the rules of other menus.
- The plugin reads the contents with a call, not from the event, so the events keep their form and no plugin has to be built again.
- An anvil has no open slots, because only the edge reads its text field. A dead player gets no menu with open slots, which would outlive the respawn.

## Consequences

- A click in a menu with open slots also raises `orewyn:player/container-click` and the drag and drop events, with no block, as in a station.
- A plugin is not told of a shift click from the player's own inventory into the menu. It reads the slots when it needs them.
- A plugin cannot take or change what lies in an open slot. To consume it, it closes the menu and takes the items with `host:inventory/write`.
