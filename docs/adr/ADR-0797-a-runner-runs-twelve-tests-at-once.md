# ADR-0797: A runner runs twelve tests at once

**Status:** Accepted
**Date:** 2026-12-28

## Context

The merge queue spends most of its time running tests: 27 of 33 minutes for 881 tests. Those tests took 6,080 seconds together, so four ran at once, one for each processor. Most of them start an instance and wait for its game ticks, 20 a second. A brewing test takes 35 seconds of which 10 use a processor.

## Decision

The check workflow sets `NEXTEST_TEST_THREADS` to 12. A local run keeps nextest's default of one test for each processor.

## Consequences

More tests wait at the same time, so a run is shorter on the same runner. A test that fails only when the runner is busy is a bug in the test or in a deadline, and gets fixed. The benchmark gate tests still run alone (`.config/nextest.toml`).
