# 0175. The redstone engine is a crate on a host trait

Status: accepted

## Context

The redstone milestone needs a parity redstone engine. The block behaviour contract (breaking and placing milestone) and scheduled ticks
(fluids and portals milestone) that it runs on are not built yet, and the engine should be testable without them.

## Decision

`orewyn-redstone` depends on `orewyn-world` only. It declares a `Host` trait for the block store,
`setBlock`, neighbour and shape updates, scheduled ticks and a few facts about blocks and
entities, and one method on `Redstone` for each block hook of vanilla. The engine is immutable.
The host owns every queue, the neighbour update limit included. The future `vanilla:redstone`
plugin implements the trait by calling the kernel. It is not a second block behaviour system.

## Consequences

The engine can be built and verified before the kernel is ready, and a layering rule keeps it
that way. The trait must be fitted to the contract of the breaking and placing milestone when that exists; the parts that
differ are adapted in the plugin.
