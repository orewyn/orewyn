# Telemetry

Orewyn describes what it does with logs, metrics and traces in the [OpenTelemetry](https://opentelemetry.io/docs/concepts/signals/) model. This file says which one to use, what to name things, what they may cost, and which check holds each rule. It is for whoever changes Orewyn; the [telemetry guide](../guides/telemetry.md) is for whoever runs it. The reasons are in [ADR-0541](../adr/ADR-0541-opentelemetry-for-logs-metrics-and-traces.md).

| Part | State |
|---|---|
| These conventions | in force |
| logfmt log, attribute registry and its check | in force |
| OpenTelemetry metrics, Prometheus and OTLP | in force |
| Traces, and logs over OTLP | in force |
| Trace context over the link | in force ([ADR-0544](../adr/ADR-0544-the-link-carries-the-trace-context.md)) |
| Logger, meter and tracer of plugins | in force ([ADR-0545](../adr/ADR-0545-plugins-record-telemetry-through-the-host.md)) |

## Which signal

Start from the question that somebody will ask.

| Question | Signal | Example |
|---|---|---|
| What happened, and why? | Log | A plugin was paused after three traps. |
| How much, how often, how fast, over time? | Metric | Tick duration; players online. |
| Where did the time of this one operation go? | Trace | A login took four seconds, three of them in the session check. |

- **One fact, one owner.** A count of something is a metric, never a log line for each. A duration that matters on a dashboard is a histogram; the same operation has a span when its parts matter too.
- **Metrics tell that something is wrong, traces where, logs why.** An operation that can fail in production should be visible in all three under the same names.
- **Telemetry never changes behaviour.** Nothing reads it back, a tick gives the same output with it on or off, and a collector that is down or slow costs data, never a tick: queues are bounded and drop.
- **Off means free.** Without a listener, a span or a metric costs at most one atomic load. A default instance opens no connection for telemetry.
- **Telemetry is an interface.** Admins build alerts on names. A change of a metric name, unit, attribute or span name is `breaking`.

## Names

The rules of the [OpenTelemetry naming guidelines](https://opentelemetry.io/docs/specs/semconv/general/naming/), as Orewyn uses them:

1. **Look in the [semantic conventions](https://opentelemetry.io/docs/specs/semconv/) first.** If they have the attribute, metric or span, use its exact name, unit and meaning.
2. **Otherwise extend, under `minecraft.` for the game and its server, `player.` for what players and their clients do, `plugin.` for plugins and `cluster.` for the link between instances.** Another Minecraft server has worlds, ticks and plugins too, so their names do not carry ours. What lies inside something is named inside it: `minecraft.world.region.id`. A test refuses names under `orewyn.`: a name says what a thing is, not whose code it is. Who a player is stays in the standard `user.*`; `client.*` is taken by the conventions. Never write a bare name such as `world`.
3. **Extend a namespace of the conventions where the name belongs there**: more about who a player is goes under `user.`, more about a connection under `network.`, rather than into a second place for the same thing. First check that the conventions have no name for it, also among those in development, and never give one of their names another meaning. The description in the registry says that the name is ours. `otel.` stays closed: the SDK reads it.
4. Lower case; dots between namespaces, `snake_case` inside one: `minecraft.loot_table.id`. No version, unit or instance in a name.
5. Every name is in the registry (`crates/orewyn-telemetry/`, [listed here](../reference/telemetry.md)) with a type and a description before it is used. One thing has one name in all three signals.
6. IDs end in `.id`, names for people in `.name`, a kind from a fixed set in `.type`, `.state` or `.reason`.

### Attributes taken from the semantic conventions

| Attribute | Used for |
|---|---|
| `user.id`, `user.name` | A player: UUID and profile name |
| `exception.message` | The text of a Rust error |
| `error.type` | The class of a failure, from a small fixed set. Absent on success |
| `network.peer.address`, `network.peer.port` | The other end of a socket |
| `server.address`, `server.port` | Where we listen, or whom we call |
| `network.io.direction` | `receive` or `transmit` |
| `file.path` | A file or a folder |
| `service.peer.name` | Another instance of the cluster |
| `service.name`, `service.version`, `service.instance.id` | The resource: which instance this is |
| `http.*`, `url.*`, `db.*`, `rpc.*` | Calls over those protocols, as their conventions say |

### Our extensions

| Namespace | What it describes |
|---|---|
| `minecraft.world` | A world, and what lies in it by the terms of the [glossary](../glossary.md): `minecraft.world.region` (a region of the scheduler, not a region file), `minecraft.world.chunk`, `minecraft.world.template`, `minecraft.world.export` |
| `player` | What a player does or its client asks for: `player.login`, `player.session`. Who it is stays in `user.*` |
| `minecraft.entity`, `minecraft.block`, `minecraft.item`, `minecraft.loot_table` | Game content; an ID is the Minecraft identifier |
| `minecraft.advancement`, `minecraft.function`, `minecraft.structure`, `minecraft.test` | Data packs |
| `plugin` | A plugin, its package, and the events that it gets (`plugin.event`) |
| `minecraft.tick` | The tick loop |
| `minecraft.command`, `minecraft.save`, `minecraft.backup` | Operations |
| `minecraft.access_list`, `minecraft.config`, `minecraft.storage`, `minecraft.packet` | Parts of a server |
| `minecraft.operation` | Amounts of the operation that the message names: `duration`, `interval`, `limit`, `done`, `total`, `dropped`; times are in seconds |
| `cluster.call` | A call over the link between two instances |

A new name under one of these needs only its registry entry. A new namespace is added to this table in the same commit.

## Logs

- **Write with `tracing`.** The message is a constant sentence; what varies goes into attributes. Then the same event can be counted and searched, and no value has to be cut out of prose.

  ```rust
  // No: the text differs each time, and the world cannot be filtered on.
  tracing::warn!("the weather of `{world}` was not saved: {e}");
  // Yes.
  tracing::warn!(minecraft.world.id = %world, exception.message = %e, "the weather was not saved");
  ```

- **A `target` needs braces around the attributes**: `tracing::error!(target: "orewyn::alert", { exception.message = %e }, "reload refused")`.
- **The level says who must act.**

  | Level | Means | Example |
  |---|---|---|
  | `error` | Something is lost or broken and an admin must act | A save failed; a plugin was paused |
  | `warn` | Orewyn went on, but not as asked | A tick was slow; a config key was ignored |
  | `info` | A change of state that an admin wants in the history | Started, joined, left, reloaded |
  | `debug` | What a developer needs for a fault report | A connection ended; a region opened |
  | `trace` | Every step | One packet |

- **Outsiders cannot fill the log.** What anybody who reaches a port can cause at will is `debug`.
- **An error is logged once**, by the code that handles it. Code that returns it does not log it.
- **No loops.** A line for each block, entity, packet or tick is at most `trace`. Something that repeats is logged when it starts, or is a metric.
- **No secrets and no addresses by hand.** The [redaction module](../adr/ADR-0178-one-redaction-module.md) cleans every output, but a secret that is never logged is safer. Player addresses go only into the address attributes above.
- **The console and the file are logfmt**: `time`, `level`, `target` and `msg`, then `trace_id` and `span_id` when the line belongs to an exported trace ([the names OpenTelemetry sets for text logs](https://opentelemetry.io/docs/specs/otel/compatibility/logging_trace_context/)), then the attributes.
- **No thread waits for the log.** A thread of its own makes, cleans and writes each line, behind a bounded queue that drops `info` and below when full and says how many ([ADR-3864](../adr/ADR-3864-a-log-thread-behind-a-bounded-queue.md)).

## Metrics

- **Take the instrument from the question.**

  | It is | Instrument | Name ends in | Unit |
  |---|---|---|---|
  | A total that only grows | Counter | a plural: `.calls`, `.failures` | `{call}`, `{failure}` |
  | Bytes that flow both ways | Counter with a direction | `.io` | `By` |
  | A total of time spent | Counter | `.time` | `s` |
  | How many there are now | UpDownCounter | `.count` | `{player}` |
  | A level that cannot be added up | Gauge | what it is | as fits |
  | How long something takes | Histogram | `.duration` | `s` |

- **Base units**: seconds and bytes, never milliseconds or KiB, in [UCUM](https://ucum.org/) notation. The unit is not in the name. Neither is `total`: the Prometheus exporter adds both, so `minecraft.tick.duration` is served as `minecraft_tick_duration_seconds`.
- **Every attribute value is a time series for ever.** An attribute of a metric comes from a set that is small and does not grow with players or time: a plugin ID, a direction, an `error.type`. Never a player, an address, a position, a message, or the ID of a world, since temporary worlds have a new one each match. Those belong on spans and logs.
- **One metric for success and failure**, told apart by `error.type`, rather than two metrics.
- **Add it in `telemetry/metrics/list.rs`.** An observable instrument is wired in `instance/metrics/observe.rs`; a histogram gets a method of `telemetry::Instruments`.
- **Read, do not record, on the tick path.** The kernel keeps plain counters and an observable instrument reads them when somebody collects. Recording into a histogram is for things that happen at most a few times a tick.
- **Histogram bounds fit the budget.** Those of the tick are dense around 50 ms.

## Traces

- **A span is an operation with a start, an end and a result** that takes long enough to matter: a login, a command, a save, a reload, a query, a request, a phase of a tick. Not a function, not a getter, not a block.
- **Every span is in `telemetry/spans.rs`** with its kind and parent, and has its name as a literal: `tracing::info_span!(parent: None, "minecraft.save")`. Fields that are known later start as `Empty`.
- **A name is a class, not an occurrence**: `player.login`, never `login of Alex`. What varies is an attribute. Names have the form `<namespace>.<thing>.<operation>`, or `<namespace>.<operation>`; spans of HTTP and databases are named by their conventions.
- **Kind**: `server` for work asked for over the network, `client` for a call that we wait for, `internal` for the rest.
- **Failure**: set `error.type` and the status `error`. Leave the status alone on success. An error that was handled is not one.
- **Attributes are set at the start** when they are known, since a sampler sees no later ones.
- **No span lives as long as a connection.** A trace is exported when its spans end, so a span of hours is one that nobody sees. A session is a login trace, then traces of what the player did.
- **Work that a tick runs on its own account**, such as a command or a save, is a root span and not a child of the tick: ticks are exported only when they are slow.
- **A tick is exported only when it was slow**, so a span inside it must end before it. What outlives a tick is a root span.
- **Across threads and instances** the context is handed over explicitly. A span is never held over an `.await` with `enter`; use `Instrument`. A link message that asks for work carries the `traceparent` of the caller's span, and the span of the work goes on with it (`telemetry/context.rs`).
- **The host measures plugins.** The call of a plugin has a span on the host's side, and the spans that the plugin starts lie in it and end with it.

## Plugins

A plugin records through `host:telemetry` ([SDK guide](../guides/sdk/telemetry.md)). Its names are not in our registry, so the host holds the rules that `cargo xtask check` holds for us:

- Names are in the namespace of the plugin, `acme.arena.` for `acme:arena`. Only a name of the attribute registry is used as it is, with its type, and on a metric only one with few values.
- The number of metrics, sets of attributes and open spans is limited. More sets of attributes go into one series with `otel.metric.overflow`.
- A plugin never learns whether telemetry is on or what was left out: a replay would differ. The log says it once.

## Privacy and safety

- Names and UUIDs of players are personal data. They are on logs and spans, never on metrics.
- Every string of an exported span or log record passes the redaction module, as the console does. `log.player-addresses` holds for OTLP too.
- URLs are exported without credentials and query values.
- Telemetry goes where the admin sends it and nowhere else. Orewyn never reports to its authors.

## Before you add telemetry

1. Which question does it answer, and who asks it?
2. Is it already there under another name? Look in the registry.
3. Do the semantic conventions name it?
4. How often does it happen on a busy instance, and what does it cost when it is off?
5. Can an outsider make it grow: lines, series or spans?
6. Is a value secret or personal?

## What holds the rules

| Rule | Check |
|---|---|
| Every span, and every field of a log line or span, is in the registry | `cargo xtask check`, step "coding standards" |
| The reference lists what the code has | `cargo xtask docs --check` |
| Names have the right form, units are UCUM base units, no metric has an attribute that is not marked for metrics | the tests of `orewyn::telemetry` |
| Metrics, traces and OTLP are off by default | `crates/orewyn/tests/it/config/secure_defaults.rs` |
| Levels, constant messages, what deserves a span | review |
