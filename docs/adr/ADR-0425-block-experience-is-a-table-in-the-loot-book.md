# ADR-0425. Block experience is a table in the loot book

## Context

Vanilla gives the experience of an ore from the code of its block, not from data that the data generator writes. The kernel knows no vanilla block by itself.

## Decision

- `LootBook::block_experience` answers with the range of points for a block and whether silk touch takes it. `orewyn::vanilla::loot` holds the table.
- The kernel rolls the points with its tick random source, not vanilla's level random source, and drops them as orbs at the middle of the block.
- `orewyn:player/break-block` carries the rolled points in `experience`; a plugin's decision replaces them.

## Consequences

- A new Minecraft version that adds such a block needs a new row; nothing fails on its own.
