# ADR-0465. An entity loads the chunk that it is in

## Context

An entity is saved with its chunk ([ADR-0448](ADR-0448-entities-are-saved-with-their-chunk.md)), and only a loaded chunk can be saved. A command or a plugin can spawn or teleport an entity where no chunk is loaded. Writing it into the stored chunk, a file of its own or a new ticket kind are rejected.

## Decision

- Every 20 ticks, a world that saves looks for entities whose chunk is not loaded and pins each such chunk. Once the chunk is loaded, the pin goes, and the chunk leaves after the unload delay, saved with the entity, which leaves the world with it.
- At most 16 chunks of a world load for their entities at a time. The rest wait.
- A save that a later tick cannot complete (a stop, `save-all`, an unload of a world, an export, a template) loads all of them first.

## Consequences

- A chunk that does not exist yet is generated for the entity. A stop can take longer.
- Temporary and read-only worlds, and worlds with no storage, save no entities.
- An entity in a chunk that cannot be read or generated stays in memory and is not saved.
- A crash within a second of the move can still lose the entity.
- A plugin (at most 1024 entities) or an operator can make the instance load and generate chunks by moving entities.
