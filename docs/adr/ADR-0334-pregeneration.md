# ADR-0334. Pre-generation runs in the kernel

## Context

New terrain is the largest cost of a crowd that joins. A run must go on after a restart, keep ticks short while players are on, and make the chunks that a player would have made.

## Decision

- `pregenerate` is a built-in command, not a plugin: a plugin can neither keep such chunks loaded nor know what storage holds.
- A run asks the chunk manager for chunks as any viewer does, through the generator's plan, so the chunks are the same. They queue behind the chunks of players and are made beside the ticks ([ADR-0550](ADR-0550-chunks-are-made-beside-the-ticks.md)). 64 are asked for at once, and a done chunk leaves memory after 40 ticks in place of `unload-delay`.
- The order is fixed by the area: bands of 16 rows, column by column. So a run is its area and one number.
- The number is recorded right after a save of the world that left nothing unsaved, and at a stop. It is kept in one JSON file beside the access lists (`pregenerate-file`), not in the world, so it works with every storage.

## Consequences

After a crash, the chunks done since the last save are asked for again. The speed is bounded by 64 chunks in flight, also with nobody online. A replay runs no pre-generation.
