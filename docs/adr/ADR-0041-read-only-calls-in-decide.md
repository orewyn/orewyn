# ADR-0041. Decide makes only read-only calls

## Context

Decide must have no side effects, but plugins may need to read through a contract.

## Decision

In a decide call, host imports that write state or raise events return an error. A call to a contract of another plugin is allowed only for a function that the sidecar of its package marks `read-only`. `test:greeter/api` is marked read-only, including `count`, which only the test counts.

## Consequences

Decide has no side effects, so it can run in parallel. A contract author must mark functions, and a wrong mark is a bug in the contract.
