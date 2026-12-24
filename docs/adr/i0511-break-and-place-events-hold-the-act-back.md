# i0511. Break and place events hold the act back

Status: accepted

## Context

`orewyn:player/dig` and `use-on-block` say what a client claims: a use may open a door, place a block or do nothing. A protection, mining or minigame plugin needs to hear what really changes, refuse it, and change what a broken block gives.

## Decision

- Two events in `orewyn:player`: `break-block` and `place-block`. They are raised by the kernel after its own checks, with each block that changes, its state and the state it gets. A door, a tall plant or a bed is one event with both blocks.
- `break-block` has the held item and the drops: the loot of all its blocks, one entry for each item. Its fields are `cancel`, `drops` (set operations on `<item> <count>` strings, so set operations now accept the `string` type) and `experience`.
- A kept entry of `drops` keeps the components of the stacks that the loot table rolled; an added one is plain stacks, at most 6400 items each and 256 stacks for one break.
- As for items ([ADR i0514](i0514-item-events-hold-the-act-back.md)), what no plugin watches happens at once. What one watches changes nothing until the event is applied, which checks again that the blocks and the held item are the same.
- The acknowledgement of the client's sequence number waits for the event, so that the client keeps its own prediction until the answer.

## Consequences

- With only a plugin on these events, a break and a placement happen in the same tick. When a plugin also watches `dig` or `use-on-block`, they happen one tick later.
- A second break or placement of a block that waits is refused. An action right after one that waits sees the world without it, so a placement against a block that waits is refused.
- The world-plugin body has two new cases, so a plugin built before this change must be built again.
- `experience` started at 0 until [ADR i0848](i0848-block-experience-is-a-table-in-the-loot-book.md): it now starts at what the block gives and drops as orbs.
- The events are about the blocks that a player digs and the block items that they place. Buckets and lighting have events of their own ([ADR i0849](i0849-bucket-and-ignite-events.md)); carts and other uses raise none, and `use-on-block` can still refuse them. What breaks because it lost its support, and what a container held, is not in `drops`.
- The six questions of the [security standards](../design/security.md): no new packet, host import, file, listener, queue or config key. What waits is bounded by the packets a client may send in one tick and is gone after that tick's or the next tick's events. The drops that a plugin adds are bounded as above.
