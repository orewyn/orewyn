# ADR-3375. Plugins run what items, tools and hands do in vanilla survival

## Context

[ADR-0745](ADR-0745-plugins-run-looms-and-cartography-tables.md) gives survival behaviour to plugins, also where the client fixes what it does. It names stations only. Whether the core runs what an item, a tool or a hand does was open, and "the client knows it" and "the native code is here" were taken as reasons to build it in the core.

## Decision

- A plugin runs what food and drink do besides feeding, the totem of undying, what shears, buckets, bowls and brushes take from a mob, passing a lead on, what tools and hands do to blocks, the debug stick, the click on a light block, and what a projectile does to the block that it hits.
- The core gives the capability: using an item for its time, the effects themselves, the decision on a death, the body of a mob with its gear and its leash, the clicks, and the flight and hit of a projectile.
- Combat and physics stay in the core ([ADR-0554](ADR-0554-orewyn-is-only-the-core.md)): melee with every weapon, shields, armour, bows, tridents and elytra. So do boats, armour stands, frames and paintings.
- That the client knows a behaviour, that the item data holds its rule, that native code for it exists, or that a table names the core as its owner is no reason to build it in the core.
- Native code for such a behaviour stays, with fixes for its bugs, until a plugin runs the same. Nothing is added to it.

## Consequences

- Where another record puts one of these behaviours in the core, such as [ADR-3028](ADR-3028-the-owner-shears-the-armour-off-a-pet.md), its code leaves with the rest.
- Once the native code has left, such an item does nothing on an instance with no plugin for it.
- A behaviour whose capability is missing waits for the capability.
