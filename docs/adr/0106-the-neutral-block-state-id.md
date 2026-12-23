# 0106. The neutral block state ID

Status: accepted

## Context

A block state needs an ID that the chunk model, storage, generators and the edge agree on. The Java client uses the index of the state in the vanilla block report. The edge is the only crate that may know Java types, but a mapping table between a neutral ID and the Java ID would cost a lookup for every block of every chunk that goes to the client, and orewyn has one protocol variant ([ADR 0006](0006-one-protocol-variant-behind-the-edge.md)).

## Decision

- A block state is a 32 bit ID. It is the `id` of the state in the vanilla block report (`blocks.json` of `cargo xtask extract-data`), in the order of that report. The edge sends it unchanged.
- `BlockRegistry` reads the report at start from `data/vanilla/<version>/`. It refuses a report where IDs repeat or leave a gap. It finds a state by block name and properties, and says which states are air.
- Biome IDs are positions in the biome registry that the edge sends in the configuration state. `BiomeRegistry` takes the names in that order.
- `ponytail:` the neutral ID equals the Java ID. Upgrade path: a mapping table in the edge when a second protocol variant arrives.

## Consequences

Chunk sections go to the wire without repacking. A new Minecraft version can change every ID, so the registry is read from the data of the version in use and never compiled in. Stored chunks name blocks by name and properties, so they do not depend on the IDs.
