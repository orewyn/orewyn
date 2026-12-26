# ADR-0096. Features are ported from 26.4.1 by type and read from the world data

## Context

`/place feature` and tree growth must place the same blocks as the vanilla server.

## Decision

- `orewyn::vanilla::worldgen::features` reads placed and configured features from `worldgen/placed_feature` and `worldgen/feature`, with one module for each feature type.
- Block behaviour that only the Java classes know (replaceable, solid, fluid state, sturdy faces, the class chain) is dumped from the server's own classes into `reports/block_flags.json` and `reports/block_classes.json`. `canSurvive` is ported by block class.
- Block placement updates no neighbours. The final heightmaps follow a write and the `_WG` heightmaps do not.
- A feature type that is not ported places nothing and is noted as unsupported.

## Consequences

A new vanilla version needs no hand edits to the block flags.
