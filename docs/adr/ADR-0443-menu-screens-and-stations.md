# ADR-0443. Menus on other screens, anvil text and stations with no block

## Context

A menu is a chest screen whose items no click moves ([ADR-0099](ADR-0099-plugin-menus.md)). Authors also want the other vanilla screens, the anvil's text field and working stations without a placed block.

## Decision

- `host:menus/write.open-screen` takes a name of the menu registry. The host knows each screen's slot count and refuses a slot outside it. It is still a menu: a click moves nothing, and the screen does no work. Screens that need more than slots (merchant, crafter, lectern) are left out.
- What the player types in the anvil's field raises `orewyn:player/menu-text`, for at most 50 characters, as vanilla takes. The edge then sends the contents again and a level cost of 0.
- `open-station` opens a crafting table, stonecutter, cartography table, smithing table or the player's ender chest with no block. It is an inventory screen of the kernel ([ADR-0175](ADR-0175-the-instance-owns-every-inventory.md)), not a menu: items move, and what lies in the station goes back to the player when it closes. It raises no `container-open` or `container-close`, which name a block; clicks, crafts and drags raise their events with no block.
- Enchanting and the anvil are not stations: they need levels, bookshelves and damage of the block.
