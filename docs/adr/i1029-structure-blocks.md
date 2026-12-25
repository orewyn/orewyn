# i1029. Structure blocks use the files and the folder of game tests

Status: accepted

## Context

Map makers save and load structures with structure blocks. Test instance blocks already save and place vanilla's `.nbt` structures in the folder of the default world ([ADR i0895](i0895-block-based-tests-are-read-from-the-world-folder.md)).

## Decision

- Structure blocks and test instance blocks share one reader of a box of the world, one placement and one store of files. A saved structure wins over a pack's.
- The kernel acts on the screen. What a block state looks like flipped and turned, and which blocks a lower integrity keeps, are asked of the block behaviour provider.
- The block entity has vanilla's keys, so a saved world keeps its structure blocks in both servers.
- Every file stays under `<world>/generated` or a pack: a name with a part that starts with a dot, or with a letter outside `a-z 0-9 _ - .`, is no ID.
- A redstone signal presses the button of the mode, once for each time that it arrives. As in vanilla, a save then keeps the structure in memory only and a load ignores the size that the block shows.
- A strict load writes with vanilla's flags for it, so no block hears of being placed.
- Structures hold the armour stands, item frames and paintings of their box. An entity is in the box if the block it is in is, not its hit box as in vanilla. A load gives each copy a new UUID.

## Consequences

The other entities come once for both kinds of block; test instance blocks do not place entities yet. Neither block exports SNBT ([ADR i1108](i1108-export-of-a-test-structure-is-disabled.md)). A press places or saves up to 48×48×48 blocks in one tick, as in vanilla; only an operator in creative mode can cause that.
