# i0849. Events for buckets and lighting

Status: accepted

## Context

`orewyn:player/place-block` is about block items only ([ADR i0511](i0511-break-and-place-events-hold-the-act-back.md)). A protection or minigame plugin also needs to refuse what a bucket, flint and steel or a fire charge changes. `use-on-block` and `use-item` say what a client claims, not what changes.

## Decision

- Two events in `orewyn:player`: `use-bucket` and `ignite`, each with the field `cancel`. They carry the held item and each block that changes, with its state and the state it gets. TNT that is lit turns to air.
- The kernel raises them after its own checks, from what the block provider answers: a use of the item, or a click on a block that takes it, such as a cauldron. A click that leaves the item alone, such as on a door, raises none.
- They hold the act back as break and place do: what no plugin watches happens at once, and what one watches changes nothing until the event is applied.

## Consequences

- While watched, the use happens one tick later than in vanilla.
- The world-plugin body has two new cases, so a plugin built before this change must be built again.
- Dispensers, mobs, milking and fire that spreads raise neither event.
- The six questions of the [security standards](../design/security.md): no new packet, host import, file, listener, queue or config key. What waits is bounded as for break and place.
