# ADR-2652: A test asks for the fast clock

**Status:** Accepted
**Date:** 2026-12-28

## Context

[ADR-0840](ADR-0840-the-integration-tests-run-a-faster-clock.md) ran every integration test of `orewyn` on a clock five times as fast, with the ticks of each wait back to back. A full run then failed 38 tests. Each of the two changes broke tests on its own: many tests depend on how long something takes, or send and receive while they wait. The full run was also no faster: its shards took as long as before.

## Decision

A test runs on the real clock. A test that only waits for timers of the game, such as brewing and cooking, calls `common::clock::hurry` to get the fast clock of ADR-0840. This supersedes the part of ADR-0840 that gives it to every test.

## Consequences

A new test is correct without thinking about the clock. A slow test that waits for a game timer can ask for the fast clock, after it passes with it.
