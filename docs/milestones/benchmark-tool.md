# Milestone: benchmark tool

This is the prompt for the benchmark tool milestone. It follows the roadmap entry "Custom benchmark tool: simulated players built on the platform's own protocol codecs (client direction), scripted behaviour patterns, swarms of many players. Growth-curve regression gate. Deterministic replay." The roadmap said "in CI"; the owner replaced GitHub CI with commit checks ([ADR-0013](../adr/ADR-0013-pre-commit-checks-instead-of-ci.md)), so the gate runs in `cargo xtask check`.

Status: approved. The owner approved the crate layout and delegated the open questions; the answers are at the end.

---

You are a senior Rust engineer. You build the benchmark tool milestone of orewyn, on top of the event pipeline milestone. Read `AGENTS.md`, `docs/design/` (above all [performance](../design/performance.md) and [testing](../design/testing.md)) and the earlier milestone prompts first. Their rules, checks and principles still apply. This prompt adds to them and does not repeat them.

Goal: a developer runs one command and learns how the cost of each stressor grows with its size. A swarm of simulated players drives a real instance over the real protocol. A commit that makes a growth curve worse, or raises a unit cost past its margin, fails `cargo xtask check`. A failed integration test saves a replay, and the replay gives the same result each time it runs.

Project context:

- The earlier milestones are done: a vanilla client joins a void world and stays; WebAssembly plugins run at instance and world scope; events go through decide, resolve, apply and react; the status ping is the first event.
- `orewyn-testclient` is a client on the generated codecs, in the client direction. It is the base of the tool ([its README](../../crates/orewyn/src/tools/testclient/README.md)).
- There are no chunks, blocks, entities or movement yet. The tool measures the stressors that exist now, and later milestones add scenarios for theirs.
- Region scope and parallel ticks belong to the parallel regions milestone, metrics endpoints to the operations milestone, and the proxy to the proxy milestone.

## Scope

In scope:

- The benchmark tool: scenarios, scripted behaviours, swarms, measurement, growth-curve fits and reports.
- The growth-curve regression gate in `cargo xtask check`.
- A scenario for each stressor that exists after the event pipeline milestone (see Scenarios).
- Codec checks under load: every packet the swarm receives decodes, and can encode again to the same bytes.
- Deterministic replay: the kernel records its inputs, a replay runs them again with no network, and the outputs match.
- A failed integration test saves a replay.
- A swarm API that integration tests use for tests with many players.

Out of scope:

- Scenarios for chunks, entities, movement, redstone and world generation. Each later milestone adds the scenario for its stressor.
- CPU-core scaling scenarios (the parallel regions milestone adds them with parallel ticks).
- Proxy measurements (the proxy milestone).
- A metrics endpoint, dashboards or a time-series store (the operations milestone).
- Comparison runs against Paper or vanilla. The tool can connect to any address, but the gate and the reports cover orewyn only.
- Online-mode logins in swarms. Simulated players log in offline.
- Bedrock and other Java versions.
- GitHub CI. The gate runs on the developer's machine.

## Crates and layout

Layout (the owner approved it on 2026-12-20; record it in an ADR):

| Path | Purpose | Must not depend on |
|---|---|---|
| `crates/orewyn/src/tools/bench` | Library and binary: scenarios, behaviours, swarm, measurement, curve fits, gate, reports | `orewyn-protocol`, `orewyn-edge`, `orewyn-kernel`, `orewyn-host`, `orewyn` |
| `crates/orewyn/src/tools/testclient` | Grows: neutral methods for the behaviours (join, leave, ping, move, send raw) and the codec check | as now |
| `crates/orewyn/src/kernel` | Grows: the `replay` module (input log, recorder, headless runner) | as now |
| `bench/scenarios/` | One TOML file for each scenario | |
| `bench/behaviours/` | Named behaviours, one TOML file each | |
| `bench/curves.toml` | The expected growth class of each scenario and metric. Committed, reviewed like code. | |

- `orewyn-bench` drives an instance as a black box over the protocol. It knows Java packets only through `orewyn-testclient`, so ADR-0005 holds: `orewyn-bench` does not depend on `orewyn-protocol`. Add this to the dependency check.
- Measured numbers depend on the machine, so they are not committed. They go to `target/orewyn-bench/`.

## Scenarios

A scenario is one stressor, run at several sizes. Its file says what the instance runs, which simulated players join, what they do and what to measure.

