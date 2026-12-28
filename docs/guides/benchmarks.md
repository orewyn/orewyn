# Benchmarks

This guide is for developers. The benchmark tool `orewyn-bench` runs simulated players against a real instance and reports how the cost of each stressor grows with its size. The design is in [performance](../design/performance.md); the decisions are [ADR-0046](../adr/ADR-0046-the-orewyn-bench-crate-layout.md) to [ADR-0055](../adr/ADR-0055-metrics-feature-and-counting-allocator.md). The file formats are in [the reference](../reference/bench.md).

## Run the gate

```
cargo xtask plugins          # once, and after a change to a test plugin
cargo xtask bench --gate
```

The gate is run by hand. No check, hook or merge runs it, so performance never makes main red ([ADR-0208](../adr/ADR-0208-performance-does-not-block-merges.md)). Run it after a change to a hot path, and before you claim a change is faster or no slower. The gate takes about 85 to 115 seconds on a 4-core machine, without the first build (which takes minutes). It measures a build of its own, the Cargo profile `gate`: optimised like a release, but without link-time optimisation, because linking a release took longer than the measurement ([ADR-0191](../adr/ADR-0191-the-gate-measures-a-lighter-build.md)). Its times are about 10 to 20% above those of a release; its counters are the same. For numbers of the shipped binary, run the full suite. The gate fails when:

1. a curve is in a class above its expected class in `bench/curves.toml` (two of three repeats; a failure of a first run is confirmed with three; an exponent between two bands votes for the lower class, because the short windows of the gate make time fits noisy, and the exact counters catch real growth);
2. a packet or byte unit cost is over 2% above the baseline;
3. a time or memory unit cost is over 200% above the baseline, or an allocation count over 25% (the margins are in `bench/curves.toml`; short windows on a shared machine are noisy, and a rise must also move the total at the largest size by more than a floor);
4. a simulated player receives a packet that does not decode, or does not encode again to the same bytes.

A run in which the swarm is the bottleneck (median schedule slip over 5 ms, or 99th percentile over 25 ms) is reported as invalid. The gate then has no verdict and exits with status 2: close other programs and run it again. A run in which the instance trapped a plugin is invalid too: a trapped call does no work, so the run looks cheaper than it is. A call traps when it passes `plugin-limits.hard-deadline-ms`, which is wall-clock time, so a busy machine can trap a heavy plugin.

## Baselines

A baseline holds the unit costs of this machine. It is in `target/orewyn-bench/baselines/`, named by a fingerprint of the CPU, core count, memory and operating system, and is never committed. Without one, the gate checks only rules 1 and 4 and says so.

```
cargo xtask bench --accept   # every scenario at full sizes, then at gate sizes on the gate's build; writes the baseline
```

Only `--accept` writes a baseline, so small rises cannot add up unseen. Accept after a change that you reviewed and meant. The gate compares with the gate-size section of the baseline, because unit costs of short runs at small sizes are not those of long runs at large sizes.

## Run the full suite and read a report

```
cargo xtask bench                                  # all scenarios, full sizes
cargo run --profile bench -p orewyn -- run core:connections [--sizes 16,32] [--repeats 1] [--gate]
```

