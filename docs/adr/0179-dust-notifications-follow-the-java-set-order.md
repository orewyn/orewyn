# 0179. Dust notifications follow the Java set order

Status: accepted

## Context

When the power of a dust changes, vanilla notifies seven positions in the iteration order of a
`java.util.HashSet<BlockPos>`. That order is visible to circuits, and no Rust collection gives
it.

## Decision

The engine computes the order from the positions: bucket of a 16-slot table by Java's hash, then
order of insertion.

## Consequences

Parity without a hash map in the engine. A unit test holds orders taken from a JDK 25 run. A
vanilla version that changes `BlockPos.hashCode` or the collection needs the same change here.
