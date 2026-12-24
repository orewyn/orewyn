# i0492. A placed block takes its item's data

Status: accepted

## Context

The pick key gives a creative client an item with the block entity's data (ADR i0410), and a creative client can put any components into a slot. Placing only filled containers.

## Decision

- `ContainerFormat::filled_by_item` applies an item's components to the block entity of any type, as the reverse of `picked`: `block_entity_data` first, only for its own type, then the components that the type reads. The others stay in the block entity's `components`, as vanilla keeps them.
- The item's `block_state` properties are applied to the placed state.
- The types whose `onlyOpCanSetNbt` is true (command block, lectern, signs, spawners) take `block_entity_data` only from an operator in creative mode. The list is in `kernel/blocks/game_master.rs`, beside the game master blocks, and was read from the server of 26.4.1.

## Consequences

A creative player can set the NBT of any other block entity, as on vanilla; the size of an item's components bounds it. A new block entity type of a later release that only operators may set, or that has slots without a screen, needs a line in the kernel. `container_loot` is not turned into a loot table yet.
