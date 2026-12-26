# ADR-0325. Jigsaw blocks grow into a copy of the world

## Context

Map makers set a jigsaw block and generate from it, with the jigsaw assembly that world generation uses.

## Decision

- The block behaviour provider grows the pieces, with the jigsaw assembly and placement of the core. It places them into a copy of the chunks that they meet, as growing trees do, and the kernel writes what differs.
- The first piece is found as vanilla's `JigsawPlacement.generateJigsaw` finds it, seeded with the world's seed and the chunk.
- A terrain matching piece takes the free height of the world as it is, not of the noise, so it also works without a world generator.

## Consequences

A press works on the tick, over at most the box of its pieces. Where the world was changed, a terrain matching piece can lie elsewhere than in vanilla.
