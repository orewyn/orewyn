# ADR-0779. Plugins read what a map shows of a block

## Context

Drawing the land on a map is survival behaviour and a plugin's ([ADR-0770](ADR-0770-plugins-draw-on-maps.md) gives it the pixels). Which colour a block has on a map is vanilla data, which a plugin cannot read.

## Decision

The facts of a block state that `host:registry/read` answers hold its map colour, and the map colour of a column of water or lava that the state tops, as `cargo xtask extract-data` reads them from vanilla. `host:blocks/read` answers many heights in one call of the SDK.
