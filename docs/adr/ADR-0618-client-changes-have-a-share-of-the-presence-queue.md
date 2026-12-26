# ADR-0618. Client changes have a share of the presence queue

## Context

What a client says of itself in play shares a queue with joins and leaves, and the order between them matters. One player must not fill it.

## Decision

- At most 64 changes of one player, and at most half of the queue for all players, wait in it. A change over either limit is dropped.
- The changes stay in the one queue. A queue of their own would let a change overtake the join or the actions of its player.

## Consequences

A player who says more than their share while the kernel lags loses the newest changes, which can leave their sneak or flight state stale until the next one. A replayed change takes no share.
