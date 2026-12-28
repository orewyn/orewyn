# ADR-0757. Plugins reach every item slot by the names of /item

## Context

A plugin that provides `/item` reached the window slots of a player, containers and the six equipment slots of an entity, and could read none of the last ([#2425](https://github.com/orewyn/orewyn/issues/2425)). `host:nbt` cannot fill the gap: the cursor and the crafting grid are not saved, and stands, frames and carts are not in the entity store.

## Decision

`host:inventory` reads all slots of one entity by UUID (`read.slots`) and sets one slot (`write.set-slot`). The slots have the names of `/item`; `orewyn_shared::world::item_slots` is the one table of names and wire numbers. A read is answered after the plugin calls of the tick, with every slot that the entity has, so a plugin expands `container.*` and knows a missing slot from an empty one. The core holds the sizes of the `Inventory` of villagers, wandering traders, piglins, pillagers and allays, which are facts of vanilla's save format.

## Consequences

- A write overwrites. It has no "only if unchanged" check, unlike `set` and `set-container`.
- A `villager.` slot is saved with a `Slot` key, which vanilla ignores: vanilla packs the list from the first slot.
- A player has no `armor.body` or `saddle` slot: the kernel shows neither for a player.
- `equip_any`, `dress_stand` and `set_frame` stay.
