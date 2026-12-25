# i1023. The /test command runs one test at a time

Status: accepted

## Context

Vanilla's `/test` takes a selector such as `acme:*`, lays the tests out in a grid, runs them side by side by environment and sums them up. The kernel runs one test for each world, as a test instance block's button needs, and environments change nothing yet.

## Decision

- `/test run` takes one test by its full ID. It sets a test instance block where vanilla sets the first of its grid and starts the same run as the block's button.
- `run`, `runclosest`, `resetclosest`, `stop` and `clearall` exist. They find test instance blocks by looking through the block entities of the loaded chunks, so no index of placed tests is kept.

## Consequences

- Blocks that an operator placed by hand and blocks of `/test run` are treated alike.
- A batch of tests needs runs side by side, a selector over the packs and vanilla's summary. That replaces this decision.
