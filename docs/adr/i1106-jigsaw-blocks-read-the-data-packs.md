# i1106. Jigsaw blocks read the pools and structures of data packs

Status: accepted

## Context

[ADR i0419](i0419-jigsaw-blocks-grow-from-the-vanilla-pools.md) grows a jigsaw block from the vanilla data only, so a map maker cannot use pools of their own.

## Decision

- A press reads template pools, processor lists and structures from the default world's data packs first, and structures from `<world>/generated` and the ones that redstone saved before those, as vanilla resolves them.
- The kernel hands the provider a `DataPacks` of the world, which returns JSON text. A structure file is converted on the way in by the code that `extract-data` uses, so one template reader serves both.
- Nothing of a pack is kept between two presses, so a change needs no restart.
- World generation still reads the vanilla data only.

This supersedes the last point of the decision in ADR i0419.

## Consequences

Vanilla loads pools when the world loads; orewyn sees an edit at the next press. Placed features of a data pack are not read, and an old structure file is not upgraded.

The files are untrusted input: a structure passes the checks and bounds of a structure block's file (48 blocks a side, 8 MiB decompressed here) and has at most 256 jigsaws and 16 palettes, a pool or processor list is at most 1 MiB, a pool has at most 4096 entries by weight, each weight 1 to 150 as in vanilla's codec, and no ID can name a file outside its folder.
