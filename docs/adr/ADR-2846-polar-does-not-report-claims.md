# ADR-2846. A conversion to Polar does not report taken points of interest

## Context

A Polar file does not hold the tickets that are taken at the points of interest of a chunk, and the report of a conversion names what a format drops.

## Decision

The claims of a chunk are not a loss of their own. The mobs that take them are entities, which Polar does not hold either, so every ticket is rightly free when the chunk is read.

## Consequences

The report says nothing about claims. The records of points of interest that a chunk of Anvil carries are still reported, as other chunk data. A format that keeps mobs must keep their claims.
