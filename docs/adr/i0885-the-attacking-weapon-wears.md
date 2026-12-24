# i0885. A hit that counts wears the weapon that was swung

Status: accepted

## Context

[ADR i0578](i0578-gear-wears-and-health-is-saved.md) wore shields and armour, not the weapon of the attacker.

## Decision

- A blow carries what was swung: the hotbar slot, the item and its cost. The item wears when the blow lands and counts, after `orewyn:player/damage` decided it, through `orewyn:player/damage-item` as every other wear.
- Sweep blows, projectiles and thorns carry nothing, as vanilla costs one swing once. A spear stab carries it for each player that it meets.
- The cost is vanilla's `item_damage_per_attack`, a column of the weapon table. A test compares it with every item report of the extracted data.

## Consequences

- A weapon that leaves its slot in the tick that plugins decide is not worn.
