# ADR-0128. The redstone engine works through a host trait

## Context

The redstone engine must match vanilla and be testable without the kernel.

## Decision

The engine is the module `orewyn::vanilla::redstone`. It declares a `Host` trait for the block store, `setBlock`, neighbour and shape updates, scheduled ticks and a few facts about blocks and entities, and has one method on `Redstone` for each block hook of vanilla. The engine is immutable and stores nothing. The host owns every queue, the neighbour update limit included.

## Consequences

The engine can be verified on a small test world. It is not a second block behaviour system.
