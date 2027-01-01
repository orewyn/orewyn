# ADR-3571. A setblock update names the block that it puts there

## Context

[ADR-3475](ADR-3475-a-block-hook-names-what-changed.md) says that after a block was set, `source` is the block that was there before. Vanilla 26.4.1 does that for `Level.setBlock` with neighbour updates, but `setblock` and `fill` set without them and then call `ServerLevel.updateNeighboursOnBlockSet`, which names the block that is there now.

## Decision

Orewyn keeps to vanilla: a set with updates names the old block, and `setblock` and `fill` name the new one. Their `destroy` mode breaks the old block first, and that break names it.

## Consequences

- `setblock x y z air` on a redstone block does not switch a rail junction, in vanilla as in Orewyn. A replay of a recorded break uses `setblock x y z air destroy`, or a player who digs.
