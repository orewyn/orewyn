# ADR-1518. Containers that the tick reads are decoded once

## Context

A hopper with nothing to move read its own block entity and the one above from NBT in every tick, so the cost grew with the hoppers that were loaded.

## Decision

Each chunk keeps the decoded contents of the containers that were read, beside the bytes they came from. A read compares the bytes and decodes them again only when they differ. The bytes stay the block entity: they are what is saved, sent and given to plugins.

## Consequences

No writer has to say that it changed a container, at the price of a comparison on each read and a second copy of the bytes of each container that was read. Both leave memory with the chunk. Container minecarts and chest boats keep their contents in entity data and are still decoded on each read.
