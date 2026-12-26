# ADR-0353. Block loot drops from the kernel, not from the block providers

## Context

Blocks disappear through digs, neighbour updates, commands, fluids and growth, and the providers that decide those changes know nothing of items or loot.

## Decision

- The dig drops the loot itself, with the held tool, when the player could harvest the block.
- A block that breaks without a player, such as by a neighbour update, `setblock destroy`, decay or washing away, is listed in the changes of the tick and drops at the end of the tick without a tool.
- A shulker box and a decorated pot drop themselves with what they keep, and roll no table.
