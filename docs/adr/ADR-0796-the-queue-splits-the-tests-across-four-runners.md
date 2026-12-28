# ADR-0796. The merge queue splits the tests across four runners

## Context

A change to much-used code selects most of the test suite, which holds up the merge queue for over an hour on one runner.

## Decision

`Tests of the change` runs in four shards for a group of the merge queue. Each builds the tests and runs one slice of them. The first also runs doc tests, templates and skill examples.

## Consequences

- A group takes four runners, and the build runs four times. [ADR-0795](ADR-0795-the-merge-queue-runs-the-tests.md) freed the runners that pull requests took.
- A change with few tests merges no sooner.
