# ADR-0140. Weather and strikes draw from seeded generators

## Context

Vanilla seeds these random sources from the clock, so its weather cannot be reproduced. orewyn wants the same result from every run.

## Decision

The weather, lightning and snow functions take a random source that the caller seeds. They use vanilla's ranges and draw in vanilla's order (thunder before rain).

## Consequences

Tests and replays repeat. Parity with vanilla is in the distributions and the rules, not in the sequence of one server's run.
