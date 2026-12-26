# 0695. Linear region files

Status: accepted. [ADR i1418](i1418-bound-a-linear-region-as-a-whole.md) replaces its limit for each bucket and its memory of compressed buckets only.

## Context

The Linear milestone stores large worlds in [Linear](https://github.com/xymb-endcrystalme/LinearRegionFileFormatTools) region files: the chunk NBT of a region in one zstd-compressed file. The author's `linearv2` branch (checked on 2026-12-23) has two layouts. Version 1 (and 2, read the same way) is one stream for the whole region. The second layout, which its `LINEARv2.md` calls version 2 and its code numbers 3, splits the region into a grid of buckets, each compressed and hashed on its own.

## Decision

- Linear is a second region format of the Anvil world folder, not a storage of its own. `orewyn::storage::anvil` has the trait `RegionContainer` with `RegionFile` and `LinearRegion`; `AnvilStorage::with_region_format` picks one, and `linear:storage` is that provider. `level.dat`, `session.lock`, entities, points of interest, players and the upgrade stay the same code.
- orewyn writes the grid layout (version byte 3, grid 8: 64 buckets of 16 chunks) and reads 1, 2 and 3. A save then compresses only the buckets that changed. A kernel save blocks the tick, so compressing a whole region (35 MB of NBT for a full one) for each save is too slow.
- An open region keeps its compressed buckets in memory. A dimension keeps at most 256 MiB of them; the region used longest ago closes first.
- Every write rewrites the file through `write_atomic`. The kernel hands all changed chunks to one `save` (`WorldStorage::rewrites_regions`), so that each region is written once. The converter saves a region at a time.
- zstd level 3, as the other formats of orewyn.
- A dimension folder that holds region files of the other format stops the start: reading past them would generate the world again.

The reader's answers for [security.md](../design/security.md#before-you-merge-a-change): a file, a version 1 stream and each bucket are at most 512 MiB, and a chunk at most `MAX_DECOMPRESSED`, checked while reading; no peer or wait is involved; property tests and the fuzz target `linear_region` cover panics; the default storage stays `vanilla:anvil`; no player data is logged.

## Consequences

- The tools of the `master` branch, which read only version 1, cannot read orewyn's files. Those of `linearv2` can. `orewyn convert` goes back to Anvil.
- A save writes the whole region file, a few megabytes for a full region, however little changed. It happens inside the tick. The upgrade path is saving beside the tick.
- Numbers, from a world of 50020 chunks that the vanilla server generated (release build, shared virtual machine): region files 215 MB as Anvil, 24 MB as Linear; save of all chunks 9.7 s and 6.1 s; load of all chunks 6.0 s and 7.4 s; resident memory 457 and 469 MiB. A full region (992 chunks) is 2.5 MB on disk and in memory, and saving one changed chunk of it takes 4 ms and writes those 2.5 MB.
