# Testing

## Design (TDD)

The test suite is a testing diamond: most tests are integration tests. Tests assert behaviour, not values ([ADR 0011](../adr/0011-testing-diamond.md)).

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
- The SDK test harness (`orewyn::test`, since 0.0.8) lets each plugin ship its own integration tests. A scenario holds inputs only and the result is an observation log ([ADR 0090](../adr/0090-the-observation-log.md)). `.keep_players()` saves the default world of a run, so that a plugin can test what it stores on a player ([ADR i1381](../adr/i1381-a-scenario-that-keeps-its-players-saves-its-default-world.md)). `.at_every_declared_scope()` runs the scenario at instance, world and region scope with forced merges and splits ([ADR 0091](../adr/0091-how-the-harness-forces-regions-merges-and-splits.md)); a plugin that declares a scope it does not keep fails its own test. The templates are tested by `cargo xtask templates` in the commit checks, and the broken example `templates/tests/wrong-scope` must fail with "the declaration is wrong". Guide: [testing plugins](../guides/sdk/testing.md).

## Tests in 0.0.1

- **Layout**: the integration tests of a crate are modules of one test binary, `tests/it/`, and `cargo xtask check` runs them with nextest, one process for each test ([ADR 0282](../adr/0282-the-check-runs-its-tests-with-nextest.md)). Select some with `cargo test -p <crate> --test it <module>`. A change runs only the tests of its own files ([ADR i0479](../adr/i0479-test-only-the-changed-files.md)).
- **Integration tests**: `crates/orewyn/tests/it/`. Each test starts an instance in the same process on a free port and drives it with `orewyn::tools::testclient`.
- **Property tests**: every generated packet round-trips (`decode(encode(p)) == p`). VarInt, VarLong, NBT and text components round-trip.
- **Capture tests**: traffic recorded from a vanilla server (`cargo xtask capture`) decodes and encodes again to the same bytes. Without a capture, the test prints a note and passes.
- **Fuzz tests**: `fuzz/` has one target per state and direction. They must not panic or allocate above the limits.
- **Swarm tests** (0.0.5): tests with many players use `orewyn::tools::bench::Swarm` (`crates/orewyn/tests/it/swarm.rs`); a swarm of 64 idle players, churn, the codec check under load and the schedule hash are integration tests. Tests of the gate (`tests/it/gate.rs`) start the real binary as the gate does.
- **Replay tests** (0.0.5): `crates/orewyn/tests/it/kernel/replay.rs` has property tests (record, then replay twice: the same inputs and digests; the file reads back what was written; the reader never panics on any bytes). `crates/orewyn/tests/it/replay.rs` records real instances: every digest matches twice; another plugin package or config is refused by name; a plugin that depends on a value that no input holds is found at its first differing tick; a failed test leaves a replay that runs again. Fuzz targets: `replay_file` and `scenario_parse`. The reader of NBT text has `snbt`.
- **Failed tests save a replay** (0.0.5): the harness of `orewyn` records each instance in memory and writes `target/replays/<test>.orewynrpl` when the test panics, with the config and the plugin packages ([guide](../guides/replay.md)).
- **Benchmarks**: criterion benchmarks for encode and decode in `crates/orewyn/benches//` (a full chunk packet and the largest generated play packets), and for framing with compression in `crates/orewyn/benches//`. Run them with `cargo bench`; there is no target yet.

Tests that need vanilla data read it from `data/vanilla/`. Run `cargo xtask extract-data` once before them ([ADR 0012](../adr/0012-vanilla-data-not-committed.md)).
