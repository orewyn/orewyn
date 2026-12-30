# ADR-3458. Ratchets compare counts with main

## Context

[ADR-3261](ADR-3261-ratchets-pin-counts-that-only-fall.md) pins an exact count in a file that every change edits. Two changes that are each correct can merge into a main that does not match its pins.

## Decision

No count is stored. `cargo xtask check` counts each ratchet in the working tree and in the code where the branch left `origin/main`, and fails when the total is higher. A file of that commit that cannot be read is an error. This amends ADR-3261 and replaces [ADR-3290](ADR-3290-ratchet-pins-take-what-main-has.md).

## Consequences

Changes that merge side by side cannot add up to a failure. Main does not check itself, so a breach that passes the check of a pull request stays until someone removes it. A change can trade a breach in one file for one in another. Without a merge base the ratchets pass.
