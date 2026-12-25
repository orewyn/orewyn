# i1222. The anvil

Status: accepted

## Context

An anvil combines, repairs, enchants and renames for a cost in levels (vanilla's `AnvilMenu`). Its rules read and write item components, which the kernel does not read ([the item stack](0245-the-item-stack.md)), and the enchantment data, which the vanilla providers hold.

## Decision

The rules are one pure function of the kernel (`kernel/inventory/anvil/rules.rs`). It reads and writes a stack through `AnvilFormat`, a part of `ContainerFormat`, and asks the enchantments through `AnvilBook` of `orewyn-shared`, which the loot book implements. Items that repair an item are part of its facts, from the `repairable` component of the item reports.

The screen is a station like the smithing table: its result slot takes a click only when the player has the levels, and taking it pays them, uses up the inputs and wears the block with a chance of 12 %. The text of the name field reaches the kernel as `ClientAction::AnvilName`; the edge filters it as vanilla does and the kernel takes at most 50 characters. A menu of a plugin on an anvil screen keeps its `menu-text` event.

`cargo xtask anvil-record` works cases on a vanilla anvil; a test replays the recording against the pure function.

## Consequences

The costs are checked against vanilla without a client. Enchantments of the second input are applied in the order of their IDs; vanilla's order is that of a hash map, which can change the cost only where the second input holds two enchantments that exclude each other. A `repairable` or `max_damage` component that changes one stack is not read: the item's default counts.
