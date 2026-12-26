# ADR-0159. orewyn's chunk statuses are saved under vanilla's names

## Context

Vanilla has no `noise`, `surface` or `carvers` status: it does all three in one step, `terrain`, and it has `noise_biomes` before `biomes`.

## Decision

The Anvil codec maps the names at the file. A chunk is saved as the last vanilla status that it has fully done (`noise` and `surface` as `biomes`, `carvers` as `terrain`). `noise_biomes` loads as `empty`, `terrain` as `carvers`, and orewyn's own names still load. `orewyn_shared::world::Status` keeps its names for the config and the contracts.

## Consequences

A chunk saved between two of orewyn's finer steps repeats the work of the earlier one when it loads. A new Minecraft version may rename statuses again; the test with vanilla's list and the reference check fail then.
