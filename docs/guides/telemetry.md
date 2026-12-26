# Telemetry

How to get logs, metrics and traces out of orewyn, and what to watch. orewyn uses the [OpenTelemetry](https://opentelemetry.io/) model and names, so any tool that reads Prometheus or OTLP works.

| Signal | By default | Where it can go |
|---|---|---|
| Logs | On, as coloured [logfmt](operations.md#logs) | Standard output, a file, a collector over OTLP |
| Metrics | Off | A Prometheus endpoint, a collector over OTLP (HTTP or gRPC), or both |
| Traces | Off | A collector over OTLP (HTTP or gRPC) |

orewyn sends nothing anywhere until you say where. What the names mean is in the reference: [metrics](../reference/metrics.md) and [attributes](../reference/telemetry.md). How telemetry is designed, and how to add some, is in the [telemetry design](../design/telemetry.md).

## Which one to look at

- **Metrics tell that something is wrong.** Build dashboards and alerts on them.
- **Traces tell where the time went** in one login, one save or one slow tick.
- **Logs tell why.** Search them for the time and the instance that the metric showed: `level=error` is something for you to act on, `level=warn` is something that went on, but not as asked.

## Metrics

### With Prometheus

```toml
[metrics]
enabled = true
# bind = "127.0.0.1"
# port = 9225
```

```yaml
# prometheus.yml
scrape_configs:
  - job_name: orewyn
    static_configs:
      - targets: ["127.0.0.1:9225"]
```

`curl http://127.0.0.1:9225/metrics` shows what is there. The endpoint has no password: to scrape from another machine, use a tunnel or a proxy that checks who asks. It answers at most 16 connections at once, at most 4 from one address (an IPv6 `/64` is one address), and closes the others. On a loopback address it answers 403 to a request whose `Host` names another machine, which stops a web page from reading it.

Dots become underscores there, and the unit and `total` are added: `minecraft.tick.duration` is `minecraft_tick_duration_seconds`. The reference lists both names.

### With an OpenTelemetry collector

```toml
[otlp]
metrics = true
endpoint = "http://collector.example:4318"
# protocol = "http"            # or "grpc", usually on port 4317
# metrics-interval-ms = 60000
```

A collector that takes both protocols and shows what arrives:

```yaml
receivers:
  otlp:
    protocols:
      http: { endpoint: 0.0.0.0:4318 }
      grpc: { endpoint: 0.0.0.0:4317 }
exporters:
  debug: { verbosity: detailed }
service:
  pipelines:
    logs: { receivers: [otlp], exporters: [debug] }
    metrics: { receivers: [otlp], exporters: [debug] }
    traces: { receivers: [otlp], exporters: [debug] }
```

Use `https://` for a collector on another machine: `http://` is not encrypted. A collector that is away costs only its data; a push that fails is a line in the log, and a stop waits for the last push at most five seconds.

These environment variables of OpenTelemetry work too:

| Variable | Use |
|---|---|
| `OTEL_EXPORTER_OTLP_HEADERS` | Credentials, such as `authorization=Bearer <token>`. This is the only place for them: `otlp.endpoint` refuses a user, a password and a query |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | The collector, when `otlp.endpoint` is empty |
| `OTEL_SERVICE_NAME`, `OTEL_RESOURCE_ATTRIBUTES` | Who the telemetry is from, such as `deployment.environment.name=production` |

They turn nothing on by themselves: the keys `otlp.logs`, `otlp.metrics` and `otlp.traces` do.

### Which instance

`service.name` is `orewyn` and `service.instance.id` is `cluster.name`, or a random ID at each start if the instance has no name. Give your instances names, or set `OTEL_RESOURCE_ATTRIBUTES=service.instance.id=survival`, so that their series continue after a restart. On the endpoint both are labels of `target_info`; Prometheus adds its own `job` and `instance` to everything.

In a cluster, turn metrics on for each instance. A proxy counts the players that are connected to it, a game instance those in its worlds: do not add the two up.

### What to watch

| Question | PromQL | Alert when |
|---|---|---|
| Do ticks keep up? | `histogram_quantile(0.99, rate(minecraft_tick_duration_seconds_bucket[5m]))` | above 0.05 for 5 minutes |
| Does it tick at all? | `rate(minecraft_tick_duration_seconds_count[1m])` | below 19 |
| Do saves work? | `increase(minecraft_save_failures_total[10m])` | above 0 |
| Is there disk space? | `minecraft_storage_available_bytes` | well above 64 MiB, for example below 2 GiB |
| Is a plugin off? | `plugin_count{plugin_state="disabled"}` | above 0 |
| Which plugin takes the time? | `topk(5, rate(plugin_call_time_seconds_total[5m]))` | |
| Do logins work? | `sum by (error_type) (rate(player_login_duration_seconds_count{error_type!=""}[5m]))` | `error_type` is `refused` or `timeout`, and more than usual |
| Does the session service answer? | `histogram_quantile(0.9, rate(http_client_request_duration_seconds_bucket[5m]))` | above 2 |
| Is a link of the cluster down? | `cluster_link_count` | below the number of instances |

A client that hangs up during the login counts as a login with `error_type="closed"`, and anybody can do that: do not alert on it.

### From the old names

| Before | Now, on the endpoint |
|---|---|
| `orewyn_ticks_total` | `minecraft_tick_duration_seconds_count` |
| `orewyn_tick_duration_seconds` | `minecraft_tick_duration_seconds` |
| `orewyn_players` | `player_count` |
| `orewyn_chunks_loaded` | `minecraft_world_chunk_count` |
| `orewyn_entities` | `minecraft_entity_count` |
| `orewyn_plugins_disabled` | `plugin_count{plugin_state="disabled"}` |
| `orewyn_save_failures_total` | `minecraft_save_failures_total` |
| `orewyn_disk_usable_bytes` | `minecraft_storage_available_bytes` |
| `orewyn_plugin_time_seconds_total{plugin}` | `plugin_call_time_seconds_total{plugin_id}` |
| `orewyn_plugin_calls_total{plugin}` | `plugin_calls_total{plugin_id}` |
| `orewyn_packets_in_total`, `orewyn_packets_out_total` | `minecraft_network_packets_total{network_io_direction}` |
| `orewyn_bytes_in_total`, `orewyn_bytes_out_total` | `minecraft_network_io_bytes_total{network_io_direction}` |
| `orewyn_allocations_total` | `minecraft_server_allocations_total` |
| `orewyn_allocated_bytes_total` | `minecraft_server_allocation_size_bytes_total` |

Packets and bytes are now counted in every build.

## Traces

```toml
[otlp]
traces = true
endpoint = "http://collector.example:4318"
# traces-sample-ratio = 1.0
# slow-tick-ms = 50
```

To try it on your own machine, run [Jaeger](https://www.jaegertracing.io/), which takes OTLP itself, and open `http://localhost:16686`:

```sh
docker run --rm -p 16686:16686 -p 4317:4317 -p 4318:4318 cr.jaegertracing.io/jaegertracing/jaeger:2.23.0
```

There is a trace for each of these ([all spans](../reference/telemetry.md#spans)):

| Trace | Look here when |
|---|---|
| `player.login` | Logins are slow or fail. The request to the session service is a span in it |
| `minecraft.tick` | The game stutters. The parts of the tick and each plugin call are spans in it |
| `minecraft.command.execute` | A command takes long |
| `minecraft.save`, `minecraft.backup` | The disk is slow |
| `plugin.reload`, `minecraft.server.start` with `plugin.load` | A reload or a start is slow |
| `db.client.request`, `http.server.request` | A plugin waits for its database, or answers slowly over HTTP |

**Ticks are traced only when they are slow**: when one takes `otlp.slow-tick-ms` or more, 50 by default. On a busy instance that never keeps up this is 20 traces a second: raise the limit. Everything else is traced in the share `otlp.traces-sample-ratio`; `0.1` is one in ten.

From a metric to its trace: take the time at which the p99 of the tick went up, and search for `minecraft.tick` with a duration above 50 ms around it. From a trace to the log: a line that belongs to a trace has its `trace_id` and `span_id` after `msg`, so `grep trace_id=<id>` finds them.

In a [cluster](clusters.md#traces), the trace of a login through a proxy goes on in the other instances. It has these spans:

| Span | Instance | Covers |
|---|---|---|
| `player.login` | Proxy | The login |
| `player.login.decide` | Game | The answer of its plugins to the login |
| `player.join` | Game | The join, with the wait for the player's data |
| `cluster.claim` | Service | The claim of that data |

The HTTP listener of the plugins goes on with the trace of a caller that sends a [`traceparent`](https://www.w3.org/TR/trace-context/) header.

## Logs over OTLP

`otlp.logs = true` pushes each line of the log as a log record, with the same names and levels as the console, numbers as numbers, and the trace that it belongs to. The console and the files go on. If something on the machine already reads the files or the output, such as Promtail or Vector, use that instead: it also gets the lines of a crash.

## What plugins record

A plugin with the permission `host:telemetry/write` writes log lines with attributes, metrics and spans of its own. They go where those of the instance go, and only when you turned that signal on. The names start with the ID of the plugin: `acme:arena` has the metric `acme.arena.rounds`, on the Prometheus endpoint `acme_arena_rounds_total`, and `plugin.id` is on everything.

A plugin can make at most 256 time series. If one has more, the log says so, and the rest is added up in a series with `otel.metric.overflow`. How to write such a plugin is in the [SDK guide](sdk/telemetry.md).

## Privacy

Names and UUIDs of players are on logs and traces, never on metrics. Secrets are removed from all of them, and player addresses unless `log.player-addresses` is on. The first word of a command is on its span, the rest is not.
