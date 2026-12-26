# 0281. Scheduled ticks and random ticks

Status: accepted

## Context

The fluids and portals milestone needs scheduled ticks in vanilla's order, saved in chunk data, and random ticks. Fluids, gravity, fire and crops build on both, and redstone (redstone milestones) on the first. Until now the ticks of a vanilla chunk stayed in its opaque part.

## Decision

- A chunk has typed ticks (`Chunk::ticks`, block and fluid lists). Anvil and Slime read and write them as vanilla does; Polar cannot hold them and reports the loss. The chunk byte format of the contracts is version 2.
- While a chunk is loaded in a running world, the kernel's queue holds its ticks, with the tick they are due. The queue writes them back, with delays counted from the save, when the chunk is saved. A chunk with waiting ticks is saved again when it unloads and at shutdown.
- The order is vanilla's `LevelTicks`: each chunk sorts by due tick, priority and order added, and the world takes from the chunk whose first due tick has the highest priority and was added first. Ticks of a saved chunk count as added before newer ones. One tick waits for each position and block. A world runs at most 65,536 block ticks in a tick; the rest run in the next one and the log says so.
- Only chunks within the simulation distance of a player tick.
- The fluid queue is loaded, kept and saved, and not run: without fluids, running it would only lose the ticks of a vanilla save. The fluids of the fluids and portals milestone run it.
- Random ticks pick `tick.random-tick-speed` positions (vanilla's default 3) in each chunk section that holds a state that ticks randomly. The positions come from a source seeded with the world seed, the chunk and the tick, so a replay matches. They are not vanilla's positions.
- `orewyn:block-behaviour/api` providers answer four new questions: whether a block that was set or told of a neighbour change wants a tick, what a scheduled tick does, which states tick randomly (asked once for each state when the world opens), and what a random tick does. They answer with blocks to set and ticks to schedule.
- The tick speed is a config key until the game rules of `vanilla:rules` reach a running world.

## Consequences

- A world where no state ticks randomly pays nothing for random ticks.
- The six questions of the [security standards](../design/security.md): the key is at most 4096 and the default is vanilla's. A queue holds at most one tick for each position and block of the loaded chunks, and saved ticks are bounded by the size of the chunk data. A player causes a tick only by changing a block, which the reach and game mode checks already bound. A tick waits for nothing and logs nothing about a player. Reading a tick returns an error for a bad value and never panics.
- A delay in a chunk that is loaded and not saved again is older than the chunk on disk. Vanilla has the same gap after a crash.