```toml
id       = "core:connections"
stressor = "players"
seed     = 1
sizes      = [16, 32, 64, 128, 256, 512, 1024]
gate-sizes = [8, 16, 32, 64]
warmup-ticks = 100
ticks        = 400
repeats      = 3

[instance]
config  = "bench/instances/void.toml"
plugins = []

[[group]]
count     = "size"
arrive    = { pattern = "ramp", over-ticks = 40 }
behaviour = "idle"
```

- `count` is a number or an expression of `size` (`"size"`, `"size * 2"`). Keep the expression grammar to `size`, integers, `+` and `*`.
- Arrival patterns: `at-once`, `ramp` over a number of ticks, `seeded-jitter` within a window. Seeded only; no wall-clock randomness.
- A scenario can name plugin packages (test plugins or the example plugins) and the instance config. "Each plugin in isolation" is a scenario that loads one plugin.
- The file format is versioned (`format = 1`) and has a reference page from `cargo xtask docs`.

Scenarios for this milestone, each against the void world:

| Scenario | Stressor | Size means | Expected growth |
|---|---|---|---|
| `core:connections` | Players connected | Idle players in play, keep-alives only | Linear |
| `core:login-churn` | Joins and leaves | Players that join, stay 20 ticks, leave, repeat | Linear |
| `core:status` | Status requests | Status pings per tick | Linear, until the queue is full (report the size where it fills) |
| `core:inbound-packets` | Packets | Serverbound packets per tick, spread over 32 players | Linear |
| `core:events` | Events × handlers | Status events per tick, with 8 subscribed test plugins | Linear |
| `core:handlers` | Handlers | Subscribed test plugins, at 8 status events per tick | Linear |
| `core:plugin-calls` | Plugins | Test plugins with one query and an empty handler, 32 players | Linear |
| `core:query-rows` | Rows in a query | Players, with one test plugin that reads `host:player/profile` | Linear |
| `core:worlds` | Worlds | Worlds with one world-scope test plugin each (no status subscription: the event pipeline milestone refuses it at world scope) | Linear |
| `core:contract-calls` | Contract calls | Calls per tick from one test plugin to a world-scope provider, routed by handle | Linear |
| `core:bus-messages` | Bus messages | Messages per tick on `host:bus` between copies in 8 worlds, up to the per-copy limit | Linear |
| `core:decisions` | Decisions on one field | Test plugins that each set `online` by Modify on every status event | Linear |
| `core:login-events` | Login checks | Logins per tick, with 8 test plugins that decide on `orewyn:player/login` | Linear |
| `example:status` | One plugin in isolation | Status pings per tick to the example status plugin | Linear |

Run every scenario with the event inspector of the event pipeline milestone off, and `core:events` once more with it on, to report its overhead. If a stressor from the instance plugins, world plugins or event pipeline milestones is missing here, add a scenario for it and say so in the report.

## Behaviours

A behaviour is a script of steps on the simulated player's clock. The clock counts ticks of 50 ms from the start of the run.

```toml
id = "churn"
steps = [
  { at = 0,  do = "join" },
  { at = 20, do = "leave" },
  { at = 21, do = "repeat" },
]
```

Steps for this milestone:

| Step | Effect |
|---|---|
| `join` | Connect, log in offline, configure, join, answer keep-alives from then on |
| `leave` | Send nothing more and close the connection |
| `ping` | A status request and ping on a new connection |
| `wait` | Do nothing for a number of ticks |
| `send` | Send a named serverbound packet with seeded field values, `every` N ticks, `until` a tick |
| `move` | A seeded random walk: one position packet each tick. The instance ignores it until the movement milestone, but decodes it. |
| `repeat` | Start the steps again |

Rules:

- The schedule of every simulated player is a pure function of the scenario, the seed, the size and the player's index. Use a small seeded generator (SplitMix64 or similar), one stream for each player. Print the schedule's hash in the report, so two runs can show that they sent the same schedule.
- The instance's answers arrive when the network delivers them. The schedule does not wait for them, except `join`, which ends when the player is in play.
- Built-in behaviours: `idle`, `churn`, `pinger`, `walker`, `chatty-packets`. Each is a file in `bench/behaviours/`.
- `ponytail:` steps are a fixed list, not a scripting language. Add steps when a milestone needs them (block breaking in the breaking and placing milestone, chat in the chat and commands milestone).

