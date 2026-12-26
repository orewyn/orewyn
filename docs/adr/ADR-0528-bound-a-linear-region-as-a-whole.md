# ADR-0528. Bound a Linear region as a whole

## Context

A Linear grid file has up to 1,024 buckets and zstd shrinks zeros thousands of times, so a limit for each bucket lets a small file cost hundreds of GiB.

## Decision

- A bucket is decompressed as it is read: the header of each slot, then as many bytes as the header says. A bucket with anything after its last slot is refused.
- The chunks of all buckets of a region together are at most 512 MiB. The bytes that a bad bucket used count too.
- An open region keeps each bucket that it unpacked, and why a bad one failed, until it closes. They count towards the 256 MiB that a dimension keeps.
- A write that would take a region over the limit fails and changes nothing.

## Consequences

A region whose chunk NBT is over 512 MiB cannot be read or written as Linear. `vanilla:anvil` has no such limit.
