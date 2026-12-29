# ADR-2727. A plugin places a minecart from its item

## Context

A plugin that takes over the placing of a minecart could name only its type and position ([ADR-0692](ADR-0692-what-plugins-make-belongs-to-the-core.md)), so the item's custom name and `entity_data` were lost ([#2727](https://github.com/orewyn/orewyn/issues/2727)).

## Decision

`host:entities/write` gets `spawn-minecart-from`, which takes the item as `spawn-item` does. The item gives the type of the cart, its `custom_name`, and over that its `entity_data` when the data is for that type, as vanilla does. `spawn-minecart` stays as it is. Clients are told the `CustomName` and `CustomNameVisible` of every minecart, also of one that a world already held. Which item places a cart, and where, stays with the plugin.

## Consequences

- The keys `id`, `UUID`, `Pos`, `Motion`, `Rotation` and `Passengers` of `entity_data` are not taken: the cart stands at rest where the plugin puts it, with no rider.
- A minecart that the core places from the item of a player or a dispenser does not keep the name.
- A broken cart drops an item without the name, and the screen of a cart shows the title of its type.
