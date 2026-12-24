# i0235. The kernel notes which entities touch a block

Status: accepted

## Context

Pressure plates and tripwires act on the entities inside them. Vanilla asks each block while the
entity moves (`entityInside`), and the block's tick asks the world which entities are inside it.
A block hook of orewyn sees only the chunks of its world
([ADR i0234](i0234-redstone-runs-inside-the-kernel-writer.md)), and the kernel has no entity
framework with a box for every kind yet.

## Decision

The kernel keeps, for each world, the boxes of the entities in the blocks that entities matter
to (`LiveBlocks::touches`). It finds them again before the block ticks of a tick, and after the
entities moved, when it also calls `entity_inside` for each such block, in the order of their
positions. A block asks for the entities that reach into a box of its own (`entities_on`), so
each shape stays with the block.

## Consequences

The pass costs a few block lookups for each entity that ticks, and nothing in a world without
blocks that act. Only players, loose items, experience orbs and falling blocks count, each where
it is after the tick and not along its path. The entity framework can add the other kinds, with
their sizes, at the one place that lists them.
