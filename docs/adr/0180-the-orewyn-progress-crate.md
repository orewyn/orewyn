# 0180. The orewyn-progress crate

Status: accepted

## Context

The advancements milestone needs advancements and statistics. Their logic does not depend on a tick loop, a plugin host or a packet format, and can be built before the events that drive it exist.

## Decision

A new crate, `orewyn-progress`, holds the advancement catalogue, per-player progress, the triggers, the statistics counters and the readers and writers of vanilla's player files. It depends on no other orewyn crate. What a client must hear is neutral data (`Update`, the counter changes); the edge turns it into packets ([ADR 0006](0006-one-protocol-variant-behind-the-edge.md)). The caller supplies timestamps and rolls loot tables. The recipe book is not part of it: it needs the recipe data of the inventories milestone. `cargo xtask extract-data` copies `data/minecraft/advancement`.

## Consequences

The kernel and the SDK can use the crate later without pulling a protocol in. Rewards are only named, so whoever calls `handle` must apply them. An extraction made before this change has no advancements and must be run again.
