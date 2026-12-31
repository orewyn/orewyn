# Benchmarks

A part of Orewyn that matters for speed has a criterion benchmark (`cargo bench -p orewyn --bench <name>`). A whole running instance is measured with [gauge](https://github.com/orewyn/gauge). No check or merge depends on either.

## The link between instances

```sh
cargo bench -p orewyn-net --bench link
```

It prints messages a second, CPU time for a message and TLS records for a message, at 64 B and 16 KiB ([numbers](../design/performance.md#the-link-between-instances)). Linux only: it reads the CPU time from `/proc`.

## The steps of a tick

A build with the `metrics` feature keeps the time of each step of a tick. A build without it times nothing.

Run the load benchmark after `cargo xtask plugins`:

```sh
cargo bench -p orewyn --features metrics --bench load
```

It starts with the median tick and the median of each step, for one player who stands still and for 100 who walk. A table comes first, then the same numbers as one line of JSON:

```json
{"load":"1 player who stands still","tick_us":…,"steps_us":{"blocks":…,"blocks.scheduled":…,"prepare":…}}
```

A running instance that was built with the feature writes the same steps with `--metrics-out <file>`: `steps_ns` holds the total of each step since the line before, so divide it by the ticks in `tick_ns`.

How to read the steps:

- A step is a call of the tick, such as `prepare`, `events`, `chunks`, `publish`, `block_flush` or `player_tracking`. The plugin calls are `events` and `systems`. The furnaces are in `block_entities`.
- A name with a dot is a part of the step before the dot: `blocks.scheduled`, `blocks.fluids`, `blocks.random` and `blocks.falling` are inside `blocks`. Do not add a part to its step.
- A step that runs for each world holds the sum over the worlds.
- A median counts 0 for a tick that did not run the step.
- The medians do not add up to the median tick.
