# i0431. Pre-generation runs in the kernel

Status: accepted

## Context

New terrain is the largest cost of a crowd that joins ([issue 431](https://github.com/orewyn/orewyn/issues/431)). Admins of vanilla and Paper use a plugin for this. The run has to go on after a restart, leave ticks short while players are on, and make the chunks that a player would have made.

## Decision

- A built-in command, `pregenerate`, not a plugin: a plugin can neither keep chunks loaded nor know what storage holds yet.
- A run asks the chunk manager for chunks as any viewer does, through the generator's plan, so the chunks are the same ([ADR 0370](0370-served-chunks-are-decorated-once-in-a-colour-order.md)). They queue behind the chunks of players and are made on the same threads beside the ticks ([ADR i1505](i1505-chunks-are-made-beside-the-ticks.md)). 64 are asked for at once, and a done chunk leaves memory after 40 ticks in place of `unload-delay`.
- The order is fixed by the area: bands of 16 rows, column by column. So a run is its area and one number.
- The number is recorded right after a save of the world that left nothing unsaved, and at a stop. It is kept in one JSON file beside the access lists (`pregenerate-file`), not in the world, so it works with every storage.

## Consequences

- After a crash, the chunks done since the last save are asked for again. Those that were saved are only read.
- The speed is bounded by 64 chunks in flight, with nobody online as well.
- A replay of a recording runs no pre-generation.
