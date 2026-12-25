# i1040. A test environment holds for one run

Status: accepted

## Context

A data pack test names an environment: game rules, a time of day, weather and a difficulty that it needs. Vanilla sets an environment for a batch of tests and puts it back after the batch. orewyn runs one test at a time ([ADR i1023](i1023-the-test-command-runs-one-test-at-a-time.md)) and loads no data packs as a whole ([ADR i0895](i0895-block-based-tests-are-read-from-the-world-folder.md)).

## Decision

- The instance reads `data/<namespace>/test_environment/` of the same packs as the tests, and environments written out in a test, into neutral conditions on the test definition.
- A run sets them before the structure is placed. When it passes, fails, is stopped, is reset or gives way to another run, the values from before are set again.
- `all_of`, `game_rules`, `clock_time` of the overworld, `weather` and `difficulty` work. `function` and `timelines` set nothing and are logged, until data pack functions and timelines run.
- A test whose environment is missing or not understood does not load, as vanilla refuses its pack.

## Consequences

- The conditions are set through the kernel's settings of a world, so plugins hear `settings-changed` and rules are saved as after a command. An instance that stops during a run keeps them.
- A batch of tests will set an environment once for its tests.
