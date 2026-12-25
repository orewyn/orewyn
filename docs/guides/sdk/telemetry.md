# Logs, metrics and traces of a plugin

Preview: this API changes before 0.7.3.

A plugin tells what it does through a logger, a meter and a tracer (`orewyn::telemetry`, permission `host:telemetry/write`). The admin sees it beside the telemetry of the instance, in the same places ([telemetry guide](../telemetry.md)).

```rust
use orewyn::prelude::*;

fn start_round(ctx: &mut Ctx, world: &str, players: u32) {
    let mut span = ctx.tracer().span("round.start", &[("minecraft.world.id", world.into())]);
    ctx.logger().info("a round starts", &[("players", players.into())]);
    ctx.meter().counter("rounds", "{round}").add(1.0, &[("mode", "solo".into())]);
    if players == 0 {
        span.fail("no_players");
    }
} // the span ends here
# let _ = start_round;
```

In the plugin `acme:arena` the log then has, on one line:

```text
level=info target=orewyn::plugin msg="a round starts" plugin.id=acme:arena acme.arena.players=8
```

All three work in every handler, also in one that decides and in a [job](data.md#run-long-work-beside-the-tick). They return no errors, and a plugin cannot see whether metrics or traces are on: write it once and leave it in.

## Which one

| Question | Use |
|---|---|
| What happened, and why? | `ctx.logger()` |
| How much, how often, how fast, over time? | `ctx.meter()` |
| Where did the time of this one operation go? | `ctx.tracer()` |

- A thing that happens often is a counter, not a line for each.
- An operation that can fail is worth all three, under the same name.

## Names

- Lower case words with `.` and `_`, at most 64 characters. The host puts the plugin's ID before them: `rounds` of `acme:arena` is `acme.arena.rounds`.
- An attribute that the instance uses too keeps its name, so that one search finds both: `minecraft.world.id`, `user.id`, `error.type` ([the list](../../reference/telemetry.md)). It must have the type that the list says.
- `plugin.id` is always there. Do not add it.
- A name says what a thing is. What varies is an attribute: `round.start` with a `mode`, not `round.start.solo`.

## Logger

`debug`, `info`, `warn` and `error` take a message and attributes; `log` takes the level too. Keep the message the same each time and put what varies into attributes. `error` means that the admin must act, `warn` that the plugin went on but not as asked.

The line is written at once, and when traces are on it carries the trace of the innermost open span. `ctx.info(text)` and `ctx.warn(text)` (permission `host:log/write`) stay for a plain line: they are written after the call, and lost if it traps.

## Meter

| It is | Use | Example |
|---|---|---|
| A total that only grows | `counter(name, unit).add(n, …)` | `rounds`, `{round}` |
| A level now | `gauge(name, unit).set(n, …)` | `players.waiting`, `{player}` |
| How long or how big each one is | `histogram(name, unit).record(n, …)` | `round.duration`, `s` |

- Units are [UCUM](https://ucum.org/): seconds (`s`), bytes (`By`), or what is counted, in braces. The unit is not in the name: the Prometheus endpoint adds it, and serves `rounds` as `acme_arena_rounds_total`.
- **Every set of attributes is a time series that is kept for as long as the instance runs.** Use values from a small set, such as a mode or a map. Never a player, a position, a message or the ID of a temporary world. The host leaves out attributes of the instance that have many values, such as `user.id`.
- A gauge that several copies of a plugin set at world or region scope has the value that was set last. Add an attribute that tells the copies apart, or count with counters.

A plugin has no clock, so it measures a duration in ticks (`ctx.tick()`), or lets a span measure it.

## Tracer

`span` starts an operation, and it ends when the span is dropped, with `end()`, or with the call. The host measures the time. A span that starts while another is open lies inside it.

- `set(name, value)` adds what was not known at the start.
- `fail("no_map")` marks a failure with a class from a small set. The text of the error goes into the log.
- The span lies in the span of the plugin's call, and that in the tick. **A tick is exported only when it was slow** (`otlp.slow-tick-ms`), so that is when your spans show which part took the time. To see them all while you develop, set it to 0. The span of a job is a trace of its own and always exported.
- An operation of many ticks is not a span. Count it, or log its start and its end.

## Limits

| What | Most |
|---|---|
| Metrics of a plugin | 32 |
| Sets of attributes on them, over all copies | 256; the rest is added up in a series with `otel.metric.overflow` |
| Attributes of a call | 16, a text at most 1,024 bytes |
| Open spans of a call | 32 |

What is above a limit or has a bad name is left out, and the instance log says once which rule it was.

Do not log or record secrets. The instance cleans what it writes to the log and sends to a collector of the secrets that it knows; a metric has no such net.
