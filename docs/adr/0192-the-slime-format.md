# 0192. The Slime format

Status: accepted; its assumptions were checked against the tool in [ADR i0305](i0305-the-slime-format-checked-against-the-tool.md), and [ADR i0306](i0306-slime-maps-of-older-minecraft.md) corrects the layout of version 12

## Context

The Slime milestone stores a world in the Slime format of AdvancedSlimePaper (ASP), which is GPL-3.0; orewyn is MIT, so the reader is written from the `SLIME_FORMAT` description and from files only. The description gives the layout of version 13 and, for older versions, only a change log. It contradicts itself on the order of the block tick and fluid tick parts and leaves some lengths out. No file written by an ASP tool could be checked: running the downloaded importer jar was not permitted in the environment that built this, and no other sample file was at hand.

## Decision

**Versions.** Version 13 (current ASP) is read and written. Version 12 is read as version 13 without the world flags, which is all that the change log says 13 added. Versions 1 to 11 have no described layout and are refused; 1 to 9 hold data from before 1.18, which orewyn refuses anyway.

**Data versions.** The "world version" is taken as the `DataVersion`. Before 1.18 is refused, a newer one is refused, and an older one goes through `WorldUpgrader`.

**One chunk converter.** A Slime chunk is turned into Anvil chunk NBT and read by `orewyn-anvil`'s `ChunkCodec`, and written the other way. There is no second reader of palettes, light or heightmaps.

**What the model does not hold** goes into `Chunk::opaque`: `block_ticks` and `fluid_ticks`, `orewyn:entities`, `orewyn:poi`, `orewyn:slime_custom` (the chunk's custom compound) and `orewyn:slime_parts` (the parts behind unknown flags). Chunk NBT that Slime has no place for, such as structures, inhabited time and the status of an unfinished chunk, goes into the custom compound under `orewyn:chunk`. `vanilla:anvil` moves `orewyn:entities` and `orewyn:poi` to and from the `entities/` and `poi/` region files, so a conversion carries them both ways. An entry there of another `DataVersion` is left alone and not loaded.

**Assumptions not checked against a file.** Each is in the writer and both readers:

1. The chunk data starts with an `int` chunk count.
2. Every NBT part has an `int` size and a named root with an empty name; 0 means absent. This includes the per-chunk custom compound, for which the description gives no size.
3. Each chunk lists every section of the dimension, lowest first, with sky light before block light.
4. The parts follow the order of the description's body: POI, block ticks, fluid ticks, then one part for each unknown flag in rising bit order. **The tick order is not settled.** A reader does not depend on it, because it takes each list by its name (`block_ticks`, `fluid_ticks`); the writer puts block ticks first.

## Consequences

The first file from a real tool must be read before these are trusted, and a wrong one is corrected here. A version 13 reader that is wrong fails on a length, not silently: every part is bounded and the file must end where the last part ends. Maps written by ASP for an older Minecraft, back to 1.18, are upgraded as they are read. The seed and spawn point of a world are not kept (their layout in the extra compound is not described), and the converter does not carry the world's extra compound, which a save of an open world does keep.
