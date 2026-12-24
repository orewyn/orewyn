# i0799. Arrows and tridents raise the item events

Status: accepted

## Context

[ADR i0514](i0514-item-events-hold-the-act-back.md) left two acts without an event: picking up an arrow or a trident, and the durability that a thrown trident loses. An arrow is not an item entity, and the worn trident is the copy that flies, not a stack in the inventory.

## Decision

- Both raise the existing events, `pickup-item` and `damage-item`, with no new fields.
- While `damage-item` is watched, the trident is thrown unworn and the wear is added to the flying one when the event is applied. A cancel has nothing to undo. Holding the whole throw back instead would delay the flight by a tick.
- A trident on its way back is not asked for its reach again when the pickup is applied: it moves blocks in a tick and would fly through its thrower for ever.
- An arrow that only a creative player picks up carries no item, so the event names `minecraft:arrow` or `minecraft:trident`.

## Consequences

- A thrower who dies or leaves in the tick of the throw leaves a trident that is not worn.
- The six questions of the [security standards](../design/security.md): no new packet, host import, file, listener, queue or config key. What waits is bounded as in ADR i0514.
