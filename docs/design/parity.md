# Parity tiers

The default is Tier 1: the vanilla experience, with nothing broken. Each first-party plugin declares its tier. The default config loads Tier 1 plugins only.

| Tier | Definition | Examples | Default |
|---|---|---|---|
| 1. Vanilla | Same behaviour as the vanilla server, including update order, timings and known quirks such as quasi-connectivity | Parity-mode redstone, vanilla mobs, vanilla world generation | Yes |
| 2. Vanilla-compatible | Same results in normal play. Timing or order can differ. | Performance-mode redstone, one-tick delay at region borders, sharding | No. The admin must enable it. |
| 3. Custom | Deliberate changes to vanilla behaviour | Minigame rules, older combat styles | No |

Rules:

- The behaviour test suite verifies Tier 1. Each test sets inputs (seed, player actions, ticks) and checks the result against the expected vanilla behaviour. The tests encode vanilla behaviour. The vanilla server is not a dependency. Redstone circuits are cases with recorded vanilla results ([redstone](redstone.md)).
- Tier 1 world generation gives the same blocks as vanilla for the same seed. Terrain comes from a generator plugin such as `fallow:world-gen`, whose tests carry that proof. The core tests use reference chunks recorded from vanilla. These are vanilla data and go in `data/vanilla/`.
- A Tier 1 failure blocks a release.
- Regions that tick in parallel keep Tier 1: they merge before an interaction can cross a border. A one-tick border delay is Tier 2.
- A plugin that declares Tier 1 and fails the suite cannot ship as Tier 1.

## Success metrics (proposed)

The first user is the author's survival server. The metrics measure that server first, then the open-source project.

| Metric | Target for the stable release |
|---|---|
| Tier 1 behaviour tests that pass | 100% at each release |
| World generation chunks that match vanilla for the same seed | 100% of sampled chunks |
| Tick time on the author's server at peak | 20 TPS, 99th percentile under 50 ms |
| CPU and memory against Paper, same hardware and world | Lower than Paper on both |
| Automated test suites on the release build | All pass, with no timed soak run |
| Open Tier 1 issues reported by players | 0 at release |
| Hot reload | No missed tick |
| Time for a new developer to make a first plugin with the Rust SDK | Under 1 hour |
| External contributors and published third-party plugins | Measured. No target in the stable release. |

## Reference chunks

The core tests read chunks that the vanilla server wrote. They do not compare generated terrain: the generator plugin does that with its own recordings, as [`fallow:world-gen`](https://github.com/orewyn/fallow/tree/main/plugins/fallow-world-gen) does. `cargo xtask reference-chunks --accept-eula` records them into `data/vanilla/<version>/reference/<set>/<seed>/` ([guide](../guides/reference-chunks.md), [ADR-0088](../adr/ADR-0088-the-reference-chunk-recorder.md)). Nothing it writes is committed.

- Three sets. `terrain` runs vanilla with a generated data pack that empties every biome's feature list (carvers stay). `features` runs the vanilla data. Both use `generate-structures=false`. `structures` runs the vanilla data with `generate-structures=true`. Each dimension has its own sets (`--dimension nether` or `end`). The storage tests read the `terrain` and `features` chunks.
- Fixed seeds and chunks. At least three seeds. For each: the 32 by 32 chunks around the world spawn, and 64 chunks spread up to 100,000 blocks away. The positions come from a fixed sequence, so every machine records the same chunks.
- The End's dragon fight. The recorder has no player, so the fight builds nothing and no End chunk is skipped for it ([ADR-0564](../adr/ADR-0564-the-core-does-not-generate-vanilla-terrain.md)).
- Light. The `light` chunks are the `features` chunks with the light that vanilla computes again from their final blocks. A test client compares what `vanilla:lighting` computes with them ([client tests](../guides/reference-chunks.md#the-client-tests)).
- Two load orders. Vanilla's output for some chunks depends on the order in which neighbours loaded. The recorder generates each set twice on a fresh world, once in the planned order and once in the reverse, and lists the target chunks that differ in `manifest.json` (`order_dependent`). A run fails if a server ran out of memory or exited badly ([ADR-0224](../adr/ADR-0224-the-recorder-refuses-a-failed-server.md)).
- The decoration order. Blocks near a chunk border depend on the order in which the chunks were decorated ([ADR-0612](../adr/ADR-0612-keep-only-the-java-programs-of-the-data-extraction.md)).
- Blending. `cargo xtask reference-upgrades` also records the chunks that the current server generates around an upgraded world, without features and structures ([reference upgrades](../guides/reference-chunks.md#reference-upgrades)).
- A missing recording. `cargo test` skips a test that compares with a recording and says so. With `OREWYN_PARITY_REQUIRE=1`, which the full `cargo xtask check` sets (not `--changed`), it fails and names the command that records it.
- The reference is a vanilla world folder (`level.dat`, `data/`, `dimensions/minecraft/overworld/region/`), so `orewyn::storage::anvil` opens it like any world.

## Java-exact maths and ground truth

`orewyn::vanilla::worldgen` holds what a running world reads from the vanilla world data: block states, features, jigsaw structures, biome temperature and zoom, and the random sources of the crate `orewyn-random`. It computes as Java does: wrapping integers, `f32` where vanilla uses floats, fdlibm for `StrictMath`. Tests hold the random sources to fixed values from vanilla ([ADR-0082](../adr/ADR-0082-the-vanilla-generator-crate-and-java-exact-maths.md)). Known gap: `Math.log` on HotSpot differs from `StrictMath.log` in the last bit for some inputs, which can touch gaussians only.
