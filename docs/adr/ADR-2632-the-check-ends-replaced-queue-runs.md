# ADR-2632. The check ends the runs of replaced merge queue groups

## Context

When the merge queue builds its groups again, GitHub leaves the runs of the replaced groups going. Their concurrency group is the run id, so nothing ends them. On 2026-12-28, 25 such runs held the runners, and ready pull requests never got a `Result`.

## Decision

A job of `check.yml`, in the merge queue and on main, force-cancels each `merge_group` run whose `gh-readonly-queue` branch is gone. It may write to Actions and runs no code of the repository.

A concurrency group for each pull request is not used: the order in which jobs enter a group is not the order of the queue's groups, so an old run could cancel the live one.

## Consequences

- The job waits for a runner like any other, so a replaced run can go on for a while.
- A replaced run that no later run or merge follows ends by itself.
