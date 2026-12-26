# ADR-0426. Buckets and lighting have their own events

## Context

`orewyn:player/place-block` is about block items only ([ADR-0358](ADR-0358-break-and-place-events-hold-the-act-back.md)), and `use-on-block` and `use-item` say what a client claims, not what changes. A protection plugin must refuse what a bucket, flint and steel or a fire charge changes.

## Decision

- Two events in `orewyn:player`, `use-bucket` and `ignite`, each with the field `cancel`. They carry the held item and each block that changes, with its state and the state it gets. TNT that is lit turns to air.
- The kernel raises them after its own checks, from what the block provider answers: a use of the item, or a click on a block that takes it, such as a cauldron. A click that leaves the item alone raises none.
- They hold the act back as break and place do: what no plugin watches happens at once, and what one watches changes nothing until the event is applied.

## Consequences

- A watched use happens one tick later than in vanilla.
- Dispensers, mobs, milking and fire that spreads raise neither event.
