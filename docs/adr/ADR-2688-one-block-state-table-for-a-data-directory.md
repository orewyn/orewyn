# ADR-2688. One block state table for each data directory

## Context

The block states of features come from the reports alone, but the only cache of them was the feature library, which is keyed by the data directory and the tags of the data packs. A holder of the states alone did not keep the library, so a later reader, or a reload that changed the tags, parsed the reports again and kept a second copy of 3.3 MB.

## Decision

`StateRegistry` has its own entry for each data directory, held weakly, as [ADR-0186](ADR-0186-tables-are-shared-and-chunks-are-packed.md) asks of data that depends only on the vanilla files. Every library of that directory takes the states from there.

## Consequences

While somebody holds the states, a change to the extracted files is not read. The instance already needs a restart after `cargo xtask extract-data`.
