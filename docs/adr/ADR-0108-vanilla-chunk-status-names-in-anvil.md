# ADR-0108. Anvil stores vanilla's chunk status names

## Context

The chunk model has `noise`, `surface` and `carvers` where vanilla 26.4.1 has one status, `terrain`, and vanilla refuses names it does not know.

## Decision

The model keeps its names, which the config and the contracts use. `orewyn::storage::anvil` maps them at the NBT boundary:

- It writes `carvers` as `terrain`, and `noise` and `surface` as `biomes`, so that vanilla makes an incomplete terrain again.
- It reads `terrain` as `carvers`, and `noise_biomes` as `empty`. It also reads the model's own names.

## Consequences

A chunk read at `empty` is generated again. A new vanilla status needs one line in the mapping.
