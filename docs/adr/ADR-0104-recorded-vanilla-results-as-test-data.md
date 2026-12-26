# ADR-0104. Recorded vanilla results are committed as test data

## Context

Behaviour and movement tests need values from vanilla, and otherwise each machine must run the vanilla server first.

## Decision

- Commit what a recorder observed for a test case that orewyn built, such as block states by tick or positions of a movement trace.
- Do not commit Mojang's files or what is close to a copy of them: the jar, the data generator's output, reference chunks, captured packets ([ADR-0011](ADR-0011-vanilla-data-not-committed.md)).
- Each committed result names the Java version and the command that recorded it.

## Consequences

A new Java version needs the results recorded again.
