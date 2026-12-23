# 0452. A piece keeps the height it settles on in the chunks that it meets

Status: accepted

## Context

Vanilla moves a temple or a hut to the ground when the first chunk places it, from the heights of that moment, and keeps the result on the piece. Later chunks of the piece use it. orewyn's served world may not keep anything on a piece ([ADR 0370](0370-served-chunks-are-decorated-once-in-a-colour-order.md)): a worker would then give other bytes for a chunk depending on what it decorated before. Taking the heights of the bare terrain instead would be deterministic, but would differ from vanilla wherever an earlier decoration put a tree under the piece.

## Decision

The height is data of the world, not of the piece. `Region::keep_note` stores it in every chunk that the piece meets, and `ChunkChanges` carries it with the rest of a decoration, so a later decoration reads what an earlier one decided. `Frame::settle_on_average` and `Frame::settle_on_lowest` use it. The data that a chunk saves takes the height from the chunk as well.

## Consequences

The order dependence is vanilla's and no more: the parity check, which replays vanilla's order, sees vanilla's heights, and a served chunk depends only on the seed and its position. A piece meets only chunks next to the one that settles it, so it can be at most 2 by 2 chunks, or 3 by 3 when the first chunk is its middle. Anything else that a piece must remember between chunks goes the same way.
