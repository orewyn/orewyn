# i0165. Scaling and locking maps

Status: accepted

## Context

A cartography table scales a map with paper and locks it with a glass pane. Both make a new map, so unlike the copy ([ADR 0570](0570-recipes-that-read-components.md)) they read and write the saved data of maps, which orewyn did not have.

## Decision

- The model has a `Maps` service: what the output shows, what a taken output becomes, and saving the new maps. `orewyn::storage::anvil` implements it on vanilla's `data/minecraft/maps/<id>.dat` and `maps/last_id.dat` in the save of the default world, where player data is. The kernel reads no component.
- As in vanilla, the output carries `map_post_processing`, which clients are sent and which is never saved. The new ID is chosen when a player takes it, and the files are written once the click counts, so a click that a plugin cancels uses no ID.
- A scaled map is empty, one step further out on the grid of its scale. A locked map keeps its drawing and banner markers. Explorer maps lock but do not scale.
- A read-only default world, or one that no folder keeps, offers neither: the new map could not be saved.
- As in vanilla, the first slot takes any item with a `map_id` component and nothing else, and no copy is offered for a map without saved data. A copy writes nothing, so a read-only world offers it.

## Consequences

The maps open in vanilla. Nothing draws maps yet, and a map is read from disk on the tick thread at each click on the table; the maps milestone keeps loaded maps in memory. Each scale or lock costs one item and writes one small file, as in vanilla; a `map_id` from a creative client is only a number in a file name.
