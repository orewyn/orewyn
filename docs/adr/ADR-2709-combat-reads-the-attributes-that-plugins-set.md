# ADR-2709. Combat reads the attributes that plugins set

## Context

The damage and armour of a hit came from the instance's own tables, so a base that a plugin set on `attack_damage`, `armor`, `armor_toughness` or `knockback_resistance` was held and read back but changed nothing.

## Decision

- A hit reads those four attributes of a player or a mob: the base that a plugin set, else its own, then what the held weapon or the worn armour adds, then the modifiers that plugins added.
- The own `attack_damage` of a mob is that of the bite of its type, and its own `armor` is that of its type.
- Where no plugin changed an attribute, a hit does what it did.

## Consequences

- A mob that does not bite does not start to when a plugin sets its `attack_damage`.
- A hit whose damage a plugin states, as a mob provider's does, keeps that damage.
- The modifiers of an item's own `attribute_modifiers` component still do not count in a hit, though `attribute-value` counts them.
