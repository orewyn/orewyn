# 0674. Writes to unloaded chunks of temporary worlds

Status: accepted

## Context

A scratch world is a void world or a copy of a template, and a plugin builds in it while nobody is there. A write loaded the chunk in a copy only. A void world had no chunks at all, and in a world with a generator the write was left out.

## Decision

- Every temporary world has chunks. A void one has empty chunks that are finished as soon as they load.
- `host:blocks/write` loads the chunks that it writes in every world without storage.
- A write to a chunk that the generator has still to finish is held, in order, and the chunk is wanted at `full` until then. The writes apply when the chunk is finished, so the generator cannot overwrite them.
- At most 256 chunks and 262144 writes of one world wait. A write beyond that is left out and logged at `debug`.

Rejected: generating in the tick of the write, as `set-stored-blocks` loads, because generation can take seconds. Rejected: refusing the write, which would make the plugin poll for a chunk that nothing loads.

## Consequences

Players in a void temporary world now get empty chunks and fall, where before they got none. A read does not see a held write until the chunk is finished. Written chunks of a temporary world stay in memory until the world unloads, so a plugin that writes across many chunks costs memory for each, as it already did in a copy. A block entity written after its block waits with it.
