# ADR-2774. Tickets added together are one request

## Context

[ADR-0739](ADR-0739-writing-steps-run-in-tiles.md) makes each ticket a request of its own. One `forceload add` of a wide area then ran its writing steps one chunk after the other, each link waiting for a tick, while generation threads stood idle.

## Decision

The tickets that are added together are one request: the chunks of one `forceload add`, and the tickets that a world reads from its save or counts again after a reset. A ticket that comes alone is a request of its own, as before. The rest of ADR-0739 stands.

## Consequences

- The chunks of one command take the writing step in four turns of tiles.
- The order of decoration, and so what overlapping decorations leave at chunk borders, differs from that of one request for each chunk. It still follows from the requests alone, not from the threads.
- The SDK adds tickets one at a time, so each ticket of a plugin stays a request.
