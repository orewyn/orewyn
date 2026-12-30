# ADR-3290. Ratchet pins take what main has

## Context

[ADR-3261](ADR-3261-ratchets-pin-counts-that-only-fall.md) lets the pins of a ratchet add up to no more than on main. Two changes that merge side by side can leave main with more than its pins, and then no change can list what is there.

## Decision

The pins of a ratchet may add up to the larger of the pins of main and what the code of main counts.

## Consequences

A change still adds no breach. The check reads the old text of the changed files only when a total rose.
