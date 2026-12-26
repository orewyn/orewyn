# ADR-0545. Plugins record telemetry through the host

## Context

A plugin runs in a sandbox without a clock, threads or a network, and a replay must give the same ticks as the recording. An admin does not control how a plugin is written and pays for every time series it makes.

## Decision

One host contract, `host:telemetry/write`, with the permission `host:telemetry/write`. The SDK wraps it as `ctx.logger()`, `ctx.meter()` and `ctx.tracer()`. `ctx.info` and `ctx.warn` stay in the command buffer.

- The host records. A plugin has no OpenTelemetry SDK and cannot choose where data goes.
- The contract never answers whether anybody listens, and never returns an error for what was left out, so a plugin does the same with telemetry on and off. What breaks a rule is in the instance log, once for each plugin and rule. A decide handler and a job may call it.
- The host puts the namespace of the plugin before its names: `acme.arena.rounds`. A name of the instance's registry is kept. A plugin whose ID starts with a namespace of the registry gets its own inside `plugin.`, so that it cannot pass for the instance.
- A plugin has at most 32 metrics and 256 sets of attributes over all its copies, 16 attributes a call and 32 open spans a call. Values above the sets are added up in the overflow series.
- A span ends with the call at the latest, and the host takes both times.

## Consequences

- Spans of a plugin are exported with a slow tick or from a job. Operations over several ticks have no span.
- Metrics of a plugin that is gone stay until the instance restarts.
- A plugin cannot choose the buckets of a histogram. Those in `s` get the buckets of the HTTP conventions, others the default of the OpenTelemetry SDK.
