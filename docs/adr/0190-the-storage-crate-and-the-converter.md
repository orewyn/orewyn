# 0190. The storage crate and the converter

Status: accepted

## Context

The world formats milestones add the Polar, Slime and Linear formats. They share a converter, a bounded zstd reader and writer, an atomic file write and, for the two compact formats, a store that holds a whole world in memory. The storage contract has no call that lists the chunks of a world, and they make no contract changes. The Polar milestone is planned on top of the API freeze milestone, whose contract freeze and conformance suite do not exist yet.

## Decision

- The crate `orewyn-storage` holds the shared parts and the whole-world formats. Linear stays in `orewyn-anvil`, because it replaces only the region file.
- zstd is the `zstd` crate (libzstd). The pure Rust alternative has no encoder that compresses as well.
- The native trait `WorldStorage` gains `chunks`, `losses` and `saves_whole`, each with a default. The WIT contract does not change, so a storage that is a plugin cannot be converted from.
- `orewyn convert` copies chunks through the chunk model. One thread reads while another writes, a region at a time. Chunks that the target has are skipped, which is how a stopped run resumes.
- The world formats milestones are built before the API freeze milestone. It implements the current `orewyn:world-storage/api`; the conformance suite of the API freeze milestone covers these providers when it arrives.

## Consequences

A new format adds a provider and no converter code. A change to the storage contract at the API freeze also changes these providers. A conversion into a whole-world format that stops starts again from the first chunk, because nothing is written until the end.
