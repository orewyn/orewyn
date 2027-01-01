# ADR-3651. The owner of an item limits who picks it up

## Context

Vanilla saves an `Owner` with an item that is meant for one player, such as what `/give` drops because the inventory is full. Orewyn runs the pickup of dropped items, and a plugin can place an item with an `Owner`. [ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md) does not say who applies that owner.

## Decision

- The pickup of the core honours the owner of an item entity: a player who is not the owner does not take it. An item without an owner goes to any player, as before.
- Two items merge only when both have the same owner or both have none.
- The owner limits players alone. Mobs and hoppers take the item as they take any other, as in vanilla.
- The core never gives an item an owner by itself. A plugin does, and so the plugin decides what is reserved and for whom. That is the part that Fallow owns for the vanilla commands and rewards.
- `orewyn:player/pickup-item` is not raised for a player whom the owner keeps from the item.

## Consequences

- This is a capability of the dropped items that the core already runs, such as a prize or a drop for one player in a minigame. It is no survival rule, and a plugin could not build it on the event: the event does not name the item entity, makes every pickup one tick later, and has no say in merging.
- An owner who never comes back does not free the item. It despawns as any other.
- A plugin cannot let a second player take an owned item by answering the event.
