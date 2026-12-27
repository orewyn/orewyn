# ADR-0646. A tick system runs without a query

## Context

The host cannot see from the manifest whether a plugin has a tick system, so it called every tick only the plugins with queries, and a system of any other plugin silently missed ticks.

## Decision

`init` says whether the code has a tick system. The host calls a plugin every tick when its manifest has a query or `init` says so. The SDK sets this from `#[orewyn::tick]`, through `Handlers::TICKS`.

## Consequences

A plugin with a tick system and no query costs one call every tick. A plugin that only wants code at the end of its other calls writes `Handlers::tick` by hand and leaves `TICKS` false. Packages built before this decision do not load and are built again.
