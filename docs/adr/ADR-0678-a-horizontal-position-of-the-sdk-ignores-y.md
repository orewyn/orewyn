# ADR-0677. A horizontal position of the SDK ignores y

## Context

Every position of the SDK is a `BlockPos`, a `ChunkPos`, a `Vec3` or a `Rotation` ([ADR-0671](ADR-0671-the-api-of-the-sdk-has-one-form-for-each-idea.md)). Some calls need x and z only: the height of a column and the centre of a world border.

## Decision

Such a call takes the full type and does not count `y`: `Ctx::height` takes a `BlockPos`, and the calls of a world border take a `Vec3`. A read gives `y` as 0. There is no type for a column of blocks.

The command arguments `column_pos` and `vec2` stay `[i32; 2]` and `[f64; 2]`, because they are the kinds of argument that vanilla has.

## Consequences

A plugin passes the position that it has, such as that of a player, without taking it apart. `[x, z]` no longer works for these calls. A region of `Ctx::export_world` is an `Option<(BlockPos, BlockPos)>`, so that `None` needs no type, and its corners take `.into()` from an array.
