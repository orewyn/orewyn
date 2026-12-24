# i0440. Plugins read and change inventories and containers

Status: accepted

## Context

A kit, a shop or a reward needs a plugin to read and write what players carry and what containers hold. The kernel owns every slot ([ADR 0246](0246-the-instance-owns-every-inventory.md)) and applies what plugins ask for after their calls of a tick, so a plugin that reads, then writes back, can act on contents that a player has changed in between. Item components such as names and heads must cross the contract, which has no records ([ADR 0118](0118-host-display.md)).

## Decision

- Two host contracts: `host:inventory/read@0.1.0` (`player`, `selected`, `container`) and `host:inventory/write@0.1.0` (`set`, `give`, `take`, `clear`, `select`, `set-container`, `clear-container`), each with a permission of its own name.
- A stack crosses the boundary as its slot, count, item name, damage and the other components as network NBT in vanilla's stored form, which is what the instance keeps. `orewyn_world::item_stacks` reads and writes it for the host and the SDK. `host:menus@0.2.0` takes the same entries, so a menu shows any component.
- `give`, `take` and the clears are relative and always apply.
- `set` and `set-container` write a slot only while it still holds what the plugin was shown when it called: the published copy that its reads answer from. What earlier calls of plugins did in the same tick does not count, so the last call wins between plugins.
- Player reads and container reads follow every click; other changes to a container are read from the next tick.
- A structure container that nobody has opened reads as empty; a write to it fills it with its loot first, so the write does not lose to the loot later.
- The slots are those of the client's inventory window, 5 to 45. The crafting grid, the cursor and the ender chest are not readable.

## The security questions

- Bytes from outside: items are read with every length checked, at most 256 entries a call, 32 KiB of components a stack, which must be one NBT compound, nested at most 64 deep in the SDK reader.
- Resources: a plugin queues at most 4096 changes of inventories and containers, with 4 MiB of components, in one tick.
- Identity: players are host handles; a region copy reaches only players of its region.
- Plugins: reading needs `host:inventory/read` and writing `host:inventory/write`; decide may only read.
- Files: none. Defaults: nothing is reachable without a permission.

## Consequences

- Writing back, in the same handler, what was read cannot duplicate an item that a player moved.
- The comparison is with what the slot holds at the call, not at an earlier read: a plugin that keeps contents over ticks and writes them later overwrites what is there.
- A move between two places is two writes, each compared alone, so it is not atomic. `take` and `give` are the safe way to pay and reward. A `set` can silently leave a slot alone; a plugin that must know reads again in the next tick.
- What `give` cannot fit is deleted, as for the `give` command, until instances have item entities.
- A plugin cannot read the cursor, so a shop counts what it takes by reading in a later tick.
