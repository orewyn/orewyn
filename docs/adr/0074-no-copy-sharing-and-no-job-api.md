# 0074. Each region gets its own plugin copy, and plugins get no job API

Status: accepted

## Context

The design allows sharing a copy between regions on one thread to save memory, and a job API with which a plugin splits its own work across the pool.

## Decision

- Each region has its own copy. A copy is made when the region opens and dropped when it closes or merges away.
- Plugins get no job API in the parallel regions milestone. A plugin never sees a thread or a lock.

`ponytail:` a copy pool with region affinity, when the memory benchmark shows the need; a job API when a first-party plugin needs intra-plugin parallelism.

## Consequences

Memory grows with the number of regions: about 440 KiB per region in the benchmark with the small test plugin. `plugin-limits.max-copies` bounds it.
