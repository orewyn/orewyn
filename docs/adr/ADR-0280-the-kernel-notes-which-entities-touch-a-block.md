# ADR-0280. The kernel notes which entities touch a block

## Context

Pressure plates and tripwires act on the entities inside them, and a block hook of orewyn sees only the chunks of its world.

## Decision

The kernel keeps, for each world, the boxes of the entities in the blocks that entities matter to (`LiveBlocks::touches`). It finds them again before the block ticks of a tick, and after the entities moved, when it also calls `entity_inside` for each such block, in the order of their positions. A block asks for the entities that reach into a box of its own (`entities_on`), so each shape stays with the block.

## Consequences

- The pass costs a few block lookups for each entity that ticks, and nothing in a world without blocks that act.
- Only players, mobs, item entities, experience orbs, minecarts, falling blocks and arrows count, each where it is at the end of the tick and not along its path. Mobs have the size of an adult.
