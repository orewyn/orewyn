# ADR-3028. The owner of a pet shears its armour off if its rules say so

## Context

The armour of a tamed mob came off only when it wore out or the mob died ([ADR-2593](ADR-2593-the-armour-of-a-pet-is-a-rule.md)). Which mob can be dressed and undressed is gameplay, so the provider says it.

## Decision

- `BodyArmor::shears_off` holds the sound of shears that take the armour off. Without it, shears do not.
- Only the owner takes it off, not while sneaking, and armour with the curse of binding only in creative mode. The armour drops with its damage and the shears wear by one.
- `shear-entity` is raised with the armour as the drop, as for every use of shears on a mob by a player.

## Consequences

- A dispenser does not take it off.
- The sound is a rule, not read from the item, so a provider states it for all the armour of a type.
- A plugin that was built before must be built again, and set `shears_off` where it names every field of `BodyArmor`.
