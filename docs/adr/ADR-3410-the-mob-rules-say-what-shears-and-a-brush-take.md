# ADR-3410. The mob rules say what shears and a brush take

## Context

The provider of mobs gives the rules of their bodies ([ADR-0730](ADR-0730-the-provider-of-mobs-gives-the-rules-of-their-bodies.md)), but the worn item that shears take and the scute that a brush takes were fixed in the core. A dispenser cannot ask a plugin: it pays for its use in the same tick.

## Decision

- A shearing rule may name a gear slot, and one item of it. Shears then take what the mob wears there instead of rolling the loot table.
- A brushing rule names the item that drops, its sound and the wear of the brush. A type without one gives nothing.
- A world whose mobs are not a plugin's keeps the vanilla rules.

## Consequences

- Plugins that provide the mob contract must be rebuilt, and name these rules to keep them.
- The sound and the drop height of shears stay the core's, by type.
