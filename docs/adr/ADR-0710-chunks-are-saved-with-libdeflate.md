# ADR-0710. Chunks are saved with libdeflate

## Context

Saving compresses every chunk with zlib. In a pre-generation this was about 4% of the CPU time, in the streaming encoder of flate2. orewyn already builds libdeflate for packets ([ADR-0115](ADR-0115-libdeflate-and-batched-writes.md)).

## Decision

Region files compress zlib chunks with libdeflate at level 6, with one compressor for each thread. flate2 stays for gzip and for reading.

## Consequences

The format does not change, and a world takes about the same room. A build with the storage crate and without the Java protocol now has the C build step of libdeflate too.
