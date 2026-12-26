# ADR-0445. The /test command runs one test at a time

## Context

Vanilla's `/test` takes a selector, lays tests out in a grid and runs them side by side. The kernel runs one test for each world, as a test instance block's button needs.

## Decision

- `/test run` takes one test by its full ID. It sets a test instance block where vanilla sets the first of its grid and starts the same run as the block's button.
- `run`, `runclosest`, `resetclosest`, `stop` and `clearall` exist. They find test instance blocks by looking through the block entities of the loaded chunks, so no index of placed tests is kept.

## Consequences

- Blocks placed by hand and by `/test run` are treated alike.
- There are no batches of tests.
