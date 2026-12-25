# i1499. Template mobs are entities of the new chunk

Status: accepted

## Context

Generation wrote the mobs of structure templates into the opaque part of a new chunk, from which only the spawn rules of plugins read them ([ADR i0209](i0209-plugin-mobs-of-structure-templates.md)). So a new village had no villagers, golems or animals until the world was saved and the instance restarted ([issue 1499](https://github.com/orewyn/orewyn/issues/1499)). The running world has since learned to run and save vanilla mobs.

## Decision

- Generation reads each template mob into the entities of the chunk model, as storage reads a saved one, and marks it persistent.
- The running world takes them up when the chunk arrives, as it does those of a loaded chunk.
- From a newly generated chunk, a mob whose type a plugin's spawn rule looks like becomes that plugin's mob and not the vanilla one. A chunk gives its plugin mobs once while the instance runs.
- A vanilla mob needs no such guard: it leaves memory with its chunk, so a chunk that is generated again brings it again.

## Consequences

- The generator's way to add to the opaque entity list and the spawning's way to read it are gone.
- A template mob that orewyn does not run is kept with its chunk, unseen.
