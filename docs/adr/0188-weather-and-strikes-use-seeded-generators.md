# 0188. Weather and strikes draw from seeded generators

Status: accepted

## Context

Vanilla seeds the level's random source and its block picker from the clock, so its weather cannot be reproduced. orewyn wants the same result from every run ([coding standards](../design/coding-standards.md)).

## Decision

The weather, lightning and snow functions take a `RandomSource` or a `BlockRandom` that the caller seeds. They use vanilla's ranges and draw in vanilla's order (thunder before rain).

## Consequences

Tests and replays repeat. Parity with vanilla is in the distributions and the rules, not in the sequence of one server's run.
