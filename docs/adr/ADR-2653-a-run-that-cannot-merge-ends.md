# ADR-2653. A check run that cannot merge ends

## Context

`Result` waits for the lints and the tests. After `Lint` failed in a group of the merge queue, the tests went on and held a runner, and the queue learned only at their end that it had to build the groups behind again.

## Decision

- When `Lint` fails in a run of the merge queue, a job of its own cancels the run. `Result` runs in a cancelled run too, and fails.
- `Gate` refuses a pull request that conflicts with main, so no other job starts.
- The job that cancels may write to Actions, and so runs no code of the repository.
- The nightly run and a run started by hand are not cancelled. They show everything that is broken.

## Consequences

A group that fails the lints does not show whether its tests pass.
