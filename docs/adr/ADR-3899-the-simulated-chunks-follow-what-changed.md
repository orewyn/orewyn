# ADR-3899. The set of simulated chunks follows what changed in the footprints

## Context

[ADR-1641](ADR-1641-simulated-chunks-are-marked-once.md) makes the set of simulated chunks again whenever the footprints are made again, with a look at every chunk in memory. One player who reaches or leaves a section then costs the tick in proportion to all that is loaded.

## Decision

The first set of a world, and the one after a reset, are made from every chunk in memory. After that, new footprints change the set by their difference to the old ones: the chunks of the sections that left are taken out, and each chunk of the sections that came is looked up and taken in if it is `full`. Each world works out its own difference.

The rest of ADR-1641 holds.

## Consequences

The cost follows the sections that changed, not the loaded chunks. A change that replaces most of a large footprint looks up 64 chunks for each new section, which can be more than a look at every loaded chunk. The set is no longer made again from nothing while a world runs, so a chunk that changes without `WorldChunks` booking it stays wrong in the set until its section leaves the footprint.
