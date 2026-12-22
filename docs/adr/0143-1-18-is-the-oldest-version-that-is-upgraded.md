# 0143. 1.18 is the oldest version that is upgraded

Status: accepted

## Context

Since 1.18 (DataVersion 2860) the overworld is 384 blocks high and chunks have no `Level` wrapper. Older chunks also need blending with new terrain, which is generation work, and a much longer chain of fixers.

## Decision

`vanilla:upgrade` refuses data older than DataVersion 2860. The message says to run the vanilla server with `--forceUpgrade` first. A world that is too old is refused before any of its files move.

## Consequences

An admin of an older world needs one run of the vanilla server. Upgrade path: the older fixers and blending, in a milestone that the owner places.
