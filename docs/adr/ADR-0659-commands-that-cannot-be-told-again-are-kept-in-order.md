# ADR-0659. A command that cannot be told again is kept, in order

## Context

[ADR-0656](ADR-0656-held-values-are-due-when-their-send-is-dropped.md) sends a value again that the kernel can read back. Other commands that did not fit in a player's queue were still dropped, so the client stayed wrong about its effects, its respawn, its position or what a plugin showed ([#2010](https://github.com/orewyn/orewyn/issues/2010)). Most of them say what changed, so no read of the kernel can tell them again.

## Decision

- Such a command is kept as it was sent, and goes once the queue has room. No sender and no feature has code for this.
- While something is kept for a player, nothing newer goes to that player: kept commands queue up behind it, held values are due, chunks wait, and sounds, particles, chat and the like are dropped.
- At most 1,024 commands (four queues) are kept for one player. One more disconnects the player.
- The match of ADR-0656 now says for each command whether it is due, dropped or kept.

Telling each feature's state again from the kernel was not chosen: every feature would need its own code, and a new one would be easy to miss.

## Consequences

- A client that stays behind for long is disconnected, where it stayed connected with a wrong view.
- A kept command can arrive late, after the kernel has moved on. The commands behind it arrive in order, so the client ends in the right state.
- Chat that a full queue refused is lost, also while the client catches up.
- A replay takes the full queues from the recording, so it keeps and disconnects as the run did.
