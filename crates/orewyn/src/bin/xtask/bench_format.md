# Benchmark files

Files under `bench/`, read by `orewyn-bench` ([guide](../guides/benchmarks.md)). Unknown keys are errors. Every file has `format = 1`.

## Scenario (`bench/scenarios/*.toml`)

| Key | Meaning |
|---|---|
| `id`, `stressor`, `unit` | The ID such as `core:connections`, what is stressed, what one unit is |
| `seed` | Seed of every schedule |
| `speedup` | Sizes are worker counts (0 is all cores) and the result is the speedup of each step of the tick, not growth curves (default false) |
| `sizes`, `gate-sizes` | Sizes of a full run and of a gate run |
| `units-per-size` | Units of the stressor for each size (default 1) |
| `per-tick` | Size is a rate: counters are divided by the ticks of the run |
| `warmup-ticks`, `ticks`, `repeats` | Ticks before the measured window, ticks in it, runs of each size |
| `gate-warmup-ticks`, `gate-ticks`, `gate-repeats` | The same for a gate run, when shorter |
| `[instance]` | `config` (an instance config), `inspector` (event inspector on), `worlds` (count of extra worlds `bench:w0`...), `[[instance.plugins]]` |
| `[[instance.plugins]]` | `package` (cargo package), `id` (`{i}` is the copy's index), `copies`, `manifest` (after `id`, `version`, `kind`), `config` (lines for the plugin's config table; `{worlds}` is the list of worlds). With no `manifest`, the package's built-in manifests are used. |
| `[[group]]` | `count`, `arrive`, `behaviour`, `burst` |
| `[[console]]` | Commands typed over RCON while the players play, in the order of `at`: `at` (tick), `run` (the command; `{i}` is the index of the copy, `{col}` and `{row}` lay the copies out 32 to a row), `times` (copies, default 1). A player of group `g`, index `i`, is named `b{g}p{i}c0`. |

`count`, `copies`, `worlds`, `times` and `burst` are a number or an expression of `size`: integers, `size`, `+` and `*`. `arrive` is `{ pattern = "at-once" }`, `{ pattern = "ramp", over-ticks = N }` or `{ pattern = "seeded-jitter", window-ticks = N }`.

## Behaviour (`bench/behaviours/*.toml`)

`id` and `steps`, a list of `{ at = tick, do = step, ... }`. Steps: `join`, `leave`, `ping` (status and ping on a new connection), `wait` (`ticks`), `send` (`packet`, `every`, `until`, `burst`; packets: `client-tick-end`, `move-pos`, `move-pos-rot`, `move-rot`, `stale-keep-alive`), `move` (`every`, `until`) and `repeat` (start again `at` ticks after the cycle began; at least 1).

## Expected curves (`bench/curves.toml`)

`[margins]` with `counter` (packets and bytes), `allocation`, `time` and `memory`, in percent. `[scenario."id"]` with `default` (the class no metric may exceed: `constant`, `linear` or `quadratic`), optional `margins`, and a class for single metrics.

## Metrics

`tick-median-ms`, `tick-p99-ms`, `cpu-ms-per-tick`, `peak-rss-kib`, `packets-in`, `packets-out`, `bytes-in`, `bytes-out`, `allocs`, `alloc-bytes` (gated), and `join-latency-ms`, `status-latency-ms` (reported by the swarm, not gated).
