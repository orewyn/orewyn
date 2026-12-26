# i1424. Refuse a position outside the range of the world

Status: accepted

## Context

A position from a client was only checked to be finite. A world without a physics provider does not check moves, so one packet put a player at any finite position inside the border, such as y = 1e300. Vanilla clamps such a position to 3.0E7 blocks across and 2.0E7 up and down.

## Decision

`Acted::new` drops a move of a player or a vehicle to a position outside vanilla's range, as it drops one that is not finite. The connection stays, and the packet counts as `invalid` in the connection health. We do not clamp: a clamped position is one that the client never sent.

## Consequences

Every path into the kernel has the check, also through a proxy, and without a physics provider. A client that sends such a position differs from vanilla: it stays where it was, and it gets no setback until the instance next teleports it.
