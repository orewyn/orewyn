# ADR-0256. Equipment, swings and cracks go to whoever tracks the player

## Context

The kernel has the inventory and the dig; a client reports a punch but not the swing of a use.

## Decision

- Tracking sends a player's viewers what it holds and wears: every filled slot when it comes into view, then only the slots that changed, compared once a tick. The message is neutral (`Tracked::Equipment`); the edge writes the items as it does for a window. A viewer gets the item components that vanilla sends.
- A punch is a swing unless a plugin cancels `orewyn:player/swing`. A use of an item on a block that places or changes something is a swing too. One swing for each arm goes out in a tick, however many the client sent.
- The cracks come from the dig that the kernel times, not from the client: stages 0 to 9 to the viewers within 32 blocks of the block, and a removal to everyone who was told, when the dig ends for any reason.

## Consequences

- Every swing is the default one (whack, 6 ticks); the `swing_animation` component of an item is not read.
- A use that does not touch a block, and an attack, swing only what the client itself reports.
