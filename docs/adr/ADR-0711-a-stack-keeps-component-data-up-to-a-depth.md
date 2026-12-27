# ADR-0711. A stack keeps component data up to a size and a depth

## Context

A client can send item component NBT nested up to the network limit of 512 levels. Saving a stack wraps it in more compounds, so what is saved can be deeper than the instance reads back. A stack over 32 KiB of components, which data from outside can make, lost them all when a creative player moved it ([ADR-0701](ADR-0701-a-creative-client-gets-and-gives-back-custom-data.md)). This replaces what that record says about such a stack.

## Decision

- The components of a stack from a client, a plugin or a command are at most 32 KiB and nest at most 256 deep, which leaves half of the reader's limit to what wraps them.
- A creative action that would fill a slot with more is refused, and so is one on a slot that already holds more. The client is sent its window again.
- Data that is loaded is not cut down.

## Consequences

- A stack over a limit stays where it is when a creative player tries to move or delete it. Survival moves and `/clear` still work on it.
- Data that nests deeper than 256, which vanilla allows up to its own limit, cannot be given to an item by a client, a plugin or a command.
