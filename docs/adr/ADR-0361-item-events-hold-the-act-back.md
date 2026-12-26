# ADR-0361. Item events hold the act back

## Context

A lobby keeps its hotbar and a minigame keeps tools whole, so plugins must hear and refuse a drop, a pickup, a meal and lost durability.

## Decision

- Four events in `orewyn:player`, each with `cancel` alone: `drop-item`, `pickup-item`, `consume-item` and `damage-item`.
- There is no separate break event: `damage-item` says with `breaks` whether the item would break, and a cancel keeps it whole.
- As for sleep ([ADR-0419](ADR-0419-plugins-decide-sleep.md)), what no plugin watches happens at once. What one watches changes nothing until the event is applied, so no item is ever held outside an inventory or the world. Applying checks again that the item is still there.
- A click that throws is run again when the drop is allowed.
- A refused pickup is not asked again for 10 ticks for that player and item.
- A player dies with what it has, and a closed screen returns what does not fit: neither is a `drop-item`.

## Consequences

- With a plugin on an event, a drop by the drop key happens in the same tick, and a pickup, a meal and lost durability one tick later than in vanilla.
- Only durability that orewyn takes raises `damage-item`.
- What waits is bounded by the packets a client may send in one tick and the item entities in its reach.
