# Testing

## Design (TDD)

The test suite is a testing diamond: most tests are integration tests. Tests assert behaviour, not values ([ADR-0010](../adr/ADR-0010-testing-diamond.md)).

| Level | Amount | Scope |
|---|---|---|
| Unit | Few | Pure logic with many cases: codecs, merge rules, palettes |
| Integration | Most | A real core with real plugins in one process. Simulated players from the swarm connect through the real protocol. |
| End-to-end | Few | Example clusters. A cluster with a proxy. |

Rules:

- Assert what a player or a plugin can observe: a block in the world, an item in an inventory, a mob that attacks, an event result. Do not assert internal state, intermediate values or call order.
- Example: assert "the zombie moves to the nearest player and attacks it". Do not assert "the zombie velocity is 0.23 after tick 5".
- An exact value is asserted only when a player observes that value. Examples: the damage a player takes, the blocks that world generation makes.
- Tests use only public interfaces: the protocol, contracts and events. Thus a refactor does not break a test.
- Property tests check rules that apply to all inputs. Examples: the order of decisions does not change a merge result; a codec round trip gives the same packet.
- Tests are deterministic: fixed seed, fixed tick count. A failed test saves a replay and prints how to run it again ([below](#a-failed-test)).
- Tier 1 tests are integration tests.
- The SDK test harness (`orewyn::test`) lets each plugin ship its own integration tests. A scenario holds inputs only and the result is an observation log ([ADR-0072](../adr/ADR-0072-the-observation-log.md)). `.keep_players()` saves the default world of a run, so that a plugin can test what it stores on a player ([ADR-0519](../adr/ADR-0519-a-scenario-that-keeps-its-players-saves-its-default-world.md)). The examples are tested by `cargo xtask examples`. Guide: [testing plugins](../guides/sdk/testing.md).

## Where the tests run

GitHub Actions runs every test that a change can break for each pull request that is ready, and every test on main after each push of code, split over runners ([ADR-2654](../adr/ADR-2654-a-pull-request-runs-what-it-can-break-and-the-queue-every-test.md), [ADR-3057](../adr/ADR-3057-pull-requests-merge-without-a-queue-and-main-runs-every-test.md), [guide](../guides/github-actions.md#the-shards)). Every test also runs once a night. A changed crate runs its whole suite and that of every crate that depends on it. A changed test file runs the test modules that reach it.

## Models

A model checker walks every state that a small concurrent state machine can reach, and a broken rule prints the shortest path of steps to it ([ADR-3259](../adr/ADR-3259-a-model-checker-walks-the-concurrent-state-machines.md)). Tests and replays see only the orders that happen to run.

| Machine | Test | Crate |
|---|---|---|
| Version handshake of the link | `model_of_the_version_handshake` | `orewyn-net` |
| Backpressure of the link | `model_of_the_backpressure` | `orewyn-net` |
| Plugin scheduler: the inbox of a lane | `model_of_the_plugin_scheduler` | `orewyn-kernel` |
| Merge of decisions and its retries | `model_of_the_merge_of_decisions` | `orewyn-kernel` |

Run one with `cargo nextest run -p <crate> --all-features --lib <test>`.

A new state machine needs a model when both of these apply:

- Two or more parties (tasks, threads, instances or plugins) take steps in an order that the code does not fix.
- A wrong order can lose, repeat or reorder something, leave two parties with different answers, or stop progress.

A change to a modelled machine changes its model in the same pull request. To write a model:

- Call the real code for each step. Where it sits between locks or sockets, move the decision into a plain function that both use.
- State each rule apart from the code that it checks, so that the model does not repeat a bug.
- Add a `sometimes` rule for each case that the model is meant to reach, so that a model that reaches nothing fails.
- Keep the bounds small. A model runs in seconds.

## Waiting

A test waits until what it expects is there, and gives up only after a long limit. `cargo xtask check` refuses a fixed wait that an assertion relies on ([ADR-3032](../adr/ADR-3032-the-check-refuses-fixed-waits-in-tests.md)). The helpers are in `crates/orewyn/tests/it/common`:

| The test expects | Helper |
|---|---|
| Something the client sees | `worlds::until`, `seen_until`, `others_until`, `messages_until`, `next_seen` |
| A known number of things, and nothing after them | `holds::seen_exactly` |
| A block | `building::passes`, `templates::expect` |
| Something the client shows now, such as an entity | `holds::until_holds` |
| Slots of the open container | `Player::until_shows` |
| Anything else that a player holds or was told | `Player::until` |
| What happens in a fight or to the client's own player | `worlds::fought_until`, `fights::effects_until` |
| Exactly these things, and nothing more | `answers::hears_all`, or `worlds::hears_only` for one |
| What the instance says in chat, or what it sends after a click | `Player::until_said`, `click_shown` |
| That the instance ran what the console was told | `Player::console_ran`, or `answers::up_to_now` for a client |
| A change of game mode | `clicks::game_mode` |
| Rain or thunder that has fully set in | `sky::darkens` |
| A timer of the game that nothing shows, such as a cooldown | `clock::ticks_pass`, or `fights::fought_for_ticks` when the client must go on reading |
| That the instance handled what the player sent | `Player::synced`, or `barrier::synced` when the test reads what arrives itself |
| That something does not come | `worlds::nothing_for`, `no_others_for`, `fights::no_effect_for`, `no_fight_for`, `worlds::none_in` for another reader |
| That something does not change | `worlds::stays`, `Player::stays` |

The check lets `none_in`, which `nothing_for` and `no_others_for` use, and `stays` of that folder assert after a fixed wait, because that wait is what they are for ([ADR-3042](../adr/ADR-3042-the-shared-window-helpers-may-assert-after-a-fixed-wait.md)). `seen_until_ack`, `Player::use_side`, `Player::until_acked` and `Player::close` also end in a short fixed wait, which promises nothing: after one of them, wait for what you assert with a helper of this table.

To expect that something does not come, first wait for the last thing that does, then call `nothing_for`, `no_others_for` or `stays`. Never make a fixed wait longer to make a test pass.

When you change a test in a file that a list in `crates/orewyn/src/bin/xtask/standards/waits/old/` names, lower its count there.

## A failed test

nextest prints one command below the output of every failed test ([ADR-3262](../adr/ADR-3262-tests-run-on-a-fixed-seed-and-print-how-to-run-again.md)). For a property test of `orewyn-nbt` it looks like this:

```sh
PROPTEST_RNG_SEED=2 cargo nextest run -p orewyn-nbt --all-features --lib -E 'test(=snbt::tests::<test>)'
```

The same seed gives the same cases and shrinks to the same case. proptest also prints that case (`minimal failing input`). An integration test of `orewyn` also prints the command that [replays its recording](../guides/replay.md#failed-tests).

The seed is 0 unless `PROPTEST_RNG_SEED` says otherwise. The full sweep also runs the tests that take a seed on seeds 1, 2 and 3: the unit tests, the property tests of `tests/it` and the swarm tests. The job is named after its seed. To run them all on one seed:

```sh
PROPTEST_RNG_SEED=2 cargo nextest run --profile seeds --workspace --all-features
```

## Published test vectors

The cryptography of the login and of the link is also tested against vectors that others publish. No file of them is edited by hand.

| Vectors | From | Tests | Code under test |
|---|---|---|---|
| X25519, RSA signatures, HKDF, HMAC | [Wycheproof](https://github.com/C2SP/wycheproof), at a pinned commit | `orewyn-net/tests/it/vectors`, `orewyn-edge/tests/it/forwarding_vectors.rs` | The login key exchange, chat signatures, Velocity forwarding |
| Certificate chains | [x509-limbo](https://github.com/C2SP/x509-limbo), at a pinned commit | `orewyn-net/tests/it/link/limbo.rs` | The verification of cluster certificates (`orewyn_net::link::Trust`) |
| AES-128/CFB8 | NIST's [validation vectors](https://csrc.nist.gov/projects/cryptographic-algorithm-validation-program), copied into `orewyn-net/tests/vectors/nist-cfb8` | `orewyn-net/tests/it/vectors/aes_cfb8.rs` | The packet cipher |

The first two are not in git. [`test-vectors.sh`](../../.github/scripts/test-vectors.sh) fetches them into `data/vectors/`: run it once before these tests. CI and the full check run it. To update them, change the commit in the script, run it and run the tests. A test that skips a case states why. A new x509-limbo case that the link accepts fails the test until it is refused or listed with its reason in `link/limbo/skips.rs`.

The files of NIST never change. To replace them, copy the `CFB8*128.rsp` files out of `KAT_AES.zip` and `aesmmt.zip` as they are.

## Kinds of test

- **Layout**: the integration tests of a crate are modules of one test binary, `tests/it/`, and `cargo xtask check` runs them with nextest, one process for each test ([ADR-0189](../adr/ADR-0189-the-check-runs-its-tests-with-nextest.md)). Select some with `cargo test -p <crate> --test it <module>`. A change runs only the tests it wrote ([ADR-0602](../adr/ADR-0602-threads-run-only-the-tests-they-wrote.md)). The instances of the `orewyn` tests tick 20 times a second. A test that only waits for timers of the game calls `common::clock::hurry`: its instances tick five times as fast, the ticks of a wait run back to back, and ticks too slow for 20 a second fail it ([ADR-2652](../adr/ADR-2652-a-test-asks-for-the-fast-clock.md)).
- **Integration tests**: `crates/orewyn/tests/it/`. Each test starts an instance in the same process on a free port and drives it with `orewyn::tools::testclient`.
- **Property tests**: every generated packet round-trips (`decode(encode(p)) == p`). VarInt, VarLong, NBT and text components round-trip.
- **Clock**: a test of code that takes a `Clock` passes a `ManualClock` and moves it by hand, so that it does not wait. A test of code that waits on a tokio timer runs with `#[tokio::test(start_paused = true)]`, and `SystemClock` follows that time. A test of an instance passes its clock to `Instance::start_on` (`common::start_on` in the `orewyn` tests): the instance and its listeners read the time from it, while ticks and waits still run on tokio's time. The kernel and the plugin host read the clock of their channels (`edge_channel_on`) for what is neither a tick nor a wait, such as the budget of a reload and the backoff of a restart. The tests of `orewyn` in `tests/it/` use `common::clock`: `now`, `since`, `wall` and `sleep`, and `blocking::sleep` to hold a thread. See [ADR-3265](../adr/ADR-3265-time-comes-from-a-clock-that-tests-control.md).
- **Time**: the game also runs between the waits of a test, so a test does not expect an exact count of what time alone makes, such as smelted items.
- **Capture tests**: traffic recorded from a vanilla server (`cargo xtask capture`) decodes and encodes again to the same bytes. Without a capture, the test prints a note and passes.
- **Fuzz tests**: `fuzz/` has one target per state and direction. They must not panic or allocate above the limits.
- **Swarm tests**: tests with many players use `orewyn::tools::swarm::Swarm` (`crates/orewyn/tests/it/swarm.rs`); a swarm of 64 idle players, churn, the codec check under load and the schedule hash are integration tests. The load test of a running server is [gauge](https://github.com/orewyn/gauge), outside this repository.
- **Replay tests**: `crates/orewyn-kernel/tests/it/replay.rs` has property tests (record, then replay twice: the same inputs and digests; the file reads back what was written; the reader never panics on any bytes). `crates/orewyn/tests/it/replay.rs` records real instances: every digest matches twice; another plugin package or config is refused by name; a plugin that depends on a value that no input holds is found at its first differing tick; a failed test leaves a replay that runs again. `replay/long_queue.rs` sends a player more commands than its queue holds, then blows up a creeper beside a cow, and replays it. `kernel/replay_full_queue.rs` records a player who reads nothing, so that a chunk change does not fit, checks that the whole chunk comes once the queue has room, and replays it. It does the same for the view centre and the forget of a player who is teleported away, and for a view distance and a simulation distance that change, also in a world without chunks (`kernel/replay_full_queue/settings.rs`). Fuzz targets: `replay_file`. The reader of NBT text has `snbt`.
- **Worker tests**: `crates/orewyn/tests/it/replay/mobs_workers.rs` records mobs in two worlds and replays them on 1, 2 and 4 workers; every tick has the same digest. `RegionSettings::share_small_phases` sends the small phases of a test to the workers and makes them finish out of order ([ADR-0617](../adr/ADR-0617-a-test-shares-small-phases-with-the-workers.md)).
- **Storage conformance**: every world storage passes [`orewyn-storage-conformance`](../../crates/orewyn-storage-conformance/README.md): open, load, save, close, read-only, missing chunks, unknown data, the far corners of the world, and a process that is killed while it saves ([ADR-2860](../adr/ADR-2860-a-conformance-suite-for-world-storages.md)).
- **Failed tests save a replay**: the harness of `orewyn` records each instance in memory and writes `target/replays/<test>.orewynrpl` when the test panics, with the config and the plugin packages ([guide](../guides/replay.md)).
- **Benchmarks**: criterion benchmarks for encode and decode in `crates/orewyn/benches//` (a full chunk packet and the largest generated play packets), and for framing with compression in `crates/orewyn/benches//`. Run them with `cargo bench`; there is no target yet.

Tests that need vanilla data read it from `data/vanilla/`. Run `cargo xtask extract-data` once before them ([ADR-0011](../adr/ADR-0011-vanilla-data-not-committed.md)).
