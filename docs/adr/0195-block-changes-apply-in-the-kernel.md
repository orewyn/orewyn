# 0195. Block changes apply in the kernel

Status: accepted. Changes the acknowledgement of [0127](0127-interaction-and-payload-events.md).

## Context

Since the client events milestone the edge acknowledged each dig and use-on-block packet at once. Once these packets change blocks, the client must receive the changed blocks before the acknowledgement, or it first restores its old view and then changes again.

## Decision

- The kernel applies a dig or a placement in the Apply state, after the events are decided. An action that no plugin watches applies when the queue is drained, after the moves that the client sent before it.
- At the end of the tick the kernel sends the changed blocks to every client that has the chunk (one `block_update`, or one `section_blocks_update` for each chunk section), then `block_changed_ack` with the highest sequence number of the tick, as vanilla does. Only `use-item`, which changes no block yet, is still acknowledged at the edge.
- A refused or cancelled change sends the true state of the blocks that the client may have predicted. A change that the kernel refuses (reach, break time, a placement that cannot be) reaches no react handler, like a cancelled one. In a game mode that cannot build, or a world without blocks, nothing is attempted and the react handlers run as before.
- All block changes go through one writer in `orewyn-kernel` (`blocks/write.rs`). Neighbour updates run from a queue in its own module (`blocks/neighbors.rs`), depth first in vanilla's order with vanilla's limit of 1,000,000.
- The kernel checks what a client claims: the game mode (creative or survival), a reach of 6 blocks from the eyes, the break time of the empty hand in survival (vanilla's threshold of 0.7), and that no player stands where a full cube would go.
- The minimum inventory is the creative hotbar and the selected slot. The config key `game-mode` sets the mode that players join in; the default stays `spectator`.

## Consequences

A plugin still decides before the world changes. Survival placing uses what the creative hotbar holds and takes nothing, until inventories (inventories milestone). Because `use-item` is acknowledged at once, its number can overtake a block change of the same tick, and the client may then show the old block for one tick. A survival player with a tool breaks faster than the empty hand, so the kernel refuses that break until then. Block entities are not created on placement.
