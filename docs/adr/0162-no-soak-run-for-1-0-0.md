# 0162. No timed soak run for 1.0.0

Status: accepted

## Context

The 1.0.0 prompt required 30 days on the author's instance with no crash. The owner decided on 2026-12-22 that a long timed test is not needed, and that testing stays required in the build.

## Decision

1.0.0 has no soak run. It is released when the automated test suites pass on the release build and no Tier 1 issue is open. The other acceptance criteria are unchanged.

## Consequences

The release no longer waits for a calendar period. Faults that only show after long uptime, such as slow memory growth, can reach users: the growth-curve gate and the failure reports are the only checks against them.
