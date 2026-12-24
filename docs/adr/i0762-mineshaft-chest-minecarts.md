# i0762. Generated chunks hold the chest minecarts of mineshafts

Status: accepted

## Context

A mineshaft corridor spawns a chest minecart on a rail. Under [ADR 0410](0410-strongholds-and-mineshafts.md) a generated chunk held no entities, so the piece placed the rail, drew the loot seed and spawned nothing. A chunk now carries its minecarts ([ADR i0633](i0633-minecarts.md)), and a world that serves a chunk replays what each decoration changed in it.

## Decision

- The decoration's `ChunkData` keeps a list of chest minecarts, each the block of its rail, a loot table and a seed. `ChunkChanges` carries what a decoration added to it.
- The generator turns the list into the chunk's saved minecarts: at the middle of the rail's block, as vanilla spawns them, with `LootTable` and `LootTableSeed` as the rest of their data. The loot is rolled when the cart is first opened or broken, as for any other cart.
- The list holds chest minecarts only. No other structure entity is added here.

## Consequences

The other entities of structures (elder guardians, shulkers, item frames) still need their own way into `ChunkData`; a general list is worth it when the second kind arrives. `cargo xtask reference-chunks` now copies the entity files of the target chunks, and the structure block parity test compares the chest minecarts. A recording from before this has no entities: the test says so, and the full check asks for a new one.
