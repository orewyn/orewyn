# 0420. A saved fortress piece keeps what the layout drew

Status: accepted

## Context

Vanilla's turning corridors and blaze spawner clear `Chest` or set `Mob` on the piece when its block is placed, so the value in a saved chunk depends on which chunks were decorated before the save. An orewyn piece is immutable and placed on any worker ([ADR 0330](0330-one-piece-interface-for-all-structures.md)).

## Decision

- A piece is saved as the layout made it: `Chest` as drawn, `Mob` 0.
- The block is placed by the decoration of the one chunk that holds its position, so no flag is needed to place it once.
- The structure parity check leaves `Chest` and `Mob` out of the comparison.

## Consequences

Vanilla reads the flags only when it decorates the chunk that holds the block, which it has not done for any chunk that still needs it. A world that moves between orewyn and vanilla gets each chest and spawner once.
