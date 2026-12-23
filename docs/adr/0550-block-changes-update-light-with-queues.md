# 0550. Block changes update light with vanilla's queues

Status: accepted

## Context

[0196](0196-light-updates-relight-chunks.md) lit whole chunks again after a block change: up to nine chunks for one torch, lagging by ticks under many edits, and far from half of what one edit costs vanilla. Its upgrade path was vanilla's queues on the loaded light.

## Decision

- `Lighting::update` takes the chunks around the changes and the changed positions, and returns the light sections that differ. The kernel calls it once at the end of each tick with every change of the tick.
- `vanilla:lighting` takes away the light that may have come through a changed cell, then spreads the light around the hole and of the sources in it again. The result is the light of a new lighting, because every step loses at least one level.
- The sky sources of a column move as vanilla's `ChunkSkyLightSources` moves them. The lowest source is not stored: it is the lowest cell from which the stored sky light is 15 all the way up, since only a source has 15. So there is no new state to keep, save or rebuild.
- Two cases still light whole chunks, nine a tick: a change with a chunk among its 3 by 3 that is not loaded as `full`, and more than 512 changes of one chunk in one tick, where one pass over the chunk costs less and is spread over ticks.
- The light oracle makes 64 random changes in each scene with the vanilla engine, one at a time, and the test compares the light after them.

## Consequences

One edit costs as much as the light that it changes, and the light is up to date in the same tick. A provider now implements two ways to get light, which must agree; `tests/light/updates.rs` holds them to that without vanilla data. Like vanilla, an update does not forget a shape that closes a column above a chunk section of air, as a new lighting does ([0112](0112-the-vanilla-light-engine-and-its-oracle.md)).
