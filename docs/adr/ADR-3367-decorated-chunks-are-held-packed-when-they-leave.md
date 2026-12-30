# ADR-3367. Decorated chunks are held packed when they leave

## Context

A generator step that writes the chunks around it ([ADR-0690](ADR-0690-a-generator-step-may-write-the-chunks-around-it.md)) runs once for each chunk, in an order that follows from the requests ([ADR-0739](ADR-0739-writing-steps-run-in-tiles.md)). A chunk that such a step wrote is therefore not a function of the seed and its position. Where no storage takes it, dropping it loses what its neighbours wrote into it.

## Decision

This holds for worlds whose chunks never reach storage: those without storage, read-only ones and copies of a template.

- A chunk is **decorated** once a writing step has run for it or has written into it, at whatever status it is. The kernel notes it when it applies the step. A generator declares nothing more than its plan.
- A decorated chunk that nothing else changed leaves memory as any other chunk does, after `worlds.unload-delay`. The world then holds it packed, in the form of [ADR-0537](ADR-0537-a-chunk-nobody-uses-is-held-packed.md), with what a save would write into it.
- A held chunk is not loaded: it is not ticked, counted, or shown to queries and plugins as loaded.
- A chunk that comes back is taken from the held ones first, then from the template or the save, then from the generator. It has the status and the blocks that it left with, and no step that it has taken runs again.
- Packing and unpacking run beside the ticks where loads and saves do. A chunk stays loaded until its packed form is ready. A recording notes a chunk that comes back as it notes any other load.
- Whatever reads the chunks of such a world that are not loaded, such as an export, a saved template or a fetch by a plugin, reads the held ones too.
- A chunk that is not decorated is dropped and made again. A changed chunk stays loaded, as [ADR-0204](ADR-0204-read-only-worlds.md) and [ADR-0169](ADR-0169-copy-on-write-chunks.md) say.
- A reset of a copy drops the held chunks, and they go with the world.
- A held chunk that does not unpack is a defect of Orewyn. It counts as one that storage could not read: it is logged and never generated over.

Rejected:

- **Keep the chunks loaded:** each costs its whole model, and the sets that ticks and queries walk grow with it.
- **Write them to a temporary file:** a world that is configured to write nothing would need disk space, a file format and its clean-up.
- **Decorate the loaded neighbours again and keep only what reaches the chunk:** where features overlap, the result depends on an order that is gone, so blocks can differ from those that a client has seen. It also costs the slowest step again for up to eight chunks.

## Consequences

- A chunk that comes back is exact for every generator, with no rule for generators to break.
- The memory of a world without storage still grows with the area that its players have seen when its generator decorates, by the packed size of each chunk. It has no limit of its own. A world that is to be explored without bound needs storage.
- With a generator that has no writing step, that memory does not grow.
