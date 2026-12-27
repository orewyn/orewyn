# ADR-0735. The provider of mobs carries items and answers clicks

## Context

The mobs of a world are a plugin's ([ADR-0593](ADR-0593-a-plugin-runs-the-mobs-of-a-world.md)), but their minds cannot pick up, throw or trade items, arm a new mob or react to a player's click.

## Decision

- A type lists the loose items that it wants. Its mind is told of the nearest ones and of what its main hand holds, and takes one into an empty hand or throws what it holds. The core checks reach, pickup delay and `mob_griefing`.
- The rules of a type's body ([ADR-0730](ADR-0730-the-provider-of-mobs-gives-the-rules-of-their-bodies.md)) list the gear that a new mob can have. The core rolls it, and it is the gear of every mob ([ADR-0504](ADR-0504-the-gear-of-a-mob.md)).
- A type lists the items that it answers. A click with one goes to the mind, which uses up the item, changes it or does nothing. The core changes the inventory.

## Consequences

- An answer comes in the next tick of the mind. A second click on the mob before it is lost.
- A listed item has no other use on that mob, but for shears on a leashed mob, a name tag, a spawn egg and a lead.
- A mob that takes an item no longer despawns.
- A type wants and answers at most 64 items each and has at most 64 pieces of gear, and a mind is told of at most 8 items within 16 blocks.
- Plugins that provide the contract must be rebuilt.
