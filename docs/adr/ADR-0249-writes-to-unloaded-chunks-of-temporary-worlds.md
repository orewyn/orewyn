# ADR-0249. Writes reach unloaded chunks of temporary worlds

## Context

A scratch world is a void world or a copy of a template, and a plugin builds in it while nobody is there.

## Decision

- Every temporary world has chunks. A void one has empty chunks that are finished as soon as they load.
- `host:blocks/write` loads the chunks that it writes in every world without storage.
- A write to a chunk that the generator has still to finish is held, in order, and the chunk is wanted at `full` until then. The writes apply when the chunk is finished, so the generator cannot overwrite them.
- At most 256 chunks and 262144 writes of one world wait. A write beyond that is left out and logged at `debug`.

Generating in the tick of the write can take seconds, and refusing the write would make the plugin poll for a chunk that nothing loads.

## Consequences

A read does not see a held write until the chunk is finished. Written chunks of a temporary world stay in memory until the world unloads. A block entity written after its block waits with it.
