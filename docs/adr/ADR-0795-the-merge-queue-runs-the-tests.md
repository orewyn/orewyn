# ADR-0795. The tests of a change run in the merge queue only

## Context

Each pull request ran the lints and the tests of its change, and ran both again in the merge queue. The runners were full, and pull requests waited for checks that the queue repeats.

## Decision

`Tests of the change` runs for a group of the merge queue and not for a pull request. This changes [ADR-0775](ADR-0775-pull-requests-merge-through-a-merge-queue.md) and [ADR-0728](ADR-0728-a-merge-waits-for-the-result-check.md).

- `Result` of a pull request passes with the lints. It lets the pull request enter the queue.
- `Result` of a group passes with the lints and the tests, and decides the merge.

## Consequences

- A failing test shows in the queue, which takes the pull request out and builds the ones behind it again.