## Swarm

- One async task for each simulated player, on one Tokio runtime with a worker for each core. A failure of one player ends that player only, and the report counts it.
- Each player decodes every packet it receives with the generated codecs. A decode failure is a failed run with the packet, the state and the bytes in the report. With `--verify-codecs` (on in the gate), each player also encodes each received packet again and compares the bytes, as the capture test does.
- Schedule slip: the swarm records how late each step runs against its tick. If the median slip passes 5 ms or the 99th percentile passes 25 ms, the run is invalid (the swarm, not the instance, is the bottleneck). An invalid run is reported as invalid, never as a pass or a fail.
- The swarm raises its own open-file limit where the platform permits, and fails fast with a clear message when the size needs more than the limit.
- The instance config for benchmarks raises the connection limits (total and per address), because every simulated player comes from 127.0.0.1.

Swarm API for tests: `Swarm::run(addr, &Scenario, size)` returns what the players observed: how many reached play, how many were disconnected and why, status responses, decode failures. The flood test of the instance plugins milestone and any test with more than a few players move to it. Single-client tests keep `TestClient`.

## Measurement

The instance runs as a child process: the real `orewyn` binary, built with the `bench` profile, with a generated config on a free port. Thus the CPU and memory of the swarm do not count as the instance's.

Metrics for each run:

| Metric | Kind | Source |
|---|---|---|
| Milliseconds per tick: median, 99th percentile | Time | The instance's tick loop |
| CPU time of the instance | Time | The operating system, for the child process |
| Peak resident memory of the instance | Memory | The operating system, for the child process |
| Packets and bytes, in and out | Counter | The instance (`metrics` feature) |
| Allocations and allocated bytes per tick | Counter | A counting allocator in the instance (`metrics` feature) |
| Join latency, status latency, keep-alive round trip | Time | The swarm |

- `orewyn --metrics-out <file>` writes one JSON line each second: tick durations since the last line, counters, and the tick number. `ponytail:` a file, not an endpoint; the operations milestone adds the metrics endpoint and this flag reads from it.
- Tick timing is always on; it costs one clock read for each tick. Counters and the counting allocator compile in only with the `metrics` cargo feature. They use counters local to each task or thread, flushed once a second, not shared atomics on hot paths.
- Measure only the window after `warmup-ticks`. Stop the instance gracefully at the end, and check it exits cleanly.
- Choose crates for process CPU and memory (for example `sysinfo`) and for the counting allocator (for example `stats_alloc`) with the dependency rules of [ADR-0008](../adr/ADR-0008-dependencies.md). No `unsafe` in orewyn code: the allocator crate holds it.

## Growth curves

For each scenario and metric, the tool fits a growth curve over the sizes.

- The cost at a size is the median over the repeats, minus the cost at size 0 (the instance with no load). Use the marginal cost, so that a fixed cost does not hide the curve.
- Fit `log(cost) = a + b · log(size)` by least squares. `b` is the growth exponent. Report `b` and R² for every curve.
- Classes: constant or logarithmic if `b < 0.3`; linear if `0.7 ≤ b ≤ 1.3`; quadratic if `b ≥ 1.7`. Between the bands, report "unclear" and the nearest class.
- The unit cost is the slope of cost against size, in the metric's unit (for example "41 KB per player", "3.2 µs per status ping").
- `bench/curves.toml` holds the expected class for each scenario and metric. A curve in a class above its expected class fails the gate.
- Property tests for the fitter: synthetic constant, logarithmic, linear and quadratic data, with seeded noise of ±10%, classify correctly.

## The gate

`cargo xtask check` gets a new step, `bench gate`, after the tests. `--fast` skips it, as it skips the tests. `cargo xtask bench` runs the full sizes by hand.

The gate fails when:

1. A curve's class is above its expected class in `bench/curves.toml`, in two of three repeats of the fit. This check needs no baseline, so it works on any machine.
2. A counter's unit cost (packets, bytes, allocations for each unit of the stressor) rises more than 2% over the baseline. Counters are close to deterministic, so the margin can be tight.
3. A time or memory unit cost rises more than 15% over the baseline from the same machine.
4. A simulated player fails to decode or re-encode a packet.

Baselines:

