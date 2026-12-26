# 0072. Regions are partitions by membership, as worlds are

Status: superseded by i1583

## Context

[ADR 0034](0034-worlds-as-store-partitions.md) made each world a logical partition of one store: membership maps, not separate stores. The parallel regions milestone splits a world into regions.

## Decision

- A region is a logical partition of its world's rows: `Partitions` holds (world, region key) for each entity and the positions, and the store stays one set of columns.
- A query for a region copy keeps only the rows whose partition is the copy's. Writes for rows outside the copy's partition are refused, with the plugin and world in the log.
- An entity changes partition at the start of a tick, after merges and splits, when its position puts it in another region. Its ID and components do not change, and nothing moves in memory.

`ponytail:` physical partitions (a store for each region) when the pack cost of scanning membership shows in the benchmarks. The region copies' packing is one pass over the rows of the world today.

## Consequences

No store is copied on a merge or split: the work of a merge is a change of keys. A query pays one membership check for each row of the world that it reads, so the cost of a region copy grows with its world's rows until physical partitions exist. The benchmarks `core:region-map-*` measure the map and the membership cost together.
