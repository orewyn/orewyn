# ADR-0429. A hit that counts wears the weapon that was swung

## Context

Vanilla wears the attacker's weapon too.

## Decision

- A blow carries what was swung: the hotbar slot, the item and its cost. The item wears when the blow lands and counts, after `orewyn:player/damage` decided it, through `orewyn:player/damage-item` as other wear.
- Sweep blows, projectiles and thorns carry nothing, as vanilla costs one swing once. A spear stab carries it for each player that it meets.
- The cost is vanilla's `item_damage_per_attack`, a column of the weapon table.

## Consequences

- A weapon that leaves its slot in the tick that plugins decide is not worn.
