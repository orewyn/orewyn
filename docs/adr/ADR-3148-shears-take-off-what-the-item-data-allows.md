# ADR-3148. Shears take off what the item data allows

## Context

The `equippable` component of an item says whether shears take it off (`can_be_sheared`) and how that sounds. The client acts on it by itself, and the instance read it nowhere, so a saddle or horse armour stayed on until the mob died.

## Decision

- Shears in the hand take the first such item off any mob, in vanilla's order of slots, as the instance already follows `equippable` to put items on. The item data is the rule, so the core holds no list of items.
- As in vanilla: not while sneaking, not off a mob with a rider or off a trader, off a wolf only by its owner, and what has the curse of binding only in creative mode. The item drops with its components and the shears wear by one.
- Body armour that the rules of a type name stays with [`BodyArmor::shears_off`](ADR-3028-the-owner-shears-the-armour-off-a-pet.md).
- `shear-entity` is raised with the item as the drop, and the shearing tells the player's advancements (`player_sheared_equipment`).

## Consequences

- A plugin stops it through `shear-entity`; a provider of mobs has no rule of its own for it.
- A dispenser does not take gear off, as in vanilla.
- A stack whose `equippable` component differs from that of its item is not read, as for putting it on.
