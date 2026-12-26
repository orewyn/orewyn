# ADR-0604. No timed soak run for the stable release

## Context

The owner decided that a long timed test is not needed for the stable release, and that testing stays required in the build.

## Decision

The stable release has no soak run. It is released when the automated test suites pass on the release build, no Tier 1 issue is open and its other acceptance criteria are met.

## Consequences

Faults that only show after long uptime, such as slow memory growth, can reach users: the growth-curve gate and the failure reports are the only checks against them.
