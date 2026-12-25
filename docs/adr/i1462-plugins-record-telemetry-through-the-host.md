# i1462. Plugins record telemetry through the host

Status: accepted

## Context

The instance has logs, metrics and traces ([ADR i1457](i1457-opentelemetry-for-logs-metrics-and-traces.md)). A plugin could write a line of text and nothing else. The owner asks for a logger, a tracer and metrics in the SDK.

A plugin runs in a sandbox without a clock, threads or a network, and a replay must give the same ticks as the recording. An admin does not control how a plugin is written, and pays for every time series that it makes.

## Decision

One host contract, `host:telemetry/write`, with the permission `host:telemetry/write`. The SDK wraps it as `ctx.logger()`, `ctx.meter()` and `ctx.tracer()`.

- **The host records.** An OpenTelemetry SDK in each plugin would need a clock and an exporter, and would let a plugin choose where data goes.
- **It never answers with whether anybody listens, and never with an error for what was left out.** Then a plugin does the same with telemetry on and off, and a replay does not differ. What breaks a rule is in the instance log, once for each plugin and rule. For the same reason a decide handler and a job may call it.
- **The host puts the namespace of the plugin before its names**: `acme.arena.rounds`. A name of the registry of the instance is kept, so that one search finds both. A plugin whose ID starts with a namespace of the registry gets its own inside `plugin.`, so that it cannot pass for the instance.
- **Limits**: 32 metrics and 256 sets of attributes for a plugin over all its copies, 16 attributes a call, 32 open spans a call. Above the sets, values are added up in the overflow series of the conventions, so that totals stay right.
- **A span ends with the call at the latest.** The host takes both times. A plugin that forgets a span cannot hold back the trace of a tick.
- **`ctx.info` and `ctx.warn` stay** as they are, in the command buffer. The logger is a call to the host, since a line must be written while its span is open.
- **The attributes of a line travel through `tracing` as an error value**, the one kind of field that a visitor can turn back into its type. The names of its fields are fixed when the instance is built.

## Consequences

- Spans of a plugin are exported with a slow tick or from a job, as ticks are.
- Metrics of a plugin that is gone stay until the instance restarts: the SDK of OpenTelemetry cannot remove a series.
- A plugin cannot choose the buckets of a histogram. Those in `s` get the buckets of the HTTP conventions, others the default of the SDK. A later version of the contract can add them.
- Operations over several ticks have no span. That needs a handle that outlives the call, and [a trace is only seen when its spans end](../design/telemetry.md#traces).
