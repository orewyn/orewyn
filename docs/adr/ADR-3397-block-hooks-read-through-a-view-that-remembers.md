# ADR-3397. Block hooks read through a view that remembers the chunk section

## Context

A block hook reads many blocks around one position, and each read from the running world searches the chunk map. The map stays ordered, because saving and replays walk it in order.

## Decision

The kernel hands a block hook a view that keeps the chunk and the chunk section of its last read. The view borrows the world, so it cannot outlive a write. A value in a packed section is found by multiplying with the inverse of the number of values in a word.

## Consequences

The hooks of live blocks write while they read, so no such view holds for them. Each packed storage holds one more word.
