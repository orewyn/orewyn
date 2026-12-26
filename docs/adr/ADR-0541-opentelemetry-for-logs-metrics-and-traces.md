# ADR-0541. OpenTelemetry for logs, metrics and traces

## Context

An admin with several instances cannot follow a player or a slow tick through free-text logs. An own registry and OTLP encoder, the `metrics` crate and `tracing-opentelemetry` for metrics are rejected.

## Decision

- **Names** come from the OpenTelemetry semantic conventions where they have one, and may extend their namespaces. Everything else is under `minecraft.*`, `player.*`, `plugin.*` or `cluster.*`. Names do not carry `orewyn`. All are in one registry in the code, from which the reference is generated and against which `cargo xtask check` compares every log field and span.
- **Logs and spans are written with `tracing`.** Spans reach OpenTelemetry through `tracing-opentelemetry`, log lines through a layer of our own, because each value must pass the redaction module ([ADR-0178](ADR-0178-one-redaction-module.md)).
- **Metrics are OpenTelemetry instruments** ([ADR-0542](ADR-0542-metrics-are-opentelemetry-instruments.md)).
- **Exporters are the OpenTelemetry project's**: `opentelemetry-otlp` for HTTP (protobuf) and gRPC, `opentelemetry-prometheus` for the endpoint, which keeps its own small HTTP listener and limits. Traces go over OTLP only.
- **Defaults:** a logfmt log, coloured on a terminal; no meter provider, no tracer provider and no connection to anywhere.
- **Ticks:** only a tick slower than a limit is exported, whole, decided when it ends. Everything else is sampled by a ratio at its start.
- **Standard variables:** the endpoint, headers and resource attributes can come from `OTEL_*`. Headers come only from there, because they hold credentials.

## Consequences

The trace API and SDK and the Prometheus exporter of OpenTelemetry Rust are in beta: an update can break the build, never the names. A field name must be in the registry before a log line can use it.
