# ADR-0799: A runner runs one test for each processor

**Status:** Accepted
**Date:** 2026-12-28
**Supersedes:** [ADR-0797](ADR-0797-a-runner-runs-twelve-tests-at-once.md)

## Context

With 12 tests at once, a full run had 12 failures where the nightly run of the same suite had one. They were timeouts and answers that came too late. A queue run failed the same way. The shards took 960 to 1,626 seconds, against 1,280 to 1,562 before.

The measurement behind ADR-0797 was of one test alone. A test uses a processor most at its start, when it compiles plugins and reads data, so tests that start together wait for processors.

## Decision

The check workflow leaves nextest's default of one test for each processor.

## Consequences

A test run is as long as before. To run more at once, a test must first use less processor time.
