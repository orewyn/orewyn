# 0284. A move into a chunk that is not loaded counts

Status: accepted

## Context

[0199](0199-movement-validation-behind-the-movement-event.md) did not count a move whose start or end was in a chunk that is not loaded. The kernel's position then stayed behind while the client flew on. The next move that it judged was measured from that old position and refused as too fast, so a player in creative who flew ahead of world generation was set back. The chunk tickets follow the kernel's position, so a held position also stopped the chunks ahead from being asked for.

## Decision

A chunk that is not loaded has no blocks for the movement check. The move counts and the speed limit still applies. Blocks in loaded chunks still stop the move.

Vanilla does the same: `Level.getChunkForCollisions` does not load a chunk, and a missing one has no collision shapes.

## Consequences

A modified client can move into terrain where the chunk is not loaded yet, at no more than the normal speed limit. It is not set back when the chunk arrives, because a player who is already inside a block may move out of it. Vanilla has the same gap, and a client has no chunk data there.
