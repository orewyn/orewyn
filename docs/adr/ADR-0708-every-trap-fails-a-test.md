# ADR-0708. Every trap fails a test, also one in a job

## Context

A job runs in a copy that the plugin's trap count did not see ([ADR-0355](ADR-0355-jobs-run-plugin-code-beside-the-tick.md)), so a test passed when a job trapped and the plugin ignored the error. A test fails on a single trap, and under a heavy load a call that does nothing wrong passed the 250 ms that a test gave it.

## Decision

- A trap in a job counts as a trap of its plugin, the same as a trap in any other copy. It goes into the status and the profiler, and it counts towards the pause of [ADR-0663](ADR-0663-a-plugin-that-keeps-trapping-is-paused.md).
- A call in a plugin test has a hard deadline of 1 second.

Rejected: telling only the test harness, which leaves an instance that says nothing of a plugin that keeps trapping beyond the warning of each job.

## Consequences

A plugin whose jobs trap or run too long three times within a minute is paused. A replay runs no job, so it does not count these traps and does not repeat such a pause. A test reports no job that still runs when it ends. A call that never returns takes 1 second to trap in a test.
