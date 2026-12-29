# ADR-2597. A breeding rule can drop an item instead of a baby

## Context

A breeding always made a baby, so a provider could not have a sniffer lay its egg. It dropped the egg itself, and the player got no `animals_bred` statistic and no advancement. The instance keeps the body of a mob, and the provider gives its rules ([ADR-0730](ADR-0730-the-provider-of-mobs-gives-the-rules-of-their-bodies.md)).

## Decision

- `Breeding::item` names an item. With it, a breeding drops one of the item where the parent that names the mate stands, and spawns no baby.
- Everything else of a breeding is the same: both parents rest and show hearts, the experience follows the game rule `mob_drops`, and the player who fed them gets the statistic and the advancement trigger.
- The item drops also while `mob_drops` is off, as the egg of a vanilla sniffer does.

## Consequences

- The drop is one item without components and without a sound of its own. A provider that needs more needs a later rule.
- A mind that duplicates its mob still gets a second mob.
- A plugin that was built before must be built again, and set `item` where it writes a `Breeding`.
