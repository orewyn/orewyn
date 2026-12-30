# ADR-2886. What an enderman carries is a look, saved by its name

## Context

Fallow's endermen need to show the block that they carry and an open mouth. The other looks are saved as the client takes them, but a block state ID is numbered anew by an update, and vanilla saves this block in `carriedBlockState`.

## Decision

`carried_block` and `angry` are keys of the looks of a mob and of an NPC ([ADR-0726](ADR-0726-the-provider-of-mobs-sets-how-they-look.md)). The carried block is also written to `carriedBlockState` when the mob is saved, and read from it when the mob is loaded, which wins over the saved ID.

## Consequences

A vanilla world shows its endermen with their blocks, and vanilla reads ours. A block name that the server does not know is shown as nothing and stays in the saved data. The stare of vanilla's enderman is not a key.
