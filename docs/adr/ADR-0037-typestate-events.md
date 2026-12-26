# ADR-0037. Events are typestates

## Context

A handler may do different things in each state of an event, and an illegal step must not compile, as for connections ([ADR-0006](ADR-0006-typestate-connection.md)).

## Decision

`Event<S>` in the kernel carries its data and a zero-size state marker for Raised, Deciding, Resolved, Applying, Reacting and Done. Each transition takes `self` and returns the next state, with no way back. A cancelled event goes from Resolved to Done. Decide gets read-only inputs and returns decisions; React returns a command buffer, which has no decision type. The kernel records each transition for the inspector.

## Consequences

The compiler checks the state graph.
