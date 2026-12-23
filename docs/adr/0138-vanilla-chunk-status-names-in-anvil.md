# 0138. Vanilla chunk status names in Anvil

Status: accepted

## Context

The chunk model has the statuses `noise`, `surface` and `carvers`. Vanilla 26.4.1 has one status, `terrain`, for the three, and has `noise_biomes` before `biomes`. `orewyn-anvil` wrote and read the model's names, so vanilla refused the chunks that orewyn saved below `full` (`Unknown registry key ... minecraft:carvers`), and orewyn could not read the `terrain` and `noise_biomes` chunks around the finished area of a vanilla save.

## Decision

The model keeps its names, which the config and the contracts use. `orewyn-anvil` maps them at the NBT boundary. It writes `carvers` as `terrain`, and `noise` and `surface` as `biomes`, so that vanilla makes an incomplete terrain again. It reads `terrain` as `carvers`, and `noise_biomes` as `empty`. It still reads the model's own names, so a save that an earlier build wrote opens.

## Consequences

A save goes both ways, proto-chunks included. A chunk that is read at `empty` is generated again, which gives the same chunk for the same seed. A new vanilla status needs one line in `orewyn-anvil`.
