# ADR-0142. One storage module and one converter for the world formats

## Context

The Polar, Slime and Linear formats share a converter, a bounded zstd reader and writer, an atomic file write and, for the compact formats, a store that holds a whole world in memory.

## Decision

- `orewyn::storage` holds the shared parts and the whole-world formats. Linear stays in `storage::anvil`, because it replaces only the region file.
- zstd is the `zstd` crate (libzstd). The pure Rust alternative has no encoder that compresses as well.
- The trait `WorldStorage` has `chunks`, `losses` and `saves_whole`, each with a default.
- `orewyn convert` copies chunks through the chunk model. One thread reads while another writes, a region at a time. Chunks that the target has are skipped, which is how a stopped run resumes.

## Consequences

A new format adds a storage and no converter code. A conversion into a whole-world format that stops starts again from the first chunk, because nothing is written until the end.
