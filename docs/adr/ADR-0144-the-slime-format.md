# ADR-0144. The Slime format

## Context

Slime is the format of AdvancedSlimePaper (ASP), which is GPL-3.0; orewyn is MIT. The reader is therefore written from the `SLIME_FORMAT` description and from files only.

## Decision

- **Versions.** Version 13 is read and written. Version 12 is read ([ADR-0310](ADR-0310-slime-maps-of-older-minecraft.md)). Versions 1 to 11 are refused; 1 to 9 hold data from before 1.18.
- **Data versions.** The "world version" is the `DataVersion`. Data before 1.18 or newer than orewyn's is refused, and older data goes through `WorldUpgrader`.
- **Layout where the description is silent.** The chunk data starts with an `int` chunk count. Every NBT part has an `int` size and a named root with an empty name; 0 means absent, also for the per-chunk custom compound. Each chunk lists every section of the dimension, lowest first, with sky light before block light. The parts follow the order POI, block ticks, fluid ticks, then one part for each unknown flag in rising bit order. A reader takes each tick list by its name, not its place.
- **One chunk converter.** A Slime chunk is turned into Anvil chunk NBT and read by the Anvil codec, and written the other way. There is no second reader of palettes, light or heightmaps.
- **What the model does not hold** goes into `Chunk::opaque`, such as `orewyn:poi`, `orewyn:slime_custom` (the chunk's custom compound) and `orewyn:slime_parts` (the parts behind unknown flags). Chunk NBT that Slime has no place for, such as structures, inhabited time and the status of an unfinished chunk, goes into the custom compound under `orewyn:chunk`.

## Consequences

Every part is bounded and the file must end where the last part ends, so a wrong reader fails instead of losing data silently. The seed and spawn point of a world are not kept. The converter does not carry the world's extra compound; a save of an open world keeps it.
