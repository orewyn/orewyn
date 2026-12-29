# ADR-2593. The armour of a pet is a rule of its type

## Context

Only `Mount::wears` filled the body slot, which is for mounts, and nothing moved damage to worn armour or repaired it. A provider could not give a wolf its armour. Which mob wears what is gameplay, so it is the provider's, and the instance keeps the body ([ADR-0730](ADR-0730-the-provider-of-mobs-gives-the-rules-of-their-bodies.md)).

## Decision

- `MobRules::armor` names the items that are the armour of a type, and the items that repair them with the durability and the sound of each.
- Only the owner of a grown tamed mob puts one on, and only with the body slot empty. Only the owner repairs it.
- While the mob wears such an item, a hit takes a point of its durability for each started point of damage, before armour values and effects, and no health. A hit that wears it out goes no further.
- Damage types in `#bypasses_wolf_armor` reach the mob, as that tag is what the data has for this.

## Consequences

- The owner cannot take the armour off with shears. It drops when the mob dies. A later rule can add that.
- The mind does not hear of the armour or of a repair, and a repair needs no sitting mob.
- An item without durability takes no hit.
- A plugin that was built before must be built again, and set `armor` where it names every field of `MobRules`.
