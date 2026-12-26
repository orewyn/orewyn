# ADR-0279. Redstone runs inside the kernel's block writer

## Context

The redstone engine needs a world that it can change from inside a hook: one change runs the hooks and updates of others before it returns, schedules ticks, and tells blocks that did not change. The block behaviour contract only reads the world and returns states.

## Decision

- `orewyn-shared` has two traits beside that contract. A `BlockLevel` is the world as such a block sees it, and the kernel's block writer implements it. A provider returns its `LiveBlocks` hooks from `BlockBehaviour::live`.
- `vanilla:blocks` carries the hooks of `vanilla:redstone`, which the instance gives it unless `[plugins]` turns redstone off; it keeps placing and supporting the redstone blocks.
- The writer follows vanilla's `setBlock` and `CollectingNeighborUpdater`: an update that is queued while no chain runs starts one at once.
- Torch burnout is kept for each world, as vanilla does. A comparator's output is in its block entity.

## Consequences

Redstone needs no second world or queue. The hooks are only for native first-party providers: a WebAssembly provider of live blocks needs them in the WIT contract.
