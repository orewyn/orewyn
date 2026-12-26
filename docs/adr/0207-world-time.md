# 0207. Each world has its own time, kept in a file of orewyn's own

Status: superseded by [ADR 0590](0590-world-time-in-vanillas-files.md)

## Context

The day cycle runs in each world, a client has to see it, and the time of a saved world has to survive a restart. The [chat and commands milestone](../milestones/chat-and-commands.md) says "saved as vanilla saves them". Vanilla 26 keeps clocks in the save's `data` folder, in a format that nobody has checked here.

## Decision

- Each world keeps its age and its time of day. Both rise by one each tick.
- A client gets `set_time` when it enters a world, every 20 ticks and after `time set` or `time add`. It drives the overworld clock.
- `time` acts on the world of the sender; standard input acts on the default world.
- A world with storage keeps its time in `orewyn-time.json` in its folder, written every 6000 ticks and at shutdown. A world without storage starts at sunrise.
- The time packets are not part of replay records, and a replay reads and writes no time.

## Consequences

- Vanilla does not see the time of an orewyn save, and orewyn does not read a vanilla save's time.
- A recording in which `time query` was answered can differ on replay.
- The End and the Nether show what their clients make of the overworld clock. `doDaylightCycle` and other game rules do not exist yet.
