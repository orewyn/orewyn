# ADR-0631. A recording keeps the sends that found a command queue full

## Context

The kernel sends each player commands through a bounded queue, and what it does next can depend on whether a command fitted: a chunk change that does not fit takes the chunk from that client's view. Whether it fits depends on how fast the client reads, so no other input says it, and a replay has no client ([ADR-0052](ADR-0052-the-replay-boundary-at-the-kernels-input.md)).

## Decision

- The record of a tick names each command that did not fit: the player's entity, and which of the sends to that player in the tick it was.
- A replay finds the queue full at exactly those sends. The queue of a replayed player has no practical limit ([ADR-0627](ADR-0627-a-replay-never-finds-a-command-queue-full.md)).

## Consequences

This replaces the consequence of [ADR-0627](ADR-0627-a-replay-never-finds-a-command-queue-full.md): a recording with a command that did not fit replays with the same digests. The sends are counted for each player, so the order in which worlds run does not change the count.
