# i1459. Metrics are OpenTelemetry instruments

Status: accepted

## Context

[ADR i1457](i1457-opentelemetry-for-logs-metrics-and-traces.md) decided that metrics are OpenTelemetry instruments with two ways out: the Prometheus endpoint and OTLP. The metrics so far were a list of names with a renderer for the endpoint ([ADR 0250](0250-one-metrics-source-and-a-prometheus-endpoint.md)). They counted packets and bytes only in a build with the `metrics` cargo feature ([ADR 0062](0062-metrics-feature-and-counting-allocator.md)), and a proxy or a service instance had none.

## Decision

- **One list** in `orewyn::telemetry::metrics` holds each name, instrument, unit, attribute and histogram bound. Instruments are made from it, `cargo xtask docs` writes the reference from it, and its tests hold the naming rules. An attribute can be on a metric only if the registry says that its values are few.
- **One meter provider for each instance**, made only when `metrics.enabled` or `otlp.metrics` is true. Otherwise there is none, and code that records finds an empty `Instruments`.
- **What is counted already is only read.** Observable instruments read the counters of the kernel and the network when somebody collects. Ticks, logins, requests and database calls are recorded into histograms: each happens at most a few times a tick.
- **Packets and bytes are counted in every build.** The counters are one atomic for each thread. [performance.md](../design/performance.md) shows no cost that the benchmark can see, and an admin needs them more than anybody. Only the counting allocator stays behind the cargo feature.
- **Proxy and service instances have metrics too**: `[metrics]` and `[otlp]` hold in every mode.
- **`--metrics-out` stays as it is.** It is the raw feed of the benchmark tool, with each single tick, not telemetry.
- **Credentials of the collector come only from `OTEL_EXPORTER_OTLP_HEADERS`.** An endpoint with a user, a password or a query is refused, because the config gets into crash reports and support requests.
- **A stop pushes what is left** and waits for it at most five seconds.

## Options that lost

- *Keep the old names on the endpoint beside the new ones*: every series twice, and nothing would ever end it. orewyn has had no stable release.
- *`[metrics] otlp = true` instead of a table of its own*: traces and logs go to the same collector ([#1460](https://github.com/orewyn/orewyn/issues/1460)), and would need the endpoint again.
- *Recording packets into instruments*: an attribute lookup for each packet, for a number that one atomic already has.
- *A global meter provider*: a test process runs a proxy and two games at once.

## Consequences

Every metric has a new name, so dashboards and alerts change once: the [telemetry guide](../guides/telemetry.md#from-the-old-names) has the table. The binary gains the OpenTelemetry SDK, its exporters, `tonic` and `prost`.
