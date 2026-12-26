# ADR-0161. Trees follow the 26.4.1 tree feature

## Context

The result of vanilla's `TreeFeature` depends on the order of its random draws and of Java's `HashSet<BlockPos>`, and a different order shifts every later tree of the chunk.

## Decision

- The `tree` and `fallen_tree` features give the same blocks as the vanilla server, with `TreeFeature`'s draw order: trunk height, foliage height, leaf radius, root placer, trunk, then offset and foliage rows for each attachment, and only then the decorators.
- Trunk, foliage and root positions iterate in the order of Java's `HashSet<BlockPos>`, through `features::java_set`, which other features share. `Util.shuffle`, `Direction.allShuffled` and the horizontal direction order keep their exact draw order.
- Leaf distances come from a breadth first pass over logs and leaves after the placers. Writes update no neighbours.
- Placed features run depth first: each tree of a count is placed before the next position is drawn.
- Helpers that other features need are shared, not private to trees.

## Consequences

A tree finds its ground through the final heightmaps, so they must follow the blocks of earlier trees.
