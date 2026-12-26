# ADR-0629. The templates only inform, and each job on main waits alone

## Context

A pull request needs its answer within five minutes. Building and testing every template takes longer than that by itself. And while the runs on main wait for each other as a whole, the build that pull requests start from is as old as the last full suite. This adds to [ADR-0611](ADR-0611-only-the-tests-of-the-change-block-a-merge.md).

## Decision

- `cargo xtask check --tests` leaves out the templates and the skill examples. `Templates` and `Skill examples` of the full suite run them in every pull request, and inform.
- Each job on main has a concurrency group of its own, instead of one group for the run. `Result` does not run on main.

## Consequences

- A pull request that breaks a template can merge. Its own `Templates` job and the one on main show it.
- The build that main keeps is at most a few commits old while a full suite runs.
- A run on main can end as cancelled, because a later commit took the place of a job that waited.
