# i1029. Structure blocks use the files and the folder of game tests

Status: accepted

## Context

Map makers save and load structures with structure blocks. Test instance blocks already save and place vanilla's `.nbt` structures in the folder of the default world ([ADR i0895](i0895-block-based-tests-are-read-from-the-world-folder.md)).

## Decision

- Structure blocks and test instance blocks share one reader of a box of the world, one placement and one store of files. A saved structure wins over a pack's.
- The kernel acts on the screen. What a block state looks like flipped and turned, and which blocks a lower integrity keeps, are asked of the block behaviour provider.
- The block entity has vanilla's keys, so a saved world keeps its structure blocks in both servers.
- Every file stays under `<world>/generated` or a pack: a name with a part that starts with a dot, or with a letter outside `a-z 0-9 _ - .`, is no ID.
- A redstone signal does not press the buttons yet, and structures hold no entities.

## Consequences

Entities and SNBT export come once for both kinds of block. A press places or saves up to 48×48×48 blocks in one tick, as in vanilla; only an operator in creative mode can cause that.
