# ADR-0221. World time is kept in vanilla's files

## Context

A time in a file of orewyn's own is lost on the way between orewyn and vanilla.

## Decision

- A saved world runs on the clock of its save (`data/minecraft/world_clocks.dat`): the End on `minecraft:the_end`, the other dimensions on `minecraft:overworld`. The age of the world is `Data.Time` of `level.dat`. Worlds of one save folder share a clock, which advances once a tick.
- The kernel knows a clock as `SavedClock` and nothing of files. It is used for every storage with a `path`.
- A paused clock and a rate are followed and written back.
- An entry of `orewyn-time.json` wins over vanilla's files until the first save, which writes vanilla's files and removes the entry.
- A read-only world is never written. A world without storage starts at sunrise.

## Consequences

The Nether has no time of its own, as in vanilla.
