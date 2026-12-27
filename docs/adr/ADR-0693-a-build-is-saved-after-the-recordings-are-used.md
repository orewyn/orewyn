# ADR-0693. A build of main is saved after the recordings were used

## Context

GitHub keeps 10 GB of caches and drops the least recently used. The two builds of main take 6 to 8 GB and are saved before the older ones are deleted, so the recordings were dropped and the tests that read them skipped themselves ([ADR-0603](ADR-0603-github-actions-check-pull-requests.md)).

## Decision

- Each job that saves a build of main downloads the recordings right before, so an older build is used longer ago than they are and goes first.
- A test reads `check.yml` and fails when a save of a build does not follow that step.

## Consequences

- Lint and Tests of the change on main take the time of one download of 0.6 GB more.
- The newest builds and the recordings must stay under 10 GB together. When they do not, something is dropped again.
- A job that restores an older build between that step and the next eviction uses it after the recordings.
