# ADR-0449. A test environment holds for one run

## Context

A data pack test names an environment of game rules, time, weather and difficulty. Vanilla sets it for a batch, but orewyn runs one test at a time ([ADR-0445](ADR-0445-the-test-command-runs-one-test-at-a-time.md)).

## Decision

- The instance reads `data/<namespace>/test_environment/` of the same packs as the tests, and environments written out in a test, into neutral conditions on the test definition.
- A run sets them before the structure is placed. When it passes, fails, is stopped, is reset or gives way to another run, the values from before are set again.
- `all_of`, `game_rules`, `clock_time` of the overworld, `weather` and `difficulty` work. `function` and `timelines` set nothing and are logged.
- A test whose environment is missing or not understood does not load.

## Consequences

- The conditions are set through the kernel's settings of a world, so plugins hear `settings-changed` and rules are saved as after a command. An instance that stops during a run keeps them.
