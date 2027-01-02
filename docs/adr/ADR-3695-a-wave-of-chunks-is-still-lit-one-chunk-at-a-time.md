# ADR-3695. A wave of chunks is still lit one chunk at a time

## Context

Initial light should cost at most half of the vanilla engine's best case ([issue 329](https://github.com/orewyn/orewyn/issues/329)). The proposed way was one grid for the chunks of a wave, as a chunk section's masks are made nine times when each chunk is lit with its own 3 by 3 grid.

## Decision

`vanilla:lighting` still lights one chunk from its own 3 by 3 grid, and the kernel hands chunks over one at a time. The cost of the nine lightings is cut inside the engine: the palette entries with the same flags are looked for together in the words of a chunk section, only the masks that were written are cleared, a wholly air or stone chunk section is written 16 rows at a time, and a light section of one level is found before its nibbles are built.

## Consequences

Every chunk gains, also one that becomes ready alone. A grid for a strip of chunks would help only chunks that become ready side by side along one axis, which depends on the way that a player moves, and needs a second way to hand chunks to a light provider. It stays open if light must cost less: the masks are still the largest part together with the spreading.
