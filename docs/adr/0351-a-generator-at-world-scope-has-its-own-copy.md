# 0351. A generator at world scope has its own copy

Status: accepted. Date: 2026-12-23.

## Context

A plugin can be a world generator and an extension at once. At world scope the host routes a call to the copy of the world of its handle. A world asks its generator for its plan and spawn point while it loads, before the world has any copy, so such a start failed with "unavailable in this world". The example lobby needed a second plugin ID for its island, and the owner asked for one plugin.

## Decision

At world or region scope, the host answers `orewyn:world-gen/api` from a copy of the plugin of its own, at instance scope. That copy gets no events, ticks or queries. A reload replaces it in place when the set is committed, because the worlds keep their hold on it. Every other contract is routed as before.

## Consequences

The generator and the logic of one plugin ID share code and permissions but no memory. Chunk generation does not wait for a world's tick. A plugin that starts to provide a generator during a reload needs a restart.
