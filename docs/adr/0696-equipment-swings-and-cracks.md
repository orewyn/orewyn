# 0696. Equipment, swings and cracks go to whoever tracks the player

Status: accepted. It adds to [ADR 0665](0665-tracking-in-the-tick.md).

## Context

A client saw other players move but not what they held or wore, their arm swings or the cracks in a block that they mined. The kernel has the inventory and the dig; a client reports a punch but not the swing of a use.

## Decision

- Tracking tells a player's viewers what it holds and wears: every filled slot when it comes into view, then only the slots that changed, compared once a tick. The message is neutral (`Tracked::Equipment`); the edge writes the items as it does for a window.
- A punch is a swing unless a plugin cancels `orewyn:player/swing`. A use of an item on a block that places or changes something is a swing too, as vanilla's instance sends it. One swing for each arm goes out in a tick, however many the client sent.
- The cracks come from the dig that the kernel times, not from the client: stages 0 to 9 to the viewers within 32 blocks of the block, and a removal to everyone who was told, when the dig ends for any reason.

## Differences from vanilla

- Every swing is the default one (whack, 6 ticks); the `swing_animation` component of an item is not read.
- A use that does not touch a block, and an attack, swing only what the client itself reports.
- NPCs hold and wear nothing.

## Consequences

- One comparison of six slots for each player in each tick. A client cannot make its viewers get more than one equipment or swing message for each of its slots and arms in a tick.
- The six questions of the [security standards](../design/security.md): no new packet from a client, host import, listener, queue or config key, and no file reader. A viewer is sent the item components that vanilla sends.
