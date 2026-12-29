# ADR-0320. Anvil locks each region file, not the world

## Context

`vanilla:anvil` held one lock for a world while it read, inflated, parsed, encoded and compressed its chunks, so the workers that the kernel hands batches to ran one after the other. 4 threads took as long as 1.

## Decision

Each open region file has a lock of its own, held for its sector allocation, reads, writes, header swap and syncs. Chunks are decompressed, parsed, encoded and compressed with no lock. A region format says whether the caller compresses a chunk for it (`takes_packed`): Anvil does, Linear compresses its buckets for itself. A region file that a thread uses is never closed, so one file never has two handles with two maps of free sectors.

This replaces the world lock that [ADR-0703](ADR-0703-old-chunk-reads-skip-new-regions.md) works around. Its set of regions that can hold old chunks stays, so that a generator does not read stored chunks that cannot be old.

## Consequences

The write order of [ADR-0081](ADR-0081-the-anvil-crate-and-the-region-write-order.md) and the shared syncs of [ADR-0184](ADR-0184-region-saves-share-syncs-and-loads-keep-palettes.md) hold for each file. Saves of one region file still take turns for the write and the syncs. A save reads an entity or point of interest entry, then writes it, with the file free in between, so two threads must not save the same chunk at once; the kernel does not.

With `cargo bench -p orewyn-anvil --bench threads` (1,024 chunks, 4 cores), 4 threads take 0.27 of the time of 1 thread to load and 0.29 to save.
