# ADR-0696. The kernel counts inhabited time once a second, beside the chunk

## Context

Vanilla adds one tick to the `InhabitedTime` of every chunk that may spawn mobs, each tick, and its local difficulty needs 3,600,000 of them. A plugin reads chunks from a snapshot that changes only when a chunk does.

## Decision

- The kernel counts once a second and adds 20 ticks.
- The counted times are kept in a map beside the chunks, which is published to plugins. A chunk that was never counted answers with what it was loaded with.
- The time is written into the chunk's NBT when the chunk is saved. Time alone rewrites a chunk when it unloads and at a flush, not at an autosave.

## Consequences

No chunk is copied or sent to storage because a player stands near it. The time is at most a second off vanilla's, which moves the local difficulty by less than 0.00002. A crash loses the time counted since the chunk was last written. A copy of a template and a read-only world forget it when the chunk unloads.
