# ADR-0627. A replay never finds a command queue full

## Context

The kernel sends each player commands through a bounded queue, and what it does next can depend on whether a command fitted: a chunk change that does not fit takes the chunk from that client's view. A replay has no client that reads the queue ([ADR-0052](ADR-0052-the-replay-boundary-at-the-kernels-input.md)).

## Decision

The queue of a player who joins from a recorded input has no practical limit, and the replay empties it after each tick.

## Consequences

A recording in which a command did not fit, because a client read too slowly, differs from its replay: no input says that the queue was full.
