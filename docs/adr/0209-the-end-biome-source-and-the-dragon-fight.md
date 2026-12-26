# 0209. The End: its own biome source, and the dragon fight in recordings

Status: accepted

## Context

The End picks biomes from the island density, not from a climate parameter list. The vanilla dragon fight builds the exit portal and the gateways, which `vanilla:end` must not do (End mobs milestone).

## Decision

- `vanilla:end` is one more `Stem` with its own `BiomeProvider`, `biome::EndBiomeSource`. It samples the router's `erosion` once for each chunk, since a biome of the End depends only on the chunk.
- The reference recorder does nothing about the dragon fight. It runs the server with no player, and the fight only builds while a player is near.

## Consequences

The terrain recordings of the End match with no chunk skipped for the fight. A recorder that connects a player to the End would get the fight's blocks, and the parity check would have to list and skip those chunks.
