# ADR-0105. The test harness files observations by server tick

## Context

Steps derived from the wall clock make the same test give different results on a loaded machine.

## Decision

- A scenario step is three server ticks, and the harness derives steps from ticks only.
- The kernel has controls that only a harness uses:
  - A mark at the end of every tick: each player in play gets a ping, so what a client reads after mark N belongs to a later tick.
  - A hold between two ticks, so that all players of a run join in one tick.
  - A gate: the first tick of a reload step does not run before the reload is applied and its outcome reported.
- A block observation is filed under the step that the scenario scripts it at.
- A tick mark is a ping with an ID below `i32::MIN / 2`. The harness records other pings as observations.

## Consequences

An action sent at a step still travels over the socket, so on a loaded machine it can take effect one or two ticks late. A plugin that acts every N ticks has the same phase in every run only if N divides 20.
