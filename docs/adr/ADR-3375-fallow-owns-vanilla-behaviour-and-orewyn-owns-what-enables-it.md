# ADR-3375. Fallow owns vanilla behaviour, and Orewyn owns what enables it

## Context

[ADR-0554](ADR-0554-orewyn-is-only-the-core.md) makes Orewyn only the core, and [ADR-0745](ADR-0745-plugins-run-looms-and-cartography-tables.md) gives survival behaviour to plugins. Neither says who owns what an item, a tool or a hand does, and "the client knows it" and "the native code is here" were taken as reasons to build such behaviour in the core.

## Decision

- Orewyn and Fallow do not overlap. Fallow is the set of plugins that brings vanilla survival. Orewyn is the platform that makes it possible.
- **Fallow owns vanilla behaviour**: every rule of survival and gameplay. That is world generation, the minds of mobs, growth, redstone, stations and recipes, hunger, the day cycle, portals, loot, advancements and the vanilla commands. It is also:
  - what food and drink do, and the totem of undying;
  - what shears, buckets, bowls and brushes take from a mob, and passing a lead on;
  - what tools and hands do to blocks, the debug stick, and the click on a light block;
  - what a projectile does to the block that it hits.
- **Orewyn owns enablement**: the protocol, worlds and their storage, the tick, the plugin host, the SDK, and the engines that plugins fill with content. For the behaviours above it gives the use of an item for its time, the effects themselves, the decision on a death, the body of a mob with its gear and its leash, the clicks, and the flight and hit of a projectile.
- **Movement, physics and combat are the exceptions**, and Orewyn runs them: collision, fluids, riding, boats, elytra, melee with every weapon, shields, armour, bows and tridents. Armour stands, frames and paintings are entities of the core too.
- A behaviour that Fallow provides or could provide is never built in Orewyn. When a plugin lacks something for it, Orewyn gets that as a general capability that every plugin can use.
- None of these is a reason to build a behaviour in Orewyn: the client knows it, the item data holds its rule, native code for it is already here, or a table names Orewyn as its owner.
- Native code of such a behaviour stays, with fixes for its bugs, until Fallow runs the same. Nothing is added to it. Then it is removed.

## Consequences

- Where another record puts one of these behaviours in the core, such as [ADR-3028](ADR-3028-the-owner-shears-the-armour-off-a-pet.md), its code leaves with the rest.
- An instance without plugins has no survival: an item, a tool or a block of the first list does nothing on it once the native code has left.
- A behaviour whose capability is missing waits for the capability.
- Where it is unclear who owns a behaviour, that is decided before it is built.
