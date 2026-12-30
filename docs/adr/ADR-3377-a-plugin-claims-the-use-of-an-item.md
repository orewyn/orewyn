# ADR-3377. A plugin claims the eating and drinking of an item

## Context

What food and drink do is Fallow's ([ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md)), but the core started a use only for the items in its own food table and applied their effects itself. The start of a use cannot wait for a plugin without a delay in every meal.

## Decision

A manifest claims items in `[plugin.items]`, with the ticks of the use, whether the food bar must have room, and whether the item is used up. It needs the permission `host:items/behaviour`. The kernel starts and times the use from the claim, and `orewyn:player/consume-item` carries the stack with its components. A claimed item that is vanilla food still feeds, but the core gives it no effect, drinks no potion and clears nothing. As for blocks, the last claim wins, and a claimant that cannot load stops the start.

## Consequences

- The claim is static: a plugin cannot give two stacks of one item different times.
- A claimed item is eaten before anything else that the core does with a use of it, such as throwing.
- The client decides what its own player sees. It animates a use only of an item with a `consumable` component, so a plugin that makes another item edible puts that component on the stacks that it gives.
