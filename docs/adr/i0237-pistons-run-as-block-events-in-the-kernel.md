# i0237. Pistons run as block events in the kernel

Status: accepted

## Context

A piston does not move blocks when its signal changes. Vanilla queues a block event, runs the
events after the scheduled ticks, holds the moving blocks in block entities that tick after the
entities, and lets the clients play the arm from the event. Order, timing and quirks of all of
this are Tier 1 ([parity](../design/parity.md)).

## Decision

- The rules live in `vanilla:redstone` behind its `Host`: the signal check, the structure
  resolver, the block event, the tick of a moving block and the piston head.
- The kernel keeps the queue of block events and the moving blocks of each world. A moving block
  is the block entity `minecraft:piston`, written as vanilla writes it, so a world saved in the
  middle of a push loads with the push.
- `BlockLevel::set` takes vanilla's `setBlock` flags, because a piston depends on which of them
  it leaves out.
- A block event reaches the clients before the block changes that follow it in the same tick.
- A tick is scheduled for the block that asks, not for the block at the position: a block that
  arrives asks while the moving block is still there.
- A position whose chunk is not loaded is immovable.

## Consequences

- Flying machines, doors and contraptions that rely on quasi-connectivity or update order behave
  as in vanilla.
- The kernel moves only loose items and experience orbs that a moving block meets. Other
  entities need their sizes first, and the clients of players move players themselves.
- Block events are not saved, as in vanilla.
