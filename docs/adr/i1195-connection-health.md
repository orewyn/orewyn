# i1195. Connection health reaches plugins as neutral figures, once a tick

Status: accepted

## Context

The learned anti-cheat needs to see what a connection does that events do not show: packets by kind, bytes, bursts, refused packets, the share of the packet budget and keep-alive timing ([assay design](https://github.com/orewyn/assay/blob/main/docs/design/anticheat-learning.md#host-and-sdk-gaps)). Only the edge sees packets, and no figure may name a Java packet type ([ADR 0006](0006-one-protocol-variant-behind-the-edge.md)). The figures must be bounded however a client behaves, and a replay must give them again.

## Decision

- `orewyn:player/connection` is a client event ([ADR 0132](0132-client-events.md)), at most one for each player in a tick, after the tick's other client actions. A tick in which the client sent nothing has none, so silence shows as a gap in `seq` order and as a burst afterwards.
- The kinds are `moves`, `actions`, `screens`, `chat`, `replies` and `other`. Three reasons say why a packet was dropped without ending the connection: `stale-moves`, `unasked-replies` and `invalid`. A client that goes over its budget or sends a packet that does not decode is disconnected, so those are not counts.
- The edge adds to a meter in shared memory once for each read, and the kernel takes the meters at the start of a tick. No queue holds them, so a client cannot fill one. Every count saturates.
- The kernel takes them only while a plugin subscribes, and each sample is a kernel input, so a replay gives the same values ([ADR 0059](0059-the-replay-boundary-at-the-kernels-input.md)).

## Consequences

- With no subscriber the cost is a few additions for each packet and one lock for each read.
- A figure belongs to the tick in which the instance takes it, not to the client's own tick. Arrival time inside a tick is left to [orewyn/orewyn#1196](https://github.com/orewyn/orewyn/issues/1196).
- Behind a proxy the meters are the proxy's: it sends them to the game instance once a tick, and the game instance adds up what reached it in its own tick. The proxy raises no event.
- `unasked-replies` counts keep-alive answers only. A client confirms teleports that a later one replaced, so an unexpected confirmation is no sign of anything.
