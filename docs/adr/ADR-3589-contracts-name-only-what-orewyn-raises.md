# ADR-3589. The contracts name only what Orewyn raises

## Context

Since [ADR-0554](ADR-0554-orewyn-is-only-the-core.md) nothing raises `orewyn:player/sleep`, the wake reason `day` or the fishing states `bite` and `miss`. A plugin that waits for one of them waits for ever.

## Decision

The four are gone from `wit/` and the SDK. None stays for plugins to raise. A plugin that runs beds or fishing decides those moments itself.

## Consequences

A plugin that names one of them no longer builds against the new SDK, and a built one that listens for `orewyn:player/sleep` or imports the old types has to be built again.
