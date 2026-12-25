# i0727. The arena of the harness is a superflat world, built by the console

Status: accepted

## Context

A mob is tested by where it walks. A scenario needs a floor, walls, a way to make a native mob and a plugin mob, and an observation of where they are. A recording of a failed run must still replay.

## Decision

`Scenario::arena` configures every world as `vanilla:overworld` with the `flat` preset (stone up to `y = 63`, no structures) and `vanilla:physics`. A scenario builds on it and makes mobs with console commands (`fill`, `summon`, a plugin's command). There is no generator or block builder of the harness.

A player that `watch_entities` names records each entity that is no player when the mark of a step's last tick arrives, so what is recorded does not depend on the speed of the machine. It is opt-in, because positions would make every other scenario's log larger and more fragile.

## Consequences

The arena is what an admin can configure, so a replay needs nothing from the harness. A scenario has no call to place a single block without a command. A test asserts where a mob was at the ends of steps, three ticks apart, to a tenth of a block.
