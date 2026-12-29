# ADR-2592. Food heals a tamed mob by a rule

## Context

A provider could not have a tamed mob heal by food: feeding only breeds or grows, and `MobAction` and `MobSenses` carry no health. A type that listed an item in `eats` also let a wild one fall in love by it. Which food heals which mob is gameplay, so it is the provider's, and the instance keeps the body ([ADR-0730](ADR-0730-the-provider-of-mobs-gives-the-rules-of-their-bodies.md)).

## Decision

- `MobRules::healing` lists items, each with the health that it gives back. Using one on a tamed mob that is hurt heals it and uses the item up. Any player can do it.
- A mob that was not hurt takes the item as food only if its type eats it.
- `MobRules::tamed_food` has a wild one take no food.

## Consequences

- The mind does not hear of the food. A mob that refuses to be healed by it, such as an angry one, needs a later rule.
- A wild mob cannot be healed by food. A rule for that, as for a vanilla horse, needs a flag on `Healing`.
- A plugin that was built before must be built again, as the bytes of `MobRules` changed.
