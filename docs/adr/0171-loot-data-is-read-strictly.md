# 0171. Loot data is read strictly

Status: accepted

## Context

A loot engine that skips a function or a condition it does not know gives wrong drops that nobody notices.

## Decision

- All tables are parsed into typed values at load, with named predicates and tags resolved.
- An unknown type of entry, condition, function or number provider is an error. So is any key that the reader did not use.
- There is no list of allowed gaps: every table of the pinned version loads.

## Consequences

A new Minecraft version fails to load until the engine covers it. A coverage list is not needed; datapacks with other types would need it, and are out of scope.
