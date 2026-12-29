# ADR-2670. A pull request gets at most four shards

## Context

[ADR-2654](ADR-2654-a-pull-request-runs-what-it-can-break-and-the-queue-every-test.md) gives a pull request at most eight shards and the merge queue at most 20. Many pull requests run at once, and the account has 60 runners.

## Decision

The tests of a pull request are split over at most four shards. The merge queue and the nightly run keep up to 20, and the queue builds two groups at once instead of five.

## Consequences

- A pull request that can break every test waits longer for its result.
- The queue finds free runners more often.
