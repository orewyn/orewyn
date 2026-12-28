# Testing

## Design (TDD)

The test suite is a testing diamond: most tests are integration tests. Tests assert behaviour, not values ([ADR-0010](../adr/ADR-0010-testing-diamond.md)).

| Level | Amount | Scope |
|---|---|---|
| Unit | Few | Pure logic with many cases: codecs, merge rules, palettes |
| Integration | Most | A real core with real plugins in one process. Simulated players from the benchmark tool connect through the real protocol. |
| End-to-end | Few | Example clusters. A cluster with a proxy. |

Rules:

- Assert what a player or a plugin can observe: a block in the world, an item in an inventory, a mob that attacks, an event result. Do not assert internal state, intermediate values or call order.
- Example: assert "the zombie moves to the nearest player and attacks it". Do not assert "the zombie velocity is 0.23 after tick 5".
- An exact value is asserted only when a player observes that value. Examples: the damage a player takes, the blocks that world generation makes.
- Tests use only public interfaces: the protocol, contracts and events. Thus a refactor does not break a test.
- Property tests check rules that apply to all inputs. Examples: the order of decisions does not change a merge result; a codec round trip gives the same packet.
- Tests are deterministic: fixed seed, fixed tick count. A failed test saves a replay.
- Tier 1 tests are integration tests.
- The SDK test harness (`orewyn::test`) lets each plugin ship its own integration tests. A scenario holds inputs only and the result is an observation log ([ADR-0072](../adr/ADR-0072-the-observation-log.md)). `.keep_players()` saves the default world of a run, so that a plugin can test what it stores on a player ([ADR-0519](../adr/ADR-0519-a-scenario-that-keeps-its-players-saves-its-default-world.md)). The templates are tested by `cargo xtask templates` in the commit checks. Guide: [testing plugins](../guides/sdk/testing.md).

## Where the tests run

GitHub Actions runs the tests of the change for each group of the merge queue ([ADR-0795](../adr/ADR-0795-the-merge-queue-runs-the-tests.md)), and every test once a night ([ADR-0732](../adr/ADR-0732-the-full-suite-runs-nightly.md), [guide](../guides/github-actions.md)). The tests of the change are the whole suite of each changed crate. For `orewyn` they are the tests written in or beside each changed file.

## Kinds of test

- **Layout**: the integration tests of a crate are modules of one test binary, `tests/it/`, and `cargo xtask check` runs them with nextest, one process for each test ([ADR-0189](../adr/ADR-0189-the-check-runs-its-tests-with-nextest.md)). Select some with `cargo test -p <crate> --test it <module>`. A change runs only the tests it wrote ([ADR-0602](../adr/ADR-0602-threads-run-only-the-tests-they-wrote.md)). The instances of the `orewyn` tests tick five times as fast as a real one, and `common::clock::game` runs the ticks of a wait back to back, and fails a test whose ticks are too slow for 20 a second ([ADR-0840](../adr/ADR-0840-the-integration-tests-run-a-faster-clock.md)).
- **Integration tests**: `crates/orewyn/tests/it/`. Each test starts an instance in the same process on a free port and drives it with `orewyn::tools::testclient`.
- **Property tests**: every generated packet round-trips (`decode(encode(p)) == p`). VarInt, VarLong, NBT and text components round-trip.
- **Time**: the game also runs between the waits of a test, so a test does not expect an exact count of what time alone makes, such as smelted items.
- **Capture tests**: traffic recorded from a vanilla server (`cargo xtask capture`) decodes and encodes again to the same bytes. Without a capture, the test prints a note and passes.
- **Fuzz tests**: `fuzz/` has one target per state and direction. They must not panic or allocate above the limits.
- **Swarm tests**: tests with many players use `orewyn::tools::bench::Swarm` (`crates/orewyn/tests/it/swarm.rs`); a swarm of 64 idle players, churn, the codec check under load and the schedule hash are integration tests. Tests of the gate (`tests/it/gate.rs`) start the real binary as the gate does.
- **Replay tests**: `crates/orewyn-kernel/tests/it/replay.rs` has property tests (record, then replay twice: the same inputs and digests; the file reads back what was written; the reader never panics on any bytes). `crates/orewyn/tests/it/replay.rs` records real instances: every digest matches twice; another plugin package or config is refused by name; a plugin that depends on a value that no input holds is found at its first differing tick; a failed test leaves a replay that runs again. `replay/long_queue.rs` sends a player more commands than its queue holds, then blows up a creeper beside a cow, and replays it. `kernel/replay_full_queue.rs` records a player who reads nothing, so that a chunk change does not fit, checks that the whole chunk comes once the queue has room, and replays it. It does the same for the view centre and the forget of a player who is teleported away, and for a view distance and a simulation distance that change, also in a world without chunks (`kernel/replay_full_queue/settings.rs`). Fuzz targets: `replay_file` and `scenario_parse`. The reader of NBT text has `snbt`.
- **Worker tests**: `crates/orewyn/tests/it/replay/mobs_workers.rs` records mobs in two worlds and replays them on 1, 2 and 4 workers; every tick has the same digest. `RegionSettings::share_small_phases` sends the small phases of a test to the workers and makes them finish out of order ([ADR-0617](../adr/ADR-0617-a-test-shares-small-phases-with-the-workers.md)).
- **Failed tests save a replay**: the harness of `orewyn` records each instance in memory and writes `target/replays/<test>.orewynrpl` when the test panics, with the config and the plugin packages ([guide](../guides/replay.md)).
- **Benchmarks**: criterion benchmarks for encode and decode in `crates/orewyn/benches//` (a full chunk packet and the largest generated play packets), and for framing with compression in `crates/orewyn/benches//`. Run them with `cargo bench`; there is no target yet.

Tests that need vanilla data read it from `data/vanilla/`. Run `cargo xtask extract-data` once before them ([ADR-0011](../adr/ADR-0011-vanilla-data-not-committed.md)).
