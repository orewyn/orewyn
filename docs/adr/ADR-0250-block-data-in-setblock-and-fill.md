# ADR-0250. `setblock` and `fill` take block data

## Context

The `{...}` data of a block is NBT written as text, and it comes from the sender of the command.

## Decision

- The reader of NBT text is `orewyn::wire`'s `snbt`, shared with the block predicates of item components. It stops at vanilla's depth of 512.
- The kernel knows no NBT. `ContainerFormat` of `orewyn::model` reads the text and builds the block entity. The block entity type of each block comes from `reports/block_entities.json`.
- As in vanilla, the data replaces what the block entity held, a block without a block entity ignores it, and a filter of `fill` matches a part of the data.
- A tag has the memory budget of NBT from the network, 2 MiB. A console line over 2 MiB of text is refused before it is parsed. One `fill` writes at most 32 MiB of block data, checked before any block is written; vanilla has no such limit.
- Both commands need operator level 2.

## Consequences

The data of a loot table or a spawner is stored as written and is not checked against the block entity's type. A filter compares a running furnace with what its chunk last stored.
