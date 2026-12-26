# i1423. A budget for the collision work of one player's moves

Status: accepted

## Context

Each move packet is checked against the blocks on its own ([0199](0199-movement-validation-behind-the-movement-event.md)), and the distance limit is from where the tick started, not on the work. A player that alternates between two far points makes the kernel thread scan thousands of blocks for each of hundreds of packets, and more with `player_movement_check` off.

## Decision

- Each player has 16,384 blocks of swept boxes in a tick. A move is charged the blocks of its box, from the last accepted position to the new one, at the tallest pose with its step up and the layer below, at most 65 along an axis.
- The charge is taken before any block is read. A move that does not fit is refused like any other: the player is set back, and nothing is charged.
- The longest move that vanilla allows, a glide of 38 blocks, covers about 15,000. A step covers about 30.
- It is not a config key and applies with the movement game rules off too.

## Consequences

The reads of one player in a tick are a small multiple of the budget. With `player_movement_check` off, one move longer than about 25 blocks on each axis is refused.
