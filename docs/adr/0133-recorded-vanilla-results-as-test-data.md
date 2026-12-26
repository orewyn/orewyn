# 0133. Commit recorded vanilla results as test data

Status: accepted (narrows the reach of 0012)

## Context

[ADR 0012](0012-vanilla-data-not-committed.md) keeps Mojang's data out of the repository. Behaviour tests (from the redstone milestone) and movement traces (movement milestone) need expected values that come from vanilla. If those values are not committed, each machine must run the vanilla server before the tests. The owner decided on 2026-12-21 that recorded vanilla results can be committed as test data.

## Decision

- Commit what a recorder observed for a test case that orewyn built: block states by tick, positions of a movement trace, and similar results.
- Do not commit Mojang's files or what is close to a copy of them: the jar, the data generator's output, reference chunks, captured packets. ADR 0012 still covers these.
- Each committed result names the Java version and the command that recorded it.

## Consequences

The behaviour tests run without the vanilla server. A new Java version needs the results recorded again.
