# ADR-0358. Break and place events hold the act back

## Context

`orewyn:player/dig` and `use-on-block` say what a client claims. A protection, mining or minigame plugin needs to hear what really changes, refuse it, and change what a broken block gives.

## Decision

- Two events, `orewyn:player/break-block` and `place-block`, are raised by the kernel after its own checks, with each block that changes, its state and the state it gets. A door, a tall plant or a bed is one event with both blocks.
- `break-block` has the held item and the drops: the loot of all its blocks, one entry for each item. Its fields are `cancel`, `drops` (set operations on `<item> <count>` strings) and `experience`, which starts at what the block gives and drops as orbs ([ADR-0425](ADR-0425-block-experience-is-a-table-in-the-loot-book.md)).
- A kept entry of `drops` keeps the components of the stacks that the loot table rolled; an added one is plain stacks, at most 6400 items each and 256 stacks for one break.
- As for items ([ADR-0361](ADR-0361-item-events-hold-the-act-back.md)), what no plugin watches happens at once. What one watches changes nothing until the event is applied, which checks again that the blocks and the held item are the same.
- The acknowledgement of the client's sequence number waits for the event, so that the client keeps its own prediction until the answer.

## Consequences

- A second break or placement of a block that waits is refused, and so is a placement against it.
- The events cover the blocks that a player digs and the block items that they place. Buckets and lighting have events of their own ([ADR-0426](ADR-0426-bucket-and-ignite-events.md)). What breaks because it lost its support, and what a container held, is not in `drops`.
- What waits is bounded by the packets a client may send in one tick.
