# ADR-3933. A save syncs each region file once

## Context

[ADR-0184](ADR-0184-region-saves-share-syncs-and-loads-keep-palettes.md) shares two syncs between the terrain chunks of a batch. Each entity and point of interest entry still synced twice on its own, and a region file was synced again for each batch of its chunks.

## Decision

- A region file takes a change in two parts. Staging writes the data to free sectors. Committing syncs, points the header at everything that was staged, and syncs again.
- `AnvilStorage` stages the terrain, entity and point of interest entries of all the chunks of one region before it commits any of them, and commits the entities and points of interest first. It still encodes 64 chunks at a time.
- A removed entry is staged like a written one. An entry that is not stored costs nothing.
- The kernel hands storage the chunks of one region in a batch, at most 512 of them, so a full region takes two calls and two threads can encode it.

## Consequences

- A save of one region syncs each of its files at most four times, and twice when its storage call is one.
- A crash leaves every chunk old or new, but can leave a whole batch old.
- A chunk that cannot be written keeps every chunk of its region in that call unsaved. The sectors that were staged are given back.
