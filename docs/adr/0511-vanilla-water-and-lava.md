# 0511. Vanilla water and lava

Status: accepted

## Context

`vanilla:blocks` has to flow water and lava tick by tick as vanilla does, fill and empty buckets, soak up water with sponges and build bubble columns. Some of this happens the moment a block is set, not on a tick, and a flow looks at hundreds of blocks to find its way down.

## Decision

- The rules are ported from the 26.4.1 classes into `blocks/families/fluid`, and compared with vanilla by [block cases](0520-block-cases-are-recorded-from-vanilla.md). The cases have a new step, `air`, which uses an item in the air.
- `on_place` (new) and `neighbour_changed` return a list of blocks to set at once: lava that touches water turns to stone, and a sponge takes its water with it.
- What flowing asks of a state (does it hold fluids, can it be waterlogged) is worked out once when the data loads.
- Vanilla walks every path to find the shortest way down. orewyn searches ring by ring, which gives the same distance and visits each block once.
- A dimension with the extent of the Nether counts as `ultrawarm`: lava flows fast and water boils away. Water and lava source conversion are at the gamerule defaults.

## Consequences

- A fluid tick of a settled flood takes about 6 µs against about 23 µs in vanilla on the same machine, measured on the fluid rules alone.
- A change next to a water source above soul sand or magma starts a bubble column. Vanilla waits for a change below; the interface does not say on which side an update is.
- The bucket's ray uses collision shapes, as the data has no outline shapes.
- Washed away blocks drop nothing until there are items on the ground, and the server does not check the push of a bubble column or flowing water on players yet.
- No new packet, host call, queue or config key. The column that one tick changes is bounded by the world's height, and a sponge takes at most 64 blocks.
