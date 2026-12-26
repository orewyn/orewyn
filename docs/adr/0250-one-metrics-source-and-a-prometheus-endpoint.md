# 0250. One metrics source and a Prometheus endpoint

Status: accepted; the list, its names and the renderer are replaced by OpenTelemetry instruments ([ADR i1459](i1459-metrics-are-opentelemetry-instruments.md))

## Context

The operations milestone needs a metrics endpoint in the Prometheus format, and `--metrics-out` ([ADR 0062](0062-metrics-feature-and-counting-allocator.md)) must keep working for `orewyn-bench`. The file drains the list of tick durations on each line, so a second reader of that list would take ticks from the first. Plugin time was not measured.

## Decision

- `KernelStats` and the network and allocator counters are the one source. The file and the endpoint both read it.
- The kernel also counts tick durations into fixed buckets that no reader empties, and publishes players, chunks and entities after each tick.
- Plugin time is measured around each tick call in the one place that runs them. It is always on: one clock read before and after a call. A call that a plugin makes into another counts for the caller.
- The names, types and help texts are one list in `orewyn::model::metrics`. The endpoint renders from it and `cargo xtask docs` writes `docs/reference/metrics.md` from it, so the API freeze milestone can freeze them.
- The endpoint answers `GET /metrics` with a few lines of HTTP of its own, so that no web framework enters the binary. It is off by default, binds to `127.0.0.1`, and limits the request size, the time and the number of connections. It has no password.
- Packet, byte and allocation counts are served only by a build with the `metrics` feature.

## Consequences

The endpoint and the file cannot disagree. A scraper gets no TLS or authentication; a remote scraper needs a tunnel or a proxy. Time in hooks (save, migrate, merge, split) is not in the plugin time.
