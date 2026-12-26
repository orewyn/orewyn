# ADR-0132. Advancements and statistics are a module with neutral data

## Context

Advancement and statistics logic does not depend on a tick loop, a plugin host or a packet format.

## Decision

`orewyn::vanilla::progress` holds the advancement catalogue, per-player progress, the triggers, the statistics counters and the readers and writers of vanilla's player files. What a client must hear is neutral data (`Update`, the counter changes); the edge turns it into packets ([ADR-0005](ADR-0005-one-protocol-variant-behind-the-edge.md)). The caller supplies timestamps and rolls loot tables.

## Consequences

Rewards are only named, so whoever calls `handle` must apply them.