Each table has one row for each metric: the class of the growth curve (constant or logarithmic, linear, quadratic, or "unclear" with the nearest class), the exponent `b` of `log(cost) = a + b·log(size)`, R², and the unit cost. The cost at a size is the median over the repeats minus the cost at size 0 (the instance with the load of the scenario's fixed groups), so a fixed cost does not hide a curve. Counters of a scenario with `per-tick = true` are per tick. JSON with every run is in `target/orewyn-bench/reports/`. The hash of each size's schedule is printed: two runs with equal hashes sent the same schedule.

## Run a benchmark on GitHub

**Actions, Benchmark, Run workflow** runs one on a runner of GitHub: a scenario, all of them, the gate or the comparison with vanilla, on the branch that you pick. Tick *Short runs* for the sizes of the gate. From a terminal:

```sh
gh workflow run benchmark.yml --ref <branch> -f scenario=world:pen -f short=true
```

The page of the run shows the table, and the JSON is in its artifact `reports` for 30 days. A run can take six hours at most, so use short runs with *all scenarios*. Runners share their hardware and differ from run to run: trust the class of a curve and the counters, and measure small changes in time on a machine of your own. There is no baseline on a runner, so the gate checks only its rules 1 and 4.

## Compare with the vanilla server

```
cargo xtask extract-data                 # once; needs Java 25+ and network
cargo xtask compare --accept-eula        # pass --java <path> or set JAVA if `java` is older
```

`--accept-eula` accepts the [Minecraft EULA](https://aka.ms/MinecraftEULA) for the local servers of the run. Each round starts vanilla, then orewyn, and both do the same things: start on an empty world, take one player who waits for the view, let that player fly 512 blocks into new terrain, take eight more players, idle, stop and start again. Three rounds take about 15 minutes on 4 cores. Close other programs: the run does not detect a busy machine.

| Metric | What it is |
|---|---|
| `cold-start-s`, `warm-start-s` | Process start to the first status answer, on an empty and on a saved world |
| `first-view-s` | Join until every chunk within view distance minus 2 has arrived |
| `full-view-s` | Join until the last chunk of the view has arrived |
| `flight-s` | Take-off until the chunks around the destination have arrived |
| `view-cpu-ms-per-chunk`, `flight-cpu-ms-per-chunk` | CPU time of the whole process for each chunk the player received |
| `warm-join-s` | Median time for a later player to get the chunks of a made world |
| `idle-cpu-ms-per-s`, `tick-p50-ms`, `tick-p99-ms` | Nine players standing still for 10 seconds. Vanilla's ticks come from `tick query` |
| `peak-rss-mib` | The largest resident memory of the process |
| `view-chunks`, `flight-chunks` | Chunks received; not compared, because the two sides send different shapes |

A ratio is vanilla's median divided by orewyn's, so above 1 orewyn is better. `bench/compare.toml` holds the target, the stretch and the floors; raise a floor when orewyn gets faster. The samples are in `target/orewyn-bench/reports/compare.json`. Options: `--rounds`, `--view-distance`, `--players`, `--flight-ticks`, `--heap`, `--server-cores`, `--player-cores`, `--no-pin`, `--require-target`. The comparison is not part of `cargo xtask check` ([ADR-0141](../adr/ADR-0141-comparing-with-the-vanilla-server.md)).

## Survival and mob scenarios

Both use the `[[console]]` entries of a scenario: commands that the runner types over RCON at a tick of the run, with `{i}`, `{col}` and `{row}` for the index of each of `times` copies. The runner turns RCON on, on loopback, only for such a scenario. Read the tick time against the metric `mobs`, the median number of living mobs in the measured window.

| Scenario | Stressor |
|---|---|
| `world:survival` | Players 1000 blocks apart on `orewyn:flat` in survival on hard, hovering at y = 100 with resistance, so the spawn cycle, mob AI and block ticks run in one area for each player. Needs `cargo xtask extract-data`. |
| `world:pen` | `size` cows in a fenced pen on the flat world with the spawn cycle and cramming off: the cost of one mob. |

## Speedup per core

`core:cores` runs one load on 1, 2, 4 and all cores (`tick.workers`): eight flat survival worlds with two players and 100 cows each, and ten plugins of which two are heavy. It prints the time of each step of a tick on one worker, how many times faster it is on each other count, and the share that stays on one thread on the most workers ([ADR-0579](../adr/ADR-0579-speedup-per-core-is-measured-per-step.md)). The row `systems` is the tick calls of the plugins and `events` their event handlers. It needs `cargo xtask extract-data` and `cargo xtask plugins`, takes about 20 minutes and, like every benchmark, blocks no merge.

```sh
cargo run --profile bench -p orewyn --features bench,metrics --bin orewyn-bench -- run core:cores
```

## Write a scenario and a behaviour

A scenario is one TOML file in `bench/scenarios/`; a behaviour is one in `bench/behaviours/`. Copy a neighbour. Then add the scenario to `bench/curves.toml` (a test checks that every scenario without `speedup` has an entry) and to the list in `.github/workflows/benchmark.yml` (a test checks that too). A behaviour is a list of steps on the player's clock (ticks of 50 ms): `join`, `leave`, `ping`, `wait`, `send`, `move`, `repeat`. The schedule is a pure function of scenario, seed, size and player index. Plugins of a scenario are test packages: the test plugin `orewyn-test-behaviors` does what its ID says (`test:bench/modify-N`, `rows-N`, `quadratic-N`, `empty-N`, `login-N`); build packages with `cargo xtask plugins`. Each run starts with the plugin cache off, so every size compiles its plugins and the baseline is like the others.

Choose `gate-sizes` so that the stressor is at work in most ticks at every size. The tick metrics are medians: when fewer than half the ticks hold the stressor, the median tick measures how close the busy share is to a half, and the curve looks steeper than it is and changes class from run to run. `core:login-events` had this at 2, 4 and 8 players of `churn`, which logs in once in 21 ticks; its gate sizes are 16, 32 and 64.

## Use the swarm in a test

```rust
let seen = orewyn::tools::bench::Swarm::run(instance.local_addr(), &scenario, 64).await?;
assert_eq!(seen.reached_play, 64);
```

`Observed` has what the players saw: how many reached play, were disconnected and why, status answers, decode failures and the slip. `Swarm::new().verify_codecs(true).run_with(addr, &scenario, &behaviours, size)` also checks every packet. Tests with one client keep `TestClient`.

## Region scenarios

The behaviours `spread-walker` and `drifter` use `spread` in the `move` step: the player at index `i` walks around `x = i * spread` blocks, so with a spread of 1000 each player is in a region of its own, and with 700 neighbours' regions keep merging and splitting. A scenario sets `instance.extra` for tables such as `[tick] workers = 4`.

| Scenario | Stressor |
|---|---|
| `core:walkers` | Players who walk, one position packet each tick and no plugin: the cost of a wake-up and a read for each packet, and of the moves that players in view of each other are sent. |
| `core:active-sections-clustered`, `-spread` | The cost of finding the active sections as players grow. |

## World scenarios

`world:explore` and `world:join-burst` use `bench/instances/flat.toml` and `test:flat` (`cargo xtask plugins` builds it). The behaviour `flyer` uses the `fly` option of the `move` step: each move goes that many blocks further along x, in the lane at `z = index * spread`, so players with a spread of 64 or more never share a chunk. The scenario puts the world in `instance.extra`, because the runner adds the port to the end of the instance file. The numbers are in [performance](../design/performance.md#worlds).

`world:block-edit`, `world:fluid-flood` and `world:furnaces` use `test:flat` and `test:flood`. A scenario gives a plugin its settings with `settings` in `[[instance.plugins]]`, and the runner writes them into the `config.toml` of the plugin's folder. In `world:block-edit`, `test:flood` places glowstone and takes it away on every other tick (settings `sources`, `apart`, `period` and `light`), so its size is the number of blocks that change in a tick. In `world:fluid-flood` it pours that many water sources; the scenario sets `regions.simulation-distance-chunks = 4`, so that every source is in a chunk that ticks. In `world:furnaces` the setting `furnaces` makes that many furnaces smelt at once. `core:inventory-click` sends left clicks on each player's own inventory, so its size is the number of clicks in a tick.

`world:template-copies` sets `instance.template-chunks = 1024`: the runner writes a flat Anvil template of that many chunks into the run folder and declares it as `test:arena`. Its stressor is the copies, one player each, with the setting `bench` of `test:templates`. The numbers are in [performance](../design/performance.md#temporary-worlds-from-templates).

## Time until a change shows

`orewyn-bench reaction <address> [--digs n]` needs a running instance in offline mode with a creative world with solid ground and `spawn-protection = 0`. It joins two players, breaks blocks with one and prints the median and the 95th percentile of the time until the other sees them gone.
