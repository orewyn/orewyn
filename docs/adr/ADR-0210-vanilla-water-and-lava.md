# ADR-0210. Vanilla water and lava

## Context

`vanilla:blocks` flows water and lava as vanilla does. Some of it happens the moment a block is set, and a flow looks at hundreds of blocks to find its way down.

## Decision

- The rules are ported from the 26.4.1 classes and compared with vanilla by block cases ([ADR-0211](ADR-0211-block-cases-are-recorded-from-vanilla.md)).
- `on_place` and `neighbour_changed` return blocks to set at once.
- What flowing asks of a state (does it hold fluids, can it be waterlogged) is worked out once when the data loads.
- To find the shortest way down, orewyn searches ring by ring and not every path, which gives the same distance.
- A dimension with the extent of the Nether counts as `ultrawarm`: lava flows fast and water boils away.

## Consequences

- A change next to a water source above soul sand or magma starts a bubble column. Vanilla waits for a change below.
- The bucket's ray uses collision shapes, as the data has no outline shapes.
- Kelp and seagrass that a sponge takes drop nothing, and the instance does not check the push of a bubble column or flowing water on players.
- The column that one tick changes is bounded by the world's height, and a sponge takes at most 64 blocks.
