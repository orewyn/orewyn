# i1418. Bound a Linear region as a whole

Status: accepted

## Context

[ADR 0695](0695-linear-region-files.md) limited each bucket to 512 MiB. A grid file has up to 1,024 buckets, zstd shrinks zeros thousands of times, bytes after the last chunk were accepted, and only one unpacked bucket was kept. A file of some tens of megabytes could make the storage path decompress hundreds of GiB ([#1418](https://github.com/orewyn/orewyn/issues/1418)).

## Decision

- A bucket is decompressed as it is read: the header of each slot, then as many bytes as the header says. A bucket with anything after its last slot is refused.
- The chunks of all buckets of a region together are at most 512 MiB, the limit that a version 1 file already had. The bytes a bad bucket used count too.
- An open region keeps each bucket that it unpacked, and why a bad one failed, until it closes. They count towards the 256 MiB that a dimension keeps.
- A write that would take a region over the limit fails and changes nothing, so orewyn writes no file that it refuses.

## Consequences

- One open region decompresses at most 512 MiB of chunk data, whatever its file claims.
- A region whose chunk NBT is over 512 MiB, about 512 KiB for each chunk, cannot be read or written as Linear. `vanilla:anvil` has no such limit.
- A dimension keeps fewer regions open, because unpacked chunks take more memory than compressed buckets. A closed region unpacks again only the buckets that are asked for.
