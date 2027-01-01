# ADR-3591. A failed read of the loot tables is kept

## Context

The read at start can fail ([ADR-0430](ADR-0430-loot-tables-are-read-before-the-first-tick.md)). Trying it again on the next use would read the files inside a tick, at every use.

## Decision

The loot book reads its tables once and keeps the failure. Only a reload of the data packs that succeeds replaces it.

## Consequences

- After repairing the vanilla data, the operator reloads the data packs or restarts the instance.
