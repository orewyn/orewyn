# 0091. How the harness forces regions, merges and splits

Status: accepted

## Context

A region-safe declaration is true only if a plugin survives regions that merge and split. A test that depends on a host hook that only tests have would test something that does not run in production.

## Decision

- At region scope the harness places the scenario's players in sections far enough apart that the world has at least two regions, then moves them (with the neutral teleport of `orewyn-testclient`'s scripted behaviours) so that one merge and one split happen during the run.
- It sets the parallel regions keys `regions.merge-buffer-sections` and a short `regions.split-delay-ticks` in the instance config, and nothing else.
- The comparison runs on the observations of the scenario's own players, so the placement is the same at every scope.

## Consequences

The harness takes the same road as an admin, through config and players. A merge or split that the run did not produce is reported as a harness failure, not hidden.
