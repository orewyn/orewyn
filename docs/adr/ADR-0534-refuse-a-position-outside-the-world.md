# ADR-0534. Refuse a position outside the range of the world

## Context

A world without a physics provider does not check moves, so one packet could put a player at any finite position.

## Decision

`Acted::new` drops a move of a player or vehicle to a position outside vanilla's range (3.0E7 blocks across, 2.0E7 up and down), as it drops one that is not finite. The connection stays, and the packet counts as `invalid` in the connection health. Nothing is clamped: a clamped position is one that the client never sent.

## Consequences

Unlike in vanilla, such a client gets no setback until the instance next teleports it.
