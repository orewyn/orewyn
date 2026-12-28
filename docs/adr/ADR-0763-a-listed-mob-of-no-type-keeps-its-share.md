# ADR-0763. A listed mob of no type keeps its share

## Context

A provider of mobs replaces the spawn lists of the data ([ADR-0664](ADR-0664-the-provider-of-mobs-lists-what-spawns.md)), and may not run every mob that vanilla lists. Without the weights of the others, a mob that it does run spawns more often than in vanilla.

## Decision

A `ListedMob` whose `kind` is empty holds its weight in the draw and spawns nothing. A type that the data does not know is still left out with its weight.

## Consequences

- A provider keeps vanilla's rate of one mob by listing the rest of vanilla's weight under no type.
- The empty entry is in the list like any other, so a draw that falls on it ends that group of the cycle.
