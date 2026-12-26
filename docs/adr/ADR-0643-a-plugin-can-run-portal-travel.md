# ADR-0643. A plugin can run portal travel

## Context

Portal travel and the search for the partner portal are vanilla survival behaviour, which belongs in a plugin. [ADR-0244](ADR-0244-plugins-decide-portal-travel.md) raises the portal event only for a portal with a linked world, so a plugin cannot take over the travel of the others.

## Decision

- `orewyn:player/portal` is raised for every portal that a player is ready to travel through. `to` is empty when no world is linked, and a travel whose `to` stays empty does nothing. This replaces the condition of [ADR-0244](ADR-0244-plugins-decide-portal-travel.md).
- `host:blocks/read.find-points` finds points of interest of a kind in a world, in loaded and in stored chunks, and answers in the next tick. It generates, loads and saves nothing. A radius is at most 128 blocks and a plugin searches at most 4 times in one tick.
- A player that a plugin moves into a portal, in its world or another, does not travel until it has left the portal.
- A use with the off hand that holds an item reaches the plugin that claims the block, and the `use-block` hook says which hand it was.

## Consequences

- Stored points are read on the tick thread, as `fetch` reads chunks.
- A plugin builds a portal by setting blocks, which needs the chunks loaded.
- The off hand places no blocks and uses no unclaimed block.
- `use-block` has a new argument, so a block plugin must be built again.
