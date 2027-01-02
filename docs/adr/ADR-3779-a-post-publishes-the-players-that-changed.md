# ADR-3779. A post publishes the players that changed

## Context

Before each post of events, the kernel brought the body, vitals and inventory of every player up to date. A post follows each action that a plugin hears, so the work grew with the square of the players.

## Decision

- The maps that hold what is published of a player note each row that they hand out to be changed, so no call site has to say so. The client rows note what is set in them.
- A post publishes only the noted players, and those who ride, as a vehicle moves without its rider changing.
- The start of each tick publishes every player, as [ADR-0576](ADR-0576-publish-what-changed.md) does not cover players.
- A new tick notes the players with a cooldown, of which less is left.
- A debug build compares with a full pass after each post.

## Consequences

- A new value that plugins read of a player, from a map that does not note changes, must be in one that does. The comparison of a debug build says so.
- A step that hands out every row makes the next post a full pass, once.
- A post still looks at every rider.
