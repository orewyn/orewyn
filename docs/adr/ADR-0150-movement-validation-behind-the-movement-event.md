# ADR-0150. The instance checks moves after the movement event, against the live world

## Context

The instance has to refuse impossible moves and set the player back when vanilla would, and plugins have to keep seeing every move ([ADR-0103](ADR-0103-client-events.md)).

## Decision

- A world with a physics provider checks each move packet on its own, after the plugins' decisions, so a plugin sees every move and cannot make the instance accept a refused one. A world without a provider trusts positions.
- The checks are vanilla's: moved too quickly (100 blocks squared a packet, 300 when gliding, times at most five packets in a tick), moved wrongly (the blocks allow a horizontal distance that differs by more than 1/16 block; not in creative), and into a block. A block counts with the shape that the feet find before the move, which matters for scaffolding, whose floor exists only for feet above it. Spectators are only checked for speed.
- A chunk that is not loaded has no blocks for the check ([ADR-0190](ADR-0190-moves-into-unloaded-chunks-count.md)).
- A refused move and a cancelled move take one path, the setback of [ADR-0089](ADR-0089-host-clients-and-the-setback-rule.md), to the last accepted position.
- A refused move raises no react: the handlers that decide are where a plugin sees it.

## Consequences

A move that no plugin watches costs a collision check instead of being merged with the others of its tick. There is no check of vertical cheating beyond speed and collision (flying in survival is not refused); that is a plugin's job.
