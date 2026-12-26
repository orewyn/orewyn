# ADR-0359. Events for the blocks that the world changes

## Context

Protection and minigame plugins need to stop fire, melting, drying, leaf decay, lava setting and pistons, not only flow, spread, growth and explosions.

## Decision

- The events `orewyn:block/burn`, `ignite`, `fade`, `form`, `decay` and `piston` belong to the pipeline of [ADR-0209](ADR-0209-block-events-and-fluid-ticks.md). Each has the fields `from`, `to`, `state` and `cancel`.
- Everything fire does to another block is `burn` (a block burns away or turns into fire) or `ignite` (a fire appears in air, from fire, lava or an explosion), not `spread`. One change raises one event.
- A block forms in a neighbour update and not in a tick, so the kernel asks the provider (`BlockBehaviour::forms`) and holds that one change back.
- Where a falling concrete powder block lands, or a piston's moving one arrives, the kernel places the powder and holds the concrete back.
- The ice and snow layers of the weather tick are `form` changes too.
- A piston event holds the whole move back. `to` is the farthest block along its facing that the move fills or takes a block from, so that a plugin sees a push or a pull across its border. The event has one position, not a list of all blocks that the piston moves.

## Consequences

- A plugin that protects builds from fire must watch `burn` and `ignite`.
- With a plugin on one of these events, that kind of change happens one tick later than in vanilla.
- A cancel leaves powder where the falling block stopped. With nothing below, it falls on and raises the event again where it next lands.
- A slime or honey structure can move blocks beside the line that `to` lies on.
