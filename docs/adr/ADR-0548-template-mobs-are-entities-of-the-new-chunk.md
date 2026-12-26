# ADR-0548. Template mobs are entities of the new chunk

## Context

The mobs of structure templates, such as villagers, golems and animals, must be there as soon as their chunk is generated.

## Decision

- Generation reads each template mob into the entities of the chunk model, as storage reads a saved one, and marks it persistent. The running world takes them up when the chunk arrives.
- From a newly generated chunk, a mob whose type a plugin's spawn rule looks like becomes that plugin's mob and not the vanilla one. A chunk gives its plugin mobs once while the instance runs.
- A vanilla mob leaves memory with its chunk, so a chunk that is generated again brings it again.

## Consequences

A template mob that orewyn does not run is kept with its chunk, unseen.
