# 0199. The instance checks moves after the movement event, against the live world

Status: accepted; the rule for chunks that are not loaded is replaced by [0284](0284-moves-into-unloaded-chunks-count.md)

Supersedes [0070](0070-positions-without-validation.md).

## Context

[Milestone 0.2.0](../milestones/0.2.0.md): the instance has to refuse impossible moves and set the player back when vanilla would, and plugins have to keep seeing every move ([ADR 0132](0132-client-events.md)).

## Decision

- A world with a physics provider checks each move packet on its own, in the apply phase: after the plugins' decisions, so a plugin sees every move and cannot make the instance accept a refused one. A world without a provider trusts positions, as before.
- The checks are vanilla's: moved too quickly (100 blocks squared a packet, 300 when gliding, times at most five packets in a tick), moved wrongly (the blocks allow a horizontal distance that differs by more than 1/16 block; not in creative), and into a block. A block counts for the last one with the shape that the feet find before the move, which matters for scaffolding, whose floor exists only for feet above it. Spectators are only checked for speed.
- A refused move and a cancelled move take one path, the setback of [ADR 0111](0111-host-clients-and-the-setback-rule.md), to the last accepted position.
- `ponytail:` a replay loads no chunks and checks no move, so the replay of a session with a refused move differs from it. Upgrade path: record the verdicts.
- A refused move raises no react: the handlers that decide are where a plugin sees it, as for every refused event ([events](../design/events.md)).

## Consequences

A move that no plugin watches costs a collision check instead of being merged with the others of its tick. There is no check of vertical cheating beyond speed and collision (flying in survival is not refused); that is the anti-cheat plugin's job.
