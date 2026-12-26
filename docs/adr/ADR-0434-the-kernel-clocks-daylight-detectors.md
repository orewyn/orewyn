# ADR-0434. The kernel clocks daylight detectors

## Context

A daylight detector changes with no neighbour and no scheduled tick: vanilla's block entity reads the sky every 20 game ticks. A scheduled tick would be saved with the chunk, which vanilla does not do.

## Decision

A world keeps the positions of its detectors, as for hoppers. Every 20 ticks the kernel calls the tick of the live block at each of them that a player keeps active.
