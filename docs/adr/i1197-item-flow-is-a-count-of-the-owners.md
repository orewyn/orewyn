# i1197. Item flow is a count of the owners

Status: accepted, with [i1400](i1400-every-source-of-an-item-is-named.md)

## Context

An item ledger ([orewyn/assay#21](https://github.com/orewyn/assay/issues/21)) needs every item that is made, destroyed or moved between owners, with its cause, and totals that equal what is there. Slots are written directly in about a hundred places of the kernel, with no one way to change them, so an event raised by each of those places would miss the next one that is added.

## Decision

- While a plugin listens to `orewyn:world/item-flow`, the end of each tick counts what every owner holds: players (inventory, ender chest, cursor, station, plugin menu), dropped items and projectiles, minecarts, armour stands, item frames, the gear of mobs and block entities. The events are what two counts differ by, delivered in the next tick.
- A loss at one owner matches a gain of the same item at another as a move. What is left is made (no `from`) or destroyed (no `to`).
- The places that act only name a cause, for an owner and an item. A missing name costs the cause, never the total.
- What comes into memory with its owner is `loaded`, what leaves is `unloaded`. So the first events after a plugin starts to listen carry all that is there, and a sum of the events needs no other baseline.
- An item is its ID and a hash of its changed components. Damage is left out, so that wear is no flow.
- The payload is bytes, like that of `orewyn:statistic/change`, so no plugin has to be built again.

## Consequences

- With no listener the host checks once a tick whether one exists, and does no other work.
- With a listener each tick visits every owner and compares the bytes of every loaded block entity. A count of only what was written needs one way to write items first.
- What is made and destroyed inside one tick is not told. A tick can hold one cause for each owner and item.
- Not counted: items inside items (shulker boxes, bundles, loaded crossbows), what storage keeps of entities that the kernel does not run, and players and chunks that are not loaded.
- A player's loss that nothing names is `used` (placing, eating, shooting). The crafter and the dispenser name no cause yet: their flows are `other`.
- A plugin that starts to listen while another already does gets no `loaded` events for what was there.
- The six questions of the [security standards](../design/security.md): no new packet, host import, file, listener, queue or config key. A tick raises at most one event for each pair of owners, item and cause that changed, which the packets that a client may send in one tick and the loaded world bound.
