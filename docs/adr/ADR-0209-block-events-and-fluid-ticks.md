# ADR-0209. Block events and fluid ticks

## Context

Fluids, falling blocks, fire, growth and buckets need more from the block behaviour interface, and plugins must be able to stop what a block does by itself.

## Decision

- `orewyn:block-behaviour/api` has, each with a default: the fluid of a state, the fluid tick that a state wants and what it does, `use_block` for a click on a block with any hand (asked after containers and before placing), and `use_item` for an item used on a block or in the air. `BlockView` also gives light, sky darkening and biome.
- A tick or a use returns a `Reaction`: states to set, `changes` that plugins decide on, block ticks, fluid ticks and blocks that fall. A change has a cause, a source and states that are set all or none.
- Fluid ticks run after block ticks, from the queue of [ADR-0188](ADR-0188-scheduled-and-random-ticks.md), by the fluid's name as vanilla saves it.
- Plugins cancel `orewyn:block/flow`, `orewyn:block/spread` and `orewyn:block/grow`. A change whose event no plugin watches applies at once. A watched one waits for the next tick, because plugins decide at the start of a tick, and applies only if the first block has not changed.
- `orewyn:player/use-item` can be cancelled, and the kernel acknowledges it after the change.

A second decide pass inside the tick is rejected, as the tick has one decide phase. Deferring every change by one tick is rejected, as fluids would be later than vanilla for everyone.

## Consequences

- With a plugin on a block event, that kind of change happens one tick later than in vanilla, and a later tick of the same pass does not see it.
- The held-back changes are at most what one tick's limit of scheduled and random ticks produces. A client causes a use only within reach and in a game mode that builds.
