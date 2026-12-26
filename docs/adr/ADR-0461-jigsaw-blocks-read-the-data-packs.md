# ADR-0461. Jigsaw blocks read the pools and structures of data packs

## Context

Map makers need pools of their own for jigsaw blocks ([ADR-0325](ADR-0325-jigsaw-blocks-grow-from-the-vanilla-pools.md)).

## Decision

- A press reads template pools, processor lists and structures from the default world's data packs first. Structures from `<world>/generated`, and those that redstone saved, win over them, as vanilla resolves them.
- The kernel hands the provider a `DataPacks` of the world, which returns JSON text. A structure file is converted on the way in by the code of `extract-data`, so one template reader serves both.
- Nothing of a pack is kept between presses, so a change needs no restart.
- World generation reads the vanilla data only.
- The files are untrusted input: a structure passes the checks and bounds of a structure block's file (48 blocks a side, 8 MiB decompressed here) and has at most 256 jigsaws and 16 palettes, a pool or processor list is at most 1 MiB, a pool has at most 4096 entries by weight, each weight 1 to 150, and no ID can name a file outside its folder.

## Consequences

- orewyn sees an edit at the next press, where vanilla loads pools with the world.
- Placed features of a data pack are not read, and an old structure file is not upgraded.
