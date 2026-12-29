# ADR-2844. A config key picks the compression of the chunks that are written

## Context

Vanilla's `region-file-compression` chooses how chunks are stored in region files. The Anvil storage always wrote zlib, though it reads every compression of vanilla.

## Decision

`worlds.region-file-compression` takes vanilla's values, `deflate` (the default), `lz4` and `none`, for the whole instance. It applies to every region file that an Anvil folder writes: terrain, entities and points of interest, in saves, upgrades, conversions and exports. Stored chunks are not rewritten for it.

## Consequences

A world can hold chunks of different compressions, which each chunk header names. The terrain of `linear:storage` stays zstd. There is no key for each world.
