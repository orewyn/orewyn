# ADR-0339. Plugins read and change inventories and containers

## Context

The kernel owns every slot ([ADR-0175](ADR-0175-the-instance-owns-every-inventory.md)) and applies what plugins ask for after their calls, so a plugin that reads and then writes back can act on contents that a player has changed in between.

## Decision

- Two host contracts, `host:inventory/read` (`player`, `selected`, `container`) and `host:inventory/write` (`set`, `give`, `take`, `clear`, `select`, `set-container`, `clear-container`), each with a permission of its own name. Decide may only read.
- A stack crosses the boundary as its slot, count, item name, damage and the other components as network NBT in vanilla's stored form. `host:menus` takes the same entries, so a menu shows any component.
- `give`, `take` and the clears are relative and always apply.
- `set` and `set-container` write a slot only while it still holds what the plugin was shown when it called: the published copy that its reads answer from. What earlier calls of plugins did in the same tick does not count, so the last call wins between plugins.
- Player reads and container reads follow every click; other changes to a container are read from the next tick.
- A structure container that nobody has opened reads as empty; a write to it fills it with its loot first, so the write does not lose to the loot later.
- The slots are those of the client's inventory window, 5 to 45. The crafting grid, the cursor and the ender chest are not readable.
- Limits: at most 256 entries a call; 32 KiB of components a stack, which must be one NBT compound, nested at most 64 deep in the SDK reader; a plugin queues at most 4096 changes, with 4 MiB of components, in one tick.
- Players are host handles.

## Consequences

- Writing back in the same handler what was read cannot duplicate an item that a player moved. A plugin that keeps contents over ticks and writes them later overwrites what is there.
- A move between two places is two writes, each compared alone, so it is not atomic. `take` and `give` are the safe way to pay and reward.
- A `set` can silently leave a slot alone; a plugin that must know reads again in the next tick.
- What `give` cannot fit drops at the player's feet.
