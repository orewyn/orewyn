# ADR-3182. The mind of a mob says which projectiles it turns away

## Context

In vanilla an arrow bounces off a shut shulker and does no harm. The Wither and the breeze also turn projectiles away, each its own kinds and at its own time. [ADR-2883](ADR-2883-the-mind-places-and-opens-a-shulker.md) left open whether the core or the provider of mobs does it.

## Decision

- Which projectiles a mob turns away, and when, is behaviour of its provider ([ADR-0745](ADR-0745-plugins-run-looms-and-cartography-tables.md)). The core has no such rule for a shulker or any other type.
- The core gives the capability: the mind of a mob answers which types of projectiles its mob turns away from now on. The core does the rest in the tick of the hit, with the bounce of an arrow off what cannot be hurt.
- The damage event is not the way. A watched blow is decided a tick later ([ADR-0516](ADR-0516-plugins-hear-the-damage-of-mobs.md)), when the arrow is already gone, and every hit would call the plugin.
- What the look `peek` does to the body, its box and its armour, stays in the core as ADR-2883 says.

## Consequences

- Until the capability is built and a provider uses it, arrows hurt a shut shulker, less its armour.
- A mind that shuts a shulker must also say that it turns arrows away. The two do not follow each other.
- A mind answers once a tick, so a change counts from the hits after its answer.
