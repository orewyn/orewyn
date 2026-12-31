# ADR-3500. A family whose clicks left needs no recorded case

## Context

[ADR-0211](ADR-0211-block-cases-are-recorded-from-vanilla.md) fails a family of blocks that no recording shows. Removing clicks that moved to a plugin can take the only recording of a family, and Orewyn has no block recorder to make another ([#3507](https://github.com/orewyn/orewyn/issues/3507)).

## Decision

This amends ADR-0211. A family is exempt only when clicks were all that its recording showed, those clicks have moved to a plugin, and an integration test covers what stays. `coverage.rs` names each exempt family and its tests. The families without a recording must be exactly the exempt ones.

## Consequences

An entry fails the test once its family leaves `coverage.txt` or gets a recording, so the list cannot go stale. The rules of an exempt family are not compared with a vanilla recording. Later removals under [#3374](https://github.com/orewyn/orewyn/issues/3374) use the same rule.
