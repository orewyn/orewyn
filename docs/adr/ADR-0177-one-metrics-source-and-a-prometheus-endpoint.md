# ADR-0177. One metrics source and a plain Prometheus endpoint

## Context

The metrics endpoint and the benchmark file of `--metrics-out` ([ADR-0055](ADR-0055-metrics-feature-and-counting-allocator.md)) must not disagree or take data from each other.

## Decision

- `KernelStats` and the network and allocator counters are the one source. The file and the endpoint both read it. The metrics themselves are OpenTelemetry instruments ([ADR-0542](ADR-0542-metrics-are-opentelemetry-instruments.md)).
- The kernel counts tick durations into fixed buckets that no reader empties.
- Plugin time is measured around each tick call in the one place that runs them, and is always on. A call that a plugin makes into another counts for the caller.
- The endpoint answers `GET /metrics` with a few lines of HTTP of its own, so that no web framework enters the binary. It is off by default, binds to `127.0.0.1`, and limits the request size, the time and the number of connections. It has no password.

## Consequences

A scraper gets no TLS or authentication; a remote scraper needs a tunnel or a proxy.
