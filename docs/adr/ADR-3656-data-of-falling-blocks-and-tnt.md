# ADR-3656. Plugins change the data of falling blocks and primed TNT through `host:nbt`

## Context

[ADR-3627](ADR-3627-data-of-boats-and-placed-entities.md) reached boats and placed entities. Falling blocks and primed TNT also live with their chunks and still answered that there is no such entity.

## Decision

A selector finds each falling block and primed TNT of a loaded chunk, as vanilla does, which is how a plugin learns its UUID. This widens [ADR-2734](ADR-2734-selectors-and-riding-reach-chunk-entities.md). The acts and seats of `host:entities/any` do not reach them.

`host:nbt` reads and changes each as the compound that a save writes, without `id`, with the UUID that clients and plugins know it by. `UUID` and `Passengers` stay. A move goes only to a loaded chunk, and a falling block cannot be air. A change of the block, the fuse or the looks shows the entity to its viewers anew, because its spawn says them.

## Consequences

A viewer sees a changed block or fuse as the same entity that appears again. A change of `host:nbt/write` can change what lands in the world without `host:blocks/write`, as `/data` does.
