# i0514. Item events hold the act back

Status: accepted

## Context

A plugin saw container clicks and nothing else that happens to an item. A lobby keeps its hotbar, and a minigame keeps tools whole, so they must hear and refuse a drop, a pickup, a meal and lost durability.

## Decision

- Four events in `orewyn:player`, each with `cancel` alone: `drop-item`, `pickup-item`, `consume-item` and `damage-item`.
- There is no separate break event: `damage-item` says with `breaks` whether the item would break, and a cancel keeps it whole.
- As for sleep ([ADR i0737](i0737-plugins-decide-sleep.md)), what no plugin watches happens at once. What one watches changes nothing until the event is applied, so no item is ever held outside an inventory or the world. Applying checks again that the item is still there.
- A click that throws is run again when the drop is allowed, as a craft is.
- A refused pickup is not asked again for 10 ticks for that player and item, so that an item in reach does not raise an event in every tick.
- A player dies with what it has, and a closed screen returns what does not fit: neither is a `drop-item`.

## Consequences

- With a plugin on an event, a drop by the drop key happens in the same tick, and a pickup, a meal and lost durability one tick later than in vanilla.
- The world-plugin body has four new cases, so a plugin built before this change must be built again.
- Only durability that orewyn takes raises `damage-item`: armour, shields, attacks, shears and fishing rods do not wear yet. The copy of a trident that is thrown wears without an event, and picking up an arrow or a trident raises no `pickup-item`.
- The six questions of the [security standards](../design/security.md): no new packet, host import, file, listener, queue or config key. What waits is bounded by the packets a client may send in one tick and the item entities that lie in its reach, and is gone after that tick's or the next tick's events.
