# ADR-2885. Combat poses of monsters are keys of their looks

## Context

A provider of mobs runs the monsters of a world, but no key of their looks showed how they fight ([ADR-0726](ADR-0726-the-provider-of-mobs-sets-how-they-look.md)).

## Decision

The appearance table gets one key for each synchronised value of vanilla 26.4.1: `aggressive`, `charging_crossbow`, `spell`, `celebrating`, `dancing`, `drinking` and `charging`. Raised arms and a drawn bow are both `aggressive`, because vanilla clients pick the arms from that flag and the item in the hand. A provider of mobs and an NPC take the same keys.

## Consequences

The keys change only what clients see. The attack, the spell and the drink are the provider's to run.
