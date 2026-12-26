# ADR-0205. Particle batches through `host:display`

## Context

A host call for each particle of one kind without options cannot draw large, coloured, animated shapes.

## Decision

- The function `particles` of `host:display/write` shows a batch to one player: an origin, at most 64 kinds (name, force flag, options) and at most 2048 particles (kind, offset, velocity), as bytes. The host checks every limit and number before the edge sees them.
- The options are neutral values, not packet types, and the edge pairs the name with them. A block state must exist, and a dust size is from 0.01 to 4, because the client drops its connection otherwise.
- A velocity is sent as the client's directional form: a count of 0, the velocity as the spread and a speed of 1.
- The edge writes a whole batch at once.

## Consequences

Each particle is still one packet, so the bytes a player receives grow with the effect. There is no call for all players near a point, and `item` and `vibration` particles are not supported.
