# i1457. OpenTelemetry for logs, metrics and traces

Status: accepted

## Context

The log is text whose field names differ from call to call (`name`, `player` and `uuid` all name a player), the metrics have a renderer of their own ([ADR 0250](0250-one-metrics-source-and-a-prometheus-endpoint.md)), and there are no traces. An admin with more than one instance cannot follow a player or a slow tick through them. The owner asked for OpenTelemetry telemetry under the semantic conventions or clearly defined extensions, a coloured logfmt log by default, no metrics or traces by default, metrics on a Prometheus endpoint or over OTLP (HTTP or gRPC), and traces over OTLP only.

## Decision

- **Conventions**: [telemetry.md](../design/telemetry.md) holds them. A name comes from the OpenTelemetry semantic conventions where they have one; everything else is under `minecraft.*`, `player.*`, `plugin.*` or `cluster.*`, by what it is about; the owner asked that names do not carry `orewyn`. A namespace of the conventions may be extended where a name belongs in it. All are listed in one registry in the code, from which the reference is generated and against which `cargo xtask check` compares every log field and span.
- **Logs and spans are written with `tracing`**, as before. It is the API of the Rust ecosystem, costs one atomic load when nothing listens, and dependencies use it. Spans reach OpenTelemetry through `tracing-opentelemetry`, log lines through a small layer of our own, because each value must pass the redaction module ([ADR 0251](0251-one-redaction-module.md)) and `opentelemetry-appender-tracing` has no hook for it.
- **Metrics are OpenTelemetry instruments**, made from a meter that each instance owns, not a global one: a test process can run a proxy and two games. What the kernel counts already is read by observable instruments when somebody collects.
- **Exporters are those of the OpenTelemetry project**: `opentelemetry-otlp` for HTTP (protobuf) and gRPC, `opentelemetry-prometheus` for the endpoint. Both read the same instruments, so the two cannot disagree. The endpoint keeps its own small HTTP listener and its limits.
- **Defaults**: a logfmt log, coloured on a terminal; no meter provider, no tracer provider and no connection to anywhere.
- **Ticks**: a tick is 20 traces a second, almost all alike. Only a tick slower than a limit is exported, whole, decided when it ends. Everything else is sampled by a ratio at its start.
- **Standard variables**: the endpoint, headers and resource attributes can come from the `OTEL_*` variables that every OpenTelemetry tool knows. Headers come only from there, because they hold credentials.

## Options that lost

- *Our own registry and OTLP encoder*: no new dependencies, but two protocols, retries and batching to keep.
- *`tracing-opentelemetry` for metrics too* (fields such as `monotonic_counter.x` on events): names and units are hidden in field names, and each measurement costs an event.
- *The `metrics` crate*: a second facade beside OpenTelemetry, with no units on the wire.
- *A registry in Weaver's YAML*: the right form if other repositories define telemetry of their own. It needs a tool outside Cargo now, for one registry with one user. `ponytail:` the Rust tables hold the same facts, so a generator can write the YAML later.
- *JSON lines as the default log*: easier for machines, harder for people at a console.

## Consequences

Metric names change (`orewyn_players` becomes `player_count`), so dashboards must change once. The binary gains `tonic`, `prost` and the OpenTelemetry crates. The trace API and SDK and the Prometheus exporter of OpenTelemetry Rust are in beta: an update can break the build, never the names, which are ours. A field name must be in the registry before a log line can use it.
