# ADR-0147. Block changes apply in the kernel

## Context

A client predicts a block change, and must receive the changed blocks before the acknowledgement, or it first restores its old view and then changes again.

## Decision

- The kernel applies a dig or a placement after the events are decided. An action that no plugin watches applies when the queue is drained, after the moves that the client sent before it.
- At the end of the tick the kernel sends the changed blocks to every client that has the chunk (one `block_update`, or one `section_blocks_update` for each chunk section), then `block_changed_ack` with the highest sequence number of the tick, as vanilla does.
- A refused or cancelled change sends the true state of the blocks that the client may have predicted. A change that the kernel refuses (reach, break time, a placement that cannot be) reaches no react handler, like a cancelled one.
- All block changes go through one writer in the kernel. Neighbour updates run from a queue, depth first in vanilla's order, with vanilla's limit of 1,000,000.
- The kernel checks what a client claims: the game mode (creative or survival), a reach of 6 blocks from the eyes, the break time with the held tool in survival (vanilla's threshold of 0.7), and that no player stands where a full cube would go.

## Consequences

A plugin decides before the world changes.
