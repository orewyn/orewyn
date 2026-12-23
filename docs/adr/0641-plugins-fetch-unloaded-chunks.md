# 0641. Plugins fetch chunks that are not loaded

Status: accepted

## Context

`host:blocks/read` answers only for loaded chunks ([ADR 0130](0130-host-blocks-read.md)). A plugin that reads a build far from every player, or that exports a world, needs the stored chunks too, and light and block entities. A read must not wait for storage inside the call, which has a time limit, and it must not change the world.

## Decision

- `host:blocks@0.2.0`. `read.fetch(world, columns)` takes chunk positions and returns a ticket. The kernel reads the chunks at the end of the tick: the loaded `full` chunk wins, else the template's in a copy, else the stored one. Nothing is generated, enters the world or is saved.
- The answer is a message from `host:blocks` in the next tick, as the database and the structure search answer. During that tick every read of `host:blocks/read` also answers for the fetched chunks; `collide` does not. They are dropped at the end of the tick, so the instance holds no chunk for a plugin.
- A plugin fetches at most 64 chunks in one tick.
- `light` and `block-entities` are new functions of `read`.

## Alternatives

- A chunk ticket that loads the chunk into the world: it runs the generator, ticks the chunk and saves it, so reading would change the world.
- Loading inside the call: a slow disk would spend the plugin's time limit and stop the plugin.

## Consequences

`ponytail:` the kernel reads storage on the tick thread's pool and the tick waits, as it does when a chunk loads for a player. Upgrade path: read on a thread beside the tick and answer in a later tick; the contract already allows the answer to come later than the next tick if its text says so. A large area is read over many ticks. A plugin cannot ask which chunks are stored; the export contract lists them.
