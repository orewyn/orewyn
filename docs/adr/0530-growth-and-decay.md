# 0530. Growth and decay are rules of `vanilla:blocks`

Status: accepted

## Context

The fluids and portals milestone grows crops and trees, spreads grass and vines, decays leaves, melts ice and ages copper. [ADR 0281](0281-scheduled-and-random-ticks.md) gives the ticks; no block used them.

## Decision

- Each rule is a port of the `randomTick` and `tick` of a 26.4.1 class, in `orewyn::vanilla::blocks`, chosen by the class as the placement families are. The chances are vanilla's and the random numbers are not, so a case is compared by the set of outcomes that vanilla can give for one tick.
- A block that grows or spreads answers with a change that names why (`grow` or `spread`), which plugins can cancel as a whole; a tree is one change. Ageing that only counts (cane, cactus and farmland moisture), decay and melting set blocks with no event.
- Bone meal is a use of an item that `vanilla:blocks` answers. The bone meal is spent where vanilla spends it, also when its roll fails, and what grows is a `grow` change. It is kept where vanilla would only drop an item (a tall flower, a full flower bed), since dropped items are not built, and grass gets no flowers of its biome, since a provider learns the biome only as an ID. Bone meal in water that is not on a block (seagrass and coral on the sea floor) is not built.
- A sapling runs the tree features of world generation on a copy of the 3 by 3 chunks around it, 64 blocks high, and sets what differs. Where a block of the tree would fall outside the running world, nothing changes.
- A provider reads light and the darkening of the time of day through `BlockView`.
- What needs what is not built keeps to the block: eggs crack and do not hatch, loot of decayed leaves is not dropped, rain does not wet farmland, ice in the Nether melts to water, and turtle eggs crack as often at dawn as at noon.
- Where vanilla rolls a number that a neighbour update cannot (the age of a new vine head, the first delay of frosted ice), it comes from the position.

## Consequences

- A tree costs a copy of 147,456 states. Upgrade path: a region that reads the running world as the feature asks.
- The six questions of the [security standards](../design/security.md): no new packet, host call, queue or key. A rule reads a bounded box around its block (at most 9 by 9 by 9), and a tree reads the fixed copy above, once for a random tick that has already passed vanilla's chance.
