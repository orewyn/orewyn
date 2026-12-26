# ADR-0485. Connection health reaches plugins as neutral figures, once a tick

## Context

A plugin that judges behaviour needs what events do not show about a connection. Only the edge sees packets, no figure may name a Java packet type ([ADR-0005](ADR-0005-one-protocol-variant-behind-the-edge.md)), and the figures must be bounded and replayable.

## Decision

- `orewyn:player/connection` is a client event ([ADR-0103](ADR-0103-client-events.md)), at most one for each player in a tick, after the tick's other client actions. A tick in which the client sent nothing has none.
- The kinds of packet are `moves`, `actions`, `screens`, `chat`, `replies` and `other`. A packet dropped without ending the connection has the reason `stale-moves`, `unasked-replies` or `invalid`. A client over its budget or with a packet that does not decode is disconnected, so these are not counted.
- The edge adds to a meter in shared memory once for each read, and the kernel takes the meters at the start of a tick. No queue holds them, so a client cannot fill one. Every count saturates.
- The kernel takes them only while a plugin subscribes, and each sample is a kernel input, so a replay gives the same values ([ADR-0052](ADR-0052-the-replay-boundary-at-the-kernels-input.md)).

## Consequences

- A figure belongs to the tick in which the instance takes it, not to the client's tick.
- Behind a proxy the meters are the proxy's: it sends them to the game instance once a tick, which adds up what reached it in its own tick. The proxy raises no event.
- `unasked-replies` counts keep-alive answers only, because a client confirms teleports that a later one replaced.
