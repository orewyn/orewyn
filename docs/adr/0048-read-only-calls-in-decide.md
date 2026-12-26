# 0048. Read-only calls in Decide

Status: accepted

## Context

Decide must have no side effects, but plugins may need to read through a contract, and the test plugin of the instance plugins milestone calls `test:greeter/api` from its status handler.

## Decision

In a decide call, host imports that write state or raise events return an error. A call to a contract of another plugin is allowed only for a function that the sidecar of its package marks `read-only`. Rejected: no contract calls in Decide; all calls with no guarantee. `test:greeter/api` is marked read-only, including `count`, which only the test counts.

## Consequences

Side effects in Decide are not possible, so Decide can run in parallel in the parallel regions milestone. A contract author must mark functions, and a wrong mark is a bug in the contract.
