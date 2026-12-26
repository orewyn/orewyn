# ADR-0533. A budget for the collision work of one player's moves

## Context

Each move packet is checked against the blocks on its own ([ADR-0150](ADR-0150-movement-validation-behind-the-movement-event.md)), so a player that alternates between far points can make the kernel thread scan without bound.

## Decision

- Each player has 16,384 blocks of swept boxes in a tick. A move is charged the blocks of its box, from the last accepted position to the new one, at the tallest pose with its step up and the layer below, at most 65 along an axis.
- The charge is taken before any block is read. A move that does not fit is refused like any other: the player is set back, and nothing is charged.
- It is not a config key and applies with the movement game rules off too.

## Consequences

With `player_movement_check` off, one move longer than about 25 blocks on each axis is refused.
