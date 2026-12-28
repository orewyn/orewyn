# ADR-0840: The integration tests run a faster clock

**Status:** Accepted
**Date:** 2026-12-28

## Context

Most integration tests spend their time waiting for game ticks, 20 a second. A campfire test waits 32 seconds for 600 ticks. Running more tests at once on a runner made them fail ([ADR-0799](ADR-0799-a-runner-runs-one-test-for-each-processor.md)).

## Decision

`Config` has `tick_length`, 50 ms. No key of the config file sets it. The integration tests divide it by 5, and their waits with it, so a wait lasts as many ticks as before. The ticks of a wait run back to back (`Pace::skip`), with no rate that the machine has to keep. A wait of a second or more whose ticks average over 50 ms fails the test, because an instance that slow cannot keep 20 ticks a second. `kernel::real_clock` checks that an instance with the default ticks 20 times a second.

## Consequences

A campfire test takes 10 seconds instead of 44, and a brewing test 13 instead of 35. Most of what is left is the start of the instance. A test that depends on wall time, not on ticks, says so and takes the default back. A new key for the tick rate needs its own decision.
