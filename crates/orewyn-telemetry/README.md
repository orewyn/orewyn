<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-telemetry

Purpose: the one registry of what an instance tells about itself. It holds the names, types and descriptions of the metrics, the spans and the log attributes, and the instruments that record while things happen ([design](../../docs/design/telemetry.md)).

Public API: `attributes`, `metrics` and `spans` are the registry; `Instruments` records; `context` carries a trace from one instance to the next (feature `propagation`).

`orewyn` re-exports it as `orewyn::telemetry`. Sending the signals somewhere is the work of `orewyn::instance`.

Must not depend on: any other orewyn crate.
