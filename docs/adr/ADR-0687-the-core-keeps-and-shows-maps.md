# ADR-0687. The core keeps and shows maps, and drawing them is a plugin's

## Context

[orewyn#2107](https://github.com/orewyn/orewyn/issues/2107) decides that vanilla survival features such as drawing the land live in fallow. Holding a map, its markers, item frames and the saved data still need the engine, and [ADR-0258](ADR-0258-scaling-and-locking-maps.md) covers only the cartography table.

## Decision

- The core draws no map. Using an empty map makes a blank filled map of the holder's position at the closest scale, saved as vanilla's `maps/<id>.dat`.
- A client is sent the whole map once, then only the rectangle that changed. Markers go out at most every fifth time that there is something new, as in vanilla.
- The markers are vanilla's: players who carry the map, item frames that hold it, the map's saved banners and the `map_decorations` of the items. A map in a frame reaches every player of the world.
- Maps stay in memory once read and are written with the world. A world that is not saved keeps them in memory only, and a read-only one writes nothing.
- The store has one way to paint a rectangle. [orewyn#533](https://github.com/orewyn/orewyn/issues/533) opens it to plugins, and [fallow#317](https://github.com/orewyn/fallow/issues/317) draws the land with it.

## Consequences

Until a plugin draws, a new map stays blank. No player can mark or unmark a banner, and a mark outlives its block. A map is read from its file on the tick thread the first time that it is looked at.
