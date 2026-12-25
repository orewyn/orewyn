# i1013. Menus on other screens, anvil text and stations with no block

Status: accepted

## Context

[ADR 0128](0128-plugin-menus.md) made a menu a chest screen whose items no click moves. Authors also want the other vanilla screens, the text field of the anvil, and working stations without placing a block ([issue 1013](https://github.com/orewyn/orewyn/issues/1013)).

## Decision

- A menu can be on another vanilla screen: `host:menus/write.open-screen` takes its name in the menu registry. The host knows each screen's slot count and refuses a slot outside it. It is still a menu: a click moves nothing, and the screen does no work. The screens that need more than slots (merchant, crafter, lectern) are left out.
- What the player types in the anvil's field raises `orewyn:player/menu-text`, for a text of at most 50 characters, as vanilla takes. The edge then sends the contents again and a level cost of 0, which takes away what the client worked out itself.
- `open-station` opens a crafting table, stonecutter, cartography table, smithing table or the player's ender chest with no block. It is not a menu but an inventory screen of the kernel ([ADR 0246](0246-the-instance-owns-every-inventory.md)): items move, and what lies in the station goes back to the player when it closes. It raises no `container-open` or `container-close`, which name a block; clicks, crafts and drags raise their events with no block.
- Enchanting and the anvil are not stations: they need levels, bookshelves and damage of the block.

## Consequences

- The link between a proxy and a game instance has version 7: an older proxy is not sent a menu on a screen.
- Plugins that subscribe to client events must be built again, because they gained a case.
- Slots that a player may fill are a separate decision ([issue 1014](https://github.com/orewyn/orewyn/issues/1014)).