- A baseline is a file in `target/orewyn-bench/baselines/`, keyed by a machine fingerprint (CPU model, core count, memory, operating system). It is not committed.
- With no baseline for the machine, the gate checks only rules 1 and 4, and says that it has no baseline.
- `cargo xtask bench --accept` writes the baseline from a full run, with the commit it ran on. The gate never updates the baseline by itself, so small rises cannot add up unseen.
- Margins are set in `bench/curves.toml`, for each metric kind, with a per-scenario override.

Time budget: the gate takes at most 90 seconds on the owner's machine, excluding the build. Use `gate-sizes` and short `ticks` to fit the budget. Report the real time.

## Deterministic replay

The same inputs give the same results. Network timing is not deterministic, so the replay boundary is the kernel's input: what the edge hands to the kernel in each tick.

Recording:

- The kernel records, for each tick, every input it drains, in order: joins with the profile, leaves, events from the edge with their neutral inputs, and serverbound inputs that reach the kernel.
- It records the result of every host import whose result does not follow from the inputs (wall-clock reads, if any remain). The design already requires this for immediate contract calls; record those too when they exist.
- Each tick ends with a digest of the kernel's outputs to the edge (status answers, messages to players). Use a stable hash with a fixed algorithm, not `std`'s `DefaultHasher`.
- The header holds the orewyn version, the protocol version, a digest of the config and a digest of each plugin package.
- File format: a small format of orewyn's own, versioned (`OREWRPL1`), like the capture format of [ADR-0020](../adr/ADR-0020-capture-vanilla-server-traffic.md). Write it in a bounded buffer; a full buffer drops the recording with a log line, never a tick.
- Recording is off by default. `[replay] record = true` in the config, or `--record <file>`, turns it on.

Replay:

- `cargo xtask replay <file>` runs the kernel and the same plugin packages with no network and no tick pacing. It feeds each tick's inputs and compares each tick's output digest.
- On a difference, it stops and reports the first tick that differs, the expected and actual outputs of that tick (with `--full`, the recording keeps full outputs, not only digests), and the plugins called in that tick.
- A replay refuses to run against other plugin packages or another config, and names what differs.

Failed tests:

- The integration test harness starts each instance with recording on, in memory. When a test fails, it writes the recording to `target/replays/<test name>.orewynrpl` and prints the path and the replay command.

Determinism rules to enforce by check, not by text:

- In `orewyn-kernel` and `orewyn-host`, clippy's `disallowed-methods` forbids `Instant::now`, `SystemTime::now` and unseeded random number generators outside one clock module, and `disallowed-types` forbids iteration-order-dependent hash maps in code that produces output. An allow needs a comment with the reason, as for any lint.

## Testing

Integration tests (they assert what a client, an admin or a developer observes):

- Swarm: 64 idle players join and stay connected for 200 ticks; all 64 reach play.
- Churn: players join and leave for 400 ticks; no player is refused, and the instance's player count returns to 0.
- Codec check under load: a swarm of 32 players with `--verify-codecs` finishes with no decode or re-encode failures.
- Schedule: two runs of one scenario with one seed print the same schedule hash; another seed prints another.
- Gate, failing: a test plugin that does quadratic work in its handler, measured by `core:query-rows`, fails the curve check and the report names the scenario, the metric and the exponent.
- Gate, counters: an instance built with a test-only setting that sends each status answer twice fails the counter check against a baseline from the normal build.
- Gate, invalid run: a swarm limited to one worker thread with a large size reports the run as invalid, not as a failure.
- No baseline: the gate passes on curve checks alone and says that it has no baseline.
- Replay: record a run with joins, leaves, status events and plugin decisions; the replay matches every tick.
- Replay divergence: change a test plugin's answer between record and replay (another package); the replay refuses, naming the package. With a setting that makes a test plugin depend on a value not in the inputs, the replay reports the first tick that differs.
- Failed test: a test that is made to fail writes a replay file, and the replay of that file shows the same outputs.

Property tests:

- Curve fitting classifies synthetic curves correctly (see Growth curves).
- Schedules are a pure function of scenario, seed, size and index.
- Recording then replaying random input sequences against the test plugins gives the same digests, twice.
- The scenario and behaviour files round-trip through their parser.

Fuzz tests:

- The replay file reader and the scenario parser. No panic.

## Docs and decisions

