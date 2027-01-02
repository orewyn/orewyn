# ADR-3720. Riders sit and get off where vanilla puts them

## Context

Issue #3720: the kernel seated a rider of a mob at the top of its box, every mob in a boat at one height, and let everyone off by the rule of boats. The client places riders by vanilla's attachment points, so the two disagreed.

## Decision

The kernel holds the attachment points and the dismount rules of vanilla 26.4.1 in `riding`, and tests them against positions that a vanilla server reported. Where a rider sits and gets off is part of holding it, which Orewyn owns, and not a gameplay behaviour of Fallow. An entity that rides an entity is moved with it each tick.

## Consequences

The points are in the source, so a version change means taking them and the recorded positions again. A camel that sits down or gets up seats its riders as if it were already there. A pose that a player gets off in is the client's to take.
