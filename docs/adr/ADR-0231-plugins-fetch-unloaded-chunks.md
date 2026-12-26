# ADR-0231. Plugins fetch chunks that are not loaded

## Context

`host:blocks/read` answers only for loaded chunks ([ADR-0101](ADR-0101-host-blocks-read.md)). A read must not wait for storage inside a time-limited call, and must not change the world.

## Decision

- `host:blocks@0.2.0` has `read.fetch(world, columns)`, which takes chunk positions and returns a ticket. The kernel reads the chunks at the end of the tick: the loaded `full` chunk wins, else the template's in a copy, else the stored one. Nothing is generated, enters the world or is saved.
- The answer is a message from `host:blocks` in the next tick. During that tick every read of `host:blocks/read` also answers for the fetched chunks; `collide` does not. They are dropped at the end of the tick, so the instance holds no chunk for a plugin.
- A plugin fetches at most 64 chunks in one tick.
- `light` and `block-entities` are functions of `read`.

A chunk ticket is rejected, as it would generate, tick and save the chunk. Loading inside the call is rejected, as a slow disk would spend the plugin's time limit.

## Consequences

The tick waits while the kernel reads storage. A large area is read over many ticks. A plugin cannot ask which chunks are stored.
