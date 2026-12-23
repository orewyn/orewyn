# 0590. World time is kept in vanilla's files

Status: accepted; supersedes [ADR 0207](0207-world-time.md)

## Context

[ADR 0207](0207-world-time.md) kept the time in a file of orewyn's own, because nobody had checked vanilla's format. A save then lost its time on the way between orewyn and vanilla. Vanilla 26.4.1 keeps one clock for the overworld and one for the End in `data/minecraft/world_clocks.dat` (`total_ticks`, `partial_tick`, `rate`, `paused`), and the age of the world in `Data.Time` of `level.dat`.

## Decision

- A saved world runs on the clock of its save: the End on `minecraft:the_end`, the other dimensions on `minecraft:overworld`. Worlds of one save folder share a clock, which advances once a tick.
- The kernel knows a clock as `SavedClock` and nothing of files. `vanilla:anvil`'s code reads and writes them. It is used for every storage with a `path`.
- A paused clock and a rate are followed and written back. The `advance_time` game rule is not read yet.
- An entry of `orewyn-time.json` or `loam-time.json` wins over vanilla's files until the first save, which writes vanilla's files and removes the entry.
- A read-only world is never written.
- A world without storage starts at sunrise, as before.

## Consequences

Vanilla and orewyn see each other's time. The Nether no longer has a time of its own, as in vanilla.
