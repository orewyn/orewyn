# i0505. Block loot drops from the kernel, not from the block providers

Status: accepted

## Context

Blocks disappear in several places: a player's dig, a neighbour update, a command, and the ticks of fluids and growth. The providers that decide those changes know nothing of items or loot.

## Decision

- The dig drops the loot itself, with the held tool, when the player could harvest the block.
- A block that a neighbour update or `setblock destroy` removes is listed in the changes of the tick, and drops at the end of the tick without a tool.
- A shulker box keeps its own drop with its contents, and rolls no table.
- The block entity is not in the context.

## Consequences

The providers stay free of items. Blocks that a scheduled or random tick removes (washed away, decayed) drop nothing until those paths list them too. A named container drops without its name.
