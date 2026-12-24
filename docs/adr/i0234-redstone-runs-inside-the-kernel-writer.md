# i0234. Redstone runs inside the kernel's block writer

Status: accepted

## Context

The redstone engine ([ADR 0175](0175-the-redstone-engine-is-a-crate-on-a-host-trait.md)) needs a
world it can change from inside a hook: one change runs the hooks and updates of others before
it returns, it schedules ticks, and it tells blocks that did not change. The block behaviour
contract ([ADR 0208](0208-the-block-behaviour-contract.md)) only reads the world and returns
states.

## Decision

`orewyn-shared` has two traits beside the contract. A `BlockLevel` is the world as such a block
sees it, and the kernel's block writer implements it. A provider returns its `LiveBlocks` hooks
from `BlockBehaviour::live`. `vanilla:blocks` carries the hooks of `vanilla:redstone`, which the
instance gives it unless `[plugins]` turns redstone off; it keeps placing and supporting the
redstone blocks.

The writer follows vanilla's `setBlock` and `CollectingNeighborUpdater`: an update that is queued
while no chain runs starts one at once. Torch burnout is kept for each world, as vanilla does
([ADR 0178](0178-redstone-state-belongs-to-the-region.md) allows a world's one region). A
comparator's output is in its block entity.

## Consequences

Redstone needs no second world or queue, and the recorded circuits run on the same code as a
running world. The hooks are only for native first-party providers: a WebAssembly provider of
live blocks needs them in the WIT contract.
