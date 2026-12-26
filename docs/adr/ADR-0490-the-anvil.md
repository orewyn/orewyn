# ADR-0490. The anvil

## Context

Vanilla's anvil rules read and write item components, which the kernel does not read ([ADR-0174](ADR-0174-the-item-stack.md)), and the enchantment data, which the vanilla providers hold.

## Decision

- The rules are one pure function of the kernel (`kernel/inventory/anvil/rules.rs`). It reads and writes a stack through `AnvilFormat`, a part of `ContainerFormat`, and asks the enchantments through `AnvilBook` of `orewyn-shared`, which the loot book implements. Items that repair an item come from the `repairable` component of the item reports.
- The screen is a station like the smithing table: the result slot takes a click only when the player has the levels, and taking it pays them, uses up the inputs and wears the block with a chance of 12 %.
- The name field reaches the kernel as `ClientAction::AnvilName`; the edge filters it as vanilla does and the kernel takes at most 50 characters. A plugin's menu on an anvil screen keeps its `menu-text` event.

## Consequences

- Enchantments of the second input apply in the order of their IDs, not vanilla's hash order, which can change the cost only where it holds two that exclude each other.
- A `repairable` or `max_damage` component changed on one stack is not read: the item's default counts.
