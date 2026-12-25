# i1125. An entity loads the chunk that it is in

Status: accepted. It replaces the first known limit of [ADR i1036](i1036-entities-are-saved-with-their-chunk.md).

## Context

An entity is saved with its chunk, and only a chunk that is loaded can be saved. An entity that a command or a plugin spawned or teleported where no chunk was loaded was gone after a restart ([issue 1125](https://github.com/orewyn/orewyn/issues/1125)). Vanilla loads the chunk that it teleports an entity to.

## Decision

- Every 20 ticks, a world that saves looks for entities whose chunk is not loaded, and pins each such chunk. Once the chunk is loaded, the pin goes and the chunk leaves after the unload delay, saved with the entity, which leaves the world with it.
- At most 16 chunks of a world load for their entities at a time. The rest wait.
- A save that a later tick cannot complete (a stop, `save-all`, an unload of a world, an export, a template) loads all of them first.

Rejected:

- Writing the entity into the stored chunk without loading it. It needs a second path through every storage format and through the upgrade of old data, and it cannot write a chunk that does not exist yet.
- Keeping such entities in a file of their own. Vanilla would not find them.
- A new kind of chunk ticket. A ticket also runs block ticks around it and is listed to plugins.

## Consequences

- A chunk that does not exist yet is generated for the entity, as when a player goes there.
- A stop can take longer when many entities are in chunks that are not loaded.
- In a temporary or read-only world, and in a world with no storage, nothing changes: such a world saves no entities.
- An entity in a chunk that cannot be read or generated stays in memory and is not saved.
- A crash within a second of the move can still lose the entity.

The security questions ([standards](../design/security.md)): a plugin or an operator can now make the instance load and generate chunks by moving entities, which `keep-chunk`, `/forceload` and `/tp` already allow. The number that loads at a time is bounded between saves, and a plugin has at most 1024 entities. There is no new listener, packet, host import, file reader, queue or config key.
