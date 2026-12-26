# ADR-0188. Scheduled ticks and random ticks run in the kernel

## Context

Fluids, gravity, fire, crops and redstone need scheduled ticks in vanilla's order, saved with their chunk, and random ticks.

## Decision

- A chunk has typed block and fluid ticks (`Chunk::ticks`). Anvil and Slime read and write them as vanilla does; Polar cannot hold them and reports the loss. The chunk byte format of the contracts is version 2.
- While a chunk is loaded in a running world, the kernel's queue holds its ticks with the tick they are due, and writes them back, with delays counted from the save, when the chunk is saved. A chunk with waiting ticks is saved again when it unloads and at shutdown.
- The order is vanilla's `LevelTicks`: each chunk sorts by due tick, priority and order added, and the world takes from the chunk whose first due tick has the highest priority and was added first. Ticks of a saved chunk count as added before newer ones. One tick waits for each position and block.
- A world runs at most 65,536 block ticks in a tick. The rest run in the next one and the log says so.
- Only chunks within the simulation distance of a player tick.
- Random ticks pick `random_tick_speed` positions in each chunk section that holds a state that ticks randomly. The positions come from a source seeded with the world seed, the chunk and the tick, so a replay matches. They are not vanilla's positions.
- `orewyn:block-behaviour/api` providers answer whether a block that was set or told of a neighbour change wants a tick, what a scheduled tick does, which states tick randomly (asked once for each state when the world opens) and what a random tick does. They answer with blocks to set and ticks to schedule.
- The config key `tick.random-tick-speed` (default 3, at most 4096) sets the starting value of the game rule ([ADR-0237](ADR-0237-the-kernel-holds-the-game-rules.md)).

## Consequences

- A world where no state ticks randomly pays nothing for random ticks.
- A player causes a tick only by changing a block, within reach and game mode. Saved ticks are bounded by the size of the chunk data, and reading a bad tick returns an error and never panics.
- A delay in a chunk that is loaded and not saved again is older than the chunk on disk. Vanilla has the same gap after a crash.
