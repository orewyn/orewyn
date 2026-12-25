# i0419. Jigsaw blocks grow from the vanilla pools, in a copy of the world

Status: accepted

## Context

Map makers set a jigsaw block and generate from it. World generation already assembles jigsaw structures and places their pieces, into the chunks that it generates.

## Decision

- The block behaviour provider grows the pieces, with the assembly and the placement of world generation. It places them into a copy of the chunks that they meet, as growing trees do, and the kernel writes what differs.
- The first piece is found as vanilla's `JigsawPlacement.generateJigsaw` finds it, seeded with the world's seed and the chunk.
- A terrain matching piece takes the free height of the world as it is, not of the noise: it also works where no world generator does.
- Only the vanilla data's pools and templates are read.

## Consequences

One assembly and one placement serve both. A press works on the tick, over at most the box of its pieces. Where the world was changed, a terrain matching piece can lie elsewhere than in vanilla. Map makers cannot use pools of their own until data packs bring template pools.
