# i0891. Loot tables are read before the first tick

Status: accepted

## Context

The tables were read on their first use unless a plugin asked for them ([ADR 0681](0681-plugins-edit-loot-tables-through-keyed-edits.md)). Vanilla play uses them too: the first block that broke read every table inside its tick. In a debug build that tick took over 500 ms, which stalled every world and made a test of the broken torch sound fail.

## Decision

The instance always reads the loot tables before the first tick. A failure is logged and does not stop the start, as before.

## Consequences

No tick waits for the tables. A start takes a little longer, and an instance in which no block ever breaks holds the tables in memory too.
