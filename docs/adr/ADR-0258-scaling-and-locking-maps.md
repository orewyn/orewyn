# ADR-0258. The kernel scales and locks maps through a Maps service

## Context

A cartography table scales a map with paper and locks it with a glass pane. Both make a new map, so they read and write the saved data of maps.

## Decision

- The model has a `Maps` service: what the output shows, what a taken output becomes, and saving the new maps. `orewyn::storage::anvil` implements it on vanilla's `data/minecraft/maps/<id>.dat` and `maps/last_id.dat` in the save of the default world. The kernel reads no component.
- As in vanilla, the output carries `map_post_processing`, which clients are sent and which is never saved. The new ID is chosen when a player takes it, and the files are written once the click counts, so a click that a plugin cancels uses no ID.
- A scaled map is empty, one step further out on the grid of its scale. A locked map keeps its drawing and banner markers. Explorer maps lock but do not scale.
- A read-only default world, or one that no folder keeps, offers neither.
- As in vanilla, the first slot takes any item with a `map_id` component and nothing else, and no copy is offered for a map without saved data. A copy writes nothing, so a read-only world offers it.

## Consequences

The maps open in vanilla. Nothing draws maps, and a map is read from disk on the tick thread at each click on the table.
