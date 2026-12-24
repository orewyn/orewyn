# 0210. orewyn's chunk statuses are saved under vanilla's names

Date: 2026-12-22. Status: accepted.

## Context

orewyn saved the `status` of a chunk under its own names. Vanilla 26.4.1 has no `noise`, `surface` or `carvers`: it does all three in one step, `terrain`, and it has `noise_biomes` before `biomes`. The vanilla server logged an error for each `carvers` chunk of an orewyn save, and orewyn could not read a `terrain` or `noise_biomes` chunk of a vanilla save.

## Decision

`orewyn-anvil` maps the names at the file. A chunk is saved as the last vanilla status that it has fully done (`noise` and `surface` as `biomes`, `carvers` as `terrain`). `noise_biomes` loads as `empty`, `terrain` as `carvers`, and the names that orewyn used to save still load. `orewyn_shared::world::Status` keeps its own names for the config and the contracts.

## Consequences

A chunk saved between two of orewyn's finer steps repeats the work of the earlier one when it loads. A new Minecraft version may rename statuses again; the test with vanilla's list and the reference check, which reads every recorded chunk, fail then.
