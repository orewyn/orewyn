# ADR-0110. 1.18 is the oldest version that is upgraded

## Context

Older chunks need a much longer chain of fixers and blending with new terrain.

## Decision

`vanilla:upgrade` refuses data older than DataVersion 2860. The message says to run the vanilla server with `--forceUpgrade` first. A world that is too old is refused before any of its files move.

## Consequences

An admin of an older world needs one run of the vanilla server.
