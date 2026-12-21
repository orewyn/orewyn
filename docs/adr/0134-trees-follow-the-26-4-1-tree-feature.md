# 0134. Trees follow the 26.4.1 tree feature

Status: accepted

## Context

Track E needs the `tree` and `fallen_tree` features with the same blocks as the vanilla server. The 26.4.1 `TreeFeature` is a three phase process whose result depends on details that are easy to miss:

- `doPlace` draws in a fixed order: trunk height, foliage height, leaf radius, the root placer, the trunk, then for each foliage attachment the offset and the foliage rows, and only then the decorators. A different order shifts every later tree of the chunk.
- The trunk, foliage and root positions are collected in `HashSet<BlockPos>`. `TreeDecorator.Context` copies them into lists sorted by Y with a stable sort, so the order of decorators that draw random numbers (vines, cocoa, bee nests, leaf litter) depends on the iteration order of a Java `HashSet`.
- Leaf distances come from a breadth first pass over logs and leaves after the placers have run. Writes use `WorldGenRegion.setBlock`, which updates no neighbours.
- Placed features run depth first: a count of ten trees draws the position of one tree, places it, and only then draws the next position.

## Decision

- `features::feature::tree` holds the feature: `Tree` (parse, `doPlace`, leaf distances), `Placer` (the region and random with the three position sets and the providers), the trunk placers (`trunk/`: straight, giant, mega jungle, dark oak, bending, forking, fancy, cherry, upwards branching, poplar), the foliage placers (`foliage/`), the mangrove root placer, the tree decorators (`decorator/`) and `Fallen` (the `fallen_tree` feature).
- `PosSet` emulates the iteration order of `HashSet<BlockPos>`: the `BlockPos.hashCode`, the `HashMap` spread, the table size that doubles at a load of 0.75, buckets in index order and insertion order inside a bucket. A unit test checks 60 positions against the order of a real JVM.
- `Util.shuffle`, `Direction.allShuffled` and the horizontal direction order are ported with their exact draw order.
- Helpers that other features need too are shared, not private to trees: `features::pos` (block position arithmetic), `Dir::random_horizontal`, `Dir::axis`, `Dir::clockwise`, `random::shuffle` and the data field readers in `features::provider`.
- `updateShapeAtEdge` (the vine shape update at the end of the tree) is not ported. `ponytail:` the update only changes the shapes of vines and the facing of attached blocks next to the tree. Upgrade path: port it in the post processing step of the chunk promotion.

## Consequences

- Most tree types of the overworld biomes place. Huge fungi, huge mushrooms and the azalea `root_system` are separate feature types and still place nothing.
- The `features` parity check lists the remaining tree differences; many of them in the recorded chunks come from features that are not ported yet (forest rocks and disks change the surface that trees grow on).
- The recorder (`xtask reference-chunks`) treated a region file that the server was still writing as an error. It now waits until the chunk reads.
