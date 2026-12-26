# ADR-0542. Metrics are OpenTelemetry instruments

## Context

The Prometheus endpoint and OTLP ([ADR-0541](ADR-0541-opentelemetry-for-logs-metrics-and-traces.md)) must not disagree.

## Decision

- **One list** in `orewyn::telemetry::metrics` holds each name, instrument, unit, attribute and histogram bound. Instruments are made from it, `cargo xtask docs` writes the reference from it, and its tests hold the naming rules. An attribute can be on a metric only if the registry says that its values are few.
- **One meter provider for each instance**, not a global one, made only when `metrics.enabled` or `otlp.metrics` is true.
- **What is counted already is only read** by observable instruments. Ticks, logins, requests and database calls are recorded into histograms.
- **Packets and bytes are counted in every build**, with one atomic for each thread. Only the counting allocator stays behind the `metrics` cargo feature.
- **Proxy and service instances have metrics too**: `[metrics]` and `[otlp]` hold in every mode.
- **`--metrics-out`** is the raw feed of the benchmark tool, with each single tick, not telemetry.
- **Credentials of the collector come only from `OTEL_EXPORTER_OTLP_HEADERS`.** An endpoint with a user, password or query is refused, because the config gets into crash reports and support requests.
- **A stop pushes what is left** and waits at most five seconds.
