# i1460. Traces of operations and of slow ticks

Status: accepted

## Context

[ADR i1457](i1457-opentelemetry-for-logs-metrics-and-traces.md) decided that traces and, when asked, the log go to a collector over OTLP. Open were: what is a trace on a server that runs 20 ticks a second, who may decide how much is exported, and where the exporters live.

## Decision

- **The spans are one list** in `orewyn::telemetry::spans`, with kind and parent. `cargo xtask docs` writes the [reference](../reference/telemetry.md#spans) from it and `cargo xtask check` refuses a span that is not in it.
- **An operation is a root span, also when a tick runs it**: a command, a save, a backup, a reload. Its trace must not depend on whether the tick around it was slow.
- **A tick is held back until it is over** and exported whole when it took `otlp.slow-tick-ms` (50) or more. At most 2048 spans of one tick are kept.
- **`otlp.traces-sample-ratio` decides about everything else** by the trace ID, for all spans of a trace alike.
- **A caller over HTTP can name the trace, not switch it on.** The HTTP listener of the plugins takes a `traceparent` header, but its "sampled" flag does not count: anybody who reaches the port could fill the collector with it.
- **Traces and the pushed log belong to the process**, because `tracing` has one subscriber. The binary builds them before it starts the instance and sends the rest after the stop. An embedder that calls `Instance::start` brings a subscriber of its own.
- **Both pass the redaction module** ([ADR 0251](0251-one-redaction-module.md)): spans in the exporter's thread, log records when they are made. `log.player-addresses` holds for both.
- **The log never tells of the crates that carry it** over OTLP: a line about a push would cause the next push.
- **A crash sends what it can**: when the watchdog ends the process, the exporters get up to five seconds.

## Options that lost

- *Every tick, sampled by the ratio*: the ticks that anybody wants to see are the slow ones, and a ratio misses them.
- *Tail sampling in the collector*: right for a cluster, but 20 traces a second would cross the network to be thrown away, and everybody would need the setup.
- *A span for each connection*: exported when a player leaves after hours, so nobody sees it when it matters.
- *`opentelemetry-appender-tracing` for the log*: it has no hook for the redaction.

## Consequences

With traces off, a span costs one check of a cached flag. With traces on, each tick makes about ten spans and one for each call of a plugin. A log line inside a fast tick names a trace that was not exported.
