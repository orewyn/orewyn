# ADR-0190. A move into a chunk that is not loaded counts

## Context

If moves through unloaded chunks are ignored, a player who flies ahead of world generation is set back, and the chunks ahead are not asked for.

## Decision

A chunk that is not loaded has no blocks for the movement check ([ADR-0150](ADR-0150-movement-validation-behind-the-movement-event.md)). The move counts and the speed limit still applies. Blocks in loaded chunks still stop the move. Vanilla does the same.

## Consequences

A modified client can move into terrain where the chunk is not loaded yet, at no more than the normal speed limit. It is not set back when the chunk arrives, because a player who is already inside a block may move out of it.
