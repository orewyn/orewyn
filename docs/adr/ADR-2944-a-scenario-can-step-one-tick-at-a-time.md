# ADR-2944. A scenario can step one tick at a time

## Context

A step of a scenario is three server ticks ([ADR-0105](ADR-0105-the-harness-files-observations-by-tick.md)). A recording of a circuit states what each position holds on every tick, and a plugin's test must be able to hold the plugin to it.

## Decision

- A step stays three ticks. `Scenario::every_tick` makes it one tick for that scenario.
- The lockstep of [ADR-0723](ADR-0723-the-harness-runs-in-lockstep.md) is unchanged: the loop holds before each step that has a command, an action or a look.
- A join takes two ticks, so with steps of one tick the player acts from the second step after it, and the run fails when it acts sooner.
- `observe_block_entity` records the block entity that the client was told of. The harness reads nothing from the instance that a client does not get.

Rejected: steps of one tick for every scenario, which changes the step of every observation in tests that exist. A look at several ticks inside one step, which needs a second unit of time in every call.

## Consequences

The core sends no block entity while it moves a block, as vanilla does not, so a look during a move sees one only when a chunk or a plugin's write told the client.
