# 0510. Block events and fluid ticks

Status: accepted

## Context

Water, lava, falling blocks, fire, growth and buckets are built in separate pieces of work on one block behaviour interface. It could not run a fluid tick, say that a block falls or handle an item that does something other than place a block, and plugins could not stop what a block does by itself.

## Decision

- `orewyn:block-behaviour/api` gains, each with a default: the fluid of a state, the fluid tick that a state wants and what it does, `use_block` for a click on a block with any hand (doors, cauldrons), asked after containers and before placing, and `use_item` for an item used on a block or in the air. `BlockView` also gives light, sky darkening and biome.
- A tick or a use returns a `Reaction`: states to set, `changes` that plugins decide on, block ticks, fluid ticks and blocks that fall. A change has a cause (flow, spread, grow), a source and states that are set all or none.
- Fluid ticks run after block ticks, from the queue of [ADR 0281](0281-scheduled-and-random-ticks.md), by the fluid's name as vanilla saves it.
- Plugins cancel `orewyn:block/flow`, `orewyn:block/spread` and `orewyn:block/grow`. A change whose event no plugin watches applies at once. One that is watched waits for the next tick, because plugins decide at the start of a tick, and applies only if the first block has not changed.
- Item use has its events already. `orewyn:player/use-item` gains a cancel, and the kernel now acknowledges it after the change.

## Alternatives

- A second decide pass inside the tick step: rejected. It would call plugins once for each batch of ticks, and the tick has one decide phase.
- Always defer by one tick: rejected. It would make fluids later than vanilla for everyone, for a feature that most instances do not use.

## Consequences

- With a plugin on a block event, that kind of change happens one tick later than in vanilla, and a later tick of the same pass does not see it.
- The six questions of the [security standards](../design/security.md): no new packet, host import, file, listener or config key. The held-back changes are at most what one tick's limit of scheduled and random ticks produces, and are taken in the next tick. A client causes a use only within reach and in a game mode that builds. A change that plugins cancel changes nothing.