- `docs/design/performance.md`: the tool, the scenarios, the gate. Replace each estimated unit cost that this milestone measures with the measured value and the machine it ran on.
- `docs/design/testing.md`: the swarm API, replays of failed tests.
- A guide in `docs/guides/benchmarks.md`: run the gate and the full suite, read a report, write a scenario and a behaviour, accept a baseline, replay a failed test.
- The scenario format and the `[replay]` config keys appear in `docs/reference/` through `cargo xtask docs`.
- ADRs, at least: the crate layout; the instance as a child process; the scenario and behaviour format; curve fitting and classes; baselines on the machine, not in git; the gate in the commit checks (it amends ADR-0013); the replay boundary at the kernel's input; the replay file format; the stable hash; the counting allocator and the `metrics` feature.
- A README for `orewyn-bench`. Update the READMEs of `orewyn-testclient` and `orewyn-kernel`, and the project map in `AGENTS.md`.

## Acceptance criteria

This milestone is done when all of these are true:

- [ ] `cargo xtask check` passes, with the bench gate and the new dependency check.
- [ ] `cargo run -p orewyn-bench -- run core:connections` prints a growth curve with its class, exponent, R² and unit cost.
- [ ] Every scenario in the table above exists and its curve is in its expected class.
- [ ] Behaviours are scripted in TOML, and a run's schedule depends only on the scenario, the seed and the size.
- [ ] A swarm of at least 1,000 simulated players runs on the owner's machine with no invalid run.
- [ ] Every packet the swarm receives decodes, and re-encodes to the same bytes in the gate.
- [ ] The gate fails on a worse curve, on a counter rise over its margin and on a codec failure, and the integration tests prove each.
- [ ] Baselines stay on the machine and change only with `--accept`.
- [ ] A recorded run replays with the same output digest in every tick; a difference names the first tick.
- [ ] A failed integration test saves a replay that reproduces its outputs.
- [ ] Only `orewyn-protocol`, `orewyn-edge` and `orewyn-testclient` know Java packet types; the check proves that `orewyn-bench` does not.
- [ ] Docs, guides, reference and ADRs are updated as listed.
- [ ] The report lists the measured curves and unit costs of every scenario.

## How to work and report

Work in this order. Make each step work end to end before the next. Push each step to `main` as conventional commits; each commit passes `cargo xtask check`.

1. ADRs for the layout. The empty `orewyn-bench` crate with its README and the dependency check.
2. Test client methods for the behaviours. Scenario and behaviour files, the parser and the schedule, with property tests.
3. The swarm against an in-process instance. The swarm API, and the flood test of the instance plugins milestone on it.
4. The child-process runner, `--metrics-out`, the `metrics` feature and the counting allocator.
5. Curve fitting, classes and the report. The core scenarios.
6. The gate in `cargo xtask check`, baselines and `--accept`. The gate tests.
7. Replay: recording in the kernel, the file format, `cargo xtask replay`, the clippy rules.
8. Replays of failed tests. The rest of the tests, fuzz targets, docs.

Ask before you change the scope, the acceptance criteria, the crate layout above, the gate rules or the replay boundary. If ponytail challenges a requirement, record the challenge in the report and keep the requirement.

At the end, report: what works with test results; each acceptance criterion done or not; each change from this prompt with its reason; problems, failed approaches and open questions; every scenario's curve, exponent and unit cost, with the machine; the gate's real time.

## Answers to the open questions

The owner delegated these on 2026-12-20. Each answer is the option the plan recommended.

1. Crate layout: approved by the owner on 2026-12-20: `orewyn-bench` and the `bench/` directory.
2. Gate cost: the gate runs in every full `cargo xtask check`, after the tests, within 90 seconds on the owner's machine excluding the build. `--fast` skips it. If the budget cannot be met, stop and report the measured time with options; do not move the gate out of the check on your own.
3. Time margins: time and memory unit costs fail the gate at a 15% rise over the baseline from the same machine. With no baseline, only the curve and codec checks run. The baseline changes only with `--accept`.
4. The `metrics` feature: accepted. Counters are local to each task or thread and the counting allocator is a thin wrapper, so the difference from the release binary is small. Record the measured overhead of the feature (one `core:connections` run with and without it) in the report.
5. Replay boundary: the replay covers the kernel and plugins, from the kernel's input. Network and edge problems reproduce through the swarm's seeded schedule. This is enough for this milestone.
6. Stressors from the world plugins and event pipeline milestones: checked against their prompts. The table now has scenarios for routed contract calls, the message bus, decisions on one field and login checks, and runs with the event inspector off.
