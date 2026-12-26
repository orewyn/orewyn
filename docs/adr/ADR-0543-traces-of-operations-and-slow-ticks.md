# ADR-0543. A trace is one operation or one slow tick

## Context

Traces, and the log when asked, go to a collector over OTLP ([ADR-0541](ADR-0541-opentelemetry-for-logs-metrics-and-traces.md)). An instance runs 20 ticks a second, so what a trace is and who decides how much is exported need a rule. Sampling every tick by ratio misses the slow ones, and tail sampling in the collector needs every trace sent to it.

## Decision

- The spans are one list in `orewyn::telemetry::spans`, with kind and parent. `cargo xtask docs` writes the reference from it, and `cargo xtask check` refuses a span that is not in it.
- An operation (a command, a save, a backup, a reload) is a root span, also when a tick runs it.
- A tick is held back until it is over and exported whole when it took `otlp.slow-tick-ms` (50) or more. At most 2048 spans of one tick are kept.
- `otlp.traces-sample-ratio` decides about everything else by the trace ID, for all spans of a trace alike.
- A caller over HTTP can name the trace but not switch it on: the HTTP listener of the plugins takes a `traceparent` header and ignores its "sampled" flag, so that nobody who reaches the port can fill the collector.
- Traces and the pushed log belong to the process. The binary builds them before it starts the instance and sends the rest after the stop. An embedder that calls `Instance::start` brings a subscriber of its own.
- Both pass the redaction module ([ADR-0178](ADR-0178-one-redaction-module.md)): spans in the exporter's thread, log records when they are made. `log.player-addresses` holds for both.
- The crates that carry the log over OTLP are never logged over it, as a line about a push would cause the next push.
- When the watchdog ends the process, the exporters get up to five seconds.
- There is no span for a player's whole connection.

## Consequences

A log line inside a fast tick names a trace that is not exported.
