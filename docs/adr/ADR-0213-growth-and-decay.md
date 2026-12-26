# ADR-0213. Growth and decay are rules of `vanilla:blocks`

## Context

Crops, trees, grass, vines, leaves, ice and copper change by ticks ([ADR-0188](ADR-0188-scheduled-and-random-ticks.md)).

## Decision

- Each rule is a port of the `randomTick` and `tick` of a 26.4.1 class, chosen by the class as the placement families are. The chances are vanilla's and the random numbers are not, so a case is compared by the set of outcomes that vanilla can give for one tick.
- A block that grows or spreads answers with a change that names why (`grow` or `spread`), which plugins can cancel as a whole; a tree is one change. Ageing that only counts (cane, cactus, farmland moisture) sets blocks with no event.
- Bone meal is a use of an item that `vanilla:blocks` answers. It is spent where vanilla spends it, also when its roll fails, and what grows is a `grow` change.
- A sapling runs the tree features on a copy of the 3 by 3 chunks around it, 64 blocks high, and sets what differs. Where a block of the tree would fall outside the running world, nothing changes.
- A provider reads light and the darkening of the time of day through `BlockView`.
- Where vanilla rolls a number that a neighbour update cannot (the age of a new vine head, the first delay of frosted ice), it comes from the position.

## Consequences

- Eggs crack and do not hatch, ice in the Nether melts to water, and turtle eggs crack as often at dawn as at noon.
- Bone meal is kept where vanilla would only drop an item (a tall flower, a full flower bed), and grass gets no flowers of its biome.
- A tree costs a copy of 147,456 states, once for a random tick that has passed vanilla's chance. Any other rule reads at most a box of 9 by 9 by 9 around its block.
