# ADR-0067. A reload is an input of the replay

## Context

A reload changes plugin code between ticks, so a replay needs it like any input ([ADR-0052](ADR-0052-the-replay-boundary-at-the-kernels-input.md)).

## Decision

- The tick record of an applied reload holds the bytes of each added or changed package, the name of each removed one and the config text when it changed. A refused or rolled-back set is not recorded.
- The replayer runs the same checks and plan from the record and never reads the plugin directory again. It applies no reload time budget, because a replay has no wall clock.

## Consequences

Replays are self-contained and grow by the size of reloaded packages.
