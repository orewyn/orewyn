# ADR-0251. Linear is a region format of the Anvil world folder

## Context

Large worlds are stored in Linear region files: the chunk NBT of a region, compressed with zstd, in one file.

## Decision

- Linear is a second region format of the Anvil world folder, not a storage of its own. `orewyn::storage::anvil` has the trait `RegionContainer` with `RegionFile` and `LinearRegion`; `AnvilStorage::with_region_format` picks one, and `linear:storage` is that provider. `level.dat`, `session.lock`, entities, points of interest, players and the upgrade are the same code.
- orewyn writes the grid layout (version byte 3, grid 8: 64 buckets of 16 chunks) and reads versions 1, 2 and 3. A save compresses only the buckets that changed, because it blocks the tick.
- A dimension keeps at most 256 MiB for its open regions; the region used longest ago closes first.
- Every write rewrites the file through `write_atomic`. The kernel hands all changed chunks to one `save` (`WorldStorage::rewrites_regions`), so each region is written once. The converter saves a region at a time.
- The zstd level is 3.
- A dimension folder that holds region files of the other format stops the start: reading past them would generate the world again.
- A file and a version 1 stream are at most 512 MiB, and a chunk at most `MAX_DECOMPRESSED`, checked while reading. The default storage is `vanilla:anvil`.

## Consequences

- Tools that read only version 1 cannot read orewyn's files. `orewyn convert` goes back to Anvil.
- A save writes the whole region file, however little changed, inside the tick.
