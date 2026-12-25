# i0848. Block experience is a table in the loot book

Status: accepted

## Context

Vanilla gives the experience of an ore from the code of its block, not from a loot table or any other data that the data generator writes. The kernel knows no vanilla block by itself.

## Decision

- `LootBook::block_experience` answers with the range of points for a block and whether silk touch takes it. `orewyn::vanilla::loot` holds the table, read from vanilla 26.4.1's `Blocks`.
- The kernel rolls the points with its tick random source, not with vanilla's level random source, and drops them as orbs at the middle of the block.
- `orewyn:player/break-block` carries the rolled points in `experience`; a plugin's decision replaces them.

## Consequences

- A new Minecraft version that adds such a block needs a new row; nothing fails on its own.
- The `break-request` record has a new field, so a plugin built before this change must be built again.
- A plugin's points now drop as orbs, where they went straight to the player before.
- A broken furnace drops what it owes for what it cooked ([#1076](https://github.com/orewyn/orewyn/issues/1076)).
