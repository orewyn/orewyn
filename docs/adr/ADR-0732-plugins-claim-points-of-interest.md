# ADR-0732. Plugins claim points of interest for a mob

## Context

[ADR-0278](ADR-0278-one-index-of-points-of-interest.md) keeps the tickets taken at a point in its chunk, as vanilla does, and no record of who holds them. A plugin that runs villagers needs to take a bed or a job block for one mob and have it free again when that mob is gone, over restarts too.

## Decision

- `host:blocks/write.claim-point` and `release-point` name the mob by its UUID and act at the end of the tick. A claim answers in the next tick, as `find-points` does.
- Who holds a point is in the mob, not in the chunk: the memories `minecraft:home`, `minecraft:job_site` and `minecraft:meeting_point` of vanilla's brain in the NBT that is saved with the entity. A villager of a vanilla save holds its points the same way, so its death frees them too.
- The dimension of a memory is the world ID, as the saved place of a death is.
- A death and every removal for good give the tickets back. A mob that leaves memory with its chunk, or with its world, keeps them.
- A claimed block that stops being its point makes the loaded mobs of that world forget it.
- A mob that a copy takes up from its template holds its points in the copy. A reset of a world makes the mobs that stay forget theirs, as the claims are those of the template again.
- A ticket given back in a chunk that is not loaded loads the chunk and is given back there.

## Consequences

- A mob holds at most one point for each memory, so at most one bed, one job block and one bell.
- A mob that is not loaded when its block goes keeps the memory, as in vanilla. If another mob then claims a new block at that position, the death of the first frees it.
- A ticket that still waits for its chunk at a shutdown stays taken.
- Looking for the holders of a lost point reads every entity of the instance, once for each tick in which a claimed block went.
- A point in a chunk that is not loaded cannot be claimed.
- A save that vanilla opens in a world whose ID is no vanilla dimension keeps the tickets, and vanilla's mobs drop the memory.
