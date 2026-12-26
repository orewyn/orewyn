# ADR-0487. Item flow is a count of the owners

## Context

An item ledger needs every item made, destroyed or moved between owners, with totals that equal what is there. Slots are written directly in many places of the kernel, so an event raised at each place would miss some.

## Decision

- While a plugin listens to `orewyn:world/item-flow`, the end of each tick counts what every owner holds: players (inventory, ender chest, cursor, station, plugin menu), dropped items and projectiles, minecarts, armour stands, item frames, the gear of mobs and block entities. The events are what two counts differ by, delivered in the next tick.
- A loss at one owner matches a gain of the same item at another as a move. What is left is made (no `from`) or destroyed (no `to`).
- The places that act only name a cause, for an owner and an item. A missing name costs the cause, never the total.
- What comes into memory with its owner is `loaded`, what leaves is `unloaded`, so the first events after a plugin starts to listen carry all that is there.
- An item is its ID and a hash of its changed components. Damage is left out, so wear is no flow.
- The payload is bytes, as that of `orewyn:statistic/change`.

## Consequences

- With a listener each tick visits every owner and compares the bytes of every loaded block entity.
- What is made and destroyed inside one tick is not told. A tick holds one cause for each owner and item.
- Not counted: what storage keeps of entities that the kernel does not run, and players and chunks that are not loaded.
- A player's loss that nothing names is `used` (placing, eating, shooting).
- A plugin that starts to listen while another already does gets no `loaded` events for what was there.
