# ADR-3726. One description of an entity for advancements

## Context

A deed of a kill or a taming told only the type of the entity, so conditions on its place, distance, gear or variant stayed undecided.

## Decision

The kernel tells a `DeedEntity`: type, place, baby or not, the six slots of its hands and armour, and the variant. It reads it before the gear drops. A deed about one entity carries this, and the instance turns it into the facts of a predicate, with the distance from the player.

## Consequences

Other deeds with mobs (breeding, blows, arrows, bolts) still tell the type alone until they carry it too. The only component told is `<type>/variant`, and the only flag is `is_baby`: a condition on another reads as not met.
