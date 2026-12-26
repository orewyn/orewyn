# ADR-0101. `host:blocks/read` reads loaded chunks and never waits

## Context

Plugins read blocks, biomes and heights, and contract values have no records.

## Decision

- `host:blocks`, interface `read`, needs the permission `host:blocks/read`. `state-id` and `state-name` convert between a block state name and the ID of the block report. A name without properties is the default state.
- `blocks` and `biomes` take positions as 12 bytes each (three little-endian `s32`) and answer one little-endian `u32` each, `0xFFFFFFFF` where the chunk is not loaded. `height` takes two `s32` for each column and answers one `s32` each, `i32::MIN` where nothing is loaded.
- These reads never load a chunk and never wait. They see a published copy of the chunks that reached `full`, so plugin calls never touch the chunk manager.

## Consequences

- The batching and the bytes are a contract: a change needs a new version of `host:blocks`.
- There is one block registry for all worlds.
