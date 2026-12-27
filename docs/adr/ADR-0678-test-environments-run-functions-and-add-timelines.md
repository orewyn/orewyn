# ADR-0678. A test environment runs functions and adds timelines

## Context

[ADR-0449](ADR-0449-test-environments-hold-for-one-run.md) left the environment types `function` and `timelines` without effect. Data pack functions now run. Vanilla 26.4.1 names the second type `timeline_attributes`, and it adds the timelines that it lists on top of those of the dimension.

## Decision

- A `function` environment runs its `setup` function before the structure is placed, and its `teardown` function when the run ends in any way. They run as the functions of `minecraft:tick` do: at level 2, at the spawn of the test's world, and unheard. They run at once with a command budget of their own, also where a function started or stopped the test.
- `test` does nothing in a setup or teardown function, so that a run cannot be replaced while its environment is set or ended.
- `timelines` is not a type: the type is `timeline_attributes`, and it takes vanilla's four timelines. One of the data packs' own makes the environment one that is not understood.
- Only `day` changes something. In a dimension without it, the world gets its behaviour for the run. In one that has it, it is a second layer: the light of the sky is multiplied by it twice, over the weather, as in vanilla.

## Consequences

- `moon` adds no slime chance outside the overworld.
- An instance that stops during a run does not run the teardown function.
- A function that is missing, or a function that vanilla would not run, is logged and the test goes on.
