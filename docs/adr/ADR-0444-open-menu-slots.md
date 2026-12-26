# ADR-0444. A player fills and empties the open slots of a menu

## Context

Shops that buy, recyclers, trade windows and kit editors need slots that the player puts items into. The edge holds a menu, but the kernel owns every inventory ([ADR-0175](ADR-0175-the-instance-owns-every-inventory.md)).

## Decision

- `host:menus/write.open-with-slots` opens a menu with a list of open slots, and `slot-items` reads what lies in them.
- A menu with an open slot is an inventory screen of the kernel, as a station is, with the click rules of every other screen.
- A locked slot is, to those rules, an empty output slot. What the plugin shows in it is added only to what the client is sent, so no click can copy a plugin's item.
- An open slot holds no item of the plugin: that would give items with the permission for menus.
- What lies in the open slots goes back to the player when the screen closes, however it closes; it is dropped if the inventory is full.
- `menu-click` is raised for every left, right or shift click on a slot of the menu, after the click moved what it moves. `menu-closed` follows the rules of other menus. The plugin reads the contents with a call, not from the event.
- An anvil has no open slots, because only the edge reads its text field. A dead player gets no menu with open slots.

## Consequences

- A click in such a menu also raises `orewyn:player/container-click` and the drag and drop events, with no block.
- A plugin is not told of a shift click from the player's own inventory into the menu.
- A plugin cannot take or change what lies in an open slot. To consume it, it closes the menu and takes the items with `host:inventory/write`.
