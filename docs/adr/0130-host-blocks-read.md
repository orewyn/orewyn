# 0130. The host contract `host:blocks/read`

Status: accepted (numbered 0119 until ADR 0126 made numbers unique)

## Context

Plugins need to read the world's blocks, biomes and heights: a build tool checks what it replaces, a spawn plugin looks for ground, and an `example:flat` style generator test checks its own output. Track A of the overworld milestone asks for `host:blocks/read` and `orewyn::blocks`. Host contract values have no records, and arguments never carry raw IDs ([ADR 0118](0118-host-display.md) uses byte lists for the same reason).

## Decision

- A new host contract package `host:blocks@0.1.0`, interface `read`, with the permission `host:blocks/read`. The `world-plugin` world imports it.
- `state-id(state: string)` and `state-name(state: u32)` convert between the name of a block state (`minecraft:oak_log[axis=y]`) and the ID of the vanilla block report, which the Java client also uses. A name without properties is the block's default state.
- `blocks(world, positions)` and `biomes(world, positions)` take positions as 12 bytes each (three little-endian `s32`) and answer one little-endian `u32` for each, `0xFFFFFFFF` where the chunk is not loaded. `height(world, kind, columns)` takes two `s32` for each column and answers one `s32` each, `i32::MIN` where nothing is loaded; the kinds are the wire kinds 1, 3, 4 and 5.
- A read never loads a chunk and never waits. The kernel publishes a snapshot of each world's chunks that reached `full` after a tick changed them, behind a read lock, so plugin calls (which run on pool threads) never touch the chunk manager. A read sees the chunks as of the end of the last tick that changed them.
- The SDK wraps it as `orewyn::blocks`: `BlockState`, `BiomeId`, `HeightKind` and `Ctx::{block_state, block_state_name, block, blocks, biomes, height}`.
- The host reads the block registry from the first world with a chunk generator. `ponytail:` one registry for all worlds, which is right while the platform supports one game version. Upgrade path: a registry for each world's dimension type.
- `ponytail:` there are no writes (`host:blocks/write`, with the command buffer and light and heightmap updates) and no read of block entities yet; they come with the block-change track. The SDK test harness has no `observe_block` yet; the end-to-end test is `plugins/blocks.rs`, with the `test:blocks` plugin.

## Consequences

A plugin reads a thousand positions in one call. The batching and the bytes are a contract: a change needs a new version of `host:blocks`. When contract values gain records, a record can replace the bytes without changing the SDK's API.
