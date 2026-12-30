# ADR-3262. Tests run on a fixed seed and print how to run again

## Context

proptest took a new random seed in each run and did not print it, so a failure on GitHub could not be run again with confidence. Testing asks for a fixed seed, but one seed alone never finds what needs another.

## Decision

`.cargo/config.toml` sets `PROPTEST_RNG_SEED = "0"`; a value of the environment wins. The swarm tests read the same variable. The full sweep also runs the tests of the nextest profile `seeds` on seeds 1, 2 and 3, and `cargo xtask check` fails when a module of `tests/it` with property tests is not in that profile. nextest runs every test through the wrapper script `.config/replay-command.sh`, which prints the command of a failed test, with its seed.

## Consequences

A pull request tries the same cases in every run, so new cases come from the three other seeds, after the merge. Wrapper scripts are experimental in nextest: a new version may change their form. `cargo test` and Windows print no command.
