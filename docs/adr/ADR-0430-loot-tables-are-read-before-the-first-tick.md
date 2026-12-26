# ADR-0430. Loot tables are read before the first tick

## Context

Reading every loot table on first use stalls the tick in which the first block breaks.

## Decision

The instance always reads the loot tables before the first tick. A failure is logged and does not stop the start.

## Consequences

- A start takes a little longer, and an instance in which no block breaks holds the tables in memory too.
