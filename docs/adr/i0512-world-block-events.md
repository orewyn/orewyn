# i0512. Events for the blocks that the world changes

Status: accepted

## Context

Protection and minigame plugins could cancel flow, spread, growth and explosions, but not fire burning a build, melting, drying, leaf decay, lava setting or pistons. Fire was part of `orewyn:block/spread` ([ADR 0611](0611-fire-follows-vanilla-rules.md)).

## Decision

- Six events join the pipeline of [ADR 0510](0510-block-events-and-fluid-ticks.md): `orewyn:block/burn`, `ignite`, `fade`, `form`, `decay` and `piston`. Each has the fields `from`, `to`, `state` and `cancel`.
- Everything fire does to another block is `burn` (a block burns away or turns into fire) or `ignite` (a fire appears in air, from fire, lava or an explosion), and no longer `spread`.
- A block forms in a neighbour update and not in a tick, so the kernel asks the provider (`BlockBehaviour::forms`) and holds that one change back.
- Concrete powder also sets where a falling block lands and where a piston's moving block arrives. There the kernel places the powder and holds the concrete back.
- The ice and snow layers of the weather tick are `form` changes too.
- A piston event holds the whole move back. `to` is the farthest block along its facing that the move fills or takes a block from, so that a plugin sees a push or a pull across its border.

## Alternatives

- Bukkit's list of all blocks that a piston moves: rejected for now, the event body has one position.
- Fire that raises `spread` as well as `burn`: rejected. One change raises one event.

## Consequences

- A plugin that protects builds from fire must watch `burn` and `ignite`, not `spread`.
- With a plugin on one of these events, that kind of change happens one tick later than in vanilla.
- A cancel leaves powder where the falling block stopped, which is the first water source on its way. With nothing below, it falls on as powder and raises the event again where it next lands.
- Not covered: a slime or honey structure can move blocks beside the line that `to` lies on.
- The six questions of the [security standards](../design/security.md): no new packet, host import, file, listener or config key. The held-back changes are bounded by the blocks that tick and change in one tick, one for each position that forms.
