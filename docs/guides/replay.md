# Recording and replaying ticks

A replay runs the kernel and the same plugin packages again with no network and no tick pacing. It feeds the inputs that the kernel took from the edge in each tick and compares a digest of what the kernel sent back. It reproduces a problem in the kernel or in a plugin, such as a wrong decision on one tick. A problem in the edge or on the wire does not reproduce this way; the seeded schedule of the swarm of the tests (`orewyn::tools::swarm`) reproduces that. The design is in [ADR-0052](../adr/ADR-0052-the-replay-boundary-at-the-kernels-input.md) and the file format in [ADR-0053](../adr/ADR-0053-the-replay-file-format.md).

## Record

Recording is off by default. Turn it on in `orewyn.toml`:

```toml
[replay]
record = true
path = "replays/orewyn.orewynrpl"
full-outputs = false
```

or start the binary with `--record <file>`, which sets the path and turns recording on. `full-outputs = true` keeps what each tick answered as text, not only its digest, which makes a difference readable and the file larger. A writer thread drains a bounded buffer. If it cannot keep up, the recording ends with one log line; a tick never waits for it.

A recording holds player addresses and console, RCON and chat lines, so on Unix only the user of the instance can read it (mode 0600). A start removes an earlier recording at `path` and creates a new one. If `path` is a link or not a regular file, the instance does not start. Copy a recording that you want to keep before the next start.

## Replay

```sh
cargo xtask replay replays/orewyn.orewynrpl --config orewyn.toml
cargo xtask replay replays/orewyn.orewynrpl --config orewyn.toml --full
```

The command starts the plugins of the config's plugin directory with no listener and runs every recorded tick. It prints either that every digest matches, or the first tick that differs. With `--full`, and a recording made with `full-outputs`, it lists the outputs that only one of the two runs produced. Exit status: 0 when every digest matches, 1 when a tick differs, 2 when this run is not the recorded one.

A replay loads, generates and lights the chunks again, hands out and takes in the same chunk steps in each tick, and in each round between two ticks, as the recording ([ADR-2777](../adr/ADR-2777-chunk-steps-are-taken-in-between-ticks.md)), takes back the same chunk writes in each tick ([ADR-2953](../adr/ADR-2953-chunks-are-saved-beside-the-ticks.md)), gives each client event the arrival that the recording noted ([ADR-0486](../adr/ADR-0486-client-events-carry-their-arrival.md)), gives plugins the tick time that the recording noted ([ADR-0380](../adr/ADR-0380-facts-about-the-running-instance.md)) and the state of backups, pre-generation and the profiler ([ADR-3417](../adr/ADR-3417-plugins-operate-the-instance-through-published-state.md)) ([ADR-0550](../adr/ADR-0550-chunks-are-made-beside-the-ticks.md)). A command that did not fit in the queue of a player, because the client read too slowly, does not fit at the same place in the replay ([ADR-0633](../adr/ADR-0633-a-recording-keeps-the-sends-that-found-a-queue-full.md)). It reads stored worlds and writes nothing to them. A structure that a structure block or a test instance block saves in a replay is held in memory until the replay ends, so no file appears in the world's `generated` folder. A stored world changes while it is recorded, so copy its folder before you start the recording, and point the world's `path` at a copy of that copy for each replay. A world that did not exist yet needs a path where there is nothing.

A replay refuses to run, and names what differs, when a plugin package or a part of the config that decides outputs (`max-players`, `[worlds]`, `[plugins]` without the directory, `[plugin-limits]`, `[events]`) is not the recorded one, or when the protocol version differs. It does not compare the Orewyn version: a new build may well differ, and the digests then say where. A file of an earlier format does not open ([ADR-0683](../adr/ADR-0683-player-events-apply-when-they-arrive.md)).

The world's own changes replay too: scheduled and random ticks draw only on the world seed, which the recording keeps, the position and the tick ([ADR-0188](../adr/ADR-0188-scheduled-and-random-ticks.md)). A test records water that flows, sand that falls, fire that burns and wheat that grows, and replays it (`tests/it/replay/world.rs`).

A tick differs when a plugin depends on something that the inputs do not hold: a counter in a native plugin, the order of a hash map, the time of day. The first differing tick is where that value first mattered.

## Failed tests

The integration tests of `orewyn` record every instance in memory. When a test fails, the harness writes `target/replays/<test name>.orewynrpl`, the config as `<test name>.toml` and a copy of the plugin packages in `<test name>-plugins/`, and prints the command that replays them. Tests that use native plugins print a note instead: the command line cannot start those. nextest also prints the command that runs the failed test again, with its seed ([testing](../design/testing.md#a-failed-test)):

```sh
PROPTEST_RNG_SEED=0 cargo nextest run -p orewyn --all-features --test it -E 'test(=replay::<test>)'
```

A failed scenario of the [plugin test harness](sdk/testing.md) prints `cargo orewyn test --replay <file>`.
