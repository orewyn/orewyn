# ADR-3208. A plugin draws the biome preview of a loot map

## Context

A treasure or explorer map of vanilla shows the coasts around its target before anyone has been there. That is survival behaviour, which is a plugin's ([ADR-0745](ADR-0745-plugins-run-looms-and-cartography-tables.md)), and the core draws no map ([ADR-0687](ADR-0687-the-core-keeps-and-shows-maps.md)). A plugin can draw on a map ([ADR-0770](ADR-0770-plugins-draw-on-maps.md)), but it does not hear that loot made one, and `host:blocks/read` has no biomes for ground that was never generated.

## Decision

- The core draws no preview. A plugin such as Fallow draws it with `host:maps/write`.
- The core gives the two capabilities that are missing. It tells plugins of each map that a loot roll makes, with its number. It gives them the biomes of a world's generator at positions that they name, also where nothing was generated.
- The generator answers beside the tick, as a biome search does ([ADR-0200](ADR-0200-structure-searches-run-beside-the-tick.md)). The answer loads and saves no chunk.

## Consequences

The preview comes some ticks after the map. A map stays blank, with its marker, when no plugin draws it or the generator of the world gives no biomes.
