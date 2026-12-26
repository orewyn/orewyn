# ADR-0095. Biomes are stored for each block

## Context

The vanilla 26.4.1 server stores and sends 4096 biomes for each chunk section. Its 64-entry noise biomes exist only while a chunk is generated.

## Decision

The chunk model, the contract bytes, the edge, Anvil and the test client hold 4096 biomes for each chunk section, with vanilla's rules for the final biome container. A generator may work on noise biomes at 4 by 4 by 4 inside its own code and writes block biomes into the chunk.

## Consequences

A section with varied biomes takes up to 4 KiB more memory.
