# 0044. Typestate events

Status: accepted

## Context

An event moves through Raised, Deciding, Resolved, Applying, Reacting and Done. A handler may do different things in each state, and an illegal step (for example a change of the result in Reacting) must not compile, as for connections in [ADR 0007](0007-typestate-connection.md).

## Decision

`Event<S>` in `orewyn-kernel` carries its data and a zero-size state marker. Each transition takes `self` and returns the next state; there is no way to go back. A cancelled event goes from Resolved to Done. Decide gets read-only inputs and returns decisions; React returns a command buffer, which has no decision type. The kernel records each transition for the inspector.

## Consequences

The state graph is checked by the compiler. A property test checks that the recorded states of random event chains form a path in the graph.
