# i0935. The kernel clocks daylight detectors

Status: accepted

## Context

A daylight detector changes with no neighbour and no scheduled tick: vanilla's block entity
reads the sky every 20 game ticks. A scheduled tick would be saved with the chunk, which vanilla
does not do.

## Decision

A world keeps the positions of its detectors, as it does for hoppers. Every 20 ticks the kernel
calls the tick of the live block at each of them that a player keeps active.

## Consequences

Saved chunks stay as vanilla writes them. Another block that reads the world on a clock can
join the same list.
