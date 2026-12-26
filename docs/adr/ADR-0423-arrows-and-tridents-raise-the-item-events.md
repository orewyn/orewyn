# ADR-0423. Arrows and tridents raise the item events

## Context

Picking up an arrow or trident and the wear of a thrown trident are item acts ([ADR-0361](ADR-0361-item-events-hold-the-act-back.md)), but an arrow is no item entity and the worn trident is the copy that flies.

## Decision

- Both raise the existing events, `pickup-item` and `damage-item`, with no new fields.
- While `damage-item` is watched, the trident is thrown unworn and the wear is added to the flying one when the event is applied. Holding the throw back would delay the flight by a tick.
- A trident on its way back is not asked for its reach again when the pickup is applied: it would fly through its thrower for ever.
- An arrow that only a creative player picks up carries no item, so the event names `minecraft:arrow` or `minecraft:trident`.

## Consequences

- A thrower who dies or leaves in the tick of the throw leaves a trident that is not worn.
