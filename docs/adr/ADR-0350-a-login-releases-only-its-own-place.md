# ADR-0350. A login releases only its own place

## Context

A login that ends before play must not remove a player in play or another login with the same UUID, which anyone can open in offline mode.

## Decision

The kernel counts, for each UUID, the accepted logins that have not reached play. A join takes one off the count. A login that ends before play sends `LoginAbandoned`, which takes one off and touches nothing else. A leave from play touches no count. The limit counts each player once, whether in play, logging in or both.

An accepted login whose answer the edge no longer waits for is abandoned by the kernel at the next tick. Both cases are inputs of a tick, so a replay holds them.

## Consequences

Every accepted login ends in exactly one join or one abandonment; a new path to or from play must keep that.
