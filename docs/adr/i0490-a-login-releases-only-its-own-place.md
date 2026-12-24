# i0490. A login releases only its own place

Status: accepted

## Context

A login that ended before play told the kernel that the player had left, by UUID. A second connection with the UUID of a player in play, which anyone can open in offline mode, removed that player when it dropped. It also removed the place of a first login still under way, so the instance could go over `max-players`.

## Decision

The kernel counts, for each UUID, the accepted logins that have not reached play. A join takes one off the count. A login that ends before play sends `LoginAbandoned`, which takes one off and touches nothing else. A leave from play touches no count. The limit counts each player once, whether in play, logging in or both.

An accepted login whose answer the edge no longer waits for is abandoned by the kernel at the next tick. Both cases are inputs of a tick, so a replay holds them.

## Consequences

A second connection cannot remove a player or another login's place. Every accepted login ends in exactly one join or one abandonment; a new path to or from play must keep that. A recording made before this change holds a leave where a login was abandoned, which a replay now reads as a leave from play.
