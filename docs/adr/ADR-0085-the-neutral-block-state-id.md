# ADR-0085. The block state ID is the ID of the vanilla block report

## Context

The chunk model, storage, generators and the edge must agree on one block state ID, and a mapping table would cost a lookup for every block sent.

## Decision

- A block state is a 32-bit ID: the `id` of the state in `blocks.json` of `cargo xtask extract-data`. The edge sends it unchanged.
- `BlockRegistry` reads the report from `data/vanilla/<version>/` at start and refuses one where IDs repeat or leave a gap. It finds a state by block name and properties.
- Biome IDs are positions in the biome registry that the edge sends in the configuration state.

## Consequences

A new Minecraft version can change every ID, so IDs are never compiled in, and stored chunks name blocks by name and properties. A second protocol variant needs a mapping table in the edge.
