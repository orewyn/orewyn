# ADR-0446. Structure blocks use the files and the folder of game tests

## Context

Map makers save and load structures with structure blocks, and test instance blocks already save and place vanilla's `.nbt` structures ([ADR-0431](ADR-0431-block-based-tests-are-read-from-the-world-folder.md)).

## Decision

- Structure blocks and test instance blocks share one reader of a box of the world, one placement and one store of files. A saved structure wins over a pack's.
- The kernel acts on the screen. What a block state looks like flipped and turned, and which blocks a lower integrity keeps, are asked of the block behaviour provider.
- The block entity has vanilla's keys, so a saved world keeps its structure blocks in both.
- Every file stays under `<world>/generated` or a pack: a name with a part that starts with a dot, or with a letter outside `a-z 0-9 _ - .`, is no ID.
- A redstone signal presses the button of the mode, once for each time that it arrives. As in vanilla, a save then keeps the structure in memory only and a load ignores the size that the block shows.
- A strict load writes with vanilla's flags for it, so no block hears of being placed.
- Structures hold every entity that is saved with a chunk, with its riders, if its hit box meets the box. Each goes to and from the file through the reader and writer of the chunk list of its kind ([ADR-0448](ADR-0448-entities-are-saved-with-their-chunk.md)). A load gives each copy a new UUID.
- A copy of a plugin's entity gets a random number from the upper half of the range, far from those a plugin counts up from. The plugin hears of the copy as of any spawned entity.

## Consequences

- Neither block exports SNBT ([ADR-0462](ADR-0462-export-of-a-test-structure-is-disabled.md)).
- A press places or saves up to 48×48×48 blocks in one tick, as in vanilla; only an operator in creative mode can cause that.
